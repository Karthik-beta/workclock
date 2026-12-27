- Python: with a NumPy array, batch methods no longer give an answer for input
  that has none. Numbers in an object array, numeric strings as amounts,
  `timedelta64` values in months, years or without a unit, and `timedelta64`
  passed as `datetime64` or the reverse raise `TypeError`. Masked values, whose
  mask was ignored, and pandas `Timestamp`s and `Timedelta`s with digits below
  a microsecond, which were dropped, raise `ValueError`.
- Python: an aware `datetime` in or beside a NumPy array no longer emits
  NumPy's `UserWarning` about time zones.
- Python: an array value too large for 64-bit microseconds raises
  `OutOfRangeError`. It raised a plain `OverflowError` with NumPy 2.5 and
  wrapped around to a wrong instant or amount with NumPy 2.4.
- Python: the types of `between_many`, `add_many` and `sub_many` allow a single
  `datetime64`, aware `datetime` or `timedelta64` with an array.
