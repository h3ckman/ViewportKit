#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
#
# Builds the wgpu renderer (rust/crates/viewportkit-render) into
# rust/build/ViewportKitRenderFFI.xcframework, a static library with its C header. Package.swift
# adds the ViewportKitWGPU target when it exists.
#
#   scripts/build-render.sh                     # iOS, iOS Simulator and macOS
#   scripts/build-render.sh --slice ios --slice ios-simulator   # repeatable
#
# arm64 slices only, in release with LTO; needs rustup's Apple targets.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
rust="$root/rust"
out="$rust/build"
name=ViewportKitRenderFFI
export IPHONEOS_DEPLOYMENT_TARGET=17.0
export MACOSX_DEPLOYMENT_TARGET=14.0
slices=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --slice) slices+=("${2:?--slice needs ios, ios-simulator or macos}"); shift 2 ;;
    *) echo "unknown argument $1 (try --slice ios-simulator)" >&2; exit 2 ;;
  esac
done
[[ ${#slices[@]} -gt 0 ]] || slices=(ios ios-simulator macos)

triple() {
  case "$1" in
    ios) echo aarch64-apple-ios ;;
    ios-simulator) echo aarch64-apple-ios-sim ;;
    macos) echo aarch64-apple-darwin ;;
    *) echo "unknown slice $1" >&2; exit 2 ;;
  esac
}

# Headers in a folder named after the module, so an app that links this and the readers'
# XCFramework doesn't get two include/module.modulemap files.
headers="$out/render-headers"
rm -rf "$headers" "$out/$name.xcframework"
mkdir -p "$headers/$name"
cp "$rust/crates/viewportkit-render/include/viewportkit_render.h" "$headers/$name/"
cat > "$headers/$name/module.modulemap" <<MAP
module $name {
    header "viewportkit_render.h"
    export *
}
MAP

args=()
cd "$rust"
for slice in "${slices[@]}"; do
  target="$(triple "$slice")"
  cargo build --release --locked -p viewportkit-render --target "$target" >&2
  args+=(-library "$rust/target/$target/release/libviewportkit_render.a" -headers "$headers")
done
xcodebuild -create-xcframework "${args[@]}" -output "$out/$name.xcframework" >/dev/null
echo "$out/$name.xcframework"
for slice in "${slices[@]}"; do
  printf '  %-14s %s\n' "$slice" "$(du -h "$rust/target/$(triple "$slice")/release/libviewportkit_render.a" | cut -f1)"
done
