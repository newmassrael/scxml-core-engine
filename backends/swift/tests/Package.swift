// swift-tools-version:6.1
// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Foundation
import PackageDescription

// Two sets of machines are written, and not committed, by the lane that judges them: the W3C suite
// by `sce-codegen generate-w3c -l swift` (`scripts/regen_swift_w3c.sh`) and the ECMA-262 artifact
// by `scripts/regen_swift_ecma262_lowered.sh`. A checkout that has not written one has no sources
// for its machines target, and SwiftPM refuses a target with none. So each pair of targets exists
// where its machines do: `scripts/test_swift_backend.sh w3c` and `... ecma262-lowered` write them
// first, and the lane that judges the packages does not need to.
func machinesWritten(_ directory: String) -> Bool {
    FileManager.default.fileExists(
        atPath: URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .appendingPathComponent("Sources/\(directory)").path)
}

let ecma262LoweredTargets: [Target] =
    machinesWritten("Ecma262LoweredMachines")
    ? [
        .target(
            name: "Ecma262LoweredMachines",
            dependencies: [
                .product(name: "SceRuntime", package: "runtime"),
                .product(name: "SceLua", package: "runtime"),
            ]
        ),
        .testTarget(
            name: "Ecma262LoweredTests",
            dependencies: [
                "Ecma262LoweredMachines",
                .product(name: "SceRuntime", package: "runtime"),
                .product(name: "SceLua", package: "runtime"),
            ]
        ),
    ] : []

let w3cTargets: [Target] =
    machinesWritten("W3cMachines")
    ? [
        .target(
            name: "W3cMachines",
            dependencies: [
                .product(name: "SceRuntime", package: "runtime"),
                .product(name: "SceLua", package: "runtime"),
            ]
        ),
        .testTarget(
            name: "W3cMachinesTests",
            dependencies: [
                "W3cMachines",
                .product(name: "SceRuntime", package: "runtime"),
            ]
        ),
    ] : []

// The machines `sce-codegen generate -l swift` writes, compiled against the Swift
// runtime, and the tests that drive each through its `Engine`. `StaticMachines` and
// `StaticDatamodelMachines` compile only generated files
// (the trees `tools/codegen/trees/swift-statecharts.toml` and `swift-static-datamodel.toml` declare);
// what drives them is written by hand beside them. The second is the machines of
// `datamodel="sce-static"` (docs/SCE_ACCEPTED_SUBSET.md §2.15), which the shared
// replay scenarios drive. `EcmaScriptMachines` (`tools/codegen/trees/swift-ecmascript.toml`) holds the
// machines of `datamodel="ecmascript"`, whose expressions are lowered to Lua and run by the
// `SceLua` engine; it is a target of its own so that a machine that needs no engine does not
// link Lua. `W3cMachines` and its tests are written, and not committed, by
// `scripts/regen_swift_w3c.sh` from the W3C documents the backend lowers, as Go's W3C suite is.
//
// The declared trees are not committed either: they are build outputs (docs/adr/0097, the
// amendment of 2026-12-16). Each target that compiles one applies the build tool plugin
// `MaterializeTree`, whose prebuild command writes the tree with `sce-codegen materialize` into the
// plugin's work directory at the start of every build, and SwiftPM compiles the files of the
// target's root there. A target holds one hand-written file that says so, since SwiftPM refuses
// a target with no sources of its own.
let materialized: [Target.PluginUsage] = [.plugin(name: "MaterializeTree")]

let package = Package(
    name: "SceSwiftTests",
    platforms: [.macOS(.v15), .iOS(.v18)],
    // The runtime with its trace port (the `TracePort` trait, docs/adr/0115, D4 and D8), for the
    // tests that record a run of a W3C document `docs/formal` has a model of and the integration
    // drivers that hold what the port names. A trait
    // is asked for from tools version 6.1 on. Every machine of the package is compiled against that
    // runtime, and one no port is set on asks one optional a step.
    dependencies: [
        .package(path: "../runtime", traits: ["TracePort"]),
        .package(path: "../forge-runtime"),
        .package(path: "../host-features"),
        .package(path: "../mesh"),
    ],
    targets: [
        // The plugin that writes each declared tree a target compiles; the table of the trees is
        // in its source.
        .plugin(
            name: "MaterializeTree",
            capability: .buildTool()
        ),
        // The replay of a scenario of the properties judge (docs/adr/0115, D15; docs/adr/0261, D5), which
        // the tests of two targets below give two machines with.
        .target(
            name: "ScenarioReplay",
            dependencies: [
                .product(name: "SceRuntime", package: "runtime")
            ]
        ),
        .target(
            name: "StaticMachines",
            dependencies: [
                .product(name: "SceRuntime", package: "runtime"),
                .product(name: "SceForgeRuntime", package: "forge-runtime"),
            ],
            plugins: materialized
        ),
        .testTarget(
            name: "StaticMachinesTests",
            dependencies: [
                "StaticMachines",
                .product(name: "SceRuntime", package: "runtime"),
            ]
        ),
        // The test profile's runtime is the module a test template's unit counts a text's
        // characters through (docs/SCE_TEST_PROFILE.md §11.9) and the one the tables of a test are
        // read by; a suite's unit writes each module parameter's default through the runtime's
        // `SavedValues`.
        .target(
            name: "StaticDatamodelMachines",
            dependencies: [
                .product(name: "SceRuntime", package: "runtime"),
                .product(name: "SceForgeRuntime", package: "forge-runtime"),
                .product(name: "SceTestProfile", package: "runtime"),
            ],
            plugins: materialized
        ),
        // The runner program of the generated suite `runtime_suite` (docs/SCE_TTCN3_LANE.md §4): a
        // `main.swift` that calls the suite's entry, `RuntimeSuite.main()`. It is a target of this
        // package because the suite's unit is a file of `StaticDatamodelMachines`, which only this
        // package compiles, as the Rust program is a binary of the crate that holds its suite.
        .executableTarget(
            name: "RuntimeSuiteRunner",
            dependencies: ["StaticDatamodelMachines"]
        ),
        // The test profile's runtime runs the generated test components
        // (`ATestComponentRunsThroughItsDoorsTests.swift`, docs/SCE_TEST_PROFILE.md §12.3) and the
        // generated suite through its runner (`ATestSuiteRunsThroughItsRunnerTests.swift`, §12.4), and
        // the runner program as a process, which the dependency on its target builds before the tests
        // run (docs/SCE_TTCN3_LANE.md §4). The numerical conformance harness is a generated file of
        // the tree `swift-static-datamodel`, so the target compiles that tree's root of its own too.
        .testTarget(
            name: "StaticDatamodelTests",
            dependencies: [
                "StaticDatamodelMachines",
                "RuntimeSuiteRunner",
                "ScenarioReplay",
                .product(name: "SceRuntime", package: "runtime"),
                .product(name: "SceForgeRuntime", package: "forge-runtime"),
                .product(name: "SceHostFeatures", package: "host-features"),
                .product(name: "SceTestProfile", package: "runtime"),
            ],
            plugins: materialized
        ),
        .target(
            name: "EcmaScriptMachines",
            dependencies: [
                .product(name: "SceRuntime", package: "runtime"),
                .product(name: "SceLua", package: "runtime"),
            ],
            plugins: materialized
        ),
        .testTarget(
            name: "EcmaScriptMachinesTests",
            dependencies: [
                "EcmaScriptMachines",
                "ScenarioReplay",
                .product(name: "SceRuntime", package: "runtime"),
                .product(name: "SceLua", package: "runtime"),
            ]
        ),
        // The canonical fixtures of `integration_resources/` that the backend lowers
        // (`tools/codegen/trees/swift-integration.toml`), the Swift channel of the integration suite, and the
        // hand-written driver of each. The documents are of every datamodel, so the target links
        // the script engine and the forge runtime alike.
        .target(
            name: "IntegrationMachines",
            dependencies: [
                .product(name: "SceRuntime", package: "runtime"),
                .product(name: "SceLua", package: "runtime"),
                .product(name: "SceForgeRuntime", package: "forge-runtime"),
            ],
            plugins: materialized
        ),
        .testTarget(
            name: "IntegrationTests",
            dependencies: [
                "IntegrationMachines",
                .product(name: "SceRuntime", package: "runtime"),
                .product(name: "SceLua", package: "runtime"),
                .product(name: "SceForgeRuntime", package: "forge-runtime"),
                // The host Mesh core, for the tests that run a document through it and not only
                // through the door it is registered at.
                .product(name: "SceMesh", package: "mesh"),
            ]
        ),
    ] + w3cTargets + ecma262LoweredTargets
)
