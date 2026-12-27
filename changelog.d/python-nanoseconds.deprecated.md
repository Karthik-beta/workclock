- Python: a pandas `Timestamp` or `Timedelta` with digits below a microsecond,
  passed on its own or in a list, still loses them, now with a
  `DeprecationWarning`. From 1.0 it raises `ValueError`; round it first, for
  example with `.floor("us")`.
