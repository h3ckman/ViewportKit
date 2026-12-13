# AGENTS.md: ViewportKit

Instructions for coding agents (Claude Code reads `CLAUDE.md`, which points here).

## What this is
ViewportKit is the shared 3D viewport for Thingforge and its libraries (forge D-52): one camera, one input layer (touch, Pencil, trackpad, mouse, keyboard), hit-testing and renderer protocols, overlays. Renderers plug in. Scope: *viewing and navigating* 3D, and drawing it: one wgpu renderer (`rust/crates/viewportkit-render`, forge D-56) draws models, the bed and G-code as layers, the G-code from the move buffer in `docs/spec.md` that SlicerKit's GCodeKit produces (D-55). Model editing tools may live here too. Slicing, reading or checking G-code, and app features never do, and nothing here depends on SlicerKit. It's shaped like an Apple framework (SlicerKit's `docs/kit-conventions.md` applies: Swift API design guidelines, DocC, `Sendable`, value types for state, no singletons).

Read first: `docs/README.md` → `docs/plans/first-version.md` → `docs/decisions.md` → forge `docs/decisions/D-52-one-shared-3d-viewport.md`.

## Working agreements
- **Track the work in GitHub (forge D-37, forge `docs/guides/github.md`):** an issue per chunk of work, opened with `~/Development/forge/tools/github/track.py` before starting; commits reference it; it closes with an outcome comment. Push branches as `feat/…`, `fix/…`, `docs/…`, `chore/…` (Conventional Commits types) and merge with the PR title as the subject, never the branch name.
- **Release note in every PR (forge D-57, forge `docs/guides/releases.md`):** fill the PR template's `release-note` block with one line per change for the people who use it (`New:`, `Improved:`, `Fixed:` or `Under the hood:`), or `none`. The required `release-note / check` enforces it; release notes are built from these lines with forge's `tools/release/notes.py`.
- **Comments in code say how it is and why, or nothing.** No history or plans in code.
- **Docs layout (forge D-46):** kept-current docs at the top of `docs/`, plans in `docs/plans/` with a status line; no session log (forge D-46: learnings in the issue's closing comment, version bumps in release notes); end every session with a docs pass. The docs check runs before every commit (`.githooks/pre-commit`; turn it on once per checkout with `git config core.hooksPath .githooks`; it needs forge cloned beside this repo): broken links and merge markers block the commit; read its warnings (related docs, status, drift) and fix what applies.
- **Releases (Alex, 2026-12-11):** ViewportKit releases and their binaries are routine library releases: publish them without asking once their tests pass. Publish with the **Release** workflow on `main` (`gh workflow run release.yml -f version=X.Y.Z`): it builds both XCFrameworks on a macOS runner with `scripts/release-binaries.sh`, commits the lock files, and publishes one release with the zips and `SHA256SUMS` after checking them against the lock files; `dry_run=true` checks a change to that path without publishing. Ask Alex before anything that ships an app to the public (App Store, TestFlight, Google Play, announcements).
- **Test-first** for camera maths and gesture rules: they're pure logic and run on Linux in CI.
- **Apple first:** use the platform's own gestures, materials and accessibility; write our own only where they can't keep the rules (Z-up, fitted home view, Pencil plus fingers, identical behaviour across renderers), and record why in `docs/decisions.md`.
- **Same rules on Android later:** the gesture rules and camera numbers are a spec with test vectors (`docs/spec.md` once written), so a Kotlin implementation can match them exactly.

## Hard constraints
- MPL-2.0; every source file starts with an SPDX line. Dependencies: Apple frameworks only, unless a decision says otherwise; check licences against forge D-23.
- No Claude attribution in commits or PRs. No secrets or personal details.
- Accessibility is part of done: VoiceOver descriptions of the view, keyboard control, Reduce Motion (no inertia animations), large text for overlays.

## Definition of done
`swift build` and `swift test` pass on macOS and Linux (logic) and the iOS Simulator (UI); DocC builds without warnings; previews at every size class; docs and the log updated.
