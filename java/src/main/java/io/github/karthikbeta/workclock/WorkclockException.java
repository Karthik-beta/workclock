// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

package io.github.karthikbeta.workclock;

/** Base class for workclock errors. {@link #code()} is the C ABI error code. */
public abstract class WorkclockException extends RuntimeException {
    private final String code;

    private WorkclockException(String code, String message) {
        super(message);
        this.code = code;
    }

    private WorkclockException(String code) {
        this(code, "workclock: " + code);
    }

    public String code() {
        return code;
    }

    static WorkclockException fromCode(String code) {
        return switch (code) {
            case "invalid_argument" -> new InvalidArgument();
            case "invalid_json" -> new InvalidJson();
            case "unsupported_version" -> new UnsupportedVersion();
            case "invalid_value" -> new InvalidValue();
            case "limit_exceeded" -> new LimitExceeded();
            case "unsupported_operation" -> new UnsupportedOperation();
            case "unknown_zone" -> new UnknownZone();
            case "invalid_holiday_rule" -> new InvalidHolidayRule();
            case "no_working_time" -> new NoWorkingTime();
            case "out_of_range" -> new OutOfRange();
            default -> new InternalError();
        };
    }

    public static final class InvalidArgument extends WorkclockException {
        InvalidArgument() {
            super("invalid_argument");
        }
    }

    public static final class InvalidJson extends WorkclockException {
        InvalidJson() {
            super("invalid_json");
        }
    }

    public static final class UnsupportedVersion extends WorkclockException {
        UnsupportedVersion() {
            super("unsupported_version");
        }
    }

    public static final class InvalidValue extends WorkclockException {
        InvalidValue() {
            super("invalid_value");
        }
    }

    public static final class LimitExceeded extends WorkclockException {
        LimitExceeded() {
            super("limit_exceeded");
        }
    }

    public static final class UnsupportedOperation extends WorkclockException {
        UnsupportedOperation() {
            super("unsupported_operation");
        }
    }

    public static final class UnknownZone extends WorkclockException {
        UnknownZone() {
            super("unknown_zone");
        }
    }

    public static final class InvalidHolidayRule extends WorkclockException {
        InvalidHolidayRule() {
            super("invalid_holiday_rule");
        }
    }

    public static final class NoWorkingTime extends WorkclockException {
        NoWorkingTime() {
            super("no_working_time");
        }
    }

    /** A value is outside what the engine can represent. */
    public static final class OutOfRange extends WorkclockException {
        OutOfRange() {
            super("out_of_range");
        }

        OutOfRange(String message) {
            super("out_of_range", message);
        }
    }

    public static final class InternalError extends WorkclockException {
        InternalError() {
            super("internal_error");
        }
    }
}
