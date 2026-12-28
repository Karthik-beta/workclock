# Changelog fragments

A pull request with a user-facing change adds a file here instead of editing
[`CHANGELOG.md`](../CHANGELOG.md), so pull requests do not conflict there.

Name it `<slug>.<section>.md`:

- `<slug>` is lowercase letters, digits and hyphens, such as the branch name
  or the issue number (`iter-periods`, `316-sbom`);
- `<section>` is one of `added`, `changed`, `deprecated`, `removed`, `fixed`
  or `security`, the [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
  sections.

The file holds one or more Markdown list items, written as they will appear
in the changelog. Continuation lines are indented by two spaces; there are no
blank lines. For example, `changelog.d/js-date-only.fixed.md`:

```markdown
- JavaScript: holiday and special-day dates must be `YYYY-MM-DD`. A date-time
  such as `"2026-12-25T23:00-05:00"` was accepted before, keeping only its
  date; it now throws a `RangeError` like every other malformed date.
```

If the engine gives other answers, the entry says which, with the words "answers
change" ([Changed answers](../CONTRIBUTING.md#changed-answers)).

Check the fragments and see the next release's section with:

```sh
python3 .github/scripts/changelog.py check
python3 .github/scripts/changelog.py preview
```

When a release is cut, `python3 .github/scripts/changelog.py release X.Y.Z
YYYY-MM-DD` moves any entries under `## [Unreleased]` in `CHANGELOG.md` and
then every fragment, in file-name order, into a new `## [X.Y.Z] - YYYY-MM-DD`
section, updates the compare links and deletes the fragments.
