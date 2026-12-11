# Decisions

| # | Decision | Date |
|---|---|---|
| VK-1 | ViewportKit is its own MPL-2.0 package, standalone (common formats, a one-line viewer), the base of every Forge 3D view (forge D-52); renderers plug in | 2026-12-11 |
| VK-2 | Apple's pieces first (RealityKit camera controls and entity gestures, Model I/O, Quick Look); our own code only where they can't keep the interaction rules, with the reason recorded here | 2026-12-11 |
| VK-3 | Android shares a spec with test vectors, not code by default; shared Rust or Kotlin Multiplatform logic stays an option | 2026-12-11 |
| VK-4 | Our own camera and input layer on UIKit recognizers, UIKey commands and AppKit events, with SwiftUI overlays; RealityKit's camera controls and entity-targeted gestures and SwiftUI's gestures can't keep the rules (evaluation below) | 2026-12-11 |
| VK-5 | The spec's test vectors are produced by the Swift reference and checked by analytic tests; they are the contract for other implementations | 2026-12-11 |
| VK-6 | One `ViewportKit` product: camera, input rules and protocols build on Linux; views, overlays and the string catalog compile only where SwiftUI exists | 2026-12-11 |
| VK-7 | Our own readers for STL, OBJ, PLY, 3MF and glTF/GLB (portable, tested on Linux, units and axes explicit, with a ZIP and DEFLATE reader for 3MF); Model I/O only for USD, which it alone reads well | 2026-12-11 |
| VK-8 | `ViewportKitRealityKit` draws with a `RealityView` (iOS 18, macOS 15) whose camera follows `ViewportCamera`; picking and handle drags use our own ray casts, so tests and every renderer agree; read-only views report objects as not movable | 2026-12-11 |
| VK-9 | The file readers are a Rust crate (`rust/`, forge D-53), shipped to Apple platforms as an XCFramework through UniFFI and to Android later; ZIP through the `zip` crate; one conformance suite (`spec/formats`) for every implementation; Model I/O stays the Apple path for USD. Supersedes VK-7's Swift readers, which stay as the fallback until the first binary release | 2026-12-11 |
| VK-11 | One wgpu renderer for every 3D view (`rust/crates/viewportkit-render`, forge D-56): layers recorded into one pass, driven by `ViewportCamera`; RealityKit stays for AR only | 2026-12-11 |
| VK-10 | Snapshots are drawn on the CPU (`ViewportSnapshot`), and USDZ is our own USD text in a USDZ package; Model I/O's USD export was tried and not used | 2026-12-11 |

## VK-4 · Apple's pieces, rule by rule (2026-12-11)
Evaluated against the iOS 17 / macOS 14 floor (SlicerKit's G-code preview uses ViewportKit and stays on iOS 17).
- **Camera** (Z-up, fitted home view, saved and shared state): RealityKit's `realityViewCameraControls(.orbit)` (iOS 18) orbits a `RealityView`'s camera in RealityKit's Y-up world with its own rates and limits, no home view fitted to a visible area, no pivot under the finger, and no pose an app can read, save or hand to another view; it doesn't exist for a Metal view. **Not used:** renderers place their own camera from `ViewportCamera` (`viewMatrix`, `transform`).
- **One finger orbits or drags what it started on:** entity-targeted gestures (`DragGesture().targetedToAnyEntity()`, with `InputTargetComponent` and collision shapes) find the entity under a finger, but can't express the handle/object precedence or selected-versus-picked-up, need collision shapes for screen-sized handle targets, and don't exist for a Metal view. **Not used for the decision;** `ViewportKitRealityKit` may answer the hit test with RealityKit's ray casts where that's simpler.
- **Two fingers pan, pinch and twist:** SwiftUI has `MagnifyGesture` and `RotateGesture` but no two-finger pan (`DragGesture` follows one touch). **UIKit:** a two-touch pan with a pinch and a rotation, recognised together.
- **Two- and three-finger taps:** SwiftUI's tap gestures count taps, not fingers. **UIKit** (`numberOfTouchesRequired`).
- **Pencil alongside fingers, hover:** SwiftUI gestures don't tell a finger from a Pencil. **UIKit** (`allowedTouchTypes`; `UIHoverGestureRecognizer` with `zOffset` for Pencil hover); `UIPencilInteraction` for double tap and squeeze (iOS 17.5).
- **Pointer and trackpad:** mouse buttons and wheel-versus-trackpad scrolling exist only in UIKit (`buttonMask`, `allowedScrollTypesMask`) and AppKit events. **Used.**
- **Keyboard:** SwiftUI's `onKeyPress` needs a focused SwiftUI view and doesn't list keys in the iPad's ⌘ overlay; `UIKeyCommand` does. **Used** on iOS; `keyDown` on the Mac; menu commands through SwiftUI `Commands` and a focused-scene value.
- **Overlays:** SwiftUI views positioned with the camera. `RealityView` attachments only work inside a `RealityView`, so they can't serve a Metal view. **SwiftUI used.**
- **Also used:** Reduce Motion (no coasting or animated transitions), SwiftUI transactions (`withAnimation { camera = nil }`), `@ScaledMetric` for overlay sizes (large text), accessibility actions for every camera command.
- **Out:** `ARView.installGestures` (ARView only, Y-up, plane translation), SceneKit's camera controller (deprecated).
- **Later:** with an iOS 18 floor, `UIGestureRecognizerRepresentable` could attach the same recognisers to SwiftUI views directly instead of through an overlay view. Model I/O, Quick Look and AR Quick Look are evaluated with the formats and the RealityKit renderer (plan steps 4 and 5).

## VK-7 · Format readers (2026-12-11; superseded by VK-9)
- **Model I/O** reads OBJ, PLY, STL and USD on Apple platforms, but it isn't on Linux (where the readers' tests run and an Android port would follow the same rules), it guesses units, it turns OBJ and STL Y-up, and it doesn't read 3MF or glTF. So ViewportKit reads STL, OBJ (with MTL colours), PLY, 3MF and glTF/GLB itself, from the formats' specifications, with explicit units and axes: printing formats are millimetres and Z up unless the file says otherwise (3MF's `unit`), glTF is metres and Y up, and `ViewportReadOptions` overrides both.
- **USD** goes through Model I/O (`MDLAsset`), which reads `.usda`, `.usdc` and `.usdz`; the up axis comes from the stage and the unit from `metersPerUnit` when a text stage states it (else metres, as Apple's tools write). Not available on Linux.
- **3MF** packages are ZIPs: a small ZIP and DEFLATE (RFC 1951) reader keeps them portable, since Linux has no Compression framework. The Production extension's `p:path` components are followed into other model parts.
- **Hardening:** binary STL whose header starts with "solid", truncated files (the triangles that are there), NaN vertices dropped, index bounds checked, a triangle budget (`maximumTriangleCount`, 20 million by default) before memory is spent.
- forge-ios's AGPL `MeshImport` was not copied; these readers are written fresh under MPL-2.0.

## VK-8 · The RealityKit renderer (2026-12-11)
- **`RealityView`** with a virtual camera: a `PerspectiveCamera` placed from `ViewportCamera` on every camera change (outside SwiftUI's update), under a root entity that turns millimetres with Z up into RealityKit's metres with Y up. `RealityView` needs iOS 18 and macOS 15, so the RealityKit product's views carry that availability while the core stays on iOS 17. `ARView` (iOS 13) was the alternative; `RealityView` is where Apple's work goes.
- **Picking** is a Möller–Trumbore ray cast over each object's triangles after a box test, in Swift, not RealityKit's collision ray casts: the same answer in tests, no collision shapes to build for big meshes. A bounding-volume hierarchy is the lever if hover on million-triangle meshes gets slow.
- **Handles** are RealityKit entities scaled every camera change to a fixed size in points (84-point arms, 44-point touch targets); X and Y move arrows, a Z ring, a uniform-scale knob, cycled by `ModelTool` (Apple Pencil's double tap or squeeze). Objects turn about Z only and stay on the plate.
- **Read-only:** `ModelScene.isEditable = false` (what `ModelViewer` uses) reports objects as not movable (`ViewportHit.ObjectHit.isMovable`, spec "What a drag grabs"), so a drag over an object orbits about it and a double tap fits it.
- **Not yet:** per-vertex colours (RealityKit's materials don't read them; parts use their material colour), snapshots and thumbnails, USDZ export for AR Quick Look, and a sample app.

## VK-9 · The readers in Rust (2026-12-11, forge D-53)
- **Why:** Alex decided (forge D-53) that ViewportKit's readers are written once in Rust and shared with Android through UniFFI, like SlicerKit's own engine. Choosing files stays native (Files and the document picker on Apple, the system pickers on Android); the readers only turn bytes into a mesh.
- **Shape:** `rust/crates/viewportkit-formats` (STL, OBJ with MTL, PLY, 3MF with the Production extension, glTF/GLB; `#![forbid(unsafe_code)]`; ZIP with the `zip` crate, XML with `quick-xml`, JSON with `serde_json`) and `rust/crates/viewportkit-formats-ffi` (UniFFI: flat `f32` arrays across the boundary, a callback for neighbouring files). `scripts/build-formats.sh` builds arm64 static libraries for iOS, the iOS Simulator and macOS into `rust/build/ViewportKitFormatsFFI.xcframework` and regenerates the Swift bindings in `Sources/ViewportKitFormatsRust`, which CI checks are current. Dependencies are permissive (`rust/NOTICE.md`).
- **Conformance:** `spec/formats/expected.json` with the fixtures in `spec/formats/fixtures` is the suite every implementation passes: the Rust crate's `conformance` test, Swift's `ViewportKitFormatsTests` with either reader, and a Kotlin binding later. Fuzzing with `cargo-fuzz` runs weekly per format.
- **The Swift readers stay as the fallback for now:** `Package.swift` uses the local XCFramework when it exists, else the release `rust/formats.lock.json` names, else the Swift readers. No release exists yet (binary releases need Alex's approval), so without the fallback the package's formats wouldn't work for anyone who just adds it. Once the first binary release is in the lock file, the Swift parsing code goes.
- **USD** stays on Model I/O (VK-7).

## VK-10 · Snapshots and USDZ (2026-12-11)
- **Snapshots** (`ViewportSnapshot`, `ModelScene.snapshot`) are drawn on the CPU: a depth buffer, perspective-correct depth, a light over the viewer's shoulder, 2×2 supersampling, premultiplied sRGB out (`ViewportImage`, `cgImage`). Quick Look thumbnail extensions have little memory and may have no GPU, and the same code runs on Linux and in tests. `RealityRenderer` (iOS 18) is the GPU alternative if quality ever needs it.
- **USDZ** (`ViewportMesh.writeUSDZ`, `ModelScene.writeUSDZ`): Model I/O can't write `.usdz` (`canExportFileExtension("usdz")` is false), and its `.usdc` export of our meshes came out with no points or normals, a wrong extent, mistyped shader inputs and no `metersPerUnit` (checked with `usdcat` and `usdchecker`). So ViewportKit writes the stage as USD text (metres, Y up, one mesh and one `UsdPreviewSurface` per part) and packages it as USDZ itself: an uncompressed ZIP whose entries start on 64-byte boundaries. Apple's `usdchecker --arkit` accepts it, and a test runs that check wherever the tool exists. Large meshes make large text; a binary (`usdc`) writer is the lever if that matters.


## VK-11 · One wgpu renderer (2026-12-11; forge D-56, decided)
- **Layers in one pass.** A `Scene` holds layers (the bed, meshes, handles; G-code next), each a `Layer`. A `Target` owns the surface, the pass, the depth buffer, MSAA and the clear. It binds the frame block (`shaders/frame.wgsl`) at group 0 and asks each layer, by stage (opaque, transparent, overlay) and then insertion order, to record its draws. Layers own their buffers, per-frame uniforms and pipelines, cached per colour format and sample count.
- **Picking.** Picking is the same pass shape narrowed to one pixel. Layers write `(slot + 1) << 24 | id` and the world point. Handles aren't picked; `ModelScene` hit-tests their larger touch targets.
- **Flat shading** uses screen-space derivatives, so meshes keep shared vertices (12 bytes a position, and 12 more for normals only when the file has them).
- **C ABI:** `include/viewportkit_render.h`, generated by cbindgen 0.29 (`scripts/render-header.sh`); CI fails if it's stale.
- **Tests:**
  - shaders validate with naga without a GPU;
  - offscreen scenes, picking and snapshots run on lavapipe in CI (`rust-render.yml`);
  - snapshots are compared only there, since other GPUs rasterise slightly differently.
- **Release profile stays at `opt-level = 3`.** Linked into a stripped iOS binary: 3.68 MB at 3, 4.12 MB at `"s"`, 3.65 MB at `"z"`. Neither smaller setting pays.
- **No render thread.** Encoding a frame takes 0.6–0.8 ms of the main thread with 5 M triangles (the spike's benchmark), well inside a 120 Hz frame. Revisit if a device profile shows the main thread.
- **Swift host:** `ViewportKitWGPU.WGPUModelSceneView` draws into a `CAMetalLayer` inside `ViewportView`, so gestures, handles and overlays are `ModelSceneView`'s. Frames come from a display link, only when something changed.
- **Numbers and the plan:** forge `docs/plans/wgpu-viewport.md`. The sample's Renderer Benchmark screen measures both renderers.
