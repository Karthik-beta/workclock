# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Replay the conformance stream through the exported workclock C ABI."""

import json
import sys
from ctypes import (
    CDLL,
    POINTER,
    byref,
    c_char_p,
    c_size_t,
    c_uint32,
    c_void_p,
    string_at,
)
from pathlib import Path
from typing import Any

from conformance import json_line, normalize


def load(path: Path) -> CDLL:
    library = CDLL(str(path.resolve()))
    library.workclock_abi_version.argtypes = ()
    library.workclock_abi_version.restype = c_uint32
    if library.workclock_abi_version() != 1:
        raise RuntimeError("expected workclock C ABI version 1")

    # Keep owned result pointers intact so they can be returned to the ABI.
    library.workclock_schedule_new.argtypes = (c_char_p, c_size_t, POINTER(c_void_p))
    library.workclock_schedule_new.restype = c_void_p
    library.workclock_call.argtypes = (c_void_p, c_char_p, c_size_t)
    library.workclock_call.restype = c_void_p
    library.workclock_schedule_free.argtypes = (c_void_p,)
    library.workclock_schedule_free.restype = None
    library.workclock_buffer_free.argtypes = (c_void_p,)
    library.workclock_buffer_free.restype = None
    return library


def read_result(library: CDLL, pointer: int | None) -> dict[str, Any]:
    if pointer is None:
        raise RuntimeError("workclock C ABI returned a null result")
    try:
        result: dict[str, Any] = json.loads(string_at(pointer))
        return result
    finally:
        library.workclock_buffer_free(pointer)


def replay(library: CDLL, record: dict[str, Any]) -> dict[str, Any]:
    schedule = c_void_p()
    try:
        if record["schedule"] is not None:
            document = json_line(record["schedule"])
            pointer = library.workclock_schedule_new(
                document, len(document), byref(schedule)
            )
            built = read_result(library, pointer)
            if (built == {"built": True}) != bool(schedule):
                raise RuntimeError(f"handle does not match build result {built!r}")
            if record["op"] == "build" or not schedule:
                return built

        request = json_line({"op": record["op"], "input": record["input"]})
        pointer = library.workclock_call(schedule, request, len(request))
        return read_result(library, pointer)
    finally:
        library.workclock_schedule_free(schedule)


def main(library_path: Path, source: Path, target: Path) -> None:
    library = load(library_path)
    with source.open("rb") as stream, target.open("wb") as transcript:
        for line in stream:
            record = json.loads(line)
            try:
                result = normalize(replay(library, record))
            except Exception as error:
                error.add_note(f"Conformance case: {record['id']}")
                raise
            transcript.write(json_line({"id": record["id"], "result": result}))


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]))
