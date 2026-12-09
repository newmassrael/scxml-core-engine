// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// W3C SCXML C.1: a target that names a session by its id reaches the sender, its parent or a
// running child, written or computed alike, and any other is error.communication
// (docs/adr/0214, the amendment of 2026-12-09). Swift AOT path.
//
// Fixture: integration_resources/a_session_is_reached_by_its_id_written_or_computed/a_session_is_reached_by_its_id_written_or_computed.scxml
// (canonical, shared with every other channel).
//
// Regeneration: scripts/materialize.sh swift-integration

import IntegrationMachines
import SceLua
import SceRuntime
import Testing

// One suite a stem, so two stems that name a test alike do not redeclare one function of the module.
@Suite struct ASessionIsReachedByItsIdWrittenOrComputed {
    @Test func aSessionIsReachedByItsIdWrittenOrComputed() throws {
        let policy = ASessionIsReachedByItsIdWrittenOrComputedPolicy()
        let engine = try initializedOnVirtualTime(policy)
        _ = driveOnVirtualTime(engine, budgetMs: 3000)

        #expect(
            engine.isInFinalState,
            "the machine never completed (parked in \(engine.getCurrentState()))")
        #expect(engine.terminalState == .done, "the run must end in `done`")
        let wrong = mismatches([
            ("selfBare", 1), ("selfNamed", 1), ("selfLocated", 1), ("parentNamed", 1),
            ("parentLocated", 1), ("childLocated", 1), ("siblingRefused", 1), ("siblingReached", 0),
            ("commErrors", 6), ("afterMissing", 0), ("afterMissingLocated", 0), ("afterNonAscii", 0),
            ("afterNotText", 0), ("afterBarePrefix", 0), ("afterInvokeName", 0),
        ]) { policy.readScriptValue($0) }
        #expect(wrong.isEmpty, "observed: \(wrong)")
    }
}
