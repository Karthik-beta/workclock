- Schedules can be combined: the working time that two share, that of either, or
  that of one outside the other. Rust and JavaScript have `intersect`, `union`
  and `minus`, and Python has `&`, `|` and `-`. They are combined as instants,
  so each keeps its own time zones. The result is a `CombinedSchedule`, which has
  every operation on instants, none on dates, and can be combined again.
