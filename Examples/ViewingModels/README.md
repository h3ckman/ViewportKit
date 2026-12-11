# Viewing 3D models on iPhone and iPad

Open a 3D model, navigate it the way every ViewportKit view does, arrange its parts on a plate,
and share it as a USDZ for AR Quick Look or as a picture.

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

The Share button shares `scene.export(named:)`, a `ModelExport`: a copy of the objects as placed
that becomes a USDZ in metres with Y up, which AR Quick Look shows at its real size, or a
1024-pixel PNG drawn on the CPU. Both are made off the main actor, only when someone shares:
their cost grows with the model, and on the main actor they would freeze the screen.

## Measure

The stopwatch in the toolbar opens a benchmark. It times every bundled model, and any file in
the app's Documents/Benchmark folder (copy big ones there with Files or Finder), from the start
of reading to the first frame: reading (off the main actor), `await scene.add` (its points
moved off the main actor), building RealityKit's meshes, and the first frame, plus the longest
the main actor was busy. RealityKit's first scene in the app is timed on its own row; it costs
about a second whatever is shown. Results are kept in Documents as JSON.

## Test

`ViewingModelsUITests` opens every bundled model and checks that its 3D view appears, and the app
answers, within a few seconds, and runs the benchmark to check that each bundled model is on
screen within a second. CI runs them on an iPhone and an iPad simulator.
