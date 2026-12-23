# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
# frozen_string_literal: true

Gem::Specification.new do |spec|
  spec.name = "workclock"
  spec.version = "0.6.0.pre"
  spec.authors = ["Karthik P"]
  spec.summary = "Business-time arithmetic through the workclock C ABI"
  spec.license = "MIT"
  spec.required_ruby_version = ">= 3.3"
  spec.files = Dir["README.md", "lib/**/*.rb", base: __dir__]

  # A default gem up to Ruby 3.4 and a bundled gem from Ruby 4.0.
  spec.add_dependency "fiddle", "~> 1.1"
end
