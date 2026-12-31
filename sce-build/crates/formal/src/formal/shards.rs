// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The parts a judge of `sce-codegen formal` takes of its units (ADR 0120, D3):
//! `--shard k/N` names the k-th of N parts ([`spec`]), and the parts are
//! planned from the units the judge weighs ([`plan`]), every unit in one part
//! and in no other. The models judge weighs the runs of a models manifest
//! (`super::models::shard_runs`), the traces judge the runs of a traces
//! manifest of each model under each of its configurations
//! (`super::traces::shard_runs`), and the seams judge the implementations of a
//! seams manifest (`super::seams::shard_units`); the reading of `k/N` and the
//! rule that spreads the units are this module's alone, so the judges, and the
//! lanes that run them in parts, split a manifest one way.

/// Parse `k/N` with `1 <= k <= N`.
pub fn spec(text: &str) -> Result<(usize, usize), String> {
    let refused = || format!("a shard is k/N with 1 <= k <= N, got {text:?}");
    let (index, count) = text.split_once('/').ok_or_else(refused)?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(index) || !digits(count) {
        return Err(refused());
    }
    let index: usize = index.parse().map_err(|_| refused())?;
    let count: usize = count.parse().map_err(|_| refused())?;
    if !(1 <= index && index <= count) {
        return Err(refused());
    }
    Ok((index, count))
}

/// The units of `weighed`, each `(weight, key, unit)`, spread over `count`
/// parts.
///
/// Largest first, each to the part whose load after taking it is least; of
/// equals, the one holding the fewest units, then the lowest-numbered
/// (Graham's rule, as `scripts/lib/ctest_shards.py` spreads the lanes'
/// units). Units of one weight are taken in the order of their keys, so one
/// set of units gives one plan whatever order the judge found them in.
pub fn plan<U>(mut weighed: Vec<(u64, String, U)>, count: usize) -> Result<Vec<Vec<U>>, String> {
    if count < 1 {
        return Err(format!("a plan of {count} shard(s)"));
    }
    weighed.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut loads = vec![0u64; count];
    let mut held = vec![0usize; count];
    let mut parts: Vec<Vec<U>> = (0..count).map(|_| Vec::new()).collect();
    for (weight, _, unit) in weighed {
        let best = (0..count)
            .min_by_key(|&s| (loads[s] + weight, held[s], s))
            .expect("at least one shard");
        loads[best] += weight;
        held[best] += 1;
        parts[best].push(unit);
    }
    Ok(parts)
}

/// The part `(index, count)` names of `plan`, a plan of `count` parts.
pub fn part<U>(mut plan: Vec<Vec<U>>, (index, count): (usize, usize)) -> Result<Vec<U>, String> {
    match index.checked_sub(1) {
        Some(at) if at < plan.len() => Ok(plan.swap_remove(at)),
        _ => Err(format!("no part {index} of a plan of {count} shard(s)")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shard_is_k_of_n() {
        assert_eq!(spec("2/3"), Ok((2, 3)));
        for refused in ["0/3", "4/3", "1", "a/b", "/3", "1/"] {
            assert!(spec(refused).is_err(), "{refused}");
        }
    }

    fn weighed(units: &[(u64, &str)]) -> Vec<(u64, String, String)> {
        units
            .iter()
            .map(|&(weight, key)| (weight, key.to_string(), key.to_string()))
            .collect()
    }

    /// Turns red if the heaviest unit is not placed first, a tie of loads does
    /// not go to the part holding fewer units (`d` beside `e`) and then to the
    /// lowest-numbered,
    /// a unit is lost or placed twice, the order the units came in moves the
    /// plan, or a plan of no part is made.
    #[test]
    fn the_heaviest_unit_goes_first_to_the_least_loaded_part() {
        let units = [(5, "e"), (1, "a"), (1, "b"), (1, "c"), (1, "d"), (2, "f")];
        let parts = plan(weighed(&units), 2).expect("a plan");
        assert_eq!(parts, vec![vec!["e", "d"], vec!["f", "a", "b", "c"]]);
        let mut reversed = units;
        reversed.reverse();
        assert_eq!(plan(weighed(&reversed), 2).expect("a plan"), parts);
        let even = plan(weighed(&[(1, "a"), (1, "b"), (1, "c")]), 2).expect("a plan");
        assert_eq!(even, vec![vec!["a", "c"], vec!["b"]]);
        let wide = plan(weighed(&[(1, "a")]), 3).expect("a plan");
        assert_eq!(wide, vec![vec!["a"], Vec::<&str>::new(), Vec::new()]);
        assert!(plan(weighed(&[(1, "a")]), 0).is_err());
    }

    /// Turns red if a part is taken from the wrong place of the plan, or a
    /// part the plan does not have is answered.
    #[test]
    fn a_part_is_the_one_its_index_names() {
        let parts = || vec![vec!["a"], vec!["b", "c"]];
        assert_eq!(part(parts(), (1, 2)), Ok(vec!["a"]));
        assert_eq!(part(parts(), (2, 2)), Ok(vec!["b", "c"]));
        assert!(part(parts(), (0, 2)).is_err());
        assert!(part(parts(), (3, 2)).is_err());
    }
}
