- Python: a zone-aware pandas `Series` passed to `between_many`, `add_many` or
  `sub_many` now returns a `Series`, not a list, and digits below a
  microsecond raise `ValueError` instead of being dropped. The second argument
  must be a `Series` with an equal index or a single value.
