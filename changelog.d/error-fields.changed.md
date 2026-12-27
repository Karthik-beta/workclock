- Rust: `Error::UnknownZone` and `Error::InvalidHolidayRule` are
  `#[non_exhaustive]`, so that a later release can add fields. Patterns that name
  the fields need `..`, as in `Error::UnknownZone { name, .. }`, and other crates
  can no longer construct these variants.
