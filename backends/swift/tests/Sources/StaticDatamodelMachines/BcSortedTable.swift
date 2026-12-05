// SCE-GENERATED — DO NOT EDIT
// source-hash: cdb47187c4a9ef9450b0627f76d06e01e6f899c7aeae932ec5fbb68d41773609
// source: bc_entry.scxml
// source: bc_indexed_table.scxml
// source: bc_recent_table.scxml
// source: bc_sorted_table.scxml
// source: bc_window_table.scxml
// SCE-MAP: bc_sorted_table.scxml:5 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="bounded-collection")
// Runtime: self-contained — Swift stdlib only
// Do not edit — regenerate from the source SCXML file.
//
// SCE Protocol-Synthesis RFC (section synth-5-L) bounded-collection: a typed container of a fixed capacity
// whose occupancy varies at run time. The storage is `[Element?]` slots, an occupancy array and a
// 64-bit generation per slot; a handle is SCE's one generational index (docs/adr/0154 as accepted,
// item 3 of its amendment), the slot's number and its generation, the two values every other backend's
// handle holds, so a stale handle (one whose slot was removed and reused) is refused and not
// followed. A slot whose generation would reach the retired one is retired: it is never taken again
// and counts as taken toward the capacity. The collection is a value: a copy holds its own slots.
//
// Operations contract: insert / remove / get / getBySlot / findByIndex (if index-by is set) /
// iteration (`Sequence`) / len / capacity.
//
// Walk: `firstSlot()` and `nextSlot(after:)` name the occupied slots in the order the collection is
// walked, and `walk()`, iteration and an algorithm's `<sce:foreach>` over the collection follow them.
// The collection keeps that order as an intrusive doubly linked list over the slots (docs/adr/0154,
// item 7 of its amendment), each slot holding the slot just before and just after it; a remove or an
// eviction unlinks its slot in O(1).
// Under `<sce:ordering>sorted-by(index-by)</sce:ordering>` that is the ascending order of
// `callback_id`: an insert links its slot after the last slot whose key is not above its own, found
// by a search back from the tail, O(n) in the entries held, which the capacity bounds, and O(1) for
// keys inserted in ascending order; entries of equal keys are walked in the order they were inserted in.
// No count orders the slots, so nothing can wrap, and a retired slot is never filled, so it is never
// linked. The same rule as the Rust runtime's `SlotOrder` and the C11 runtime's `sce/slot_order.h`.

/// The generation of a retired slot, which no entry ever has: a slot freed at the generation before
/// it is retired, never taken again.
private let BcSortedTableGenerationRetired: UInt64 = .max

/// The name of an entry of `BcSortedTable`: its slot's number and the generation the slot had when the
/// entry was put in it. A slot's generation moves on each time its entry is removed or evicted, so a
/// handle taken before the removal finds nothing.
public struct BcSortedTableHandle: Hashable, Sendable {
    /// The slot's number, from 0.
    public let slot: UInt32
    /// The generation the slot had when the entry was put in it.
    public let generation: UInt64

    public init(slot: UInt32, generation: UInt64) {
        self.slot = slot
        self.generation = generation
    }
}

/// The result of `BcSortedTable.insert`. Under `<sce:on-overflow>oldest-wins</sce:on-overflow>` it is
/// `ok` unless every slot is retired (the oldest entry is evicted to make room); under `reject` and
/// `diagnostic-event` it is `full` when no slot is free (each holds an entry or is retired).
public enum BcSortedTableInsertResult: Equatable, Sendable {
    case ok(BcSortedTableHandle)
    case full
}

/// `BcSortedTable`: a bounded collection over `BcEntry`. Capacity `4`,
/// `<sce:on-overflow>reject</sce:on-overflow>`, `<sce:ordering>sorted-by(index-by)</sce:ordering>`,
/// `<sce:concurrency>single-writer</sce:concurrency>`.
public struct BcSortedTable: Sequence, Sendable {
    /// The slot capacity (`<sce:capacity>`).
    public static let capacity: Int = 4

    private var slots: [BcEntry?] = Array(repeating: nil, count: BcSortedTable.capacity)
    private var occupied: [Bool] = Array(repeating: false, count: BcSortedTable.capacity)
    private var generations: [UInt64] = Array(repeating: 0, count: BcSortedTable.capacity)
    private var count: Int = 0
    /// For each slot, the slot just before it in the walk, or `noSlot`.
    private var orderPrev: [Int] = Array(repeating: BcSortedTable.noSlot, count: BcSortedTable.capacity)
    /// For each slot, the slot just after it in the walk, or `noSlot`.
    private var orderNext: [Int] = Array(repeating: BcSortedTable.noSlot, count: BcSortedTable.capacity)
    /// The first linked slot, or `noSlot` when none is linked.
    private var orderHead: Int = BcSortedTable.noSlot
    /// The last linked slot, or `noSlot` when none is linked.
    private var orderTail: Int = BcSortedTable.noSlot

    /// The link that names no slot.
    private static let noSlot: Int = -1

    public init() {}

    /// The number of occupied slots.
    public var len: Int { count }

    /// Whether no slot is occupied.
    public var isEmpty: Bool { count == 0 }

    /// The slot capacity.
    public var capacity: Int { Self.capacity }

    /// Inserts `element`. The lowest slot that is free and not retired is taken when there is one.
    /// When none is the insert is `full`.
    public mutating func insert(_ element: BcEntry) -> BcSortedTableInsertResult {
        let free = firstFreeSlot()
        guard let slot = free else {
            return .full
        }
        slots[slot] = element
        occupied[slot] = true
        count += 1
        linkByKey(slot)
        return .ok(BcSortedTableHandle(slot: UInt32(slot), generation: generations[slot]))
    }

    /// The lowest slot that holds nothing and is not retired: a retired slot is never taken again.
    private func firstFreeSlot() -> Int? {
        for index in 0..<Self.capacity where !occupied[index] && generations[index] != BcSortedTableGenerationRetired {
            return index
        }
        return nil
    }

    /// Empties the occupied slot `index` and moves its generation on, so every handle to what it held
    /// finds nothing. A slot whose generation reaches the retired one is retired by it and stays there.
    private mutating func vacate(_ index: Int) {
        slots[index] = nil
        occupied[index] = false
        if generations[index] != BcSortedTableGenerationRetired {
            generations[index] += 1
        }
        count -= 1
        unlink(index)
    }

    /// Links the slot `index`, just filled, just after the linked slot `after`, or first when `after` is
    /// `noSlot`.
    private mutating func link(_ index: Int, after: Int) {
        let next: Int
        if after == Self.noSlot {
            next = orderHead
            orderHead = index
        } else {
            next = orderNext[after]
            orderNext[after] = index
        }
        orderPrev[index] = after
        orderNext[index] = next
        if next == Self.noSlot {
            orderTail = index
        } else {
            orderPrev[next] = index
        }
    }

    /// Links the slot `index`, just filled, after the last linked slot whose `callback_id` is not above
    /// its own, searching back from the tail, or first when every linked key is above it: the walk is in
    /// ascending order of the key, and an entry of a key already held comes after the entries of that key
    /// inserted before it.
    private mutating func linkByKey(_ index: Int) {
        let key = slots[index]!.callback_id
        var after = orderTail
        while after != Self.noSlot, key < slots[after]!.callback_id {
            after = orderPrev[after]
        }
        link(index, after: after)
    }

    /// Unlinks the slot `index`, just emptied, wherever it is in the order: its neighbours become each
    /// other's.
    private mutating func unlink(_ index: Int) {
        let before = orderPrev[index]
        let after = orderNext[index]
        if before == Self.noSlot {
            orderHead = after
        } else {
            orderNext[before] = after
        }
        if after == Self.noSlot {
            orderTail = before
        } else {
            orderPrev[after] = before
        }
        orderPrev[index] = Self.noSlot
        orderNext[index] = Self.noSlot
    }

    /// The slot of the first entry a walk of the collection visits, or `nil` when it is empty: the
    /// slot of the entry of the lowest key.
    public func firstSlot() -> UInt32? {
        orderHead == Self.noSlot ? nil : UInt32(orderHead)
    }

    /// The slot a walk of the collection visits after the occupied `slot`, or `nil` past the last:
    /// the slot of the entry that follows its entry in the order of the key.
    public func nextSlot(after slot: UInt32) -> UInt32? {
        let index = Int(slot)
        guard index < Self.capacity else { return nil }
        let next = orderNext[index]
        return next == Self.noSlot ? nil : UInt32(next)
    }

    /// The occupied slots in the order the collection is walked (`firstSlot()`, then
    /// `nextSlot(after:)` until `nil`).
    public func walk() -> UnfoldSequence<UInt32, UInt32?> {
        sequence(state: firstSlot()) { (cursor: inout UInt32?) -> UInt32? in
            guard let slot = cursor else { return nil }
            cursor = self.nextSlot(after: slot)
            return slot
        }
    }

    /// Removes the entry `handle` names. `false` when the slot is free, or when the handle's
    /// generation is not the slot's current one (a use after remove). The slot's generation moves on, and
    /// a slot it moves to the retired one is retired.
    @discardableResult
    public mutating func remove(_ handle: BcSortedTableHandle) -> Bool {
        let index = Int(handle.slot)
        guard index < Self.capacity, occupied[index], generations[index] == handle.generation else {
            return false
        }
        vacate(index)
        return true
    }

    /// The entry `handle` names, and `nil` when the slot is free or the handle's generation is not
    /// the slot's current one (a use after remove).
    public func get(_ handle: BcSortedTableHandle) -> BcEntry? {
        let index = Int(handle.slot)
        guard index < Self.capacity, occupied[index], generations[index] == handle.generation else {
            return nil
        }
        return slots[index]
    }

    /// The entry in `slot`, read without a handle: `nil` when `slot` is past the capacity or the slot
    /// is free. The generation is not checked, since the use-after-remove guard belongs to the handle;
    /// this is for walking the slots by index (the lowering of `<sce:foreach in="<collection>">`).
    public func getBySlot(_ slot: UInt32) -> BcEntry? {
        let index = Int(slot)
        guard index < Self.capacity, occupied[index] else { return nil }
        return slots[index]
    }

    /// The handle of the first occupied slot whose `callback_id` (`<sce:index-by>`) is `key`.
    /// A scan bounded by the capacity, a build-time constant.
    public func findByIndex(_ key: UInt32) -> BcSortedTableHandle? {
        for index in 0..<Self.capacity where occupied[index] {
            if let element = slots[index], element.callback_id == key {
                return BcSortedTableHandle(slot: UInt32(index), generation: generations[index])
            }
        }
        return nil
    }

    /// The entries in the order the collection is walked (`walk()`): the ascending order of
    /// `callback_id`, entries of equal keys in the order they were inserted in.
    public func makeIterator() -> AnyIterator<BcEntry> {
        let snapshot = self
        var walk = snapshot.walk().makeIterator()
        return AnyIterator {
            while let slot = walk.next() {
                if let element = snapshot.slots[Int(slot)] {
                    return element
                }
            }
            return nil
        }
    }
}
