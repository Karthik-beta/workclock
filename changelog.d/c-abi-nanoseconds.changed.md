- C ABI: durations keep fractions of a second. `between` adds a `nanoseconds`
  member to its result when there is a fraction, and `add` and `sub` accept an
  optional `nanoseconds`. Fractions were cut off before, so `between` lost up to
  a second per call. Requests without `nanoseconds` work as before; see
  "Durations" in `spec/contract-v1.md`.
