#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Writes a welcome and a thank-you on each pull request from an outsider.

The welcome says when a maintainer replies and gives the command for one failed
check at a time. The bot edits it as things change. The thank-you after the merge
is a comment of its own, because GitHub sends no notification for an edit. Both
can ask for a star, but only somebody whose public stars don't include this
project. The bot never closes, labels or fails anything.

Titles, names, logs and files come from anyone, so none of them gets into a
comment: every message is written here, and only dates, numbers, commit hashes
and release versions are filled in.
"""

import html
import json
import os
import re
import subprocess
import sys
from collections.abc import Iterator
from datetime import UTC, date, datetime, time, timedelta
from fnmatch import fnmatchcase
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
    "I keep this comment up to date instead of posting a new one for every push.",
    "I just keep editing this comment, like a nervous novelist.",
    "I update this comment instead of filling your inbox. You're welcome, inbox.",
    "I edit this comment when something changes. The humans do the other talking.",
    "I live in this comment and tidy it when things change. It's small, but it's home.",
    "I never sleep, but I do keep this comment current.",
    "I say hello, I say thank you, and in between I only edit this comment.",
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

# What the star request after a merge starts with: something true about this pull
# request.
WEEKEND = [
    "Merged on a {day}. workclock doesn't count those as working days, but we noticed.",
    "A {day} merge! Officially zero business hours, unofficially much appreciated.",
    "It was {day} in UTC when this went in, so by our own rules it took no working "
    "time at all.",
]
WEEKDAY = [
    "Merged on a {day}, and it was business hours somewhere.",
    "{day}s are better with a merge in them.",
    "For the record, it was {day} in UTC, and a good one.",
    "Another {day}, another clock that behaves a little better.",
]
QUICK = [
    "From opened to merged in {took}. Some meetings take longer.",
    "Opened to merged in {took}, and nobody had to schedule a call.",
    "This took {took} from start to merge, nights and lunch breaks included.",
]
# The first row with a pattern that matches a changed file wins.
AREAS = [
    (
        "crates/workclock/src/*",
        [
            "Your work is in the engine now, so every language we support gets it.",
            "The borrow checker let you through, and it doesn't do that for just "
            "anyone.",
        ],
    ),
    (
        "python/* crates/workclock-py/* tests/python/* examples/python/*",
        [
            "Somewhere a Python developer is about to not write their own timedelta "
            "loop.",
            "Python has batteries included, and you just charged one.",
        ],
    ),
    (
        "js/* crates/workclock-wasm/*",
        [
            "Everyone who has ever fought JavaScript's Date object owes you one.",
            "In JavaScript, January is month 0. You came to help anyway.",
        ],
    ),
    (
        "dotnet/* ruby/* java/* crates/workclock-ffi/*",
        [
            "One engine, many languages, and one more person who knows how they fit.",
        ],
    ),
    (
        "website/*",
        [
            "The website looks better already. Websites never say thank you, so we do.",
        ],
    ),
    (
        "*.md",
        [
            "Good docs save people more hours than we can count, and counting hours "
            "is our whole job.",
            "Someone will read what you wrote at 2 in the morning and be grateful.",
        ],
    ),
]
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
    "You have code in this project now. [Starring it]({url}) is technically "
    "supporting your own work, and we think that's healthy.",
    "Other people find workclock through [its stars]({url}), and then they find "
    "what you made.",
    "If a friend had built this, you'd [give it a star]({url}). Good news: you did, "
    "partly.",
    "Sailors used stars to tell the time. We'd use [yours]({url}) mostly to feel "
    "good about ourselves.",
    "There is one button we can't press for you, and it's [this one]({url}).",
    "A clock has twelve numbers and no feelings. The maintainer has feelings, and "
    "[a star]({url}) helps.",
    "We don't have stickers. We do have [a star button]({url}), and you've earned "
    "the right to press it.",
    "Leap seconds are being retired. [Your star]({url}) could have the free slot.",
    "Next time you need to find this project again, [a star]({url}) works better "
    "than 40 open tabs.",
    "Every project has a wish list. Ours says: fewer time zones, or [one more "
    "star]({url}). Only one of those is realistic.",
    "Ask the clock when it's a good time to [leave a star]({url}). It says now. It "
    "always says now.",
    "[A star]({url}) weighs nothing, needs no tests and has never caused a merge "
    "conflict.",
    "The robots want to give you a medal, but they only have [a star "
    "button]({url}), and it works the other way round.",
    "Wishing on a star is slow and unreliable. [Clicking on one]({url}) works the "
    "first time.",
    "Some stars take a million years to form. [This kind]({url}) is faster.",
    "Two in the morning can happen twice, or not at all. [A star]({url}) happens "
    "once, and we remember it.",
    "If workclock ever saves you an hour, [a star]({url}) is a fair price. We'll "
    "take it in advance, too.",
]
# While the pull request is open, next to the news that the checks pass.
GREEN = [
    "While the robots celebrate: [the star button]({url}) has no checks to pass at "
    "all.",
    "You have a minute while the humans catch up. [A star]({url}) takes one second "
    "of it.",
    "That was the hard button to turn green. [The easy one]({url}) turns yellow.",
    "Waiting for a review is a fine time for stargazing. [We know a place]({url}).",
    "The checks gave you a green light. If workclock deserves [a yellow "
    "star]({url}), we'd be delighted.",
    "Our tests can check a lot, but not whether you like the project. [This "
    "button]({url}) can.",
    "Now that the machines like you: if you like us back, [there's a button for "
    "that]({url}).",
    "The machines are done and the kettle is on. [Stars]({url}) go well with tea.",
    "If you got this far, you've read more of workclock than most. [Worth a "
    "star]({url})?",
]
FAIR = "It makes no difference to the review."
# Every line starts with STARRED, which tells star() that it has said thanks.
STARRED = "Thank you for the star!"
GRATEFUL = [
    "The night shift is fully staffed again.",
    "It has been filed under good news.",
    "The clocks are all pretending not to have noticed. They noticed.",
    "One time zone bug has been given the day off, as promised.",
    "The maintainer is smiling, in local time.",
    "It's shining at the right hours and everything.",
    "This bot has no feelings, and it felt that.",
]
# Somebody who keeps coming back has seen the button.
ASK_UP_TO = 3
STAR_PAGES = 10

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


def public(path: str) -> Any:  # noqa: ANN401
    """Call the GitHub API for what everybody can see."""
    dated = "Accept: application/vnd.github.star+json"  # Adds starred_at to stars.
    command = ["gh", "api", "-H", dated, path]
    out = subprocess.run(command, stdout=subprocess.PIPE, check=True, encoding="utf-8")
    return json.loads(out.stdout)


def has_starred(login: str) -> bool | None:
    """Whether a person has starred the project, or None if nobody can tell.

    Only collaborators can list who starred a repository, but anyone can list what
    a person starred. A private profile looks like one without stars.
    """
    if not re.fullmatch(r"[A-Za-z0-9-]+", login):
        return None
    repository = os.environ["GITHUB_REPOSITORY"]
    try:
        created = when(public(f"repos/{repository}")["created_at"])
        for page in range(1, STAR_PAGES + 1):
            stars = public(f"users/{login}/starred?per_page=100&page={page}")
            if any(s["repo"]["full_name"].lower() == repository.lower() for s in stars):
                return True
            if not stars:
                return None if page == 1 else False
            if when(stars[-1]["starred_at"]) < created:  # The newest come first.
                return False
    except (subprocess.CalledProcessError, KeyError, ValueError):
        pass
    return None


def merges(login: str) -> int:
    """Return how many pull requests of a person are merged."""
    repository = os.environ["GITHUB_REPOSITORY"]
    query = f"repo:{repository}+is:pr+is:merged+author:{login}"
    return int(public(f"search/issues?q={query}&per_page=1")["total_count"])


def star(pr: dict[str, Any], old: str) -> str:
    """Ask for a star, or say thanks for one that came after asking."""
    url = f"https://github.com/{os.environ['GITHUB_REPOSITORY']}"
    login = pr["user"]["login"]
    asked = f"]({url})" in old
    starred = has_starred(login)
    if starred and (asked or STARRED in old):
        return f"{STARRED} {pick(pr, GRATEFUL)}"
    if starred is not False:
        return ""
    if not pr["merged_at"]:
        return f"\N{WHITE MEDIUM STAR} {pick(pr, GREEN).format(url=url)} {FAIR}"
    if not asked and merges(login) > ASK_UP_TO:
        return ""
    return f"\N{WHITE MEDIUM STAR} {about(pr)} {pick(pr, STARS).format(url=url)}"


def about(pr: dict[str, Any]) -> str:
    """Return a line about when the pull request was merged, or what it changes."""
    merged = when(pr["merged_at"])
    hours = (merged - when(pr["created_at"])) // timedelta(hours=1)
    lines = [*(WEEKEND if merged.weekday() > 4 else WEEKDAY)]
    if hours < 72:
        lines += QUICK
    changed = files(pr["number"])
    for patterns, more in AREAS:
        if any(fnmatchcase(file, p) for file in changed for p in patterns.split()):
            lines += more
            break
    took = f"{hours} hours" if hours > 1 else "under two hours"
    return pick(pr, lines).format(day=f"{merged:%A}", took=took)


def comment(*parts: str) -> str:
    """Return the text of a comment."""
    return "\n\n".join([MARKER, *filter(None, parts)])


def welcome(
    pr: dict[str, Any], comments: list[dict[str, Any]], old: str, now: datetime
) -> str:
    """Return the comment that an open pull request should have."""
    due = when(pr["created_at"]) + REPLY_WITHIN
    by = f"{due.day} {due:%B %Y, %H:%M} UTC"
    reply = (LATE if now > due else PROMISE).format(by=by)
    if any(map(maintainer, [*comments, *pages(f"pulls/{pr['number']}/reviews")])):
        reply = ""
    first = pr["author_association"] != "CONTRIBUTOR"
    state = checks(pr)
    ask = star(pr, old) if first and state.startswith(PASSED) else ""
    greeting = pick(pr, FIRST if first else AGAIN)
    return comment(greeting, state, ask, reply, f"{BOT_HERE} {pick(pr, FOOTERS)}")


def thanks(pr: dict[str, Any], old: str) -> str:
    """Return the comment that a merged pull request should have."""
    done = f"{MERGED} {pick(pr, PARTY)}"
    return comment(done, star(pr, old), release_of(pr), BOT_HERE)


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
    """Write or edit the comments, and return what changed."""
    path = f"issues/{pr['number']}"
    comments = list(pages(f"{path}/comments"))
    # Anyone can write the marker, so the author counts too.
    ours = {
        MERGED in comment["body"]: (
            comment["id"],
            comment["body"].replace("\r\n", "\n").strip(),
        )
        for comment in comments
        if (comment["user"] or {}).get("login") == BOT
        and comment["body"].startswith(MARKER)
    }
    number, old = ours.get(bool(pr["merged_at"]), (None, ""))
    # Once it names the release, there is nothing more to say.
    if RELEASED.split("{")[0] in old:
        return ""
    new = thanks(pr, old) if pr["merged_at"] else welcome(pr, comments, old, now)
    changes = [(number, new)] if new != old else []
    if pr["merged_at"] and False in ours:
        # The checks, the promise and the request in the welcome are out of date.
        number, old = ours[False]
        greeting = comment(old.split("\n\n")[1], BOT_HERE)
        changes += [(number, greeting)] if greeting != old else []
    late = LATE.split("{")[0]
    remind = late in new and late not in old
    if live:
        if remind:
            # An edited comment notifies nobody, and an assignment does.
            owner = os.environ["GITHUB_REPOSITORY_OWNER"]
            api(f"{path}/assignees", "POST", {"assignees": [owner]})
        for number, body in changes:
            if number:
                api(f"issues/comments/{number}", "PATCH", {"body": body})
            else:
                api(f"{path}/comments", "POST", {"body": body})
    shown = [body for _, body in changes]
    return "\n\n".join([*shown, *["(and assigns the maintainer)"] * remind])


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
