- JavaScript: **breaking.** `instanceof WorkclockError` and its subclasses
  check an error's `name` as well as its `kind`, so another library's `Error`
  with `kind: "unknown"` no longer matches. Errors thrown by workclock match
  as before.
