// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A keyed operation of the Rust runtime's map costs no more than the contract
//! the build's cost terms read for it (docs/adr/0169, R4 and its amendments of
//! 2026-12-09; `OPERATION_COSTS`): a lookup, a put and a remove of a map of
//! `n` entries whose keys are numbers at most `base + per_unit * n` steps of `KeyedAccess`, a clear
//! at most those of `KeyedClear`, and a put into and a remove from a map
//! whose type names its order (docs/adr/0207, D5) at most `KeyedAccess` and
//! `KeyedOrder` together, a put besides one step for each call of the
//! comparison that places its key (`placing_comparisons`).
//!
//! A program built against the runtime with its `count-steps` feature counts
//! the steps of each operation (`sce_forge_runtime::portable::steps`), in a
//! map of the put order and in one walked highest key first, in every storage:
//! those whose index never grows (`Inline`, `LentIndexed`, and `Heap` and
//! `Rows`, whose index is allotted whole at the first put), and those that keep none
//! (`Linear`, `Lent`). Each map is filled to its bound with keys whose probes
//! all start at one cell, the worst a peer could choose, in the order that
//! moves every position of the named order: every key looked up, an absent key
//! looked up and put into the full map, every key removed, an absent one
//! removed, every key put back, and the full map cleared. The most steps of
//! each kind of operation in each run is held to its contract at the bound,
//! and an index's absent lookup in the full map reaches `KeyedAccess` exactly,
//! so the runs are the worst case and not one the contract holds by luck. The
//! sorted storages (docs/adr/0263), whose lookup halves the keys in order, are
//! held to `KeyedSearch`, and their puts and removes to it and `KeyedOrder`.

use crate::common;

use std::process::Command;

use sce_build::forge::intrinsic_registry::{operation_cost, placing_comparisons, Operation};

/// The bound of every map the program runs.
const BOUND: u64 = 16;

/// The program: for each order and storage, the most steps a put, a remove
/// and a lookup took, the steps of an absent key's lookup in the full map,
/// and those of a clear of the full map.
const PROBE: &str = r#"
use sce_forge_runtime::portable::{
    steps, BoundedMap, Heap, Inline, Lent, LentCell, LentIndexed, LentIndexedSlot, LentSlot,
    Linear, MapOrder, MapSeed, MapStorage, PutOrder, PutOutcome, RemoveOutcome, Rows, Sorted,
};

const N: usize = 16;
const SEED: MapSeed = MapSeed::from_halves(0x0123_4567_89ab_cdef, 0xfedc_ba98_7654_3210);

/// The order of a map walked highest key first.
struct Descending;

impl MapOrder<u32> for Descending {
    fn before(a: &u32, b: &u32) -> bool {
        a > b
    }
}

/// N + 1 keys whose probes start at the cell key 0's starts at, ascending:
/// a lookup of one in a map that holds key 0 alone reads that cell and the
/// empty one after it.
fn colliding() -> Vec<u32> {
    let mut alone = BoundedMap::<u32, u32, N, Inline>::with_seed(SEED);
    assert_eq!(alone.put(0, 0), PutOutcome::Inserted);
    let mut keys = vec![0u32];
    let mut key = 1u32;
    while keys.len() <= N {
        steps::take();
        assert!(!alone.contains_key(&key));
        if steps::take() == 2 {
            keys.push(key);
        }
        key += 1;
    }
    keys
}

/// The most steps of a put, a remove and a lookup of `map`, the steps of a
/// lookup of an absent key in the full map, and those of a clear of it full.
fn most<S: MapStorage, O: MapOrder<u32>>(
    mut map: BoundedMap<u32, u32, N, S, O>,
    keys: &[u32],
) -> [u64; 5] {
    let (mut put, mut remove, mut lookup) = (0, 0, 0);
    let absent = keys[N];
    // Ascending keys: walked highest first, each goes before every key held.
    for &key in &keys[..N] {
        steps::take();
        assert_eq!(map.put(key, key), PutOutcome::Inserted);
        put = put.max(steps::take());
    }
    for &key in &keys[..N] {
        steps::take();
        assert_eq!(map.get(&key), Some(&key));
        lookup = lookup.max(steps::take());
    }
    steps::take();
    assert!(!map.contains_key(&absent));
    let absent_in_full = steps::take();
    lookup = lookup.max(absent_in_full);
    steps::take();
    assert_eq!(map.put(absent, absent), PutOutcome::Full);
    put = put.max(steps::take());
    for round in 0..2 {
        // The lowest key first: walked last, its position is scanned for to
        // the end of the order.
        for &key in &keys[..N] {
            steps::take();
            assert_eq!(map.remove(&key), RemoveOutcome::Removed, "round {round}");
            remove = remove.max(steps::take());
            steps::take();
            assert_eq!(map.remove(&key), RemoveOutcome::Absent, "round {round}");
            remove = remove.max(steps::take());
        }
        for &key in keys[..N].iter().rev() {
            steps::take();
            assert_eq!(map.put(key, key), PutOutcome::Inserted, "round {round}");
            put = put.max(steps::take());
        }
    }
    steps::take();
    map.clear();
    let clear = steps::take();
    assert!(map.is_empty());
    [put, remove, lookup, absent_in_full, clear]
}

fn main() {
    let keys = colliding();
    let mut slots: [LentIndexedSlot<u32, u32>; N] =
        core::array::from_fn(|_| LentIndexedSlot::empty());
    let mut cells = [LentCell::EMPTY; 2 * N];
    let mut plain: [LentSlot<u32, u32>; N] = core::array::from_fn(|_| LentSlot::empty());
    let runs = [
        ("put", "inline", most(BoundedMap::<u32, u32, N, Inline, PutOrder>::with_seed(SEED), &keys)),
        (
            "put",
            "lent-indexed",
            most(
                BoundedMap::<u32, u32, N, LentIndexed<'_>, PutOrder>::over(SEED, &mut slots, &mut cells)
                    .expect("as many slots as the bound"),
                &keys,
            ),
        ),
        ("put", "heap", most(BoundedMap::<u32, u32, N, Heap, PutOrder>::with_seed(SEED), &keys)),
        ("put", "rows", most(BoundedMap::<u32, u32, N, Rows, PutOrder>::with_seed(SEED), &keys)),
        ("put", "linear", most(BoundedMap::<u32, u32, N, Linear, PutOrder>::with_seed(SEED), &keys)),
        (
            "put",
            "lent",
            most(
                BoundedMap::<u32, u32, N, Lent<'_>, PutOrder>::over(SEED, &mut plain)
                    .expect("as many slots as the bound"),
                &keys,
            ),
        ),
        (
            "put",
            "sorted-inline",
            most(BoundedMap::<u32, u32, N, Sorted<Inline>, PutOrder>::with_seed(SEED), &keys),
        ),
        (
            "put",
            "sorted-heap",
            most(BoundedMap::<u32, u32, N, Sorted<Heap>, PutOrder>::with_seed(SEED), &keys),
        ),
        (
            "named",
            "inline",
            most(BoundedMap::<u32, u32, N, Inline, Descending>::with_seed(SEED), &keys),
        ),
        (
            "named",
            "lent-indexed",
            most(
                BoundedMap::<u32, u32, N, LentIndexed<'_>, Descending>::over(SEED, &mut slots, &mut cells)
                    .expect("as many slots as the bound"),
                &keys,
            ),
        ),
        (
            "named",
            "heap",
            most(BoundedMap::<u32, u32, N, Heap, Descending>::with_seed(SEED), &keys),
        ),
        (
            "named",
            "rows",
            most(BoundedMap::<u32, u32, N, Rows, Descending>::with_seed(SEED), &keys),
        ),
        (
            "named",
            "linear",
            most(BoundedMap::<u32, u32, N, Linear, Descending>::with_seed(SEED), &keys),
        ),
        (
            "named",
            "lent",
            most(
                BoundedMap::<u32, u32, N, Lent<'_>, Descending>::over(SEED, &mut plain)
                    .expect("as many slots as the bound"),
                &keys,
            ),
        ),
        (
            "named",
            "sorted-inline",
            most(BoundedMap::<u32, u32, N, Sorted<Inline>, Descending>::with_seed(SEED), &keys),
        ),
        (
            "named",
            "sorted-heap",
            most(BoundedMap::<u32, u32, N, Sorted<Heap>, Descending>::with_seed(SEED), &keys),
        ),
    ];
    for (order, storage, [put, remove, lookup, absent_in_full, clear]) in runs {
        println!("{order}:{storage}:{put}:{remove}:{lookup}:{absent_in_full}:{clear}");
    }
}
"#;

/// How a storage finds a key, which says what an absent key's lookup in the
/// full map reads.
#[derive(Clone, Copy, PartialEq)]
enum Finds {
    /// A hash index: every entry and the empty cell after them.
    Index,
    /// No index: every entry.
    Scan,
    /// The positions of the keys in order (docs/adr/0263): one key for each
    /// halving of the entries.
    Halving,
}

/// Each storage of a map, by the name its line prints, and how it finds a key.
const STORAGES: [(&str, Finds); 8] = [
    ("inline", Finds::Index),
    ("lent-indexed", Finds::Index),
    ("heap", Finds::Index),
    ("rows", Finds::Index),
    ("linear", Finds::Scan),
    ("lent", Finds::Scan),
    ("sorted-inline", Finds::Halving),
    ("sorted-heap", Finds::Halving),
];

/// The most `operation` may cost over `BOUND` entries.
fn at_bound(operation: Operation) -> u64 {
    let contract = operation_cost(operation);
    contract.base + contract.per_unit * BOUND
}

/// One line the program prints: an order, a storage and five counts.
struct Run {
    order: String,
    storage: String,
    put: u64,
    remove: u64,
    lookup: u64,
    absent_in_full: u64,
    clear: u64,
}

/// Turns red if a sorted map scans in place of halving, or moves more than its
/// positions; if a remove leaves a tombstone a later probe passes or rebuilds
/// the index, if a put probes again for the cell its search found, if a map
/// with no index compares a key twice, if an index on the heap is built again
/// as it fills, if a clear reads every cell of the index, or if a map whose
/// type names its order moves or scans more than its positions: each takes an
/// operation past the contract the cost terms read for it.
#[test]
fn a_keyed_access_costs_no_more_than_its_contract() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "count the steps of the runtime's keyed operations",
    ) else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(dir.path().join("main.rs"), PROBE).expect("write the program");
    let runtime = tempfile::tempdir().expect("a scratch directory for the runtime");
    let built = Command::new(&rustc)
        .args(["--edition=2021", "main.rs", "-o", "probe"])
        .args(common::rust_runtime::rustc_flags_with(
            runtime.path(),
            &["count-steps"],
        ))
        .current_dir(dir.path())
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the counting program does not compile:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(dir.path().join("probe"))
        .output()
        .expect("the program runs");
    assert!(
        ran.status.success(),
        "the counting program fails:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let printed = String::from_utf8_lossy(&ran.stdout).to_string();
    let runs: Vec<Run> = printed
        .lines()
        .map(|line| {
            let mut fields = line.split(':');
            let mut name = || fields.next().unwrap_or_default().to_string();
            let (order, storage) = (name(), name());
            let counts: Vec<u64> = fields
                .map(|count| {
                    count
                        .trim()
                        .parse()
                        .unwrap_or_else(|_| panic!("a count, not {count:?}: {printed}"))
                })
                .collect();
            let [put, remove, lookup, absent_in_full, clear] = counts[..] else {
                panic!("an order, a storage and five counts per line: {printed}");
            };
            Run {
                order,
                storage,
                put,
                remove,
                lookup,
                absent_in_full,
                clear,
            }
        })
        .collect();
    let named: Vec<String> = runs
        .iter()
        .map(|run| format!("{}:{}", run.order, run.storage))
        .collect();
    let expected: Vec<String> = ["put", "named"]
        .iter()
        .flat_map(|order| {
            STORAGES
                .iter()
                .map(move |(storage, _)| format!("{order}:{storage}"))
        })
        .collect();
    assert_eq!(
        named, expected,
        "one line per order and storage:\n{printed}"
    );

    let access = at_bound(Operation::KeyedAccess);
    let order = at_bound(Operation::KeyedOrder);
    let clear = at_bound(Operation::KeyedClear);
    // A map of the sorted lookup is searched at `KeyedSearch`, a key compared
    // for each halving of the entries, and its put and remove move the
    // positions after the key's, as a named order moves its own.
    let halvings = placing_comparisons(BOUND);
    let search_contract = operation_cost(Operation::KeyedSearch);
    let search = search_contract.base + search_contract.per_unit * halvings;
    let mut wrong = Vec::new();
    for run in &runs {
        let at = format!("{} order, {}", run.order, run.storage);
        let placed = run.order == "named";
        let finds = STORAGES
            .iter()
            .find(|(storage, _)| *storage == run.storage)
            .map(|(_, finds)| *finds)
            .expect("a storage of the table");
        let (lookup, moved) = match finds {
            Finds::Index | Finds::Scan => (access, 0),
            Finds::Halving => (search, order),
        };
        let (put, remove) = if placed {
            (
                lookup + moved + order + placing_comparisons(BOUND),
                lookup + moved + order,
            )
        } else {
            (lookup + moved, lookup + moved)
        };
        let held = [
            ("a put", run.put, put),
            ("a remove", run.remove, remove),
            ("a lookup", run.lookup, lookup),
            ("a clear", run.clear, clear),
        ];
        for (operation, took, most) in held {
            if took > most {
                wrong.push(format!(
                    "{at}: {operation} took {took} steps, past its contract's {most} at {BOUND}"
                ));
            }
        }
        // The runs are the worst case and not one a contract holds by luck:
        // an index's absent lookup reaches its contract exactly, and a halving
        // search makes all but one of its halvings at least.
        let exact = match finds {
            Finds::Index => run.absent_in_full == BOUND + 1,
            Finds::Scan => run.absent_in_full == BOUND,
            Finds::Halving => (halvings - 1..=halvings).contains(&run.absent_in_full),
        };
        if !exact {
            wrong.push(format!(
                "{at}: an absent key's lookup in the full map took {} steps",
                run.absent_in_full
            ));
        }
        // A clear lets go of each of the slots the map took, every one.
        if run.clear != BOUND {
            wrong.push(format!(
                "{at}: a clear of the full map took {} steps, not one for each of its {BOUND} slots",
                run.clear
            ));
        }
    }
    assert_eq!(
        access,
        BOUND + 1,
        "the contract of a keyed operation is 1 + n"
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
