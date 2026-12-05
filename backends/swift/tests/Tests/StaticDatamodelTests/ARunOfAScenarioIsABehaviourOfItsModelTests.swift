// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Foundation
import SceRuntime
import Testing

@testable import StaticDatamodelMachines

// The Swift lane's runs of the scenarios of the `sce-static` fixtures that `docs/formal` has a model
// of (`StaticOverflow`, `StaticWrappingCounter`, `StaticHostCall`, docs/adr/0156, D17), each step's
// data with them, recorded as the trace `sce-codegen formal traces` judges a behaviour of the
// document's model. The twin of the Rust lane's `a_run_of_the_*_scenario_is_the_recorded_run_of_its_model`
// (backends/rust/tests/tests/a_run_is_a_behaviour_of_its_model.rs).
//
// Each test replays one scenario through `replay`, on the machine `ScalarScenarioTests.swift` drives
// it on, so every value the scenario expects is held, with the engine's trace port set before the
// start, and holds what the port was told to the recorded run `docs/formal/traces.json` declares of
// that model, byte for byte.
//
// Recording again, after a change that moves a run on purpose:
//   UPDATE_EXPECT=1 swift test --filter StaticDatamodelTests.ARunOfAScenarioIsABehaviourOfItsModel
// in backends/swift/tests; then `sce-codegen formal traces --manifest docs/formal/traces.json`, and read
// the diff of the recorded runs.

/// The recorded run of `model`'s document by this lane, as the traces manifest names it:
/// `<root>/docs/formal/traces/<model>.swift.json`, the root found from this file's own path,
/// `<root>/backends/swift/tests/Tests/StaticDatamodelTests/<this file>`.
private func recordedRun(_ model: String, file: String = #filePath) -> URL {
    var url = URL(fileURLWithPath: file)
    for _ in 0..<6 {
        url.deleteLastPathComponent()
    }
    return url.appendingPathComponent("docs/formal/traces/\(model).\(traceLane).json")
}

/// Holds `trace` to the recorded run of `model`, or records it again when `UPDATE_EXPECT` is set.
private func holdsToTheRecordedRun(_ model: String, _ trace: RunTrace) throws {
    let text = trace.toJSON()
    let url = recordedRun(model)
    if ProcessInfo.processInfo.environment["UPDATE_EXPECT"] != nil {
        try Data(text.utf8).write(to: url)
        return
    }
    guard let recorded = try? Data(contentsOf: url) else {
        Issue.record(
            "\(url.path) cannot be read: record it with `UPDATE_EXPECT=1 swift test --filter StaticDatamodelTests.ARunOfAScenarioIsABehaviourOfItsModel`"
        )
        return
    }
    #expect(
        Array(text.utf8) == Array(recorded),
        "the run of \(model) is not the recorded one that `sce-codegen formal traces` judges. The run:\n\(text)"
    )
}

@Suite struct ARunOfAScenarioIsABehaviourOfItsModel {
    /// The scenario of `static_overflow`, whose second `up` fails and is refused, is the recorded run
    /// of its model, each step's variables with it.
    @Test func aRunOfTheOverflowScenarioIsTheRecordedRunOfItsModel() throws {
        var trace = RunTrace()
        replay(
            "static_overflow",
            overflow(start: { engine in
                engine.setTracePort { trace.push($0) }
                startRecordingARefusal(engine)
            })
        )
        try holdsToTheRecordedRun("StaticOverflow", trace)
    }

    /// The scenario of `static_wrapping_counter`, which wraps, saturates and ends, is the recorded
    /// run of its model.
    @Test func aRunOfTheWrappingScenarioIsTheRecordedRunOfItsModel() throws {
        var trace = RunTrace()
        replay(
            "static_wrapping_counter",
            wrappingCounter(start: { engine in
                engine.setTracePort { trace.push($0) }
                startRecordingARefusal(engine)
            })
        )
        try holdsToTheRecordedRun("StaticWrappingCounter", trace)
    }

    /// The scenario of `static_host_call`, each call of its host told with its arguments, is the
    /// recorded run of its model; the host is still handed each call, which the scenario's
    /// `host_calls` are read from.
    @Test func aRunOfTheHostCallScenarioIsTheRecordedRunOfItsModel() throws {
        var trace = RunTrace()
        replay(
            "static_host_call",
            hostCalling(start: { engine in
                engine.setTracePort { trace.push($0) }
                startRecordingARefusal(engine)
            })
        )
        try holdsToTheRecordedRun("StaticHostCall", trace)
    }
}
