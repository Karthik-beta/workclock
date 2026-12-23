// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

using System.Globalization;
using System.Text.Json;

namespace Workclock;

internal static class Wire
{
    private static readonly DateTime LastInstant = new(9999, 12, 30, 22, 0, 0, DateTimeKind.Utc);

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
