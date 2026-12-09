// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// W3C SCXML C.1: a target that names a session by its id reaches the sender,
// its parent or a running child, written or computed alike, and any other is
// error.communication (docs/adr/0214, the amendment of 2026-12-09) — Kotlin AOT path.
//
// Fixture: integration_resources/a_session_is_reached_by_its_id_written_or_computed/a_session_is_reached_by_its_id_written_or_computed.scxml
// (canonical, shared with every other channel).
//
// Regeneration: scripts/materialize.sh kotlin-integration

package com.sce.integration

import com.sce.integration.a_session_is_reached_by_its_id_written_or_computed.ASessionIsReachedByItsIdWrittenOrComputedState
import com.sce.integration.a_session_is_reached_by_its_id_written_or_computed.ASessionIsReachedByItsIdWrittenOrComputedStateMachine
import com.sce.w3c.W3CTestBase
import com.sce.w3c.driveOnVirtualTime
import com.sce.w3c.initializeOnVirtualTime
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.DisplayName
import org.junit.jupiter.api.Test

@DisplayName("ASessionIsReachedByItsIdWrittenOrComputed — W3C SCXML C.1")
class ASessionIsReachedByItsIdWrittenOrComputedTest {

    @Test
    fun aSessionIsReachedByItsIdWrittenOrComputed() {
        val sm = ASessionIsReachedByItsIdWrittenOrComputedStateMachine(W3CTestBase.createEngine())
        sm.initializeOnVirtualTime()
        sm.driveOnVirtualTime(3000L)

        assertTrue(sm.isInFinalState, "the machine never completed (parked in ${sm.currentState.value})")
        assertEquals(ASessionIsReachedByItsIdWrittenOrComputedState.Done, sm.terminalState, "the run must end in `done`")
        val observed = mapOf(
            "selfBare" to (sm.selfBare() to 1L),
            "selfNamed" to (sm.selfNamed() to 1L),
            "selfLocated" to (sm.selfLocated() to 1L),
            "parentNamed" to (sm.parentNamed() to 1L),
            "parentLocated" to (sm.parentLocated() to 1L),
            "childLocated" to (sm.childLocated() to 1L),
            "siblingRefused" to (sm.siblingRefused() to 1L),
            "siblingReached" to (sm.siblingReached() to 0L),
            "commErrors" to (sm.commErrors() to 6L),
            "afterMissing" to (sm.afterMissing() to 0L),
            "afterMissingLocated" to (sm.afterMissingLocated() to 0L),
            "afterNonAscii" to (sm.afterNonAscii() to 0L),
            "afterNotText" to (sm.afterNotText() to 0L),
            "afterBarePrefix" to (sm.afterBarePrefix() to 0L),
            "afterInvokeName" to (sm.afterInvokeName() to 0L),
        )
        val wrong = observed.filterValues { (got, want) -> got != want }
        assertEquals(emptyMap<String, Pair<Long?, Long>>(), wrong, "observed (got to want)")
    }
}
