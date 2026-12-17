#!/bin/bash
# SPDX-License-Identifier: MPL-2.0
# Claude Code PostToolUse hook for Edit|Write (h3ckman/forge#128), installed at
# ~/.claude/hooks/lint-workflows.sh by tools/claude/install.sh.
# After Claude edits a GitHub Actions workflow, runs actionlint on it and hands any problems
# straight back to Claude. Does nothing for other files or when actionlint isn't installed.
# A workflow changed through the shell isn't seen here; scripts/check.sh lints those.
# Tests: tools/claude/test.sh
set -u
export PATH="/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:$PATH"

f=$(jq -r '.tool_input.file_path // empty' 2>/dev/null) || exit 0
case "$f" in
  */.github/workflows/*.yml|*/.github/workflows/*.yaml) ;;
  *) exit 0 ;;
esac
command -v actionlint >/dev/null 2>&1 || exit 0
[ -f "$f" ] || exit 0

repo=$(cd "$(dirname "$f")" && git rev-parse --show-toplevel 2>/dev/null) || repo=$(dirname "$f")
out=$(cd "$repo" && actionlint -no-color -oneline "$f" 2>&1) && exit 0

printf 'actionlint found problems in %s. Fix them before moving on:\n%s\n' "$f" "$out" >&2
exit 2
