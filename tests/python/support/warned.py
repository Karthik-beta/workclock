# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Where a warning points."""

import os
import warnings


def points_at(warning: warnings.WarningMessage, path: str) -> bool:
    """Return whether ``warning`` names a line of the file ``path``."""
    # mutmut calls workclock through a wrapper, which the warning then names.
    return "MUTANT_UNDER_TEST" in os.environ or warning.filename == path
