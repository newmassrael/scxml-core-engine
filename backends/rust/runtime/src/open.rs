// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The open of a machine whose bounds name values its opener gives
//! (docs/adr/0206, D3): each value held to its range, the length of each run
//! the values give computed in checked arithmetic, and each run lent checked at
//! least that long, once, before anything of the machine is written. After the
//! open no write checks storage: the runs are the opener's, and nothing is
//! taken from a heap (the Power of Ten's rule 3; MISRA C:2012 Directive 4.12).
//!
//! A generated machine names these functions from its `open` and its
//! `<Machine>Open::needs`, and the refusal is one type, [`OpenRefused`], which
//! every machine names.

use core::fmt;

use crate::{BoundedMap, LentCell, LentIndexed, LentIndexedSlot, MapSeed, StripedMap, Stripes};

/// Why an open was refused (docs/adr/0206, D3). A refused open leaves no
/// machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenRefused {
    /// A value given outside the range its declaration admits.
    OutOfRange {
        /// The id of the open value.
        value: &'static str,
        /// What was given.
        given: u32,
        /// The least the range admits.
        least: u32,
        /// The most the range admits.
        most: u32,
    },
    /// The length of a run, computed from the values, is past what an index of
    /// the target counts.
    Overflow {
        /// The run, as the machine's `Lent` names it.
        run: &'static str,
    },
    /// A run lent shorter than the values need.
    Short {
        /// The run, as the machine's `Lent` names it.
        run: &'static str,
        /// How many elements the values need.
        needs: usize,
        /// How many were lent.
        lent: usize,
    },
}

impl fmt::Display for OpenRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange {
                value,
                given,
                least,
                most,
            } => write!(
                f,
                "the open value '{value}' was given {given}, outside its range {least}..={most}"
            ),
            Self::Overflow { run } => write!(
                f,
                "the run '{run}' the open values give is past what an index counts"
            ),
            Self::Short { run, needs, lent } => write!(
                f,
                "the run '{run}' needs {needs} elements, and {lent} were lent"
            ),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for OpenRefused {}

/// `given`, the value an opener gave for the open value `value`, held to the
/// range `least..=most` its declaration admits.
pub fn in_range(
    value: &'static str,
    given: u32,
    least: u32,
    most: u32,
) -> Result<u32, OpenRefused> {
    if given < least || given > most {
        return Err(OpenRefused::OutOfRange {
            value,
            given,
            least,
            most,
        });
    }
    Ok(given)
}

/// The length of the run `run`: the product of `factors`, each a value the open
/// held to its range or a number of the build, refused where it is past what an
/// index counts ([`OpenRefused::Overflow`]). The empty product is 1.
pub fn length(run: &'static str, factors: &[u32]) -> Result<usize, OpenRefused> {
    factors
        .iter()
        .try_fold(1usize, |product, factor| {
            usize::try_from(*factor)
                .ok()
                .and_then(|factor| product.checked_mul(factor))
        })
        .ok_or(OpenRefused::Overflow { run })
}

/// The run `lent`, lent for `run`, cut to the `needs` elements the values
/// give: a longer run is used to its need, and a shorter one refused
/// ([`OpenRefused::Short`]).
pub fn cut<'a, T>(
    run: &'static str,
    lent: &'a mut [T],
    needs: usize,
) -> Result<&'a mut [T], OpenRefused> {
    let held = lent.len();
    if held < needs {
        return Err(OpenRefused::Short {
            run,
            needs,
            lent: held,
        });
    }
    Ok(lent.split_at_mut(needs).0)
}

/// The runs a map whose values lie in stripes is lent ([`striped_map`]): its
/// slots, the cells of its index and its values.
pub type StripedRuns<'a, K, T> = (
    &'a mut [LentIndexedSlot<K, u32>],
    &'a mut [LentCell],
    &'a mut [T],
);

/// A map whose count is the open value `count` and whose values lie in stripes
/// of `width` (docs/adr/0206, D4): its slots and its index cells over the runs
/// `slots` and `cells`, the twin a host lends of the map's `Inline` storage
/// (docs/adr/0154, D1), and its values over `bytes`, each run cut to its need
/// and refused short under the name its machine's `Lent` gives it (`names`,
/// the slots', the cells' and the values' run). The keys hash under `seed`.
pub fn striped_map<'a, K, T, const N: usize, O>(
    seed: MapSeed,
    names: [&'static str; 3],
    runs: StripedRuns<'a, K, T>,
    count: u32,
    width: u32,
) -> Result<StripedMap<'a, K, T, N, LentIndexed<'a>, O>, OpenRefused> {
    let [slots_run, cells_run, values_run] = names;
    let (slots, cells, values) = runs;
    let count_needs = length(slots_run, &[count])?;
    let cells_needs = length(cells_run, &[2, count])?;
    let values_needs = length(values_run, &[count, width])?;
    let slots = cut(slots_run, slots, count_needs)?;
    let cells = cut(cells_run, cells, cells_needs)?;
    let values = cut(values_run, values, values_needs)?;
    // The count was held to a range whose most is the map's bound, and the
    // cells were cut to twice the slots, so neither refusal of `over` stands.
    let map = BoundedMap::<K, u32, N, LentIndexed<'a>, O>::over(seed, slots, cells)
        .map_err(|_| OpenRefused::Overflow { run: slots_run })?;
    let stripes =
        Stripes::over(values, count_needs, width_of(width)).map_err(|_| OpenRefused::Short {
            run: values_run,
            needs: values_needs,
            lent: values_needs,
        })?;
    StripedMap::over(map, stripes).map_err(|_| OpenRefused::Overflow { run: values_run })
}

/// A run of `needs` elements, each made by `make`, on the heap and never given
/// back: what a host lends a machine it opens once for the program's life, the
/// runs then as long-lived as the machine (`<Machine>Needs::for_life`). It is
/// allocated here, before the open, and nothing is allocated after it.
#[cfg(feature = "std")]
pub fn for_life<T: 'static>(needs: usize, make: impl FnMut() -> T) -> &'static mut [T] {
    std::iter::repeat_with(make)
        .take(needs)
        .collect::<Vec<T>>()
        .leak()
}

/// A width the open held to a `uint32`, as an index of the target counts it;
/// [`length`] refused any run of it past what one counts.
fn width_of(width: u32) -> usize {
    usize::try_from(width).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PutOrder, PutOutcome};

    /// A value outside its range is refused, naming it, what was given and the
    /// range; one at either end is taken.
    #[test]
    fn a_value_outside_its_range_is_refused_by_name() {
        assert_eq!(in_range("room", 4, 4, 64), Ok(4));
        assert_eq!(in_range("room", 64, 4, 64), Ok(64));
        let refused = in_range("room", 65, 4, 64);
        assert_eq!(
            refused,
            Err(OpenRefused::OutOfRange {
                value: "room",
                given: 65,
                least: 4,
                most: 64
            })
        );
        assert_eq!(
            refused.map_err(|refused| refused.to_string()),
            Err("the open value 'room' was given 65, outside its range 4..=64".to_string())
        );
        assert!(in_range("room", 3, 4, 64).is_err());
    }

    /// A run's length is the product of its factors, and one past what an
    /// index counts is refused by the run's name.
    #[test]
    fn a_run_past_what_an_index_counts_is_refused() {
        assert_eq!(length("cells", &[]), Ok(1));
        assert_eq!(length("cells", &[3, 4]), Ok(12));
        assert_eq!(length("cells", &[0, u32::MAX]), Ok(0));
        let past = [u32::MAX; 4];
        assert_eq!(
            length("cells", &past),
            Err(OpenRefused::Overflow { run: "cells" })
        );
    }

    /// A run shorter than its need is refused, naming its need and its
    /// length; a longer one is cut to its need.
    #[test]
    fn a_short_run_is_refused_and_a_long_one_cut() {
        let mut run = [0u8; 6];
        assert_eq!(cut("bytes", &mut run, 4).map(|cut| cut.len()), Ok(4));
        assert_eq!(
            cut("bytes", &mut run, 7).map(|cut| cut.len()),
            Err(OpenRefused::Short {
                run: "bytes",
                needs: 7,
                lent: 6
            })
        );
        assert_eq!(
            OpenRefused::Short {
                run: "bytes",
                needs: 7,
                lent: 6
            }
            .to_string(),
            "the run 'bytes' needs 7 elements, and 6 were lent"
        );
    }

    /// A run made for the program's life holds as many elements as it was
    /// asked for, each as it was made.
    #[cfg(feature = "std")]
    #[test]
    fn a_run_for_life_holds_what_it_was_made_with() {
        let run = for_life(3, || LentCell::EMPTY);
        assert_eq!(run.len(), 3);
        assert!(run.iter().all(|cell| *cell == LentCell::EMPTY));
        assert!(for_life(0, || 0u8).is_empty());
    }

    /// A striped map over the runs its opener lent takes the open count of
    /// entries, each value at most the open width, and is refused where a run
    /// is short.
    #[test]
    fn a_striped_map_takes_its_count_and_width_from_the_open() {
        let names = ["last_slots", "last_cells", "last_values"];
        let mut slots: [LentIndexedSlot<u32, u32>; 3] =
            core::array::from_fn(|_| LentIndexedSlot::empty());
        let mut cells = [LentCell::EMPTY; 6];
        let mut values = [0u8; 8];
        let mut map = striped_map::<u32, u8, 16, PutOrder>(
            MapSeed::from_halves(1, 1),
            names,
            (&mut slots, &mut cells, &mut values),
            2,
            4,
        )
        .expect("runs of 3, 6 and 8 hold 2 entries of 4");
        assert_eq!(map.limit(), 2, "the open count, not the lent slots");
        assert_eq!(map.width(), 4);
        assert_eq!(map.put(1, b"abcd"), Ok(PutOutcome::Inserted));
        assert_eq!(map.put(2, b"e"), Ok(PutOutcome::Inserted));
        assert_eq!(map.put(3, b"f"), Ok(PutOutcome::Full));
        assert_eq!(map.get(&1u32), Some(&b"abcd"[..]));

        let mut slots: [LentIndexedSlot<u32, u32>; 3] =
            core::array::from_fn(|_| LentIndexedSlot::empty());
        let mut cells = [LentCell::EMPTY; 6];
        let mut values = [0u8; 8];
        let refused = striped_map::<u32, u8, 16, PutOrder>(
            MapSeed::from_halves(1, 1),
            names,
            (&mut slots, &mut cells, &mut values),
            3,
            4,
        )
        .err();
        assert_eq!(
            refused,
            Some(OpenRefused::Short {
                run: "last_values",
                needs: 12,
                lent: 8
            })
        );
    }
}
