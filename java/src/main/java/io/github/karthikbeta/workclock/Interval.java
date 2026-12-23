// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

package io.github.karthikbeta.workclock;

import java.time.Instant;

/** A working period from {@code start} (inclusive) to {@code end} (exclusive). */
public record Interval(Instant start, Instant end) {
}
