// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

using System.Globalization;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using Workclock;

const string Office =
    """{"spec":1,"schedule":{"type":"rules","zone":"UTC","workdays":[{"start":"09:00","end":"17:00","days":["mon","tue","wed","thu","fri"]}]}}""";

if (args.Length == 0 || args.Length % 2 != 0)
{
    Console.Error.WriteLine("usage: Workclock.Tests <stream.jsonl> <transcript.jsonl> [...]");
    return 2;
}

var failures = 0;
var monday = At("2026-01-05T09:00:00Z");

ErrorMapping();
Precision();
Disposal();
Concurrency();
for (var i = 0; i < args.Length; i += 2)
{
    Replay(args[i], args[i + 1]);
}

Console.WriteLine(failures == 0 ? "All checks passed." : $"{failures} check(s) failed.");
return failures == 0 ? 0 : 1;

void Check(bool ok, string name)
{
    if (!ok)
    {
        failures++;
        Console.Error.WriteLine($"FAIL: {name}");
    }
}

void Throws<T>(Action action, string name)
    where T : Exception
{
    try
    {
        action();
        Check(false, $"{name}: no exception");
    }
    catch (Exception error)
    {
        Check(error is T, $"{name}: {error.GetType().Name}");
    }
}

void ErrorMapping()
{
    string[] codes =
    [
        "invalid_argument", "invalid_json", "unsupported_version", "invalid_value", "limit_exceeded",
        "unsupported_operation", "unknown_zone", "invalid_holiday_rule", "no_working_time", "out_of_range",
        "internal_error",
    ];
    foreach (var code in codes)
    {
        var error = WorkclockException.FromCode(code);
        Check(error.Code == code, $"code {code}");
        Check(error.GetType().Name == Pascal(code) + "Exception", $"type for {code}");
    }

    using var office = Schedule.FromJson(Office);
    Throws<InvalidJsonException>(() => Schedule.FromJson("{"), "malformed document");
    Throws<UnsupportedVersionException>(
        () => Schedule.FromJson(Office.Replace("\"spec\":1", "\"spec\":2")), "spec 2");
    Throws<InvalidValueException>(
        () => Schedule.FromJson(Office.Replace("\"UTC\",", "\"UTC\",\"holidays\":[{\"ranges\":[[\"2026-01-02\",\"2026-01-01\"]]}],")),
        "reversed range");
    Throws<UnknownZoneException>(() => Schedule.FromJson(Office.Replace("UTC", "Mars/Olympus")), "zone");
    Throws<NoWorkingTimeException>(
        () => Schedule.FromJson("""{"spec":1,"schedule":{"type":"rules","zone":"UTC"}}"""), "no rules");
    Throws<LimitExceededException>(() => Schedule.FromJson(new string(' ', 65_537)), "document limit");
    Throws<LimitExceededException>(
        () => office.Periods(At("2000-01-01T00:00:00Z"), At("2040-01-01T00:00:00Z")), "period limit");
    Throws<OutOfRangeException>(
        () => office.Add(At("9999-12-30T16:00:00Z"), TimeSpan.FromHours(2)), "engine range");
    Throws<OutOfRangeException>(() => office.IsWorking(DateTimeOffset.MaxValue), "input range");
    Throws<InvalidHolidayRuleException>(
        () => HolidayRules.Expand("""{"years":[2026,2026],"holidays":[{"type":"fixed","month":13,"day":1}]}"""),
        "month 13");
    Throws<OutOfRangeException>(
        () => HolidayRules.Expand("""{"years":[-1,-1],"holidays":[{"type":"fixed","month":1,"day":1}]}"""),
        "negative year");

    var node = JsonNode.Parse(Office)!["schedule"]!.ToJsonString();
    using var combined = Schedule.FromJson(
        $$$"""{"spec":1,"schedule":{"type":"combined","op":"union","left":{{{node}}},"right":{{{node}}}}}""");
    Throws<UnsupportedOperationException>(() => combined.HoursOn(new DateOnly(2026, 1, 5)), "combined");
}

void Precision()
{
    using var office = Schedule.FromJson(Office);
    Throws<ArgumentException>(() => office.Add(monday, TimeSpan.FromMilliseconds(1500)), "fraction of a second");
    Check(office.Between(monday, monday.AddMilliseconds(1500)) == TimeSpan.FromSeconds(1), "between truncates");
    Check(office.Add(monday.AddTicks(1), TimeSpan.Zero) == monday.AddTicks(1), "tick round trip");

    using var tick = Schedule.FromJson(Office.Replace("09:00", "09:00:00.0000001"));
    Check(tick.NextPeriod(At("2026-01-05T00:00:00Z")).Start == monday.AddTicks(1), "100 ns result");
    using var nano = Schedule.FromJson(Office.Replace("09:00", "09:00:00.000000001"));
    Throws<OutOfRangeException>(() => nano.NextPeriod(At("2026-01-05T00:00:00Z")), "1 ns result");

    var offset = new DateTimeOffset(2026, 1, 5, 10, 0, 0, TimeSpan.FromHours(1));
    Check(office.Status(offset) == new Status(true, At("2026-01-05T17:00:00Z"), null), "offset input");
}

void Disposal()
{
    var schedule = Schedule.FromJson(Office);
    schedule.Dispose();
    schedule.Dispose();
    Throws<ObjectDisposedException>(() => schedule.IsWorking(monday), "use after dispose");
}

void Concurrency()
{
    using var shared = Schedule.FromJson(Office);
    var wrong = 0;
    Parallel.For(0, 10_000, _ =>
    {
        if (shared.Add(monday, TimeSpan.FromHours(9)) != At("2026-01-06T10:00:00Z"))
        {
            Interlocked.Increment(ref wrong);
        }
    });
    Check(wrong == 0, "concurrent calls");

    var closing = Schedule.FromJson(Office);
    Parallel.For(0, 10_000, i =>
    {
        if (i == 100)
        {
            closing.Dispose();
        }

        try
        {
            if (!closing.IsWorking(monday))
            {
                Interlocked.Increment(ref wrong);
            }
        }
        catch (ObjectDisposedException)
        {
        }
    });
    Check(wrong == 0, "dispose during calls");
}

void Replay(string source, string target)
{
    using var transcript = new StreamWriter(target, false, new UTF8Encoding(false));
    var cases = 0;
    foreach (var line in File.ReadLines(source))
    {
        using var record = JsonDocument.Parse(line);
        var id = record.RootElement.GetProperty("id").GetString()!;
        JsonObject result;
        try
        {
            result = Run(record.RootElement);
        }
        catch (WorkclockException error)
        {
            result = new() { ["error"] = error.Code };
        }
        catch (Exception error)
        {
            Check(false, $"case {id}: {error}");
            continue;
        }

        transcript.Write(new JsonObject { ["id"] = id, ["result"] = result }.ToJsonString() + "\n");
        cases++;
    }

    Check(cases > 0, $"{source}: no cases");
    Console.WriteLine($"Replayed {cases} cases from {source}.");
}

// Object members are written in the lexicographic order the transcript requires.
static JsonObject Run(JsonElement record)
{
    var op = record.GetProperty("op").GetString()!;
    var input = record.GetProperty("input");
    var document = record.GetProperty("schedule");
    if (document.ValueKind == JsonValueKind.Null)
    {
        return new() { ["dates"] = Array(HolidayRules.Expand(input.GetRawText()), Day) };
    }

    using var schedule = Schedule.FromJson(document.GetRawText());

    string Text(string name) => input.GetProperty(name).GetString()!;
    DateTimeOffset T(string name) => At(Text(name));
    DateOnly D(string name) => DateOnly.Parse(Text(name), CultureInfo.InvariantCulture);
    TimeSpan Seconds() => new(input.GetProperty("seconds").GetInt64() * TimeSpan.TicksPerSecond);

    switch (op)
    {
        case "build":
            return new() { ["built"] = true };
        case "between":
            return new() { ["seconds"] = schedule.Between(T("a"), T("b")).Ticks / TimeSpan.TicksPerSecond };
        case "add":
            return new() { ["instant"] = Stamp(schedule.Add(T("t"), Seconds())) };
        case "sub":
            return new() { ["instant"] = Stamp(schedule.Sub(T("t"), Seconds())) };
        case "is_working":
            return new() { ["working"] = schedule.IsWorking(T("t")) };
        case "status":
            var status = schedule.Status(T("t"));
            var change = status.IsOpen ? status.ClosesAt : status.OpensAt;
            return new()
            {
                ["status"] = new JsonObject { ["change"] = Stamp(change), ["is_open"] = status.IsOpen },
            };
        case "next_period":
            return new() { ["period"] = Span(schedule.NextPeriod(T("t"))) };
        case "previous_period":
            return new() { ["period"] = Span(schedule.PreviousPeriod(T("t"))) };
        case "next_change":
            return new() { ["change"] = Stamp(schedule.NextChange(T("t"))) };
        case "previous_change":
            return new() { ["change"] = Stamp(schedule.PreviousChange(T("t"))) };
        case "periods":
            return new() { ["periods"] = Array(schedule.Periods(T("a"), T("b")), Span) };
        case "hours_on":
            return new() { ["periods"] = Array(schedule.HoursOn(D("date")), Span) };
        case "is_business_day":
            return new() { ["business_day"] = schedule.IsBusinessDay(D("date")) };
        case "business_days":
            return new() { ["count"] = schedule.BusinessDays(D("a"), D("b")) };
        case "add_business_days":
            var roll = input.TryGetProperty("roll", out var name) && name.ValueKind != JsonValueKind.Null
                ? Enum.Parse<Roll>(Pascal(name.GetString()!))
                : Roll.Following;
            var moved = schedule.AddBusinessDays(D("date"), input.GetProperty("n").GetInt64(), roll);
            return new() { ["date"] = Day(moved) };
        case "business_date_of":
            TimeOnly? cutoff = input.TryGetProperty("cutoff", out var time) && time.ValueKind != JsonValueKind.Null
                ? TimeOnly.Parse(time.GetString()!, CultureInfo.InvariantCulture)
                : null;
            return new() { ["date"] = Day(schedule.BusinessDateOf(T("t"), cutoff)) };
        default:
            throw new InvalidOperationException($"unknown operation {op}");
    }
}

static DateTimeOffset At(string value) => DateTimeOffset.Parse(value, CultureInfo.InvariantCulture);

static string Pascal(string name) =>
    string.Concat(name.Split('_').Select(word => char.ToUpperInvariant(word[0]) + word[1..]));

static JsonNode? Stamp(DateTimeOffset? value) =>
    value?.UtcDateTime.ToString("yyyy-MM-dd'T'HH:mm:ss.fff'Z'", CultureInfo.InvariantCulture);

static JsonNode? Day(DateOnly value) => value.ToString("O", CultureInfo.InvariantCulture);

static JsonNode? Span((DateTimeOffset Start, DateTimeOffset End) period) =>
    new JsonArray(Stamp(period.Start), Stamp(period.End));

static JsonArray Array<T>(IEnumerable<T> items, Func<T, JsonNode?> item) =>
    new(items.Select(item).ToArray());
