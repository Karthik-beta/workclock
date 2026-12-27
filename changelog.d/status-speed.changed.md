- `status`, `next_change`, `previous_change`, `next_period` and
  `previous_period` are faster when the answer is within a day of the instant:
  they evaluate that day first instead of a whole week. The answers are the
  same.
