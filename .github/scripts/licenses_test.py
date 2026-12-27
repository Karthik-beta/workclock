#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks that licenses.py finds license files and fails without one.

Run from anywhere: python3 .github/scripts/licenses_test.py
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from licenses import notices

with tempfile.TemporaryDirectory() as scratch:
    crate = Path(scratch)
    (crate / "NOTICE").write_text("a notice", encoding="utf-8")
    (crate / "README.md").write_text("a readme", encoding="utf-8")
    message = ""
    try:
        notices("example 1.0.0", crate)
    except SystemExit as error:
        message = str(error)
    assert "example 1.0.0 has no license file" in message

    (crate / "license-mit").write_text("the license", encoding="utf-8")
    text = notices("example 1.0.0", crate)
    assert "a notice" in text
    assert "the license" in text
    assert "a readme" not in text
