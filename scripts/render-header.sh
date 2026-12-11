#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
#
# Writes rust/crates/viewportkit-render/include/viewportkit_render.h from the crate's C ABI
# with cbindgen (0.29). CI runs it and fails if the header in the repository differs.
#
#   cargo install cbindgen --version 0.29.0 --locked
#   scripts/render-header.sh
set -euo pipefail
crate="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/rust/crates/viewportkit-render"
cbindgen --quiet --config "$crate/cbindgen.toml" --crate viewportkit-render --output "$crate/include/viewportkit_render.h" "$crate"
