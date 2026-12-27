# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""pandas support for the batch API, without depending on pandas.

A ``Series`` is turned into UTC NumPy arrays for the NumPy path. pandas is
imported only when a ``Series`` is passed in.
"""

from __future__ import annotations

import sys
from typing import TYPE_CHECKING, Any, TypeGuard

if TYPE_CHECKING:
    from collections.abc import Callable, Iterable, Sequence

    import numpy as np
    from numpy.typing import NDArray
    from pandas import Series


def is_series(value: object) -> TypeGuard[Series[Any]]:
    """Return whether ``value`` is a pandas Series."""
    pandas = sys.modules.get("pandas")
    return pandas is not None and isinstance(value, pandas.Series)


def is_datetime_series(value: object) -> TypeGuard[Series[Any]]:
    """Return whether ``value`` is a Series with a datetime dtype.

    Other Series, such as ``object`` ones, are read as sequences.
    """
    return is_series(value) and value.dtype.kind == "M"


def instants(series: object) -> NDArray[np.datetime64]:
    """Return a zone-aware datetime ``series`` as UTC ``datetime64`` values."""
    if is_datetime_series(series):
        if series.dt.tz is not None:
            values: NDArray[np.datetime64] = series.dt.tz_convert(None).to_numpy()
            return values
        raise ValueError("the Series is naive; set its time zone with dt.tz_localize")
    raise TypeError(
        f"expected a zone-aware datetime Series, got dtype {_dtype(series)}"
    )


def durations(series: object) -> NDArray[np.timedelta64]:
    """Return a timedelta ``series`` as ``timedelta64`` values."""
    if is_series(series) and series.dtype.kind == "m":
        values: NDArray[np.timedelta64] = series.to_numpy()
        return values
    raise TypeError(f"expected a timedelta Series, got dtype {_dtype(series)}")


def _dtype(value: object) -> object:
    return getattr(value, "dtype", type(value).__name__)


def is_missing(value: object) -> bool:
    """Return whether ``value`` is a single missing value, such as NaT."""
    import pandas as pd

    return bool(pd.api.types.is_scalar(value) and pd.isna(value))


def columns(
    first: Series[Any],
    second: object,
    read: Callable[[object], NDArray[Any]],
    scalar: Callable[[Iterable[object]], Sequence[object]],
) -> tuple[NDArray[np.datetime64], NDArray[Any], NDArray[np.bool_]]:
    """Return both inputs as arrays, and the rows where either is missing.

    ``second`` is a Series with the index of ``first``, read with ``read``, or
    a single value, converted with ``scalar``. Missing rows are set to zero,
    which the engine answers without searching, so that the item numbers in
    errors stay the row numbers.
    """
    import numpy as np

    a = instants(first).copy()
    if is_series(second):
        if not first.index.equals(second.index):
            raise ValueError("the two Series must have the same index")
        b = read(second)
    elif is_missing(second):
        b = np.asarray(
            np.timedelta64("NaT", "us")
            if read is durations
            else np.datetime64("NaT", "us")
        )
    else:
        b = np.asarray(scalar([second])[0])
    b = np.broadcast_to(b, a.shape).copy()
    missing = np.isnat(a) | np.isnat(b)
    a[missing] = 0
    b[missing] = 0
    return a, b, missing


def result(
    values: NDArray[Any], like: Series[Any], missing: NDArray[np.bool_]
) -> Series[Any]:
    """Return ``values`` with the index of ``like``, and NaT where ``missing``.

    Instants, which are UTC, are returned in the zone of ``like``.
    """
    import numpy as np
    import pandas as pd

    values[missing] = (
        np.timedelta64("NaT", "us")
        if values.dtype.kind == "m"
        else np.datetime64("NaT", "us")
    )
    series = pd.Series(values, index=like.index)
    if values.dtype.kind == "m":
        return series
    zoned: Series[Any] = series.dt.tz_localize("UTC").dt.tz_convert(like.dt.tz)
    return zoned
