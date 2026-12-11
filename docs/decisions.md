# Decisions

| # | Decision | Date |
|---|---|---|
| VK-1 | ViewportKit is its own MPL-2.0 package, standalone (common formats, a one-line viewer), the base of every Forge 3D view (forge D-52); renderers plug in | 2026-12-11 |
| VK-2 | Apple's pieces first (RealityKit camera controls and entity gestures, Model I/O, Quick Look); our own code only where they can't keep the interaction rules, with the reason recorded here | 2026-12-11 |
| VK-3 | Android shares a spec with test vectors, not code by default; shared Rust or Kotlin Multiplatform logic stays an option | 2026-12-11 |
| VK-4 | Our own camera and input layer on UIKit recognizers, UIKey commands and AppKit events, with SwiftUI overlays; RealityKit's camera controls and entity-targeted gestures and SwiftUI's gestures can't keep the rules (evaluation below) | 2026-12-11 |
| VK-5 | The spec's test vectors are produced by the Swift reference and checked by analytic tests; they are the contract for other implementations | 2026-12-11 |
| VK-6 | One `ViewportKit` product: camera, input rules and protocols build on Linux; views, overlays and the string catalog compile only where SwiftUI exists | 2026-12-11 |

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

