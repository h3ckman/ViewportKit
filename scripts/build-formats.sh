#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
#
# Kept while AGENTS.md names it: the readers now ship in the one library (VK-14), so this runs
# scripts/build-ffi.sh with the same arguments. Use scripts/build-ffi.sh.
set -euo pipefail
exec "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/build-ffi.sh" "$@"
