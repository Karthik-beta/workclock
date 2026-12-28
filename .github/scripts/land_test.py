#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks land.py in a temporary repository, with a stand-in for GitHub.

Run from the repository root: python3 .github/scripts/land_test.py
"""

import contextlib
import functools
import io
import os
import re
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).parent))
import ci_report
import land

REPOSITORY = "owner/repo"
ENGINE = "crates/workclock/src/engine.rs"
SNAPSHOT = "crates/workclock/public-api.txt"
LOG = "2026-12-28T10:00:05.1Z error: {}\n"
STEP = {
    "name": "Run uv run pytest",
    "conclusion": "failure",
    "started_at": "2026-12-28T10:00:05Z",
    "completed_at": "2026-12-28T10:00:07Z",
}


class Interrupted(BaseException):
    """The maintainer stopped the command."""


def git(*args: str, text: str = "", **env: str) -> str:
    """Run git in the bare repository that stands in for GitHub."""
    env = os.environ | {"GIT_DIR": "../github.git"} | env
    command = ["git", *args]
    out = subprocess.run(
        command, input=text.encode(), capture_output=True, check=True, env=env
    )
    return out.stdout.decode().strip()


def ref(name: str, new: str = "") -> str:
    """Read a branch or a pull request's head, or write it first."""
    # Reading the file is much faster than starting git each time.
    path = Path("../github.git/refs", name)
    if new:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(new + "\n", encoding="utf-8", newline="\n")
    return path.read_text(encoding="utf-8").strip()


@functools.cache
def paths(head: str) -> list[str]:
    """Return the files of a commit."""
    return git("ls-tree", "-r", "--name-only", head).split("\n")


def commit(parent: str, files: dict[str, str], message: str, name: str) -> str:
    """Return a new commit that writes files on top of another one."""
    index = {"GIT_INDEX_FILE": str(Path("../index").resolve())}
    git("read-tree", parent or "--empty", **index)
    for path, text in files.items():
        blob = git("hash-object", "-w", "--stdin", text=text)
        git("update-index", "--add", "--cacheinfo", f"100644,{blob},{path}", **index)
    tree = git("write-tree", **index)
    email = f"{name}@example.org"
    message += f"\n\nSigned-off-by: {name} <{email}>\n"
    who = {"GIT_AUTHOR_NAME": name, "GIT_AUTHOR_EMAIL": email}
    parents = ["-p", parent] if parent else []
    return git("commit-tree", tree, *parents, text=message, **who)


class GitHub:
    """What land.py uses of GitHub.

    The checks of a commit fail if it has both docs/a.md and docs/b.md.
    """

    def __init__(self) -> None:
        """Start with a main branch and no pull request."""
        git("init", "--bare", "--initial-branch=main", str(Path("../github.git")))
        old = "".join(f"line {n}\n" for n in range(9))
        files = {"docs/old.md": old, ENGINE: old, SNAPSHOT: "api\n"}
        ref("heads/main", commit("", files, "docs: start", "o"))
        self.pulls: dict[int, dict[str, Any]] = {}
        self.comments: dict[int, list[dict[str, str]]] = {}
        self.runs: dict[str, int] = {}
        self.methods = ["rebase"]
        self.log = "/home/runner/work/workclock/workclock/docs/b.md:3: wrong"
        self.writes = 0
        self.stop_at: int | None = None
        self.sleeps: list[Callable[[], None]] = []
        self.before_merge: Callable[[], None] = lambda: None

    def main(self) -> str:
        """Return main's commit."""
        return ref("heads/main")

    def push_main(self, path: str = "docs/other.md") -> None:
        """Let main move."""
        ref("heads/main", commit(self.main(), {path: "new\n"}, "docs: other", "o"))

    def open(self, *commits: dict[str, str], **more: Any) -> int:  # noqa: ANN401
        """Open a pull request with a commit for each group of files."""
        number = len(self.pulls) + 1
        head = self.main()
        for part, files in enumerate(commits):
            author = f"author{number}"
            head = commit(head, files, f"docs: change {number}.{part}", author)
        self.add(number, f"change-{number}", head, **more)
        return number

    def add(self, number: int, branch: str, head: str, **more: Any) -> None:  # noqa: ANN401
        """Store a pull request."""
        ref(f"heads/{branch}", head)
        self.comments[number] = []
        self.pulls[number] = {
            "title": f"docs: change {number}",
            "body": "",
            "branch": branch,
            "state": "OPEN",
            "merged": None,
            "author": "owner",
            "issues": [],
            "threads": [],
            "review": "REVIEW_REQUIRED",
            "draft": False,
            "base": "main",
            "codeql": "success",
        } | more
        self.head(number)

    def head(self, number: int) -> str:
        """Return the last commit, which a closed pull request keeps."""
        pull, name = self.pulls[number], f"pull/{number}/head"
        if pull["state"] == "OPEN":
            ref(name, ref(f"heads/{pull['branch']}"))
        return ref(name)

    def write(self) -> None:
        """Count a change, and stop the command at the chosen one."""
        self.writes += 1
        if self.writes == self.stop_at:
            raise Interrupted

    def load(self, number: int) -> dict[str, Any]:
        """Stand in for land.load."""
        pull = self.pulls[number]
        threads = [{"isResolved": resolved} for resolved in pull["threads"]]
        issues = [
            {"number": issue, "repository": {"nameWithOwner": REPOSITORY}}
            for issue in pull["issues"]
        ]
        return {
            "number": number,
            "title": pull["title"],
            "state": pull["state"],
            "isDraft": pull["draft"],
            "isCrossRepository": pull["author"] != "owner",
            "baseRefName": pull["base"],
            "headRefOid": self.head(number),
            "reviewDecision": pull["review"],
            "author": {"login": pull["author"]},
            "reviewThreads": {"totalCount": len(threads), "nodes": threads},
            "closingIssuesReferences": {"nodes": issues},
        }

    def merge(self, number: int, head: str, *, admin: bool) -> None:
        """Rebase a pull request onto main, as GitHub does."""
        self.before_merge()
        pull = self.pulls[number]
        assert head == self.head(number)
        assert admin or pull["review"] == "APPROVED"
        self.write()
        new = self.main()
        for old in git("rev-list", "--reverse", f"{new}..{head}").split():
            merge = ["merge-tree", "--write-tree", f"--merge-base={old}^", new, old]
            facts = git("show", "-s", "--format=%an%n%ae%n%aI", old).split("\n")
            keys = ("GIT_AUTHOR_NAME", "GIT_AUTHOR_EMAIL", "GIT_AUTHOR_DATE")
            env = dict(zip(keys, facts, strict=True)) | {"GIT_COMMITTER_NAME": "GitHub"}
            text = git("show", "-s", "--format=%B", old) + "\n"
            new = git("commit-tree", git(*merge), "-p", new, text=text, **env)
        ref("heads/main", new)
        git("update-ref", "-d", f"refs/heads/{pull['branch']}")
        pull |= {"state": "MERGED", "merged": new}
        self.write()

    def verdict(self, head: str) -> tuple[str, str]:
        """Return the conclusion of a commit's CI run, and its log."""
        together = {"docs/a.md", "docs/b.md"} <= set(paths(head))
        return ("failure", LOG.format(self.log)) if together else ("success", "")

    def rest(self, number: int) -> dict[str, Any]:
        """Return a pull request as the REST API describes it."""
        pull = self.pulls[number]
        return {
            "number": number,
            "state": "open" if pull["state"] == "OPEN" else "closed",
            "merged_at": pull["merged"],
            "merge_commit_sha": pull["merged"],
            "mergeable": True,
            "body": pull["body"],
            "user": {"login": pull["author"]},
            "head": {
                "ref": pull["branch"],
                "sha": self.head(number),
                "repo": {"full_name": REPOSITORY},
            },
        }

    def api(self, path: str, method: str = "GET", body: Any = None) -> Any:  # noqa: ANN401
        """Stand in for full_run.api."""
        if method != "GET":
            self.write()
            answer = self.change(path, method, body)
            self.write()
            return answer
        if path == "git/ref/heads/main":
            return {"object": {"sha": self.main()}}
        if path == "rules/branches/main":
            rule = {"parameters": {"allowed_merge_methods": self.methods}}
            return [{"type": "deletion"}, rule]
        if path.startswith("compare/"):
            return {"behind_by": 0}
        if found := re.fullmatch(r"actions/runs\?head_sha=(\w+)&.*", path):
            head = found[1]
            # The first look at a commit finds its run unfinished.
            self.runs.setdefault(head, 0)
            done = any(self.head(n) == head for n in self.pulls if n < 50)
            self.runs[head] += 1
            finished = done or self.runs[head] > 1
            run = {"id": head, "path": ".github/workflows/ci.yml", "run_attempt": 1}
            run["status"] = "completed" if finished else "in_progress"
            run["conclusion"] = self.verdict(head)[0] if finished else None
            return {"workflow_runs": [run]}
        if found := re.fullmatch(r"actions/runs/(\w+)/attempts/1/jobs.*", path):
            job = {"id": found[1], "name": "python-test", "conclusion": "failure"}
            return {"jobs": [job | {"steps": [STEP]}]}
        if re.fullmatch(r"actions/runs/(\w+)/artifacts.*", path):
            return {"artifacts": []}
        if found := re.fullmatch(r"commits/(\w+)/check-runs\?.*page=(\d+)", path):
            head, page = found.groups()
            codeql = [
                p["codeql"] for n, p in self.pulls.items() if self.head(n) == head
            ]
            rows = [("ci-ok", self.verdict(head)[0], "github-actions")]
            rows += [("CodeQL", c, "github-advanced-security") for c in codeql[:1] if c]
            checks = [
                {"id": n, "name": name, "status": "completed", "conclusion": conclusion}
                | {"app": {"slug": app}}
                for n, (name, conclusion, app) in enumerate(rows)
            ]
            return {"check_runs": checks if page == "1" else []}
        if found := re.fullmatch(r"pulls/(\d+)", path):
            return self.rest(int(found[1]))
        if found := re.fullmatch(r"issues/(\d+)/comments\?.*page=(\d+)", path):
            return self.comments[int(found[1])] if found[2] == "1" else []
        if found := re.match(r"pulls\?state=(\w+)&", path):
            rows = [self.rest(number) for number in reversed(self.pulls)]
            return [row for row in rows if row["state"] == found[1]]
        assert re.match(r"pulls(/\d+/files)?\?", path), path
        return []

    def change(self, path: str, method: str, body: Any) -> Any:  # noqa: ANN401
        """Apply a change that land.py asks for."""
        if path == "pulls":
            number = max(50, *self.pulls) + 1
            self.add(number, body["head"], ref(f"heads/{body['head']}"))
            self.pulls[number] |= {"title": body["title"], "body": body["body"]}
            return {"number": number}
        number = int(path.split("/")[1])
        if path.endswith("/comments"):
            self.comments[number].append(body)
        elif body.get("state") == "closed":
            self.head(number)
            self.pulls[number]["state"] = "CLOSED"
        else:
            self.pulls[number] |= body
        return {}

    def sleep(self, _: float) -> None:
        """Let the next planned event happen instead of waiting."""
        if self.sleeps:
            self.sleeps.pop(0)()

    def batches(self) -> list[str]:
        """Return the branch and the state of each batch, oldest first."""
        return [
            f"{pull['branch']} {pull['state']}"
            for number, pull in self.pulls.items()
            if number > 50
        ]

    def subjects(self) -> list[str]:
        """Return the titles on main after the first commit, oldest first."""
        log = git("log", "--reverse", "--format=%s", "refs/heads/main")
        return log.split("\n")[1:]


@contextlib.contextmanager
def github() -> Any:  # noqa: ANN401
    """Work in a new clone of a new repository, next to its GitHub."""
    root = Path.cwd()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as scratch:
        try:
            Path(scratch, "clone").mkdir()
            os.chdir(Path(scratch, "clone"))
            hub = GitHub()
            subprocess.run(["git", "init", "--quiet"], check=True)
            subprocess.run(["git", "remote", "add", "origin", "../github.git"])
            land.api = ci_report.api = hub.api
            land.load, land.merge_command = hub.load, hub.merge
            land.rebase_allowed = lambda: "rebase" in hub.methods
            land.time.sleep = hub.sleep
            ci_report.job_log = lambda head: hub.verdict(head)[1]
            yield hub
        finally:
            os.chdir(root)


def start(*numbers: int, admin: bool = True, dry_run: bool = False) -> tuple[int, str]:
    """Run the command, and return its exit status and what it printed."""
    out = io.StringIO()
    options = ["--admin"] * admin + ["--dry-run"] * dry_run
    sys.argv = ["land.py", *map(str, numbers), *options]
    out.reconfigure = lambda **_: None
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
        status = land.command_line()
    return status, out.getvalue()


os.environ |= {
    "GITHUB_REPOSITORY": REPOSITORY,
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_AUTHOR_DATE": "2026-12-01T10:00:00+05:30",
    "GIT_COMMITTER_DATE": "2026-12-01T10:00:00+05:30",
    "GIT_COMMITTER_NAME": "owner",
    "GIT_COMMITTER_EMAIL": "owner@example.org",
}
A, B, C = ({f"docs/{name}.md": f"{name}\n"} for name in "abc")

# Two clean pull requests: one run, every commit as it was, issues linked.
with github() as hub:
    hub.open(A, {"docs/a2.md": "2\n"}, issues=[7], title="docs: `@person` Fixes #1")
    hub.open(C)
    status, out = start(1, 2, dry_run=True)
    assert status == 0, out
    assert (hub.writes, hub.batches()) == (0, []), "a dry run changes nothing"
    assert "would land #1, #2 as a copy" in out

    # Without --admin it stops before the merge, and says why.
    status, out = start(1, 2, admin=False)
    assert status == 1
    assert "needs an approving review" in out
    assert hub.subjects() == []
    assert start(1, 2)[0] == 0
    assert hub.batches() == ["land/1-2 MERGED"], "it goes on with the same one"
    assert hub.subjects() == [
        "docs: change 1.0",
        "docs: change 1.1",
        "docs: change 2.0",
    ]
    log = git("log", "--format=%an %(trailers:key=Signed-off-by,valueonly)", "main")
    assert log.count("author1 author1 <author1@example.org>") == 2
    assert [hub.pulls[n]["state"] for n in (1, 2)] == ["CLOSED", "CLOSED"]
    assert hub.comments[1] == [{"body": "Landed in #51"}]
    text = hub.pulls[51]["body"]
    assert "`docs: @person Fixes #1`" in text
    assert "\nFixes owner/repo#7" in text
    writes = hub.writes
    assert start(1, 2)[0] == 0
    assert hub.writes == writes, "nothing is left to do"

# What a batch leaves out, and why.
with github() as hub:
    BIG = {"docs/big.md": "x\n" * 301}
    OUTSIDE = {"author": "someone"}
    CASES: list[tuple[dict[str, str], dict[str, Any], str]] = [
        (A, {}, ""),
        (B, OUTSIDE, "not the maintainer's"),
        (B, {"draft": True}, "a draft"),
        (B, {"base": "other"}, "not for main"),
        (B, {"threads": [True, False]}, "unresolved review threads"),
        (B, {"review": "CHANGES_REQUESTED"}, "asks for changes"),
        (B, {"codeql": ""}, "not finished: CodeQL"),
        (B, {"codeql": "failure"}, "not passed: CodeQL"),
        (A | B, {}, "not passed: .github/workflows/ci.yml, ci-ok"),
        (BIG, {}, "301 changed lines"),
        (A, {}, "the same files as #1"),
        ({"docs/logo.png": "\0"}, {}, "binary"),
        ({".github/workflows/ci.yml": "x\n"}, {}, "workflows"),
        ({"js/package-lock.json": "x\n"}, {}, "dependencies"),
        ({"CHANGELOG.md": "x\n"}, {}, "release files"),
        ({"SECURITY.md": "x\n"}, {}, "security settings"),
        ({SNAPSHOT: "x\n"}, {}, "public API"),
        ({"python/workclock/_schedule.py": "x\n"}, {}, "CI does not compare"),
        ({"new/file.txt": "x\n"}, {}, "does not know"),
        ({ENGINE: "x\n"}, {}, ""),
    ]
    for files, more, _ in CASES:
        hub.open(files, **more)
    hub.open({"docs/old.md": "x\n"})
    hub.push_main("docs/old.md")
    CASES.append(({}, {}, "conflicts with main"))
    TAKEN = {1, 20}
    numbers = range(1, len(CASES) + 1)
    with contextlib.redirect_stdout(io.StringIO()) as printed:
        land.plan([hub.load(number) for number in numbers], land.fetch(*numbers))
    lines = printed.getvalue().rstrip("\n").split("\n")
    for number, line, (_, _, reason) in zip(numbers, lines, CASES, strict=True):
        assert re.search(rf"#{number}\b.*{re.escape(reason)}", line), line
        assert line.startswith("take" if number in TAKEN else "leave out"), line
    try:
        start(1, 2, 3, 4, 5, 6)
        raise AssertionError("six pull requests are too many")
    except SystemExit:
        pass

# The report names the bad pull request, so the others land without it.
with github() as hub:
    for files in (A, B, C):
        hub.open(files)
    status, out = start(1, 2, 3)
    assert status == 1
    assert "#2 is at fault" in out
    assert hub.batches() == ["land/1-2-3 CLOSED", "land/1-3 MERGED"]
    assert [hub.pulls[n]["state"] for n in (1, 2, 3)] == ["CLOSED", "OPEN", "CLOSED"]
    refs = git("for-each-ref", "--format=%(refname)", "refs/heads/land")
    assert refs == "", "no batch leaves its branch"

# The report names nobody: halves, and after two failures one by one.
with github() as hub:
    for name in "abcd":
        hub.open({f"docs/{name}.md": f"{name}\n"})
    hub.log = "a test failed"
    status, out = start(1, 2, 3, 4)
    assert status == 1
    assert hub.batches() == [
        "land/1-2-3-4 CLOSED",
        "land/1-2 CLOSED",
        "land/2 CLOSED",
        "land/3 MERGED",
        "land/4 MERGED",
    ], out
    # The first was on the current main, so it merged as itself.
    states = [hub.pulls[n]["state"] for n in (1, 2, 3, 4)]
    assert states == ["MERGED", "OPEN", "CLOSED", "CLOSED"]

# A cancelled run says nothing about the changes.
with github() as hub:
    hub.open(A)
    hub.open(C)
    hub.verdict = lambda head: (
        "cancelled" if hub.head(1) != head != hub.head(2) else "success",
        "",
    )
    status, out = start(1, 2)
    assert "no change is at fault" in out
    assert hub.batches() == ["land/1-2 OPEN"]

# Main moves: the batch is updated and tested again, but only once.
for moves in (1, 2):
    with github() as hub:
        hub.open(A)
        hub.open(C)
        hub.sleeps = [hub.push_main, lambda: hub.push_main("docs/x.md")][:moves]
        status, out = start(1, 2)
        assert out.count("testing #1, #2 in #51") == 2, out
        if moves == 1:
            assert status == 0
            assert hub.subjects()[0] == "docs: other"
            tested = git("rev-parse", f"{hub.head(51)}^{{tree}}")
            assert tested == git("rev-parse", "main^{tree}"), "main has what was tested"
        else:
            assert "main moved twice" in out
            assert hub.pulls[51]["state"] == "OPEN"

# Main moves in the moment before the merge: it says so and closes nothing.
with github() as hub:
    hub.open(A)
    hub.open(C)
    hub.before_merge = hub.push_main
    status, out = start(1, 2)
    assert "not the ones that were tested" in out
    assert hub.pulls[1]["state"] == "OPEN"

# An original that gets a commit during the run stops the merge.
with github() as hub:
    hub.open(A)
    hub.open(C)

    def push() -> None:
        """Add a commit to the first pull request."""
        head = commit(hub.head(1), {"docs/d.md": "d\n"}, "docs: later", "author1")
        ref("heads/change-1", head)

    hub.sleeps = [push]
    status, out = start(1, 2)
    assert "#1 changed meanwhile" in out
    assert hub.subjects() == []
    assert start(1, 2)[0] == 0
    assert "docs: later" in hub.subjects()

# One pull request: as itself on the current main, whoever wrote it.
with github() as hub:
    hub.open(A, author="someone")
    hub.open(B, author="someone")
    hub.open(C)
    assert "#1 needs your approving review" in start(1)[1], "--admin is for own ones"
    hub.pulls[1]["review"] = "APPROVED"
    assert start(1, admin=False)[0] == 0
    assert hub.pulls[1]["state"] == "MERGED"
    for dry_run in (True, False):
        assert "#2 is behind main" in start(2, dry_run=dry_run)[1]
    assert (hub.pulls[2]["state"], hub.batches()) == ("OPEN", [])
    assert "needs an approving review" in start(3, admin=False)[1]
    assert start(3)[0] == 0
    assert hub.batches() == ["land/3 MERGED"]

with github() as hub:
    hub.open(A)
    hub.methods = ["squash"]
    assert "squashing would hide" in start(1)[1]

# Stopped before or after any change, the same command finishes the work, and
# nothing happens twice. Commits have the same hashes in every repository here,
# so what git says about them is asked once.
READS = {"diff", "log", "ls-tree", "merge-base", "rev-list", "rev-parse"}
uncached, cached = land.git, functools.cache(land.git)
land.git = lambda *args: (cached if args[0] in READS else uncached)(*args)
stop, finished = 0, False
while not finished:
    stop += 1
    with github() as hub:
        for files in (A, B, C):
            hub.open(files)
        hub.stop_at = stop
        try:
            start(1, 2, 3)
            finished = True
        except Interrupted:
            start(1, 2, 3)
        assert hub.subjects() == ["docs: change 1.0", "docs: change 3.0"], stop
        states = [hub.pulls[n]["state"] for n in (1, 2, 3)]
        assert states == ["CLOSED", "OPEN", "CLOSED"], f"{stop}: {states}"
        assert [len(hub.comments[n]) for n in (1, 2, 3)] == [1, 0, 1], stop
        assert not [b for b in hub.batches() if b.endswith("OPEN")], stop
        tested = [b for b in hub.batches() if b.startswith("land/1-2-3 ")]
        assert len(tested) == 1, f"{stop}: the failed batch ran again"
assert stop > 10

print(f"land: ok, also when stopped at each of {stop - 1} moments")
