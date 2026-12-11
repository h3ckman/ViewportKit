# ``ViewportKitRealityKit``

Show and arrange meshes with RealityKit, navigated the ViewportKit way.

## Overview

``ModelViewer`` opens a file and shows it with full navigation in one line:

```swift
ModelViewer(url: fileURL)
```

For editing, keep a ``ModelScene`` and show it in a ``ModelSceneView``: objects can be selected
with a tap, dragged across the plate, moved along X or Y, turned, and scaled with handles sized
in points, with snapping (finer with Apple Pencil, off while ⇧ is held) and undo.

```swift
@State private var scene = ModelScene(stage: buildVolume)
@State private var camera: ViewportCamera?

ModelSceneView(scene: scene, camera: $camera)
    .task { scene.add(try! ViewportMesh(contentsOf: url), name: "Part") }
```

The scene is millimeters with Z up; its RealityKit root turns that into RealityKit's meters with
Y up, and its camera follows ViewportKit's `ViewportCamera`.

## Topics

### Viewing

- ``ModelViewer``
- ``ModelSceneView``

### Editing

- ``ModelScene``
- ``ModelObject``
- ``ModelTransform``
- ``ModelTool``
- ``ModelHandle``
- ``ModelSnapping``

### Sharing

- ``ModelExport``
