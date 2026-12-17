- `status(t)` tells whether it is open at an instant and until when: open with
  the time it closes, or closed with the time it opens. `next_change(t)` and
  `previous_change(t)` return when that next changes and when it last did
  (`nextChange` and `previousChange` in JavaScript). Shifts that touch count as
  one, and a change beyond the search bound is absent rather than an error.
  Python and JavaScript have batch forms: `status_many`, `next_change_many` and
  `previous_change_many`, or `statusMany`, `nextChangeMany` and
  `previousChangeMany`.
