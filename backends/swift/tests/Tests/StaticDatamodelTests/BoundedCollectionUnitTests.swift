// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import XCTest

@testable import StaticDatamodelMachines

// A bounded collection (RFC section synth-5-L) over a codec element
// (`tests/forge/conformance/bounded_collection/`): a fixed number of slots whose occupancy varies, and
// a handle that names a slot and its generation so a handle taken before a removal finds nothing.
// `BcIndexedTable` has capacity 3, an index on `callback_id` and the `reject` overflow policy;
// `BcRecentTable` has capacity 2 and `BcWindowTable` capacity 3, both `oldest-wins`, which evicts the
// entry inserted longest ago and still held (docs/adr/0154, item 7 of its amendment); `BcSortedTable`
// has capacity 4 under `sorted-by(index-by)` on `callback_id`, which it is walked in ascending order of.
final class BoundedCollectionUnitTests: XCTestCase {
    private func entry(_ id: UInt32) -> BcEntry { BcEntry(callback_id: id) }

    private func recent(_ result: BcRecentTableInsertResult) -> BcRecentTableHandle? {
        guard case .ok(let handle) = result else { return nil }
        return handle
    }

    private func window(_ result: BcWindowTableInsertResult) -> BcWindowTableHandle? {
        guard case .ok(let handle) = result else { return nil }
        return handle
    }

    private func sorted(_ result: BcSortedTableInsertResult) -> BcSortedTableHandle? {
        guard case .ok(let handle) = result else { return nil }
        return handle
    }

    // A refused insert fails the test that made it: each caller inserts into a table with room.
    private func handle(_ result: BcIndexedTableInsertResult) throws -> BcIndexedTableHandle {
        var taken: BcIndexedTableHandle?
        if case .ok(let handle) = result { taken = handle }
        return try XCTUnwrap(taken, "the insert was refused: \(result)")
    }

    func testAnInsertTakesTheFirstFreeSlotAndIsReadBackByItsHandle() throws {
        var table = BcIndexedTable()
        XCTAssertEqual(table.capacity, 3)
        XCTAssertTrue(table.isEmpty)
        let first = try handle(table.insert(entry(10)))
        let second = try handle(table.insert(entry(20)))
        XCTAssertEqual(first.slot, 0)
        XCTAssertEqual(second.slot, 1)
        XCTAssertEqual(table.len, 2)
        XCTAssertEqual(table.get(first), entry(10))
        XCTAssertEqual(table.get(second), entry(20))
        XCTAssertEqual(table.getBySlot(1), entry(20))
        XCTAssertNil(table.getBySlot(2))
        XCTAssertNil(table.getBySlot(99))
    }

    func testAFullCollectionRefusesAnInsertAndKeepsWhatItHolds() throws {
        var table = BcIndexedTable()
        for id in 1...3 { _ = try handle(table.insert(entry(UInt32(id)))) }
        XCTAssertEqual(table.insert(entry(4)), .full)
        XCTAssertEqual(table.len, 3)
        XCTAssertEqual(table.map(\.callback_id), [1, 2, 3])
    }

    func testARemovedEntryIsGoneAndItsHandleIsStaleOnceTheSlotIsReused() throws {
        var table = BcIndexedTable()
        let old = try handle(table.insert(entry(10)))
        XCTAssertTrue(table.remove(old))
        XCTAssertFalse(table.remove(old), "a slot already free is not removed twice")
        XCTAssertNil(table.get(old))
        XCTAssertEqual(table.len, 0)
        let reused = try handle(table.insert(entry(11)))
        XCTAssertEqual(reused.slot, old.slot)
        XCTAssertNotEqual(reused.generation, old.generation, "a reused slot is a new generation")
        XCTAssertNil(table.get(old), "the handle taken before the removal finds nothing")
        XCTAssertFalse(table.remove(old))
        XCTAssertEqual(table.get(reused), entry(11))
    }

    func testAHandleIsItsSlotAndItsWholeGeneration() {
        let handle = BcIndexedTableHandle(slot: 0x1_0001, generation: 0x1_0000_0002)
        XCTAssertEqual(handle.slot, 0x1_0001)
        // The generation is 64 bits, as SCE's one generational index holds it: no part of it is cut.
        XCTAssertEqual(handle.generation, 0x1_0000_0002)
        XCTAssertNotEqual(handle, BcIndexedTableHandle(slot: 0x1_0001, generation: 0x0002))
    }

    func testTheIndexFindsTheFirstOccupiedSlotWhoseFieldIsTheKey() throws {
        var table = BcIndexedTable()
        _ = try handle(table.insert(entry(7)))
        let wanted = try handle(table.insert(entry(8)))
        _ = try handle(table.insert(entry(8)))
        XCTAssertEqual(table.findByIndex(8), wanted)
        XCTAssertNil(table.findByIndex(9))
        table.remove(wanted)
        XCTAssertNotEqual(table.findByIndex(8), wanted, "the next slot that holds the key is found")
    }

    // Under `ordering="insertion"`, the default, the collection is walked in the order its entries were
    // inserted in, whatever its overflow policy (docs/adr/0154, item 7 of its amendment): an entry put in
    // a slot a remove freed is walked where it was inserted, not where its slot is.
    func testIterationWalksTheEntriesInTheOrderTheyWereInserted() throws {
        var table = BcIndexedTable()
        let a = try handle(table.insert(entry(1)))
        let b = try handle(table.insert(entry(2)))
        let c = try handle(table.insert(entry(3)))
        table.remove(a)
        XCTAssertEqual(table.map(\.callback_id), [2, 3])
        let d = try handle(table.insert(entry(4)))
        XCTAssertEqual(d.slot, a.slot, "the freed slot is the first taken")
        XCTAssertEqual(Array(table.walk()), [b.slot, c.slot, d.slot])
        XCTAssertEqual(table.map(\.callback_id), [2, 3, 4], "d is walked last, though its slot is the lowest")
    }

    func testACollectionIsAValue() throws {
        var table = BcIndexedTable()
        let first = try handle(table.insert(entry(1)))
        var copy = table
        copy.remove(first)
        XCTAssertEqual(table.len, 1)
        XCTAssertEqual(copy.len, 0)
    }

    func testOldestWinsEvictsTheOldestEntryAndNeverRefuses() {
        var table = BcRecentTable()
        guard case .ok(let first) = table.insert(entry(1)),
            case .ok(let second) = table.insert(entry(2)),
            case .ok(let third) = table.insert(entry(3))
        else {
            return XCTFail("an insert under oldest-wins is always ok")
        }
        XCTAssertEqual(table.len, 2)
        XCTAssertEqual(third.slot, first.slot, "the oldest entry's slot is taken")
        XCTAssertNotEqual(third.generation, first.generation)
        XCTAssertNil(table.get(first), "the evicted entry's handle is stale")
        XCTAssertEqual(table.get(second), entry(2))
        XCTAssertEqual(table.get(third), entry(3))
        XCTAssertEqual(table.map(\.callback_id), [2, 3], "a walk is in insertion order, whatever the slots")
    }

    // Four inserts into two slots leave the last two: the third evicts the first and the fourth the
    // second, though the third sits in the lower slot.
    func testOldestWinsKeepsTheLastTwoOfFourInserts() throws {
        var table = BcRecentTable()
        var handles: [BcRecentTableHandle] = []
        for id in 1...4 {
            let handle = try XCTUnwrap(recent(table.insert(entry(UInt32(id)))), "oldest-wins never refuses")
            handles.append(handle)
        }
        XCTAssertNil(table.get(handles[0]))
        XCTAssertNil(table.get(handles[1]))
        XCTAssertEqual(table.get(handles[2]), entry(3))
        XCTAssertEqual(table.get(handles[3]), entry(4))
        XCTAssertEqual(Set(table.map(\.callback_id)), [3, 4])
        XCTAssertEqual(table.len, 2)
    }

    // An entry put in a slot a remove freed is the newest, so the overflow after it evicts the entry
    // that was already there.
    func testAnOverflowAfterARemoveEvictsTheOldestEntryStillHeld() throws {
        var table = BcRecentTable()
        let a = try XCTUnwrap(recent(table.insert(entry(1))))
        let b = try XCTUnwrap(recent(table.insert(entry(2))))
        XCTAssertTrue(table.remove(a))
        let c = try XCTUnwrap(recent(table.insert(entry(3))))
        XCTAssertEqual(c.slot, a.slot, "c takes the slot a freed")
        let d = try XCTUnwrap(recent(table.insert(entry(4))))
        XCTAssertNil(table.get(b), "b is the oldest entry held, so it is evicted")
        XCTAssertEqual(d.slot, b.slot)
        XCTAssertEqual(table.get(c), entry(3))
        XCTAssertEqual(table.get(d), entry(4))
    }

    // A remove between two entries leaves the others in the order they were inserted: after a, b and c,
    // the remove of b, and d in b's slot, the overflows evict a and then c, not d in the lower slot.
    func testARemoveInTheMiddleLeavesTheOthersInTheirOrder() throws {
        var table = BcWindowTable()
        let a = try XCTUnwrap(window(table.insert(entry(1))))
        let b = try XCTUnwrap(window(table.insert(entry(2))))
        let c = try XCTUnwrap(window(table.insert(entry(3))))
        XCTAssertTrue(table.remove(b))
        let d = try XCTUnwrap(window(table.insert(entry(4))))
        XCTAssertEqual(d.slot, b.slot)
        let e = try XCTUnwrap(window(table.insert(entry(5))))
        XCTAssertNil(table.get(a), "a is the oldest")
        let f = try XCTUnwrap(window(table.insert(entry(6))))
        XCTAssertNil(table.get(c), "c is older than d, though d sits in a lower slot")
        XCTAssertEqual(table.get(d), entry(4))
        XCTAssertEqual(table.get(e), entry(5))
        XCTAssertEqual(table.get(f), entry(6))
        XCTAssertEqual(Set(table.map(\.callback_id)), [4, 5, 6])
    }

    // Under `sorted-by(index-by)` the collection is walked in ascending order of its key, whatever slot an
    // entry sits in, and an entry of a key already held comes after the entries of that key inserted
    // before it (docs/adr/0154, item 7 of its amendment).
    func testASortedCollectionWalksInAscendingOrderOfItsKey() throws {
        var table = BcSortedTable()
        let three = try XCTUnwrap(sorted(table.insert(entry(3))))
        let one = try XCTUnwrap(sorted(table.insert(entry(1))))
        let two = try XCTUnwrap(sorted(table.insert(entry(2))))
        XCTAssertEqual(table.map(\.callback_id), [1, 2, 3])
        XCTAssertEqual(Array(table.walk()), [one.slot, two.slot, three.slot])
        let secondTwo = try XCTUnwrap(sorted(table.insert(entry(2))))
        XCTAssertEqual(
            Array(table.walk()), [one.slot, two.slot, secondTwo.slot, three.slot],
            "an equal key comes after the entries of that key inserted before it")
        XCTAssertTrue(table.remove(one))
        let zero = try XCTUnwrap(sorted(table.insert(entry(0))))
        XCTAssertEqual(zero.slot, one.slot, "the freed slot is taken")
        XCTAssertEqual(table.map(\.callback_id), [0, 2, 2, 3])
    }
}
