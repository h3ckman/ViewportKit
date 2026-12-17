# Coordinating sessions

Alex runs several Claude Code sessions at once, one family per product. Its root is the **director**; every other session is a child with a role. The director's and managers' procedures are in the `start-child` and `child-handback` skills.

## Roles
Every session has one role; it's how the session judges what's in its lane.

| Role | Does | Never |
|---|---|---|
| **Director** | Sets direction with Alex, splits work into efforts, grants build slots, reviews and merges PRs, makes the plan, decision and tracking updates and small cross-cutting fixes, reports to Alex | Writes features, feature docs or code; does a child's work |
| **Manager** | Runs one effort: its plan and integration branch, the briefs, the children, their merges, tracking; reports to the director | Does a child's work; merges into the umbrella branch or `main`; decides what's Alex's |
| **Architect** | Turns an open design question into a proposal: options, their costs and one recommendation, in a plan or draft decision (docs-only PR) | Decides, writes code, or briefs engineers |
| **Engineer** | Builds one deliverable in its own worktree, on files it alone owns; self-reviews, runs its checks, reports | Touches another engineer's files |
| **Verifier** | Runs the checks on the combined branch and reports pass or fail with evidence | Fixes anything |
| **Reviewer** | Reviews diffs, not conclusions; sends ok or numbered must-fixes at a SHA | Edits the branch |
| **Researcher** | Answers a scoped question with sources; facts, no recommendation | Writes in a repo |

## Naming
`<product> · Director` for the root (`Thingforge · Director`). Every child: its role first, exactly as its brief says, then a keyword or two (`Engineer · Moves`). No issue number, effort letter or branch.

## Every child
- **Your brief is your scope.** One writer per file, one session per repo; if the plan looks wrong, stop and ask.
- **Permissions:** a child runs in its parent's mode, never does what was refused to its parent or Alex, and never edits CLAUDE.md, AGENTS.md or these rules: propose the change in your report.
- **Refresh points:** at the end of each step (committed and pushed), check for a message from your parent before the next.
- **Report** with a status word (`DONE`, `DONE_WITH_CONCERNS`, `BLOCKED`, `NEEDS_CONTEXT`) and link the work. Stay open after your turn: only the director says when to archive.
- **Hooks:** a denial is the rule speaking. Follow its reason and never reword a command to get past it ([`docs/guides/claude-config.md`](https://github.com/h3ckman/forge/blob/main/docs/guides/claude-config.md)).

## Splitting the work
Any role may split work whose pieces are truly separate (Alex, 2026-12-16): a **subagent** for a bounded piece that comes back this turn; a **sub-session** for a deliverable that outlives it.
- Each piece gets its own files, its own brief and a way to check it; never split what is built or tested together.
- The parent checks its helpers' results before reporting up.
- Helpers inherit these rules and the parent's limits. A sub-session is titled by the naming rule; helper scripts follow `sandbox-and-commands.md` (in the worktree's `scripts/`, run as `./scripts/<name>.sh`, throwaway ones deleted before committing).
- A sub-session starts only on a turn the user began; otherwise propose a card.

## Limits
Per family (Alex, 2026-12-16):
- 12 live sessions, the director and idle ones included;
- three levels below the director;
- per session, 4 children working or waiting for input (idle or unread ones don't count) and 6 subagents;
- 2 sessions building at once (Xcode, Swift, Rust), with 20 GB free.

Need more? Ask your parent; the director asks Alex. CI, Alex's reviews and the disk are the real bottleneck, not the number of sessions.
