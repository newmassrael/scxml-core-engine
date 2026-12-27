// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A lookup, a put and a remove of a map read at most one cell past the
//! entries it holds (docs/adr/0108, D8 as amended 2026-12-09): a remove
//! moves back the cells after its key's (Knuth's Algorithm R) and leaves no
//! tombstone, so a probe passes only the cells of live entries and stops at
//! the first empty one, and a put takes the empty cell its search stopped at.
//!
//! Each run fills a map to its bound with keys whose probes all start at one
//! cell, the worst a peer could choose, and then removes and puts them back
//! again and again, counting the steps of every operation (`steps`, the
//! `count-steps` feature): a lookup and a remove are held to the entries held
//! and one, a put to the bound and one, and an absent key's lookup in the full
//! map reaches that bound exactly, so the run is the worst case and not one
//! the bound holds by luck. A map with no index compares at most the keys it
//! holds. An index on the heap is allotted whole at its map's first put and
//! never built again, so it is held to the same bound, and a clear lets go of
//! each slot the map took and reads no other cell (docs/adr/0169, R4, its
//! amendment of 2026-12-09, item 7).

use std::sync::Mutex;

use sce_portable_bytes::{
    steps, BoundedMap, Inline, Lent, LentCell, LentIndexed, LentIndexedSlot, LentSlot, Linear,
    MapSeed, MapStorage, PutOutcome, RemoveOutcome,
};

/// The bound of every map run here.
const BOUND: usize = 16;

/// The seed every map is keyed by, so the keys chosen to collide under it
/// collide in each.
const SEED: MapSeed = MapSeed::from_halves(0x0123_4567_89ab_cdef, 0xfedc_ba98_7654_3210);

/// The count is the process's one: a test takes it while it holds this.
static COUNTING: Mutex<()> = Mutex::new(());

/// The steps `operation` takes.
fn counted<T>(operation: impl FnOnce() -> T) -> (T, u64) {
    steps::take();
    let answer = operation();
    (answer, steps::take())
}

/// `BOUND + 1` keys whose probes start at the cell key 0's starts at, in an
/// index of twice the bound: a key whose lookup in a map that holds key 0
/// alone reads two cells, that key's and the empty one after it.
fn colliding() -> Vec<u32> {
    let mut alone = BoundedMap::<u32, u32, BOUND, Inline>::with_seed(SEED);
    assert_eq!(alone.put(0, 0), PutOutcome::Inserted);
    let mut keys = vec![0u32];
    let mut key = 1u32;
    while keys.len() <= BOUND {
        let (held, read) = counted(|| alone.contains_key(&key));
        assert!(!held);
        if read == 2 {
            keys.push(key);
        }
        key += 1;
    }
    keys
}

/// The most steps each kind of operation took over a run.
#[derive(Debug, Default)]
struct Most {
    lookup: u64,
    put: u64,
    remove: u64,
    absent_in_full: u64,
}

/// Fill `map` with the first `BOUND` of `keys`, look up the last, never
/// put, in the full map, then remove and put back keys in a drawn order down
/// to an empty map and up to a full one again, looking up every key after
/// each, holding every lookup and remove to the entries held and one and
/// every put to the bound and one. Answers the most steps each kind took.
fn run<S: MapStorage>(mut map: BoundedMap<u32, u32, BOUND, S>, keys: &[u32]) -> Most {
    let bound = BOUND as u64;
    let mut most = Most::default();
    let mut held: Vec<u32> = Vec::new();
    let mut out: Vec<u32> = keys[..BOUND].to_vec();
    let mut draw = 0x9e37_79b9_u32;
    for round in 0..400 {
        draw ^= draw << 13;
        draw ^= draw >> 17;
        draw ^= draw << 5;
        // Fill first, then a walk that removes more often than it puts until
        // round 200 and puts more often after, so the map is emptied and
        // filled again.
        let removes = if round < BOUND {
            false
        } else if held.is_empty() || out.is_empty() {
            out.is_empty()
        } else {
            (draw % 4 != 0) == (round < 200)
        };
        if removes {
            let live = held.len() as u64;
            let gone = held.swap_remove(draw as usize % held.len());
            let (outcome, read) = counted(|| map.remove(&gone));
            assert_eq!(outcome, RemoveOutcome::Removed, "round {round}");
            assert!(
                read <= live + 1,
                "round {round}: a remove read {read} cells of {live} held"
            );
            most.remove = most.remove.max(read);
            out.push(gone);
        } else {
            let key = out.swap_remove(draw as usize % out.len());
            let (outcome, read) = counted(|| map.put(key, key));
            assert_eq!(outcome, PutOutcome::Inserted, "round {round}, key {key}");
            assert!(read <= bound + 1, "round {round}: a put read {read} cells");
            most.put = most.put.max(read);
            held.push(key);
        }
        if held.len() == BOUND {
            let absent = keys[BOUND];
            let (found, read) = counted(|| map.contains_key(&absent));
            assert!(!found);
            most.absent_in_full = most.absent_in_full.max(read);
        }
        let live = held.len() as u64;
        for &key in keys {
            let (found, read) = counted(|| map.contains_key(&key));
            assert_eq!(found, held.contains(&key), "round {round}, key {key}");
            assert!(
                read <= live + 1,
                "round {round}: a lookup read {read} cells of {live} held"
            );
            most.lookup = most.lookup.max(read);
        }
    }
    most
}

/// Turns red if a remove leaves a tombstone a probe then passes, if a remove
/// rebuilds the index, or if a put probes again for the cell its search
/// found: each reads past the entries held and one.
#[test]
fn an_index_reads_at_most_one_cell_past_its_entries() {
    let _counting = COUNTING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let keys = colliding();
    let inline = run(
        BoundedMap::<u32, u32, BOUND, Inline>::with_seed(SEED),
        &keys,
    );
    let mut slots: [LentIndexedSlot<u32, u32>; BOUND] =
        core::array::from_fn(|_| LentIndexedSlot::empty());
    let mut cells = [LentCell::EMPTY; 2 * BOUND];
    let lent = run(
        BoundedMap::<u32, u32, BOUND, LentIndexed<'_>>::over(SEED, &mut slots, &mut cells)
            .expect("as many slots as the bound"),
        &keys,
    );
    let runs = [
        inline,
        lent,
        #[cfg(feature = "alloc")]
        run(
            BoundedMap::<u32, u32, BOUND, sce_portable_bytes::Heap>::with_seed(SEED),
            &keys,
        ),
        #[cfg(feature = "alloc")]
        run(
            BoundedMap::<u32, u32, BOUND, sce_portable_bytes::Rows>::with_seed(SEED),
            &keys,
        ),
    ];
    for most in &runs {
        assert_eq!(
            most.absent_in_full,
            BOUND as u64 + 1,
            "an absent key's probe passes the {BOUND} entries and stops at the empty cell: {most:?}"
        );
        assert!(most.lookup <= BOUND as u64 + 1, "{most:?}");
        assert!(most.put <= BOUND as u64 + 1, "{most:?}");
        assert!(most.remove <= BOUND as u64 + 1, "{most:?}");
    }
}

/// Turns red if a map with no index compares a key more than once in a
/// lookup, a put or a remove.
#[test]
fn a_map_with_no_index_compares_at_most_the_keys_it_holds() {
    let _counting = COUNTING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let keys = colliding();
    let linear = run(
        BoundedMap::<u32, u32, BOUND, Linear>::with_seed(SEED),
        &keys,
    );
    let mut slots: [LentSlot<u32, u32>; BOUND] = core::array::from_fn(|_| LentSlot::empty());
    let lent = run(
        BoundedMap::<u32, u32, BOUND, Lent<'_>>::over(SEED, &mut slots)
            .expect("as many slots as the bound"),
        &keys,
    );
    for most in [&linear, &lent] {
        assert_eq!(most.absent_in_full, BOUND as u64, "{most:?}");
        assert!(most.lookup <= BOUND as u64, "{most:?}");
        assert!(most.put <= BOUND as u64, "{most:?}");
        assert!(most.remove <= BOUND as u64, "{most:?}");
    }
}

/// The steps of a clear of `map` once it took every slot and gave a few
/// back, and of a clear of it again, holding nothing.
fn cleared<S: MapStorage>(mut map: BoundedMap<u32, u32, BOUND, S>, keys: &[u32]) -> (u64, u64) {
    for &key in &keys[..BOUND] {
        assert_eq!(map.put(key, key), PutOutcome::Inserted);
    }
    for &key in keys[..BOUND].iter().step_by(4) {
        assert_eq!(map.remove(&key), RemoveOutcome::Removed);
    }
    let ((), full) = counted(|| map.clear());
    assert!(map.is_empty());
    for &key in keys {
        assert!(!map.contains_key(&key), "key {key} after a clear");
    }
    let ((), again) = counted(|| map.clear());
    (full, again)
}

/// Turns red if a clear reads the cells of its index, twice the bound,
/// beside the slots it lets go: a clear costs one step for each slot the map
/// took, the cell of each entry emptied with its slot, so at most the bound
/// whatever the index's length.
#[test]
fn a_clear_lets_go_of_each_slot_it_took_and_reads_no_other_cell() {
    let _counting = COUNTING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let keys = colliding();
    let mut indexed: [LentIndexedSlot<u32, u32>; BOUND] =
        core::array::from_fn(|_| LentIndexedSlot::empty());
    let mut cells = [LentCell::EMPTY; 2 * BOUND];
    let mut plain: [LentSlot<u32, u32>; BOUND] = core::array::from_fn(|_| LentSlot::empty());
    let runs = [
        (
            "inline",
            cleared(
                BoundedMap::<u32, u32, BOUND, Inline>::with_seed(SEED),
                &keys,
            ),
        ),
        (
            "lent-indexed",
            cleared(
                BoundedMap::<u32, u32, BOUND, LentIndexed<'_>>::over(
                    SEED,
                    &mut indexed,
                    &mut cells,
                )
                .expect("as many slots as the bound"),
                &keys,
            ),
        ),
        (
            "linear",
            cleared(
                BoundedMap::<u32, u32, BOUND, Linear>::with_seed(SEED),
                &keys,
            ),
        ),
        (
            "lent",
            cleared(
                BoundedMap::<u32, u32, BOUND, Lent<'_>>::over(SEED, &mut plain)
                    .expect("as many slots as the bound"),
                &keys,
            ),
        ),
        #[cfg(feature = "alloc")]
        (
            "heap",
            cleared(
                BoundedMap::<u32, u32, BOUND, sce_portable_bytes::Heap>::with_seed(SEED),
                &keys,
            ),
        ),
    ];
    for (storage, (full, again)) in runs {
        assert_eq!(
            full, BOUND as u64,
            "{storage}: a clear of a map that took {BOUND} slots took {full} steps"
        );
        assert!(
            again <= BOUND as u64,
            "{storage}: a clear of an empty map took {again} steps"
        );
    }
}

/// docs/adr/0249, D2: a table kept by its rows gives a store what moved since it
/// was last settled at the cost of that, whatever it holds: the same three rows
/// moved in a table of 100 entries and in one of 10 000 are read, and settled, in
/// the same steps. Turns red if what moved is found by a walk of the table, or
/// if settling clears a mark of each slot.
#[cfg(feature = "alloc")]
#[test]
fn what_moved_is_read_and_settled_at_its_own_cost() {
    const LARGE: usize = 10_000;
    type Table = BoundedMap<u32, u32, LARGE, sce_portable_bytes::Rows>;
    let _counting = COUNTING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    // The steps of reading the rows put, of finding which keys are removed, and
    // of settling, a table of `held` entries settled before.
    let moved = |held: u32| {
        let mut table = Table::with_seed(SEED);
        for key in 0..held {
            assert_eq!(table.put(key, key), PutOutcome::Inserted);
        }
        let ((), first) = counted(|| table.settle());
        assert_eq!(first, u64::from(held), "the first time is of the table");
        assert_eq!(table.put(7, 0), PutOutcome::Replaced);
        assert_eq!(table.put(held, 0), PutOutcome::Inserted);
        assert_eq!(table.remove(&9), RemoveOutcome::Removed);
        let (put, read) = counted(|| table.rows_put().count());
        assert_eq!(put, 2);
        let removed: Vec<u32> = table.rows_removed().copied().collect();
        assert_eq!(removed, [9]);
        let ((), settled) = counted(|| table.settle());
        (read, settled)
    };
    let small = moved(100);
    assert_eq!(small, moved(LARGE as u32 - 1));
    assert!(small.0 <= 3 && small.1 <= 3, "{small:?}");
}
