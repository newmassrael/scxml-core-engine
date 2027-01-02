// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A group of a view's rows (docs/adr/0151, D1 and D4): one row per value of
//! its `by`, of the columns its outputs give.
//!
//! Each group holds what its outputs read, and a change of a row changes only
//! its group's: a `count` and a `sum` one running value, an integer sum and a
//! decimal one (docs/adr/0162, D11) exact and a floating one in a long accumulator, rounded once where it is read
//! (D1), so a sum maintained by each change has the bytes of one computed
//! again; a `min`, a `max` and a field the values of the group in their
//! order, each with the count of rows that hold it; a nest the rows of the
//! group in the nest's order, of which it reads the first. So the work of a
//! change is its delta and the places in its group's ordered values that a row
//! leaves and takes (D4).

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use sce_portable_bytes::exact_sum::{ExactSum, Format};

use super::atom::{unproven, Atom};
use super::cut::SortKey;
use super::delta::{Changes, Update};
use super::work::ViewWork;

/// What a sum adds, as its plan prints it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Summed {
    /// Integers, exactly.
    Integer,
    /// Floating numbers, in a long accumulator rounded once into the format.
    Floating(Format),
    /// Decimals of this many fraction digits, exactly: the sum of their
    /// coefficients, at that scale (docs/adr/0162, D11).
    Decimal(u8),
}

/// A column a group gives, as its plan prints it.
pub enum Aggregate<'r> {
    /// A value the group's `by` determines, read of any row of the group.
    Field(&'r dyn Fn(&Atom) -> Atom),
    /// The group's rows.
    Count,
    /// The sum of the values there.
    Sum {
        value: &'r dyn Fn(&Atom) -> Atom,
        of: Summed,
    },
    /// The least value there by D2's comparison, absent where none is.
    Min(&'r dyn Fn(&Atom) -> Atom),
    /// The greatest value there, absent where none is.
    Max(&'r dyn Fn(&Atom) -> Atom),
    /// The group's rows, each the record `row` gives, in the order `place`
    /// gives, cut at `bound`, with the count of them all: the record of the
    /// two, the rows first where `rows_first` says its schema declares them
    /// first (docs/adr/0151, D2).
    Nest {
        place: &'r dyn Fn(&Atom) -> SortKey,
        row: &'r dyn Fn(&Atom) -> Atom,
        bound: usize,
        rows_first: bool,
    },
}

/// What one group holds for one of its outputs.
#[derive(Debug, Clone)]
enum Held {
    /// Each value of the group's rows, with the count of rows that hold it: a
    /// field's, and a minimum's and a maximum's that are there.
    Values(BTreeMap<Atom, u64>),
    Count,
    /// A sum of integers, or of the coefficients of decimals of one scale.
    ExactSum(i128),
    FloatSum(ExactSum),
    /// The group's rows of a nest, by their place.
    Rows(BTreeMap<SortKey, Atom>),
}

/// One group: the count of its rows, and what each output holds.
#[derive(Debug, Clone)]
struct GroupState {
    rows: u64,
    held: Vec<Held>,
}

impl GroupState {
    fn new(outputs: &[Aggregate<'_>]) -> Self {
        Self {
            rows: 0,
            held: outputs
                .iter()
                .map(|output| match output {
                    Aggregate::Field(_) | Aggregate::Min(_) | Aggregate::Max(_) => {
                        Held::Values(BTreeMap::new())
                    }
                    Aggregate::Count => Held::Count,
                    Aggregate::Sum { of, .. } => match of {
                        Summed::Integer | Summed::Decimal(_) => Held::ExactSum(0),
                        Summed::Floating(_) => Held::FloatSum(ExactSum::default()),
                    },
                    Aggregate::Nest { .. } => Held::Rows(BTreeMap::new()),
                })
                .collect(),
        }
    }

    /// The group's row: each output's column, in order.
    fn output(&self, outputs: &[Aggregate<'_>], work: &mut ViewWork) -> Atom {
        Atom::record(
            outputs
                .iter()
                .zip(&self.held)
                .map(|(output, held)| match (output, held) {
                    (Aggregate::Field(_), Held::Values(values)) => {
                        values.keys().next().cloned().unwrap_or(Atom::Absent)
                    }
                    (Aggregate::Min(_), Held::Values(values)) => {
                        values.keys().next().cloned().unwrap_or(Atom::Absent)
                    }
                    (Aggregate::Max(_), Held::Values(values)) => {
                        values.keys().next_back().cloned().unwrap_or(Atom::Absent)
                    }
                    (Aggregate::Count, Held::Count) => Atom::Integer(i128::from(self.rows)),
                    (
                        Aggregate::Sum {
                            of: Summed::Integer,
                            ..
                        },
                        Held::ExactSum(sum),
                    ) => Atom::Integer(*sum),
                    (
                        Aggregate::Sum {
                            of: Summed::Decimal(scale),
                            ..
                        },
                        Held::ExactSum(sum),
                    ) => Atom::Decimal {
                        coefficient: *sum,
                        scale: *scale,
                    },
                    (
                        Aggregate::Sum {
                            of: Summed::Floating(format),
                            ..
                        },
                        Held::FloatSum(sum),
                    ) => {
                        let bits = sum.rounded(*format);
                        match format {
                            Format::Binary32 => Atom::Float32(bits as u32),
                            Format::Binary64 => Atom::Float64(bits),
                        }
                    }
                    (
                        Aggregate::Nest {
                            bound, rows_first, ..
                        },
                        Held::Rows(rows),
                    ) => {
                        let first: Vec<Atom> = rows.values().take(*bound).cloned().collect();
                        work.count_read(first.len() as u64);
                        let (first, total) =
                            (Atom::List(first), Atom::Integer(i128::from(self.rows)));
                        if *rows_first {
                            Atom::record([first, total])
                        } else {
                            Atom::record([total, first])
                        }
                    }
                    _ => unproven("a group's state of the outputs it was made for"),
                }),
        )
    }

    /// Take the row `row` in (`weight` 1) or out (`weight` -1).
    fn take(&mut self, row: &Atom, weight: i64, outputs: &[Aggregate<'_>]) {
        if weight > 0 {
            self.rows += 1;
        } else {
            self.rows -= 1;
        }
        for (output, held) in outputs.iter().zip(self.held.iter_mut()) {
            match (output, held) {
                (Aggregate::Field(value), Held::Values(values)) => {
                    counted(values, value(row), weight);
                }
                (Aggregate::Min(value) | Aggregate::Max(value), Held::Values(values)) => {
                    let value = value(row);
                    if value.is_present() {
                        counted(values, value, weight);
                    }
                }
                (Aggregate::Count, Held::Count) => {}
                (Aggregate::Sum { value, of }, Held::ExactSum(sum)) => {
                    let added = match (value(row), of) {
                        (Atom::Absent, _) => 0,
                        (Atom::Integer(n), Summed::Integer) => n,
                        (Atom::Decimal { coefficient, scale }, Summed::Decimal(at))
                            if scale == *at =>
                        {
                            coefficient
                        }
                        _ => unproven("an integer or a decimal at the scale of its sum"),
                    };
                    // Modulo 2^128: the build proved that the sum of the rows a
                    // group holds fits, and between two changes of one step,
                    // where rows come before others leave, a sum may pass it.
                    *sum = if weight > 0 {
                        sum.wrapping_add(added)
                    } else {
                        sum.wrapping_sub(added)
                    };
                }
                (Aggregate::Sum { value, .. }, Held::FloatSum(sum)) => match value(row) {
                    Atom::Float32(bits) => sum.take(f64::from(f32::from_bits(bits)), weight),
                    Atom::Float64(bits) => sum.take(f64::from_bits(bits), weight),
                    Atom::Integer(n) => sum.take(n as f64, weight),
                    Atom::Absent => {}
                    _ => unproven("a number of a floating sum"),
                },
                (
                    Aggregate::Nest {
                        place, row: fields, ..
                    },
                    Held::Rows(rows),
                ) => {
                    let place = place(row);
                    if weight > 0 {
                        rows.insert(place, fields(row));
                    } else {
                        rows.remove(&place);
                    }
                }
                _ => unproven("a group's state of the outputs it was made for"),
            }
        }
    }
}

/// `value` counted once more (`weight` 1) or once less (`weight` -1) among
/// `values`, and gone when no row holds it.
fn counted(values: &mut BTreeMap<Atom, u64>, value: Atom, weight: i64) {
    if weight > 0 {
        *values.entry(value).or_insert(0) += 1;
    } else if let Some(count) = values.get_mut(&value) {
        *count -= 1;
        if *count == 0 {
            values.remove(&value);
        }
    }
}

/// The state of a group: each group's, by the value of its `by`.
#[derive(Debug, Clone, Default)]
pub struct Group {
    groups: BTreeMap<Atom, GroupState>,
}

impl Group {
    /// No group.
    pub fn new() -> Self {
        Self::default()
    }

    /// Take in the changes `input`: `by` gives a row's group, `outputs` the
    /// group's columns and `key` the key of a group's row (D2). Gives the
    /// change of each group a row of `input` is of.
    pub fn apply(
        &mut self,
        input: Vec<Update>,
        by: impl Fn(&Atom) -> Atom,
        outputs: &[Aggregate<'_>],
        key: impl Fn(&Atom) -> Atom,
        work: &mut ViewWork,
    ) -> Vec<Update> {
        // Each group's row before its first change of this step.
        let mut before: BTreeMap<Atom, Option<Atom>> = BTreeMap::new();
        for update in input {
            for (row, weight) in [(update.old, -1), (update.new, 1)] {
                let Some(row) = row else { continue };
                let group = by(&row);
                work.count_read(1);
                if !before.contains_key(&group) {
                    let was = self
                        .groups
                        .get(&group)
                        .map(|state| state.output(outputs, work));
                    before.insert(group.clone(), was);
                }
                self.groups
                    .entry(group)
                    .or_insert_with(|| GroupState::new(outputs))
                    .take(&row, weight, outputs);
            }
        }
        let mut changes = Changes::new();
        for (group, was) in before {
            let is = match self.groups.get(&group) {
                Some(state) if state.rows > 0 => Some(state.output(outputs, work)),
                _ => {
                    self.groups.remove(&group);
                    None
                }
            };
            if let Some(was) = was {
                changes.remove(key(&was), was);
            }
            if let Some(is) = is {
                changes.insert(key(&is), is);
            }
        }
        changes.into_updates(work)
    }
}

#[cfg(test)]
mod tests {
    use super::{Aggregate, Group, Summed};
    use crate::view_maintenance::{Atom, Format, SortKey, Term, Update, ViewWork};
    use alloc::vec;

    /// A row `[project, task, hours]`.
    fn row(project: i128, task: i128, hours: f32) -> Atom {
        Atom::record([
            Atom::Integer(project),
            Atom::Integer(task),
            Atom::float32(hours),
        ])
    }

    fn put(row: Atom) -> Update {
        Update {
            key: Atom::record([row.part(1).clone()]),
            old: None,
            new: Some(row),
        }
    }

    #[test]
    fn a_group_counts_sums_and_nests_its_rows_and_goes_with_its_last_row() {
        let project = |row: &Atom| row.part(0).clone();
        let hours = |row: &Atom| row.part(2).clone();
        let place = |row: &Atom| SortKey::of([Term::new(row.part(1).clone(), true, true)]);
        let task = |row: &Atom| row.part(1).clone();
        let outputs = [
            Aggregate::Field(&project),
            Aggregate::Count,
            Aggregate::Sum {
                value: &hours,
                of: Summed::Floating(Format::Binary32),
            },
            Aggregate::Min(&hours),
            Aggregate::Max(&hours),
            Aggregate::Nest {
                place: &place,
                row: &task,
                bound: 1,
                rows_first: true,
            },
        ];
        let by = |row: &Atom| Atom::record([row.part(0).clone()]);
        let key = |row: &Atom| Atom::record([row.part(0).clone()]);
        let mut group = Group::new();
        let mut work = ViewWork::default();
        let out = group.apply(
            vec![
                put(row(1, 10, 1.5)),
                put(row(1, 11, 0.25)),
                put(row(2, 12, 4.0)),
            ],
            by,
            &outputs,
            key,
            &mut work,
        );
        assert_eq!(out.len(), 2);
        let first = out[0].new.as_ref().unwrap();
        assert_eq!(*first.part(1), Atom::Integer(2));
        assert_eq!(*first.part(2), Atom::float32(1.75));
        assert_eq!(*first.part(3), Atom::float32(0.25));
        assert_eq!(*first.part(4), Atom::float32(1.5));
        // The nest of one row: the task first by its descending number.
        assert_eq!(*first.at(&[5, 0, 0]), Atom::Integer(11));
        assert_eq!(*first.at(&[5, 1]), Atom::Integer(2));
        // The last row of project 2 goes, and its group with it.
        let gone = Update {
            key: Atom::record([Atom::Integer(12)]),
            old: Some(row(2, 12, 4.0)),
            new: None,
        };
        let out = group.apply(vec![gone], by, &outputs, key, &mut work);
        assert_eq!(out.len(), 1);
        assert!(out[0].new.is_none());
    }

    /// docs/adr/0162, D11: a sum of decimals is the sum of their coefficients at
    /// its scale, an absent one adding nothing; a row removed is taken out of it,
    /// and one added before another leaves does not stop it where the two
    /// together pass 128 bits.
    #[test]
    fn a_decimal_sum_is_exact_at_its_scale_whatever_order_rows_change_in() {
        let project = |row: &Atom| row.part(0).clone();
        let amount = |row: &Atom| row.part(2).clone();
        let outputs = [
            Aggregate::Field(&project),
            Aggregate::Sum {
                value: &amount,
                of: Summed::Decimal(2),
            },
        ];
        let by = |row: &Atom| Atom::record([row.part(0).clone()]);
        let of = |id: i128, coefficient: Option<i128>| {
            Atom::record([
                Atom::Integer(1),
                Atom::Integer(id),
                coefficient.map_or(Atom::Absent, |coefficient| Atom::Decimal {
                    coefficient,
                    scale: 2,
                }),
            ])
        };
        let gone = |row: Atom| Update {
            key: Atom::record([row.part(1).clone()]),
            old: Some(row),
            new: None,
        };
        let mut group = Group::new();
        let mut work = ViewWork::default();
        let mut sum = |updates| {
            let out = group.apply(updates, by, &outputs, by, &mut work);
            match out[0].new.as_ref().expect("the group holds a row").part(1) {
                Atom::Decimal { coefficient, scale } => (*coefficient, *scale),
                other => panic!("{other:?} is no decimal"),
            }
        };
        assert_eq!(sum(vec![put(of(1, None))]), (0, 2));
        assert_eq!(
            sum(vec![put(of(2, Some(250))), put(of(3, Some(-1)))]),
            (249, 2)
        );
        assert_eq!(sum(vec![gone(of(2, Some(250)))]), (-1, 2));
        let most = 10i128.pow(38) - 1;
        assert_eq!(sum(vec![put(of(4, Some(most)))]), (most - 1, 2));
        assert_eq!(
            sum(vec![put(of(5, Some(most - 5))), gone(of(4, Some(most)))]),
            (most - 6, 2)
        );
    }

    #[test]
    fn a_nest_whose_schema_declares_its_total_first_gives_it_first() {
        let place = |row: &Atom| SortKey::of([Term::new(row.part(1).clone(), false, true)]);
        let task = |row: &Atom| row.part(1).clone();
        let outputs = [Aggregate::Nest {
            place: &place,
            row: &task,
            bound: 5,
            rows_first: false,
        }];
        let by = |row: &Atom| Atom::record([row.part(0).clone()]);
        let mut work = ViewWork::default();
        let out = Group::new().apply(
            vec![put(row(1, 10, 1.0)), put(row(1, 11, 2.0))],
            by,
            &outputs,
            by,
            &mut work,
        );
        let nest = out[0].new.as_ref().unwrap().part(0);
        assert_eq!(*nest.part(0), Atom::Integer(2));
        assert_eq!(*nest.at(&[1, 1]), Atom::Integer(11));
    }
}
