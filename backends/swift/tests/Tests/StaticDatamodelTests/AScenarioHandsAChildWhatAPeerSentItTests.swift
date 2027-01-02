// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// An input of a scenario that names a child (docs/adr/0261, D5), replayed by the Swift lane on the
// placard of the properties judge's fixtures, whose child is the standard record list: the event
// reaches the child through the router the machine's host gave it, and the child tells its parent, as
// the model the judge composes has it. The twin of the Rust lane's test of the same name.
//
// The machine is the swift-static-datamodel tree's, and what gives it its inputs and holds its run is
// the module `ScenarioReplay`.
//
// Fixture: sce-build/tests/fixtures/formal_properties/placard.scxml

import Foundation
import SceRuntime
import ScenarioReplay
import Testing

@testable import StaticDatamodelMachines

/// The run of the placard given `inputs`.
private func replayPlacard(_ name: String, _ inputs: [ScenarioInput]) throws -> RunTrace {
    try ScenarioReplay.replay(name, on: PlacardPolicy(), inputs)
}

/// Why `refused` was refused, or nil when it was not.
private func refusal(_ refused: () throws -> Void) -> String? {
    do {
        try refused()
        return nil
    } catch {
        return "\(error)"
    }
}

@Suite struct AScenarioHandsAChildWhatAPeerSentIt {
    /// Turns red if the lane's child tells its parent another event or other data than the model's
    /// copy does, or the input is handed to the machine.
    @Test func eachScenarioOfThePlacardsChildIsItsRunOnTheSwiftLane() throws {
        try eachScenarioIsItsRun(
            fixtureDirectory("child_scenarios"), writer: "the placard's two documents and by hand",
            replay: replayPlacard)
    }

    /// A scenario whose input names a child the machine does not run is not replayed in part.
    @Test func anEventForAChildThatDoesNotRunIsRefusedOnTheSwiftLane() {
        let why = refusal {
            _ = try replayPlacard(
                "lists",
                [ScenarioInput(kind: .arrive, after: 1, event: "record_list.close", data: nil, child: "lists")])
        }
        #expect(why?.contains("no child of `lists` is running") == true, "\(why ?? "it was replayed")")
    }

    /// An input's `invoke` names a child of an event from outside, each id of its path written.
    @Test func anInvokeThatNamesNoChildIsRefusedOnTheSwiftLane() throws {
        func scenario(_ kind: String, _ invoke: String) -> Data {
            Data(
                #"{"inputs": [{"kind": "\#(kind)", "invoke": \#(invoke), "after": 1, "event": "go", "data": null}]}"#
                    .utf8)
        }
        let unnamed = [
            ("arrive", "null"), ("arrive", "\"\""), ("arrive", "\"peer//inner\""), ("arrive", "1"), ("due", "\"list\""),
        ]
        for (kind, invoke) in unnamed {
            let why = refusal { _ = try scenarioInputs("a name", scenario(kind, invoke)) }
            #expect(why?.contains("names the child") == true, "\(kind) \(invoke): \(why ?? "it was read")")
        }
        let read = try scenarioInputs("a name", scenario("arrive", "\"peer/inner\""))
        #expect(read == [ScenarioInput(kind: .arrive, after: 1, event: "go", data: nil, child: "peer/inner")])
    }
}
