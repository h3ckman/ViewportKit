# Viewing 3D models on iPhone and iPad

Open a 3D model, navigate it the way every ViewportKit view does, arrange its parts on a plate,
and share a snapshot or a USDZ for AR Quick Look.

## Overview

The sample lists two bundled models (a 3MF with components and a colour, and a glTF binary) and
any file you open from the Files app: STL, OBJ, PLY, 3MF, glTF or GLB, and USD or USDZ. Choosing
one reads it off the main thread with `ViewportMesh(contentsOf:)` and places it on a 235 mm
plate in a `ModelSceneView`.

It's a universal app built on a `NavigationSplitView`: on iPad the models sit in a sidebar next
to the plate; on iPhone the split view collapses into a stack.

## Configure the sample code project

Open `ViewingModels.xcodeproj` in Xcode 27 or later. The project depends on ViewportKit through
the repository's root package (`../..`), so it builds the code in your checkout, and uses three
products: ViewportKit (camera and gestures), ViewportKitFormats (the readers), and
ViewportKitRealityKit (the scene and its view). It needs iOS 18 for `RealityView`.

To run on a device, create `Configuration/Team.local.xcconfig` (Git ignores it) with your team,
for example `DEVELOPMENT_TEAM = ABCDE12345`. The simulator needs nothing.

## Navigate

`ModelSceneView` puts ViewportKit's gesture layer over a `RealityView`. Drag to orbit around the
point under your finger, pinch and drag with two fingers to zoom and pan, double-tap a part to
fit it or empty space to go home; with a pointer, drag with the right button to pan and scroll
to zoom toward the pointer. `ViewportCommands` adds a View menu with zoom, reset, and the
standard views.

## Arrange

Tap a part to select it, then drag it across the plate, or use the handles of the tool chosen in
the toolbar: arrows to move along X or Y, a ring to turn, a knob to scale. Drags snap to 1 mm,
15°, and 5 % steps (finer with Apple Pencil; hold ⇧ to turn snapping off), and Undo and Redo in
the toolbar step through them.

## Share

The Share menu offers a 1024-point snapshot (`ModelScene.snapshot(width:height:)`, drawn on the
CPU, so it also works in a Quick Look extension) and a USDZ (`ModelScene.writeUSDZ(to:)`) in
metres with Y up, which AR Quick Look shows at its real size.
