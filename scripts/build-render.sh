#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
#
# Kept for SlicerKit's scripts/build-viewportkit-render.sh, which builds this repository at a
# pinned commit and takes rust/build/ViewportKitRenderFFI.xcframework. The renderer now ships
# in the one library (VK-14): this runs scripts/build-ffi.sh with the same arguments and copies
# ViewportKitFFI.xcframework to that name (its headers still declare ViewportKitRenderFFI).
# ViewportKit's own Package.swift never reads the copy. Use scripts/build-ffi.sh here.
#
#   scripts/build-render.sh                     # iOS, iOS Simulator and macOS
#   scripts/build-render.sh --slice ios --slice ios-simulator   # repeatable
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
"$root/scripts/build-ffi.sh" "$@" >&2
out="$root/rust/build"
rm -rf "$out/ViewportKitRenderFFI.xcframework"
cp -R "$out/ViewportKitFFI.xcframework" "$out/ViewportKitRenderFFI.xcframework"
echo "$out/ViewportKitRenderFFI.xcframework"
