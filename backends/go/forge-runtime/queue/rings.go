// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package queue

// The table ADR 0157 D1 gives a bounded FIFO that declares what it does when
// full, run over one slice of slots: the full policies, the close, the count of
// what was lost and the drain. The two rows of ADR 0157 D3 run it, the
// sequential ring in one goroutine and the locked ring under one mutex
// (sequential.go, locked.go); the table is written once, here.
//
// An element the queue does not deliver goes back to the push that lost it: a
// refused or dropped push hands its own element back, an evicting push hands
// back the oldest, and a push into a closed queue hands its element back. The
// queue disposes of nothing.

// OnFull is what a push into a full queue does (`<sce:on-full>`).
type OnFull uint8

const (
	// Refuse refuses the push, which keeps its element (`refuse`).
	Refuse OnFull = iota
	// DropNewest hands the push's own element back and counts it lost
	// (`drop-newest`).
	DropNewest
	// EvictOldest takes the push's element, hands the oldest element back and
	// counts it lost (`evict-oldest`).
	EvictOldest
)

// RingPush is what a push into a ring answers. A queue answers only the arms
// its policy and its close can produce.
type RingPush uint8

const (
	// RingPushed means the queue took the element.
	RingPushed RingPush = iota
	// RingFull means the queue was full and refused the push; the element
	// handed back is the push's own.
	RingFull
	// RingDropped means the queue was full and dropped the push's element,
	// which is handed back and counted lost.
	RingDropped
	// RingEvicted means the queue was full, took the push's element and evicted
	// the oldest, which is handed back and counted lost.
	RingEvicted
	// RingClosed means the queue was closed; the element handed back is the
	// push's own.
	RingClosed
)

// RingPop is what a pop of a ring answers.
type RingPop uint8

const (
	// RingPopped means the oldest element left the queue.
	RingPopped RingPop = iota
	// RingEmpty means the queue held nothing and was not closed.
	RingEmpty
	// RingPopClosed means the queue held nothing and was closed: no push can
	// add to it, so every later pop answers the same.
	RingPopClosed
)

// ringTable is D1's state over a slice of slots: the elements are the length
// slots from start, wrapping at the end of the slice.
type ringTable[T any] struct {
	slots    []T
	start    int
	length   int
	capacity int
	lost     uint64
	closed   bool
	onFull   OnFull
}

// newRingTable is an empty queue over slots holding at most capacity
// elements, or false when capacity is not from one to the slots given.
func newRingTable[T any](slots []T, capacity int, onFull OnFull) (ringTable[T], bool) {
	if capacity < 1 || capacity > len(slots) {
		return ringTable[T]{}, false
	}
	return ringTable[T]{slots: slots, capacity: capacity, onFull: onFull}, true
}

// at is the slot offset places after the oldest element's. start and offset
// are each below the slot count, so one subtraction wraps it.
func (r *ringTable[T]) at(offset int) int {
	slot := r.start + offset
	if slot >= len(r.slots) {
		slot -= len(r.slots)
	}
	return slot
}

// countLoss counts one element lost, saturating.
func (r *ringTable[T]) countLoss() {
	if r.lost != ^uint64(0) {
		r.lost++
	}
}

// push is D1's push(v): the answer and the element handed back, which is the
// zero value when the queue took the push's element and kept nothing back.
func (r *ringTable[T]) push(value T) (RingPush, T) {
	var none T
	if r.closed {
		return RingClosed, value
	}
	if r.length < r.capacity {
		r.slots[r.at(r.length)] = value
		r.length++
		return RingPushed, none
	}
	switch r.onFull {
	case DropNewest:
		r.countLoss()
		return RingDropped, value
	case EvictOldest:
		// The oldest leaves, the new element takes the slot after the newest
		// and the start moves on by one, so no other element is moved. At a
		// capacity of every slot that slot is the oldest one's own, read first.
		oldest := r.slots[r.start]
		r.slots[r.at(r.length)] = value
		r.start = r.at(1)
		r.countLoss()
		return RingEvicted, oldest
	default:
		return RingFull, value
	}
}

// pop is D1's pop(): the oldest element, or what the close says of an empty
// queue. The slot is cleared, so the queue keeps no reference to an element
// that has left it.
func (r *ringTable[T]) pop() (T, RingPop) {
	var none T
	if r.length == 0 {
		if r.closed {
			return none, RingPopClosed
		}
		return none, RingEmpty
	}
	value := r.slots[r.start]
	r.slots[r.start] = none
	r.start = r.at(1)
	r.length--
	return value, RingPopped
}

// drain hands every element still held to into, oldest first, and leaves the
// queue empty: D1's teardown.
func (r *ringTable[T]) drain(into func(T)) {
	for r.length > 0 {
		value, _ := r.pop()
		into(value)
	}
}
