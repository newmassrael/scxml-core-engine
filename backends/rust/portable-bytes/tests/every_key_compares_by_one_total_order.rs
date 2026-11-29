// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Every key compares by one total order (docs/adr/0151, D2; docs/adr/0165,
//! D2 and C0): an integer by its number, a text by its code points with a
//! prefix first, a record by the first field that differs in the order its
//! schema declares them, an absent value first, and two keys equal exactly
//! when they are one key, which is the map's own equality (docs/adr/0108, D1).

use core::cmp::Ordering;

use sce_portable_bytes::{
    compare, BoundedSet, FieldAtoms, Inline, KeyAtom, MapKey, MapSeed, PutOutcome, RecordAtoms,
};

/// A record key of three fields, made a key as a generated record is: its
/// fields' atoms in the order the schema declares them.
#[derive(Debug, Clone, Copy)]
struct Route {
    area: i16,
    name: &'static str,
    up: bool,
}

impl MapKey for Route {
    const ATOMS: usize = RecordAtoms::<Self>::new()
        .field(|key| &key.area)
        .field(|key| &key.name)
        .field(|key| &key.up)
        .atoms();

    fn atom(&self, at: usize) -> KeyAtom<'_> {
        FieldAtoms::at(at)
            .field(&self.area)
            .field(self.name)
            .field(&self.up)
            .atom()
    }
}

const fn route(area: i16, name: &'static str, up: bool) -> Route {
    Route { area, name, up }
}

/// Keys of one type that differ at every field, and that hold one key twice.
const ROUTES: [Route; 9] = [
    route(-1, "b", false),
    route(-1, "b", true),
    route(0, "", false),
    route(0, "a", true),
    route(0, "ab", false),
    route(1, "a", false),
    route(1, "a", false),
    route(i16::MIN, "z", true),
    route(i16::MAX, "\u{e9}", false),
];

#[test]
fn signed_integers_compare_by_number_across_zero() {
    assert_eq!(compare::keys(&-1i64, &0i64), Ordering::Less);
    assert_eq!(compare::keys(&0i64, &1i64), Ordering::Less);
    assert_eq!(compare::keys(&i64::MIN, &i64::MAX), Ordering::Less);
    assert_eq!(compare::keys(&0i8, &i8::MIN), Ordering::Greater);
    assert_eq!(compare::keys(&-1i32, &-1i32), Ordering::Equal);
    // A key looked up by a value of another width is the same number.
    assert_eq!(compare::keys(&-1i8, &0u64), Ordering::Less);
    assert_eq!(compare::keys(&u64::MAX, &0u64), Ordering::Greater);
    assert_eq!(compare::integer(-1, 1), Ordering::Less);
}

#[test]
fn a_texts_prefix_is_before_what_extends_it() {
    assert_eq!(compare::keys("ab", "abc"), Ordering::Less);
    assert_eq!(compare::keys("abc", "ab"), Ordering::Greater);
    assert_eq!(compare::keys("", "a"), Ordering::Less);
    assert_eq!(compare::keys("ab", "ab"), Ordering::Equal);
    // By code point, with no collation: an upper case letter before every
    // lower case one, U+00E9 after "z", U+FFFF before U+10000.
    assert_eq!(compare::keys("Z", "a"), Ordering::Less);
    assert_eq!(compare::keys("\u{e9}", "z"), Ordering::Greater);
    assert_eq!(compare::keys("\u{ffff}", "\u{10000}"), Ordering::Less);
    // A byte string's bytes are unsigned: 0x80 is after 0x7f.
    assert_eq!(compare::bytes(&[0x80], &[0x7f]), Ordering::Greater);
    assert_eq!(compare::bytes(&[1, 2], &[1, 2, 0]), Ordering::Less);
}

#[test]
fn a_record_is_decided_by_the_first_field_that_differs() {
    // The first field decides, though every later one is the other way.
    assert_eq!(
        compare::keys(&route(1, "z", true), &route(2, "a", false)),
        Ordering::Less
    );
    // The first equal, the second decides.
    assert_eq!(
        compare::keys(&route(1, "a", true), &route(1, "b", false)),
        Ordering::Less
    );
    // The first two equal, the last decides: false before true.
    assert_eq!(
        compare::keys(&route(1, "a", true), &route(1, "a", false)),
        Ordering::Greater
    );
    // A text field's prefix is before what extends it inside a record too,
    // and the next field is read only where the text is equal.
    assert_eq!(
        compare::keys(&route(0, "a", true), &route(0, "ab", false)),
        Ordering::Less
    );
    assert_eq!(
        compare::then(Ordering::Less, Ordering::Greater),
        Ordering::Less
    );
    assert_eq!(
        compare::then(Ordering::Equal, Ordering::Greater),
        Ordering::Greater
    );
}

#[test]
fn an_absent_value_is_first() {
    let by = |a: &i64, b: &i64| compare::keys(a, b);
    assert_eq!(compare::optional(None, Some(&i64::MIN), by), Ordering::Less);
    assert_eq!(
        compare::optional(Some(&i64::MIN), None, by),
        Ordering::Greater
    );
    assert_eq!(compare::optional::<i64>(None, None, by), Ordering::Equal);
    assert_eq!(compare::optional(Some(&-1), Some(&1), by), Ordering::Less);
    assert_eq!(compare::optional(Some(&1), Some(&1), by), Ordering::Equal);
}

#[test]
fn two_keys_compare_equal_exactly_when_they_are_one_key() {
    for a in ROUTES {
        let mut set: BoundedSet<Route, 1, Inline> =
            BoundedSet::with_seed(MapSeed::from_halves(0x5ce, 0x0108));
        assert_eq!(set.put(a), PutOutcome::Inserted);
        for b in ROUTES {
            assert_eq!(
                compare::keys(&a, &b) == Ordering::Equal,
                set.contains_key(&b),
                "{a:?} and {b:?}"
            );
        }
    }
    // A key and a value of another type with the same atoms are one key.
    assert_eq!(compare::keys(&7u8, &7i64), Ordering::Equal);
    assert_eq!(compare::keys("ab", b"ab"), Ordering::Equal);
}

#[test]
fn the_comparison_of_keys_is_a_total_order() {
    for a in ROUTES {
        for b in ROUTES {
            assert_eq!(
                compare::keys(&a, &b),
                compare::keys(&b, &a).reverse(),
                "{a:?} and {b:?}"
            );
            for c in ROUTES {
                if compare::keys(&a, &b).is_le() && compare::keys(&b, &c).is_le() {
                    assert!(compare::keys(&a, &c).is_le(), "{a:?}, {b:?} and {c:?}");
                }
            }
        }
    }
}
