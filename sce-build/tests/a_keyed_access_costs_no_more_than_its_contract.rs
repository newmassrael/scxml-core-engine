// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A keyed operation of the Rust runtime's map costs no more than the contract
//! the build's cost terms read for it (docs/adr/0169, R4 and its amendment of
//! 2026-12-09; `OPERATION_COSTS`): a lookup, a put and a remove of a map of
//! `n` entries at most `base + per_unit * n` steps of `KeyedAccess`.
//!
//! A program built against the runtime with its `count-steps` feature counts
//! the steps of each operation (`sce_forge_runtime::portable::steps`) in a map
//! of the put order, in each storage whose index does not grow (`Inline`,
//! `LentIndexed`) and each that keeps none (`Linear`, `Lent`), filled to its
//! bound with keys whose probes all start at one cell, the worst a peer could
//! choose: every key looked up, an absent key looked up and put into the full
//! map, every key removed, an absent one removed, and every key put back. The
//! most steps any operation took in each storage is held to the contract at
//! the bound, and an index's absent lookup in the full map reaches it exactly,
//! so the runs are the worst case and not one the contract holds by luck.
//! What the contract does not yet bound is named in the amendment: a clear, an
//! index that grows on the heap, and a map whose type names its order.

mod common;

use std::process::Command;

use sce_build::forge::intrinsic_registry::{operation_cost, Operation};

/// The bound of every map the program runs.
const BOUND: u64 = 16;

/// The program: for each storage, the most steps one keyed operation took.
const PROBE: &str = r#"
use sce_forge_runtime::portable::{
    steps, BoundedMap, Inline, Lent, LentCell, LentIndexed, LentIndexedSlot, LentSlot, Linear,
    MapSeed, MapStorage, PutOutcome, RemoveOutcome,
};

const N: usize = 16;
const SEED: MapSeed = MapSeed::from_halves(0x0123_4567_89ab_cdef, 0xfedc_ba98_7654_3210);

/// N + 1 keys whose probes start at the cell key 0's starts at: a lookup of
/// one in a map that holds key 0 alone reads that cell and the empty one
/// after it.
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

/// The most steps of a lookup, a put and a remove of `map`, and the steps of
/// a lookup of an absent key in the full map.
fn most<S: MapStorage>(mut map: BoundedMap<u32, u32, N, S>, keys: &[u32]) -> (u64, u64) {
    let mut most = 0;
    let absent = keys[N];
    for &key in &keys[..N] {
        steps::take();
        assert_eq!(map.put(key, key), PutOutcome::Inserted);
        most = most.max(steps::take());
    }
    for &key in &keys[..N] {
        steps::take();
        assert_eq!(map.get(&key), Some(&key));
        most = most.max(steps::take());
    }
    steps::take();
    assert!(!map.contains_key(&absent));
    let absent_in_full = steps::take();
    most = most.max(absent_in_full);
    steps::take();
    assert_eq!(map.put(absent, absent), PutOutcome::Full);
    most = most.max(steps::take());
    for round in 0..2 {
        for &key in &keys[..N] {
            steps::take();
            assert_eq!(map.remove(&key), RemoveOutcome::Removed, "round {round}");
            most = most.max(steps::take());
            steps::take();
            assert_eq!(map.remove(&key), RemoveOutcome::Absent, "round {round}");
            most = most.max(steps::take());
        }
        for &key in keys[..N].iter().rev() {
            steps::take();
            assert_eq!(map.put(key, key), PutOutcome::Inserted, "round {round}");
            most = most.max(steps::take());
        }
    }
    (most, absent_in_full)
}

fn main() {
    let keys = colliding();
    let mut slots: [LentIndexedSlot<u32, u32>; N] =
        core::array::from_fn(|_| LentIndexedSlot::empty());
    let mut cells = [LentCell::EMPTY; 2 * N];
    let mut plain: [LentSlot<u32, u32>; N] = core::array::from_fn(|_| LentSlot::empty());
    let runs = [
        ("inline", most(BoundedMap::<u32, u32, N, Inline>::with_seed(SEED), &keys)),
        (
            "lent-indexed",
            most(
                BoundedMap::<u32, u32, N, LentIndexed<'_>>::over(SEED, &mut slots, &mut cells)
                    .expect("as many slots as the bound"),
                &keys,
            ),
        ),
        ("linear", most(BoundedMap::<u32, u32, N, Linear>::with_seed(SEED), &keys)),
        (
            "lent",
            most(
                BoundedMap::<u32, u32, N, Lent<'_>>::over(SEED, &mut plain)
                    .expect("as many slots as the bound"),
                &keys,
            ),
        ),
    ];
    for (storage, (most, absent_in_full)) in runs {
        println!("{storage}:{most}:{absent_in_full}");
    }
}
"#;

/// Turns red if a remove leaves a tombstone a later probe passes or rebuilds
/// the index, if a put probes again for the cell its search found, or if a
/// map with no index compares a key twice: each takes a keyed operation past
/// `1 + n`.
#[test]
fn a_keyed_access_costs_no_more_than_its_contract() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "count the steps of the runtime's keyed operations",
    ) else {
        return;
    };
    let contract = operation_cost(Operation::KeyedAccess);
    let bound = contract.base + contract.per_unit * BOUND;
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
    let runs: Vec<(String, u64, u64)> = printed
        .lines()
        .map(|line| {
            let mut fields = line.split(':');
            let storage = fields.next().unwrap_or_default().to_string();
            let mut count = || {
                fields
                    .next()
                    .and_then(|count| count.trim().parse().ok())
                    .unwrap_or_else(|| panic!("a storage and two counts per line: {printed}"))
            };
            let most = count();
            let absent_in_full = count();
            (storage, most, absent_in_full)
        })
        .collect();
    let storages: Vec<&str> = runs.iter().map(|(storage, ..)| storage.as_str()).collect();
    assert_eq!(
        storages,
        ["inline", "lent-indexed", "linear", "lent"],
        "one line per storage:\n{printed}"
    );
    let mut wrong = Vec::new();
    for (storage, most, absent_in_full) in &runs {
        if *most > bound {
            wrong.push(format!(
                "{storage}: an operation took {most} steps, past {} + {} * {BOUND} = {bound}",
                contract.base, contract.per_unit
            ));
        }
        // An index reads every entry and the empty cell after them; a map
        // with no index compares every entry.
        let worst = if storage == "inline" || storage == "lent-indexed" {
            BOUND + 1
        } else {
            BOUND
        };
        if *absent_in_full != worst {
            wrong.push(format!(
                "{storage}: an absent key's lookup in the full map took {absent_in_full} steps, not {worst}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
