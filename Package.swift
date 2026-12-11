// swift-tools-version: 6.1
// SPDX-License-Identifier: MPL-2.0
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

let package = Package(
    name: "ViewportKit",
    defaultLocalization: "en",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [
        .library(name: "ViewportKit", targets: ["ViewportKit"]),
        .library(name: "ViewportKitFormats", targets: ["ViewportKitFormats"]),
    ] + realityKitProducts,
    targets: [
        .target(name: "ViewportKit", exclude: appleExcludes, resources: appleResources),
        .testTarget(name: "ViewportKitTests", dependencies: ["ViewportKit"]),
        // Readers for common 3D files into a plain mesh (Foundation; Model I/O for USD).
        .target(name: "ViewportKitFormats"),
        .testTarget(name: "ViewportKitFormatsTests", dependencies: ["ViewportKitFormats"],
                    resources: [.copy("Fixtures")]),
    ] + realityKitTargets
)
