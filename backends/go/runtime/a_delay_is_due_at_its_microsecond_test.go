// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package sce

import (
	"testing"
	"time"
)

// A delay is held to its microsecond from the send to the deadline
// (docs/adr/0134, "Amended 2026-12-08"): the clock reads microseconds, so a
// send delayed 0.3ms comes due 300 microseconds after the turn that armed it,
// not at the next whole millisecond. The machine is the hand-written one of
// a_new_run_takes_nothing_an_ended_run_left_test.go, whose idle moves to moved
// on leftover.
func TestADelayBelowAMillisecondIsDueAtItsMicrosecond(t *testing.T) {
	engine := newRunStarted(t, false)
	engine.ScheduleEvent(newRunLeftover, DelayOfUs(300), "s1", "", "")
	if next, ok := engine.scheduler.NextReadyAtUs(); !ok || next != 300 {
		t.Fatalf("the deadline is (%d, %v), want (300, true)", next, ok)
	}
	if wait, ok := engine.TimeUntilNextScheduled(); !ok || wait != 300*time.Microsecond {
		t.Fatalf("the wait is (%v, %v), want (300us, true)", wait, ok)
	}
	engine.AdvanceTimeUs(299)
	if got := engine.GetCurrentState(); got != newRunIdle {
		t.Fatalf("a microsecond before its delay leftover was delivered: %s", newRunStateNames[got])
	}
	engine.AdvanceTimeUs(1)
	if got := engine.GetCurrentState(); got != newRunMoved {
		t.Fatalf("at its delay leftover was not delivered: %s, want moved", newRunStateNames[got])
	}
	if engine.NowUs() != 300 || engine.NowMs() != 0 {
		t.Fatalf("the clock reads (%d us, %d ms), want (300, 0)", engine.NowUs(), engine.NowMs())
	}
}

// A host that counts milliseconds moves the clock by whole ones of them, and
// the engine reads them as the microseconds they are.
func TestAMillisecondStepIsAThousandMicroseconds(t *testing.T) {
	engine := newRunStarted(t, false)
	engine.AdvanceTimeMs(7)
	if engine.NowUs() != 7000 || engine.NowMs() != 7 {
		t.Fatalf("the clock reads (%d us, %d ms), want (7000, 7)", engine.NowUs(), engine.NowMs())
	}
}

// A saved due is a wall-clock millisecond: the wait left is rounded up to the
// next whole one, so a restored machine delivers no send before its delay.
func TestAWaitBelowAMillisecondIsSavedAsTheNextWholeOne(t *testing.T) {
	cases := []struct{ wall, now, ready, due int64 }{
		{1000, 3000, 5300, 1003},
		{1000, 3000, 5000, 1002},
		{1000, 3000, 2000, 1000},
	}
	for _, c := range cases {
		if got := dueOn(c.wall, c.now, c.ready); got != c.due {
			t.Errorf("dueOn(%d, %d, %d) = %d, want %d", c.wall, c.now, c.ready, got, c.due)
		}
	}
}
