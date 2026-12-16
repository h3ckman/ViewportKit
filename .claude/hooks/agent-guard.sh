#!/bin/bash
# SPDX-License-Identifier: MPL-2.0
# PreToolUse hook for the role agents in tools/claude/agents/, each of which runs in a worktree
# of its own. Usage, from an agent's frontmatter: agent-guard.sh <architect|engineer|reviewer|verifier>
# Every role: no git push and no gh; the parent pushes and opens PRs.
#   architect  writes only docs/plans/ and docs/decisions/ in its worktree; runs only git fetch
#              origin <branch>, status, diff, log, add, commit and switch -c
#   engineer   writes only in its worktree, never the repo's checks or Claude settings
#   reviewer   writes nothing; runs only git fetch, switch --detach <sha>, status, diff, log, show
#   verifier   writes (Write and Edit) only in $TMPDIR; changes no history: no commit, add, merge,
#              rebase, reset, cherry-pick, revert or stash, and no switch except --detach <sha>
# It guards against accidents, not deliberate evasion: commands are matched as text, and write
# paths are checked as text too, so a symlink inside an allowed folder can still point outside it.
# Input: the hook's JSON on stdin. Output: a deny decision as JSON, or nothing (no decision).

set -u
export PATH="/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:$PATH"

role=${1:-}
input=$(cat)

command -v jq >/dev/null 2>&1 || { echo "agent-guard: jq is missing, so the call is denied" >&2; exit 2; }

deny() {
  jq -nc --arg r "$role agent: $1 No push, no PR: return the branch or the report to your parent." \
    '{hookSpecificOutput: {hookEventName: "PreToolUse", permissionDecision: "deny", permissionDecisionReason: $r}}'
  exit 0
}

case "$role" in architect|engineer|reviewer|verifier) ;; *) role=unknown; deny "agent-guard.sh needs a role." ;; esac

tool=$(jq -r '.tool_name // ""' <<<"$input")
cwd=$(jq -r '.cwd // ""' <<<"$input")
top=$(git -C "$cwd" rev-parse --show-toplevel 2>/dev/null) || top=""

# A file path, absolute, with no . or .. segments; empty if it can't be made so.
target() {
  local p
  p=$(jq -r '.tool_input.file_path // .tool_input.notebook_path // ""' <<<"$input")
  [ -n "$p" ] || return 0
  case "$p" in /*) ;; *) p="$cwd/$p" ;; esac
  case "/$p/" in */../*|*/./*) return 0 ;; esac
  printf '%s' "$p"
}

# Whether the command runs `git <sub>` anywhere in it, options before <sub> included.
runs_git() {
  grep -qE "(^|[^[:alnum:]_.-])[\"']?git[\"']?([[:space:]]+(-[Cc][[:space:]]+[^[:space:]]+|--[^[:space:]]+))*[[:space:]]+($1)([[:space:]]|\$)" <<<"$cmd"
}

check_write() {
  local p
  p=$(target)
  [ -n "$p" ] || deny "That path can't be checked (missing, or with . or ..)."
  case "$role" in
    architect)
      [ -n "$top" ] || deny "Not in a git worktree."
      case "$p" in "$top"/docs/plans/?*|"$top"/docs/decisions/?*) exit 0 ;; esac
      deny "It writes only under docs/plans/ and docs/decisions/ of its worktree, not $p."
      ;;
    engineer)
      [ -n "$top" ] || deny "Not in a git worktree."
      case "$p" in "$top"/?*) ;; *) deny "It writes only inside its worktree, not $p." ;; esac
      case "${p#"$top"/}" in
        scripts/check.sh|scripts/check.repo.sh|.githooks/*|.claude/settings*)
          deny "The repo's checks and Claude settings are Alex's: ${p#"$top"/}." ;;
      esac
      exit 0
      ;;
    verifier)
      local t=${TMPDIR:-/tmp}
      t=${t%/}
      case "$p" in "$t"/?*|/private"$t"/?*) exit 0 ;; esac
      deny "It writes files only in \$TMPDIR ($t), not $p. It fixes nothing."
      ;;
    reviewer) deny "It never edits." ;;
  esac
}

check_bash() {
  cmd=$(jq -r '.tool_input.command // ""' <<<"$input")
  if runs_git push || grep -qE '(^|[^[:alnum:]_.-])["'\'']?gh["'\'']?([[:space:]]|$)' <<<"$cmd"; then
    deny "git push and gh are the parent's."
  fi
  case "$role" in
    architect|reviewer)
      case "$cmd" in *[\;\&\|\`\$\<\>]*|*$'\n'*) deny "One plain command at a time: no chaining, pipes, redirects or substitution." ;; esac
      if grep -qE '(^| )(--output|--no-verify|--ext-diff|--exec)(=| |$)' <<<"$cmd" || grep -qE '^git commit( .*)? -n( |$)' <<<"$cmd"; then
        deny "That option isn't allowed."
      fi
      if [ "$role" = architect ]; then
        grep -qE '^git (status|diff|log|add|commit|switch -c)( |$)' <<<"$cmd" && exit 0
        grep -qE '^git fetch origin [A-Za-z0-9._/-]+$' <<<"$cmd" && exit 0
        deny "It runs only git fetch origin <branch>, status, diff, log, add, commit and switch -c."
      fi
      grep -qE '^git (status|diff|log|show)( |$)' <<<"$cmd" && exit 0
      grep -qE '^git fetch( origin( [A-Za-z0-9._/-]+)*)?$' <<<"$cmd" && exit 0
      grep -qE '^git switch --detach [0-9a-f]{7,40}$' <<<"$cmd" && exit 0
      deny "It runs only git fetch, switch --detach <sha>, status, diff, log and show."
      ;;
    verifier)
      if runs_git 'commit|add|merge|rebase|reset|cherry-pick|revert|stash|am|apply|restore|rm|mv'; then
        deny "It changes no history and no tracked files."
      fi
      # Any switch or checkout must be exactly --detach <sha>.
      local s
      while IFS= read -r s; do
        [ -n "$s" ] || continue
        grep -qE '^git (switch|checkout) --detach [0-9a-f]{7,40}[[:space:]]*$' <<<"$s" \
          || deny "It moves only to the SHA it checks: git switch --detach <sha>."
      done < <(grep -oE "git([[:space:]]+(-[Cc][[:space:]]+[^[:space:]]+|--[^[:space:]]+))*[[:space:]]+(switch|checkout)[^;&|)]*" <<<"$cmd")
      exit 0
      ;;
    engineer) exit 0 ;;
  esac
}

case "$tool" in
  Read|Grep|Glob|WebFetch|WebSearch|LSP|TodoWrite) exit 0 ;;
  Write|Edit|NotebookEdit) check_write ;;
  Bash) check_bash ;;
  *)
    case "$role" in engineer|verifier) exit 0 ;; esac
    deny "$tool isn't one of its tools."
    ;;
esac
