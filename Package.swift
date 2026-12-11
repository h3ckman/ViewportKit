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
    #if canImport(Darwin)
    let root = Context.packageDirectory + "/rust"
    let binary: Target
    if FileManager.default.fileExists(atPath: root + "/build/ViewportKitFormatsFFI.xcframework") {
        binary = .binaryTarget(name: "ViewportKitFormatsFFI", path: "rust/build/ViewportKitFormatsFFI.xcframework")
    } else if let data = FileManager.default.contents(atPath: root + "/formats.lock.json"),
              let lock = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let release = lock["binary"] as? [String: Any],
              let url = release["url"] as? String, let checksum = release["checksum"] as? String {
        binary = .binaryTarget(name: "ViewportKitFormatsFFI", url: url, checksum: checksum)
    } else {
        return ([], [])
    }
    return ([binary, .target(name: "ViewportKitFormatsRust", dependencies: ["ViewportKitFormatsFFI"])],
            ["ViewportKitFormatsRust"])
    #else
    return ([], [])
    #endif
}

let rust = rustReaders()

// The wgpu renderer (rust/crates/viewportkit-render): ViewportKitWGPU draws a ModelScene with it
// when scripts/build-render.sh has built the XCFramework, and is empty otherwise.
func wgpuRenderer() -> (products: [Product], targets: [Target]) {
    #if canImport(Darwin)
    let built = FileManager.default.fileExists(atPath: Context.packageDirectory + "/rust/build/ViewportKitRenderFFI.xcframework")
    let binary: [Target] = built ? [.binaryTarget(name: "ViewportKitRenderFFI", path: "rust/build/ViewportKitRenderFFI.xcframework")] : []
    let ffi: [Target.Dependency] = built ? ["ViewportKitRenderFFI"] : []
    return ([.library(name: "ViewportKitWGPU", targets: ["ViewportKitWGPU"])],
            binary + [.target(name: "ViewportKitWGPU",
                              dependencies: ["ViewportKit", "ViewportKitFormats", "ViewportKitRealityKit"] + ffi,
                              linkerSettings: [.linkedFramework("Metal"), .linkedFramework("QuartzCore")])])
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
