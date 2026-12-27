- `between` could be wrong when a range starts within a day of the earliest
  supported instant, in the year -9999, and spans at least two 400-year
  cycles. An overnight shift that would start on the day before does not exist,
  and that difference was counted once for every cycle. `sub` on a combined
  schedule could miss the right instant there for the same reason.
