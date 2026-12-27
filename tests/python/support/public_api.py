# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Writes the public Python API, with its types, as text.

`test_public_api.py` compares the result with `public_api.txt`. After an
intended change, write the file again with

    uv run python tests/python/support/public_api.py
"""

import dataclasses
import importlib
import inspect
import typing
from collections.abc import Iterator
from pathlib import Path

SNAPSHOT = Path(__file__).with_name("public_api.txt")
MODULES = ["workclock", "workclock.compat", "workclock.compat.business_duration"]
# Special methods that workclock defines itself, rather than dataclasses or
# Python, whose own set differs between Python versions.
OPERATORS = {
    "__add__",
    "__and__",
    "__eq__",
    "__or__",
    "__radd__",
    "__rsub__",
    "__sub__",
}


def _function(name: str, function: typing.Any) -> Iterator[str]:  # noqa: ANN401
    for overload in typing.get_overloads(function):
        yield f"@overload {name}{inspect.signature(overload)}"
    yield f"{name}{inspect.signature(function)}"


def _class(name: str, cls: typing.Any) -> Iterator[str]:  # noqa: ANN401
    bases = [base.__name__ for base in cls.__mro__[1:-1] if base.__name__[0] != "_"]
    yield f"class {name}({', '.join(bases)})"
    if "__init__" in dir(cls) and not issubclass(cls, Exception):
        yield f"  __init__{inspect.signature(cls.__init__)}"
    if dataclasses.is_dataclass(cls):
        params = typing.cast(typing.Any, cls).__dataclass_params__
        yield f"  dataclass frozen={params.frozen} eq={params.eq}"
        for field in dataclasses.fields(cls):
            if not field.name.startswith("_"):
                yield f"  {field.name}: {field.type}"
    if issubclass(cls, Exception):
        return
    for member in sorted(dir(cls)):
        if member.startswith("_") and member not in OPERATORS:
            continue
        if member == "__eq__" and dataclasses.is_dataclass(cls):
            continue
        value = inspect.getattr_static(cls, member)
        if isinstance(value, property) and value.fget:
            returns = inspect.signature(value.fget).return_annotation
            yield f"  property {member}: {returns}"
        elif isinstance(value, classmethod):
            for line in _function(member, value.__func__):
                yield f"  classmethod {line}"
        elif inspect.isfunction(value) and value.__module__.startswith("workclock"):
            for line in _function(member, value):
                yield f"  {line}"


def render() -> str:
    lines = []
    for module_name in MODULES:
        module = importlib.import_module(module_name)
        lines += [f"# {module_name}", ""]
        for name in sorted(module.__all__):
            value = getattr(module, name)
            if inspect.isclass(value):
                lines += _class(name, value)
            elif inspect.isfunction(value):
                lines += _function(name, value)
            elif name == "__version__":
                lines.append(f"{name}: {type(value).__name__}")
            else:
                names = [
                    getattr(v, "__name__", repr(v)) for v in typing.get_args(value)
                ]
                lines.append(f"{name} = {' | '.join(names)}")
            lines.append("")
    return "\n".join(lines).rstrip() + "\n"


if __name__ == "__main__":
    SNAPSHOT.write_text(render(), encoding="utf-8", newline="\n")
