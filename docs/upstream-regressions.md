# Upstream business-time regressions

Use the fixture IDs below when writing the “what changes” sections for
[#312](https://github.com/Karthik-beta/workclock/issues/312). The
[shared fixture](../tests/fixtures/design_examples.json) asserts workclock's
answer in Rust, Python and JavaScript. Upstream behavior comes from the linked
reports and their follow-ups. Dates without an upstream zone use UTC in the
fixture. Some rows translate the report into workclock's own API.

## Migration guide references

| Library and report | Fixture ID | Workclock result and scope |
| --- | --- | --- |
| [dayjs-business-time #6](https://github.com/rankmyapp/dayjs-business-time/issues/6) | `E2`, `A6` | A schedule with no working weekdays fails at construction. A negative duration on a working schedule moves backward. These exercise the two inputs described in the report. |
| [dayjs-business-time #11](https://github.com/rankmyapp/dayjs-business-time/issues/11) | `dayjs-business-time-11` | From Jan 16 at 23:59:59 UTC, 24 working hours on a full-day weekday schedule end Jan 17 at 23:59:59 UTC. The case uses a true midnight-to-midnight window to express the intended 24-hour day. |
| [moment-business-days #13](https://github.com/eduolalo/moment-business-days/issues/13) | `moment-business-days-13` | A Wednesday holiday leaves four business dates in a Monday-to-Saturday half-open range. The report gives no dates, so the fixture isolates the holiday exclusion. |
| [moment-business-days #67](https://github.com/eduolalo/moment-business-days/issues/67) | `moment-business-days-67` | With Mondays only and Apr 8 2019 closed, one business day back from Apr 10 finds Apr 1. |
| [moment-business-days #84](https://github.com/eduolalo/moment-business-days/issues/84), [#88](https://github.com/eduolalo/moment-business-days/issues/88) | `moment-business-days-84`, `moment-business-days-88` | The week of Labor Day 2015 contains four business dates, and the configured Jan 1 2021 holiday is excluded. These assert holiday membership and counts. Grouping dates into month/week arrays is outside these cases. |
| [moment-business-days #114](https://github.com/eduolalo/moment-business-days/issues/114) | `moment-business-days-114` | May 24 through May 31 2025, with May 31 excluded, contains five business dates. |
| [moment-business-time #17](https://github.com/lennym/moment-business-time/issues/17) | `moment-business-time-17` | Sunday evening to Monday 06:00 gives zero working time on a weekday office schedule. The timestamps come from the maintainer's [minimal regression test](https://github.com/lennym/moment-business-time/commit/368c992) for the hang. |
| [moment-business-time #17](https://github.com/lennym/moment-business-time/issues/17) | `moment-business-time-17-sunday` | The report's Sunday 03:00 to 07:00 at +08:00, on its weekday 06:00 to 18:00 hours, gives zero. The reporter expected one hour, but Sunday is closed. The report names no schedule zone; the case uses UTC. |
| [moment-business-time #24](https://github.com/lennym/moment-business-time/issues/24) | `moment-business-time-24` | Eight working hours from Thu Feb 26 2015 at noon in Amsterdam end Mon Mar 2 at noon, skipping the Friday holiday. The case makes the report's local-time interpretation explicit. |
| [moment-business-time #34](https://github.com/lennym/moment-business-time/issues/34) | `moment-business-time-34` | A single noon-to-04:00 window spans 16 hours. This gives the requested overnight behavior. |
| [moment-business-time #52](https://github.com/lennym/moment-business-time/issues/52) | `moment-business-time-52` | Adding 121 working minutes from Wed Mar 23 at 22:00 reaches Thu Mar 24 at 16:01 when each weekday closes at midnight. |
| [moment-business-time #58](https://github.com/lennym/moment-business-time/issues/58) | `moment-business-time-58` | In Amsterdam's fall-back hour, adding one working hour moves from 02:00 at +02:00 to 02:00 at +01:00. |
| [moment-business-time #59](https://github.com/lennym/moment-business-time/issues/59) | `moment-business-time-59` | An all-day weekday schedule counts 120 hours from Monday midnight to Saturday noon. The report gives the window and end weekday. The fixture supplies the start and dates. |
| [luxon-business-days #60](https://github.com/amaidah/luxon-business-days/issues/60) | `luxon-business-days-60`, `luxon-business-days-60-before-local-holiday` | Thanksgiving 2021 closes the schedule at 01:00 New York time. The previous local evening remains open even after UTC midnight. The cases use an explicit holiday date and schedule zone. |
| [business-duration #7](https://github.com/gnaneshwar441/Business_Duration/issues/7) | `business-duration-7` | With a Monday 17:00–01:00 window, Monday 02:00–04:48 contains zero working seconds. |
| [business-duration #6](https://github.com/gnaneshwar441/Business_Duration/issues/6) | `business-duration-6` | 12:42:07 to 13:53:40 in Los Angeles on Mar 16 2020 counts 4,293 seconds of an 08:00 to 20:00 New York weekday, the 1.1925 hours the report prints. The case covers the report's AMER window, not its pendulum input types. |
| [business-duration #8](https://github.com/gnaneshwar441/Business_Duration/issues/8) | `business-duration-8` | A Jan 1 holiday and the weekend leave 23:59:59 on Monday plus 10:45:41 on Tuesday, totaling 125,140 seconds with the supplied 23:59:59 close. |

## Other upstream references

| Library and report | Fixture ID | Workclock result and scope |
| --- | --- | --- |
| [businesstimedelta #5](https://github.com/seppemans/businesstimedelta/issues/5), [#6](https://github.com/seppemans/businesstimedelta/issues/6) | `O1` | A 22:00–06:00 window gives eight working hours. #5 asks for the overnight behavior demonstrated by #6. |
| [businesstimedelta #8](https://github.com/seppemans/businesstimedelta/issues/8) | `businesstimedelta-8` | Eight working hours from Sat Mar 13 skip the Monday holiday and reach Wed Mar 17 2021 at 10:00. |
| [businesstimedelta #9](https://github.com/seppemans/businesstimedelta/issues/9) | `businesstimedelta-9` | Four working hours backward reach Nov 10 2021 at 20:00 UTC. The case preserves the report's input offset and uses Nov 11 as a UTC holiday. |
| [businesstimedelta #10](https://github.com/seppemans/businesstimedelta/issues/10) | `businesstimedelta-10` | Two working days after the final listed holiday give 16 hours. The dates come from the existing Python reproduction. |
| [businesstimedelta #12](https://github.com/seppemans/businesstimedelta/issues/12) | `B4` | The typed API gives −2 hours for a reversed interval. Python `compat` preserves the original absolute-value behavior. |
| [biz PR #37](https://github.com/zendesk/biz/pull/37) | `biz-37` | The Oct 17 2015 midnight close in São Paulo falls in a gap and resolves to Oct 18 at 01:00. The case uses a Saturday evening window to observe the reported boundary. |
| [biz #133](https://github.com/zendesk/biz/issues/133) | `biz-133` | One Monday 17:00–01:00 window counts eight hours. The upstream issue documents a split-window configuration for this use case. |
| [biz #138](https://github.com/zendesk/biz/issues/138) | `biz-138` | Moving back five business dates from Mon Jan 14 2019 reaches Mon Jan 7. This covers the date calculation using workclock's date API. |
| [biz PR #160](https://github.com/zendesk/biz/pull/160) | `biz-160` | The Sunday 00:00 to 01:00 window in Casablanca on Sep 20 2026 lasts one hour. The case uses the zone data built into or found by workclock, not the offsets the pull request injects. |
| [ule-hours PR #3](https://github.com/yedoma-labs/ule-hours/pull/3) | `ule-hours-3` | The observed Sunday Dec 31 2028 holiday shifts to Mon Jan 1 2029. Expansion for 2029 also returns its own Dec 31 holiday. The public report is in the fix PR. |

## Remaining gaps

These reports have no fixture case.

- [dayjs-business-time #7](https://github.com/rankmyapp/dayjs-business-time/issues/7): the text gives no schedule, input timestamp or intended result, only a screenshot.
- [moment-business-days #98](https://github.com/eduolalo/moment-business-days/issues/98): the report is a title with no text.
- [moment-business-days #84](https://github.com/eduolalo/moment-business-days/issues/84), [#88](https://github.com/eduolalo/moment-business-days/issues/88): month and week grouping is not an engine operation, so only their counts and holidays are cases.
- [moment-business-time #41](https://github.com/lennym/moment-business-time/issues/41): it subtracts a working month, and workclock has no such duration.
- [luxon-business-days #35](https://github.com/amaidah/luxon-business-days/issues/35): it is about the zone of the returned object, and the fixture compares instants and dates.
- [luxon-business-days #70](https://github.com/amaidah/luxon-business-days/issues/70): it concerns a custom matcher callback and gives no dates; #60 covers the local holiday behavior.
- [business-duration #4](https://github.com/gnaneshwar441/Business_Duration/issues/4): it is about the Python type of a holiday list entry, which the shared fixture cannot express.
- [business-duration #10](https://github.com/gnaneshwar441/Business_Duration/issues/10): it gives an error message and no input.
