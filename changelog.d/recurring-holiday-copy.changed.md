- Rust: `RecurringHoliday` is no longer `Copy`, so that a later release can give
  a holiday a name. Call `.clone()` where a value is used more than once.
