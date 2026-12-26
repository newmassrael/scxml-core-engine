// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Foundation
import PackagePlugin

/// The build tool plugin that writes the generated machines of the Swift test package
/// (docs/adr/0097, the amendment of 2026-12-16).
///
/// Each target that compiles a declared tree (`tools/codegen/trees/<tree>.toml`) applies this
/// plugin, and its one command is a prebuild command: `sce-codegen materialize <tree>` into the
/// plugin's work directory. SwiftPM runs a prebuild command at the start of every build of the
/// package and compiles the files the command leaves in its output directory, so no build of the
/// package compiles machines its generator did not write for this checkout, and none has to be
/// told to write them first. A prebuild command and not a build command, because a build command
/// declares its outputs before it runs, and a tree's files are known only by expanding it: its
/// sweeps over the fixtures, the standard library and the conformance catalog, less the documents
/// the generator refuses by name. An action whose inputs did not move is answered by the action
/// cache, without running the generator.
///
/// The tree is written whole, at the paths its files have under the checkout, and the target
/// compiles the files of its own root: `<package>/Generated/<the target's directory in the
/// package>`, a directory no target compiles, which `a_regeneration_removes_what_it_no_longer_writes`
/// holds every manifest the table below names to.
@main
struct MaterializeTree: BuildToolPlugin {
    /// The tree each target that applies the plugin compiles, by the target's name.
    static let trees: [String: String] = [
        "StaticMachines": "swift-statecharts",
        "StaticDatamodelMachines": "swift-static-datamodel",
        "StaticDatamodelTests": "swift-static-datamodel",
        "EcmaScriptMachines": "swift-ecmascript",
        "IntegrationMachines": "swift-integration",
    ]

    /// Where the trees are declared, relative to the checkout: the directory that marks the
    /// checkout, as it marks it for `sce-codegen materialize`.
    static let manifests = "tools/codegen/trees"

    /// The directory of the package that holds the roots of its trees.
    static let generated = "Generated"

    func createBuildCommands(context: PluginContext, target: Target) async throws -> [Command] {
        guard let tree = Self.trees[target.name] else {
            throw MaterializeTreeError.noTree(target: target.name)
        }
        let package = context.package.directoryURL
        let checkout = try Self.checkout(above: package)
        let packagePath = try Self.relative(package, to: checkout)
        let targetPath = try Self.relative(target.directoryURL, to: package)
        let root = [packagePath, Self.generated, targetPath].joined(separator: "/")
        let generator = try Self.generator(in: checkout)
        let into = context.pluginWorkDirectoryURL.appendingPathComponent("tree")
        return [
            .prebuildCommand(
                displayName: "Materialize \(tree) for \(target.name)",
                executable: generator,
                arguments: [
                    "--workspace-root", checkout.path,
                    "materialize", tree,
                    "--into", into.path,
                    "--replace",
                ] + Self.jobs(),
                environment: Self.environment(workDirectory: context.pluginWorkDirectoryURL),
                outputFilesDirectory: into.appendingPathComponent(root)
            )
        ]
    }

    /// The nearest directory at or above `directory` that declares the trees.
    static func checkout(above directory: URL) throws -> URL {
        var candidate = directory.standardizedFileURL
        while !FileManager.default.fileExists(atPath: candidate.appendingPathComponent(manifests).path) {
            guard candidate.pathComponents.count > 1 else {
                throw MaterializeTreeError.noCheckout(above: directory.path)
            }
            candidate.deleteLastPathComponent()
        }
        return candidate
    }

    /// `url`'s path below `base`, which holds it.
    static func relative(_ url: URL, to base: URL) throws -> String {
        let path = url.standardizedFileURL.path
        let prefix = base.standardizedFileURL.path + "/"
        guard path.hasPrefix(prefix) else {
            throw MaterializeTreeError.outside(path: path, base: base.path)
        }
        return String(path.dropFirst(prefix.count))
    }

    /// The generator the trees are written with: the one `SCE_CODEGEN` names, which the lanes set
    /// to what `scripts/lib/sce_codegen.sh` resolves for the checkout, else the one a
    /// `cargo build --bin sce-codegen --features cli -p sce-build` of the checkout writes. A
    /// generator built from other sources than the checkout's is refused by `materialize` itself,
    /// so a stale one stops the build rather than writing a tree of another commit.
    static func generator(in checkout: URL) throws -> URL {
        if let named = ProcessInfo.processInfo.environment["SCE_CODEGEN"], !named.isEmpty {
            return URL(fileURLWithPath: named)
        }
        let built = checkout.appendingPathComponent("target/debug/sce-codegen")
        guard FileManager.default.isExecutableFile(atPath: built.path) else {
            throw MaterializeTreeError.noGenerator(looked: built.path)
        }
        return built
    }

    /// How many generations of a tree the command runs at once: `SCE_BUILD_JOBS`, which the lanes
    /// set to what the machine has room for (`scripts/lib/sce_build_jobs.sh`), else the generator's
    /// own count, one after another.
    static func jobs() -> [String] {
        guard let named = ProcessInfo.processInfo.environment["SCE_BUILD_JOBS"], !named.isEmpty else {
            return []
        }
        return ["--jobs", named]
    }

    /// The environment of the command: what the generator reads of the build's own, the action
    /// cache among it. On macOS SwiftPM runs the command in a sandbox that writes the plugin's work
    /// directory alone, so the cache is a directory of it there; elsewhere it is the machine's
    /// (`SCE_ACTION_CACHE`, else `XDG_CACHE_HOME`, else `HOME`), which the lanes and
    /// `scripts/materialize.sh` fill too.
    static func environment(workDirectory: URL) -> [String: String] {
        let inherited = ProcessInfo.processInfo.environment
        var environment: [String: String] = [:]
        for name in ["PATH", "HOME", "TMPDIR", "XDG_CACHE_HOME", "SCE_ACTION_CACHE"] {
            if let value = inherited[name] {
                environment[name] = value
            }
        }
        #if os(macOS)
        environment["SCE_ACTION_CACHE"] = workDirectory.appendingPathComponent("actions").path
        #endif
        return environment
    }
}

/// Why the plugin wrote no command for a target.
enum MaterializeTreeError: Error, CustomStringConvertible {
    case noTree(target: String)
    case noCheckout(above: String)
    case outside(path: String, base: String)
    case noGenerator(looked: String)

    var description: String {
        switch self {
        case .noTree(let target):
            return "the target \(target) applies MaterializeTree, and the plugin names no tree for it"
        case .noCheckout(let above):
            return "no directory above \(above) holds \(MaterializeTree.manifests), so no tree is declared"
        case .outside(let path, let base):
            return "\(path) does not lie under \(base)"
        case .noGenerator(let looked):
            return "no sce-codegen to write the machines with: SCE_CODEGEN names none and \(looked) "
                + "does not exist; build it with `cargo build --bin sce-codegen --features cli -p sce-build`"
        }
    }
}
