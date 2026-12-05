// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a parallel state of one region is
// entered with its region when its own deep history is taken from inside it.
// Kotlin AOT path.
//
// The recommendation's computeEntrySet enters a state that is active and was
// not exited, or computes the transition's domain again after exitStates
// recorded a history; the amended one enters the ancestors of the targets that
// are not active, up to the scxml element, and what a history stands for with
// its ancestors that are not active. The fixture's header walks the step.
//
// Fixture: integration_resources/single_region_deep_history/single_region_deep_history.scxml
// (canonical, shared with the C++ / C11 / Rust / Go / Python / Swift channels).
//
// Regeneration (after fixture or template edit):
//   scripts/materialize.sh kotlin-integration

package com.sce.integration

import com.sce.integration.single_region_deep_history.SingleRegionDeepHistoryEvent
import com.sce.integration.single_region_deep_history.SingleRegionDeepHistoryState
import com.sce.integration.single_region_deep_history.SingleRegionDeepHistoryStateMachine
import com.sce.w3c.W3CTestBase
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.DisplayName
import org.junit.jupiter.api.Test

/// Appendix D as docs/adr/0191 amends it: a step enters no active state.
@DisplayName("SingleRegionDeepHistory — Appendix D as docs/adr/0191 amends it")
class SingleRegionDeepHistoryTest {

    @Test
    fun aDeepHistoryOfAParallelStateOfOneRegionEntersTheParallelState() {
        // The fixture counts entries with `<assign>`, so this is an
        // ECMAScript-datamodel machine.
        val sm = SingleRegionDeepHistoryStateMachine(W3CTestBase.createEngine())
        sm.initialize()

        // No assertion on the configuration here: `currentState` is a single
        // leaf, and in a machine with a `<parallel>` it rests wherever the last
        // region was entered. The document counts each state's entries and
        // carries every clause instead.
        sm.send(SingleRegionDeepHistoryEvent.E)
        sm.tick()
        sm.send(SingleRegionDeepHistoryEvent.Check)
        sm.tick()

        // The document lands each clause in a `<final>` of its own, so the
        // state reported here names which one broke.
        assertEquals(
            SingleRegionDeepHistoryState.Settled,
            sm.terminalState,
            "`check` did not carry the machine to `settled`: `failParent` (p was not entered " +
                "again: the recommendation's second domain, computed after h recorded a1, is a, " +
                "so the region was entered below a parallel state left inactive), `failRegion` (a " +
                "or a1 was not entered exactly once more)",
        )
    }
}
