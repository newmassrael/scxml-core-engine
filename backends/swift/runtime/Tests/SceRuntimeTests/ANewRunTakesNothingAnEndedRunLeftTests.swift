// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Testing

@testable import SceRuntime

// A run that ended leaves nothing for the next run its engine starts
// (docs/adr/0132). Appendix D's exitInterpreter ends a run, and what it left is its
// own: the events its internal queue still held and the delayed sends it armed. A
// start empties both, and the macrostep it begins has its whole budget, while the
// count of macrosteps stopped at the budget is the engine's over its life. What the
// start itself raises while it initialises the datamodel is the new run's own, and
// the new run takes it.
//
// The Swift sibling of the Rust runtime's `a_new_run_takes_nothing_an_ended_run_left.rs`,
// over the flat machine the engine tests script (`ScriptedPolicy`). `ping` is the
// witness: taken in `idle`, it moves the machine to `busy`, so a new run that rests
// in `idle` was delivered none of it.

@Test func aNewRunIsDeliveredNoneOfTheEventsAnEndedRunRaised() throws {
    let (engine, _, _) = makeEngine { policy in
        policy.transitions[.idle] = [
            // The run ends in the top-level final before its internal queue is read again.
            FlatTransition(event: .go, target: .done, content: { $0.raise(EventWithMetadata(.ping)) }),
            FlatTransition(event: .ping, target: .busy),
        ]
    }
    try engine.initialize()
    engine.processEvent(.go)
    #expect(engine.terminalState == .done)

    try engine.initialize()
    #expect(engine.getCurrentState() == .idle, "the new run took the event the ended run raised")
    #expect(engine.terminalState == nil)

    // The event is one the new run takes when it is its own.
    engine.processEvent(.ping)
    #expect(engine.getCurrentState() == .busy)
}

@Test func aNewRunIsDeliveredNoneOfTheEventsAStoppedRunsExitRaised() throws {
    let (engine, _, _) = makeEngine { policy in
        policy.transitions[.idle] = [
            FlatTransition(event: .again, target: .busy),
            FlatTransition(event: .ping, target: .busy),
        ]
        // A run stopped in `busy` raises `ping` with no loop left to take it.
        policy.onExit[.busy] = { $0.raise(EventWithMetadata(.ping)) }
    }
    try engine.initialize()
    engine.processEvent(.again)
    #expect(engine.getCurrentState() == .busy)

    engine.stop()
    try engine.initialize()
    #expect(engine.getCurrentState() == .idle, "the new run took the event the stopped run's exit raised")
}

@Test func aNewRunIsDeliveredNoneOfTheSendsAnEndedRunArmed() throws {
    let (engine, _, _) = makeEngine { policy in
        policy.transitions[.idle] = [
            FlatTransition(event: .again, target: .busy),
            FlatTransition(event: .ping, target: .busy),
        ]
        policy.onEntry[.busy] = { engine in
            _ = engine.scheduleEvent(.ping, delay: .seconds(1), sendID: "", eventData: "", sender: "")
        }
        policy.transitions[.busy] = [FlatTransition(event: .go, target: .done)]
    }
    try engine.initialize()
    engine.processEvent(.again)
    engine.processEvent(.go)
    #expect(engine.terminalState == .done, "the run ends with the send still waiting")

    try engine.initialize()
    engine.advanceTimeMs(2000)
    #expect(
        engine.getCurrentState() == .idle,
        "the new run was delivered the send the ended run armed a second before it ended"
    )
}

@Test func aNewRunBeginsItsMacrostepWithTheWholeBudget() throws {
    var spinning = true
    var greetings = 0
    let (engine, _, _) = makeEngine { policy in
        // The start's own macrostep has work to do: the entry raises `request`, which
        // `idle` answers in place.
        policy.onEntry[.idle] = { $0.raise(EventWithMetadata(.request)) }
        policy.transitions[.idle] = [
            FlatTransition(event: .request, target: nil, content: { _ in greetings += 1 }),
            FlatTransition(event: .again, target: .busy),
        ]
        // An eventless cycle the budget stops.
        policy.transitions[.busy] = [FlatTransition(event: .null, target: .busy, guardHolds: { spinning })]
    }
    try engine.initialize()
    #expect(greetings == 1)
    engine.processEvent(.again)
    #expect(engine.truncatedMacrosteps == 1, "the eventless cycle is stopped at the budget")

    engine.stop()
    spinning = false
    try engine.initialize()
    #expect(greetings == 2, "the start's macrostep was refused by the budget the stopped run spent")
    #expect(engine.truncatedMacrosteps == 1, "the count is the engine's over its life")
}

@Test func aNewRunTakesWhatItsOwnStartRaised() throws {
    let (engine, _, _) = makeEngine { policy in
        // Initialising the datamodel raises `ping`, as a `<data>` that fails raises
        // `error.execution` there.
        policy.dataModelInit = { $0.raise(EventWithMetadata(.ping)) }
        policy.transitions[.idle] = [FlatTransition(event: .ping, target: .busy)]
    }
    try engine.initialize()
    #expect(engine.getCurrentState() == .busy, "the first start dropped the event its datamodel raised")

    engine.stop()
    try engine.initialize()
    #expect(engine.getCurrentState() == .busy, "a start after a run dropped the event its own datamodel raised")
}
