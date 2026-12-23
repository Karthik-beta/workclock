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

    /// <summary>Working time from <paramref name="a"/> to <paramref name="b"/>, truncated toward zero to whole seconds.</summary>
    public TimeSpan Between(DateTimeOffset a, DateTimeOffset b)
    {
        var seconds = Call("between", Pair(Wire.Instant(a), Wire.Instant(b)), "seconds").GetInt64();
        return new TimeSpan(checked(seconds * TimeSpan.TicksPerSecond));
    }

    /// <summary>Adds working time. <paramref name="duration"/> must be a whole number of seconds.</summary>
    public DateTimeOffset Add(DateTimeOffset t, TimeSpan duration) => Shift("add", t, duration);

    /// <summary>Subtracts working time. <paramref name="duration"/> must be a whole number of seconds.</summary>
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

    public void Dispose() => handle.Dispose();

    private static JsonObject At(DateTimeOffset t) => new() { ["t"] = Wire.Instant(t) };

    private static JsonObject On(DateOnly date) => new() { ["date"] = Wire.Date(date) };

    private static JsonObject Pair(string a, string b) => new() { ["a"] = a, ["b"] = b };

    private DateTimeOffset Shift(string op, DateTimeOffset t, TimeSpan duration)
    {
        if (duration.Ticks % TimeSpan.TicksPerSecond != 0)
        {
            throw new ArgumentException("duration must be a whole number of seconds", nameof(duration));
        }

        var input = At(t);
        input["seconds"] = duration.Ticks / TimeSpan.TicksPerSecond;
        return Wire.Instant(Call(op, input, "instant"));
    }

    private JsonElement Call(string op, JsonObject input, string result)
    {
        var request = new JsonObject { ["op"] = op, ["input"] = input };
        return Native.Request(handle, request.ToJsonString()).GetProperty(result);
    }
}

/// <summary>Recurring holidays.</summary>
public static class HolidayRules
{
    /// <summary>Expands a schedule-v1 recurring holiday group into ascending dates.</summary>
    public static IReadOnlyList<DateOnly> Expand(string groupJson)
    {
        ArgumentNullException.ThrowIfNull(groupJson);
        // The library rejects anything that is not exactly one group, so the text is embedded as is.
        var request = $$"""{"op":"expand_holidays","input":{{groupJson}}}""";
        return Wire.List(Native.Request(null, request).GetProperty("dates"), Wire.Date);
    }
}
