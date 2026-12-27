// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

using System.Globalization;
using System.Runtime.CompilerServices;
using System.Text.Json;

namespace Workclock;

internal static class Wire
{
    // The engine's range includes the fraction of its last second.
    private static readonly DateTime LastInstant =
        new DateTime(9999, 12, 30, 22, 0, 0, DateTimeKind.Utc).AddTicks(TimeSpan.TicksPerSecond - 1);

    public static DateTimeOffset Known(DateTime value, [CallerArgumentExpression(nameof(value))] string? name = null) =>
        value.Kind != DateTimeKind.Unspecified
            ? new DateTimeOffset(value)
            : throw new ArgumentException(
                "a DateTime of unspecified kind names no instant; pass a DateTimeOffset or a DateTime of kind Utc or Local",
                name);

    public static string Instant(DateTimeOffset value) =>
        value.UtcDateTime <= LastInstant
            ? value.ToString("O", CultureInfo.InvariantCulture)
            : throw new OutOfRangeException($"{value:O} is after the last supported instant, {LastInstant:O}");

    public static string Date(DateOnly value) => value.ToString("O", CultureInfo.InvariantCulture);

    // Fails on more than seven fraction digits and on years before 1 rather than rounding.
    public static DateTimeOffset Instant(JsonElement value) =>
        DateTimeOffset.TryParseExact(
            value.GetString(),
            "yyyy-MM-dd'T'HH:mm:ss.FFFFFFFK",
            CultureInfo.InvariantCulture,
            DateTimeStyles.None,
            out var result)
            ? result
            : throw new OutOfRangeException($"{value.GetString()} cannot be represented as a DateTimeOffset");

    public static TimeSpan Duration(JsonElement value)
    {
        var seconds = value.GetProperty("seconds").GetInt64();
        var nanoseconds = value.TryGetProperty("nanoseconds", out var part) ? part.GetInt64() : 0;
        return nanoseconds % TimeSpan.NanosecondsPerTick == 0
            ? new TimeSpan(checked((seconds * TimeSpan.TicksPerSecond) + (nanoseconds / TimeSpan.NanosecondsPerTick)))
            : throw new OutOfRangeException($"{seconds} s and {nanoseconds} ns cannot be represented as a TimeSpan");
    }

    public static DateTimeOffset? Change(JsonElement value) =>
        value.ValueKind == JsonValueKind.Null ? null : Instant(value);

    public static (DateTimeOffset Start, DateTimeOffset End) Period(JsonElement value) =>
        (Instant(value[0]), Instant(value[1]));

    public static DateOnly Date(JsonElement value) =>
        DateOnly.TryParseExact(
            value.GetString(), "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.None, out var result)
            ? result
            : throw new OutOfRangeException($"{value.GetString()} cannot be represented as a DateOnly");

    public static IReadOnlyList<T> List<T>(JsonElement array, Func<JsonElement, T> item) =>
        array.EnumerateArray().Select(item).ToArray();
}
