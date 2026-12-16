# CLAUDE.md

@AGENTS.md

## Claude Code only
- **Start with `/kickoff`** from forge (`../forge/.claude/skills/kickoff/SKILL.md`): read the docs, check them against this machine, and write your reading, plan and doubts in plan mode before changing anything. The order of work across repos: forge `docs/guides/working-with-claude.md`.
- **Session rules are forge's,** copied into this repo's `.claude/rules/` from forge's `tools/claude/rules/` by `sync-check.sh`: worktrees, branches and pull requests; commands in the sandbox; plan and docs passes; coordinating sessions. Track work with the `track-work` skill and forge's `tools/github/track.py`.
- **In the sandbox, run `swift`, `xcodebuild` and `cargo` as plain commands:** no `cd` before them and no redirect after them, so they run outside Claude's sandbox. Point them at paths (`swift test --package-path <path>`, `xcodebuild -project <path>`, `cargo test --manifest-path <path>/rust/Cargo.toml`), and cut output with the tools' own options. Run them from your own worktree.
- **Skills:** `track-work`, `start-child` and `child-handback` (forge's, copied into `.claude/skills/`).
