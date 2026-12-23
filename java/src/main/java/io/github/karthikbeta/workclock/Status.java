// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

package io.github.karthikbeta.workclock;

import java.time.Instant;

/** Whether a schedule is open, and when that next changes. A time that does not apply is null. */
public record Status(boolean isOpen, Instant closesAt, Instant opensAt) {
}
