# 0029. The JavaScript API for 1.0

- Status: Proposed
- Date: 2026-12-27

## Context

1.0 freezes the npm package's API. 0.7 is the last release that may break it,
and it adds no features. [ADR 0014](0014-temporal-inputs-in-javascript.md)
accepted `Temporal` values as inputs, kept `Date`s as results and left
returning `Temporal` types open.

What `Temporal` support looks like at the end of 2026:

- The proposal is at Stage 4. It shipped in Firefox 139, Chrome 144, Node.js 26
  and, on 2026-12-14, Safari 27.3
  ([proposal](https://github.com/tc39/proposal-temporal#status),
  [compatibility data](https://github.com/mdn/browser-compat-data/blob/main/javascript/builtins/Temporal.json)).
- Node.js 22 and 24, which workclock supports, do not have it. They are
  maintained until 2027-04-30 and 2028-04-30
  ([schedule](https://github.com/nodejs/Release/blob/main/schedule.json)).
- The proposal lists three polyfills, one of them marked stable
  ([list](https://github.com/tc39/proposal-temporal#polyfills)). Their classes
  are not the native ones, nor each other's.
- TypeScript has had the types since 6.0, in `esnext.temporal`
  ([release notes](https://www.typescriptlang.org/docs/handbook/release-notes/typescript-6-0.html)).
  A declaration file that names `Temporal.Instant` does not compile without
  that `lib`, or needs a polyfill's types.
- Every runtime with `Temporal` also has `Date.prototype.toTemporalInstant()`
  ([compatibility data](https://github.com/mdn/browser-compat-data/blob/main/javascript/builtins/Date.json)),
  so a `Date` result is one call away from an `Instant`.
- Node.js faced the same question for `fs.Stats` and added to it: `mtime`
  stayed a `Date`, and 26.2 gained `mtimeInstant` next to it, in a minor
  release ([fs.Stats](https://nodejs.org/api/fs.html#class-fsstats)).
  [temporal-workdays](https://github.com/akashgupta1909/temporal-workdays#readme)
  returns the type it is given, but takes only `Temporal` types.
  [rrule-temporal](https://github.com/ggaabe/rrule-temporal#readme) returns
  `Temporal` types, and bundles a polyfill for runtimes without them.

## Options for Temporal results

| | Return `Date`s, add nothing | Return the type passed in | A method or option that converts | A separate entry point |
|---|---|---|---|---|
| Surprise | None: one result type | `add(string)` has no type to return, `periods(a, b)` can be given two, and `Float64Array` batches a third | None | Two versions of `Schedule` to tell apart |
| TypeScript | As today | Overloads on every method, and generic `Period` and `Status` | Overloads, or new method names | A second set of declarations |
| Precision | Milliseconds, exact, because finer inputs are rejected | The same, unless the engine's nanoseconds are exposed too | Can offer nanoseconds | Can offer nanoseconds |
| Without `Temporal` | Works | Has to build results with the constructor of the input, which may be any polyfill's | Throws, or takes the constructors | Cannot be used |
| Bundle size | 0 | Some glue for everyone | Some glue for everyone | Paid only by those who import it |
| Breaks now | Nobody | Everyone who passes `Temporal` since 0.3 | Nobody | Nobody |
| Can come in 1.x | Yes: it is today's behaviour | **No**: a call that returned a `Date` would return something else | Yes | Yes |

## Decision

**Results stay `Date`s, numbers of milliseconds and `YYYY-MM-DD` strings,
whatever type the inputs have.** 0.7 adds no `Temporal` output.

Only "return the type passed in" would have to be chosen before 1.0, and it is
the worst of the four: it breaks existing callers, and has no answer for
strings or for two inputs of different types. The others are additions, so they can
wait for a user who needs them. What 1.x needs from 0.7 is that the type of a
result never depends on the type of an input. The documentation now promises
that and a test checks it.

### Breaks in 0.7

| Change | Why it cannot wait | Migration |
|---|---|---|
| `new Schedule` and `new HolidayRules` throw a `TypeError` for a field they do not take, in the options, a rule or a holiday. | `{ timezone: "Europe/London" }` was ignored and gave a schedule in UTC. Rejecting it in 1.x would be a break, and so would giving a meaning to a name that callers already pass. The JSON schedule format rejects unknown fields too ([ADR 0020](0020-schedule-format-and-c-abi.md)). | Correct the name, or remove the field. A field that is `undefined` still counts as absent. |
| In the types of `workclock/web`, `init` and `initSync` return nothing, take only an options object, and `InitOutput` is gone. | They were wasm-bindgen's own: deprecated positional forms, and a list of the module's raw exports that changes with every method. Freezing them would freeze the build tool. | `init(url)` becomes `init({ module_or_path: url })`, and `initSync(bytes)` becomes `initSync({ module: bytes })`. At run time the old forms still work, with wasm-bindgen's warning. |
| `instanceof WorkclockError` and its subclasses check an error's `name` as well as its `kind`. | Any library's `Error` with `kind: "unknown"` passed as a `WorkclockError`. | None for errors thrown by workclock or made with its classes. |

One fix goes with them: the declarations use `Symbol.dispose`, and did not
compile for a project whose `lib` lacks `esnext.disposable` unless it set
`skipLibCheck`. The entry points now reference that `lib`.

### Kept as it is

| Part | Why it can be frozen |
|---|---|
| Positional arguments: `add(t, ms)`, `addBusinessDays(date, n, roll?)`, `businessDateOf(t, cutoff?)` | Two required arguments read well, and a later option can be a new last argument or an object in place of `roll` or `cutoff`. |
| `null` for a change that never comes, `undefined` for an option left out | Used the same way everywhere. Passing `null` as an option is an error, which can be relaxed. |
| `kind` on errors, not `code` | It names the same values as the C ABI, and a `code` can be added. `kind` is typed `string`, so a new kind is not a type error. The index of a failing batch item is only in the message; it can become a property. |
| `TypeError` and `RangeError` for malformed input | The platform's convention. |
| Arrays from `periods` and `hoursOn`, a lazy iterator from `iterPeriods` | Both exist, so neither has to change. The iterator has no `return`: breaking out of a loop leaves it usable, and it is freed like any other object. |
| `free()` and `[Symbol.dispose]()` | Every class has both, a `using` declaration works, and objects are also freed when they are garbage collected. |
| Milliseconds | The unit of `Date` and `setTimeout`, and named in the argument `ms`. |
| Digits below a millisecond are a `RangeError` | An error can become an accepted value in 1.x; rounding could not be undone. |
| `Period` and `Status` hold `Date`s | They can gain a type parameter that defaults to `Date`. |
| Names | The other bindings' names in camel case. The exceptions are `iterPeriods` for Rust's lazy `periods`, `intersect`, `union` and `minus` where Python has operators, `timeZone` as in `Intl`, and lower-case `"specialday"` as in `"workday"`. |
| Entry points: `workclock`, `/web`, `/dayjs`, `/moment-business-days`, `/package.json` | Files under `pkg/` cannot be imported, so their layout stays private. |
| The drop-ins | Their names, arguments and quirks are the originals' ([ADR 0019](0019-drop-in-compatibility-modules.md)). |

### What a 1.x minor release may do

- Add exports, methods, optional arguments, options, and entry points.
- Accept inputs that are errors today. `Instant`, `Duration`, `PlainDate`,
  `Rule`, `RecurringHoliday`, `Roll` and `Observed` are input types, so they
  can gain members.
- Add an error class for a failure that has the kind `"unknown"`.
- Change the text of error messages.

`_combineAfter`, the values that `init` resolves to at run time and everything else
that the declarations leave out are not part of the API.

### The type snapshot

`js/test/api/workclock.d.ts` holds the declarations that wasm-bindgen
generates, without comments. `npm test` compares each build with it in CI and
fails on a difference, so a change to the types needs a change to that file in
the same pull request. The other declaration files are written by hand and show
in a diff already. The same test lists what each entry point exports at run
time. api-extractor would add a dependency to do this: wasm-bindgen's output is
already one file per build, which is what api-extractor's report is for.

## Consequences

- A caller with `Temporal` values writes `schedule.add(t, d).toTemporalInstant()`,
  or `Temporal.Instant.fromEpochMilliseconds(date.getTime())` with a polyfill.
- Nanoseconds stay out of reach from JavaScript until a 1.x release adds a
  `Temporal` output.
- An option added in 1.x is an error in earlier versions, not silently ignored.
- Objects that carry extra fields, such as a holiday's name, have to drop them
  before they are passed.
