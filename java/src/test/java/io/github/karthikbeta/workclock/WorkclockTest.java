// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

package io.github.karthikbeta.workclock;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalTime;
import java.time.ZoneOffset;
import java.time.format.DateTimeFormatter;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.stream.Collectors;
import java.util.stream.IntStream;

/** Arguments are pairs of conformance stream and transcript paths. */
public final class WorkclockTest {
    private static final String OFFICE = """
        {"spec":1,"schedule":{"type":"rules","zone":"UTC","workdays":[\
        {"start":"09:00","end":"17:00","days":["mon","tue","wed","thu","fri"]}]}}""";
    private static final Instant MONDAY = Instant.parse("2026-01-05T09:00:00Z");
    private static final DateTimeFormatter STAMP =
        DateTimeFormatter.ofPattern("uuuu-MM-dd'T'HH:mm:ss.SSS'Z'", Locale.ROOT).withZone(ZoneOffset.UTC);

    private static int failures;

    public static void main(String[] args) throws IOException {
        if (args.length == 0 || args.length % 2 != 0) {
            System.err.println("usage: WorkclockTest <stream.jsonl> <transcript.jsonl> [...]");
            System.exit(2);
        }

        json();
        errorMapping();
        precision();
        closing();
        concurrency();
        for (var i = 0; i < args.length; i += 2) {
            replay(Path.of(args[i]), Path.of(args[i + 1]));
        }

        System.out.println(failures == 0 ? "All checks passed." : failures + " check(s) failed.");
        System.exit(failures == 0 ? 0 : 1);
    }

    private static void check(boolean ok, String name) {
        if (!ok) {
            failures++;
            System.err.println("FAIL: " + name);
        }
    }

    private static void raises(Class<? extends Exception> type, Runnable action, String name) {
        try {
            action.run();
            check(false, name + ": no exception");
        } catch (Exception error) {
            check(type.isInstance(error), name + ": " + error);
        }
    }

    private static void json() {
        var text = "{\"a\":[0,-9223372036854775808,true,false,null,{}],\"b\":\"\\\"\\\\\\n\\u0001\u00e9\"}";
        check(Json.write(Json.parse(text)).equals(text), "JSON round trip");
        check(Json.parse(" [ \"\\/\\u00e9\" ] ").equals(List.of("/\u00e9")), "JSON escapes and space");
        var invalid = List.of(
            "", "{", "[1,]", "{\"a\":1,}", "{\"a\" 1}", "{a:1}", "{\"a\":1,\"a\":2}", "01", "1.5", "1e3", "-",
            "+1", "9223372036854775808", "tru", "\"a", "\"\\x\"", "\"\\u12g4\"", "\"\n\"", "1 2",
            "[".repeat(1000));
        for (var bad : invalid) {
            raises(IllegalArgumentException.class, () -> Json.parse(bad), "JSON " + bad);
        }
    }

    private static void errorMapping() {
        var codes = List.of(
            "invalid_argument", "invalid_json", "unsupported_version", "invalid_value", "limit_exceeded",
            "unsupported_operation", "unknown_zone", "invalid_holiday_rule", "no_working_time", "out_of_range",
            "internal_error");
        for (var code : codes) {
            var error = WorkclockException.fromCode(code);
            var name = Arrays.stream(code.split("_"))
                .map(word -> word.substring(0, 1).toUpperCase(Locale.ROOT) + word.substring(1))
                .collect(Collectors.joining());
            check(error.code().equals(code), "code " + code);
            check(error.getClass().getSimpleName().equals(name), "type for " + code);
        }

        try (var office = Schedule.fromJson(OFFICE)) {
            raises(WorkclockException.InvalidJson.class, () -> Schedule.fromJson("{"), "malformed document");
            raises(WorkclockException.UnsupportedVersion.class,
                () -> Schedule.fromJson(OFFICE.replace("\"spec\":1", "\"spec\":2")), "spec 2");
            raises(WorkclockException.InvalidValue.class,
                () -> Schedule.fromJson(OFFICE.replace(
                    "\"UTC\",", "\"UTC\",\"holidays\":[{\"ranges\":[[\"2026-01-02\",\"2026-01-01\"]]}],")),
                "reversed range");
            raises(WorkclockException.UnknownZone.class,
                () -> Schedule.fromJson(OFFICE.replace("UTC", "Mars/Olympus")), "zone");
            raises(WorkclockException.NoWorkingTime.class,
                () -> Schedule.fromJson("{\"spec\":1,\"schedule\":{\"type\":\"rules\",\"zone\":\"UTC\"}}"),
                "no rules");
            raises(WorkclockException.LimitExceeded.class,
                () -> Schedule.fromJson(" ".repeat(65_537)), "document limit");
            raises(WorkclockException.LimitExceeded.class,
                () -> office.periods(Instant.parse("2000-01-01T00:00:00Z"), Instant.parse("2040-01-01T00:00:00Z")),
                "period limit");
            raises(WorkclockException.OutOfRange.class,
                () -> office.add(Instant.parse("9999-12-30T16:00:00Z"), Duration.ofHours(2)), "engine range");
            raises(WorkclockException.OutOfRange.class, () -> office.isWorking(Instant.MAX), "input range");
            var last = Instant.parse("9999-12-30T22:00:00.999999999Z");
            check(!office.isWorking(last), "last instant");
            raises(WorkclockException.OutOfRange.class,
                () -> office.isWorking(last.plusNanos(1)), "after the last instant");
            var first = Instant.parse("-009999-01-02T01:59:59Z");
            check(!office.isWorking(first), "first instant");
            raises(WorkclockException.OutOfRange.class,
                () -> office.isWorking(first.minusNanos(1)), "before the first instant");
            raises(WorkclockException.OutOfRange.class, () -> office.isBusinessDay(LocalDate.MIN), "date range");
            raises(WorkclockException.InvalidHolidayRule.class,
                () -> HolidayRules.expand(
                    "{\"years\":[2026,2026],\"holidays\":[{\"type\":\"fixed\",\"month\":13,\"day\":1}]}"),
                "month 13");
        }

        var node = Json.write(((Map<?, ?>) Json.parse(OFFICE)).get("schedule"));
        var union = "{\"spec\":1,\"schedule\":{\"type\":\"combined\",\"op\":\"union\",\"left\":" + node
            + ",\"right\":" + node + "}}";
        try (var combined = Schedule.fromJson(union)) {
            raises(WorkclockException.UnsupportedOperation.class,
                () -> combined.hoursOn(LocalDate.of(2026, 1, 5)), "combined");
        }
    }

    private static void precision() {
        try (var office = Schedule.fromJson(OFFICE)) {
            for (var nanoseconds : new long[] {1, 600_000_000, 1_000_000_000, 1_500_000_001}) {
                var part = Duration.ofNanos(nanoseconds);
                var later = MONDAY.plus(part);
                check(office.between(MONDAY, later).equals(part), "between " + part);
                check(office.between(later, MONDAY).equals(part.negated()), "between -" + part);
                check(office.add(MONDAY, part).equals(later), "add " + part);
                check(office.add(later, part.negated()).equals(MONDAY), "add -" + part);
                check(office.sub(later, part).equals(MONDAY), "sub " + part);
                check(office.sub(MONDAY, part.negated()).equals(later), "sub -" + part);
            }
            var evening = Instant.parse("2026-01-05T16:59:59.4Z");
            var night = Instant.parse("2026-01-05T20:00:00Z");
            var morning = Instant.parse("2026-01-06T09:00:00.6Z");
            var parts = office.between(evening, night).plus(office.between(night, morning));
            check(parts.equals(Duration.ofMillis(1200)), "two 0.6 s parts");
            check(office.add(evening, parts).equals(morning), "fraction across a night");
            check(office.add(MONDAY.plusNanos(1), Duration.ZERO).equals(MONDAY.plusNanos(1)), "nanosecond round trip");
            check(office.status(MONDAY).equals(new Status(true, Instant.parse("2026-01-05T17:00:00Z"), null)),
                "status");

            // 1 January of year -1 is a Friday.
            var friday = LocalDate.of(-1, 1, 1);
            check(office.isBusinessDay(friday), "negative year date");
            check(office.addBusinessDays(friday, 0).equals(friday), "negative year date result");
            var early = Instant.parse("-000001-01-01T10:00:00Z");
            check(office.add(early, Duration.ZERO).equals(early), "negative year instant");
        }

        try (var nano = Schedule.fromJson(OFFICE.replace("09:00", "09:00:00.000000001"))) {
            var start = nano.nextPeriod(Instant.parse("2026-01-05T00:00:00Z")).start();
            check(start.equals(MONDAY.plusNanos(1)), "1 ns result");
        }
    }

    private static void closing() {
        var schedule = Schedule.fromJson(OFFICE);
        schedule.close();
        schedule.close();
        raises(IllegalStateException.class, () -> schedule.isWorking(MONDAY), "use after close");
    }

    private static void concurrency() {
        var wrong = new AtomicInteger();
        var due = Instant.parse("2026-01-06T10:00:00Z");
        try (var shared = Schedule.fromJson(OFFICE)) {
            IntStream.range(0, 10_000).parallel().forEach(i -> {
                if (!shared.add(MONDAY, Duration.ofHours(9)).equals(due)) {
                    wrong.incrementAndGet();
                }
            });
        }
        check(wrong.get() == 0, "concurrent calls");

        var closing = Schedule.fromJson(OFFICE);
        IntStream.range(0, 10_000).parallel().forEach(i -> {
            if (i == 100) {
                closing.close();
            }
            try {
                if (!closing.isWorking(MONDAY)) {
                    wrong.incrementAndGet();
                }
            } catch (IllegalStateException expected) {
                // Closed by another task.
            }
        });
        check(wrong.get() == 0, "close during calls");
    }

    private static void replay(Path source, Path target) throws IOException {
        var cases = 0;
        try (var transcript = Files.newBufferedWriter(target, StandardCharsets.UTF_8)) {
            for (var line : Files.readAllLines(source, StandardCharsets.UTF_8)) {
                var record = (Map<?, ?>) Json.parse(line);
                var id = (String) record.get("id");
                Map<String, Object> result;
                try {
                    result = run(record);
                } catch (WorkclockException error) {
                    result = Map.of("error", error.code());
                } catch (Exception error) {
                    check(false, "case " + id + ": " + error);
                    continue;
                }

                var row = new LinkedHashMap<String, Object>();
                row.put("id", id);
                row.put("result", result);
                transcript.write(Json.write(row) + "\n");
                cases++;
            }
        }

        check(cases > 0, source + ": no cases");
        System.out.println("Replayed " + cases + " cases from " + source + ".");
    }

    // The transcript requires object members in lexicographic order.
    private static Map<String, Object> run(Map<?, ?> record) {
        var op = (String) record.get("op");
        var input = (Map<?, ?>) record.get("input");
        var document = record.get("schedule");
        if (document == null) {
            return Map.of("dates", HolidayRules.expand(Json.write(input)).stream().map(LocalDate::toString).toList());
        }

        try (var schedule = Schedule.fromJson(Json.write(document))) {
            return switch (op) {
                case "build" -> Map.of("built", true);
                case "between" -> worked(schedule.between(time(input, "a"), time(input, "b")));
                case "add" -> one("instant", stamp(schedule.add(time(input, "t"), duration(input))));
                case "sub" -> one("instant", stamp(schedule.sub(time(input, "t"), duration(input))));
                case "is_working" -> Map.of("working", schedule.isWorking(time(input, "t")));
                case "status" -> {
                    var status = schedule.status(time(input, "t"));
                    var change = new TreeMap<String, Object>();
                    change.put("change", stamp(status.isOpen() ? status.closesAt() : status.opensAt()));
                    change.put("is_open", status.isOpen());
                    yield Map.of("status", change);
                }
                case "next_period" -> Map.of("period", span(schedule.nextPeriod(time(input, "t"))));
                case "previous_period" -> Map.of("period", span(schedule.previousPeriod(time(input, "t"))));
                case "next_change" -> one("change", stamp(schedule.nextChange(time(input, "t"))));
                case "previous_change" -> one("change", stamp(schedule.previousChange(time(input, "t"))));
                case "periods" -> Map.of("periods", spans(schedule.periods(time(input, "a"), time(input, "b"))));
                case "hours_on" -> Map.of("periods", spans(schedule.hoursOn(date(input, "date"))));
                case "is_business_day" -> Map.of("business_day", schedule.isBusinessDay(date(input, "date")));
                case "business_days" -> Map.of("count", schedule.businessDays(date(input, "a"), date(input, "b")));
                case "add_business_days" -> {
                    var name = (String) input.get("roll");
                    var roll = name == null ? Roll.FOLLOWING : Roll.valueOf(name.toUpperCase(Locale.ROOT));
                    var moved = schedule.addBusinessDays(date(input, "date"), (Long) input.get("n"), roll);
                    yield Map.of("date", moved.toString());
                }
                case "business_date_of" -> {
                    var text = (String) input.get("cutoff");
                    var cutoff = text == null ? null : LocalTime.parse(text);
                    yield Map.of("date", schedule.businessDateOf(time(input, "t"), cutoff).toString());
                }
                default -> throw new IllegalStateException("unknown operation " + op);
            };
        }
    }

    // Map.of rejects the null that a missing change needs.
    private static Map<String, Object> one(String key, Object value) {
        var map = new TreeMap<String, Object>();
        map.put(key, value);
        return map;
    }

    private static Instant time(Map<?, ?> input, String name) {
        return Instant.parse((String) input.get(name));
    }

    private static LocalDate date(Map<?, ?> input, String name) {
        return LocalDate.parse((String) input.get(name));
    }

    private static Duration duration(Map<?, ?> input) {
        var nanoseconds = (Long) input.get("nanoseconds");
        return Duration.ofSeconds((Long) input.get("seconds"), nanoseconds == null ? 0 : nanoseconds);
    }

    private static Map<String, Object> worked(Duration value) {
        var sign = value.isNegative() ? -1L : 1L;
        var size = value.abs();
        var map = one("seconds", sign * size.getSeconds());
        if (size.getNano() != 0) {
            map.put("nanoseconds", sign * size.getNano());
        }
        return map;
    }

    private static String stamp(Instant value) {
        return value == null ? null : STAMP.format(value);
    }

    private static List<String> span(Interval period) {
        return List.of(stamp(period.start()), stamp(period.end()));
    }

    private static List<List<String>> spans(List<Interval> periods) {
        return periods.stream().map(WorkclockTest::span).toList();
    }
}
