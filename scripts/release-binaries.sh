#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
#
# Builds the Rust XCFrameworks for a release (the readers and the renderer, iOS, iOS Simulator
# and macOS), zips them into rust/build/release/, writes SHA256SUMS, and points
# rust/formats.lock.json and rust/render.lock.json at the release's download URLs. Merge the
# lock files to main, run the Release workflow there (it drafts the release of that commit with
# the notes, forge D-57), attach the zips and SHA256SUMS to the draft and publish it, which tags
# the commit.
#
#   scripts/release-binaries.sh 0.1.0
set -euo pipefail
version="${1:?usage: scripts/release-binaries.sh <version>}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="$root/rust/build/release"
base="https://github.com/h3ckman/ViewportKit/releases/download/$version"

"$root/scripts/build-formats.sh"
"$root/scripts/build-render.sh"

rm -rf "$out" && mkdir -p "$out"
for name in ViewportKitFormatsFFI ViewportKitRenderFFI; do
  (cd "$root/rust/build" && ditto -c -k --sequesterRsrc --keepParent "$name.xcframework" "$out/$name.xcframework.zip")
done
(cd "$out" && shasum -a 256 ./*.zip | sed 's# \./# #' > SHA256SUMS)

# SwiftPM's binary-target checksum is the zip's SHA-256.
lock() {  # lock <file> <name> <about>
  local sum; sum="$(awk -v f="$2.xcframework.zip" '$2 == f { print $1 }' "$out/SHA256SUMS")"
  cat > "$root/rust/$1" <<JSON
{
  "about": "$3",
  "binary": {
    "version": "$version",
    "url": "$base/$2.xcframework.zip",
    "checksum": "$sum"
  }
}
JSON
}
lock formats.lock.json ViewportKitFormatsFFI "The published ViewportKitFormatsFFI.xcframework that Package.swift uses when there is no local build (rust/build); written by scripts/release-binaries.sh."
lock render.lock.json ViewportKitRenderFFI "The published ViewportKitRenderFFI.xcframework that Package.swift uses when there is no local build (rust/build); written by scripts/release-binaries.sh."
cat "$out/SHA256SUMS"
