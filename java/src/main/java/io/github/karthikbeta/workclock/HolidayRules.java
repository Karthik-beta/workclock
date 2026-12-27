// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

package io.github.karthikbeta.workclock;

import java.lang.foreign.MemorySegment;
import java.time.LocalDate;
import java.util.List;
import java.util.Objects;

/** Recurring holidays. */
public final class HolidayRules {
    private HolidayRules() {
    }

    /**
     * Expands a schedule-v1 recurring holiday group into ascending dates. Its {@code years} is an
     * inclusive {@code [first, last]} pair, not a list: {@code [2026, 2030]} means all five years. The
     * Rust, Python and JavaScript packages take individual years instead.
     */
    public static List<LocalDate> expand(String groupJson) {
        Objects.requireNonNull(groupJson, "groupJson");
        // The library rejects anything that is not exactly one group, so the text is embedded as is.
        var request = "{\"op\":\"expand_holidays\",\"input\":" + groupJson + "}";
        return Wire.list(Native.request(MemorySegment.NULL, request).get("dates"), Wire::date);
    }
}
