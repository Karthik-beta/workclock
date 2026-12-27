#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks verification-check.py on the real files, then on broken copies.

Run from anywhere: python3 .github/scripts/verification_check_test.py
"""

import importlib.util
import shutil
import tempfile
from pathlib import Path

SCRIPT = Path(__file__).with_name("verification-check.py")
ROOT = SCRIPT.parents[2]

spec = importlib.util.spec_from_file_location("verification_check", SCRIPT)
assert spec is not None
assert spec.loader is not None
checker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(checker)


def main() -> None:
    """Run the checks."""
    assert checker.check(ROOT) == []

    kernel = (ROOT / checker.KERNEL).read_text(encoding="utf-8")
    for addition in (
        "#[cfg(verus_only)]\nfn f() {}",
        "#[cfg(not(verus_only))]\nuse std::fmt;",
        "#[cfg(kani)]\nfn f() {}",
        "#[cfg(test)]\nfn f() {}",
        'const C: bool = cfg!(feature = "x");',
        "#[cfg_attr(verus_only, verus_spec(ensures true), inline)]\nfn f() {}",
        "#[cfg_attr(verus_only, verus_verify(external_body))]\nfn f() {}",
        "#[cfg_attr(not(verus_only), derive(Debug, PartialEq, Eq))]\nstruct S;",
        "macro_rules! proof { ($($s:tt)*) => { $($s)* }; }\n#[cfg(x)]\nfn f() {}",
        'include!("other.rs");',
        "/* // */ fn f() {}",
    ):
        assert checker.kernel_errors(f"{kernel}\n{addition}\n"), addition

    def items(source: str) -> tuple[set[str], int]:
        names, errors = checker.assumed_items("x.rs", source)
        return names, len(errors)

    assert items("/// TRUSTED: why.\npub open spec fn f() -> bool {\n") == ({"f"}, 0)
    assert items(
        "// TRUSTED\npub assume_specification[ <[T]>::len ](s: &[T]) -> usize;\n"
    ) == ({"<[T]>::len"}, 0)
    assert items("#[verifier::external_body]\nfn f() {}\n") == (set(), 1)
    assert items("pub axiom fn a()\n") == (set(), 1)
    assert items("pub assume_specification[ <[T]>::len ](s: &[T]);\n") == (set(), 1)
    assert items("#[verifier::external_fn_specification]\nfn f() {}\n") == (set(), 1)
    assert items("fn f() {\n    // TRUSTED\n    g();\n}\n") == (set(), 1)

    table = "\n## Trusted items\n\n| Item | Why |\n|---|---|\n| `f` | x |\n\n## Next\n"
    assert checker.listed_items(f"# V{table}| `g` |\n") == {"f"}
    # The document and the code differ, each way round.
    row = "| `bounded` |"
    for path, old, new, report in (
        (checker.DOCUMENT, row, "| bounded |", "bounded is trusted in the code"),
        (checker.DOCUMENT, row, f"| `extra` | x | y |\n{row}", "extra is listed"),
        (
            "verification/src/spec.rs",
            "TRUSTED for the search",
            "For the search",
            "bounded is listed",
        ),
    ):
        with tempfile.TemporaryDirectory() as folder:
            copy = Path(folder)
            for name in (checker.KERNEL, checker.DOCUMENT, "verification/src/spec.rs"):
                (copy / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(ROOT / name, copy / name)
            text = (copy / path).read_text(encoding="utf-8")
            assert old in text, old
            (copy / path).write_text(text.replace(old, new, 1), encoding="utf-8")
            problems = checker.check(copy)
            assert len(problems) == 1, problems
            assert report in problems[0], problems
    print("verification-check.py: all checks passed")


if __name__ == "__main__":
    main()
