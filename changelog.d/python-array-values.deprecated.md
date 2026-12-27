- Python: strings, naive `datetime`s and `date`s in or beside a NumPy array in
  `between_many`, `add_many`, `sub_many`, `status_many` and the change methods
  are still read as UTC, now with a `DeprecationWarning`. From 1.0 they raise
  an error, as they do in lists; pass `datetime64` values or aware `datetime`s.
