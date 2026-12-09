// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// W3C SCXML C.1: a target that names a session by its id reaches the sender,
// its parent or a running child, written or computed alike, and any other is
// error.communication (docs/adr/0214, the amendment of 2026-12-09) — Go AOT path.
//
// Fixture: integration_resources/a_session_is_reached_by_its_id_written_or_computed/a_session_is_reached_by_its_id_written_or_computed.scxml
//
// Regeneration (after fixture or template edit):
//
//	scripts/materialize.sh go-integration
package a_session_is_reached_by_its_id_written_or_computed

import (
	"testing"
	"time"

	sce "github.com/newmassrael/sce-go-runtime"
	scegotest "github.com/newmassrael/sce-go-tests/harness"
)

func TestASessionIsReachedByItsIdWrittenOrComputed(t *testing.T) {
	policy := NewASessionIsReachedByItsIdWrittenOrComputedPolicy()
	policy.SessionID = sce.GenerateSessionID()
	policy.ScriptEngine = scegotest.NewLuaEngine()
	engine := sce.NewEngine[ASessionIsReachedByItsIdWrittenOrComputedState, ASessionIsReachedByItsIdWrittenOrComputedEvent](&policy)
	if err := engine.Initialize(); err != nil {
		t.Fatal(err)
	}

	if !engine.RunUntilCompletion(3*time.Second, 5*time.Millisecond) {
		t.Fatalf("the machine never completed (parked in %v)", engine.GetCurrentState())
	}
	if ended, ok := engine.TerminalState(); !ok || ended != ASessionIsReachedByItsIdWrittenOrComputedStateDone {
		t.Errorf("the run must end in `done`")
	}
	observed := []struct {
		name string
		read func() (int64, bool)
		want int64
	}{
		{"selfBare", policy.SelfBare, 1},
		{"selfNamed", policy.SelfNamed, 1},
		{"selfLocated", policy.SelfLocated, 1},
		{"parentNamed", policy.ParentNamed, 1},
		{"parentLocated", policy.ParentLocated, 1},
		{"childLocated", policy.ChildLocated, 1},
		{"siblingRefused", policy.SiblingRefused, 1},
		{"siblingReached", policy.SiblingReached, 0},
		{"commErrors", policy.CommErrors, 6},
		{"afterMissing", policy.AfterMissing, 0},
		{"afterMissingLocated", policy.AfterMissingLocated, 0},
		{"afterNonAscii", policy.AfterNonAscii, 0},
		{"afterNotText", policy.AfterNotText, 0},
		{"afterBarePrefix", policy.AfterBarePrefix, 0},
		{"afterInvokeName", policy.AfterInvokeName, 0},
	}
	for _, o := range observed {
		if got, ok := o.read(); !ok || got != o.want {
			t.Errorf("%s = %d (readable %v), want %d", o.name, got, ok, o.want)
		}
	}
}
