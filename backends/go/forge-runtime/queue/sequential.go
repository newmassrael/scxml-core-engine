// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package queue

// SequentialRing is the `bounded` row of an `owner` queue (ADR 0157 D3): the
// table of rings.go run in the one goroutine that owns the queue
// (`<sce:sharing>owner</sce:sharing>`), with no lock and no atomic access, and
// wait-free on both sides. Go cannot keep a value in one goroutine, so that is
// the owner's to keep; the race detector reports a second one.
type SequentialRing[T any] struct {
	table ringTable[T]
}

// NewSequentialRing returns an empty queue of capacity elements over slots of
// its own. It panics when capacity is below one.
func NewSequentialRing[T any](capacity int, onFull OnFull) *SequentialRing[T] {
	if capacity < 1 {
		panic("queue: a queue's capacity must be at least one element")
	}
	q, _ := NewSequentialRingOver(make([]T, capacity), capacity, onFull)
	return q
}

// NewSequentialRingOver returns an empty queue over the slots its caller lends,
// holding up to capacity elements, or false when capacity is not from one to
// len(slots). The queue never grows into more.
func NewSequentialRingOver[T any](slots []T, capacity int, onFull OnFull) (*SequentialRing[T], bool) {
	table, ok := newRingTable(slots, capacity, onFull)
	if !ok {
		return nil, false
	}
	return &SequentialRing[T]{table: table}, true
}

// Capacity is the most elements the queue holds.
func (q *SequentialRing[T]) Capacity() int { return q.table.capacity }

// TryPush is D1's push(v): the answer, and the element handed back (the push's
// own, or the oldest on an eviction; the zero value when nothing is).
func (q *SequentialRing[T]) TryPush(value T) (RingPush, T) { return q.table.push(value) }

// TryPop is D1's pop().
func (q *SequentialRing[T]) TryPop() (T, RingPop) { return q.table.pop() }

// Close is D1's close(): every later push is handed back, and pops deliver what
// the queue held before they answer RingPopClosed. A second close changes
// nothing.
func (q *SequentialRing[T]) Close() { q.table.closed = true }

// Lost is how many elements the queue dropped or evicted, saturating.
func (q *SequentialRing[T]) Lost() uint64 { return q.table.lost }

// Drain is D1's drain(): every element still held, oldest first, handed to
// into; the queue is empty after it.
func (q *SequentialRing[T]) Drain(into func(T)) { q.table.drain(into) }
