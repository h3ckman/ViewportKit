#!/bin/bash
# SPDX-License-Identifier: MPL-2.0
# Claude Code PreToolUse hook for Bash (h3ckman/forge#128), installed at
# ~/.claude/hooks/guard-bash.sh by tools/claude/install.sh.
# Turns seven mistakes that need logic a permission rule can't express into an instant, explained
# denial. GitHub's rulesets and the settings fragment's deny rules hold the rest; the guide's
# "Where each guard lives" maps them (docs/guides/claude-config.md).
#   1. Starting a build with under 20 GB free.
#   2. gh pr merge --admin, which skips CI, on a PR that changes more than docs (h3ckman repos).
#   3. A GIT_* variable set for a command: it sets config keys or programs git runs.
#   4. git --config-env, or git -c with a key check 5 doesn't allow.
#   5. git config writes to any key but a short list.
#   6. A forced git worktree remove that would lose commits no remote has.
#   7. Pushes the asks can't see: a force push in a short-option cluster (-uf), and a remote
#      branch delete written as :<branch> or -d, which shared feat/ branches can't take.
# Each check reads the line's simple commands by their leading words: the line is split at
# ; & | ( ) ` and newlines outside quotes, heredoc bodies are skipped and quotes dropped, so
# text inside a quoted argument or a heredoc never starts a command. The body of sh -c, bash -c
# and the like, and eval's words, are split and checked the same way.
# Tests: tools/claude/test.sh. GUARD_BASH_GH replaces gh there, and GUARD_BASH_GH_TIMEOUT
# (seconds, default 10) limits it.
set -u
export PATH="/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:$PATH"

MIN_FREE_GB=20
input=$(cat)
cmd=$(jq -r '.tool_input.command // empty' <<<"$input" 2>/dev/null) || exit 0
cwd=$(jq -r '.cwd // empty' <<<"$input" 2>/dev/null)
[ -z "$cmd" ] && exit 0
if [ -n "$cwd" ]; then cd "$cwd" 2>/dev/null || true; fi

deny() {
  jq -nc --arg r "$1" '{hookSpecificOutput: {hookEventName: "PreToolUse", permissionDecision: "deny", permissionDecisionReason: $r}}'
  exit 0
}
# gh with a time limit: a slow GitHub mustn't let the hook time out and the command through.
gh_run() {
  perl -e 'alarm shift; exec @ARGV or exit 127' "${GUARD_BASH_GH_TIMEOUT:-10}" "${GUARD_BASH_GH:-gh}" "$@" 2>/dev/null
}
allowed_key() {  # $1 = a git config key; the keys a session may set
  local k
  k=$(tr '[:upper:]' '[:lower:]' <<<"$1")
  [[ "$k" =~ ^(user\.(name|email)|pull\.(rebase|ff)|push\.(default|autosetupremote)|init\.defaultbranch|core\.autocrlf|fetch\.prune)$ ]] \
    || [[ "$k" =~ ^branch\.[A-Za-z0-9._/-]+\.(remote|merge)$ ]]
}
config_refused="Sessions may write only these git config keys, with git config or git -c: user.name, user.email, pull.rebase, pull.ff, push.default, push.autoSetupRemote, init.defaultBranch, branch.<name>.remote, branch.<name>.merge, core.autocrlf and fetch.prune. Many other keys make git run a program. Reads (--get, --list, a key alone) are fine. Ask Alex to set any other key."

# One simple command per line.
# shellcheck disable=SC2016
split_cmd() {
  printf '%s' "$1" | perl -e '
    my $s = do { local $/; <STDIN> }; my ($o, $q, @hd) = ("", "");
    for (my $i = 0; $i < length $s; $i++) {
      my $c = substr($s, $i, 1);
      if ($q) { if ($c eq $q) { $q = "" } elsif ($c eq "\\" && $q eq "\"") { $o .= substr($s, ++$i, 1) } else { $o .= $c eq "\n" ? " " : $c } next }
      if ($c eq "\x27" || $c eq "\"") { $q = $c; next }
      if ($c eq "\\") { my $d = substr($s, ++$i, 1); $o .= $d eq "\n" ? " " : $d; next }
      if (substr($s, $i, 3) ne "<<<" && substr($s, $i) =~ /^<<-?[ \t]*([\x27"]?)([^\s\x27"<>;&|()]+)\1/) { push @hd, $2; $o .= " "; $i += length($&) - 1; next }
      if ($c eq "\n") {
        $o .= "\n";
        for my $d (@hd) { while ($i + 1 < length $s) { my $e = index($s, "\n", $i + 1); $e = length $s if $e < 0; (my $l = substr($s, $i + 1, $e - $i - 1)) =~ s/^\t+//; $i = $e; last if $l eq $d } }
        @hd = (); next;
      }
      $o .= $c =~ /[;&|()`]/ ? "\n" : $c;
    }
    print $o;'
}

moved=0
scan() {  # checks every simple command in $1
  local seg segs
  segs=$(split_cmd "$1")
  while IFS= read -r seg; do check_seg "$seg"; done <<<"$segs"
}

check_seg() {
  local w k wrapped name i a pr repo files code base_dir named_dir j d kv sub args mode keys
  local force path refused p wt unpushed kept sha heads left free_kb
  read -ra w <<<"$1"
  # Leading assignments and wrappers (env -u X, command, time, nice -n 5, timeout 5...) aren't the command.
  k=0
  wrapped=0
  while [ "$k" -lt "${#w[@]}" ]; do
    case "${w[$k]}" in
      GIT_*=*) deny "Don't set GIT_* variables for a command: they set config keys or programs git runs (GIT_CONFIG_*, GIT_SSH_COMMAND, GIT_PAGER, GIT_EDITOR...), past the git config check. Rewrite the command without the variable (for example --no-pager instead of GIT_PAGER=cat), or ask Alex." ;;
      [A-Za-z_]*=*) ;;
      env|command|builtin|time|nice|nohup|timeout|exec|noglob|xargs|sudo|!) wrapped=1 ;;
      -u|-C|--unset|--chdir) [ "$wrapped" = 1 ] || break; k=$((k + 1)) ;;
      -*|[0-9]*) [ "$wrapped" = 1 ] || break ;;
      *) break ;;
    esac
    k=$((k + 1))
  done
  w=("${w[@]:$k}")
  [ "${#w[@]}" -gt 0 ] || return 0
  name=${w[0]##*/}
  case "$name" in
    cd|pushd) moved=1 ;;
    eval) scan "${w[*]:1}"; return 0 ;;
    bash|sh|zsh|dash|ksh)
      for ((i = 1; i < ${#w[@]}; i++)); do
        [[ "${w[$i]}" =~ ^-[A-Za-z]*c[A-Za-z]*$ ]] && { scan "${w[*]:$((i + 1))}"; return 0; }
        [[ "${w[$i]}" == -* ]] || break
      done ;;
    export|declare|typeset|local)
      for a in "${w[@]:1}"; do
        [[ "$a" == GIT_* ]] && deny "Don't export GIT_* variables: they set config keys or programs git runs, past the git config check. Ask Alex if you need one."
      done ;;
  esac

  # 1. Low disk: refuse to start a build that will fill it.
  if [[ "$name" == xcodebuild || "${w[*]:0:2}" =~ ^swift\ (build|test)$ || "${w[*]:0:2}" =~ ^cargo\ (build|test|clippy|run|bench|nextest)$ || "${w[0]}" =~ (^|/)scripts/check\.sh$ ]]; then
    free_kb=$(df -k . 2>/dev/null | awk 'NR==2 {print $4}')
    if [ -n "$free_kb" ] && [ "$free_kb" -lt $((MIN_FREE_GB * 1024 * 1024)) ]; then
      deny "Only $((free_kb / 1024 / 1024)) GB free on this disk (minimum $MIN_FREE_GB GB for builds). Don't start the build and don't delete anything yourself. Tell the user the disk is nearly full; the fix is archiving merged worktrees along with their DerivedData and Rust target folders."
    fi
  fi

  # 2. --admin skips the required checks, so it's only for a docs-only squash merge: every changed
  #    file is a .md file or under docs/. The PR is the number right after merge (gh pr -R x
  #    merge <N> too), and --admin=<anything> counts as --admin.
  if [ "$name" = gh ] && [ "${w[1]:-}" = pr ] && [[ " ${w[*]} " =~ \ --admin(=[^ ]*)?\  ]]; then
    pr=
    repo=
    merge=0
    for ((i = 2; i < ${#w[@]}; i++)); do
      case "${w[$i]}" in
        -R|--repo) repo=${w[$((i + 1))]:-}; i=$((i + 1)) ;;
        --repo=*) repo=${w[$i]#--repo=} ;;
        -R?*) repo=${w[$i]#-R} ;;
        merge) [ "$merge" = 1 ] || { merge=1; pr=${w[$((i + 1))]:-}; } ;;
        -*) ;;
        *) [ "$merge" = 1 ] || return 0 ;;
      esac
    done
    [ "$merge" = 1 ] || return 0
    [ -n "$repo" ] || repo=$(sed -nE 's/(^|.*[[:space:];&|(])GH_REPO=([^[:space:];&|)]+).*/\2/p' <<<"$cmd" | tail -1)
    if [ -n "$repo" ]; then
      [[ "$repo" =~ (^|/)h3ckman/ ]] || return 0
    elif [ "$moved" = 1 ]; then
      deny "An --admin merge after a cd must name its repo: gh pr merge <N> --repo <owner/repo> --admin --squash. The hook reads the PR's changed files from that repo, not from the folder it runs in."
    else
      git remote get-url origin 2>/dev/null | grep -qE 'github\.com[:/]h3ckman/' || return 0
    fi
    [[ "$pr" =~ ^[0-9]+$ ]] || deny "An --admin merge must name the PR number right after gh pr merge: gh pr merge <N> --admin --squash. The hook looks that PR up on GitHub."
    [[ " ${w[*]} " =~ \ (--squash|-s)\  ]] || deny "An --admin merge is a squash merge: gh pr merge <N> --admin --squash."
    files=$(gh_run pr view "$pr" ${repo:+-R "$repo"} --json files --jq '.files[].path')
    [ -n "$files" ] || deny "Couldn't read the PR's changed files in time to check that it's docs-only (gh pr view $pr --json files). --admin skips CI, so merge with gh pr merge <N> --auto --squash --match-head-commit <the SHA you reviewed>."
    code=$(grep -vE '\.md$|(^|/)docs/' <<<"$files" | head -3 | tr '\n' ' ')
    [ -z "$code" ] || deny "--admin skips CI, so it's only for docs-only PRs (.md files and anything under docs/). This PR also changes ${code% }. Use: gh pr merge <N> --auto --squash --match-head-commit <the SHA you reviewed>."
  fi

  [ "$name" = git ] || return 0
  # git's own options before the subcommand: -C <dir>, and check 4's -c and --config-env.
  base_dir=$PWD
  named_dir=0
  j=1
  while [ "$j" -lt "${#w[@]}" ] && [[ "${w[$j]}" == -* ]]; do
    case "${w[$j]}" in
      -C) d=${w[$((j + 1))]:-}; d=${d/#\~/$HOME}
          if [[ "$d" == /* ]]; then base_dir=$d; else base_dir=$base_dir/$d; fi
          named_dir=1; j=$((j + 2)) ;;
      -c) kv=${w[$((j + 1))]:-}; allowed_key "${kv%%=*}" || deny "$config_refused"; j=$((j + 2)) ;;
      --config-env*) deny "Don't pass --config-env to git: it sets config keys for the command, some of which run code. Ask Alex." ;;
      --git-dir|--work-tree|--namespace|--exec-path) j=$((j + 2)) ;;
      *) j=$((j + 1)) ;;
    esac
  done
  sub=${w[$j]:-}
  args=("${w[@]:$((j + 1))}")

  # 5. git config writes, in any scope, to any key but the short list; --edit and options it
  #    doesn't know are refused. A key alone, --get, --list and the like are reads.
  if [ "$sub" = config ]; then
    mode=
    keys=()
    for ((i = 0; i < ${#args[@]}; i++)); do
      case "${args[$i]}" in
        --global|--system|--local|--worktree|--includes|--no-includes|--show-origin|--show-scope|--name-only|-z|--null|--bool|--int|--bool-or-int|--path|--expiry-date|--fixed-value|--*=*) ;;
        --file|-f|--blob|--type|-t|--default|--comment) i=$((i + 1)) ;;
        --get|--get-all|--get-regexp|--get-urlmatch|--get-color|--get-colorbool|-l|--list|get|list) [ -n "$mode" ] || mode="read" ;;
        --add|--replace-all|--unset|--unset-all|set|unset) [ -n "$mode" ] || mode="write" ;;
        -*|edit|rename-section|remove-section) [ "$mode" = read ] || deny "$config_refused" ;;
        *) keys+=("${args[$i]}") ;;
      esac
    done
    [ "$mode" = read ] && return 0
    [ "${#keys[@]}" -gt 0 ] || deny "$config_refused"
    [ -z "$mode" ] && [ "${#keys[@]}" -eq 1 ] && return 0
    allowed_key "${keys[0]}" || deny "$config_refused"
  fi

  # 6. A forced git worktree remove (--force or -f) that would lose commits no remote has. A
  #    commit counts as kept when it's the head of a merged PR or under one.
  if [ "$sub" = worktree ] && [ "${args[0]:-}" = remove ]; then
    force=0
    path=
    for a in "${args[@]:1}"; do
      case "$a" in --f*|-f*) force=1 ;; -*) ;; *) [ -n "$path" ] || path=$a ;; esac
    done
    [ "$force" = 1 ] || return 0
    refused="This forced git worktree remove would lose work, so it's refused (guard-bash check 6)."
    [ -n "$path" ] || deny "$refused It names no worktree."
    p=${path/#\~/$HOME}
    if [[ "$p" != /* ]]; then
      [ "$moved" = 1 ] && [ "$named_dir" = 0 ] && deny "$refused After a cd, name the worktree by its full path."
      p=$base_dir/$p
    fi
    wt=$(git -C "$p" rev-parse --show-toplevel 2>/dev/null)
    # Or a worktree named by the end of its path, as git allows.
    [ -n "$wt" ] || wt=$(git -C "$base_dir" worktree list --porcelain 2>/dev/null | sed -n 's/^worktree //p' | grep -E "(^|/)${path//./\\.}\$" | head -1)
    [ -n "$wt" ] && [ -d "$wt" ] || deny "$refused Couldn't find the worktree '$path' to check it for unpushed commits."
    unpushed=$(git -C "$wt" log --format=%H HEAD --not --remotes 2>/dev/null) || deny "$refused Couldn't read its commits."
    [ -n "$unpushed" ] || return 0
    # One gh call, the heads of the last 200 merged PRs, keeps the hook inside its 20 s.
    heads=$(cd "$wt" && gh_run pr list --state merged --limit 200 --json headRefOid --jq '.[].headRefOid') \
      || deny "$refused Couldn't ask GitHub in time whether its commits on no remote are merged PRs. Push them, or get your parent's call."
    kept=()
    for sha in $unpushed; do
      grep -qx "$sha" <<<"$heads" && kept+=("^$sha")
    done
    left=$(git -C "$wt" log --format='%h %s' HEAD ${kept[@]+"${kept[@]}"} --not --remotes 2>/dev/null | head -5 | tr '\n' ';')
    [ -z "$left" ] || deny "$refused These commits are on no remote and in no merged PR: ${left%;}. Push them (git push origin HEAD:refs/heads/<branch>), or get your parent's call."
  fi

  # 7. Pushes the asks can't see. Plain -f, --force, +<ref> and --delete stay asks, so Alex can
  #    approve one; --force-with-lease and --force-if-includes pass.
  if [ "$sub" = push ]; then
    for a in ${args[@]+"${args[@]}"}; do
      if [[ "$a" =~ ^-[A-Za-z]*f[A-Za-z]*$ && "$a" != -f ]]; then
        deny "Write a force push as --force (or -f) on its own, not in a cluster like -uf, so Alex can approve it: the ask on force pushes can't see a cluster. Better still, push a new commit, or use --force-with-lease on your own branch."
      fi
      if [[ "$a" =~ ^\+?: || "$a" =~ ^-[A-Za-z]*d[A-Za-z]*$ || ( "$a" == --d* && "$a" != --delete && "$a" != --dry-run ) ]]; then
        deny "Delete a remote branch with git push <remote> --delete <branch>, which asks Alex: the ask can't see a :<branch> refspec or -d."
      fi
    done
  fi
}

scan "$cmd"
exit 0
