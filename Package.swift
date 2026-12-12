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

// The Rust readers (rust/, forge D-53) as an XCFramework: the local build from
// scripts/build-formats.sh when it exists, else the release rust/formats.lock.json names.
// Without either, ViewportKitFormats reads with its Swift readers.
func rustReaders() -> (targets: [Target], dependencies: [Target.Dependency]) {
    guard let binary = rustBinary("ViewportKitFormatsFFI", lock: "formats.lock.json") else { return ([], []) }
    return ([binary, .target(name: "ViewportKitFormatsRust", dependencies: ["ViewportKitFormatsFFI"])],
            ["ViewportKitFormatsRust"])
}

let rust = rustReaders()

/// A Rust XCFramework: the local build in rust/build when it exists, else the release its lock
/// file in rust/ names, else nil.
func rustBinary(_ name: String, lock: String) -> Target? {
    #if canImport(Darwin)
    let root = Context.packageDirectory + "/rust"
    if FileManager.default.fileExists(atPath: root + "/build/\(name).xcframework") {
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

// The wgpu renderer (rust/crates/viewportkit-render, forge D-56), from the local build or the
// release rust/render.lock.json names. ViewportKitRender is its Swift API for any host (the
// C module comes with it, for layers the API doesn't wrap, such as SlicerKit's G-code);
// ViewportKitWGPU draws a ModelScene with it. Every app links one copy through this package.
func wgpuRenderer() -> (products: [Product], targets: [Target]) {
    #if canImport(Darwin)
    guard let binary = rustBinary("ViewportKitRenderFFI", lock: "render.lock.json") else { return ([], []) }
    // What the Rust static library needs from the system (rustc --print native-static-libs).
    let linker: [LinkerSetting] = ["Metal", "QuartzCore", "CoreGraphics", "Foundation"].map { .linkedFramework($0) }
        + [.linkedLibrary("objc"), .linkedLibrary("iconv")]
    return ([.library(name: "ViewportKitRender", targets: ["ViewportKitRender", "ViewportKitRenderFFI"]),
             .library(name: "ViewportKitWGPU", targets: ["ViewportKitWGPU"])],
            [binary,
             .target(name: "ViewportKitRender", dependencies: ["ViewportKitRenderFFI"], linkerSettings: linker),
             .testTarget(name: "ViewportKitRenderTests", dependencies: ["ViewportKitRender"]),
             .target(name: "ViewportKitWGPU",
                     dependencies: ["ViewportKit", "ViewportKitFormats", "ViewportKitRealityKit", "ViewportKitRender",
                                    "ViewportKitRenderFFI"])])
    #else
    return ([], [])
    #endif
}

let wgpu = wgpuRenderer()

let package = Package(
    name: "ViewportKit",
    defaultLocalization: "en",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [
        .library(name: "ViewportKit", targets: ["ViewportKit"]),
        .library(name: "ViewportKitFormats", targets: ["ViewportKitFormats"]),
    ] + realityKitProducts + wgpu.products,
    targets: [
        .target(name: "ViewportKit", exclude: appleExcludes, resources: appleResources),
        .testTarget(name: "ViewportKitTests", dependencies: ["ViewportKit"]),
        // Readers for common 3D files into a plain mesh: the Rust readers when linked, Swift
        // readers otherwise, Model I/O for USD.
        .target(name: "ViewportKitFormats", dependencies: ["ViewportKit"] + rust.dependencies),
        .testTarget(name: "ViewportKitFormatsTests", dependencies: ["ViewportKitFormats"]),
    ] + rust.targets + realityKitTargets + wgpu.targets
)
