// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a parallel state of one region is entered with its region
// when its own deep history is taken from inside it. Swift AOT path.
//
// Fixture: integration_resources/single_region_deep_history/single_region_deep_history.scxml
// (canonical, shared with the C++ / C11 / Rust / Go / Python / Kotlin channels).
//
// Regeneration: scripts/materialize.sh swift-integration

import IntegrationMachines
import SceLua
import SceRuntime
import Testing

// One suite a stem, so two stems that name a test alike do not redeclare one function of the module.
@Suite struct SingleRegionDeepHistory {
    @Test func aDeepHistoryOfAParallelStateOfOneRegionEntersTheParallelState() throws {
        // The fixture counts entries with `<assign>`, so this is an ECMAScript-datamodel machine.
        let engine = Engine(policy: SingleRegionDeepHistoryPolicy())
        try engine.initialize()

        // The document counts each state's entries and carries every clause, so no assertion is
        // made on the configuration between the events.
        engine.processEvent(.e)
        engine.processEvent(.check)

        // The document lands each clause in a `<final>` of its own, so the state reported here
        // names which one broke rather than saying only "not settled".
        #expect(
            engine.getCurrentState() == .settled,
            "`check` did not carry the machine to `settled`: `failParent` (p was not entered again: the recommendation's second domain, computed after h recorded a1, is a, so the region was entered below a parallel state left inactive), `failRegion` (a or a1 was not entered exactly once more)"
        )
    }
}
