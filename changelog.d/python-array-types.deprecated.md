- Python: batch methods still read an array type they do not support, such as a
  pandas `Index`, a `Series` of Python objects or a Polars `Series`, as a
  sequence and return a list, now with a `DeprecationWarning`. From 1.0 they
  raise `TypeError`; pass `list(values)`. This includes every pandas `Series`
  passed to `status_many`, the change methods and the business-day methods.
