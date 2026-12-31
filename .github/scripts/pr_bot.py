#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Keeps one comment on each pull request from an outside contributor.

The comment welcomes them, says when a maintainer replies, gives the command for
one failed check at a time, and thanks them after the merge. The thanks for a
first pull request ask for a star. The bot edits it as things change. It
never closes, labels or fails anything.

Titles, names, logs and files come from anyone, so none of them gets into a
comment: every message is written here, and only dates, numbers, commit hashes
and release versions are filled in.
"""

import html
import os
import re
import subprocess
import sys
from collections.abc import Iterator
from datetime import UTC, date, datetime, time, timedelta
from typing import Any

from ci_report import CHECKS, files, pages, run_failures
from full_run import api

MARKER = "<!-- workclock-pr-bot -->"
BOT = "github-actions[bot]"
OUTSIDERS = {"FIRST_TIMER", "FIRST_TIME_CONTRIBUTOR", "CONTRIBUTOR", "NONE"}
REPLY_WITHIN = timedelta(hours=48)
# Older pull requests are left as they are, which also bounds the API calls.
WATCHED = timedelta(days=90)

# The number of the pull request picks one line from each list. Facts and requests
# always read the same, and nothing jokes about a failed check or a late reply.

# In every line of FIRST: it tells star() that the pull request was the first.
WELCOME = "welcome to workclock"
FIRST = [
    "Hello, and welcome to workclock! The library only counts business hours, but "
    "good ideas are welcome at any hour.",
    "Welcome to workclock! Somewhere a time zone just got nervous, because one more "
    "person is watching it.",
    'Welcome to workclock, where "it works on my machine" is always followed by "in '
    'which time zone?"',
    "A new face! Welcome to workclock. Pull up a chair, the argument about daylight "
    "saving time has only been going since 1916.",
    "Welcome to workclock! You saw a project about time zones and didn't run away. We"
    " like you already.",
    "You've clocked in! Welcome to workclock. There are no timesheets here, and the "
    "company is good.",
    "Welcome to workclock! Your first pull request is right on time, whatever time it"
    " is where you are.",
    "Hi there, and welcome to workclock! This project has strong opinions about 2:30 "
    "in the morning. We'd love to hear yours.",
    "Welcome to workclock! It's your first day, there is no dress code, and you have "
    "already done the useful part.",
    "Welcome to workclock! We were counting the business hours until someone new "
    "joined in, and the count just reached zero.",
    "Knock, knock? Come in, it's open source. Welcome to workclock!",
    "Welcome to workclock! One line or a thousand, this is now partly your project "
    "too. Questions and half-formed ideas are as welcome as code.",
    "Welcome to workclock! Coffee is self-service, the clocks are mostly right, and "
    "nobody here will laugh at a question.",
]
AGAIN = [
    "You came back! The clocks missed you.",
    "Look who's clocking in again. Good to see you!",
    "Welcome back! Your chair is still warm.",
    "Another one from you? This is turning into a regular shift, and we're not "
    "complaining.",
    "Good to see you again! We kept your favourite time zone just as you left it.",
    "Back for more! Once is a visit, twice is a habit, and it's a habit we fully "
    "support.",
    "The night shift, the day shift and now your shift. Good to have you back!",
    "Hello again! At this rate you'll need your own entry in the time zone database.",
    "A familiar face! What did you find this time?",
    "Welcome back! You know where everything is, so tell us if we've left something "
    "in a silly place.",
    "It's you! Seeing a name we know is the best part of this bot's day.",
]
BOT_HERE = "I'm a bot."
FOOTERS = [
    "I keep this one comment up to date and don't post others.",
    "This is my only comment. I just keep editing it, like a nervous novelist.",
    "One comment is all I get, so I keep it up to date.",
    "I'll update this comment instead of filling your inbox. You're welcome, inbox.",
    "I only ever write this one comment, and I update it when something changes. The "
    "humans do the rest of the talking.",
    "I live in this one comment and tidy it when things change. It's small, but it's "
    "home.",
    "I never sleep, but I do stay in this one comment and keep it current.",
]
PROMISE = "A maintainer will reply by {by}."
LATE = (
    "A maintainer should have replied by {by} and hasn't yet. Sorry, that is our "
    "delay and not yours. I have reminded them."
)
NEEDS_APPROVAL = (
    "The checks start once a maintainer allows them, which GitHub asks for with new "
    "contributors. There is nothing you need to do."
)
PASSED = "The checks pass."
CHEERS = [
    "The clocks nodded in agreement, all at slightly different times.",
    "Green looks good on you.",
    "Somewhere in a data centre, a small green light is very proud of you.",
    "We looked for something to complain about and came back with nothing.",
    "The machines have no further questions. Humans may still have some.",
    "They all agreed with each other, which is more than most meetings manage.",
    "The robots are happy, and they are hard to please.",
    "All green, like a calendar with no meetings in it.",
    "If this were a meeting, it would have ended early.",
]
OURS = (
    "A check failed. A maintainer will look into it, and you don't need to do anything."
)
MERGED = "This is merged!"
PARTY = [
    "Your name is in the project's history now, and no clock change can move it.",
    "Somebody's day will be easier because of you. They'll never know, but we do.",
    "Take the rest of the day off. We checked, and it counts as working time.",
    "That's a wrap! If anything else looked odd while you were in there, we'd love to"
    " hear about it.",
    "You can clock out now. Or don't, there is always another time zone to annoy.",
    "It took a maintainer, some robots and you, and you did the hard part.",
    "This project is a little better than it was yesterday, in every time zone.",
    "Tell a friend, tell a clock, tell that colleague who still adds eight hours by "
    "hand.",
    "What should we fix next? You've seen the inside now, so your opinion counts "
    "double.",
    "Good work outlasts daylight saving time. We hope.",
    "Thank you for spending some of your own hours on everyone else's.",
    "High five! Imagine a small robot arm, slightly too slow, but sincere.",
    "If you ever want company on a bigger idea, open an issue and think out loud. "
    "That's how the good ones start.",
    "The clocks have been informed, and they've promised to behave.",
]
NEXT_RELEASE = "Your change will be in the next release."
RELEASED = "Your change is in [workclock {version}]({url})."
STARS = [
    "We can work out the business hours between any two moments, except between now"
    " and [your star]({url}).",
    "Our night shift is short of [stars]({url}). You would think that is where "
    "they'd be.",
    "This bot gets no weekends, no lunch break and no salary. It does accept "
    "[stars]({url}).",
    "Astronomers need a telescope to find a new star. You only need [this "
    "button]({url}).",
    "Daylight saving time takes an hour from you every spring. [A star]({url}) "
    "takes a second, and you can have it back.",
    "Your change got past the tests, the linter and a human. [The star "
    "button]({url}) is much less strict.",
    "Legend has it that every [star]({url}) gives one time zone bug the day off.",
    "Stars work nights, weekends and public holidays, and never ask for overtime. "
    "[Hire one]({url})?",
    "Estimated time to [star workclock]({url}): one business second. We checked, "
    "and there are no holidays in the way.",
    "The sun is a star, and it keeps terrible office hours. [Yours]({url}) could do"
    " better.",
    "There is no deadline for [leaving a star]({url}). For a project about "
    "deadlines, that is a grand gesture.",
    "It is always business hours somewhere, and [the star button]({url}) is open "
    "there too.",
]

SIGN_OFF = (
    "One thing is missing: a sign-off line on each commit, which says that you may "
    "contribute the change. This adds it:"
)
SIGN_OFF_HELP = "If that gives you trouble, ask here and a maintainer will help."
FORMAT = "The {language} code needs formatting. This does it:"
FORMAT_HELP = "If you'd rather not, say so here and a maintainer will do it."
TESTS = "The {language} tests don't pass yet. This runs them on your machine:"
TESTS_HELP = "If the reason isn't clear, ask here and a maintainer will help."
HUMAN = (
    "One step is left for you, the person: read the change, do what HUMAN-CHECK.md "
    "asks, then delete the file. This deletes it:"
)
HUMAN_COMMAND = (
    "git rm HUMAN-CHECK.md && git commit --amend --no-edit && "
    "git push --force-with-lease"
)
HUMAN_HELP = "If part of the change is unclear to you, ask here and we'll explain."

COMMANDS = {check.code: check.reproduce for check in CHECKS}
# What to ask for a failed check, the most useful first. A maintainer looks into
# any other.
ASKS = {
    "DCO-001": (SIGN_OFF, "", SIGN_OFF_HELP),
    "RUST-001": (TESTS.format(language="Rust"), COMMANDS["RUST-001"], TESTS_HELP),
    "PYTHON-001": (TESTS.format(language="Python"), COMMANDS["PYTHON-001"], TESTS_HELP),
    "JS-001": (TESTS.format(language="JavaScript"), COMMANDS["JS-001"], TESTS_HELP),
    "FMT-001": (FORMAT.format(language="Rust"), "cargo fmt --all", FORMAT_HELP),
    "RUFF-002": (FORMAT.format(language="Python"), "uvx ruff format", FORMAT_HELP),
    "HUMAN-001": (HUMAN, HUMAN_COMMAND, HUMAN_HELP),
}


def pick(pr: dict[str, Any], lines: list[str]) -> str:
    """Return the same line for a pull request every time."""
    return lines[pr["number"] % len(lines)]


def when(stamp: str) -> datetime:
    """Return the time in an API answer."""
    return datetime.fromisoformat(stamp)


def outsider(item: dict[str, Any]) -> bool:
    """Whether a person outside the project wrote the pull request or comment."""
    user = item["user"]  # None for a deleted account.
    return bool(
        user
        and user["type"] == "User"
        and user["login"] != os.environ["GITHUB_REPOSITORY_OWNER"]
        and item["author_association"] in OUTSIDERS
    )


def maintainer(item: dict[str, Any]) -> bool:
    """Whether a maintainer, and not a bot, wrote the comment or review."""
    user = item["user"]
    return bool(user and user["type"] == "User" and not outsider(item))


def checks(pr: dict[str, Any]) -> str:
    """Return what to say about the CI run of the pull request's last commit."""
    head = pr["head"]["sha"]
    runs = api(f"actions/runs?head_sha={head}&event=pull_request&per_page=100")
    ours = (r for r in runs["workflow_runs"] if r["path"] == ".github/workflows/ci.yml")
    run = next(ours, None)  # The newest.
    if run is None or run["status"] != "completed":
        return ""
    if run["conclusion"] == "action_required":
        return NEEDS_APPROVAL
    if run["conclusion"] == "success":
        return f"{PASSED} {pick(pr, CHEERS)}"
    if run["conclusion"] != "failure":
        return ""
    failures = run_failures(run, logs=False)
    codes = {found["code"] for found in failures if found["kind"] in ("rule", "test")}
    code = next((code for code in ASKS if code in codes), None)
    if code is None:
        return OURS
    ask, command, help_offered = ASKS[code]
    if code == "DCO-001":
        base = api(f"compare/main...{head}")["merge_base_commit"]["sha"]
        command = f"git rebase --signoff {base[:12]} && git push --force-with-lease"
    return f"{ask}\n\n```sh\n{command}\n```\n\n{help_offered}".rstrip()


def release_of(pr: dict[str, Any]) -> str:
    """Say which release has a merged change, if users notice the change."""
    if not any(name.startswith("changelog.d/") for name in files(pr["number"])):
        return ""
    for release in sorted(pages("releases"), key=lambda r: r["published_at"] or ""):
        tag = release["tag_name"]
        if (
            release["draft"]
            or not re.fullmatch(r"v\d+\.\d+\.\d+", tag)
            or when(release["published_at"]) < when(pr["merged_at"])
        ):
            continue
        status = api(f"compare/{pr['merge_commit_sha']}...{tag}")["status"]
        if status in ("ahead", "identical"):
            page = f"https://github.com/{os.environ['GITHUB_REPOSITORY']}/releases/tag"
            return RELEASED.format(version=tag[1:], url=f"{page}/{tag}")
    return NEXT_RELEASE


def star(pr: dict[str, Any], old: str) -> str:
    """Ask for a star after a first pull request."""
    url = f"https://github.com/{os.environ['GITHUB_REPOSITORY']}"
    # GitHub no longer says after the merge that it was the first, but the
    # comment does. Only collaborators can list the stars, so the bot can't check
    # for one.
    if WELCOME not in old.lower() and f"]({url})" not in old:
        return ""
    return pick(pr, STARS).format(url=url)


def message(
    pr: dict[str, Any], comments: list[dict[str, Any]], old: str, now: datetime
) -> str:
    """Return the whole comment that the pull request should have."""
    if pr["merged_at"]:
        parts = [f"{MERGED} {pick(pr, PARTY)}", release_of(pr), star(pr, old)]
    else:
        due = when(pr["created_at"]) + REPLY_WITHIN
        by = f"{due.day} {due:%B %Y, %H:%M} UTC"
        reply = (LATE if now > due else PROMISE).format(by=by)
        if any(map(maintainer, [*comments, *pages(f"pulls/{pr['number']}/reviews")])):
            reply = ""
        first = pr["author_association"] != "CONTRIBUTOR"
        parts = [pick(pr, FIRST if first else AGAIN), checks(pr), reply]
    return "\n\n".join(
        [MARKER, *filter(None, parts), f"{BOT_HERE} {pick(pr, FOOTERS)}"]
    )


def watched(since: datetime) -> Iterator[dict[str, Any]]:
    """Return the open and merged pull requests of outsiders since a time."""
    for pr in pages("pulls?state=all&sort=created&direction=desc"):
        if when(pr["created_at"]) < since:
            return
        if (
            outsider(pr)
            and not pr["locked"]
            and (pr["merged_at"] or not pr["closed_at"])
        ):
            yield pr


def update(pr: dict[str, Any], now: datetime, *, live: bool) -> str:
    """Write or edit the comment, and return what changed."""
    path = f"issues/{pr['number']}"
    comments = list(pages(f"{path}/comments"))
    # Anyone can write the marker, so the author counts too.
    ours = [
        comment
        for comment in comments
        if (comment["user"] or {}).get("login") == BOT
        and comment["body"].startswith(MARKER)
    ]
    old = ours[0]["body"].replace("\r\n", "\n").strip() if ours else ""
    # Once it names the release, there is nothing more to say.
    if RELEASED.split("{")[0] in old:
        return ""
    new = message(pr, comments, old, now)
    if new == old:
        return ""
    late = LATE.split("{")[0]
    remind = late in new and late not in old
    if live:
        if remind:
            # An edited comment notifies nobody, and an assignment does.
            owner = os.environ["GITHUB_REPOSITORY_OWNER"]
            api(f"{path}/assignees", "POST", {"assignees": [owner]})
        if ours:
            api(f"issues/comments/{ours[0]['id']}", "PATCH", {"body": new})
        else:
            api(f"{path}/comments", "POST", {"body": new})
    return new + ("\n\n(and assigns the maintainer)" if remind else "")


def main() -> int:
    """Go through the pull requests once."""
    now = datetime.now(UTC)
    day = os.environ.get("BOT_SINCE", "")
    live = bool(re.fullmatch(r"\d{4}-\d\d-\d\d", day))
    if day and not live:
        print("::warning::BOT_SINCE is not a date like 2027-01-31, so nothing is sent")
    since = now - WATCHED
    if live:
        # Whatever the date says, nothing older than the bot itself.
        added = api("commits?sha=main&path=.github/scripts/pr_bot.py&per_page=100")[-1]
        since = max(
            since,
            datetime.combine(date.fromisoformat(day), time(), UTC),
            when(added["commit"]["committer"]["date"]),
        )
    failed = False
    summary = f"{'Written' if live else 'Not sent, only shown'}:\n"
    for pr in watched(since):
        try:
            if text := update(pr, now, live=live):
                summary += f"\n#{pr['number']}\n<pre>{html.escape(text)}</pre>\n"
        except (subprocess.CalledProcessError, KeyError, ValueError) as error:
            # One pull request must not keep the others waiting.
            print(f"::warning::#{pr['number']}: {type(error).__name__}")
            failed = True
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as output:
        output.write(summary)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
