// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Foundation
import Synchronization
import Testing

@testable import SceForgeRuntime

// The table of ADR 0157 D1 as the two rings of D3 run it (Rings.swift): each row of the table on the
// sequential ring and on the locked ring, the lent slots, and the locked ring on many threads, where every
// element pushed has exactly one owner.

/// What both rings offer, so each row is checked on both.
private struct RingUnderTest {
    let tryPush: (Int) -> RingPush<Int>
    let tryPop: () -> RingPop<Int>
    let close: () -> Void
    let lost: () -> UInt64
    let drain: () -> [Int]
}

private func eachRing(_ capacity: Int, _ onFull: QueueOnFull) -> [RingUnderTest] {
    let sequential = SequentialRing<Int>(capacity: capacity, onFull: onFull)
    let locked = LockedRing<Int>(capacity: capacity, onFull: onFull)
    return [
        RingUnderTest(
            tryPush: sequential.tryPush, tryPop: sequential.tryPop, close: sequential.close,
            lost: sequential.lost, drain: sequential.drain),
        RingUnderTest(
            tryPush: locked.tryPush, tryPop: locked.tryPop, close: locked.close, lost: locked.lost,
            drain: locked.drain),
    ]
}

private func popAll(_ ring: RingUnderTest) -> [Int] {
    var popped: [Int] = []
    while case .popped(let value) = ring.tryPop() {
        popped.append(value)
    }
    return popped
}

@Test func aRefusingRingHandsTheValueBackWhenFull() {
    for ring in eachRing(2, .refuse) {
        #expect(ring.tryPush(1) == .pushed)
        #expect(ring.tryPush(2) == .pushed)
        #expect(ring.tryPush(3) == .full(3))
        #expect(ring.lost() == 0)
        #expect(popAll(ring) == [1, 2])
    }
}

@Test func aDroppingRingHandsTheNewValueBackAndCountsIt() {
    for ring in eachRing(2, .dropNewest) {
        #expect(ring.tryPush(1) == .pushed)
        #expect(ring.tryPush(2) == .pushed)
        #expect(ring.tryPush(3) == .dropped(3))
        #expect(ring.lost() == 1)
        #expect(popAll(ring) == [1, 2])
    }
}

@Test func anEvictingRingHandsTheOldestBackAndCountsIt() {
    for ring in eachRing(2, .evictOldest) {
        #expect(ring.tryPush(1) == .pushed)
        #expect(ring.tryPush(2) == .pushed)
        for value in 3...11 {
            #expect(ring.tryPush(value) == .evicted(value - 2))
        }
        #expect(ring.lost() == 9)
        #expect(popAll(ring) == [10, 11])
    }
}

@Test func anEvictingRingOverLentSlotsWrapsAtItsCapacity() {
    let slots = UnsafeMutableBufferPointer<Int?>.allocate(capacity: 4)
    slots.initialize(repeating: nil)
    defer {
        slots.deinitialize()
        slots.deallocate()
    }
    // The ring ends inside this block, before the slots it was lent are freed.
    do {
        let ring = SequentialRing<Int>(over: slots, capacity: 2, onFull: .evictOldest)!
        #expect(ring.tryPush(1) == .pushed)
        #expect(ring.tryPush(2) == .pushed)
        for value in 3...9 {
            #expect(ring.tryPush(value) == .evicted(value - 2))
        }
        #expect(ring.drain() == [8, 9])
    }
}

@Test func aClosedRingDeliversWhatItHeldAndThenAnswersClosed() {
    for ring in eachRing(3, .refuse) {
        #expect(ring.tryPush(1) == .pushed)
        #expect(ring.tryPush(2) == .pushed)
        ring.close()
        ring.close()
        #expect(ring.tryPush(3) == .closed(3))
        #expect(ring.tryPop() == .popped(1))
        #expect(ring.tryPop() == .popped(2))
        #expect(ring.tryPop() == .closed)
        #expect(ring.tryPop() == .closed)
    }
}

@Test func anOpenRingThatHoldsNothingAnswersEmpty() {
    for ring in eachRing(1, .refuse) {
        #expect(ring.tryPop() == .empty)
    }
}

@Test func aDrainHandsBackWhatTheRingHeldOldestFirst() {
    for ring in eachRing(3, .evictOldest) {
        for value in 1...3 {
            #expect(ring.tryPush(value) == .pushed)
        }
        #expect(ring.tryPush(4) == .evicted(1))
        #expect(ring.drain() == [2, 3, 4])
        #expect(ring.tryPop() == .empty)
    }
}

@Test func aCapacityOutsideTheLentSlotsIsRefused() {
    let slots = UnsafeMutableBufferPointer<Int?>.allocate(capacity: 2)
    slots.initialize(repeating: nil)
    defer {
        slots.deinitialize()
        slots.deallocate()
    }
    for capacity in [0, 3] {
        #expect(SequentialRing<Int>(over: slots, capacity: capacity, onFull: .refuse) == nil)
    }
}

/// What the threads were handed back, gathered for the test thread.
private final class Owners: Sendable {
    let values = Mutex<[Int]>([])
    let evictions = Atomic<Int>(0)
    let consumerDone = Atomic<Bool>(false)
}

@Test func theLockedRingGivesEveryValueOneOwnerOnManyThreads() {
    let producers = 3
    let perProducer = 2000
    let ring = LockedRing<Int>(capacity: 2, onFull: .evictOldest)
    let owners = Owners()
    let pushing = (0..<producers).map { who in
        Thread {
            for k in 0..<perProducer {
                switch ring.tryPush(who * perProducer + k) {
                case .pushed:
                    break
                case .evicted(let oldest):
                    owners.values.withLock { $0.append(oldest) }
                    owners.evictions.add(1, ordering: .relaxed)
                default:
                    owners.values.withLock { $0.append(-1) }
                }
            }
        }
    }
    for thread in pushing {
        thread.start()
    }
    let consumer = Thread {
        while true {
            switch ring.tryPop() {
            case .popped(let value):
                owners.values.withLock { $0.append(value) }
            case .empty:
                continue
            case .closed:
                owners.consumerDone.store(true, ordering: .releasing)
                return
            }
        }
    }
    consumer.start()
    while pushing.contains(where: { !$0.isFinished }) {
        Thread.sleep(forTimeInterval: 0.001)
    }
    let lost = ring.lost()
    ring.close()
    while !owners.consumerDone.load(ordering: .acquiring) {
        Thread.sleep(forTimeInterval: 0.001)
    }
    let drained = ring.drain()
    let all = owners.values.withLock { $0 } + drained
    #expect(lost == UInt64(owners.evictions.load(ordering: .relaxed)))
    #expect(all.sorted() == Array(0..<(producers * perProducer)))
}
