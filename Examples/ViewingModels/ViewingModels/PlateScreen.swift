// SPDX-License-Identifier: MPL-2.0
import SwiftUI
import ViewportKit
import ViewportKitFormats
import ViewportKitRealityKit

/// One model on a 235 mm plate: navigate, tap to select, drag to arrange, switch tools, undo,
/// and share a snapshot or a USDZ.
struct PlateScreen: View {
    let file: ModelFile
    @State private var scene = ModelScene(stage: ViewportBounds(min: .zero, max: SIMD3(235, 235, 250)))
    @State private var camera: ViewportCamera?
    @State private var state = LoadState.loading
    @State private var exported: URL?
    @State private var snapshot: Image?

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
            Menu("Share", systemImage: "square.and.arrow.up") {
                if let exported {
                    ShareLink("USDZ for AR", item: exported)
                }
                if let snapshot {
                    ShareLink("Snapshot", item: snapshot, preview: SharePreview(file.name, image: snapshot))
                }
            }
            .onAppear(perform: prepareSharing)
        }
    }

    private func load() async {
        guard case .loading = state else { return }
        do {
            let url = file.url
            let mesh = try await Task.detached(priority: .userInitiated) { try ViewportMesh(contentsOf: url) }.value
            scene.add(mesh, name: file.name)
            state = .ready
            prepareSharing()
        } catch {
            state = .failed(error.localizedDescription)
        }
    }

    /// A USDZ in the temporary folder and a 1024-point snapshot, made when the Share menu shows.
    private func prepareSharing() {
        guard case .ready = state else { return }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("\(file.name).usdz")
        if (try? scene.writeUSDZ(to: url)) != nil { exported = url }
        if let image = scene.snapshot(width: 1024, height: 1024).cgImage {
            snapshot = Image(decorative: image, scale: 1)
        }
    }
}
