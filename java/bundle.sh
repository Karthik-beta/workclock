#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
# Usage: java/bundle.sh <output directory of package.sh> <bundle.zip>
# Makes the bundle that Maven Central's publisher API takes: every file with its
# checksums and a signature by the default GPG key.
set -euo pipefail

package="$1"
bundle="$(realpath "$2")"
pom=("$package"/workclock-*.pom)
version="$(basename "${pom[0]}" .pom)"
version="${version#workclock-}"
layout="$(mktemp -d)"
trap 'rm -rf "$layout"' EXIT
directory="$layout/io/github/karthik-beta/workclock/$version"

mkdir -p "$directory"
cp "$package/workclock-$version"{.pom,.jar,-sources.jar,-javadoc.jar} "$directory/"
cd "$directory"
for file in *; do
  gpg --batch --armor --detach-sign "$file"
  md5sum "$file" | cut -d " " -f 1 > "$file.md5"
  sha1sum "$file" | cut -d " " -f 1 > "$file.sha1"
done
cd "$layout"
zip -qr "$bundle" io
