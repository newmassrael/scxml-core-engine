// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package sce

import (
	"strings"
	"testing"
)

// A saved state is read back to JSONMaxDepth containers, one inside another, and
// a variable stands two of them inside it, so a state that nests past that is
// refused as it is saved, where the machine still runs, and not as it is restored
// (docs/adr/0087, "Amendment (2026-12-25)"). The Go sibling of the Rust runtime's
// case of the same name, on the hand-written machine of
// a_new_run_takes_nothing_an_ended_run_left_test.go.

// savedRunPolicy is that machine with a saved state: a session with an id, which
// runs no child.
type savedRunPolicy struct {
	newRunPolicy
}

var _ SavedPolicy[newRunState, newRunEvent] = (*savedRunPolicy)(nil)

func (p *savedRunPolicy) OwnSessionID() string { return "root" }

func (p *savedRunPolicy) BindSessionID(string) {}

func (p *savedRunPolicy) OwnIncarnation() *Incarnation { return nil }

func (p *savedRunPolicy) BindIncarnation(*Incarnation) {}

func (p *savedRunPolicy) RunningInvokes() []string { return []string{} }

func (p *savedRunPolicy) InvokeStarts() []SavedInvokeStart { return nil }

func (p *savedRunPolicy) InvokeOwner(string) (newRunState, bool) { return newRunBoot, false }

func (p *savedRunPolicy) HostInvokeOwner(string, string) (newRunState, bool) {
	return newRunBoot, false
}

func (p *savedRunPolicy) JudgeChild(SavedChild) error { return nil }

func (p *savedRunPolicy) ResumeChildren(*newRunEngine, []SavedChild, int64) error { return nil }

func (p *savedRunPolicy) RestartInvokes(*newRunEngine, []string) {}

func (p *savedRunPolicy) SetHistoryValue(HistoryID, []newRunState) {}

// Red if SaveSession leaves SavedState.wouldBeRead out, if levelsAtMost counts a
// variable short, or if a state a restore does read is refused.
func TestAStateNoRestoreWouldReadIsNotSaved(t *testing.T) {
	engine := NewEngine[newRunState, newRunEvent](&savedRunPolicy{})
	engine.SetClock(NewManualClock(0))
	if err := engine.Initialize(); err != nil {
		t.Fatalf("the start was refused: %v", err)
	}
	saving := func(depth int) (*SavedState, error) {
		held, err := ParseJSONAround(strings.Repeat("[", depth)+strings.Repeat("]", depth), depth)
		if err != nil {
			t.Fatalf("a value %d deep: %v", depth, err)
		}
		variables := NewJSONObject()
		variables.Set("held", held)
		return SaveSession(engine, &SavedShape{Format2First: "s"}, variables, nil, nil, 0)
	}
	deepest, err := saving(JSONMaxDepth - 2)
	if err != nil {
		t.Fatalf("a state read to its last container: %v", err)
	}
	back, err := SavedStateFromJSON(deepest.ToJSON())
	if err != nil || back.ToJSON() != deepest.ToJSON() {
		t.Fatalf("the state saved is not read back: %v", err)
	}
	if saved, err := saving(JSONMaxDepth - 1); err == nil ||
		!strings.Contains(err.Error(), "no restore would read it") {
		t.Errorf("one container more is saved as %v, refused as %v", saved, err)
	}

	// Each running child nests its session three containers deeper.
	tree := func(running int) *SavedState {
		state := featuredSession("s", nil)
		for range running {
			parent := featuredSession("s", nil)
			parent.Invokes.Children = []SavedChild{
				{ID: "kid", Start: 1, InvokeID: "kid", Document: "kid", Session: state},
			}
			parent.InvokeStarts = []SavedInvokeStart{{ID: "kid", Count: 1}}
			state = parent
		}
		return state
	}
	if err := tree(20).wouldBeRead(); err != nil {
		t.Errorf("twenty sessions, one inside another: %v", err)
	}
	if _, err := SavedStateFromJSON(tree(20).ToJSON()); err != nil {
		t.Errorf("twenty sessions, one inside another, are not read back: %v", err)
	}
	if err := tree(21).wouldBeRead(); err == nil {
		t.Error("twenty-one sessions, one inside another, are saved")
	}
	want := "the saved state is nested deeper than the 64 levels a JSON text is read to"
	if _, err := SavedStateFromJSON(tree(21).ToJSON()); err == nil || err.Error() != want {
		t.Errorf("twenty-one sessions are read: %v, want %q", err, want)
	}
}
