// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

package io.github.karthikbeta.workclock;

import java.time.Duration;
import java.time.Instant;
import java.time.LocalDate;
import java.time.ZoneOffset;
import java.util.List;
import java.util.Map;
import java.util.function.Function;

final class Wire {
    private static final Instant FIRST_INSTANT = Instant.parse("-009999-01-02T01:59:59Z");
    private static final Instant LAST_INSTANT = Instant.parse("9999-12-30T22:00:00.999999999Z");

    private Wire() {
    }

    static String instant(Instant value) {
        if (value.isBefore(FIRST_INSTANT) || value.isAfter(LAST_INSTANT)) {
            throw new WorkclockException.OutOfRange(value + " is outside the supported instants");
        }
        return year(value.atOffset(ZoneOffset.UTC).getYear(), value.toString());
    }

    static String date(LocalDate value) {
        if (value.getYear() < -9999 || value.getYear() > 9999) {
            throw new WorkclockException.OutOfRange(value + " is outside the supported dates");
        }
        return year(value.getYear(), value.toString());
    }

    // The ABI writes negative years with six digits; java.time writes four.
    private static String year(int year, String text) {
        return year < 0 ? String.format("-%06d", -year) + text.substring(text.indexOf('-', 1)) : text;
    }

    static Instant instant(Object value) {
        return Instant.parse((String) value);
    }

    static Duration duration(Map<?, ?> value) {
        var nanoseconds = (Long) value.get("nanoseconds");
        return Duration.ofSeconds((Long) value.get("seconds"), nanoseconds == null ? 0 : nanoseconds);
    }

    static Instant change(Object value) {
        return value == null ? null : instant(value);
    }

    static Interval interval(Object value) {
        var pair = (List<?>) value;
        return new Interval(instant(pair.get(0)), instant(pair.get(1)));
    }

    static LocalDate date(Object value) {
        return LocalDate.parse((String) value);
    }

    static <T> List<T> list(Object array, Function<Object, T> item) {
        return ((List<?>) array).stream().map(item).toList();
    }
}
