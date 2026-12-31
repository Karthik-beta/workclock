#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks pr_bot.py against a stand-in for the GitHub API.

Run from the repository root: python3 .github/scripts/pr_bot_test.py
"""

import contextlib
import io
import os
import re
import subprocess
import sys
import tempfile
from datetime import timedelta
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).parent))
import ci_report
import pr_bot
from pr_bot import BOT, MARKER, when

os.environ |= {"GITHUB_REPOSITORY": "o/r", "GITHUB_REPOSITORY_OWNER": "owner"}
EVIL = "@everyone o/x#1 </pre> `$(id)` ::error:: http://evil.example"
OPENED = "2027-02-01T10:00:00Z"
SOON = when(OPENED) + timedelta(hours=1)
LATER = when(OPENED) + timedelta(hours=49)
MERGE = {"merged_at": "2027-02-02T10:00:00Z", "closed_at": "2027-02-02T10:00:00Z"}


def person(login: str = EVIL, kind: str = "User", association: str = "NONE") -> Any:  # noqa: ANN401
    """Return the fields that say who wrote an item."""
    return {
        "user": {"login": login, "type": kind},
        "author_association": association,
    }


OWNER = person("owner", association="OWNER")


def pull(number: int = 5, **more: Any) -> dict[str, Any]:  # noqa: ANN401
    """Return a pull request in which every text is hostile."""
    return {
        "number": number,
        "title": EVIL,
        "body": EVIL,
        "labels": [{"name": EVIL}],
        "head": {"sha": "abc", "ref": EVIL, "label": EVIL},
        "locked": False,
        "created_at": OPENED,
        "closed_at": None,
        "merged_at": None,
        "merge_commit_sha": "def",
        **person(),
        **more,
    }


class GitHub:
    """Answers the API calls of the bot, and keeps what it writes."""

    def __init__(self, *pulls: dict[str, Any]) -> None:
        """Start with these pull requests and nothing else."""
        self.comments: list[dict[str, Any]] = []
        self.writes: list[tuple[str, str]] = []
        self.lists: dict[str, list[Any]] = {"pulls": list(pulls)}
        self.runs: list[dict[str, Any]] = []
        self.jobs: list[dict[str, Any]] = []
        self.contains = "diverged"
        self.added = "2027-01-01T00:00:00Z"
        ci_report.api = pr_bot.api = self.api

    def ci(self, conclusion: str | None, job: str = "", step: str = "") -> None:
        """Add a newer CI run, with one failed job if it has a name."""
        self.runs.insert(
            0,
            {
                "id": 7,
                "run_attempt": 1,
                "path": ".github/workflows/ci.yml",
                "status": "completed" if conclusion else "in_progress",
                "conclusion": conclusion,
            },
        )
        failed = {"name": step, "conclusion": "failure", "started_at": None}
        self.jobs = [
            {"id": 1, "name": job, "conclusion": "failure", "steps": [failed]},
        ]

    def api(self, path: str, method: str = "GET", body: Any = None) -> Any:  # noqa: ANN401
        """Answer one call."""
        if method != "GET":
            self.writes.append((method, path))
            if method == "PATCH":
                self.comments[0]["body"] = body["body"]
            elif path.endswith("/comments"):
                # GitHub can return other line ends than it was given.
                text = body["body"].replace("\n", "\r\n")
                mine = person(BOT, "Bot")
                self.comments.insert(0, {"id": 9, "body": text, **mine})
            return {}
        path, _, query = path.partition("?")
        if path == "stargazers":
            # GitHub shows the list to collaborators only, and the bot is none.
            raise subprocess.CalledProcessError(1, "gh")
        if path == "commits":
            return [{"commit": {"committer": {"date": self.added}}}]
        if path == "actions/runs":
            return {"workflow_runs": self.runs}
        if path.startswith("actions/runs/"):
            return {"jobs": self.jobs}
        if path.startswith("compare/main..."):
            return {"merge_base_commit": {"sha": "0123456789abcdef"}}
        if path.startswith("compare/"):
            return {"status": self.contains}
        if "&page=1" not in f"&{query}":
            return []
        return self.comments if "/comments" in path else self.lists.get(path, [])

    def visit(self, now: Any = SOON, *, live: bool = True) -> str:  # noqa: ANN401
        """Update the first pull request and return the comment it has."""
        shown = pr_bot.update(self.lists["pulls"][0], now, live=live)
        text = self.comments[0]["body"].replace("\r\n", "\n") if live else shown
        # Nothing that others wrote gets out, and nobody is mentioned.
        assert not re.search(r"@|evil|::|\$\(|</|#\d", text), text
        assert text.count("```sh") <= 1
        return text


# A first pull request gets one comment; the same state writes nothing more.
hub = GitHub(pull())
text = hub.visit()
assert pr_bot.FIRST[5] in text
assert "A maintainer will reply by 3 February 2027, 10:00 UTC." in text
hub.visit()
assert hub.writes == [("POST", "issues/5/comments")]

# Everything that changes later edits that comment, and asks one thing at most.
for conclusion, job, step, expected in [
    ("action_required", "", "", pr_bot.NEEDS_APPROVAL),
    ("failure", "lint", "Commits are signed off under the DCO", pr_bot.SIGN_OFF),
    ("failure", "lint", "Run cargo fmt --all --check", "cargo fmt --all"),
    ("failure", "lint", "A human has read the change", "git rm HUMAN-CHECK.md &&"),
    ("failure", "python-test (x)", "Run uv run pytest", "uv run pytest"),
    ("failure", "lint", "Run zizmor .github/", pr_bot.OURS),
    ("failure", "wasm", "Set up job", pr_bot.OURS),
    ("failure", EVIL, EVIL, pr_bot.OURS),
    ("success", "", "", pr_bot.PASSED),
]:
    hub.ci(conclusion, job, step)
    assert expected in hub.visit(), (job, step)
hub.ci("failure", "lint", "Commits are signed off under the DCO")
hub.jobs += [{**hub.jobs[0], "name": "wasm"}]
assert "git rebase --signoff 0123456789ab &&" in hub.visit()
assert pr_bot.TESTS_HELP not in hub.visit()
# A newer run has not finished, or was cancelled, so there is nothing to ask.
for conclusion in (None, "cancelled"):
    hub.ci(conclusion)
    assert "```" not in hub.visit()
assert {method for method, _ in hub.writes[1:]} == {"PATCH"}
assert len(hub.comments) == 1

# After 48 hours it says so, and assigns the maintainer once.
assert "Sorry" in hub.visit(LATER)
hub.ci("success")
hub.visit(LATER)
assert [w for w in hub.writes if "assignees" in w[1]] == [
    ("POST", "issues/5/assignees")
]
# Only a maintainer's answer counts: not a bot's, nor another contributor's.
for other in (person("coderabbitai[bot]", "Bot"), person("someone")):
    hub.comments.append({"id": 2, "body": EVIL, **other})
    assert "Sorry" in hub.visit(LATER)
hub.lists["pulls/5/reviews"] = [{"body": EVIL, **OWNER}]
text = hub.visit(LATER)
assert "reply" not in text
assert "Sorry" not in text

# After the merge it thanks them, and names the release that has the change.
hub.lists["pulls"][0] |= MERGE
assert pr_bot.MERGED in hub.visit(LATER)
assert "release" not in hub.visit(LATER)
hub.lists["pulls/5/files"] = [{"filename": "changelog.d/a.added.md"}]
assert pr_bot.NEXT_RELEASE in hub.visit(LATER)
hub.lists["releases"] = [
    {"tag_name": tag, "draft": False, "published_at": f"2027-0{month}-01T00:00:00Z"}
    for tag, month in [
        ("v0.9.0", 4),
        ("v0.8.0", 3),
        (f"v0.7.9-{EVIL}", 3),
        ("v0.7.0", 1),
    ]
]
assert pr_bot.NEXT_RELEASE in hub.visit(LATER)
hub.contains = "ahead"
page = "https://github.com/o/r/releases/tag/v0.8.0"
assert f"in [workclock 0.8.0]({page})." in hub.visit(LATER)
count = len(hub.writes)
hub.contains = "diverged"
hub.visit(LATER)
assert len(hub.writes) == count
assert hub.writes.count(("POST", "issues/5/comments")) == 1

# A returning contributor, and someone who copies the marker.
hub = GitHub(pull(**person(association="CONTRIBUTOR")))
hub.comments = [{"id": 3, "body": MARKER, **person("someone")}]
assert pr_bot.AGAIN[5] in hub.visit()
assert hub.writes == [("POST", "issues/5/comments")]

# The thanks for a first pull request ask for a star. The number of the
# pull request picks the wording, which then stays the same.
LINK = "](https://github.com/o/r)"
asked = set()
for number in range(len(pr_bot.STARS)):
    hub = GitHub(pull(number))
    assert LINK not in hub.visit()
    hub.lists["pulls"][0] |= MERGE
    text = hub.visit(LATER)
    assert text.count(LINK) == 1, text
    asked.add(text)
    count = len(hub.writes)
    hub.visit(LATER)
    assert len(hub.writes) == count
assert len(asked) == len(pr_bot.STARS)
# It takes no for an answer: it doesn't ask on a later pull request.
hub = GitHub(pull(**person(association="CONTRIBUTOR")))
hub.visit()
hub.lists["pulls"][0] |= MERGE
assert LINK not in hub.visit(LATER)

# A welcome that an older version of the bot wrote still counts as the first.
hub = GitHub(pull(**MERGE))
old = "Thank you for your pull request, and welcome to workclock!"
hub.comments = [{"id": 9, "body": f"{MARKER}\n\n{old}", **person(BOT, "Bot")}]
assert LINK in hub.visit(LATER)

# Every line gets used, and none hides a fact or says what the code looks for.
LISTS = (pr_bot.FIRST, pr_bot.AGAIN, pr_bot.CHEERS, pr_bot.PARTY, pr_bot.FOOTERS)
for lines in LISTS:
    assert len(set(lines)) == len(lines)
    for line in lines:
        assert (pr_bot.WELCOME in line.lower()) == (lines is pr_bot.FIRST), line
        assert not re.search(r"[{}]|sorry|release|reply|https?:", line, re.I), line
for number in range(max(map(len, LISTS))):
    for association, greetings in (
        ("NONE", pr_bot.FIRST),
        ("CONTRIBUTOR", pr_bot.AGAIN),
    ):
        hub = GitHub(pull(number, **person(association=association)))
        hub.ci("success")
        text = hub.visit()
        assert pr_bot.pick(hub.lists["pulls"][0], greetings) in text
        assert pr_bot.PASSED in text
        assert "A maintainer will reply by 3 February 2027, 10:00 UTC." in text
        assert pr_bot.BOT_HERE in text
        hub.lists["pulls"][0] |= MERGE
        assert pr_bot.MERGED in hub.visit(LATER)

# These pull requests are none of its business.
NOT_OURS = [
    pull(1, **OWNER),
    pull(2, **person("colleague", association="COLLABORATOR")),
    pull(3, **person("dependabot[bot]", "Bot")),
    pull(4, **person("coderabbitai[bot]", "Bot")),
    pull(6, user=None),
    pull(7, locked=True),
    pull(8, closed_at="2027-02-02T10:00:00Z"),
]
hub = GitHub(pull(), *NOT_OURS)
assert [p["number"] for p in pr_bot.watched(when(OPENED))] == [5]


def run(since: str) -> tuple[list[tuple[str, str]], str]:
    """Run the whole bot, and return what it wrote and its summary."""
    # GitHub would show the warnings of this test on every run.
    with (
        tempfile.TemporaryDirectory() as scratch,
        contextlib.redirect_stdout(io.StringIO()),
    ):
        summary = Path(scratch, "summary.md")
        os.environ |= {"BOT_SINCE": since, "GITHUB_STEP_SUMMARY": str(summary)}
        assert pr_bot.main() == 0
        return hub.writes, summary.read_text(encoding="utf-8")


class Clock(pr_bot.datetime):
    """A clock that stands still."""

    @classmethod
    def now(cls, tz: Any = None) -> Any:  # noqa: ANN401
        """Return an hour after the pull request was opened."""
        return SOON


pr_bot.datetime = Clock
# Without a valid date it only shows what it would write.
for since in ("", "live", "2027-1-1", "2027-02-01; id"):
    writes, summary = run(since)
    assert not writes
    assert "Not sent" in summary
    assert "#5" in summary
# It leaves alone what is older than the date, or than the bot itself.
assert not run("2027-02-02")[0]
hub.added = "2027-02-01T10:00:01Z"
assert not run("2020-01-01")[0]
hub.added = "2027-01-01T00:00:00Z"
assert run("2027-02-01")[0] == [("POST", "issues/5/comments")]
assert len(run("2027-02-01")[0]) == 1

# The job that can write never checks out or downloads what a pull request made.
workflow = Path(".github/workflows/pr-bot.yml").read_text(encoding="utf-8")
code = re.sub(r"^\s*#.*$", "", workflow, flags=re.MULTILINE)
for word in ("pull_request", "workflow_run", "issue_comment", "artifact", "ref:"):
    assert word not in code, word
assert re.findall(r"[\w-]+: write", code) == ["pull-requests: write"]

print("pr bot: ok")
