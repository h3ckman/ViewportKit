#!/bin/bash
# SPDX-License-Identifier: MPL-2.0
# Claude Code Stop hook (h3ckman/forge#128), installed at ~/.claude/hooks/check-before-stop.sh
# by tools/claude/install.sh: before a session finishes, run the repo's check, scripts/check.sh.
#
# It does nothing unless all of these hold:
#   - the session isn't in plan mode
#   - Claude's last message doesn't end in a question (it's asking, not finishing)
#   - the folder is a git repo with an executable scripts/check.sh (each repo opts in)
#   - something other than docs changed since the base branch (uncommitted or committed)
#   - this exact set of changes hasn't already passed
# When the check fails, it sends Claude back to fix it, at most 3 times per session.
# Tests: tools/claude/test.sh
set -u
# Desktop sessions can start with a short PATH; make sure jq, git and Homebrew tools resolve.
export PATH="/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:$PATH"

input=$(cat)
cwd=$(jq -r '.cwd // empty' <<<"$input")
mode=$(jq -r '.permission_mode // empty' <<<"$input")
session=$(jq -r '.session_id // "unknown"' <<<"$input")
last=$(jq -r '.last_assistant_message // empty' <<<"$input" | sed -e 's/[[:space:]*_`)]*$//')
last=${last: -1}

[ "$mode" = "plan" ] && exit 0
[ "$last" = "?" ] && exit 0
[ -n "$cwd" ] && cd "$cwd" 2>/dev/null || exit 0
root=$(git rev-parse --show-toplevel 2>/dev/null) || exit 0
check="$root/scripts/check.sh"
[ -x "$check" ] || exit 0
cd "$root" || exit 0

# What this work changed: everything since the remote's default branch (OrcaCore's isn't
# main), plus untracked files.
base_ref=$(git symbolic-ref -q --short refs/remotes/origin/HEAD 2>/dev/null) || base_ref=origin/main
base=$(git merge-base HEAD "$base_ref" 2>/dev/null || git rev-parse HEAD)
changed=$( { git diff --name-only "$base"; git ls-files --others --exclude-standard; } | sort -u)
[ -z "$changed" ] && exit 0
# Docs-only changes don't need the check.
grep -qvE '(\.md$|^docs/)' <<<"$changed" || exit 0

# Skip if this exact tree already passed.
state="$HOME/.cache/claude-stop-check"
mkdir -p "$state"
tree=$( { git rev-parse HEAD; git diff "$base"; git ls-files -z --others --exclude-standard | xargs -0 shasum 2>/dev/null; } | shasum | cut -c1-16)
[ -f "$state/pass-$tree" ] && exit 0

# Let a stuck session stop after 3 blocked attempts, and say so.
tries_file="$state/tries-$session"
tries=$(cat "$tries_file" 2>/dev/null || echo 0)
if [ "$tries" -ge 3 ]; then
  rm -f "$tries_file"
  jq -nc '{systemMessage: "scripts/check.sh still fails after 3 attempts; the session stopped anyway."}'
  exit 0
fi

log="$state/last-$session.log"
if "$check" >"$log" 2>&1; then
  touch "$state/pass-$tree"
  rm -f "$tries_file"
  exit 0
fi

echo $((tries + 1)) >"$tries_file"
reason="scripts/check.sh failed (attempt $((tries + 1)) of 3). Fix the failures below before finishing. If a failure has nothing to do with this change, say so plainly and stop.

$(tail -n 60 "$log")"
jq -nc --arg r "$reason" '{decision: "block", reason: $r}'
exit 0
