#!/bin/bash
# SPDX-License-Identifier: MPL-2.0
# Claude Code SessionStart hook (h3ckman/forge#128, plan docs/plans/claude-config.md decision 6),
# installed at ~/.claude/hooks/session-start.sh by tools/claude/install.sh.
#
# It delays the session's start, so it stays fast, and what it prints reaches Claude as
# context, so each warning is one line that says what to do. It only reads the repo's files:
# nothing from a repo runs here, so a session can't change what runs when the next one starts.
#
# On this Mac: a warning when the disk has under 25 GB free (guard-bash stops builds at 20).
# In h3ckman repos:
#   - sets core.hooksPath to .githooks where the repo has that folder and nothing is set;
#   - fetches origin in the background, with git hooks off;
#   - in a new worktree, copies the gitignored files that .worktreeinclude lists from the main
#     checkout when they're missing;
#   - says when ~/.claude differs from forge's tools/claude (origin/main), so Alex reinstalls;
#   - iOS (a .xcodeproj at the root): warns when the simulator named in scripts/check.repo.sh
#     isn't there, or the Metal toolchain the repo's shaders need is missing;
#   - Rust: warns when a rust-toolchain.toml's toolchain isn't installed;
#   - Android (a gradlew at the root): warns when there's no JDK or Android SDK.
# Tests: tools/claude/test.sh. These variables are for them: CLAUDE_SESSION_START_MIN_FREE_GB,
# CLAUDE_SESSION_START_NO_FETCH=1, CLAUDE_CONFIG_FORGE (forge's folder).
set -u
export PATH="/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:$PATH"

min_free_gb=${CLAUDE_SESSION_START_MIN_FREE_GB:-25}
input=$(cat)
cwd=$(jq -r '.cwd // empty' <<<"$input" 2>/dev/null)
[ -n "$cwd" ] && cd "$cwd" 2>/dev/null || cd "$HOME" || exit 0

warnings=()
warn() { warnings+=("$1"); }
finish() {
  [ ${#warnings[@]} -eq 0 ] && exit 0
  printf '%s\n' "${warnings[@]}" | jq -Rsc '{hookSpecificOutput: {hookEventName: "SessionStart", additionalContext: rtrimstr("\n")}}'
  exit 0
}

free_kb=$(df -k . 2>/dev/null | awk 'NR==2 {print $4}')
if [ -n "$free_kb" ] && [ "$free_kb" -lt $((min_free_gb * 1024 * 1024)) ]; then
  warn "Disk: only $((free_kb / 1024 / 1024)) GB free; guard-bash refuses builds under 20 GB. Tell the director, which archives merged worktrees; don't delete anything yourself."
fi

root=$(git rev-parse --show-toplevel 2>/dev/null) || finish
git -C "$root" remote get-url origin 2>/dev/null | grep -qE 'github\.com[:/]h3ckman/' || finish
cd "$root" || finish
main=$(cd "$(git rev-parse --path-format=absolute --git-common-dir)/.." && pwd)

# Git hooks: commits run .githooks/pre-commit, the repo check's fast mode.
if [ -d .githooks ] && [ -z "$(git config core.hooksPath)" ]; then
  git config core.hooksPath .githooks 2>/dev/null \
    || warn "Git hooks are off here: run git config core.hooksPath .githooks from a terminal."
fi

# A background fetch keeps "behind origin" answers current. Hooks, gc and maintenance are off,
# so nothing from the repo runs.
if [ "${CLAUDE_SESSION_START_NO_FETCH:-}" != 1 ]; then
  ( git -c core.hooksPath=/dev/null -c gc.auto=0 -c maintenance.auto=false fetch --quiet origin </dev/null >/dev/null 2>&1 & )
fi

# New worktrees: the gitignored files .worktreeinclude lists (gitignore patterns, without
# negation or **), copied from the main checkout when they're missing here.
if [ "$root" != "$main" ] && [ -f .worktreeinclude ]; then
  copied=()
  while IFS= read -r pattern || [ -n "$pattern" ]; do
    pattern=${pattern%%#*}
    pattern=$(printf '%s' "$pattern" | sed -e 's/[[:space:]]*$//' -e 's/^[[:space:]]*//' -e 's#^/##')
    case "$pattern" in ""|!*|*..*|*'**'*) continue ;; esac
    # The pattern's glob expands, but a space in it doesn't split it.
    old_ifs=$IFS
    IFS=$'\n'
    for src in "$main"/$pattern; do
      [ -f "$src" ] || continue
      rel=${src#"$main"/}
      [ -e "$rel" ] && continue
      git -C "$main" check-ignore -q -- "$rel" || continue
      mkdir -p "$(dirname "$rel")" && cp -p "$src" "$rel" && copied+=("$rel")
    done
    IFS=$old_ifs
  done < .worktreeinclude
  [ ${#copied[@]} -gt 0 ] && warn "Copied from the main checkout (.worktreeinclude): ${copied[*]}."
fi

# Drift between ~/.claude and forge's tools/claude on origin/main: the hooks, the rules, the
# agents, the skills, and every entry of the settings fragment.
forge=${CLAUDE_CONFIG_FORGE:-}
if [ -z "$forge" ]; then
  case "$(git remote get-url origin)" in
    *h3ckman/forge.git|*h3ckman/forge) forge=$main ;;
    *) forge="$main/../forge" ;;
  esac
fi
if [ -d "$forge" ] && git -C "$forge" rev-parse -q --verify origin/main:tools/claude/hooks >/dev/null 2>&1; then
  drift=()
  while IFS= read -r path; do
    rel=${path#tools/claude/}
    case "$rel" in
      hooks/*|rules/*|agents/*|skills/*) ;;
      *) continue ;;
    esac
    if ! git -C "$forge" show "origin/main:$path" 2>/dev/null | cmp -s - "$HOME/.claude/$rel"; then
      drift+=("$rel")
    fi
  done < <(git -C "$forge" ls-tree -r --name-only origin/main -- tools/claude/hooks tools/claude/rules tools/claude/agents tools/claude/skills)
  fragment=$(git -C "$forge" show origin/main:tools/claude/settings-fragment.json 2>/dev/null)
  if [ -n "$fragment" ]; then
    missing=$(jq -r --argjson f "$fragment" '
      . as $s
      | ([["permissions","allow"], ["permissions","ask"], ["permissions","deny"],
          ["sandbox","filesystem","denyWrite"], ["sandbox","excludedCommands"]][]
         | . as $p
         | select(((($f | getpath($p)) // []) - (($s | getpath($p)) // [])) | length > 0)
         | join(".")),
        ($f.hooks // {} | keys[] | select($f.hooks[.] != ($s.hooks[.] // null)) | "hooks." + .)
      ' "$HOME/.claude/settings.json" 2>/dev/null) || missing="settings.json"
    while IFS= read -r m; do [ -n "$m" ] && drift+=("$m"); done <<<"$missing"
  fi
  if [ ${#drift[@]} -gt 0 ]; then
    warn "Claude Code config: ~/.claude differs from forge's tools/claude on origin/main (${drift[*]}). Tell Alex to run: cd ~/Development/forge && git pull && ./tools/claude/install.sh"
  fi
fi

# iOS: the simulator the repo's layer builds for, and the Metal toolchain for its shaders.
if ls -d ./*.xcodeproj >/dev/null 2>&1 && command -v xcrun >/dev/null 2>&1; then
  if [ -f scripts/check.repo.sh ]; then
    sim=$(sed -nE 's/^[[:space:]]*CHECK_XCODE_DESTINATION=.*name=([^,"'"'"']+).*/\1/p' scripts/check.repo.sh | head -1)
    if [ -n "$sim" ] && ! xcrun simctl list devices available 2>/dev/null | grep -qF "    $sim ("; then
      warn "iOS: the simulator \"$sim\" that scripts/check.repo.sh builds for isn't installed. Create it with xcrun simctl create \"$sim\" \"$sim\", or tell Alex its runtime is missing."
    fi
  fi
  # A stale xcrun cache can hide a toolchain that's installed, so it's cleared first.
  if [ -n "$(git ls-files -- '*.metal' | head -1)" ] && { xcrun --kill-cache >/dev/null 2>&1; ! xcrun metal -v >/dev/null 2>&1; }; then
    warn "iOS: the Metal toolchain is missing, so the shaders won't build. Ask Alex to run xcodebuild -downloadComponent MetalToolchain."
  fi
fi

# Rust: each pinned toolchain.
while IFS= read -r channel; do
  [ -n "$channel" ] || continue
  if ! command -v rustup >/dev/null 2>&1; then
    warn "Rust: rustup isn't installed, and this repo pins toolchain $channel. Tell Alex."
  elif ! rustup toolchain list 2>/dev/null | grep -qE "^$channel(-|[[:space:]]|$)"; then
    warn "Rust: toolchain $channel (rust-toolchain.toml) isn't installed. Run rustup toolchain install $channel."
  fi
done < <(git ls-files -- 'rust-toolchain.toml' '*/rust-toolchain.toml' | while IFS= read -r f; do
  sed -nE 's/^[[:space:]]*channel[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/p' "$f" | head -1
done | sort -u)

# Android: a JDK and the SDK, once the repo has a Gradle build.
if [ -f gradlew ]; then
  if [ -z "${JAVA_HOME:-}" ] && ! /usr/libexec/java_home >/dev/null 2>&1; then
    warn "Android: no JDK found (JAVA_HOME or /usr/libexec/java_home). Tell Alex."
  fi
  if [ -z "${ANDROID_HOME:-}${ANDROID_SDK_ROOT:-}" ] && [ ! -d "$HOME/Library/Android/sdk" ]; then
    warn "Android: no Android SDK found (ANDROID_HOME or ~/Library/Android/sdk). Tell Alex."
  fi
fi

finish
