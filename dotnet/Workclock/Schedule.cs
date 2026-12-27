// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Workclock;

/// <summary>How <see cref="Schedule.AddBusinessDays"/> moves a date that is not a business day.</summary>
public enum Roll
{
    Following,
    Preceding,
    ModifiedFollowing,
    ModifiedPreceding,
}

/// <summary>Whether a schedule is open, and when that next changes, if it ever does.</summary>
public sealed record Status(bool IsOpen, DateTimeOffset? ClosesAt, DateTimeOffset? OpensAt);

/// <summary>
/// A schedule built from a schedule-v1 document. It is immutable and safe to share between threads.
/// Returned instants are in UTC. Day-based operations need a rule schedule.
/// Instants are <see cref="DateTimeOffset"/>s, or <see cref="DateTime"/>s of kind Utc or Local. A
/// DateTime of unspecified kind names no instant and throws <see cref="ArgumentException"/>.
/// </summary>
public sealed class Schedule : IDisposable
{
    private readonly ScheduleHandle handle;

    private Schedule(ScheduleHandle handle) => this.handle = handle;

    public static Schedule FromJson(string json)
    {
        ArgumentNullException.ThrowIfNull(json);
        return new Schedule(Native.NewSchedule(json));
    }

    /// <summary>Working time from <paramref name="a"/> to <paramref name="b"/>, negative if b is before a.</summary>
    public TimeSpan Between(DateTimeOffset a, DateTimeOffset b) =>
        Wire.Duration(Call("between", Pair(Wire.Instant(a), Wire.Instant(b))));

    /// <summary>Adds working time.</summary>
    public DateTimeOffset Add(DateTimeOffset t, TimeSpan duration) => Shift("add", t, duration);

    /// <summary>Subtracts working time.</summary>
    public DateTimeOffset Sub(DateTimeOffset t, TimeSpan duration) => Shift("sub", t, duration);

    public bool IsWorking(DateTimeOffset t) => Call("is_working", At(t), "working").GetBoolean();

    public Status Status(DateTimeOffset t)
    {
        var status = Call("status", At(t), "status");
        var open = status.GetProperty("is_open").GetBoolean();
        var change = Wire.Change(status.GetProperty("change"));
        return new Status(open, open ? change : null, open ? null : change);
    }

    public (DateTimeOffset Start, DateTimeOffset End) NextPeriod(DateTimeOffset t) =>
        Wire.Period(Call("next_period", At(t), "period"));

    public (DateTimeOffset Start, DateTimeOffset End) PreviousPeriod(DateTimeOffset t) =>
        Wire.Period(Call("previous_period", At(t), "period"));

    public DateTimeOffset? NextChange(DateTimeOffset t) => Wire.Change(Call("next_change", At(t), "change"));

    public DateTimeOffset? PreviousChange(DateTimeOffset t) =>
        Wire.Change(Call("previous_change", At(t), "change"));

    public IReadOnlyList<(DateTimeOffset Start, DateTimeOffset End)> Periods(DateTimeOffset a, DateTimeOffset b) =>
        Wire.List(Call("periods", Pair(Wire.Instant(a), Wire.Instant(b)), "periods"), Wire.Period);

    public IReadOnlyList<(DateTimeOffset Start, DateTimeOffset End)> HoursOn(DateOnly date) =>
        Wire.List(Call("hours_on", On(date), "periods"), Wire.Period);

    public bool IsBusinessDay(DateOnly date) => Call("is_business_day", On(date), "business_day").GetBoolean();

    public long BusinessDays(DateOnly a, DateOnly b) =>
        Call("business_days", Pair(Wire.Date(a), Wire.Date(b)), "count").GetInt64();

    public DateOnly AddBusinessDays(DateOnly date, long n, Roll roll = Roll.Following)
    {
        var name = roll switch
        {
            Roll.Following => "following",
            Roll.Preceding => "preceding",
            Roll.ModifiedFollowing => "modified_following",
            Roll.ModifiedPreceding => "modified_preceding",
            _ => throw new ArgumentOutOfRangeException(nameof(roll)),
        };
        var input = new JsonObject { ["date"] = Wire.Date(date), ["n"] = n, ["roll"] = name };
        return Wire.Date(Call("add_business_days", input, "date"));
    }

    public DateOnly BusinessDateOf(DateTimeOffset t, TimeOnly? cutoff = null)
    {
        var input = At(t);
        input["cutoff"] = cutoff?.ToString("HH:mm:ss.fffffff", CultureInfo.InvariantCulture);
        return Wire.Date(Call("business_date_of", input, "date"));
    }

    // Without these overloads C# would convert a DateTime of unspecified kind to a DateTimeOffset
    // in the machine's zone, so the answer would depend on the server.

    public TimeSpan Between(DateTime a, DateTime b) => Between(Wire.Known(a), Wire.Known(b));

    public TimeSpan Between(DateTime a, DateTimeOffset b) => Between(Wire.Known(a), b);

    public TimeSpan Between(DateTimeOffset a, DateTime b) => Between(a, Wire.Known(b));

    public DateTimeOffset Add(DateTime t, TimeSpan duration) => Add(Wire.Known(t), duration);

    public DateTimeOffset Sub(DateTime t, TimeSpan duration) => Sub(Wire.Known(t), duration);

    public bool IsWorking(DateTime t) => IsWorking(Wire.Known(t));

    public Status Status(DateTime t) => Status(Wire.Known(t));

    public (DateTimeOffset Start, DateTimeOffset End) NextPeriod(DateTime t) => NextPeriod(Wire.Known(t));

    public (DateTimeOffset Start, DateTimeOffset End) PreviousPeriod(DateTime t) => PreviousPeriod(Wire.Known(t));

    public DateTimeOffset? NextChange(DateTime t) => NextChange(Wire.Known(t));

    public DateTimeOffset? PreviousChange(DateTime t) => PreviousChange(Wire.Known(t));

    public IReadOnlyList<(DateTimeOffset Start, DateTimeOffset End)> Periods(DateTime a, DateTime b) =>
        Periods(Wire.Known(a), Wire.Known(b));

    public IReadOnlyList<(DateTimeOffset Start, DateTimeOffset End)> Periods(DateTime a, DateTimeOffset b) =>
        Periods(Wire.Known(a), b);

    public IReadOnlyList<(DateTimeOffset Start, DateTimeOffset End)> Periods(DateTimeOffset a, DateTime b) =>
        Periods(a, Wire.Known(b));

    public DateOnly BusinessDateOf(DateTime t, TimeOnly? cutoff = null) => BusinessDateOf(Wire.Known(t), cutoff);

    public void Dispose() => handle.Dispose();

    private static JsonObject At(DateTimeOffset t) => new() { ["t"] = Wire.Instant(t) };

    private static JsonObject On(DateOnly date) => new() { ["date"] = Wire.Date(date) };

    private static JsonObject Pair(string a, string b) => new() { ["a"] = a, ["b"] = b };

    private DateTimeOffset Shift(string op, DateTimeOffset t, TimeSpan duration)
    {
        var input = At(t);
        input["seconds"] = duration.Ticks / TimeSpan.TicksPerSecond;
        input["nanoseconds"] = duration.Ticks % TimeSpan.TicksPerSecond * TimeSpan.NanosecondsPerTick;
        return Wire.Instant(Call(op, input, "instant"));
    }

    private JsonElement Call(string op, JsonObject input, string result) => Call(op, input).GetProperty(result);

    private JsonElement Call(string op, JsonObject input)
    {
        var request = new JsonObject { ["op"] = op, ["input"] = input };
        return Native.Request(handle, request.ToJsonString());
    }
}

/// <summary>Recurring holidays.</summary>
public static class HolidayRules
{
    /// <summary>
    /// Expands a schedule-v1 recurring holiday group into ascending dates. Its <c>years</c> is an
    /// inclusive <c>[first, last]</c> pair, not a list: <c>[2026, 2030]</c> means all five years. The
    /// Rust, Python and JavaScript packages take individual years instead.
    /// </summary>
    public static IReadOnlyList<DateOnly> Expand(string groupJson)
    {
        ArgumentNullException.ThrowIfNull(groupJson);
        // The library rejects anything that is not exactly one group, so the text is embedded as is.
        var request = $$"""{"op":"expand_holidays","input":{{groupJson}}}""";
        return Wire.List(Native.Request(null, request).GetProperty("dates"), Wire.Date);
    }
}
