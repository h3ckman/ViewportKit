// SPDX-License-Identifier: MPL-2.0
import SwiftUI
import ViewportKit
import ViewportKitFormats
import ViewportKitRealityKit

/// One model on a 235 mm plate: navigate, tap to select, drag to arrange, switch tools, undo,
/// and share a USDZ or a picture.
///
/// Reading runs off the main actor, and the USDZ and the picture are made only when someone
/// shares (``ModelExport``), so the main actor never waits on work that grows with the model.
struct PlateScreen: View {
    let file: ModelFile
    @State private var scene = ModelScene(stage: ViewportBounds(min: .zero, max: SIMD3(235, 235, 250)))
    @State private var camera: ViewportCamera?
    @State private var state = LoadState.loading

    enum LoadState { case loading, ready, failed(String) }

    var body: some View {
        Group {
            switch state {
            case .loading:
                ProgressView("Reading \(file.name)…")
            case .failed(let reason):
                ContentUnavailableView("Can't Open \(file.name)", systemImage: "exclamationmark.triangle",
                                       description: Text(reason))
            case .ready:
                ModelSceneView(scene: scene, camera: $camera)
                    .ignoresSafeArea(edges: .bottom)
            }
        }
        .navigationTitle(file.name)
        .toolbar { toolbar }
        .task { await load() }
    }

    @ToolbarContentBuilder
    private var toolbar: some ToolbarContent {
        ToolbarItem {
            Picker("Tool", selection: $scene.tool) {
                Label("Move", systemImage: "arrow.up.and.down.and.arrow.left.and.right").tag(ModelTool.move)
                Label("Rotate", systemImage: "rotate.right").tag(ModelTool.rotate)
                Label("Scale", systemImage: "arrow.up.left.and.arrow.down.right").tag(ModelTool.scale)
            }
            .pickerStyle(.segmented)
        }
        ToolbarItemGroup {
            Button("Undo", systemImage: "arrow.uturn.backward") { scene.undo() }
                .disabled(!scene.canUndo)
            Button("Redo", systemImage: "arrow.uturn.forward") { scene.redo() }
                .disabled(!scene.canRedo)
            ShareLink(item: scene.export(named: file.name), preview: SharePreview(file.name))
                .disabled(!isReady)
                .accessibilityIdentifier("Share")
        }
    }

    private func load() async {
        guard case .loading = state else { return }
        do {
            let url = file.url
            let mesh = try await Task.detached(priority: .userInitiated) { try ViewportMesh(contentsOf: url) }.value
            await scene.add(mesh, name: file.name)
            state = .ready
        } catch {
            state = .failed(error.localizedDescription)
        }
    }

    private var isReady: Bool {
        if case .ready = state { true } else { false }
    }
}
