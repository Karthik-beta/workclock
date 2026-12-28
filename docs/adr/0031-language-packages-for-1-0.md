# 0031. The .NET, Ruby and Java packages for 1.0

- Status: Accepted
- Date: 2026-12-28

## Context

ADRs [0028](0028-rust-api-for-1-0.md), [0029](0029-javascript-api-for-1-0.md)
and [0030](0030-python-api-for-1-0.md) settle the Rust, JavaScript and Python
APIs before 1.0 freezes them. The packages of
[ADR 0024](0024-language-packages.md) carry the same version number, so 1.0
freezes them too. They first ship in 0.6.0.

Each package is a thin layer over the C ABI: `Schedule` with one method per
operation, `HolidayRules.expand`, `Status`, `Roll` and one error type per error
code. The question for each part is what a later release would want to take back.

## Decision

**The three APIs are kept as they are.** One thing could not have waited: the
Java jar names its module, `io.github.karthikbeta.workclock`, from 0.6.0. Without a
name Java derives one from the file name, and changing it later breaks every
module that requires it.

### Kept as it is

| Part | Why it can be frozen |
|---|---|
| Schedules come only from a JSON document | A builder can be added next to it, as a new type or as new methods. |
| `HolidayRules` has only a static `expand` | In .NET and Java the class can gain instances without breaking callers. In Ruby it is a module, and new names can be added to it. |
| Null (`nil` in Ruby) for a change that never comes | The same in every binding. Java's `Optional` is meant for return values too, but `Status` holds the same instants, and a record should not hold an `Optional`. |
| `Status` has a field for each instant | An instant is either open or closed ([ADR 0023](0023-status-and-next-change.md)). A later addition in .NET is a property outside the constructor, and in Ruby a member with a default. Java would need a new type. |
| A period is a named tuple in .NET, an `Interval` record in Java and a pair in Ruby | A later `explain` can return its own type, as in Rust. Java has no tuples, and `java.time.Period` already means something else. |
| `Sub` and `sub`, not `Subtract` and `minus` | The name in DESIGN.md and in the other bindings. |
| Errors cannot be constructed in .NET and Java | Constructors can be made public later, but not removed. In Ruby they are public, as `raise` needs. |
| An unknown error code becomes the internal error | Each package carries its own library, so it meets a new code only when a caller loads another library. |
| `Float` durations are an error in Ruby | An error can become an accepted value later. |
| `workclock.library` in Java, `WORKCLOCK_LIBRARY` in Ruby | Documented, so they are part of the API. |

### What a 1.x minor release may do

- Add types, methods, overloads and optional arguments.
- Accept inputs that are errors today.
- Add an error type together with a new error code.
- Change the text of error messages.

`Roll` may gain members, so a `switch` over it needs a default.

### The snapshots

`dotnet/public-api.txt`, `ruby/public-api.txt` and `java/public-api.txt` list
the public types and members. CI compares each with the built package, so a
change to an API is a change to a file that is reviewed. The .NET and Ruby lists
come from reflection in the package's test program, and the Java list from
`javap`. None needs a new dependency.

They do not show everything: .NET's nullable reference types and Java's
parameter names are left out, and no list says whether a change is breaking.

## Consequences

- An intended change to one of these APIs takes one more step: writing its
  snapshot again.
- The Go and PHP packages live in their own repositories and have had no
  release. They are settled there, before their first 1.0.
