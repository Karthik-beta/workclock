- Python: what 0.7 deprecated now raises. Batch methods raise `TypeError` for an
  unsupported array type, such as a pandas `Index`; pass `list(values)`.
  Strings, naive `datetime`s and `date`s in or beside a NumPy array raise the
  same errors as in a list; pass `datetime64` values or aware `datetime`s. A
  pandas `Timestamp` or `Timedelta` with digits below a microsecond raises
  `ValueError`; round it first, for example with `.floor("us")`.
