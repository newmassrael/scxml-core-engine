// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Written by hand: each scenario of the properties judge's turnstile, replayed by the Swift lane
// (docs/adr/0115, D15 and the converse of D8). A scenario is the run TLC gave of a violation or a
// witness, with the events its environment put on the external queue; this test gives the machine
// those events, on a manual clock, with its trace port on (the `TracePort` trait the package asks of
// the runtime), and holds the run the port is told to the recorded run `<name>.swift.json` beside the
// scenario, byte for byte. `sce_build::formal::replay` judges each recorded run to be the scenario's,
// step for step (sce-build/tests/a_scenario_is_the_run_of_every_lane.rs), as it judges the Rust and
// the C11 lanes'. The twin of the Rust lane's `a_scenario_of_the_turnstile_is_its_run` and of the C11
// lane's `c11_a_scenario_of_the_turnstile_is_its_run`.
//
// What gives the machine its inputs and holds its run is the module `ScenarioReplay`.
//
// The machine is the formal fixture's (the swift-ecmascript tree); the scenarios are written by
// `sce-codegen formal properties --scenarios sce-build/tests/fixtures/formal_properties/scenarios`,
// and the paths the model gives as the turnstile's tests (docs/adr/0156, D16), replayed the same
// way, by `sce-codegen formal paths --suite sce-build/tests/fixtures/formal_properties/paths`.
// Recording the lane's runs again, after a change that moves a run on purpose:
//   UPDATE_EXPECT=1 swift test --filter AScenarioOfTheTurnstileIsItsRun
// in backends/swift/tests.
//
// Fixture: sce-build/tests/fixtures/formal_properties/turnstile.scxml

import EcmaScriptMachines
import SceRuntime
import ScenarioReplay
import Testing

/// The run of the turnstile given `inputs`.
private func replayTurnstile(_ name: String, _ inputs: [ScenarioInput]) throws -> RunTrace {
    try replay(name, on: TurnstilePolicy(), inputs)
}

@Suite struct AScenarioOfTheTurnstileIsItsRun {
    @Test func eachScenarioOfTheTurnstileIsItsRunOnTheSwiftLane() throws {
        try eachScenarioIsItsRun(
            fixtureDirectory("scenarios"), writer: "sce-codegen formal properties --scenarios", replay: replayTurnstile)
    }

    /// Each path of the turnstile's suite, the model's own test of it (docs/adr/0156, D16).
    @Test func eachPathOfTheTurnstileIsItsRunOnTheSwiftLane() throws {
        try eachScenarioIsItsRun(
            fixtureDirectory("paths"), writer: "sce-codegen formal paths --suite", replay: replayTurnstile)
    }
}
