// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a deep history standing for another history enters none of
// the active ancestors of what it stands for. Swift AOT path.
//
// Fixture: integration_resources/history_chain_below_domain/history_chain_below_domain.scxml
// (canonical, shared with the C++ / C11 / Rust / Go / Python / Kotlin channels).
//
// Regeneration: scripts/materialize.sh swift-integration

import IntegrationMachines
import SceLua
import SceRuntime
import Testing

// One suite a stem, so two stems that name a test alike do not redeclare one function of the module.
@Suite struct HistoryChainBelowDomain {
    @Test func aChainOfHistoriesTakenBelowItsParentEntersNoActiveAncestor() throws {
        // The fixture counts entries with `<assign>`, so this is an ECMAScript-datamodel machine.
        let engine = Engine(policy: HistoryChainBelowDomainPolicy())
        try engine.initialize()

        // The document counts each state's entries and carries every clause, so no assertion is
        // made on the configuration between the events.
        engine.processEvent(.f)
        engine.processEvent(.g)
        engine.processEvent(.e)
        engine.processEvent(.check)

        // The document lands each clause in a `<final>` of its own, so the state reported here
        // names which one broke rather than saying only "not settled".
        #expect(
            engine.getCurrentState() == .settled,
            "`check` did not carry the machine to `settled`: `failEnteredAgain` (a state was entered while it was active), `failRefilled` (B1 was entered again by the fill of a region that was active), `failTarget` (A1 was not entered exactly twice), `failSteps` (A2 or B2 was not entered exactly once)"
        )
    }
}
