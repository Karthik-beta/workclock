#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
# Usage: java/package.sh <directory of unpacked c-package.yml archives> <output directory>
set -euo pipefail

native="$1"
output="$2"
java="$(dirname "$0")"
version="$(sed -n 's|^  <version>\(.*\)</version>.*|\1|p' "$java/pom.xml")"
build="$(mktemp -d)"
trap 'rm -rf "$build"' EXIT
classes="$build/classes"

find "$java/src/main/java" -name '*.java' -exec javac --release 25 -d "$classes" {} +
for entry in \
  linux-x64:x86_64-unknown-linux-gnu/lib/libworkclock_ffi.so \
  linux-arm64:aarch64-unknown-linux-gnu/lib/libworkclock_ffi.so \
  osx-arm64:aarch64-apple-darwin/lib/libworkclock_ffi.dylib \
  win-x64:x86_64-pc-windows-msvc/bin/workclock_ffi.dll; do
  library="$native/workclock-c-$version-${entry#*:}"
  if [ ! -f "$library" ]; then
    echo "Missing native library: $library" >&2
    exit 1
  fi
  directory="$classes/io/github/karthikbeta/workclock/native/${entry%%:*}"
  mkdir -p "$directory"
  cp "$library" "$directory/"
  # Notices of the Rust crates and standard library linked into the library.
  mkdir -p "$classes/META-INF/licenses/${entry%%:*}"
  cp "${library%/*/*}"/LICENSE-* "$classes/META-INF/licenses/${entry%%:*}/"
done
cp "$java/../LICENSE" "$classes/META-INF/"

find "$java/src/main/java" -name '*.java' -exec javadoc -quiet -Xdoclint:all,-missing -d "$build/javadoc" {} +

mkdir -p "$output"
name="$output/workclock-$version"
# Without a name, Java takes the module's from the file name.
echo "Automatic-Module-Name: io.github.karthikbeta.workclock" > "$build/manifest"
jar --create --file "$name.jar" --manifest "$build/manifest" -C "$classes" .
jar --create --file "$name-sources.jar" -C "$java/src/main/java" .
jar --create --file "$name-javadoc.jar" -C "$build/javadoc" .
cp "$java/pom.xml" "$name.pom"
