// swift-tools-version: 6.1
// SPDX-License-Identifier: MPL-2.0
import Foundation
import PackageDescription

// The camera maths and gesture rules build everywhere (Linux runs their tests); the views,
// overlays and string catalog are Apple-only.
#if canImport(Darwin)
let appleResources: [Resource] = [.process("Resources")]
let appleExcludes: [String] = []
#else
let appleResources: [Resource] = []
let appleExcludes = ["Resources"]
#endif

// The RealityKit renderer and ModelViewer, on Apple platforms.
#if canImport(Darwin)
let realityKitProducts: [Product] = [.library(name: "ViewportKitRealityKit", targets: ["ViewportKitRealityKit"])]
let realityKitTargets: [Target] = [
    .target(name: "ViewportKitRealityKit", dependencies: ["ViewportKit", "ViewportKitFormats"],
            resources: [.process("Resources")]),
    .testTarget(name: "ViewportKitRealityKitTests", dependencies: ["ViewportKitRealityKit", "ViewportKit", "ViewportKitFormats"]),
]
#else
let realityKitProducts: [Product] = []
let realityKitTargets: [Target] = []
#endif

// The Rust library (rust/crates/viewportkit-ffi, VK-14): one XCFramework holding the readers
// (forge D-53), the wgpu renderer (forge D-56) and the generators with the geometry core
// (forge D-61), so an app carries one copy of Rust's std.
// Its headers declare the C modules Swift imports: viewportkit_formats_ffiFFI (the readers'
// UniFFI bindings in ViewportKitFormatsRust), viewportkit_generators_ffiFFI (the generators'
// bindings in ViewportKitGeneratorsRust) and ViewportKitRenderFFI (the renderer's C API).
// It's the local build from scripts/build-ffi.sh when it exists, else the release
// rust/ffi.lock.json names. Until the first release with that lock, the two XCFrameworks from
// before VK-14 that rust/formats.lock.json and rust/render.lock.json name stand in, so
// consumers keep building; the release that writes rust/ffi.lock.json deletes them. They have
// no generators, so ViewportKitGeometry exists only with the one library.
// With none of these, ViewportKitFormats reads with its Swift readers and there's no renderer.
struct RustLibrary {
    /// The binary targets, and the one that provides each C module.
    var binaries: [Target]
    var readers: String?
    var renderer: String?
    /// The generators and geometry core, only in the one library.
    var generators: String?
}

func rustLibrary() -> RustLibrary {
    if let ffi = rustBinary("ViewportKitFFI", lock: "ffi.lock.json") {
        return RustLibrary(binaries: [ffi], readers: "ViewportKitFFI", renderer: "ViewportKitFFI",
                           generators: "ViewportKitFFI")
    }
    let readers = rustBinary("ViewportKitFormatsFFI", lock: "formats.lock.json", local: false)
    let renderer = rustBinary("ViewportKitRenderFFI", lock: "render.lock.json", local: false)
    return RustLibrary(binaries: [readers, renderer].compactMap { $0 },
                       readers: readers.map { _ in "ViewportKitFormatsFFI" },
                       renderer: renderer.map { _ in "ViewportKitRenderFFI" }, generators: nil)
}

/// A Rust XCFramework: the local build in rust/build when it exists (and `local` allows it),
/// else the release its lock file in rust/ names, else nil.
func rustBinary(_ name: String, lock: String, local: Bool = true) -> Target? {
    #if canImport(Darwin)
    let root = Context.packageDirectory + "/rust"
    if local && FileManager.default.fileExists(atPath: root + "/build/\(name).xcframework") {
        return .binaryTarget(name: name, path: "rust/build/\(name).xcframework")
    }
    guard let data = FileManager.default.contents(atPath: root + "/" + lock),
          let file = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
          let release = file["binary"] as? [String: Any],
          let url = release["url"] as? String, let checksum = release["checksum"] as? String else { return nil }
    return .binaryTarget(name: name, url: url, checksum: checksum)
    #else
    return nil
    #endif
}

let rustFFI = rustLibrary()

// The readers' Swift bindings, when the library is there.
func rustReaders(_ ffi: RustLibrary) -> (targets: [Target], dependencies: [Target.Dependency]) {
    guard let binary = ffi.readers else { return ([], []) }
    // The one library carries the renderer too, so what it needs from the system comes along.
    let linker = ffi.renderer == binary ? rustLinker() : []
    return ([.target(name: "ViewportKitFormatsRust", dependencies: [.target(name: binary)], linkerSettings: linker)],
            ["ViewportKitFormatsRust"])
}

/// What the Rust static library needs from the system (rustc --print native-static-libs).
func rustLinker() -> [LinkerSetting] {
    #if canImport(Darwin)
    return ["Metal", "QuartzCore", "CoreGraphics", "Foundation"].map { .linkedFramework($0) }
        + [.linkedLibrary("objc"), .linkedLibrary("iconv")]
    #else
    return []
    #endif
}

let rust = rustReaders(rustFFI)

// ViewportKitRender is the renderer's Swift API for any host (the C module comes with it, for
// layers the API doesn't wrap, such as SlicerKit's G-code); ViewportKitWGPU draws a ModelScene
// with it. Every app links one copy through this package (VK-13).
func wgpuRenderer(_ ffi: RustLibrary) -> (products: [Product], targets: [Target]) {
    #if canImport(Darwin)
    guard let binary = ffi.renderer else { return ([], []) }
    return ([.library(name: "ViewportKitRender", targets: ["ViewportKitRender", binary]),
             .library(name: "ViewportKitWGPU", targets: ["ViewportKitWGPU"])],
            [.target(name: "ViewportKitRender", dependencies: [.target(name: binary)], linkerSettings: rustLinker()),
             .testTarget(name: "ViewportKitRenderTests", dependencies: ["ViewportKitRender"]),
             .target(name: "ViewportKitWGPU",
                     dependencies: ["ViewportKit", "ViewportKitFormats", "ViewportKitRealityKit", "ViewportKitRender",
                                    .target(name: binary)])])
    #else
    return ([], [])
    #endif
}

let wgpu = wgpuRenderer(rustFFI)

// ViewportKitGeometry is the generators' Swift API (parts from values, the geometry core),
// over their UniFFI bindings in ViewportKitGeneratorsRust.
func geometry(_ ffi: RustLibrary) -> (products: [Product], targets: [Target]) {
    #if canImport(Darwin)
    guard let binary = ffi.generators else { return ([], []) }
    return ([.library(name: "ViewportKitGeometry", targets: ["ViewportKitGeometry"])],
            [.target(name: "ViewportKitGeneratorsRust", dependencies: [.target(name: binary)],
                     linkerSettings: rustLinker()),
             .target(name: "ViewportKitGeometry", dependencies: ["ViewportKitFormats", "ViewportKitGeneratorsRust"]),
             .testTarget(name: "ViewportKitGeometryTests", dependencies: ["ViewportKitGeometry", "ViewportKitFormats"])])
    #else
    return ([], [])
    #endif
}

let geometryKit = geometry(rustFFI)

let package = Package(
    name: "ViewportKit",
    defaultLocalization: "en",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [
        .library(name: "ViewportKit", targets: ["ViewportKit"]),
        .library(name: "ViewportKitFormats", targets: ["ViewportKitFormats"]),
    ] + realityKitProducts + wgpu.products + geometryKit.products,
    targets: [
        .target(name: "ViewportKit", exclude: appleExcludes, resources: appleResources),
        .testTarget(name: "ViewportKitTests", dependencies: ["ViewportKit"]),
        // Readers for common 3D files into a plain mesh: the Rust readers when linked, Swift
        // readers otherwise, Model I/O for USD.
        .target(name: "ViewportKitFormats", dependencies: ["ViewportKit"] + rust.dependencies),
        .testTarget(name: "ViewportKitFormatsTests", dependencies: ["ViewportKitFormats"]),
    ] + rustFFI.binaries + rust.targets + realityKitTargets + wgpu.targets + geometryKit.targets
)
