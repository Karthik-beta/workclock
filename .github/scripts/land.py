#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Lands one pull request, or several of the maintainer's with one CI run.

    python3 .github/scripts/land.py <number>... [--dry-run] [--admin]

For the maintainer, in a clone of this repository. A batch is a branch of this
script's own, with a copy of every commit on the current main, and a pull
request that runs the required checks. When they pass it is merged, and the
originals are closed. A batch that fails loses the pull request at fault or is
split in half, and after two failures the rest land one by one.

All state is on GitHub, and a copy of the same commits always has the same hash,
so an interrupted run continues when the same command is run again.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import time
from typing import Any

from ci_jobs import matches
from ci_report import clean, explain, find_repository, latest_runs, pages
from full_run import api

MOST = 5
MOST_LINES = 300
POLL = 30
WAIT = 2 * 60 * 60

# What a batch may change; the first match wins, and `*` also matches `/`. A
# reason leaves the pull request out, and so does a path that no row matches.
PATHS = [
    (".github/*", "workflows, CI scripts or repository settings"),
    ("*.lock *package-lock.json *Cargo.toml *package.json", "dependencies"),
    ("*pyproject.toml *.csproj *nuget.config *pom.xml *.gemspec", "dependencies"),
    ("CHANGELOG.md CITATION.cff docs/mutants-equivalent.md", "release files"),
    ("SECURITY.md deny.toml", "security settings"),
    ("docs/assurance-case.md docs/security-review*", "security settings"),
    ("*public-api.* *public_api.* js/test/api*", "the public API"),
    ("spec/* *.pyi *.d.ts *cbindgen.toml", "the public API"),
    ("README.md AGENTS.md ARCHITECTURE.md CONTRIBUTING.md DESIGN.md", ""),
    ("MIGRATING.md ROADMAP.md VERIFICATION.md */README.md", ""),
    ("docs/* changelog.d/*.md skills/* study/*", ""),
    ("website/content/* website/app/* website/components/*", ""),
    ("crates/workclock/tests/* crates/workclock/benches/*", ""),
    ("crates/workclock/examples/* tests/fixtures/* tests/python/*", ""),
    ("examples/* js/test/* js/bench/* js/examples/* benchmarks/*", ""),
    ("fuzz/corpus/* fuzz/fuzz_targets/* dotnet/Workclock.Tests/*.cs", ""),
    ("ruby/test/* java/src/test/*", ""),
]
# Source that can change a public API, and the file that CI compares that API
# with. While main lacks the file, nothing shows such a change.
SOURCES = [
    ("crates/workclock/src/*", "crates/workclock/public-api.txt"),
    ("crates/workclock-py/src/*", "python/workclock/_workclock.pyi"),
    ("python/workclock/*.py", "tests/python/support/public_api.txt"),
    ("crates/workclock-wasm/src/* js/*.js", "js/test/api/workclock.d.ts"),
    ("dotnet/Workclock/*.cs", "dotnet/public-api.txt"),
    ("ruby/lib/*", "ruby/public-api.txt"),
    ("java/src/main/*", "java/public-api.txt"),
]

QUERY = """query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    number title state isDraft isCrossRepository baseRefName headRefOid
    reviewDecision author { login }
    reviewThreads(first: 100) { totalCount nodes { isResolved } }
    closingIssuesReferences(first: 100) {
      nodes { number repository { nameWithOwner } }
    }
  } }
}"""
MEMBER = re.compile(r"^- #(\d+) at ([0-9a-f]{40})\b", re.MULTILINE)

# A setting that would add lines to what `git log` prints.
GIT = ["git", "-c", "log.showSignature=false"]

Pull = dict[str, Any]


class LandError(Exception):
    """A reason to change nothing more; the same command continues later."""


def run(command: list[str], *, text: str = "", **env: str) -> str:
    """Return what a command prints."""
    out = subprocess.run(
        command,
        # Bytes, because Windows would change the line ends of text.
        input=text.encode(),
        stdout=subprocess.PIPE,
        check=True,
        env=os.environ | env,
    )
    return out.stdout.decode()


def git(*args: str) -> str:
    """Return what a git command prints, without the last line end."""
    return run([*GIT, *args]).strip()


def owner() -> str:
    """Return the login of the maintainer."""
    return os.environ["GITHUB_REPOSITORY"].split("/")[0]


def load(number: int) -> Pull:
    """Return what GitHub knows about a pull request now."""
    name = os.environ["GITHUB_REPOSITORY"].split("/")[1]
    fields = ["-f", f"owner={owner()}", "-f", f"name={name}", "-F", f"number={number}"]
    out = run(["gh", "api", "graphql", "-f", f"query={QUERY}", *fields])
    pull: Pull = json.loads(out)["data"]["repository"]["pullRequest"]
    return pull


def merge_command(number: int, head: str, *, admin: bool) -> None:
    """Merge a pull request if ``head`` is still its last commit."""
    command = ["gh", "pr", "merge", str(number), "--rebase"]
    command += ["--match-head-commit", head, *(["--admin"] if admin else [])]
    run([*command, "--repo", os.environ["GITHUB_REPOSITORY"]])


def rebase_allowed() -> bool:
    """Whether the repository and the rules of main allow rebase merging."""
    view = ["gh", "repo", "view", os.environ["GITHUB_REPOSITORY"]]
    out = run([*view, "--json", "rebaseMergeAllowed"])
    rules = [rule.get("parameters", {}) for rule in api("rules/branches/main")]
    return json.loads(out)["rebaseMergeAllowed"] and all(
        "rebase" in rule.get("allowed_merge_methods", ["rebase"]) for rule in rules
    )


def main_now() -> str:
    """Return the commit that main is at on GitHub."""
    sha: str = api("git/ref/heads/main")["object"]["sha"]
    return sha


def fetch(*numbers: int) -> str:
    """Fetch main and the pull requests, and return main's commit."""
    main = main_now()
    heads = [f"refs/pull/{number}/head" for number in numbers]
    git("fetch", "--quiet", "origin", "refs/heads/main", *heads)
    return main


def contains(commit: str, older: str) -> bool:
    """Whether the history of a commit has another one."""
    return git("merge-base", older, commit) == older


def checks(head: str) -> tuple[list[str], list[str]]:
    """Return the checks of a commit that are unfinished, and that did not pass."""
    found = {
        path: (r["status"], r["conclusion"]) for path, r in latest_runs(head).items()
    }
    # --admin merges without them, so a missing one counts as unfinished.
    found |= {"ci-ok": ("missing", None), "CodeQL": ("missing", None)}
    runs = pages(f"commits/{head}/check-runs", "check_runs")
    for check in sorted(runs, key=lambda c: c["id"]):
        ours = check["app"]["slug"] == "github-actions"
        # The runs above have the other jobs of GitHub Actions.
        if ours == (check["name"] == "ci-ok"):
            found[check["name"]] = (check["status"], check["conclusion"])
    good = {"ci-ok": ("success",)}
    return (
        [clean(name) for name, (status, _) in found.items() if status != "completed"],
        [
            clean(name)
            for name, (status, conclusion) in found.items()
            if status == "completed"
            and conclusion not in good.get(name, ("success", "neutral", "skipped"))
        ],
    )


def blockers(pull: Pull) -> list[str]:
    """Return why a pull request cannot be merged, whoever wrote it."""
    if pull["state"] != "OPEN":
        return [f"it is {pull['state'].lower()}"]
    unfinished, failed = checks(pull["headRefOid"])
    threads = pull["reviewThreads"]
    resolved = sum(thread["isResolved"] for thread in threads["nodes"])
    reasons = {
        "it is a draft": pull["isDraft"],
        "it is not for main": pull["baseRefName"] != "main",
        "it has unresolved review threads": resolved < threads["totalCount"],
        "a review asks for changes": pull["reviewDecision"] == "CHANGES_REQUESTED",
        f"not finished: {', '.join(unfinished)}": unfinished,
        f"not passed: {', '.join(failed)}": failed,
    }
    return [reason for reason, applies in reasons.items() if applies]


def is_ours(pull: Pull) -> bool:
    """Whether the maintainer wrote the pull request, on a branch here."""
    login = (pull["author"] or {}).get("login")
    return login == owner() and not pull["isCrossRepository"]


def changed(pull: Pull, main: str) -> dict[str, int | None]:
    """Return the changed lines of each file, or None for a binary one."""
    base = git("merge-base", main, pull["headRefOid"])
    out = git("diff", "--numstat", "--no-renames", "-z", base, pull["headRefOid"])
    rows = [row.split("\t", 2) for row in out.split("\0") if row]
    return {
        path: None if added == "-" else int(added) + int(deleted)
        for added, deleted, path in rows
    }


def unfit(path: str, main: str) -> str:
    """Return why a batch may not change a file, or ''."""
    for patterns, reason in PATHS:
        if matches(path, patterns):
            return reason
    for patterns, snapshot in SOURCES:
        if matches(path, patterns):
            known = git("ls-tree", "--name-only", main, "--", snapshot)
            return "" if known else "source whose public API CI does not compare"
    return "a path that land.py does not know"


def left_out(pull: Pull, main: str) -> list[str]:
    """Return why a pull request does not fit in a batch."""
    if not is_ours(pull):
        return ["it is not the maintainer's, so it merges on its own"]
    files = changed(pull, main)
    unfits = {unfit(path, main): path for path in reversed(files)}
    found = blockers(pull)
    found += [f"{clean(p)}: {reason}" for reason, p in unfits.items() if reason]
    found += [f"{clean(path)}: binary" for path, n in files.items() if n is None]
    if (lines := sum(n or 0 for n in files.values())) > MOST_LINES:
        found.append(f"{lines} changed lines, more than {MOST_LINES}")
    return found


def copy(pull: Pull, onto: str) -> str:
    """Return the last of a pull request's commits, copied onto another commit.

    Nothing is checked out. The author, the message with its sign-off and both
    dates stay, so the copy has the same hash each time.
    """
    head, number = pull["headRefOid"], pull["number"]
    commits = f"{git('merge-base', onto, head)}..{head}"
    if git("rev-list", "--min-parents=2", commits):
        raise LandError(f"#{number} has a merge commit")
    for commit in git("rev-list", "--reverse", commits).split():
        merge = ["merge-tree", "--write-tree", f"--merge-base={commit}^"]
        try:
            tree = git(*merge, onto, commit).split()[0]
        except subprocess.CalledProcessError as error:
            if error.returncode != 1:
                raise
            raise LandError(f"#{number} conflicts with main or the batch") from error
        if tree == git("rev-parse", f"{onto}^{{tree}}"):
            raise LandError(f"#{number} has a commit that main already contains")
        facts = git("log", "-1", "--format=%an%n%ae%n%aI%n%cI", commit).split("\n")
        keys = ["AUTHOR_NAME", "AUTHOR_EMAIL", "AUTHOR_DATE", "COMMITTER_DATE"]
        env = {f"GIT_{key}": fact for key, fact in zip(keys, facts, strict=True)}
        message = git("log", "-1", "--format=%B", commit) + "\n"
        command = [*GIT, "commit-tree", tree, "-p", onto]
        onto = run(command, text=message, **env).strip()
    return onto


def names(pulls: list[Pull]) -> str:
    """Return the numbers of pull requests as text."""
    return ", ".join(f"#{pull['number']}" for pull in pulls)


def plan(pulls: list[Pull], main: str) -> list[Pull]:
    """Return the pull requests that fit in one batch, and print why others don't."""
    kept: list[Pull] = []
    taken: dict[str, int] = {}
    tip = main
    for pull in pulls:
        reasons = left_out(pull, main)
        files = [] if reasons else list(changed(pull, main))
        others = sorted({taken[path] for path in files if path in taken})
        reasons += [f"it changes the same files as #{other}" for other in others]
        if not reasons:
            try:
                tip = copy(pull, tip)
            except LandError as conflict:
                reasons = [str(conflict)]
        title = clean(pull["title"])
        if reasons:
            print(f"leave out #{pull['number']} {title}: {'; '.join(reasons)}")
            continue
        print(f"take #{pull['number']} {title}")
        taken |= dict.fromkeys(files, pull["number"])
        kept.append(pull)
    return kept


def body(pulls: list[Pull]) -> str:
    """Return the description of a batch."""
    # In a code span, a title can neither mention a person nor close an issue.
    members = [
        f"- #{p['number']} at {p['headRefOid']}: `{clean(p['title']).replace('`', '')}`"
        for p in pulls
    ]
    issues = [
        f"Fixes {issue['repository']['nameWithOwner']}#{issue['number']}"
        for p in pulls
        for issue in p["closingIssuesReferences"]["nodes"]
    ]
    return "\n".join(
        [
            "Lands these pull requests with one run of the required checks:",
            "",
            *members,
            "",
            "Each commit is a copy with its author, message and sign-off. The pull",
            "requests above say what changes and why, and whether AI helped.",
            "`.github/scripts/land.py` made this one.",
            "",
            *issues,
        ]
    ).strip()


def batches(state: str) -> list[dict[str, Any]]:
    """Return this script's own pull requests that changed last."""
    # shortcut: the last 100 pull requests, which an interrupted run is among.
    path = f"pulls?state={state}&sort=updated&direction=desc&per_page=100"
    return [
        pull
        for pull in api(path)
        if pull["head"]["ref"].startswith("land/")
        and (pull["head"]["repo"] or {}).get("full_name")
        == os.environ["GITHUB_REPOSITORY"]
        and pull["user"]["login"] == owner()
    ]


def members(batch: dict[str, Any]) -> dict[int, str]:
    """Return the pull requests in a batch, with the commit it has of each."""
    return {int(n): head for n, head in MEMBER.findall(batch["body"] or "")}


def close_batch(batch: dict[str, Any]) -> None:
    """Close a batch that will not be merged, and delete its branch."""
    api(f"pulls/{batch['number']}", "PATCH", {"state": "closed"})
    ref = f"refs/heads/{batch['head']['ref']}"
    if git("ls-remote", "origin", ref):
        git("push", "--quiet", "origin", f":{ref}")


def publish(pulls: list[Pull], tip: str) -> int:
    """Return the number of the pull request for a batch, opened if needed."""
    branch = "land/" + "-".join(str(pull["number"]) for pull in pulls)
    for old in batches("closed"):
        same = old["head"]["ref"] == branch and old["head"]["sha"] == tip
        if same and not old["merged_at"] and checks(tip)[1]:
            print(f"#{old['number']} already tested these commits")
            return int(old["number"])
    ours = None
    for old in batches("open"):
        if old["head"]["ref"] == branch:
            ours = old
        elif members(old).keys() & {pull["number"] for pull in pulls}:
            print(f"closing #{old['number']}, an earlier batch")
            close_batch(old)
    ref = f"refs/heads/{branch}"
    now = git("ls-remote", "origin", ref).partition("\t")[0]
    if now != tip:
        lease = f"--force-with-lease={ref}:{now}"
        git("push", "--quiet", lease, "origin", f"{tip}:{ref}")
    text = {"title": f"chore: land {names(pulls)}", "body": body(pulls)}
    if ours:
        api(f"pulls/{ours['number']}", "PATCH", text)
        return int(ours["number"])
    return int(api("pulls", "POST", text | {"head": branch, "base": "main"})["number"])


def wait(head: str, main: str) -> list[str] | None:
    """Return the checks that failed once all finished, or None if main moved."""
    end = time.monotonic() + WAIT
    while time.monotonic() < end:
        if main_now() != main:
            return None
        unfinished, failed = checks(head)
        if not unfinished:
            return failed
        time.sleep(POLL)
    raise LandError("the checks take too long; run this again to go on waiting")


def merge(number: int, head: str, main: str, *, admin: bool) -> bool:
    """Merge a pull request whose checks passed on top of ``main``.

    Returns False if main moved. --admin skips GitHub's own checks, so all of
    them are made here, on fresh data and the one about main last.
    """
    pull = load(number)
    if pull["headRefOid"] != head:
        raise LandError(f"#{number} has new commits; run this again")
    if found := blockers(pull):
        raise LandError(f"#{number} cannot be merged: {'; '.join(found)}")
    approved = pull["reviewDecision"] == "APPROVED"
    if not approved and not is_ours(pull):
        raise LandError(f"#{number} needs your approving review; approve it on GitHub")
    if not approved and not admin:
        raise LandError(
            f"#{number} is ready, but main needs an approving review, which nobody can "
            "give their own pull request. Get one, or run this again with --admin to "
            "merge without it"
        )
    if not contains(head, main):
        return False
    # shortcut: GitHub pins the head and not the base, so a push to main in the
    # next second is only found by `landed`. A merge queue, which needs an
    # organization, would close that gap.
    if main_now() != main:
        return False
    merge_command(number, head, admin=not approved)
    return True


def landed(number: int) -> dict[str, Any]:
    """Return a merged pull request after checking that main has its commits."""
    pull: dict[str, Any] = api(f"pulls/{number}")
    head, merged = pull["head"]["sha"], pull["merge_commit_sha"]
    main = fetch(number)
    if not pull["merged_at"] or not contains(main, merged):
        raise LandError(f"main does not have #{number} yet; run this again")
    base = git("merge-base", head, merged)
    # GitHub's rebase changes the committer and so the hash, and nothing else.
    tested, there = (
        git("log", "--format=%T %an %ae %at%n%B", f"{base}..{commit}")
        for commit in (head, merged)
    )
    if tested != there:
        raise LandError(
            f"the commits of #{number} on main are not the ones that were tested. "
            "Check main, and close by hand what landed"
        )
    print(f"landed #{number} as {merged[:12]}")
    return pull


def close_originals(batch: dict[str, Any]) -> None:
    """Close the pull requests that a merged batch contains."""
    text = f"Landed in #{batch['number']}"
    for number, head in members(batch).items():
        pull = load(number)
        if pull["state"] != "OPEN" or not is_ours(pull):
            continue
        if pull["headRefOid"] != head:
            print(f"#{number} stays open: it has commits that are not in the batch")
            continue
        if all(
            comment["body"] != text for comment in pages(f"issues/{number}/comments")
        ):
            api(f"issues/{number}/comments", "POST", {"body": text})
        api(f"pulls/{number}", "PATCH", {"state": "closed"})
        print(f"closed #{number}: {text}")


def attempt(pulls: list[Pull], *, admin: bool) -> tuple[int, list[str]]:
    """Test and merge one batch. Return its number and the checks that failed."""
    for _ in range(2):
        main = fetch(*(pull["number"] for pull in pulls))
        tip = main
        for pull in pulls:
            tip = copy(pull, tip)
        number = publish(pulls, tip)
        print(f"testing {names(pulls)} in #{number}", flush=True)
        failed = wait(tip, main)
        if failed is None:
            print("main moved")
            continue
        if failed:
            return number, failed
        for pull in pulls:
            now = load(pull["number"])
            if now["headRefOid"] != pull["headRefOid"] or blockers(now):
                raise LandError(f"#{pull['number']} changed meanwhile; run this again")
        if merge(number, tip, main, admin=admin):
            return number, []
        print("main moved")
    raise LandError("main moved twice; run this again when it is quiet")


def at_fault(
    pulls: list[Pull], failures: list[dict[str, Any]], main: str
) -> list[Pull]:
    """Return the pull requests whose files the CI report names."""
    lines = [str(f["where"]) for f in failures] + [
        x for f in failures for x in f["log"]
    ]
    text = "\n".join(lines).replace("\\", "/")
    text = re.sub(r"\S*/work/workclock/workclock/|(?<![\w./-])\./", "", text)
    return [
        pull
        for pull in pulls
        if any(
            re.search(rf"(?<![\w./-]){re.escape(path)}(?![\w/-])", text)
            for path in changed(pull, main)
        )
    ]


def is_current(pull: Pull, main: str) -> bool:
    """Whether a pull request has all of main, so that its checks count."""
    current = contains(pull["headRefOid"], main)
    if not current and not is_ours(pull):
        raise LandError(
            f"#{pull['number']} is behind main. Rebase its branch, and run this again"
        )
    return current


def alone(pull: Pull, *, admin: bool) -> bool:
    """Merge a pull request itself, or return False if main is ahead of it."""
    number, head = pull["number"], pull["headRefOid"]
    main = fetch(number)
    while is_current(pull, main):
        if merge(number, head, main, admin=admin):
            landed(number)
            return True
        main = fetch(number)
    return False


def land(pulls: list[Pull], *, admin: bool) -> list[Pull]:
    """Land pull requests, and return the ones that failed."""
    groups, failures, bad = [pulls], 0, []
    while groups:
        group = groups.pop(0)
        if not group:
            continue
        if failures >= 2 and len(group) > 1:
            groups[:0] = [[pull] for pull in group]
            continue
        if len(group) == 1 and alone(group[0], admin=admin):
            continue
        number, failed = attempt(group, admin=admin)
        if not failed:
            close_originals(landed(number))
            continue
        failures += 1
        found = explain(number)["failures"]
        real = [f for f in found if f["kind"] not in ("infrastructure", "flaky")]
        print(f"#{number} failed: {', '.join(f['code'] for f in found) or failed}")
        # A failed analysis is not in the report, but it is about the code.
        if not real and "CodeQL" not in failed:
            raise LandError(
                f"no change is at fault. Rerun the failed jobs of #{number}, and "
                "then run this again"
            )
        batch = api(f"pulls/{number}")
        named = at_fault(group, real, fetch())
        close_batch(batch)
        if len(group) == 1 or len(named) == 1:
            drop = group if len(group) == 1 else named
            print(f"{names(drop)} is at fault and stays open")
            bad += drop
            groups.insert(0, [pull for pull in group if pull not in drop])
        else:
            half = len(group) // 2
            groups[:0] = [group[:half], group[half:]]
            print("the report does not name one pull request, so the batch is split")
    return bad


def start(numbers: list[int], *, admin: bool, dry_run: bool) -> int:
    """Plan and land the pull requests, and return the exit status."""
    if not rebase_allowed():
        raise LandError(
            "main does not allow rebase merging, and squashing would hide the commits"
        )
    if not dry_run:
        for batch in batches("closed"):
            if batch["merged_at"] and members(batch).keys() & set(numbers):
                if any(load(n)["state"] == "OPEN" for n in members(batch)):
                    close_originals(landed(batch["number"]))
    main = fetch(*numbers)
    pulls = [load(number) for number in numbers]
    for pull in pulls:
        if pull["state"] != "OPEN":
            print(f"#{pull['number']} is {pull['state'].lower()} already")
    pulls = [pull for pull in pulls if pull["state"] == "OPEN"]
    if len(numbers) > 1:
        kept = plan(pulls, main)
    else:
        kept = pulls
        for pull in pulls:
            if found := blockers(pull):
                raise LandError(
                    f"#{pull['number']} cannot be merged: {'; '.join(found)}"
                )
    if dry_run:
        direct = len(kept) == 1 and is_current(kept[0], main)
        how = "itself" if direct else f"as a copy on main at {main[:12]}"
        print(f"would land {names(kept)} {how}" if kept else "nothing to land")
        if kept and not admin:
            print("without an approving review, the merge needs --admin")
        return 0
    began = time.monotonic()
    bad = land(kept, admin=admin)
    minutes = (time.monotonic() - began) / 60
    print(f"landed {len(kept) - len(bad)} of {len(numbers)} in {minutes:.0f} minutes")
    return 1 if bad or len(kept) < len(pulls) else 0


def command_line() -> int:
    """Run the command that the arguments name."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("numbers", type=int, nargs="+", help=f"1 to {MOST} numbers")
    parser.add_argument("--dry-run", action="store_true", help="only print the plan")
    parser.add_argument(
        "--admin",
        action="store_true",
        help="merge your own pull requests without an approving review",
    )
    args = parser.parse_args()
    numbers = list(dict.fromkeys(args.numbers))
    if len(numbers) > MOST:
        parser.error(f"at most {MOST} pull requests")
    sys.stdout.reconfigure(encoding="utf-8")
    find_repository()
    try:
        return start(numbers, admin=args.admin, dry_run=args.dry_run)
    except LandError as reason:
        print(f"stopped: {reason}")
    except subprocess.CalledProcessError as error:
        # The command has already printed why.
        print(f"stopped: {error.cmd[0]} {error.cmd[1]} failed; run this again")
    return 1


if __name__ == "__main__":
    sys.exit(command_line())
