// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package sce

import (
	"testing"
	"time"
)

// A run that ended leaves nothing for the next run its engine starts
// (docs/adr/0132). Appendix D's exitInterpreter ends a run, and what it left is
// its own: the events its internal queue still held and the delayed sends it
// armed. Initialize empties both, and the macrostep it begins has its whole
// budget, while the count of macrosteps stopped at the budget is the engine's
// over its life. What the start itself raises while it initialises the
// datamodel (a <data> that fails raises error.execution there) is the new
// run's own, and the new run takes it.
//
// The Go sibling of the Rust runtime's a_new_run_takes_nothing_an_ended_run_left.rs
// and of tests/integration/ANewRunTakesNothingAnEndedRunLeftAotTest.cpp. The
// machine is written by hand, flat:
//
//	boot (initial)  eventless -> idle
//	idle            finish -> done, raising leftover on the way
//	                leftover -> moved
//	                arm -> armed; wait -> waiting; spin -> spin_a
//	armed           its exit raises leftover
//	waiting         its entry sends leftover a second ahead; finish -> done
//	spin_a, spin_b  eventless into each other
//	moved
//	done (final)

type newRunState int

const (
	newRunBoot newRunState = iota
	newRunIdle
	newRunArmed
	newRunWaiting
	newRunSpinA
	newRunSpinB
	newRunMoved
	newRunDone
)

type newRunEvent int

const (
	newRunNull newRunEvent = iota
	newRunFinish
	newRunLeftover
	newRunArm
	newRunWait
	newRunSpin
)

var newRunStateNames = map[newRunState]string{
	newRunBoot:    "boot",
	newRunIdle:    "idle",
	newRunArmed:   "armed",
	newRunWaiting: "waiting",
	newRunSpinA:   "spin_a",
	newRunSpinB:   "spin_b",
	newRunMoved:   "moved",
	newRunDone:    "done",
}

var newRunEventNames = map[newRunEvent]string{
	newRunFinish:   "finish",
	newRunLeftover: "leftover",
	newRunArm:      "arm",
	newRunWait:     "wait",
	newRunSpin:     "spin",
}

// The one transition whose content runs: idle's finish, which raises leftover.
const newRunFinishRaises = 0

type newRunEngine = Engine[newRunState, newRunEvent]

type newRunTransition = EnabledTransition[newRunState, HistoryID]

// newRunPolicy is the machine above, as a generated policy would answer it.
// raiseAtStart has the datamodel's initialisation raise leftover.
type newRunPolicy struct {
	raiseAtStart bool
}

var _ StatePolicy[newRunState, newRunEvent] = (*newRunPolicy)(nil)

func (p *newRunPolicy) InitialState() newRunState { return newRunBoot }

func (p *newRunPolicy) IsFinalState(state newRunState) bool { return state == newRunDone }

func (p *newRunPolicy) GetParent(newRunState) (newRunState, bool) { return newRunBoot, false }

func (p *newRunPolicy) IsCompoundState(newRunState) bool { return false }

func (p *newRunPolicy) IsParallelState(newRunState) bool { return false }

func (p *newRunPolicy) GetChildStates(newRunState) []newRunState { return nil }

func (p *newRunPolicy) GetInitialTargets(newRunState) []EntryTarget[newRunState, HistoryID] {
	return nil
}

func (p *newRunPolicy) GetDocumentInitialTargets() []EntryTarget[newRunState, HistoryID] {
	return []EntryTarget[newRunState, HistoryID]{StateTarget[newRunState, HistoryID](newRunBoot)}
}

func (p *newRunPolicy) GetHistoryParent(HistoryID) newRunState {
	panic("the machine declares no <history>")
}

func (p *newRunPolicy) GetHistoryDefaultTargets(HistoryID) []EntryTarget[newRunState, HistoryID] {
	panic("the machine declares no <history>")
}

func (p *newRunPolicy) GetDocumentOrder(state newRunState) int { return int(state) }

func (p *newRunPolicy) GetEventName(event newRunEvent) string { return newRunEventNames[event] }

func (p *newRunPolicy) GetEventFromName(name string) (newRunEvent, bool) {
	for event, eventName := range newRunEventNames {
		if eventName == name {
			return event, true
		}
	}
	return newRunNull, false
}

func (p *newRunPolicy) GetStateName(state newRunState) string { return newRunStateNames[state] }

func (p *newRunPolicy) GetStateFromName(name string) (newRunState, bool) {
	for state, stateName := range newRunStateNames {
		if stateName == name {
			return state, true
		}
	}
	return newRunBoot, false
}

func (p *newRunPolicy) NullEvent() newRunEvent { return newRunNull }

func (p *newRunPolicy) HistoryValue(HistoryID) ([]newRunState, bool) { return nil, false }

func (p *newRunPolicy) BindCurrentEvent(newRunEvent, *newRunEngine) {}

func (p *newRunPolicy) FirstEnabledTransition(state newRunState, event newRunEvent, _ *newRunEngine) (newRunTransition, bool) {
	to := func(target newRunState) (newRunTransition, bool) {
		return newRunTransition{
			Source:  state,
			Targets: []EntryTarget[newRunState, HistoryID]{StateTarget[newRunState, HistoryID](target)},
		}, true
	}
	switch {
	case state == newRunBoot && event == newRunNull:
		return to(newRunIdle)
	case state == newRunIdle && event == newRunFinish:
		taken, _ := to(newRunDone)
		taken.TransitionIndex = newRunFinishRaises
		taken.HasActions = true
		return taken, true
	case state == newRunIdle && event == newRunLeftover:
		return to(newRunMoved)
	case state == newRunIdle && event == newRunArm:
		return to(newRunArmed)
	case state == newRunIdle && event == newRunWait:
		return to(newRunWaiting)
	case state == newRunIdle && event == newRunSpin:
		return to(newRunSpinA)
	case state == newRunWaiting && event == newRunFinish:
		return to(newRunDone)
	case state == newRunSpinA && event == newRunNull:
		return to(newRunSpinB)
	case state == newRunSpinB && event == newRunNull:
		return to(newRunSpinA)
	}
	return newRunTransition{}, false
}

func (p *newRunPolicy) ExecuteTransitionContent(source newRunState, transitionIndex int, engine *newRunEngine) {
	if source == newRunIdle && transitionIndex == newRunFinishRaises {
		engine.Raise(NewEventWithMetadata(newRunLeftover))
	}
}

func (p *newRunPolicy) ExecuteEntryActions(state newRunState, engine *newRunEngine, _ bool) {
	if state == newRunWaiting {
		engine.ScheduleEvent(newRunLeftover, time.Second, "", "", "")
	}
}

func (p *newRunPolicy) ExecuteExitActions(state newRunState, engine *newRunEngine, _ []newRunState) {
	if state == newRunArmed {
		engine.Raise(NewEventWithMetadata(newRunLeftover))
	}
}

func (p *newRunPolicy) ExecuteHistoryDefaultContent(HistoryID, *newRunEngine) {}

func (p *newRunPolicy) HasParallelStates() bool { return false }

func (p *newRunPolicy) NeedsScriptEngine() bool { return false }

func (p *newRunPolicy) NeedsDataModelInit() bool { return true }

func (p *newRunPolicy) HasInvokeSupport() bool { return false }

func (p *newRunPolicy) HasFinalize() bool { return false }

func (p *newRunPolicy) HasAutoforward() bool { return false }

func (p *newRunPolicy) HasActiveStates() bool { return false }

func (p *newRunPolicy) HasChildTick() bool { return false }

func (p *newRunPolicy) InitializeDataModel(engine *newRunEngine) *ScriptSessionFailure {
	if p.raiseAtStart {
		engine.Raise(NewEventWithMetadata(newRunLeftover))
	}
	return nil
}

func (p *newRunPolicy) ExecutePendingInvokes(*newRunEngine) {}

func (p *newRunPolicy) ExecuteFinalizeForChildEvent(*EventWithMetadata[newRunEvent], *newRunEngine) {}

func (p *newRunPolicy) GetActiveStates() []newRunState { return nil }

func (p *newRunPolicy) SetActiveStates([]newRunState) {}

func (p *newRunPolicy) ForwardToAutoforwardChildren(string, EventMetadata, *newRunEngine) {}

func (p *newRunPolicy) TickChildren(*newRunEngine) {}

func (p *newRunPolicy) PopulateEventMetadata(*EventMetadata) {}

func (p *newRunPolicy) LiftTypedPayload(newRunEvent, *EventMetadata) error { return nil }

func (p *newRunPolicy) ClearEventMetadata() {}

// newRunStarted is the machine on a clock the test moves, started.
func newRunStarted(t *testing.T, raiseAtStart bool) *newRunEngine {
	t.Helper()
	engine := NewEngine[newRunState, newRunEvent](&newRunPolicy{raiseAtStart: raiseAtStart})
	engine.SetClock(NewManualClock(0))
	if err := engine.Initialize(); err != nil {
		t.Fatalf("the start was refused: %v", err)
	}
	return engine
}

// newRunStartAgain starts engine again.
func newRunStartAgain(t *testing.T, engine *newRunEngine) {
	t.Helper()
	if err := engine.Initialize(); err != nil {
		t.Fatalf("the second start was refused: %v", err)
	}
}

// TestANewRunIsDeliveredNoneOfTheEventsAnEndedRunRaised: a run that ended in a
// top-level final with the event its last transition raised still queued leaves
// that event to no one; started again, the machine rests in idle, where
// leftover would have moved it.
func TestANewRunIsDeliveredNoneOfTheEventsAnEndedRunRaised(t *testing.T) {
	engine := newRunStarted(t, false)
	if got := engine.GetCurrentState(); got != newRunIdle {
		t.Fatalf("the start's macrostep rests in %s, want idle", newRunStateNames[got])
	}
	engine.ProcessEvent(newRunFinish)
	if ended, ok := engine.TerminalState(); !ok || ended != newRunDone {
		t.Fatalf("finish did not end the run in done")
	}

	newRunStartAgain(t, engine)
	if got := engine.GetCurrentState(); got != newRunIdle {
		t.Fatalf("the new run rests in %s: it took the event the ended run raised", newRunStateNames[got])
	}
	if _, ended := engine.TerminalState(); ended {
		t.Fatalf("the new run has not ended")
	}

	// The event is one the new run takes when it is its own.
	engine.ProcessEvent(newRunLeftover)
	if got := engine.GetCurrentState(); got != newRunMoved {
		t.Fatalf("leftover told by the host moved the machine to %s, want moved", newRunStateNames[got])
	}
}

// TestANewRunIsDeliveredNoneOfTheEventsAStoppedRunsExitRaised: a run the host
// stops exits armed, whose exit raises leftover with no loop left to take it.
func TestANewRunIsDeliveredNoneOfTheEventsAStoppedRunsExitRaised(t *testing.T) {
	engine := newRunStarted(t, false)
	engine.ProcessEvent(newRunArm)
	if got := engine.GetCurrentState(); got != newRunArmed {
		t.Fatalf("arm moved the machine to %s, want armed", newRunStateNames[got])
	}

	engine.Stop()
	newRunStartAgain(t, engine)
	if got := engine.GetCurrentState(); got != newRunIdle {
		t.Fatalf("the new run rests in %s: it took the event the stopped run's exit raised", newRunStateNames[got])
	}
}

// TestANewRunIsDeliveredNoneOfTheSendsAnEndedRunArmed: a run that ended with a
// delayed send still waiting leaves it to no one; the new run reaches the
// moment it was due and is not delivered it.
func TestANewRunIsDeliveredNoneOfTheSendsAnEndedRunArmed(t *testing.T) {
	engine := newRunStarted(t, false)
	engine.ProcessEvent(newRunWait)
	if got := engine.GetCurrentState(); got != newRunWaiting {
		t.Fatalf("wait moved the machine to %s, want waiting", newRunStateNames[got])
	}
	engine.ProcessEvent(newRunFinish)
	if ended, ok := engine.TerminalState(); !ok || ended != newRunDone {
		t.Fatalf("finish did not end the run in done")
	}

	newRunStartAgain(t, engine)
	engine.AdvanceTimeMs(2000)
	if got := engine.GetCurrentState(); got != newRunIdle {
		t.Fatalf("the new run rests in %s: it was delivered the send the ended run armed", newRunStateNames[got])
	}
}

// TestANewRunBeginsItsMacrostepWithTheWholeBudget: a run stopped inside a
// macrostep its budget cut short starts again with the budget whole; the
// start's own macrostep takes boot's eventless transition, and the count of
// macrosteps stopped at the budget is kept.
func TestANewRunBeginsItsMacrostepWithTheWholeBudget(t *testing.T) {
	engine := newRunStarted(t, false)
	engine.ProcessEvent(newRunSpin)
	if got := engine.TruncatedMacrosteps(); got != 1 {
		t.Fatalf("the eventless cycle was stopped %d times, want 1", got)
	}

	engine.Stop()
	newRunStartAgain(t, engine)
	if got := engine.GetCurrentState(); got != newRunIdle {
		t.Fatalf("the new run rests in %s: the budget the stopped run spent refused its start", newRunStateNames[got])
	}
	if got := engine.TruncatedMacrosteps(); got != 1 {
		t.Fatalf("the count of stopped macrosteps is %d, want 1: it is the engine's over its life", got)
	}
}

// TestANewRunTakesWhatItsOwnStartRaised: what the start raises while it
// initialises the datamodel is that run's own. The start empties what an ended
// run left before the datamodel, so the event is taken, at the first start and
// at a start after a run: boot's eventless transition, then leftover, which
// moves the machine from idle to moved.
func TestANewRunTakesWhatItsOwnStartRaised(t *testing.T) {
	engine := newRunStarted(t, true)
	if got := engine.GetCurrentState(); got != newRunMoved {
		t.Fatalf("the first start rests in %s: it dropped the event its datamodel raised", newRunStateNames[got])
	}

	engine.Stop()
	newRunStartAgain(t, engine)
	if got := engine.GetCurrentState(); got != newRunMoved {
		t.Fatalf("a start after a run rests in %s: it dropped the event its datamodel raised", newRunStateNames[got])
	}
}
