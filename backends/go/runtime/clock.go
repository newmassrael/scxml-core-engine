// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package sce

import (
	"math"
	"time"
)

// SceClock is the source of "now" behind every <send delay> an Engine arms and
// every due judgement its Tick makes.
//
// §scxml-6.2.2 says a delay "indicates how long the processor should wait
// before dispatching the message", and says nothing about where the processor
// reads the time from. Leaving that hardwired to the wall answers a question
// the spec left to the host, and answers it the one way that cannot be
// reproduced: a host descheduled between two statements of the same <onentry>
// gets two different readings for one instant, and the deadlines it computes
// from them can order the sends differently on every run.
//
// So the reading is a seam, not a constant. MonotonicClock is the default and
// is what a production host wants; ManualClock hands the clock to the host
// outright, which is what a simulation, a replay, a discrete-event scheduler
// and a deterministic test all want. Both are runtime types on the shipped
// surface — a consumer can install either, or write a third.
//
// Every reading is microseconds, the unit a delay is read to (ParseDelayToUs),
// so a deadline is the delay itself added to the reading and a delay below a
// millisecond is waited to its microsecond. A clock whose own source is
// coarser answers its readings in microseconds all the same; a deadline
// between two of its steps is reached at the later one, never before it.
type SceClock interface {
	// ElapsedUs reports microseconds since this clock's origin.
	//
	// Must be non-decreasing: the scheduler compares readings taken at
	// different moments, and a reading that went backwards would make an entry
	// that was due stop being due.
	ElapsedUs() int64
}

// MonotonicClock is the default SceClock — Go's monotonic reading of the
// host's clock, measured from the moment this clock was constructed.
//
// This is what an engine gets when nothing else is installed, and what a
// production host running against real time should keep. time.Since carries
// Go's monotonic component, so it is unaffected by wall-clock adjustments.
type MonotonicClock struct {
	origin time.Time
}

// NewMonotonicClock returns a MonotonicClock whose origin is now.
func NewMonotonicClock() *MonotonicClock {
	return &MonotonicClock{origin: time.Now()}
}

// ElapsedUs implements SceClock.
func (c *MonotonicClock) ElapsedUs() int64 {
	return int64(time.Since(c.origin) / time.Microsecond)
}

// ManualClock is a SceClock the host moves by hand.
//
// Time advances only when AdvanceUs is called, so a machine driven through one of
// these reaches the same configuration on every run regardless of what else the
// machine it runs on is doing. That is what makes it the right clock for a
// simulation, for replaying a recorded trace at a speed of the host's choosing,
// and for a test that wants a verdict about the engine rather than about the
// load on the build machine.
//
// Install it before Engine.Initialize, and drive the machine with
// Engine.AdvanceTimeUs rather than calling AdvanceUs directly — the engine's
// entry point moves this clock and then runs whatever that made due, which is
// the whole of the contract.
//
// One instance may be shared by several engines, so a parent and the sessions
// it invokes read the same absolute time (§scxml-6.4).
type ManualClock struct {
	nowUs int64
}

// NewManualClock returns a ManualClock reading startUs microseconds.
//
// Panics on a negative origin: ElapsedUs is required to be non-decreasing and
// the scheduler's deadlines are computed by addition, so a negative origin is a
// caller error rather than a coordinate choice.
func NewManualClock(startUs int64) *ManualClock {
	if startUs < 0 {
		panic("sce: ManualClock origin must not be negative")
	}
	return &ManualClock{nowUs: startUs}
}

// ElapsedUs implements SceClock.
func (c *ManualClock) ElapsedUs() int64 {
	return c.nowUs
}

// AdvanceUs moves this clock forward by us microseconds, and holds it at the
// latest reading an int64 carries where the sum would pass it.
//
// Rejects a negative delta rather than accepting it: SceClock.ElapsedUs is
// required to be non-decreasing, and a clock that went backwards would un-due
// an entry the scheduler had already judged ready.
func (c *ManualClock) AdvanceUs(us int64) {
	if us < 0 {
		panic("sce: ManualClock.AdvanceUs requires a non-negative delta")
	}
	c.nowUs = saturatingAdd(c.nowUs, us)
}

// msToUs is a non-negative count of milliseconds in the microseconds every
// reading of a SceClock is, held at MaxInt64 where the product would pass it.
func msToUs(ms int64) int64 {
	if ms > math.MaxInt64/1000 {
		return math.MaxInt64
	}
	return ms * 1000
}

// usToMsCeil is a non-negative wait of us microseconds in whole milliseconds,
// rounded up: a wait a host sleeps or saves by the millisecond is then never
// shorter than the one it stands for, so nothing it wakes for is early.
func usToMsCeil(us int64) int64 {
	ms := us / 1000
	if us%1000 != 0 {
		ms++
	}
	return ms
}
