// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a deep history standing for another
// history enters none of the active ancestors of what it stands for. Kotlin AOT
// path.
//
// The recommendation's computeEntrySet enters a state that is active and was
// not exited, or computes the transition's domain again after exitStates
// recorded a history; the amended one enters the ancestors of the targets that
// are not active, up to the scxml element, and what a history stands for with
// its ancestors that are not active. The fixture's header walks the step.
//
// Fixture: integration_resources/history_chain_below_domain/history_chain_below_domain.scxml
// (canonical, shared with the C++ / C11 / Rust / Go / Python / Swift channels).
//
// Regeneration (after fixture or template edit):
//   scripts/materialize.sh kotlin-integration

package com.sce.integration

import com.sce.integration.history_chain_below_domain.HistoryChainBelowDomainEvent
import com.sce.integration.history_chain_below_domain.HistoryChainBelowDomainState
import com.sce.integration.history_chain_below_domain.HistoryChainBelowDomainStateMachine
import com.sce.w3c.W3CTestBase
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.DisplayName
import org.junit.jupiter.api.Test

/// Appendix D as docs/adr/0191 amends it: a step enters no active state.
@DisplayName("HistoryChainBelowDomain — Appendix D as docs/adr/0191 amends it")
class HistoryChainBelowDomainTest {

    @Test
    fun aChainOfHistoriesTakenBelowItsParentEntersNoActiveAncestor() {
        // The fixture counts entries with `<assign>`, so this is an
        // ECMAScript-datamodel machine.
        val sm = HistoryChainBelowDomainStateMachine(W3CTestBase.createEngine())
        sm.initialize()

        // No assertion on the configuration here: `currentState` is a single
        // leaf, and in a machine with a `<parallel>` it rests wherever the last
        // region was entered. The document counts each state's entries and
        // carries every clause instead.
        sm.send(HistoryChainBelowDomainEvent.F)
        sm.tick()
        sm.send(HistoryChainBelowDomainEvent.G)
        sm.tick()
        sm.send(HistoryChainBelowDomainEvent.E)
        sm.tick()
        sm.send(HistoryChainBelowDomainEvent.Check)
        sm.tick()

        // The document lands each clause in a `<final>` of its own, so the
        // state reported here names which one broke.
        assertEquals(
            HistoryChainBelowDomainState.Settled,
            sm.terminalState,
            "`check` did not carry the machine to `settled`: `failEnteredAgain` (a state was " +
                "entered while it was active), `failRefilled` (B1 was entered again by the fill " +
                "of a region that was active), `failTarget` (A1 was not entered exactly twice), " +
                "`failSteps` (A2 or B2 was not entered exactly once)",
        )
    }
}
