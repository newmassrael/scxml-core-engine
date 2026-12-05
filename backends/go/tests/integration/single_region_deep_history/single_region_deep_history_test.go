// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a parallel state of one region is
// entered with its region when its own deep history is taken from inside it. Go
// AOT.
//
// The recommendation's computeEntrySet enters a state that is active and was
// not exited, or computes the transition's domain again after exitStates
// recorded a history; the amended one enters the ancestors of the targets that
// are not active, up to the scxml element, and what a history stands for with
// its ancestors that are not active. The fixture's header walks the step.
//
// Fixture: integration_resources/single_region_deep_history/single_region_deep_history.scxml
//
// Regeneration (after fixture or template edit):
//   scripts/materialize.sh go-integration

package single_region_deep_history

import (
	"testing"

	sce "github.com/newmassrael/sce-go-runtime"
	scegotest "github.com/newmassrael/sce-go-tests/harness"
)

func count(states []SingleRegionDeepHistoryState, want SingleRegionDeepHistoryState) int {
	n := 0
	for _, s := range states {
		if s == want {
			n++
		}
	}
	return n
}

func TestADeepHistoryOfAParallelStateOfOneRegionEntersTheParallelState(t *testing.T) {
	policy := NewSingleRegionDeepHistoryPolicy()
	policy.SessionID = sce.GenerateSessionID()
	// The fixture counts entries with <assign>, so this is an
	// ECMAScript-datamodel machine.
	policy.ScriptEngine = scegotest.NewLuaEngine()
	engine := sce.NewEngine[SingleRegionDeepHistoryState, SingleRegionDeepHistoryEvent](&policy)
	if err := engine.Initialize(); err != nil {
		t.Fatal(err)
	}

	engine.RaiseExternal(SingleRegionDeepHistoryEventE, "")
	engine.Step()

	// Each state once: a configuration that holds a state twice is as wrong
	// as one that misses it.
	active := engine.GetActiveStates()
	expected := []SingleRegionDeepHistoryState{SingleRegionDeepHistoryStateP, SingleRegionDeepHistoryStateA, SingleRegionDeepHistoryStateA1}
	if len(active) != len(expected) {
		t.Errorf("after e the configuration is %v, and Appendix D as docs/adr/0191 "+
			"amends it gives %v", active, expected)
	}
	for _, state := range expected {
		if count(active, state) != 1 {
			t.Errorf("%v is not active once after e (active: %v)", state, active)
		}
	}
	for _, state := range []SingleRegionDeepHistoryState{SingleRegionDeepHistoryStateA2} {
		if count(active, state) != 0 {
			t.Errorf("%v is active after e (active: %v)", state, active)
		}
	}

	engine.RaiseExternal(SingleRegionDeepHistoryEventCheck, "")
	engine.Step()

	if ended, ok := engine.TerminalState(); !ok || ended != SingleRegionDeepHistoryStateSettled {
		t.Errorf("`check` did not carry the machine to `settled` (ended in: %v, ended: %v). The "+
			"document checks the count of each state's entries and lands each clause in a <final> "+
			"of its own: failParent (p was not entered again: the recommendation's second domain, "+
			"computed after h recorded a1, is a, so the region was entered below a parallel state "+
			"left inactive), failRegion (a or a1 was not entered exactly once more)", ended, ok)
	}
}
