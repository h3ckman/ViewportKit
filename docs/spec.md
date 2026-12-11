# ViewportKit interaction spec

**Status:** current for 0.1 (2026-12-11) · **Updated:** 2026-12-11

What every ViewportKit implementation does with a camera and with input, stated so another implementation (Kotlin on Android, later) can match it exactly. The Swift reference is `ViewportCamera` and `ViewportInput`; the test vectors in [`spec/vectors`](../spec/vectors) are the contract. Decisions behind it: [`decisions.md`](decisions.md) VK-4 and VK-5.

## World and screen
- **World:** millimetres, right-handed, **Z up**. For a printer, the origin is the bed's front-left corner, +X right, +Y toward the back. Formats in other units or axes are converted on import (`ViewportKitFormats`).
- **Screen:** points, origin at the view's top-left, y down (SwiftUI and UIKit; AppKit views are flipped to match).

## Camera
A turntable camera: `target` (mm), `yaw`, `pitch`, `distance` (mm), `verticalFieldOfView`, `roll` (radians).
- `backward = (cos pitch · sin yaw, −cos pitch · cos yaw, sin pitch)`; `position = target + backward · distance`; `forward = −backward`.
- `right = level · cos roll + (level × forward) · sin roll`, with `level = (cos yaw, sin yaw, 0)`; `up = right × forward`. Yaw 0 looks from the front (camera on −Y); yaw π/2 from the right. A positive roll turns the picture clockwise.
- Projection: perspective with the vertical field of view; a point's depth is its distance along `forward`. `project` and `ray(through:)` are exact inverses.

## Numbers
| Quantity | Value |
|---|---|
| Vertical field of view | 40° |
| Home view angle | yaw 0, pitch 30° |
| Pitch range | −85° to +89° |
| Distance range | min(20 mm, ¼ home) to 4 × home |
| Orbit | 0.4° per point of drag; 15° per arrow key |
| Pan keys | 5 % of the distance per ⇧ arrow |
| Zoom | distance ÷ pinch scale; 1.15× per wheel notch or ⌘+/⌘− |
| Home margin | 10 % (distance = radius ÷ sin(narrowest half-angle) × 1.1, radius = half the box diagonal, at least 1 mm) |
| Transitions | 0.3 s, smoothstep; none with Reduce Motion |
| Coasting | starts at ≥ 100 pt/s, velocity × 0.998 per ms, stops below 20 pt/s; none with Reduce Motion |
| Long press | 0.35 s |

## Home view and fitting
- **Home** frames the renderer's bounds (or a given focus point, which a printer's plate view sets to the bed's centre a quarter of the way up) from the home angle, fitted to the part of the view not covered by other interface (edge insets) and centred in it: fit the half-angles `atan(tan(fov/2) · visibleHeight / height)` and `atan(tan(fov/2) · visibleWidth / height)`, take the narrower, then pan by half the inset difference so the focus sits in the middle of the visible part.
- While the camera is at home it is *nil*: it refits whenever the view size, the insets or the bounds change, until a gesture or key moves it.
- **Fit** (a double tap on an object) keeps yaw, pitch and roll and applies the same rule to the object's bounds.
- **Standard views:** top (pitch 89°), bottom (−85°), front (yaw 0), rear (π), left (−π/2), right (π/2), the default view (yaw 0, pitch 30°); they keep the home view's target and distance and clear roll.

## Moves
- **Orbit** for a drag of (dx, dy) points: yaw −= dx · rate, pitch += dy · rate (clamped): the model follows the finger. Around a **pivot** (the surface point under where the drag started), the whole rig turns: the target's offset from the pivot rotates about the level axis by −Δpitch (the clamped change), then about +Z by Δyaw. Over empty space the pivot is the target.
- **Pan** by (dx, dy) at depth d: target += (up · dy − right · dx) · worldPerPoint(d), with `worldPerPoint(d) = 2 · d · tan(fov/2) / viewHeight`. The depth is the point under the fingers (the surface if there is one, else the target's); that point stays under the fingers.
- **Zoom toward an anchor** by factor f: clamp the new distance, take the applied factor a = distance ÷ new distance, then target = anchor + (target − anchor) ÷ a and distance ÷= a. The anchor is the surface point under the fingers or pointer, else the point under them at the target's depth; it stays where it is on screen. Keys zoom toward the target.
- **Pinch** (two fingers): from the camera when they came down, zoom toward the anchor by the total scale, roll by the total rotation if roll is on, then pan by the total translation of their centre at the anchor's new depth.

## What a drag grabs
The renderer reports the nearest handle within its touch target (whether the point is on its drawn shape, and its depth) and the nearest object under the point (its depth to the surface, and whether it's selected). Then, in order:
1. On a handle's drawn shape, in front of the object: the **handle**.
2. On the selected object (any object for the Pencil or a long press), if it's movable: the **object**. Read-only views report objects as not movable, so drags over them orbit about them.
3. Within a handle's touch target: the **handle**.
4. Otherwise the **camera** (orbit).

What the drag grabs is decided where the finger, Pencil or pointer came down, not where the drag was recognised.

## Input rules
- **One finger** or the primary button: grabs by the rule above, else orbits about the pivot. ⌥ with the primary button always orbits.
- **Long press:** grabs with "any object"; on empty space it does nothing.
- **Pencil:** grabs with "any object" and fine precision. It runs alongside one finger: the Pencil drags content while the finger orbits. Hovering reports what it would grab.
- **Only one content drag at a time:** a second source that would grab orbits instead (if no camera gesture runs) or does nothing.
- **Two fingers:** pan, pinch and (if turned on) twist together as one gesture. They end a one-finger orbit and take over; they do nothing while a finger drags content (a Pencil drag doesn't stop them).
- **Secondary or middle button:** pans at the depth of the point under it.
- **Wheel:** 1.15× per notch toward the pointer. **Trackpad scroll:** pans by the scroll delta. **Trackpad pinch:** as two fingers.
- **Taps:** a tap selects (the content decides what). A double tap fits the object under it, or goes home on empty space. Two- and three-finger taps undo and redo, only when the app turns them on.
- **Pencil double tap or squeeze:** the content's tool action.
- **Keys:** plain arrows go to the app first (to nudge a selection) and orbit 15° if it doesn't use them; ⌥ arrows always orbit; ⇧ arrows pan 5 % of the distance (up arrow moves the picture up); ⌘= or ⌘+ zooms in, ⌘− out, ⌘0 goes home. Everything else goes to the app.
- **Coasting:** releasing an orbit or a pan above 100 pt/s keeps it going with the velocity decaying as above. Any new gesture, key, or transition stops it.
- **Transitions** (home, fit, standard views) animate over 0.3 s; a camera set by the app while one runs is ignored.
- **Reduce Motion:** no coasting, no animated transitions.

## Test vectors
Each file in `spec/vectors/` is one JSON object:

```json
{
  "name": "01-orbit-empty-space",
  "rule": "One finger on empty space orbits about the view's center, 0.4° a point",
  "view": { "x": 800, "y": 600 },
  "scene": { "bounds": {...}, "boxes": [{ "id": 1, "min": [x, y, z], "max": [x, y, z] }], "selected": 1,
             "undoTaps": false, "allowsRoll": false },
  "camera": { "target": [x, y, z], "yaw": 0, "pitch": 0.5236, "distance": 700, "verticalFieldOfView": 0.6981, "roll": 0 },
  "events": [ { "type": "dragBegan", "source": "touch", "start": { "x": 40, "y": 40 }, "location": {...} }, ... ],
  "expect": { "atHome": false, "camera": {...}, "content": ["begin object 1 standard", "move", "end"] }
}
```

- **Scene:** axis-aligned boxes hit-tested by ray casting (the depth is the entry point's); the selected box has one move handle 6 mm beyond its +X face at its centre height, whose touch target is within 22 points of its projected position and whose drawn shape is within 6. `camera: null` starts at home.
- **Events:** `dragBegan` (source, start, location, modifiers), `dragChanged` (location, snapping), `dragEnded` (velocity, cancelled), `pinchBegan` (location = centre), `pinchChanged` (scale, translation, rotation; totals), `pinchEnded`, `scroll` (translation), `zoom` (steps, location), `tap`, `doubleTap`, `multiFingerTap` (touches), `key` (key, modifiers, appHandles), `coast` (step coasting at 1/120 s until it stops). Transitions are instant in vectors.
- **Content calls** are logged as `begin <handle moveX | object N> <standard | fine>`, `move` or `move unsnapped`, `end`, `cancel`, `tap`, `undo`, `redo`, `hover …`, `pencil action`.
- **Tolerances:** target 0.01 mm per 100 mm of distance, distance 0.1 %, angles 1e-4 rad.
- The expectations were produced by the Swift reference and checked against the analytic tests (`CameraTests`, `GestureTests`); regenerate with `VIEWPORTKIT_WRITE_VECTORS=1 swift test --filter VectorTests` and review the diff.

## Formats
Every reader turns bytes into parts (positions, optional normals and colours, triangle indices, an optional part colour) in **millimetres with Z up**. STL, OBJ, PLY and 3MF are millimetres and Z up unless the file says otherwise (3MF's `unit`); glTF is metres and Y up (x, y, z becomes x, −z, y). Options override the unit and up axis and set a triangle budget (20 million by default). Colours are linear RGBA (sRGB values in files are converted). Mirroring transforms flip the winding back so triangles stay counter-clockwise from outside.

The conformance suite is [`spec/formats/expected.json`](../spec/formats/expected.json) with the files in `spec/formats/fixtures`: each case names a file (or inline bytes), options, and the unit, triangle and part counts, part names, bounds, enclosed volume, normals and colours a reader must produce, or the error it must give (`tooLarge`, `malformed`, `empty`). The Rust crate and the Swift package both run it.

