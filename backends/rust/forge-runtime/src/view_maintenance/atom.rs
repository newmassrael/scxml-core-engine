// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A value as the operators of a view hold it (docs/adr/0151, D2): a number, a
//! decimal by its coefficient and its scale (docs/adr/0162, D2), a truth, a text, bytes, a list, a record by its fields in the order its schema
//! declares them, or the absent value of an optional type and of the right side
//! of a left join that met no row. A row of an operator is an atom too: a record
//! of the rows of each alias before a projection, a record of its columns after
//! one.

use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;

use sce_portable_bytes::compare::{bytes, integer, list, then, truth};
use sce_portable_bytes::decimal::{exact, Decimal};
use sce_portable_bytes::float::{canonical32, canonical64, float32, float64};
use sce_portable_bytes::{BoundedList, CapacityExceeded, ListStorage, SceBytes, SceString};

use crate::json_object::JsonObject;

/// A value of a view's rows.
///
/// An enum's value is the number its document declares for it (docs/adr/0047),
/// which is the order D2 gives it. A floating number is held as its bits, every
/// NaN as the one NaN docs/adr/0101 writes ([`Atom::float32`],
/// [`Atom::float64`]), so two atoms compare equal exactly when they are one
/// value.
#[derive(Debug, Clone)]
pub enum Atom {
    /// An optional value that is not there.
    Absent,
    Truth(bool),
    /// An integer of any width the language has, and an enum's number.
    Integer(i128),
    /// A `float32`, by its bits.
    Float32(u32),
    /// A `float64`, by its bits.
    Float64(u64),
    /// A decimal of `scale` fraction digits, `coefficient 10^-scale`.
    Decimal {
        coefficient: i128,
        scale: u8,
    },
    Text(String),
    Bytes(Vec<u8>),
    List(Vec<Atom>),
    /// A record's fields, in the order its schema declares them; a row of an
    /// operator, its aliases or its columns in the order of the plan.
    Record(Vec<Atom>),
}

/// The absent value every read past what a record holds answers.
static ABSENT: Atom = Atom::Absent;

impl Atom {
    /// A `float32`, a NaN as the one NaN.
    pub fn float32(x: f32) -> Self {
        Self::Float32(canonical32(x).to_bits())
    }

    /// A `float64`, a NaN as the one NaN.
    pub fn float64(x: f64) -> Self {
        Self::Float64(canonical64(x).to_bits())
    }

    /// A decimal, its scale its type's.
    pub fn decimal<D: Decimal>(value: D) -> Self {
        Self::Decimal {
            coefficient: value.coefficient(),
            scale: D::SCALE,
        }
    }

    /// A text.
    pub fn text(text: &str) -> Self {
        Self::Text(String::from(text))
    }

    /// A byte string.
    pub fn bytes(data: &[u8]) -> Self {
        Self::Bytes(data.to_vec())
    }

    /// A record of `fields`, in order.
    pub fn record(fields: impl IntoIterator<Item = Atom>) -> Self {
        Self::Record(fields.into_iter().collect())
    }

    /// A list of `items`, in order.
    pub fn list(items: impl IntoIterator<Item = Atom>) -> Self {
        Self::List(items.into_iter().collect())
    }

    /// Whether the value is there.
    pub fn is_present(&self) -> bool {
        !matches!(self, Self::Absent)
    }

    /// The part at `at` of a record or a list: absent where it holds none, or
    /// the value is absent itself.
    pub fn part(&self, at: usize) -> &Atom {
        match self {
            Self::Record(parts) | Self::List(parts) => parts.get(at).unwrap_or(&ABSENT),
            _ => &ABSENT,
        }
    }

    /// The part `path` names, each step a part of the one before
    /// ([`Atom::part`]): a name of a row, `t.row.due` as the positions of
    /// `t` among the row's aliases, of `row` in it and of `due` among the
    /// record's fields.
    pub fn at(&self, path: &[usize]) -> &Atom {
        path.iter().fold(self, |atom, at| atom.part(*at))
    }

    /// The parts of a record or a list, none of any other value.
    pub fn parts(&self) -> &[Atom] {
        match self {
            Self::Record(parts) | Self::List(parts) => parts,
            _ => &[],
        }
    }

    /// The truth the value is, where the build proved it one.
    #[track_caller]
    pub fn as_truth(&self) -> bool {
        match self {
            Self::Truth(held) => *held,
            _ => unproven("a truth"),
        }
    }

    /// The integer the value is, in the type of the place it is stored in,
    /// where the build proved it an integer that place holds.
    #[track_caller]
    pub fn as_integer<T: TryFrom<i128>>(&self) -> T {
        match self {
            Self::Integer(n) => {
                T::try_from(*n).unwrap_or_else(|_| unproven("an integer its place holds"))
            }
            _ => unproven("an integer"),
        }
    }

    /// The `float32` the value is, where the build proved it one.
    #[track_caller]
    pub fn as_float32(&self) -> f32 {
        match self {
            Self::Float32(bits) => f32::from_bits(*bits),
            _ => unproven("a float32"),
        }
    }

    /// The `float64` the value is, where the build proved it one.
    #[track_caller]
    pub fn as_float64(&self) -> f64 {
        match self {
            Self::Float64(bits) => f64::from_bits(*bits),
            _ => unproven("a float64"),
        }
    }

    /// The decimal the value is, in the type of the place it is stored in, where
    /// the build proved it a decimal that place holds, at its scale.
    #[track_caller]
    pub fn as_decimal<D: Decimal>(&self) -> D {
        match self {
            Self::Decimal { coefficient, scale } if *scale == D::SCALE => {
                D::from_coefficient(*coefficient)
                    .unwrap_or_else(|| unproven("a decimal its place holds"))
            }
            _ => unproven("a decimal at the scale of its place"),
        }
    }

    /// The text the value is, where the build proved it one.
    #[track_caller]
    pub fn as_text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            _ => unproven("a text"),
        }
    }

    /// The bytes the value is, where the build proved it a byte string.
    #[track_caller]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Bytes(data) => data,
            _ => unproven("a byte string"),
        }
    }

    /// The position of the value's kind among the kinds, the tag of a value
    /// of several shapes: an absent value first, as D2 places it.
    fn kind(&self) -> i128 {
        match self {
            Self::Absent => 0,
            Self::Truth(_) => 1,
            Self::Integer(_) => 2,
            Self::Float32(_) => 3,
            Self::Float64(_) => 4,
            Self::Decimal { .. } => 5,
            Self::Text(_) => 6,
            Self::Bytes(_) => 7,
            Self::List(_) => 8,
            Self::Record(_) => 9,
        }
    }
}

/// The one total comparison of every value (docs/adr/0151, D2): an absent
/// value before every value there; `false` before `true`; an integer by its
/// number; a floating number by IEEE 754-2019 totalOrder; a decimal by the number
/// it denotes, whatever its scale (docs/adr/0162, D2), so one number is one key of
/// an operator's state however its column writes it; a text by its code points, which is the order of its UTF-8 bytes, and bytes as unsigned bytes,
/// a prefix first; a list by its elements and a record by its fields in the
/// order its schema declares them, a prefix first. Two values of different
/// kinds, which no value of one type holds, are told apart by their kinds.
pub fn compare(a: &Atom, b: &Atom) -> Ordering {
    then(
        integer(a.kind(), b.kind()),
        match (a, b) {
            (Atom::Truth(a), Atom::Truth(b)) => truth(*a, *b),
            (Atom::Integer(a), Atom::Integer(b)) => integer(*a, *b),
            (Atom::Float32(a), Atom::Float32(b)) => float32(*a, *b),
            (Atom::Float64(a), Atom::Float64(b)) => float64(*a, *b),
            (
                Atom::Decimal {
                    coefficient: a,
                    scale: of_a,
                },
                Atom::Decimal {
                    coefficient: b,
                    scale: of_b,
                },
            ) => {
                // Two of one column are ordered as their coefficients are.
                if of_a == of_b {
                    integer(*a, *b)
                } else {
                    exact::compare(*a, u32::from(*of_a), *b, u32::from(*of_b))
                }
            }
            (Atom::Text(a), Atom::Text(b)) => bytes(a.as_bytes(), b.as_bytes()),
            (Atom::Bytes(a), Atom::Bytes(b)) => bytes(a, b),
            (Atom::List(a), Atom::List(b)) | (Atom::Record(a), Atom::Record(b)) => {
                list(a.len(), b.len(), |at| compare(&a[at], &b[at]))
            }
            _ => Ordering::Equal,
        },
    )
}

/// D2's comparison: two atoms are one value exactly when it says equal.
impl PartialEq for Atom {
    fn eq(&self, other: &Self) -> bool {
        compare(self, other) == Ordering::Equal
    }
}

impl Eq for Atom {}

impl PartialOrd for Atom {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Atom {
    fn cmp(&self, other: &Self) -> Ordering {
        compare(self, other)
    }
}

/// The stop of a value the build proved of a kind, or within its place, that
/// was not: the build types every expression of a view, proves each total and
/// proves each stored value fits its place (docs/adr/0133), so no run reaches
/// this, as no run reaches the absent arm of a proven optional.
#[cold]
#[inline(never)]
#[track_caller]
pub fn unproven(what: &str) -> ! {
    panic!("a value of a view the build proved {what} was not (docs/adr/0151, D1)")
}

/// The JSON object of no schema whose canonical text `atom` holds, in a place whose three
/// bounds the build proved are each at least its own (docs/adr/0163, "Amendment
/// (2026-12-27)"). The atom was made of such a value and no operator changes one, so its text is
/// not read again.
#[track_caller]
pub fn json_object_in<const B: usize, const D: usize, const K: usize, S: ListStorage>(
    atom: &Atom,
) -> JsonObject<B, D, K, S> {
    JsonObject::of_its_text(atom.as_text())
        .unwrap_or_else(|| unproven("a JSON object within its place's bounds"))
}

/// The text `atom` holds, in a place of at most `N` bytes the build proved it
/// fits.
#[track_caller]
pub fn text_in<const N: usize, S: ListStorage>(atom: &Atom) -> SceString<N, S> {
    SceString::from_text(atom.as_text())
        .unwrap_or_else(|CapacityExceeded| unproven("a text within its place's bound"))
}

/// The bytes `atom` holds, in a place of at most `N` bytes the build proved
/// they fit.
#[track_caller]
pub fn bytes_in<const N: usize, S: ListStorage>(atom: &Atom) -> SceBytes<N, S> {
    SceBytes::from_slice(atom.as_bytes())
        .unwrap_or_else(|CapacityExceeded| unproven("bytes within their place's bound"))
}

/// The list of `each` of every atom of `items`, in a place of at most `N`
/// elements the build proved they fit: a list a value holds, and the rows of
/// a value's cut.
#[track_caller]
pub fn list_in<'a, T, const N: usize, S: ListStorage>(
    items: impl IntoIterator<Item = &'a Atom>,
    each: impl FnMut(&'a Atom) -> T,
) -> BoundedList<T, N, S> {
    BoundedList::try_from_iter(items.into_iter().map(each))
        .unwrap_or_else(|CapacityExceeded| unproven("a list within its place's bound"))
}

/// The count `n` in the unsigned integer the build proved holds every count
/// of its rows (D8).
#[track_caller]
pub fn count<T: TryFrom<usize>>(n: usize) -> T {
    T::try_from(n).unwrap_or_else(|_| unproven("a count its place holds"))
}

#[cfg(test)]
mod tests {
    use super::{compare, Atom};
    use alloc::vec;
    use core::cmp::Ordering;
    use sce_portable_bytes::decimal::Decimal32;

    #[test]
    fn an_absent_value_is_first_and_a_record_is_ordered_by_its_fields() {
        assert_eq!(
            compare(&Atom::Absent, &Atom::Integer(i128::MIN)),
            Ordering::Less
        );
        assert_eq!(
            compare(&Atom::float64(-0.0), &Atom::float64(0.0)),
            Ordering::Less
        );
        assert_eq!(
            compare(&Atom::float64(f64::INFINITY), &Atom::float64(f64::NAN)),
            Ordering::Less
        );
        assert_eq!(Atom::float64(-f64::NAN), Atom::float64(f64::NAN));
        let a = Atom::Record(vec![Atom::Integer(1), Atom::text("b")]);
        let b = Atom::Record(vec![Atom::Integer(1), Atom::text("c")]);
        assert_eq!(compare(&a, &b), Ordering::Less);
        assert_eq!(
            compare(&Atom::text("ab"), &Atom::text("abc")),
            Ordering::Less
        );
    }

    /// docs/adr/0162, D2: two decimals are ordered by their numbers at one scale
    /// and at two, so a map finds one by the other's.
    #[test]
    fn a_decimal_is_one_key_whatever_its_scale() {
        let of = |coefficient, scale| Atom::Decimal { coefficient, scale };
        assert_eq!(compare(&of(250, 2), &of(250, 2)), Ordering::Equal);
        assert_eq!(compare(&of(-251, 2), &of(-250, 2)), Ordering::Less);
        assert_eq!(compare(&of(25, 1), &of(250, 2)), Ordering::Equal);
        assert_eq!(compare(&of(25, 1), &of(251, 2)), Ordering::Less);
        let held: alloc::collections::BTreeMap<Atom, u8> = [(of(250, 2), 1)].into();
        assert_eq!(held.get(&of(25, 1)), Some(&1));
        assert_eq!(held.get(&of(25, 2)), None);
    }

    #[test]
    fn a_decimal_is_its_types_value_at_its_types_scale() {
        let price = Decimal32::<9, 2>::constant(-250);
        let atom = Atom::decimal(price);
        assert!(matches!(
            atom,
            Atom::Decimal {
                coefficient: -250,
                scale: 2
            }
        ));
        assert_eq!(atom.as_decimal::<Decimal32<9, 2>>(), price);
    }

    #[test]
    #[should_panic(expected = "a decimal at the scale of its place was not")]
    fn a_decimal_of_another_scale_is_unreachable() {
        let _ = Atom::decimal(Decimal32::<9, 2>::constant(1)).as_decimal::<Decimal32<9, 3>>();
    }

    #[test]
    fn a_path_past_what_a_record_holds_is_absent() {
        let row = Atom::Record(vec![Atom::Record(vec![
            Atom::Integer(7),
            Atom::Record(vec![Atom::Truth(true)]),
        ])]);
        assert_eq!(*row.at(&[0, 1, 0]), Atom::Truth(true));
        assert_eq!(*row.at(&[0, 1, 3]), Atom::Absent);
        assert_eq!(*Atom::Absent.at(&[0, 1]), Atom::Absent);
    }

    #[test]
    #[should_panic(expected = "the build proved an integer its place holds was not")]
    fn an_integer_past_its_place_is_unreachable() {
        let _: u8 = Atom::Integer(256).as_integer();
    }
}
