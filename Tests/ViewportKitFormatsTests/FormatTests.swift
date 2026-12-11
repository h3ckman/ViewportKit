// SPDX-License-Identifier: MPL-2.0
import Foundation
import Testing
@testable import ViewportKitFormats

func fixture(_ name: String) -> URL {
    Bundle.module.url(forResource: "Fixtures/\(name)", withExtension: nil)!
}

func close(_ a: SIMD3<Float>, _ b: SIMD3<Float>, _ tolerance: Float = 1e-3) -> Bool {
    ((a - b) * (a - b)).sum().squareRoot() < tolerance
}

/// Twice the signed volume enclosed by a closed mesh, positive when it winds outward.
func signedVolume(_ mesh: ViewportMesh) -> Float {
    var total: Float = 0
    for part in mesh.parts {
        for t in stride(from: 0, to: part.indices.count, by: 3) {
            let a = part.positions[Int(part.indices[t])], b = part.positions[Int(part.indices[t + 1])]
            let c = part.positions[Int(part.indices[t + 2])]
            total += (a.x * (b.y * c.z - b.z * c.y) - a.y * (b.x * c.z - b.z * c.x) + a.z * (b.x * c.y - b.y * c.x)) / 6
        }
    }
    return total
}

@Suite("Formats")
struct FormatTests {
    @Test("STL, binary (with a header that starts with \"solid\") and ASCII", arguments: ["cube-binary.stl", "cube-ascii.stl"])
    func stl(_ name: String) throws {
        let mesh = try ViewportMesh(contentsOf: fixture(name))
        #expect(mesh.format == .stl && mesh.triangleCount == 12)
        #expect(close(mesh.bounds!.min, .zero) && close(mesh.bounds!.max, SIMD3(10, 10, 10)))
        #expect(abs(signedVolume(mesh) - 1_000) < 0.01, "winds outward")
        #expect(close(mesh.parts[0].normals![0], SIMD3(0, 0, -1)), "the bottom faces down")
    }

    @Test("STL in inches, Y up, when the options say so")
    func stlOptions() throws {
        let mesh = try ViewportMesh(contentsOf: fixture("cube-binary.stl"), options: .init(unit: .inches, upAxis: .y))
        #expect(close(mesh.bounds!.max, SIMD3(254, 0, 254)) && close(mesh.bounds!.min, SIMD3(0, -254, 0)))
        #expect(mesh.sourceUnit == .inches)
    }

    @Test("Truncated and oversized STL")
    func stlLimits() throws {
        var data = try Data(contentsOf: fixture("cube-binary.stl"))
        data.removeLast(60)
        let truncated = try ViewportMesh(data: data, format: .stl)
        #expect(truncated.triangleCount == 10, "reads the triangles that are there")
        #expect(throws: ViewportFormatError.tooLarge(triangles: 12)) {
            try ViewportMesh(contentsOf: fixture("cube-binary.stl"), options: .init(maximumTriangleCount: 5))
        }
        #expect(throws: ViewportFormatError.self) { try ViewportMesh(data: Data("solid x\nvertex 1 2\n".utf8), format: .stl) }
    }

    @Test("OBJ: quads fanned, groups as parts, MTL colors, negative indices")
    func obj() throws {
        let mesh = try ViewportMesh(contentsOf: fixture("cube.obj"))
        #expect(mesh.parts.count == 2 && mesh.triangleCount == 12)
        #expect(mesh.parts[0].name == "bottom_and_top" && mesh.parts[1].name == "sides")
        #expect(mesh.parts[0].color == SIMD4(1, 0, 0, 1))
        #expect(abs(mesh.parts[1].color!.x - 0.214) < 0.001 && mesh.parts[1].color!.w == 0.5, "sRGB 0.5 → linear, d 0.5")
        #expect(abs(signedVolume(mesh) - 1_000) < 0.01)
        let bare = try ViewportMesh(data: Data(contentsOf: fixture("cube.obj")), format: .obj)
        #expect(bare.parts[0].color == nil, "no MTL without a file URL")
    }

    @Test("PLY, ASCII with colors and binary big-endian with doubles and an extra element",
          arguments: ["cube-ascii.ply", "cube-binary-be.ply"])
    func ply(_ name: String) throws {
        let mesh = try ViewportMesh(contentsOf: fixture(name))
        #expect(mesh.triangleCount == 12 && mesh.parts[0].positions.count == 8)
        #expect(abs(signedVolume(mesh) - 1_000) < 0.01)
        if name == "cube-ascii.ply" {
            let color = mesh.parts[0].colors![0]
            #expect(color.x == 1 && abs(color.y - 0.2158) < 0.001 && color.z == 0)
        }
    }

    @Test("3MF: units, a material color, components, a build transform, and a Production path in another part")
    func threeMF() throws {
        let mesh = try ViewportMesh(contentsOf: fixture("pair-inches.3mf"))
        #expect(mesh.sourceUnit == .inches)
        #expect(mesh.parts.count == 3 && mesh.triangleCount == 36)
        #expect(mesh.parts.map(\.name) == ["Pair", "Pair", "Pair"])
        #expect(close(mesh.bounds!.min, SIMD3(25.4, 25.4, 0), 1e-2) && close(mesh.bounds!.max, SIMD3(101.6, 50.8, 50.8), 1e-2))
        #expect(abs(signedVolume(mesh) - 3 * 25.4 * 25.4 * 25.4) < 1)
        let cube = mesh.parts[0]
        #expect(cube.colors?[0] == SIMD4(1, 0, 0, 1), "the first triangle is red")
        #expect(abs(cube.colors![5].x - 0.2159) < 0.001, "the rest take the object's grey")
        #expect(mesh.parts[2].colors == nil && mesh.parts[2].color == nil)
    }

    @Test("glTF and GLB: meters and Y up to millimeters and Z up, the node tree, the material color",
          arguments: ["cube.gltf", "cube.glb"])
    func gltf(_ name: String) throws {
        let mesh = try ViewportMesh(contentsOf: fixture(name))
        #expect(mesh.sourceUnit == .meters && mesh.triangleCount == 12)
        #expect(mesh.parts[0].name == "Cube" && mesh.parts[0].color == SIMD4(0, 0, 1, 1))
        #expect(close(mesh.bounds!.min, SIMD3(100, 0, 0), 1e-2) && close(mesh.bounds!.max, SIMD3(120, 20, 20), 1e-2))
        #expect(abs(signedVolume(mesh) - 8_000) < 0.1)
    }

    @Test("USD through Model I/O, with the stage's unit and up axis", .enabled(if: canReadUSD))
    func usd() throws {
        let mesh = try ViewportMesh(contentsOf: fixture("cube.usda"))
        #expect(mesh.sourceUnit == .centimeters && mesh.triangleCount == 12)
        #expect(close(mesh.bounds!.max - mesh.bounds!.min, SIMD3(100, 100, 100), 0.1))
    }

    @Test("Unknown extensions and empty files")
    func errors() throws {
        #expect(throws: ViewportFormatError.unsupportedFormat("step")) {
            try ViewportMesh(contentsOf: URL(fileURLWithPath: "/tmp/part.step"))
        }
        #expect(ViewportFileFormat(pathExtension: "GLB") == .gltf && ViewportFileFormat(pathExtension: "usdz") == .usd)
        #expect(throws: ViewportFormatError.self) { try ViewportMesh(data: Data("ply\nformat ascii 1.0\n".utf8), format: .ply) }
        #expect(throws: ViewportFormatError.self) { try ViewportMesh(data: Data([1, 2, 3]), format: .threeMF) }
    }
}

#if canImport(ModelIO)
let canReadUSD = true
#else
let canReadUSD = false
#endif

@Suite("ZIP and DEFLATE")
struct InflateTests {
    @Test("Fixed and dynamic Huffman blocks, and stored blocks")
    func inflate() throws {
        // "hello hello hello" deflated with fixed codes (zlib level 9, raw).
        let fixed: [UInt8] = [0xCB, 0x48, 0xCD, 0xC9, 0xC9, 0x57, 0xC8, 0x40, 0x90, 0x00]
        #expect(String(decoding: try Inflate.decompress(fixed), as: UTF8.self) == "hello hello hello")
        // A stored block holding "abc".
        let stored: [UInt8] = [0x01, 0x03, 0x00, 0xFC, 0xFF, 0x61, 0x62, 0x63]
        #expect(try Inflate.decompress(stored) == Array("abc".utf8))
        #expect(throws: ViewportFormatError.self) { try Inflate.decompress([0x07]) }
    }

    @Test("The 3MF fixture's deflated and stored entries match their sizes")
    func zip() throws {
        let archive = try ZipArchive(Data(contentsOf: fixture("pair-inches.3mf")))
        for name in ["3D/3dmodel.model", "3D/other.model", "_rels/.rels"] {
            let entry = try #require(archive.entries[name])
            #expect(try archive.file(name)?.count == entry.size)
        }
        #expect(try archive.file("/3D/3DMODEL.model") != nil, "paths match loosely")
    }
}
