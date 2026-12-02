// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package sce

import (
	"reflect"
	"testing"
)

// A policy that is a TurnOpener is handed each turn's clock reading once, as the
// turn opens (docs/adr/0172, D2 and D3): the start, a Tick and a Step are a turn
// each, and an entry point that delegates to another (AdvanceTimeMs to Tick,
// ProcessEvent to Step) opens one turn, not two. The machine is the hand-written
// one of a_new_run_takes_nothing_an_ended_run_left_test.go, whose `waiting` arms
// `leftover` a second after it is entered.

// samplingPolicy is newRunPolicy, which samples each turn as it opens: it keeps
// the reading of every turn it was handed, in order.
type samplingPolicy struct {
	newRunPolicy
	readings []int64
}

var _ TurnOpener = (*samplingPolicy)(nil)

func (p *samplingPolicy) OpenTurn(nowMs int64) {
	p.readings = append(p.readings, nowMs)
}

func TestAPolicyThatSamplesIsHandedEachTurnsReadingOnce(t *testing.T) {
	policy := &samplingPolicy{}
	engine := NewEngine[newRunState, newRunEvent](policy)
	engine.SetClock(NewManualClock(0))
	if err := engine.Initialize(); err != nil {
		t.Fatalf("the start was refused: %v", err)
	}
	// The host's time moves on, and the tick it runs is one turn at the moment it
	// moved to.
	engine.AdvanceTimeMs(40)
	// An event the host hands the machine is processed in one turn at the same
	// moment, which arms `leftover` for 1040.
	engine.ProcessEvent(newRunWait)
	if got := engine.GetCurrentState(); got != newRunWaiting {
		t.Fatalf("wait moved the machine to %s, want waiting", newRunStateNames[got])
	}
	engine.AdvanceTimeMs(1000)

	want := []int64{0, 40, 40, 1040}
	if !reflect.DeepEqual(policy.readings, want) {
		t.Fatalf("the turns were sampled at %v, want %v: one sample as each turn opens, at its reading",
			policy.readings, want)
	}
}

// A policy that is no TurnOpener is handed nothing, and its machine runs as one
// that samples does: the start rests in idle.
func TestAPolicyThatSamplesNothingIsHandedNoTurn(t *testing.T) {
	engine := newRunStarted(t, false)
	if _, samples := any(engine.Policy()).(TurnOpener); samples {
		t.Fatalf("the hand-written policy samples nothing, yet it is a TurnOpener")
	}
	if got := engine.GetCurrentState(); got != newRunIdle {
		t.Fatalf("the start rests in %s, want idle", newRunStateNames[got])
	}
}
