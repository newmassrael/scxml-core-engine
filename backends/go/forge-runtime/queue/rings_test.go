// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package queue

// The table of ADR 0157 D1 as the two rings of D3 run it (rings.go): each row
// of the table on the sequential ring and on the locked ring, and the locked
// ring on many goroutines, where every element pushed has exactly one owner.

import (
	"sort"
	"sync"
	"testing"
)

// ringUnderTest is what both rings offer, so each row is checked on both.
type ringUnderTest interface {
	Capacity() int
	TryPush(value int) (RingPush, int)
	TryPop() (int, RingPop)
	Close()
	Lost() uint64
	Drain(into func(int))
}

func eachRing(t *testing.T, capacity int, onFull OnFull, check func(t *testing.T, q ringUnderTest)) {
	t.Helper()
	t.Run("sequential", func(t *testing.T) { check(t, NewSequentialRing[int](capacity, onFull)) })
	t.Run("locked", func(t *testing.T) { check(t, NewLockedRing[int](capacity, onFull)) })
}

func pushAll(t *testing.T, q ringUnderTest, values ...int) {
	t.Helper()
	for _, value := range values {
		if answer, _ := q.TryPush(value); answer != RingPushed {
			t.Fatalf("push %d into a queue with room answered %d", value, answer)
		}
	}
}

func popAll(q ringUnderTest) []int {
	var popped []int
	for {
		value, answer := q.TryPop()
		if answer != RingPopped {
			return popped
		}
		popped = append(popped, value)
	}
}

func sameInts(a, b []int) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range a {
		if a[i] != b[i] {
			return false
		}
	}
	return true
}

func TestARefusingRingHandsTheValueBackWhenFull(t *testing.T) {
	eachRing(t, 2, Refuse, func(t *testing.T, q ringUnderTest) {
		pushAll(t, q, 1, 2)
		if answer, back := q.TryPush(3); answer != RingFull || back != 3 {
			t.Fatalf("a full refusing queue answered %d with %d, want RingFull with 3", answer, back)
		}
		if q.Lost() != 0 {
			t.Fatalf("a refusing queue lost %d", q.Lost())
		}
		if got := popAll(q); !sameInts(got, []int{1, 2}) {
			t.Fatalf("popped %v, want [1 2]", got)
		}
	})
}

func TestADroppingRingHandsTheNewValueBackAndCountsIt(t *testing.T) {
	eachRing(t, 2, DropNewest, func(t *testing.T, q ringUnderTest) {
		pushAll(t, q, 1, 2)
		if answer, back := q.TryPush(3); answer != RingDropped || back != 3 {
			t.Fatalf("a full dropping queue answered %d with %d, want RingDropped with 3", answer, back)
		}
		if q.Lost() != 1 {
			t.Fatalf("lost = %d, want 1", q.Lost())
		}
		if got := popAll(q); !sameInts(got, []int{1, 2}) {
			t.Fatalf("popped %v, want [1 2]", got)
		}
	})
}

func TestAnEvictingRingHandsTheOldestBackAndCountsIt(t *testing.T) {
	eachRing(t, 2, EvictOldest, func(t *testing.T, q ringUnderTest) {
		pushAll(t, q, 1, 2)
		for value, oldest := 3, 1; value <= 11; value, oldest = value+1, oldest+1 {
			if answer, back := q.TryPush(value); answer != RingEvicted || back != oldest {
				t.Fatalf("push %d answered %d with %d, want RingEvicted with %d", value, answer, back, oldest)
			}
		}
		if q.Lost() != 9 {
			t.Fatalf("lost = %d, want 9", q.Lost())
		}
		if got := popAll(q); !sameInts(got, []int{10, 11}) {
			t.Fatalf("popped %v, want the two newest [10 11]", got)
		}
	})
}

func TestAnEvictingRingOverLentSlotsWrapsAtItsCapacity(t *testing.T) {
	q, ok := NewLockedRingOver(make([]int, 4), 2, EvictOldest)
	if !ok {
		t.Fatal("a capacity of two over four slots is a queue")
	}
	pushAll(t, q, 1, 2)
	for value := 3; value <= 9; value++ {
		if answer, back := q.TryPush(value); answer != RingEvicted || back != value-2 {
			t.Fatalf("push %d answered %d with %d", value, answer, back)
		}
	}
	if got := popAll(q); !sameInts(got, []int{8, 9}) {
		t.Fatalf("popped %v, want [8 9]", got)
	}
}

func TestAClosedRingDeliversWhatItHeldAndThenAnswersClosed(t *testing.T) {
	eachRing(t, 3, Refuse, func(t *testing.T, q ringUnderTest) {
		pushAll(t, q, 1, 2)
		q.Close()
		q.Close()
		if answer, back := q.TryPush(3); answer != RingClosed || back != 3 {
			t.Fatalf("a closed queue answered %d with %d, want RingClosed with 3", answer, back)
		}
		for _, want := range []int{1, 2} {
			if value, answer := q.TryPop(); answer != RingPopped || value != want {
				t.Fatalf("a closed queue popped %d (%d), want %d", value, answer, want)
			}
		}
		for i := 0; i < 2; i++ {
			if _, answer := q.TryPop(); answer != RingPopClosed {
				t.Fatalf("an empty closed queue answered %d, want RingPopClosed", answer)
			}
		}
	})
}

func TestAnOpenRingThatHoldsNothingAnswersEmpty(t *testing.T) {
	eachRing(t, 1, Refuse, func(t *testing.T, q ringUnderTest) {
		if _, answer := q.TryPop(); answer != RingEmpty {
			t.Fatalf("an empty open queue answered %d, want RingEmpty", answer)
		}
	})
}

func TestADrainHandsBackWhatTheRingHeldOldestFirst(t *testing.T) {
	eachRing(t, 3, EvictOldest, func(t *testing.T, q ringUnderTest) {
		pushAll(t, q, 1, 2, 3)
		if answer, _ := q.TryPush(4); answer != RingEvicted {
			t.Fatalf("a full evicting queue answered %d", answer)
		}
		var drained []int
		q.Drain(func(value int) { drained = append(drained, value) })
		if !sameInts(drained, []int{2, 3, 4}) {
			t.Fatalf("drained %v, want [2 3 4]", drained)
		}
		if _, answer := q.TryPop(); answer != RingEmpty {
			t.Fatalf("a drained queue answered %d, want RingEmpty", answer)
		}
	})
}

func TestACapacityOutsideTheLentSlotsIsRefused(t *testing.T) {
	for _, capacity := range []int{0, 3} {
		if _, ok := NewSequentialRingOver(make([]int, 2), capacity, Refuse); ok {
			t.Fatalf("a capacity of %d over two slots was taken", capacity)
		}
		if _, ok := NewLockedRingOver(make([]int, 2), capacity, Refuse); ok {
			t.Fatalf("a capacity of %d over two slots was taken", capacity)
		}
	}
}

func TestTheLossCountSaturates(t *testing.T) {
	table, _ := newRingTable(make([]int, 1), 1, DropNewest)
	table.lost = ^uint64(0) - 1
	table.push(1)
	table.push(2)
	table.push(3)
	if table.lost != ^uint64(0) {
		t.Fatalf("lost = %d, want the largest count", table.lost)
	}
}

// Producers evict into a locked ring while a consumer pops until the close:
// every value pushed is popped, evicted back to its producer, handed back by
// the close or drained, exactly once, and Lost counts every eviction.
func TestTheLockedRingGivesEveryValueOneOwnerOnManyGoroutines(t *testing.T) {
	const producers, perProducer = 3, 2000
	q := NewLockedRing[int](2, EvictOldest)
	var wg sync.WaitGroup
	owners := make([][]int, producers)
	evictions := make([]int, producers)
	for who := 0; who < producers; who++ {
		wg.Add(1)
		go func(who int) {
			defer wg.Done()
			for k := 0; k < perProducer; k++ {
				switch answer, back := q.TryPush(who*perProducer + k); answer {
				case RingEvicted:
					owners[who] = append(owners[who], back)
					evictions[who]++
				case RingClosed:
					owners[who] = append(owners[who], back)
				case RingPushed:
				default:
					t.Errorf("an evicting queue answered %d", answer)
				}
			}
		}(who)
	}
	done := make(chan []int)
	go func() {
		var popped []int
		for {
			value, answer := q.TryPop()
			switch answer {
			case RingPopped:
				popped = append(popped, value)
			case RingPopClosed:
				done <- popped
				return
			}
		}
	}()
	wg.Wait()
	lost := q.Lost()
	q.Close()
	all := <-done
	q.Drain(func(value int) { all = append(all, value) })
	evicted := 0
	for who := 0; who < producers; who++ {
		all = append(all, owners[who]...)
		evicted += evictions[who]
	}
	if lost != uint64(evicted) {
		t.Fatalf("lost = %d, the producers were handed %d evictions", lost, evicted)
	}
	sort.Ints(all)
	if len(all) != producers*perProducer {
		t.Fatalf("%d values have an owner, want %d", len(all), producers*perProducer)
	}
	for i, value := range all {
		if value != i {
			t.Fatalf("value %d has no owner or two", i)
		}
	}
}
