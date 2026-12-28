// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

using System.Globalization;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using Workclock;

const string Office =
    """{"spec":1,"schedule":{"type":"rules","zone":"UTC","workdays":[{"start":"09:00","end":"17:00","days":["mon","tue","wed","thu","fri"]}]}}""";

if (args is ["api"])
{
    PublicApi().ForEach(Console.WriteLine);
    return 0;
}

if (args.Length == 0 || args.Length % 2 != 0)
{
    Console.Error.WriteLine("usage: Workclock.Tests api | <stream.jsonl> <transcript.jsonl> [...]");
    return 2;
}

var failures = 0;
var monday = At("2026-01-05T09:00:00Z");

Check(PublicApi().SequenceEqual(File.ReadLines("dotnet/public-api.txt")), "dotnet/public-api.txt lists another API");
ErrorMapping();
Precision();
DateTimes();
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

// Properties are listed by their accessors. Nullable reference types are not listed.
List<string> PublicApi()
{
    const BindingFlags Declared =
        BindingFlags.Public | BindingFlags.Instance | BindingFlags.Static | BindingFlags.DeclaredOnly;
    var lines = new List<string>();
    foreach (var type in typeof(Schedule).Assembly.GetExportedTypes().OrderBy(type => type.FullName, StringComparer.Ordinal))
    {
        var modifiers = (type.IsAbstract ? "abstract " : "") + (type.IsSealed ? "sealed " : "");
        // An enum's interfaces are the runtime's, not ours.
        var interfaces = type.GetInterfaces().Where(_ => !type.IsEnum).Select(i => $"{i}").Order(StringComparer.Ordinal);
        lines.Add($"{modifiers}{type} : {string.Join(", ", interfaces.Prepend($"{type.BaseType}"))}");
        lines.AddRange(type.GetMembers(Declared)
            .Where(member => member is MethodBase or FieldInfo)
            .Select(member => "    " + Member(member))
            .Order(StringComparer.Ordinal));
    }

    return lines;

    static string Member(MemberInfo member)
    {
        if (member is FieldInfo field)
        {
            return $"{field.FieldType} {field.Name}" + (field.IsLiteral ? $" = {field.GetRawConstantValue()}" : "");
        }

        var method = (MethodBase)member;
        var result = (method as MethodInfo)?.ReturnParameter;
        var names = result?.GetCustomAttribute<TupleElementNamesAttribute>()?.TransformNames;
        return (method.IsStatic ? "static " : "")
            + (result is null ? "" : $"{result.ParameterType} ")
            + (names is null ? "" : $"({string.Join(", ", names)}) ")
            + $"{method.Name}({string.Join(", ", method.GetParameters().Select(Parameter))})";
    }

    static string Parameter(ParameterInfo parameter) =>
        $"{parameter.ParameterType} {parameter.Name}"
            + (parameter.HasDefaultValue ? $" = {parameter.DefaultValue ?? "null"}" : "");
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
    var last = At("9999-12-30T22:00:00.9999999Z");
    Check(!office.IsWorking(last), "last instant");
    Throws<OutOfRangeException>(() => office.IsWorking(last.AddTicks(1)), "after the last instant");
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
    foreach (var ticks in new long[] { 1, 6_000_000, 10_000_000, 15_000_001 })
    {
        var part = TimeSpan.FromTicks(ticks);
        Check(office.Between(monday, monday + part) == part, $"between {part}");
        Check(office.Between(monday + part, monday) == -part, $"between -{part}");
        Check(office.Add(monday, part) == monday + part, $"add {part}");
        Check(office.Add(monday + part, -part) == monday, $"add -{part}");
        Check(office.Sub(monday + part, part) == monday, $"sub {part}");
        Check(office.Sub(monday, -part) == monday + part, $"sub -{part}");
    }

    var (evening, night, morning) =
        (At("2026-01-05T16:59:59.4Z"), At("2026-01-05T20:00:00Z"), At("2026-01-06T09:00:00.6Z"));
    var parts = office.Between(evening, night) + office.Between(night, morning);
    Check(parts == TimeSpan.FromMilliseconds(1200), "two 0.6 s parts");
    Check(office.Add(evening, parts) == morning, "fraction across a night");
    Check(office.Add(monday.AddTicks(1), TimeSpan.Zero) == monday.AddTicks(1), "tick round trip");

    using var tick = Schedule.FromJson(Office.Replace("09:00", "09:00:00.0000001"));
    Check(tick.NextPeriod(At("2026-01-05T00:00:00Z")).Start == monday.AddTicks(1), "100 ns result");
    using var nano = Schedule.FromJson(Office.Replace("09:00", "09:00:00.000000001"));
    Throws<OutOfRangeException>(() => nano.NextPeriod(At("2026-01-05T00:00:00Z")), "1 ns result");
    Throws<OutOfRangeException>(() => nano.Between(monday, monday.AddSeconds(1)), "1 ns duration");

    var offset = new DateTimeOffset(2026, 1, 5, 10, 0, 0, TimeSpan.FromHours(1));
    Check(office.Status(offset) == new Status(true, At("2026-01-05T17:00:00Z"), null), "offset input");
}

void DateTimes()
{
    using var office = Schedule.FromJson(Office);
    var local = monday.LocalDateTime;
    Check(office.Between(monday.UtcDateTime, local.AddHours(1)) == TimeSpan.FromHours(1), "UTC and local");
    Check(office.Add(local, TimeSpan.FromHours(1)) == monday.AddHours(1), "local");

    // A missing overload, also for a mix of the two types, would convert silently.
    int expected = 0, actual = 0;
    foreach (var method in typeof(Schedule).GetMethods(BindingFlags.Public | BindingFlags.Instance))
    {
        var types = method.GetParameters().Select(parameter => parameter.ParameterType).ToArray();
        if (!types.Contains(typeof(DateTime)))
        {
            expected += (1 << types.Count(type => type == typeof(DateTimeOffset))) - 1;
            continue;
        }

        actual++;
        var arguments = types.Select(type => type switch
        {
            _ when type == typeof(DateTime) => new DateTime(2026, 1, 5, 9, 0, 0),
            _ when type == typeof(DateTimeOffset) => monday,
            _ when type == typeof(TimeSpan) => TimeSpan.Zero,
            _ => (object?)null,
        }).ToArray();
        Throws<ArgumentException>(
            () => method.Invoke(office, BindingFlags.DoNotWrapExceptions, null, arguments, null),
            $"unspecified kind: {method}");
    }

    Check(actual == expected && actual > 0, $"{actual} DateTime overloads, expected {expected}");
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
    TimeSpan Duration() => new(
        (input.GetProperty("seconds").GetInt64() * TimeSpan.TicksPerSecond)
        + ((input.TryGetProperty("nanoseconds", out var part) ? part.GetInt64() : 0) / TimeSpan.NanosecondsPerTick));

    switch (op)
    {
        case "build":
            return new() { ["built"] = true };
        case "between":
            var worked = schedule.Between(T("a"), T("b")).Ticks;
            var duration = new JsonObject();
            if (worked % TimeSpan.TicksPerSecond != 0)
            {
                duration["nanoseconds"] = worked % TimeSpan.TicksPerSecond * TimeSpan.NanosecondsPerTick;
            }

            duration["seconds"] = worked / TimeSpan.TicksPerSecond;
            return duration;
        case "add":
            return new() { ["instant"] = Stamp(schedule.Add(T("t"), Duration())) };
        case "sub":
            return new() { ["instant"] = Stamp(schedule.Sub(T("t"), Duration())) };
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
