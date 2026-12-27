- Python: `between_many`, `add_many` and `sub_many` take a pandas `Series` of
  zone-aware datetimes and return a `Series` with the same index. A missing
  value gives a missing result. pandas is not a new dependency.
