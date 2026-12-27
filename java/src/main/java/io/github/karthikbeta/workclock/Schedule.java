// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

package io.github.karthikbeta.workclock;

import java.lang.foreign.MemorySegment;
import java.lang.ref.Cleaner;
import java.lang.ref.Reference;
import java.time.Duration;
import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalTime;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.concurrent.locks.ReentrantReadWriteLock;

/**
 * A schedule built from a schedule-v1 document. It is immutable and safe to share between threads.
 * Day-based operations need a rule schedule. {@link #close()} waits for running calls; a call on a
 * closed schedule throws {@link IllegalStateException}.
 */
public final class Schedule implements AutoCloseable {
    private static final Cleaner CLEANER = Cleaner.create();

    private final ReentrantReadWriteLock lock = new ReentrantReadWriteLock();
    private final MemorySegment handle;
    private final Cleaner.Cleanable cleanable;
    private boolean closed;

    private Schedule(MemorySegment handle) {
        this.handle = handle;
        this.cleanable = CLEANER.register(this, () -> Native.free(handle));
    }

    public static Schedule fromJson(String json) {
        Objects.requireNonNull(json, "json");
        return new Schedule(Native.newSchedule(json));
    }

    /** Working time from {@code a} to {@code b}, negative if {@code b} is before {@code a}. */
    public Duration between(Instant a, Instant b) {
        return Wire.duration(call("between", pair(Wire.instant(a), Wire.instant(b))));
    }

    /** Adds working time. */
    public Instant add(Instant t, Duration duration) {
        return shift("add", t, duration);
    }

    /** Subtracts working time. */
    public Instant sub(Instant t, Duration duration) {
        return shift("sub", t, duration);
    }

    public boolean isWorking(Instant t) {
        return (Boolean) call("is_working", at(t), "working");
    }

    public Status status(Instant t) {
        var status = (Map<?, ?>) call("status", at(t), "status");
        var open = (Boolean) status.get("is_open");
        var change = Wire.change(status.get("change"));
        return new Status(open, open ? change : null, open ? null : change);
    }

    public Interval nextPeriod(Instant t) {
        return Wire.interval(call("next_period", at(t), "period"));
    }

    public Interval previousPeriod(Instant t) {
        return Wire.interval(call("previous_period", at(t), "period"));
    }

    /** The next change after {@code t}, or null if there is none. */
    public Instant nextChange(Instant t) {
        return Wire.change(call("next_change", at(t), "change"));
    }

    /** The last change at or before {@code t}, or null if there is none. */
    public Instant previousChange(Instant t) {
        return Wire.change(call("previous_change", at(t), "change"));
    }

    public List<Interval> periods(Instant a, Instant b) {
        return Wire.list(call("periods", pair(Wire.instant(a), Wire.instant(b)), "periods"), Wire::interval);
    }

    public List<Interval> hoursOn(LocalDate date) {
        return Wire.list(call("hours_on", on(date), "periods"), Wire::interval);
    }

    public boolean isBusinessDay(LocalDate date) {
        return (Boolean) call("is_business_day", on(date), "business_day");
    }

    public long businessDays(LocalDate a, LocalDate b) {
        return (Long) call("business_days", pair(Wire.date(a), Wire.date(b)), "count");
    }

    public LocalDate addBusinessDays(LocalDate date, long n) {
        return addBusinessDays(date, n, Roll.FOLLOWING);
    }

    public LocalDate addBusinessDays(LocalDate date, long n, Roll roll) {
        var input = on(date);
        input.put("n", n);
        input.put("roll", roll.name().toLowerCase(Locale.ROOT));
        return Wire.date(call("add_business_days", input, "date"));
    }

    public LocalDate businessDateOf(Instant t) {
        return businessDateOf(t, null);
    }

    /** {@code cutoff} may be null. */
    public LocalDate businessDateOf(Instant t, LocalTime cutoff) {
        var input = at(t);
        if (cutoff != null) {
            input.put("cutoff", cutoff.toString());
        }
        return Wire.date(call("business_date_of", input, "date"));
    }

    @Override
    public void close() {
        lock.writeLock().lock();
        try {
            closed = true;
            cleanable.clean();
        } finally {
            lock.writeLock().unlock();
        }
    }

    private static Map<String, Object> at(Instant t) {
        return new HashMap<>(Map.of("t", Wire.instant(t)));
    }

    private static Map<String, Object> on(LocalDate date) {
        return new HashMap<>(Map.of("date", Wire.date(date)));
    }

    private static Map<String, Object> pair(String a, String b) {
        return Map.of("a", a, "b", b);
    }

    private Instant shift(String op, Instant t, Duration duration) {
        var seconds = duration.getSeconds();
        long nanoseconds = duration.getNano();
        // Duration counts its nanoseconds up from the second below; the ABI wants equal signs.
        if (seconds < 0 && nanoseconds > 0) {
            seconds++;
            nanoseconds -= 1_000_000_000;
        }
        var input = at(t);
        input.put("seconds", seconds);
        input.put("nanoseconds", nanoseconds);
        return Wire.instant(call(op, input, "instant"));
    }

    private Object call(String op, Map<String, Object> input, String result) {
        return call(op, input).get(result);
    }

    private Map<?, ?> call(String op, Map<String, Object> input) {
        var request = Json.write(Map.of("op", op, "input", input));
        lock.readLock().lock();
        try {
            if (closed) {
                throw new IllegalStateException("the schedule is closed");
            }
            return Native.request(handle, request);
        } finally {
            lock.readLock().unlock();
            // Keeps the cleaner from freeing the handle while the native call runs.
            Reference.reachabilityFence(this);
        }
    }
}
