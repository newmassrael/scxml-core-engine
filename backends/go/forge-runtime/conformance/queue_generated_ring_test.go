// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package conformance

// The rings of ADR 0157 D3 as the queue kind's generated packages, compiled and
// used: the locked ring of a queue that many goroutines push into, which evicts
// its oldest element and can be closed (queue_conformance_locked.scxml), and the
// sequential ring of a queue one goroutine owns, which drops the newest
// (queue_conformance_sequential.scxml). What each package adds over the runtime
// is a push and a pop that answer only their own arms, and the constants of the
// document.

import (
	"strings"
	"testing"

	element "github.com/newmassrael/sce-forge-runtime/conformance/generated/queue_conformance_event"
	locked "github.com/newmassrael/sce-forge-runtime/conformance/generated/queue_conformance_locked"
	sequential "github.com/newmassrael/sce-forge-runtime/conformance/generated/queue_conformance_sequential"
	"github.com/newmassrael/sce-forge-runtime/queue"
)

// What each package states is checked when this file is compiled: a constant
// the template computes wrongly stops the build.
const _ = uint(locked.Capacity - 4)     // the locked ring's capacity is the document's: four
const _ = uint(sequential.Capacity - 3) // the sequential ring's is three

func TestTheLockedRingPackageStatesWhatTheDocumentRequiredAndWhatItGives(t *testing.T) {
	if locked.OnFull != queue.EvictOldest || locked.OnFullWord != "evict-oldest" || !locked.Closable {
		t.Fatalf("the document evicts its oldest and closes: %v %q %v", locked.OnFull, locked.OnFullWord, locked.Closable)
	}
	if locked.PushProgress != "blocking" || locked.PopProgress != "blocking" {
		t.Fatalf("the locked ring blocks on both sides: %q / %q", locked.PushProgress, locked.PopProgress)
	}
	if !strings.Contains(locked.Algorithm, "locked") {
		t.Fatalf("a shared queue that evicts and closes selects the locked ring: %q", locked.Algorithm)
	}
	if q := locked.NewQueueConformanceLocked(); q.Capacity() != locked.Capacity {
		t.Fatalf("the queue reports capacity %d, the package states %d", q.Capacity(), locked.Capacity)
	}
}

func TestTheLockedRingPackageEvictsTheOldestAndDeliversWhatItHeldAfterTheClose(t *testing.T) {
	q := locked.NewQueueConformanceLocked()
	for i := 0; i < locked.Capacity; i++ {
		if answer, _ := q.TryPush(element.MakeQueueConformanceEvent(1, uint16(i))); answer != locked.Pushed {
			t.Fatalf("push %d into a queue with room answered %d", i, answer)
		}
	}
	answer, back := q.TryPush(element.MakeQueueConformanceEvent(1, 50))
	if answer != locked.Evicted || back.Value() != 0 {
		t.Fatalf("a full queue answered %d with value %d, want Evicted with the oldest, 0", answer, back.Value())
	}
	if q.Lost() != 1 {
		t.Fatalf("Lost() = %d, want the one eviction", q.Lost())
	}
	q.Close()
	if answer, back := q.TryPush(element.MakeQueueConformanceEvent(9, 99)); answer != locked.PushClosed || back.Value() != 99 {
		t.Fatalf("a closed queue answered %d with value %d, want PushClosed with its own 99", answer, back.Value())
	}
	for _, want := range []uint16{1, 2, 3, 50} {
		got, answer := q.TryPop()
		if answer != locked.Popped || got.Value() != want {
			t.Fatalf("a closed queue popped %d (%d), want %d", got.Value(), answer, want)
		}
	}
	if _, answer := q.TryPop(); answer != locked.PopClosed {
		t.Fatalf("an empty closed queue answered %d, want PopClosed", answer)
	}
}

func TestTheLockedRingPackageRunsOverSlotsItsCallerLends(t *testing.T) {
	lent := make([]element.QueueConformanceEvent, 2)
	if _, ok := locked.NewQueueConformanceLockedOver(lent, 3); ok {
		t.Fatal("a capacity above the slots lent was taken")
	}
	q, ok := locked.NewQueueConformanceLockedOver(lent, 2)
	if !ok || q.Capacity() != 2 {
		t.Fatal("a capacity of the slots lent is a queue of that capacity")
	}
	for i := 0; i < 3; i++ {
		_, _ = q.TryPush(element.MakeQueueConformanceEvent(2, uint16(i)))
	}
	var drained []uint16
	q.Drain(func(e element.QueueConformanceEvent) { drained = append(drained, e.Value()) })
	if len(drained) != 2 || drained[0] != 1 || drained[1] != 2 {
		t.Fatalf("drained %v, want the two newest [1 2]", drained)
	}
}

func TestTheSequentialRingPackageDropsTheNewestAndCountsIt(t *testing.T) {
	if sequential.OnFull != queue.DropNewest || sequential.Closable {
		t.Fatalf("the document drops the newest and has no close: %v %v", sequential.OnFull, sequential.Closable)
	}
	if sequential.PushProgress != "wait-free" || sequential.PopProgress != "wait-free" {
		t.Fatalf("the sequential ring is wait-free on both sides: %q / %q", sequential.PushProgress, sequential.PopProgress)
	}
	q := sequential.NewQueueConformanceSequential()
	for i := 0; i < sequential.Capacity; i++ {
		if answer, _ := q.TryPush(element.MakeQueueConformanceEvent(3, uint16(i))); answer != sequential.Pushed {
			t.Fatalf("push %d into a queue with room answered %d", i, answer)
		}
	}
	answer, back := q.TryPush(element.MakeQueueConformanceEvent(3, 77))
	if answer != sequential.Dropped || back.Value() != 77 {
		t.Fatalf("a full queue answered %d with value %d, want Dropped with its own 77", answer, back.Value())
	}
	if q.Lost() != 1 {
		t.Fatalf("Lost() = %d, want the one drop", q.Lost())
	}
	for i := 0; i < sequential.Capacity; i++ {
		got, ok := q.TryPop()
		if !ok || got.Value() != uint16(i) {
			t.Fatalf("pop %d gave %d (%v)", i, got.Value(), ok)
		}
	}
	if _, ok := q.TryPop(); ok {
		t.Fatal("an emptied queue popped")
	}
}
