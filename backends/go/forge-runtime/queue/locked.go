// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package queue

import "sync"

// LockedRing is the `bounded` row of a `shared` queue that drops, evicts or
// closes (ADR 0157 D3): the table of rings.go under one mutex, for any number
// of producers and consumers. Every operation is one step of the table inside
// one critical section, so each is linearizable at the section, a read of Lost
// included, and nothing but the table runs under the lock. Progress is
// `blocking` on both sides: a holder stopped inside the section stops the
// others.
type LockedRing[T any] struct {
	lock  sync.Mutex
	table ringTable[T]
}

// NewLockedRing returns an empty queue of capacity elements over slots of its
// own. It panics when capacity is below one.
func NewLockedRing[T any](capacity int, onFull OnFull) *LockedRing[T] {
	if capacity < 1 {
		panic("queue: a queue's capacity must be at least one element")
	}
	q, _ := NewLockedRingOver(make([]T, capacity), capacity, onFull)
	return q
}

// NewLockedRingOver returns an empty queue over the slots its caller lends,
// holding up to capacity elements, or false when capacity is not from one to
// len(slots). The queue never grows into more.
func NewLockedRingOver[T any](slots []T, capacity int, onFull OnFull) (*LockedRing[T], bool) {
	table, ok := newRingTable(slots, capacity, onFull)
	if !ok {
		return nil, false
	}
	return &LockedRing[T]{table: table}, true
}

// Capacity is the most elements the queue holds.
func (q *LockedRing[T]) Capacity() int { return q.table.capacity }

// TryPush is D1's push(v): the answer, and the element handed back (the push's
// own, or the oldest on an eviction; the zero value when nothing is).
func (q *LockedRing[T]) TryPush(value T) (RingPush, T) {
	q.lock.Lock()
	defer q.lock.Unlock()
	return q.table.push(value)
}

// TryPop is D1's pop().
func (q *LockedRing[T]) TryPop() (T, RingPop) {
	q.lock.Lock()
	defer q.lock.Unlock()
	return q.table.pop()
}

// Close is D1's close(): every later push is handed back, and pops deliver what
// the queue held before they answer RingPopClosed. A second close changes
// nothing.
func (q *LockedRing[T]) Close() {
	q.lock.Lock()
	defer q.lock.Unlock()
	q.table.closed = true
}

// Lost is how many elements the queue dropped or evicted, saturating, read in
// the section like every other operation.
func (q *LockedRing[T]) Lost() uint64 {
	q.lock.Lock()
	defer q.lock.Unlock()
	return q.table.lost
}

// Drain is D1's drain(): every element still held, oldest first, handed to
// into; the queue is empty after it. into runs outside the lock, so it may use
// the queue.
func (q *LockedRing[T]) Drain(into func(T)) {
	q.lock.Lock()
	held := make([]T, 0, q.table.length)
	q.table.drain(func(value T) { held = append(held, value) })
	q.lock.Unlock()
	for _, value := range held {
		into(value)
	}
}
