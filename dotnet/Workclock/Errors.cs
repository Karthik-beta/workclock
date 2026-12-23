// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

namespace Workclock;

/// <summary>Base class for workclock errors. <see cref="Code"/> is the C ABI error code.</summary>
public abstract class WorkclockException : Exception
{
    private protected WorkclockException(string code, string? message = null)
        : base(message ?? $"workclock: {code}") => Code = code;

    public string Code { get; }

    internal static WorkclockException FromCode(string code) => code switch
    {
        "invalid_argument" => new InvalidArgumentException(),
        "invalid_json" => new InvalidJsonException(),
        "unsupported_version" => new UnsupportedVersionException(),
        "invalid_value" => new InvalidValueException(),
        "limit_exceeded" => new LimitExceededException(),
        "unsupported_operation" => new UnsupportedOperationException(),
        "unknown_zone" => new UnknownZoneException(),
        "invalid_holiday_rule" => new InvalidHolidayRuleException(),
        "no_working_time" => new NoWorkingTimeException(),
        "out_of_range" => new OutOfRangeException(),
        _ => new InternalErrorException(),
    };
}

public sealed class InvalidArgumentException : WorkclockException
{
    internal InvalidArgumentException() : base("invalid_argument") { }
}

public sealed class InvalidJsonException : WorkclockException
{
    internal InvalidJsonException() : base("invalid_json") { }
}

public sealed class UnsupportedVersionException : WorkclockException
{
    internal UnsupportedVersionException() : base("unsupported_version") { }
}

public sealed class InvalidValueException : WorkclockException
{
    internal InvalidValueException() : base("invalid_value") { }
}

public sealed class LimitExceededException : WorkclockException
{
    internal LimitExceededException() : base("limit_exceeded") { }
}

public sealed class UnsupportedOperationException : WorkclockException
{
    internal UnsupportedOperationException() : base("unsupported_operation") { }
}

public sealed class UnknownZoneException : WorkclockException
{
    internal UnknownZoneException() : base("unknown_zone") { }
}

public sealed class InvalidHolidayRuleException : WorkclockException
{
    internal InvalidHolidayRuleException() : base("invalid_holiday_rule") { }
}

public sealed class NoWorkingTimeException : WorkclockException
{
    internal NoWorkingTimeException() : base("no_working_time") { }
}

/// <summary>A value is outside what the engine or the .NET type can represent exactly.</summary>
public sealed class OutOfRangeException : WorkclockException
{
    internal OutOfRangeException(string? message = null) : base("out_of_range", message) { }
}

public sealed class InternalErrorException : WorkclockException
{
    internal InternalErrorException() : base("internal_error") { }
}
