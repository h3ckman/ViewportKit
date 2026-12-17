# Agent guide: ViewportKit

ViewportKit is the shared 3D viewport for Thingforge and its libraries (forge D-52): one camera, one input layer (touch, Pencil, trackpad, mouse, keyboard), hit-testing and renderer protocols, overlays, and one wgpu renderer that draws models, the bed and G-code as layers (forge D-56). Swift and SwiftUI, with Rust readers and renderer in `rust/`; MPL-2.0. This file is the start for every agent, and for people too. The plan and decisions for every Forge repo live in [forge](https://github.com/h3ckman/forge) (its `docs/`, decisions `D-nn`); clone it beside this repo as `../forge`. Read it by path; changes there run in a session there.

## Start here
1. This file, then [`CONVENTIONS.md`](CONVENTIONS.md): the repo's rules (`CONV-n`).
2. The doc rules: forge's [shared ones](https://github.com/h3ckman/forge/blob/main/docs/conventions/docs.md).
3. The map of the docs, [`docs/README.md`](docs/README.md), then [`docs/plans/first-version.md`](docs/plans/first-version.md), [`docs/decisions.md`](docs/decisions.md) and forge `docs/decisions/D-52-one-shared-3d-viewport.md`.
4. Your task's issue, and its plan in this repo's `docs/plans/` or forge's.

## Hard rules
One line each; the rule itself is in `CONVENTIONS.md`.
- **Scope:** viewing, navigating and drawing 3D; never slicing, G-code reading or app features, and no dependency on SlicerKit (`CONV-1`).
- **Ask Alex first** before shipping an app to the public; library releases are routine (`CONV-11`).
- **Never weaken a check.** `scripts/check.sh` and `.githooks/` come from forge; fix what they report.
- **Nothing secret in git** (`CONV-7`).
- **Licenses:** an SPDX line first in every source file; Apple frameworks only unless a decision says otherwise; check against forge D-23 (`CONV-6`).
- **No Claude attribution** in commits or pull requests (`CONV-9`).
- **Test-first** for camera maths and gesture rules (`CONV-5`); the spec's test vectors are the contract for other implementations (`CONV-4`).
- **Accessibility is part of done** (`CONV-14`).

## Where things live
| What | Where |
|---|---|
| The repo's rules | [`CONVENTIONS.md`](CONVENTIONS.md) |
| Interaction rules, camera numbers, the G-code move buffer | [`docs/spec.md`](docs/spec.md), vectors in `spec/` |
| Decisions (`VK-n`) | [`docs/decisions.md`](docs/decisions.md) |
| What's next, plans | [`docs/roadmap.md`](docs/roadmap.md), [`docs/plans/`](docs/plans/first-version.md) |
| Swift products | `Sources/` (`ViewportKit`, `ViewportKitFormats`, `ViewportKitRealityKit`, `ViewportKitRender`) |
| Rust readers and renderer | `rust/crates/` (forge D-53, D-56) |
| Tests, sample app | `Tests/`, `Examples/ViewingModels` |
| Forge's decisions, doc templates | forge `docs/decisions/`, forge `docs/templates/` |

## Build
```bash
swift build
```
The Rust XCFrameworks come from the release named in `rust/*.lock.json`; `scripts/build-formats.sh` and `scripts/build-render.sh` build them locally.

## Test
```bash
swift test
./scripts/check.sh
```

## Done means
`CONV-14` in `CONVENTIONS.md`, and `scripts/check.sh` passing.
