# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
# frozen_string_literal: true

Gem::Specification.new do |spec|
  libraries = {
    "x86_64-linux-gnu" => "libworkclock_ffi.so",
    "aarch64-linux-gnu" => "libworkclock_ffi.so",
    "arm64-darwin" => "libworkclock_ffi.dylib",
    "x64-mingw-ucrt" => "workclock_ffi.dll"
  }
  platform = ENV["WORKCLOCK_PLATFORM"]
  name = libraries[platform] or raise "Set WORKCLOCK_PLATFORM to one of #{libraries.keys.join(", ")}"
  # The library and the notices of the Rust crates and standard library linked into it.
  native = [name, "LICENSE-THIRD-PARTY.txt", "LICENSE-RUST-STD.html"].map { |file| "native/#{platform}/#{file}" }
  native.each { |file| raise "Missing native library file: #{file}" unless File.file?(File.join(__dir__, file)) }

  spec.name = "workclock"
  spec.version = "0.7.0.rc.1"
  spec.platform = platform
  spec.authors = ["Karthik P"]
  spec.summary = "Business-time arithmetic through the workclock C ABI"
  spec.description = "Business-time arithmetic: working hours, breaks, holidays and time zones, " \
                     "on the workclock engine."
  spec.license = "MIT"
  spec.required_ruby_version = ">= 3.3"
  # The first RubyGems that tells a -gnu platform from a -musl one.
  spec.required_rubygems_version = ">= 3.3.22"
  spec.files = ["LICENSE", "README.md", *native, *Dir["lib/**/*.rb", base: __dir__]]
  spec.homepage = "https://workclock.karthik.nz/"
  spec.metadata = {
    "documentation_uri" => "https://workclock.karthik.nz/docs/languages/ruby/",
    "source_code_uri" => "https://github.com/Karthik-beta/workclock",
    "bug_tracker_uri" => "https://github.com/Karthik-beta/workclock/issues",
    "changelog_uri" => "https://github.com/Karthik-beta/workclock/blob/main/CHANGELOG.md",
    "rubygems_mfa_required" => "true"
  }

  # A default gem up to Ruby 3.4 and a bundled gem from Ruby 4.0.
  spec.add_dependency "fiddle", "~> 1.1"
end
