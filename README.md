# ViewportKit

A 3D viewport for iPhone, iPad and Mac, made for working on real objects (3D printing, CAD, scans): one camera model, touch, Apple Pencil, trackpad, mouse and keyboard controls that feel the same everywhere, and pluggable renderers. Swift, SwiftUI, MPL-2.0.

**Status:** being built (December 2026): the core (camera, input rules, overlays, test vectors), the format readers and the RealityKit renderer with `ModelViewer` work in tests and builds; the sample runs on the iPhone and iPad simulators, and CI runs it there; nothing has been tried on a device yet. Not released yet. See [`docs/plans/first-version.md`](docs/plans/first-version.md).

## Why
Apple's frameworks draw 3D well, but there's no maintained, open viewport for *working* in 3D on iPhone and iPad: SceneKit is deprecated, and RealityKit's camera controls are built for showing an object, not editing one. ViewportKit fills that gap: Z-up for fabrication, a fitted home view, orbit around the point under your finger, screen-space pan, zoom toward your fingers, inertia, standard views, Pencil that grabs while fingers navigate, and the same rules with a trackpad, mouse or keyboard.

## Shape
| Product | What | Depends on |
|---|---|---|
| `ViewportKit` | Camera, input, hit-testing and renderer protocols, overlays (view cube, axes, scale bar), menu commands, accessibility, saved view state | SwiftUI, UIKit/AppKit only; camera and gesture logic also builds on Linux |
| `ViewportKitFormats` | Readers for STL, OBJ (with MTL colours), PLY, 3MF (with the Production extension), glTF/GLB and USD into a plain mesh, in millimetres with Z up | The Rust readers in `rust/` (an XCFramework, shared with Android); Model I/O for USD |
| `ViewportKitRealityKit` | A RealityKit renderer for meshes (`ModelScene`, `ModelSceneView`) with selection, move, rotate and scale handles, snapping and undo; `ModelViewer(url:)` | ViewportKit, ViewportKitFormats, RealityKit (iOS 18, macOS 15) |

Other renderers plug in through `ViewportRenderer`. The wgpu renderer in `rust/` (forge D-56) also draws G-code, from the move buffer in [`docs/spec.md`](docs/spec.md), as SlicerKit's G-code preview does with it ([h3ckman/SlicerKit](https://github.com/h3ckman/SlicerKit)).

## Sample
[`Examples/ViewingModels`](Examples/ViewingModels): open a model, navigate it, arrange it on a plate, and share a snapshot or a USDZ.

## Used by
[Thingforge](https://thingforge.app) ("Thingforge: Make It Real"), an iPhone and iPad 3D-printing studio ([h3ckman/forge-ios](https://github.com/h3ckman/forge-ios), built on [Forge](https://github.com/h3ckman/forge)), and [SlicerKit](https://github.com/h3ckman/SlicerKit)'s G-code preview.

## Licence
[MPL-2.0](LICENSE). Contributions under the [Developer Certificate of Origin](CONTRIBUTING.md).
