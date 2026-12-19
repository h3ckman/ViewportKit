// SPDX-License-Identifier: MPL-2.0
import Foundation
import ViewportKitFormats
import ViewportKitGeneratorsRust

/// The generators in ViewportKit's geometry core: parametric parts made from a JSON object of
/// values (forge `spec/generator.schema.json`).
///
/// ```swift
/// for manifest in Generators.all { print(manifest.title) }
/// let findings = Generators.check("spacer", values: ["height": 10])
/// let result = try await Generators.build("spacer", values: ["height": 10],
///                                         context: GeneratorContext(printer: printer))
/// scene.add(result.mesh)
/// ```
///
/// Builds run on Dispatch threads of their own, off the main actor and off Swift
/// concurrency's shared threads, and stop early when their task is cancelled, so an editor can
/// cancel a stale build when a value changes.
public enum Generators {
    /// The core's version, which a manifest's ``GeneratorManifest/core`` is compared with.
    public static let coreVersion: String = ViewportKitGeneratorsRust.coreVersion()

    /// Every generator the core ships, in the core's order.
    public static let all: [GeneratorManifest] = manifests(fromJSON: ViewportKitGeneratorsRust.manifests())

    /// The manifest of the generator with this id, when the core ships it.
    public static func manifest(_ id: String) -> GeneratorManifest? {
        all.first { $0.id == id }
    }

    /// The problems with these values: their own errors (unknown, missing, mistyped or out of
    /// range), or else the generator's checks across settings. Fast enough to run on every
    /// change in a form.
    ///
    /// - Parameters:
    ///   - id: The generator's id.
    ///   - values: Setting id to value; a setting left out takes its default.
    ///   - context: The printer and preferences, which fill settings that default from them.
    /// - Returns: Errors and warnings; empty when the values are fine. An unknown id is one
    ///   `generator.unknown` error.
    public static func check(_ id: String, values: GeneratorValues = [:],
                             context: GeneratorContext = GeneratorContext()) -> [GeneratorFinding] {
        let json = ViewportKitGeneratorsRust.check(id: id, valuesJson: GeneratorValue.object(values).jsonString,
                                                   contextJson: context.json.jsonString)
        do {
            return try JSONDecoder().decode([GeneratorFinding].self, from: Data(json.utf8))
        } catch {
            return [GeneratorFinding(severity: .error, key: "generator.panicked",
                                     arguments: ["reason": .string("\(error)")])]
        }
    }

    /// Checks the values and builds the parts on a thread of its own: a Dispatch thread, never
    /// the main actor and never one of the threads Swift concurrency shares, so builds that take
    /// seconds can run side by side without starving other tasks.
    ///
    /// Cancelling the calling task stops the build at its next step and throws
    /// `CancellationError`; a task cancelled before the call throws it without building.
    ///
    /// - Parameters:
    ///   - id: The generator's id.
    ///   - values: Setting id to value; a setting left out takes its default.
    ///   - context: The printer and preferences, which fill settings that default from them.
    /// - Returns: The parts, with warnings such as `parts.larger_than_bed`.
    /// - Throws: `CancellationError`, or a ``GeneratorError``: ``GeneratorError/invalid(_:)``
    ///   with the findings when the values can't build.
    public static func build(_ id: String, values: GeneratorValues = [:],
                             context: GeneratorContext = GeneratorContext()) async throws -> GeneratorResult {
        let valuesJSON = GeneratorValue.object(values).jsonString
        let contextJSON = context.json.jsonString
        let handle = CancelHandle()
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { continuation in
                buildQueue.async {
                    continuation.resume(with: Result {
                        try run(id, valuesJSON: valuesJSON, contextJSON: contextJSON, cancel: handle)
                    })
                }
            }
        } onCancel: {
            handle.cancel()
        }
    }

    /// Where builds run: a concurrent queue of Dispatch's own threads, so a long build never
    /// holds one of the threads Swift concurrency shares between tasks.
    private static let buildQueue = DispatchQueue(label: "ViewportKitGeometry.build", qos: .userInitiated,
                                                  attributes: .concurrent)

    private static func run(_ id: String, valuesJSON: String, contextJSON: String,
                            cancel: CancelHandle) throws -> GeneratorResult {
        let built: BuiltParts
        do {
            built = try ViewportKitGeneratorsRust.build(id: id, valuesJson: valuesJSON, contextJson: contextJSON,
                                                        cancel: cancel)
        } catch let error as GeneratorsError {
            throw translate(error)
        }
        let decoder = JSONDecoder()
        let findings = (try? decoder.decode([GeneratorFinding].self, from: Data(built.findingsJson.utf8))) ?? []
        let values = (try? decoder.decode(GeneratorValues.self, from: Data(built.valuesJson.utf8))) ?? [:]
        return GeneratorResult(parts: built.parts.map(part), findings: findings, values: values)
    }

    private static func translate(_ error: GeneratorsError) -> any Error {
        let decoder = JSONDecoder()
        switch error {
        case .Cancelled:
            return CancellationError()
        case .Invalid(let json):
            return GeneratorError.invalid((try? decoder.decode([GeneratorFinding].self, from: Data(json.utf8))) ?? [])
        case .UnknownGenerator(let id):
            return GeneratorError.unknownGenerator(id)
        case .Failed(let json):
            let finding = (try? decoder.decode(GeneratorFinding.self, from: Data(json.utf8)))
                ?? GeneratorFinding(severity: .error, key: "geometry.failed")
            return GeneratorError.failed(finding)
        case .BadJson(let what, let reason):
            return GeneratorError.notJSON(what: what, reason: reason)
        case .Panicked(let reason):
            return GeneratorError.panicked(reason)
        }
    }

    private static func part(_ part: BuiltPart) -> GeneratorPart {
        let flat = part.positions
        let positions = stride(from: 0, to: flat.count - 2, by: 3).map { SIMD3(flat[$0], flat[$0 + 1], flat[$0 + 2]) }
        let mesh = ViewportMesh(parts: [ViewportMesh.Part(name: part.id, positions: positions, indices: part.indices)],
                                format: .threeMF)
        let s = part.stats
        let bounds = s.bounds.flatMap { b -> GeneratorStats.Bounds? in
            guard b.min.count == 3, b.max.count == 3 else { return nil }
            return GeneratorStats.Bounds(min: SIMD3(b.min[0], b.min[1], b.min[2]), max: SIMD3(b.max[0], b.max[1], b.max[2]))
        }
        let stats = GeneratorStats(volume: s.volume, area: s.area, bounds: bounds, pieceCount: Int(clamping: s.pieces),
                                   triangleCount: Int(clamping: s.triangles), isWatertight: s.watertight)
        return GeneratorPart(id: part.id, mesh: mesh, stats: stats)
    }

    static func manifests(fromJSON json: String) -> [GeneratorManifest] {
        guard let list = try? JSONSerialization.jsonObject(with: Data(json.utf8)) as? [Any] else { return [] }
        return list.compactMap { element in
            guard let data = try? JSONSerialization.data(withJSONObject: element, options: [.sortedKeys]) else {
                return nil
            }
            return try? GeneratorManifest(json: data)
        }
    }
}
