// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a deep history standing for another
// history enters none of the active ancestors of what it stands for. Go AOT.
//
// The recommendation's computeEntrySet enters a state that is active and was
// not exited, or computes the transition's domain again after exitStates
// recorded a history; the amended one enters the ancestors of the targets that
// are not active, up to the scxml element, and what a history stands for with
// its ancestors that are not active. The fixture's header walks the step.
//
// Fixture: integration_resources/history_chain_below_domain/history_chain_below_domain.scxml
//
// Regeneration (after fixture or template edit):
//   scripts/materialize.sh go-integration

package history_chain_below_domain

import (
	"testing"

	sce "github.com/newmassrael/sce-go-runtime"
	scegotest "github.com/newmassrael/sce-go-tests/harness"
)

func count(states []HistoryChainBelowDomainState, want HistoryChainBelowDomainState) int {
	n := 0
	for _, s := range states {
		if s == want {
			n++
		}
	}
	return n
}

func TestAChainOfHistoriesTakenBelowItsParentEntersNoActiveAncestor(t *testing.T) {
	policy := NewHistoryChainBelowDomainPolicy()
	policy.SessionID = sce.GenerateSessionID()
	// The fixture counts entries with <assign>, so this is an
	// ECMAScript-datamodel machine.
	policy.ScriptEngine = scegotest.NewLuaEngine()
	engine := sce.NewEngine[HistoryChainBelowDomainState, HistoryChainBelowDomainEvent](&policy)
	if err := engine.Initialize(); err != nil {
		t.Fatal(err)
	}

	engine.RaiseExternal(HistoryChainBelowDomainEventF, "")
	engine.Step()
	engine.RaiseExternal(HistoryChainBelowDomainEventG, "")
	engine.Step()
	engine.RaiseExternal(HistoryChainBelowDomainEventE, "")
	engine.Step()

	// Each state once: a configuration that holds a state twice is as wrong
	// as one that misses it.
	active := engine.GetActiveStates()
	expected := []HistoryChainBelowDomainState{HistoryChainBelowDomainStateZ, HistoryChainBelowDomainStateP, HistoryChainBelowDomainStateA, HistoryChainBelowDomainStateA1, HistoryChainBelowDomainStateR, HistoryChainBelowDomainStateB2}
	if len(active) != len(expected) {
		t.Errorf("after f, g, e the configuration is %v, and Appendix D as docs/adr/0191 "+
			"amends it gives %v", active, expected)
	}
	for _, state := range expected {
		if count(active, state) != 1 {
			t.Errorf("%v is not active once after f, g, e (active: %v)", state, active)
		}
	}
	for _, state := range []HistoryChainBelowDomainState{HistoryChainBelowDomainStateA2, HistoryChainBelowDomainStateB1} {
		if count(active, state) != 0 {
			t.Errorf("%v is active after f, g, e (active: %v)", state, active)
		}
	}

	engine.RaiseExternal(HistoryChainBelowDomainEventCheck, "")
	engine.Step()

	if ended, ok := engine.TerminalState(); !ok || ended != HistoryChainBelowDomainStateSettled {
		t.Errorf("`check` did not carry the machine to `settled` (ended in: %v, ended: %v). The "+
			"document checks the count of each state's entries and lands each clause in a <final> "+
			"of its own: failEnteredAgain (a state was entered while it was active), failRefilled "+
			"(B1 was entered again by the fill of a region that was active), failTarget (A1 was "+
			"not entered exactly twice), failSteps (A2 or B2 was not entered exactly once)", ended, ok)
	}
}
