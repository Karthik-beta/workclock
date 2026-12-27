// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

// The WebAssembly module throws plain `Error` objects carrying a `kind`, so
// besides the usual prototype check these classes recognise errors by `kind`
// and `name`; other libraries' errors may have a `kind` too.
// That also keeps `instanceof` working across the node, bundler and web builds.

const names = {
  no_working_time: "NoWorkingTimeError",
  out_of_range: "OutOfRangeError",
  unknown_zone: "UnknownZoneError",
  unknown: "WorkclockError",
};

function isInstance(Class, value, kinds) {
  return (
    Function.prototype[Symbol.hasInstance].call(Class, value) ||
    (value instanceof Error && kinds.includes(value.kind) && value.name === names[value.kind])
  );
}

export class WorkclockError extends Error {
  name = "WorkclockError";
  kind = "unknown";

  static [Symbol.hasInstance](value) {
    return isInstance(this, value, Object.keys(names));
  }
}

export class NoWorkingTimeError extends WorkclockError {
  name = "NoWorkingTimeError";
  kind = "no_working_time";

  static [Symbol.hasInstance](value) {
    return isInstance(this, value, ["no_working_time"]);
  }
}

export class OutOfRangeError extends WorkclockError {
  name = "OutOfRangeError";
  kind = "out_of_range";

  static [Symbol.hasInstance](value) {
    return isInstance(this, value, ["out_of_range"]);
  }
}

export class UnknownZoneError extends WorkclockError {
  name = "UnknownZoneError";
  kind = "unknown_zone";

  static [Symbol.hasInstance](value) {
    return isInstance(this, value, ["unknown_zone"]);
  }
}
