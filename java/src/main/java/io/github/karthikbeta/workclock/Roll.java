// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

package io.github.karthikbeta.workclock;

/** How {@link Schedule#addBusinessDays} moves a date that is not a business day. */
public enum Roll {
    FOLLOWING,
    PRECEDING,
    MODIFIED_FOLLOWING,
    MODIFIED_PRECEDING
}
