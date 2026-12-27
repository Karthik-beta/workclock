# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
# frozen_string_literal: true

require "date"
require "fiddle"
require "json"
require "rbconfig"

# Business-time arithmetic on schedule-v1 documents, through the workclock C ABI.
module Workclock
  # Base class for workclock errors, one subclass for each C ABI error code.
  class Error < StandardError
    CODES = %w[
      invalid_argument invalid_json unsupported_version invalid_value limit_exceeded
      unsupported_operation unknown_zone invalid_holiday_rule no_working_time out_of_range
      internal_error
    ].freeze

    def self.from_code(code)
      name = CODES.include?(code) ? code : "internal_error"
      const_get(name.split("_").map(&:capitalize).join, false).new
    end

    attr_reader :code

    def initialize(code, message = nil)
      @code = code
      super(message || "workclock: #{code}")
    end

    CODES.each do |code|
      subclass = Class.new(self) do
        define_method(:initialize) { |message = nil| super(code, message) }
      end
      const_set(code.split("_").map(&:capitalize).join, subclass)
    end
  end

  # Whether a schedule is open, and when that next changes, if it ever does.
  Status = Data.define(:open, :closes_at, :opens_at) do
    def open? = open
  end

  module Native
    LOCK = Mutex.new

    class << self
      def new_schedule(json)
        data = String.new(json).b
        out = Fiddle::Pointer.malloc(Fiddle::SIZEOF_VOIDP, Fiddle::RUBY_FREE)
        read(functions[:new].call(data, data.bytesize, out))
        out.ptr.to_i
      end

      # A nil handle is only valid for expand_holidays.
      def request(handle, request)
        data = request.b
        Thread.handle_interrupt(Object => :never) do
          read(functions[:call].call(handle, data, data.bytesize))
        end
      end

      def free(handle)
        functions[:free].call(handle)
      end

      # WORKCLOCK_LIBRARY names a library; otherwise it is the one in the platform gem.
      def library_path
        ENV["WORKCLOCK_LIBRARY"] || packaged_library
      end

      private

      def packaged_library
        name = Gem.win_platform? ? "workclock_ffi.dll" : "libworkclock_ffi.#{RbConfig::CONFIG["SOEXT"]}"
        directory = File.expand_path("../native", __dir__)
        found = Dir.glob("*/#{name}", base: directory).first
        return File.join(directory, found) if found

        raise LoadError, "workclock has no packaged library for #{RUBY_PLATFORM}; set WORKCLOCK_LIBRARY to one"
      end

      def read(address)
        raise Error::InternalError if address.to_i.zero?

        begin
          response = JSON.parse(Fiddle::Pointer.new(address.to_i).to_s.force_encoding(Encoding::UTF_8))
        ensure
          functions[:buffer_free].call(address)
        end
        raise Error.from_code(response["error"]) if response.key?("error")

        response
      end

      # The finalizer calls this through free, so the loaded case must not lock.
      def functions
        @functions || LOCK.synchronize { @functions ||= load_library }
      end

      def load_library
        library = Fiddle.dlopen(library_path)
        # Fiddle releases the GVL during a call unless need_gvl is set.
        function = lambda do |symbol, arguments, result, need_gvl: false|
          Fiddle::Function.new(library[symbol], arguments, result, need_gvl: need_gvl)
        end
        version = function.call("workclock_abi_version", [], -Fiddle::TYPE_INT).call
        raise LoadError, "workclock_ffi has ABI version #{version}; expected 1" unless version == 1

        pointer = Fiddle::TYPE_VOIDP
        size = Fiddle::TYPE_SIZE_T
        {
          new: function.call("workclock_schedule_new", [pointer, size, pointer], pointer),
          call: function.call("workclock_call", [pointer, pointer, size], pointer),
          free: function.call("workclock_schedule_free", [pointer], Fiddle::TYPE_VOID, need_gvl: true),
          buffer_free: function.call("workclock_buffer_free", [pointer], Fiddle::TYPE_VOID, need_gvl: true)
        }
      end
    end
  end

  # Conversions between Ruby values and the JSON contract. Nothing is rounded.
  module Wire
    NANOSECONDS = 1_000_000_000
    # The engine's range includes the fraction of its last second.
    INSTANTS = (Time.utc(-9999, 1, 2, 1, 59, 59)...Time.utc(9999, 12, 30, 22, 0, 1))
    INSTANT = /\A(-?\d+)-(\d\d)-(\d\d)T(\d\d):(\d\d):(\d\d)(?:\.(\d+))?Z\z/
    DATE = /\A(-?\d+)-(\d\d)-(\d\d)\z/

    class << self
      def instant(time)
        raise TypeError, "expected a Time, got #{time.class}" unless Time === time

        utc = time.getutc
        raise Error::OutOfRange, "#{utc} is outside the supported instants" unless INSTANTS.cover?(utc)
        unless (utc.subsec * NANOSECONDS).denominator == 1
          raise ArgumentError, "#{utc.inspect} is finer than a nanosecond"
        end

        "#{year(utc.year)}-#{utc.strftime("%m-%dT%H:%M:%S.%NZ")}"
      end

      def date(date)
        raise TypeError, "expected a Date, got #{date.class}" unless Date === date && !(DateTime === date)

        # The engine uses the proleptic Gregorian calendar; Date defaults to Julian before 1582.
        day = date.gregorian
        "#{year(day.year)}-#{day.strftime("%m-%d")}"
      end

      def integer(value)
        raise ArgumentError, "expected an Integer, got #{value.inspect}" unless Integer === value
        raise Error::OutOfRange, "#{value} does not fit in 64 bits" if value.bit_length > 63

        value
      end

      # Both members carry the sign of the duration.
      def duration(value)
        unless Integer === value || Rational === value
          raise ArgumentError, "expected an Integer or Rational number of seconds, got #{value.inspect}"
        end

        total = value * NANOSECONDS
        raise ArgumentError, "#{value.inspect} seconds is finer than a nanosecond" unless total.denominator == 1

        fraction = total.to_i.remainder(NANOSECONDS)
        { seconds: integer((total.to_i - fraction) / NANOSECONDS), nanoseconds: fraction }
      end

      def parse_duration(result)
        result.fetch("seconds") + Rational(result.fetch("nanoseconds", 0), NANOSECONDS)
      end

      def parse_instant(text)
        match = INSTANT.match(text) or raise Error::InternalError
        year, month, day, hour, minute, second = match.captures.first(6).map { |part| Integer(part, 10) }
        fraction = match[7]
        second += Rational(Integer(fraction, 10), 10**fraction.length) if fraction
        Time.utc(year, month, day, hour, minute, second)
      end

      def parse_date(text)
        match = DATE.match(text) or raise Error::InternalError
        Date.new(*match.captures.map { |part| Integer(part, 10) }, Date::GREGORIAN)
      end

      def change(text) = text && parse_instant(text)

      def period(pair) = pair.map { |text| parse_instant(text) }

      private

      def year(year)
        raise Error::OutOfRange, "year #{year} is outside -9999 to 9999" unless year.between?(-9999, 9999)

        year.negative? ? format("-%06d", -year) : format("%04d", year)
      end
    end
  end
  private_constant :Native, :Wire

  # A schedule built from a schedule-v1 document. It is immutable and safe to share between threads.
  # Returned instants are UTC Times. Day-based operations need a rule schedule.
  class Schedule
    ROLLS = %i[following preceding modified_following modified_preceding].freeze

    private_class_method :new

    def self.from_json(json)
      Thread.handle_interrupt(Object => :never) { new(Native.new_schedule(json)) }
    end

    # Built here so the proc cannot keep the schedule alive.
    def self.finalizer(handle) = proc { Native.free(handle) }
    private_class_method :finalizer

    def initialize(handle)
      @handle = handle
      @lock = Mutex.new
      @calls = 0
      @closed = false
      ObjectSpace.define_finalizer(self, self.class.send(:finalizer, handle))
    end

    # A copy would share the handle and free it a second time.
    def dup = raise(TypeError, "can't copy #{self.class}")
    def clone(freeze: nil) = raise(TypeError, "can't copy #{self.class}")

    # Frees the native handle once no call is using it. Later calls raise IOError.
    def close
      @lock.synchronize do
        next if @closed

        @closed = true
        release if @calls.zero?
      end
      nil
    end

    # Working seconds from a to b, always as a Rational so that the result is exact. Negative if b is before a.
    def between(a, b) = Wire.parse_duration(request("between", { a: Wire.instant(a), b: Wire.instant(b) }))

    # seconds is an Integer or a Rational of whole nanoseconds, here and in sub.
    def add(t, seconds) = shift("add", t, seconds)

    def sub(t, seconds) = shift("sub", t, seconds)

    def working?(t) = call("is_working", at(t), "working")

    def status(t)
      status = call("status", at(t), "status")
      open = status["is_open"]
      change = Wire.change(status["change"])
      Status.new(open, open ? change : nil, open ? nil : change)
    end

    def next_period(t) = Wire.period(call("next_period", at(t), "period"))

    def previous_period(t) = Wire.period(call("previous_period", at(t), "period"))

    def next_change(t) = Wire.change(call("next_change", at(t), "change"))

    def previous_change(t) = Wire.change(call("previous_change", at(t), "change"))

    def periods(a, b)
      call("periods", { a: Wire.instant(a), b: Wire.instant(b) }, "periods").map { |pair| Wire.period(pair) }
    end

    def hours_on(date) = call("hours_on", on(date), "periods").map { |pair| Wire.period(pair) }

    def business_day?(date) = call("is_business_day", on(date), "business_day")

    def business_days(a, b) = call("business_days", { a: Wire.date(a), b: Wire.date(b) }, "count")

    # roll is one of ROLLS and says how to move a date that is not a business day.
    def add_business_days(date, n, roll: :following)
      raise ArgumentError, "unknown roll #{roll.inspect}" unless ROLLS.include?(roll)

      input = { date: Wire.date(date), n: Wire.integer(n), roll: roll }
      Wire.parse_date(call("add_business_days", input, "date"))
    end

    # cutoff is an "HH:MM[:SS]" String or nil.
    def business_date_of(t, cutoff: nil)
      raise TypeError, "cutoff must be a String or nil" unless cutoff.nil? || String === cutoff

      Wire.parse_date(call("business_date_of", at(t).merge(cutoff: cutoff), "date"))
    end

    private

    def at(t) = { t: Wire.instant(t) }

    def on(date) = { date: Wire.date(date) }

    def shift(op, t, seconds)
      input = at(t).merge(Wire.duration(seconds))
      Wire.parse_instant(call(op, input, "instant"))
    end

    def call(op, input, result) = request(op, input).fetch(result)

    def request(op, input)
      request = JSON.generate({ op: op, input: input })
      with_handle { |handle| Native.request(handle, request) }
    end

    # Fiddle releases the GVL, so another thread can call close while the handle is in use.
    def with_handle
      Thread.handle_interrupt(Object => :never) do
        @lock.synchronize do
          raise IOError, "closed schedule" if @closed

          @calls += 1
        end
        begin
          yield @handle
        ensure
          @lock.synchronize do
            @calls -= 1
            release if @closed && @calls.zero?
          end
        end
      end
    end

    def release
      ObjectSpace.undefine_finalizer(self)
      Native.free(@handle)
    end
  end

  # Recurring holidays.
  module HolidayRules
    # Expands a schedule-v1 recurring holiday group into ascending Dates. Its years is an inclusive
    # [first, last] pair, not a list: [2026, 2030] means all five years. The Rust, Python and
    # JavaScript packages take individual years instead.
    def self.expand(group_json)
      # The library rejects anything that is not exactly one group, so the text is embedded as is.
      request = %({"op":"expand_holidays","input":).b + String.new(group_json).b + "}"
      Native.request(nil, request).fetch("dates").map { |date| Wire.parse_date(date) }
    end
  end
end
