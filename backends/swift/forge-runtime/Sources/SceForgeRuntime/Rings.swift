// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The table ADR 0157 D1 gives a bounded FIFO that declares what it does when full, run over one run of
// slots: the full policies, the close, the count of what was lost and the drain. The two rows of ADR 0157
// D3 run it: `SequentialRing` in the one context that owns the queue, with no lock (it is not `Sendable`,
// so the compiler keeps it in that context), and `LockedRing` under one `Mutex`, for any number of
// threads. The table is written once, here.
//
// An element the queue does not deliver goes back to the push that lost it: a refused, dropped or
// closed-out push answers its own element, and an evicting push answers the oldest. The queue disposes of
// nothing.

import Synchronization

/// What a push into a full queue does (`<sce:on-full>`).
public enum QueueOnFull: Equatable, Sendable {
    /// The push is refused and hands its element back (`refuse`).
    case refuse

    /// The push's element is dropped, handed back and counted lost (`drop-newest`).
    case dropNewest

    /// The push's element is taken; the oldest is evicted, handed back and counted lost (`evict-oldest`).
    case evictOldest
}

/// What a push into a ring answers. A queue answers only the cases its policy and close produce.
public enum RingPush<Element> {
    /// The queue took the element.
    case pushed

    /// The queue was full and refused the push, whose element is handed back.
    case full(Element)

    /// The queue was full and dropped the push's element, handed back and counted lost.
    case dropped(Element)

    /// The queue was full, took the push's element and evicted the oldest, handed back and counted lost.
    case evicted(Element)

    /// The queue was closed, and the push's element is handed back.
    case closed(Element)
}

extension RingPush: Equatable where Element: Equatable {}
extension RingPush: Sendable where Element: Sendable {}

/// What a pop of a ring answers.
public enum RingPop<Element> {
    /// The oldest element left the queue.
    case popped(Element)

    /// The queue held nothing and was not closed.
    case empty

    /// The queue held nothing and was closed: every later pop answers the same.
    case closed
}

extension RingPop: Equatable where Element: Equatable {}
extension RingPop: Sendable where Element: Sendable {}

/// D1's state over a run of slots: the elements are the `length` slots from `start`, wrapping at the end
/// of the run. Noncopyable, so the one table a queue has is the only owner of its slots.
struct RingTable<Element>: ~Copyable {
    private let slots: UnsafeMutableBufferPointer<Element?>
    /// Whether the slots were allocated here, and so are given back here.
    private let owned: Bool
    let capacity: Int
    private let onFull: QueueOnFull
    private var start = 0
    private(set) var length = 0
    /// The elements lost, saturating at the largest count.
    private(set) var lost: UInt64 = 0
    var closed = false

    /// Whether a queue of `capacity` elements fits `slotCount` slots.
    static func fits(_ capacity: Int, _ slotCount: Int) -> Bool {
        capacity >= 1 && capacity <= slotCount
    }

    /// An empty table over `capacity` slots of its own.
    init(capacity: Int, onFull: QueueOnFull) {
        precondition(capacity >= 1, "a queue's capacity must be at least one element")
        let storage = UnsafeMutableBufferPointer<Element?>.allocate(capacity: capacity)
        storage.initialize(repeating: nil)
        self.slots = storage
        self.owned = true
        self.capacity = capacity
        self.onFull = onFull
    }

    /// An empty table over initialized slots a caller lends; `fits` holds.
    init(lending slots: UnsafeMutableBufferPointer<Element?>, capacity: Int, onFull: QueueOnFull) {
        precondition(Self.fits(capacity, slots.count), "a queue's capacity must be from one to the slots lent")
        for index in slots.indices {
            slots[index] = nil
        }
        self.slots = slots
        self.owned = false
        self.capacity = capacity
        self.onFull = onFull
    }

    deinit {
        if owned {
            slots.deinitialize()
            slots.deallocate()
        } else {
            // What the queue still holds ends with it; the slots stay the caller's, initialized.
            for index in slots.indices {
                slots[index] = nil
            }
        }
    }

    /// The slot `offset` places after the oldest element's, with no sum that can overflow.
    private func at(_ offset: Int) -> Int {
        let toEnd = slots.count - start
        return offset >= toEnd ? offset - toEnd : start + offset
    }

    private mutating func countLoss() {
        if lost != UInt64.max {
            lost += 1
        }
    }

    /// Moves the oldest element out of its slot.
    private mutating func takeOldest() -> Element {
        guard let value = slots[start] else {
            preconditionFailure("the slot of the oldest element held nothing")
        }
        slots[start] = nil
        start = at(1)
        return value
    }

    /// D1's push(v).
    mutating func push(_ value: Element) -> RingPush<Element> {
        if closed {
            return .closed(value)
        }
        if length < capacity {
            slots[at(length)] = value
            length += 1
            return .pushed
        }
        switch onFull {
        case .refuse:
            return .full(value)
        case .dropNewest:
            countLoss()
            return .dropped(value)
        case .evictOldest:
            // The oldest leaves, the new element takes the slot after the newest and the start moves on
            // by one, so no other element is moved. At a capacity of every slot that slot is the oldest
            // one's own, emptied first.
            let oldest = takeOldest()
            slots[at(length - 1)] = value
            countLoss()
            return .evicted(oldest)
        }
    }

    /// D1's pop(). The slot is cleared, so the queue keeps no copy of an element that left it.
    mutating func pop() -> RingPop<Element> {
        guard length > 0 else {
            return closed ? .closed : .empty
        }
        length -= 1
        return .popped(takeOldest())
    }

    /// D1's drain(): every element still held, oldest first; the queue is empty after it.
    mutating func drain() -> [Element] {
        var held: [Element] = []
        held.reserveCapacity(length)
        while length > 0 {
            length -= 1
            held.append(takeOldest())
        }
        return held
    }
}

/// The `bounded` row of an `owner` queue (ADR 0157 D3): the table run in the one context that owns the
/// queue (`<sce:sharing>owner</sce:sharing>`), with no lock and no atomic access, wait-free on both sides.
/// It is not `Sendable`, so the compiler keeps it in that context.
public final class SequentialRing<Element> {
    private var table: RingTable<Element>

    /// An empty queue of `capacity` elements over slots of its own. Stops the program for a capacity
    /// below one.
    public init(capacity: Int, onFull: QueueOnFull) {
        table = RingTable(capacity: capacity, onFull: onFull)
    }

    /// An empty queue over initialized slots its caller lends, holding up to `capacity` elements, or nil
    /// when `capacity` is not from one to `slots.count`. The slots must outlive the queue.
    public init?(over slots: UnsafeMutableBufferPointer<Element?>, capacity: Int, onFull: QueueOnFull) {
        guard RingTable<Element>.fits(capacity, slots.count) else {
            return nil
        }
        table = RingTable(lending: slots, capacity: capacity, onFull: onFull)
    }

    /// The most elements the queue holds.
    public var capacity: Int { table.capacity }

    /// D1's push(v).
    public func tryPush(_ value: Element) -> RingPush<Element> { table.push(value) }

    /// D1's pop().
    public func tryPop() -> RingPop<Element> { table.pop() }

    /// D1's close(): every later push answers `.closed`. A second close changes nothing.
    public func close() { table.closed = true }

    /// How many elements the queue dropped or evicted, saturating.
    public func lost() -> UInt64 { table.lost }

    /// D1's drain(): every element still held, oldest first.
    public func drain() -> [Element] { table.drain() }
}

/// The `bounded` row of a `shared` queue that drops, evicts or closes (ADR 0157 D3): the table under one
/// `Mutex`, for any number of threads. Every operation is one step of the table inside one critical
/// section, a read of `lost()` included, and nothing but the table runs under the lock. Progress is
/// `blocking` on both sides.
///
/// It holds its own slots. A run of slots a caller lends is raw memory the caller frees after the queue,
/// which a queue shared between threads cannot be handed safely, so lent slots are the sequential ring's.
public final class LockedRing<Element: Sendable>: Sendable {
    private let state: Mutex<RingTable<Element>>

    /// The most elements the queue holds.
    public let capacity: Int

    /// An empty queue of `capacity` elements over slots of its own. Stops the program for a capacity
    /// below one.
    public init(capacity: Int, onFull: QueueOnFull) {
        state = Mutex(RingTable(capacity: capacity, onFull: onFull))
        self.capacity = capacity
    }

    /// D1's push(v).
    public func tryPush(_ value: Element) -> RingPush<Element> {
        state.withLock { $0.push(value) }
    }

    /// D1's pop().
    public func tryPop() -> RingPop<Element> {
        state.withLock { $0.pop() }
    }

    /// D1's close(): every later push answers `.closed`. A second close changes nothing.
    public func close() {
        state.withLock { $0.closed = true }
    }

    /// How many elements the queue dropped or evicted, saturating, read under the lock.
    public func lost() -> UInt64 {
        state.withLock { $0.lost }
    }

    /// D1's drain(): every element still held, oldest first.
    public func drain() -> [Element] {
        state.withLock { $0.drain() }
    }
}
