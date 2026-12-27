# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""NumPy support for the batch API, without depending on NumPy.

NumPy is imported only when an array is passed in. ``datetime64`` values are
naive, so they are read and returned as UTC.
"""

from __future__ import annotations

import sys
import warnings
from datetime import date, datetime
from typing import TYPE_CHECKING, Any, Literal, TypeGuard

from workclock._errors import OutOfRangeError

if TYPE_CHECKING:
    from collections.abc import Callable, Iterable, Sequence

    import numpy as np
    from numpy.typing import NDArray

_FINER_UNITS = ("ns", "ps", "fs", "as")
_NO_LENGTH = ("Y", "M", "generic")


def is_array(value: object) -> TypeGuard[NDArray[Any]]:
    """Return whether ``value`` is a NumPy array."""
    kind = type(value)
    return kind.__module__ == "numpy" and kind.__name__ == "ndarray"


def warn_deprecated(message: str) -> None:
    """Emit a ``DeprecationWarning`` at the line that called workclock."""
    frame, level = sys._getframe(1), 2
    while (
        frame.f_back
        and frame.f_globals.get("__name__", "").split(".")[0] == "workclock"
    ):
        frame, level = frame.f_back, level + 1
    warnings.warn(message, DeprecationWarning, stacklevel=level)


def warn_array_like(values: object) -> None:
    """Warn if ``values``, which is read as a sequence, is another array type.

    A pandas Series or Index and a Polars Series all have ``__array__``.
    """
    if hasattr(values, "__array__") and hasattr(values, "__iter__"):
        warn_deprecated(
            f"reading a {type(values).__name__} as a sequence is deprecated and "
            "will raise TypeError in workclock 1.0; pass list(values)"
        )


def _asarray(values: object) -> NDArray[Any]:
    """Return ``values`` as an array, which has no place for a mask."""
    import numpy as np

    if np.ma.is_masked(values):
        raise ValueError("batch inputs must not contain masked values")
    return np.asarray(values)


def broadcast_shape(a: object, b: object) -> tuple[int, ...]:
    """Return the shape that ``a`` and ``b`` broadcast to under NumPy's rules.

    Raises ``ValueError`` naming both shapes if they do not broadcast.
    """
    import numpy as np

    shapes = np.asarray(a).shape, np.asarray(b).shape
    try:
        return np.broadcast_shapes(*shapes)
    except ValueError:
        raise ValueError(
            f"batch inputs of shapes {shapes[0]} and {shapes[1]} do not "
            "broadcast together"
        ) from None


def to_micros(
    values: object,
    unit: Literal["datetime64", "timedelta64"],
    shape: tuple[int, ...],
    read: Callable[[Iterable[object]], Sequence[object]],
) -> list[int]:
    """Return ``values`` as integer microseconds, broadcast to ``shape``.

    ``read`` converts Python objects to ``unit`` values. Raises ``TypeError``
    for numbers and for a ``timedelta64`` of months, years or no unit, none of
    which has a length, ``ValueError`` for NaT, and for values with digits
    below a microsecond, which would otherwise be rounded, and
    ``OutOfRangeError`` for values that overflow.
    """
    import numpy as np

    dtype = f"{unit}[us]"
    given = _asarray(values)
    if given.dtype.kind in "biufc":
        raise TypeError(f"expected {unit} values, got {given.dtype} numbers")
    if given.dtype.kind not in "mM":
        # Broadcast first, so that errors name the item of the result.
        items = given if given.size == 1 else np.broadcast_to(given, shape)
        given = np.array(read(items.ravel().tolist()), dtype).reshape(items.shape)
    if given.dtype.kind != np.dtype(unit).kind:
        raise TypeError(f"expected {unit} values, got {given.dtype}")
    if given.dtype.kind == "m" and np.datetime_data(given.dtype)[0] in _NO_LENGTH:
        raise TypeError(
            f"expected timedelta64 values in weeks or a smaller unit, got {given.dtype}"
        )
    try:
        converted: NDArray[Any] = given.astype(dtype)
    except OverflowError:
        raise _first_overflow(np.broadcast_to(given, shape), dtype) from None
    array = np.broadcast_to(converted, shape)
    nat = np.flatnonzero(np.isnat(array))
    if nat.size:
        raise ValueError(f"item {nat[0]}: batch inputs must not contain NaT")
    lossy = np.broadcast_to(converted.astype(given.dtype) != given, shape)
    if lossy.any():
        i = int(np.flatnonzero(lossy)[0])
        value = np.broadcast_to(given, shape).flat[i]
        if np.datetime_data(given.dtype)[0] in _FINER_UNITS:
            raise ValueError(f"item {i}: {value!r} has digits below a microsecond")
        raise _overflow(i, value)  # NumPy before 2.5 wraps around instead.
    result: list[int] = array.astype(np.int64).ravel().tolist()
    return result


def _overflow(i: int, value: object) -> OutOfRangeError:
    return OutOfRangeError(f"item {i}: {value!r} does not fit in 64-bit microseconds")


def _first_overflow(array: NDArray[Any], dtype: str) -> OutOfRangeError:
    """Return the error for the first item of ``array`` that overflows ``dtype``."""
    for i, value in enumerate(array.flat):
        try:
            value.astype(dtype)
        except OverflowError:
            return _overflow(i, value)
    raise AssertionError("no item overflows")


def item(values: object, shape: tuple[int, ...], i: int) -> object:
    """Return item ``i`` of ``values`` broadcast to ``shape`` and flattened."""
    import numpy as np

    return np.broadcast_to(np.asarray(values), shape).flat[i]


def from_micros(micros: list[int], unit: str, shape: tuple[int, ...]) -> NDArray[Any]:
    """Return integer microseconds as an array of ``unit`` with ``shape``."""
    import numpy as np

    array: NDArray[np.int64] = np.array(micros, dtype=np.int64).reshape(shape)
    return array.astype(f"{unit}[us]")


def from_changes(micros: list[int | None], shape: tuple[int, ...]) -> NDArray[Any]:
    """Return instants as a ``datetime64[us]`` array, with NaT for ``None``."""
    import numpy as np

    nat = np.iinfo(np.int64).min
    return from_micros([nat if m is None else m for m in micros], "datetime64", shape)


def shape(values: object) -> tuple[int, ...]:
    """Return the shape of ``values`` as a NumPy array."""
    import numpy as np

    return np.asarray(values).shape


def to_days(values: object, shape: tuple[int, ...]) -> list[int]:
    """Return ``values`` as days since 1970-01-01, broadcast to ``shape``.

    Takes ``datetime64[D]`` values, and ``datetime.date`` objects, which NumPy
    converts. Raises ``TypeError`` for anything else, such as numbers,
    strings, ``datetime`` objects and other ``datetime64`` units, whose date
    would be parsed, depend on a zone or be rounded, and ``ValueError`` for
    NaT.
    """
    import numpy as np

    given = _asarray(values)
    kind = given.dtype.kind
    if kind == "O":
        for v in given.flat:
            if isinstance(v, datetime):
                raise TypeError(
                    "expected dates, got a datetime, whose date depends on a time zone"
                )
            if not isinstance(v, date):
                raise TypeError(f"expected datetime.date objects, got {v!r}")
    elif kind != "M" or np.datetime_data(given.dtype)[0] != "D":
        raise TypeError(f"expected datetime64[D] values, got {given.dtype}")
    array = np.broadcast_to(np.asarray(values, dtype="datetime64[D]"), shape)
    nat = np.flatnonzero(np.isnat(array))
    if nat.size:
        raise ValueError(f"item {nat[0]}: batch inputs must not contain NaT")
    result: list[int] = array.astype(np.int64).ravel().tolist()
    return result


def to_counts(values: object, shape: tuple[int, ...]) -> list[int]:
    """Return integer ``values`` as 64-bit integers, broadcast to ``shape``.

    Raises ``TypeError`` for anything but integers that convert to ``int64``
    without loss, so ``uint64`` is rejected.
    """
    import numpy as np

    given = _asarray(values)
    if given.dtype.kind not in "iu":
        raise TypeError(f"expected integers, got {given.dtype} values")
    array = np.broadcast_to(given.astype(np.int64, casting="safe"), shape)
    result: list[int] = array.ravel().tolist()
    return result


def from_list(values: list[Any], dtype: str, shape: tuple[int, ...]) -> NDArray[Any]:
    """Return ``values`` as an array of ``dtype`` with ``shape``.

    Integers become ``datetime64[D]`` as days since 1970-01-01.
    """
    import numpy as np

    if dtype == "datetime64[D]":
        return np.array(values, dtype=np.int64).reshape(shape).astype(dtype)
    return np.array(values, dtype=dtype).reshape(shape)
