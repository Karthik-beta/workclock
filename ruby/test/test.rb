# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
# frozen_string_literal: true

require "rbconfig"
require "time"

if ENV["WORKCLOCK_INSTALLED"]
  ENV.delete("WORKCLOCK_LIBRARY")
  require "workclock"

  gem_path = Gem.loaded_specs["workclock"]&.full_gem_path or abort "workclock was not loaded from an installed gem"
  root = File.join(File.realpath(gem_path), "")
  loaded = [
    Workclock::Schedule.instance_method(:add).source_location.first,
    Workclock.const_get(:Native).library_path
  ]
  loaded.each do |path|
    abort "#{path} is not in the installed gem #{root}" unless File.realpath(path).start_with?(root)
    puts "Testing #{path}"
  end
else
  library = Gem.win_platform? ? "workclock_ffi.dll" : "libworkclock_ffi.#{RbConfig::CONFIG["SOEXT"]}"
  ENV["WORKCLOCK_LIBRARY"] ||= File.expand_path("../../target/debug/#{library}", __dir__)

  require_relative "../lib/workclock"
end

# Every public constant and method, with the parameters.
def public_api(mod = Workclock)
  nested, values = mod.constants(false).sort.map { |name| [name, mod.const_get(name)] }
                      .partition { |_, value| value.is_a?(Module) }
  [
    mod.is_a?(Class) ? "class #{mod} < #{mod.superclass}" : "module #{mod}",
    *values.map { |name, value| "  #{name} = #{value.inspect}" },
    *mod.singleton_methods(false).sort.map { |name| "  .#{name} #{mod.method(name).parameters}" },
    *mod.public_instance_methods(false).sort.map { |name| "  ##{name} #{mod.instance_method(name).parameters}" },
    *nested.flat_map { |_, value| public_api(value) }
  ]
end

if ARGV == ["api"]
  puts public_api
  exit
end

abort "usage: test.rb api | <stream.jsonl> <transcript.jsonl> [...]" if ARGV.empty? || ARGV.size.odd?

OFFICE = '{"spec":1,"schedule":{"type":"rules","zone":"UTC","workdays":' \
         '[{"start":"09:00","end":"17:00","days":["mon","tue","wed","thu","fri"]}]}}'
MONDAY = Time.utc(2026, 1, 5, 9)
$failures = 0

def check(ok, name)
  return if ok

  $failures += 1
  warn "FAIL: #{name}"
end

def raises(type, name)
  yield
  check(false, "#{name}: no exception")
rescue StandardError => e
  check(e.is_a?(type), "#{name}: #{e.class}: #{e.message}")
end

def with_schedule(json = OFFICE)
  schedule = Workclock::Schedule.from_json(json)
  yield schedule
ensure
  schedule&.close
end

def error_mapping
  Workclock::Error::CODES.each do |code|
    error = Workclock::Error.from_code(code)
    check(error.code == code, "code #{code}")
    check(error.class.name == "Workclock::Error::#{code.split("_").map(&:capitalize).join}", "class for #{code}")
    check(error.is_a?(Workclock::Error), "superclass for #{code}")
  end

  build = ->(json) { Workclock::Schedule.from_json(json) }
  raises(Workclock::Error::InvalidJson, "malformed document") { build.call("{") }
  raises(Workclock::Error::UnsupportedVersion, "spec 2") { build.call(OFFICE.sub('"spec":1', '"spec":2')) }
  raises(Workclock::Error::InvalidValue, "reversed range") do
    build.call(OFFICE.sub('"UTC",', '"UTC","holidays":[{"ranges":[["2026-01-02","2026-01-01"]]}],'))
  end
  raises(Workclock::Error::UnknownZone, "zone") { build.call(OFFICE.sub("UTC", "Mars/Olympus")) }
  raises(Workclock::Error::NoWorkingTime, "no rules") do
    build.call('{"spec":1,"schedule":{"type":"rules","zone":"UTC"}}')
  end
  raises(Workclock::Error::LimitExceeded, "document limit") { build.call(" " * 65_537) }
  with_schedule do |office|
    raises(Workclock::Error::LimitExceeded, "period limit") do
      office.periods(Time.utc(2000, 1, 1), Time.utc(2040, 1, 1))
    end
    raises(Workclock::Error::OutOfRange, "engine range") { office.add(Time.utc(9999, 12, 30, 16), 7200) }
    raises(Workclock::Error::OutOfRange, "input range") { office.working?(Time.utc(10_000, 1, 1)) }
    nanosecond = Rational(1, 1_000_000_000)
    first = Time.utc(-9999, 1, 2, 1, 59, 59)
    last = Time.utc(9999, 12, 30, 22, 0, 1 - nanosecond)
    check(!office.working?(first), "first instant")
    check(!office.working?(last), "last instant")
    raises(Workclock::Error::OutOfRange, "before the first instant") { office.working?(first - nanosecond) }
    raises(Workclock::Error::OutOfRange, "after the last instant") { office.working?(last + nanosecond) }
    raises(Workclock::Error::OutOfRange, "year -10000") { office.working?(Time.utc(-10_000, 1, 1)) }
    raises(Workclock::Error::OutOfRange, "date in year -10000") do
      office.business_day?(Date.new(-10_000, 1, 1, Date::GREGORIAN))
    end
    raises(Workclock::Error::OutOfRange, "64-bit seconds") { office.add(MONDAY, 2**63) }
  end
  raises(Workclock::Error::InvalidHolidayRule, "month 13") do
    Workclock::HolidayRules.expand('{"years":[2026,2026],"holidays":[{"type":"fixed","month":13,"day":1}]}')
  end
  dates = Workclock::HolidayRules.expand('{"years":[-1,-1],"holidays":[{"type":"fixed","month":1,"day":1}]}')
  check(dates == [Date.new(-1, 1, 1, Date::GREGORIAN)], "negative year")

  node = JSON.generate(JSON.parse(OFFICE)["schedule"])
  with_schedule(%({"spec":1,"schedule":{"type":"combined","op":"union","left":#{node},"right":#{node}}})) do |combined|
    raises(Workclock::Error::UnsupportedOperation, "combined") { combined.hours_on(Date.new(2026, 1, 5)) }
  end
end

def precision
  with_schedule do |office|
    raises(ArgumentError, "Float duration") { office.add(MONDAY, 1.5) }
    raises(ArgumentError, "sub-nanosecond duration") { office.add(MONDAY, Rational(1, 3)) }
    check(office.between(MONDAY, MONDAY + 1).is_a?(Rational), "whole seconds are a Rational")
    [1, Rational(1, 1_000_000_000), Rational(3, 5), Rational(1_500_000_001, 1_000_000_000)].each do |part|
      later = MONDAY + part
      check(office.between(MONDAY, later) == part, "between #{part}")
      check(office.between(later, MONDAY) == -part, "between -#{part}")
      check(office.add(MONDAY, part) == later, "add #{part}")
      check(office.add(later, -part) == MONDAY, "add -#{part}")
      check(office.sub(later, part) == MONDAY, "sub #{part}")
      check(office.sub(MONDAY, -part) == later, "sub -#{part}")
    end
    evening = Time.utc(2026, 1, 5, 16, 59, Rational(594, 10))
    night = Time.utc(2026, 1, 5, 20)
    morning = Time.utc(2026, 1, 6, 9, 0, Rational(6, 10))
    parts = office.between(evening, night) + office.between(night, morning)
    check(parts == Rational(6, 5), "two 0.6 s parts")
    check(office.add(evening, parts) == morning, "fraction across a night")

    nanosecond = MONDAY + Rational(1, 1_000_000_000)
    check(office.add(nanosecond, 0) == nanosecond, "nanosecond round trip")
    raises(ArgumentError, "sub-nanosecond input") do
      office.working?(MONDAY + Rational(1, 10_000_000_000))
    end

    offset = Time.new(2026, 1, 5, 10, 0, 0, "+01:00")
    expected = Workclock::Status.new(true, Time.utc(2026, 1, 5, 17), nil)
    check(office.status(offset) == expected, "offset input")
  end
  with_schedule(OFFICE.sub("09:00", "09:00:00.000000001")) do |nano|
    start = nano.next_period(Time.utc(2026, 1, 5)).first
    check(start == MONDAY + Rational(1, 1_000_000_000), "1 ns result")
  end
end

def closing
  schedule = Workclock::Schedule.from_json(OFFICE)
  raises(TypeError, "dup") { schedule.dup }
  raises(TypeError, "clone") { schedule.clone }
  schedule.close
  schedule.close
  raises(IOError, "use after close") { schedule.working?(MONDAY) }

  native = Workclock.const_get(:Native)
  original = native.method(:free)
  freed = 0
  native.define_singleton_method(:free) do |handle|
    freed += 1
    original.call(handle)
  end
  busy = Workclock::Schedule.from_json(OFFICE)
  busy.send(:with_handle) do
    Thread.new { busy.close }.join
    check(freed.zero?, "close during a call must not free")
  end
  check(freed == 1, "freed after the last call")
  busy.close
  check(freed == 1, "freed once")
  native.define_singleton_method(:free, original)

  # Unclosed schedules are left to the finalizer.
  100.times { Workclock::Schedule.from_json(OFFICE) }
  GC.start
end

def concurrency
  due = Time.utc(2026, 1, 6, 10)
  with_schedule do |shared|
    threads = Array.new(8) { Thread.new { 1000.times.count { shared.add(MONDAY, 9 * 3600) != due } } }
    check(threads.sum(&:value).zero?, "concurrent calls")
  end

  schedule = Workclock::Schedule.from_json(OFFICE)
  threads = Array.new(8) do |thread|
    Thread.new do
      1000.times.count do |i|
        schedule.close if thread.zero? && i == 100
        !schedule.working?(MONDAY)
      rescue IOError
        false
      end
    end
  end
  check(threads.sum(&:value).zero?, "close during calls")
end

def stamp(time) = time&.strftime("%Y-%m-%dT%H:%M:%S.%LZ")

def worked(seconds)
  nanoseconds = (seconds * 1_000_000_000).to_i
  fraction = nanoseconds.remainder(1_000_000_000)
  whole = { seconds: (nanoseconds - fraction) / 1_000_000_000 }
  fraction.zero? ? whole : { nanoseconds: fraction, **whole }
end

def day(text) = Date.iso8601(text, Date::GREGORIAN)

# Object members are written in the lexicographic order the transcript requires.
def run_case(record)
  op = record["op"]
  input = record["input"]
  return { dates: Workclock::HolidayRules.expand(JSON.generate(input, max_nesting: false)).map(&:iso8601) } if record["schedule"].nil?

  t = -> { Time.iso8601(input["t"]) }
  duration = lambda do
    fraction = input["nanoseconds"]
    fraction ? input["seconds"] + Rational(fraction, 1_000_000_000) : input["seconds"]
  end
  range = -> { [Time.iso8601(input["a"]), Time.iso8601(input["b"])] }
  span = ->(period) { period.map { |time| stamp(time) } }
  with_schedule(JSON.generate(record["schedule"], max_nesting: false)) do |schedule|
    case op
    when "build" then { built: true }
    when "between" then worked(schedule.between(*range.call))
    when "add" then { instant: stamp(schedule.add(t.call, duration.call)) }
    when "sub" then { instant: stamp(schedule.sub(t.call, duration.call)) }
    when "is_working" then { working: schedule.working?(t.call) }
    when "status"
      status = schedule.status(t.call)
      { status: { change: stamp(status.open? ? status.closes_at : status.opens_at), is_open: status.open? } }
    when "next_period" then { period: span.call(schedule.next_period(t.call)) }
    when "previous_period" then { period: span.call(schedule.previous_period(t.call)) }
    when "next_change" then { change: stamp(schedule.next_change(t.call)) }
    when "previous_change" then { change: stamp(schedule.previous_change(t.call)) }
    when "periods" then { periods: schedule.periods(*range.call).map(&span) }
    when "hours_on" then { periods: schedule.hours_on(day(input["date"])).map(&span) }
    when "is_business_day" then { business_day: schedule.business_day?(day(input["date"])) }
    when "business_days" then { count: schedule.business_days(day(input["a"]), day(input["b"])) }
    when "add_business_days"
      roll = (input["roll"] || "following").to_sym
      { date: schedule.add_business_days(day(input["date"]), input["n"], roll: roll).iso8601 }
    when "business_date_of"
      { date: schedule.business_date_of(t.call, cutoff: input["cutoff"]).iso8601 }
    else raise "unknown operation #{op}"
    end
  end
end

def replay(source, target)
  cases = 0
  File.open(target, "wb") do |transcript|
    File.foreach(source, encoding: Encoding::UTF_8) do |line|
      record = JSON.parse(line, max_nesting: false)
      begin
        result = run_case(record)
      rescue Workclock::Error => e
        result = { error: e.code }
      rescue StandardError => e
        check(false, "case #{record["id"]}: #{e.class}: #{e.message}")
        next
      end
      transcript.write(JSON.generate({ id: record["id"], result: result }), "\n")
      cases += 1
    end
  end
  check(cases.positive?, "#{source}: no cases")
  puts "Replayed #{cases} cases from #{source}."
end

snapshot = File.readlines(File.expand_path("../public-api.txt", __dir__), chomp: true)
check(public_api == snapshot, "ruby/public-api.txt lists another API")
error_mapping
precision
closing
concurrency
ARGV.each_slice(2) { |source, target| replay(source, target) }

puts $failures.zero? ? "All checks passed." : "#{$failures} check(s) failed."
exit($failures.zero? ? 0 : 1)
