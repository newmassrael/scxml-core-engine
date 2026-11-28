// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The comparison of every value (docs/adr/0151, D2), as Verus reads it, and
//! the laws that make it one total order (docs/adr/0165, D8, C0).
//!
//! This file holds specification functions and lemmas, and nothing that runs.
//! A file proved against it includes it by path under `cfg(verus_only)`, and
//! no crate depends on it, so a dependency points from each user to the
//! specification and never from a build tool to a runtime. It is changed by a
//! commit of its own that names its reason (docs/adr/0115, D11).
//!
//! What it says:
//!
//! - An integer is compared by its number ([`integer`]); `false` is before
//!   `true` ([`truth`]); a byte is compared as the unsigned number it is
//!   ([`byte`]).
//! - Every other comparison is made of one combinator, [`then`]: the first
//!   part that differs decides, and the second part is read only where the
//!   first is equal. A record is [`then`] of its fields in the order its
//!   schema declares them ([`pair`], nested); a value of several record
//!   shapes is [`then`] of its tag and then its record ([`tagged`]); an
//!   optional value is [`then`] of whether it is there and then its value, so
//!   an absent value is first ([`optional`]); and a list is an optional head
//!   followed by the rest, element by element, so a prefix is before what
//!   extends it ([`list`]). A text and a byte string are lists of bytes, and
//!   the order of a text's UTF-8 bytes is the order of its code points.
//! - [`is_total_order`] is what a comparison must be: each pair compares as
//!   its reverse reversed, two values compare equal exactly when they are one
//!   value, and a value below one that is below a third is below the third.
//!   Each scalar's comparison is one ([`lemma_integer_is_total`],
//!   [`lemma_truth_is_total`], [`lemma_byte_is_total`]), and each way of
//!   making one of parts keeps it ([`lemma_pair_is_total`],
//!   [`lemma_tagged_is_total`], [`lemma_optional_is_total`],
//!   [`lemma_list_is_total`]).

use core::cmp::Ordering;
use vstd::prelude::*;

verus! {

/// What `b` against `a` is when `a` against `b` is `order`.
pub open spec fn reversed(order: Ordering) -> Ordering {
    match order {
        Ordering::Less => Ordering::Greater,
        Ordering::Equal => Ordering::Equal,
        Ordering::Greater => Ordering::Less,
    }
}

/// A comparison that is a total order of the values of `T`: each pair compares
/// as its reverse reversed, two values compare equal exactly when they are one
/// value, and a value below one that is below a third is below the third.
pub open spec fn is_total_order<T>(cmp: spec_fn(T, T) -> Ordering) -> bool {
    &&& forall|a: T, b: T| #[trigger] cmp(a, b) == reversed(cmp(b, a))
    &&& forall|a: T, b: T| (#[trigger] cmp(a, b) == Ordering::Equal) <==> a == b
    &&& forall|a: T, b: T, c: T|
        #![trigger cmp(a, b), cmp(b, c)]
        cmp(a, b) == Ordering::Less && cmp(b, c) == Ordering::Less ==> cmp(a, c)
            == Ordering::Less
}

/// The one combinator: the first part that differs decides, and `second` is
/// read only where `first` is equal.
pub open spec fn then(first: Ordering, second: Ordering) -> Ordering {
    if first == Ordering::Equal {
        second
    } else {
        first
    }
}

/// An integer, by its number: a negative one before zero, whatever its width.
pub open spec fn integer(a: int, b: int) -> Ordering {
    if a < b {
        Ordering::Less
    } else if a == b {
        Ordering::Equal
    } else {
        Ordering::Greater
    }
}

/// `false` before `true`.
pub open spec fn truth(a: bool, b: bool) -> Ordering {
    integer(
        if a {
            1int
        } else {
            0int
        },
        if b {
            1int
        } else {
            0int
        },
    )
}

/// A byte, as the unsigned number it is.
pub open spec fn byte(a: u8, b: u8) -> Ordering {
    integer(a as int, b as int)
}

/// [`integer`] as a comparison.
pub open spec fn by_integer() -> spec_fn(int, int) -> Ordering {
    |a: int, b: int| integer(a, b)
}

/// [`truth`] as a comparison.
pub open spec fn by_truth() -> spec_fn(bool, bool) -> Ordering {
    |a: bool, b: bool| truth(a, b)
}

/// [`byte`] as a comparison.
pub open spec fn by_byte() -> spec_fn(u8, u8) -> Ordering {
    |a: u8, b: u8| byte(a, b)
}

/// A value of two parts, `first` declared before `second`: a record of two
/// fields, and of more as a field and the record of the rest.
pub open spec fn pair<A, B>(
    first: spec_fn(A, A) -> Ordering,
    second: spec_fn(B, B) -> Ordering,
) -> spec_fn((A, B), (A, B)) -> Ordering {
    |x: (A, B), y: (A, B)| then(first(x.0, y.0), second(x.1, y.1))
}

/// A value of several shapes, each told by its `tag`, the order its document
/// declares them: by its tag, and then, within one shape, by `within`.
pub open spec fn tagged<T>(
    tag: spec_fn(T) -> int,
    within: spec_fn(T, T) -> Ordering,
) -> spec_fn(T, T) -> Ordering {
    |x: T, y: T| then(integer(tag(x), tag(y)), within(x, y))
}

/// `within` is a total order of the values of each one shape.
pub open spec fn is_total_within<T>(
    tag: spec_fn(T) -> int,
    within: spec_fn(T, T) -> Ordering,
) -> bool {
    &&& forall|a: T, b: T| tag(a) == tag(b) ==> #[trigger] within(a, b) == reversed(within(b, a))
    &&& forall|a: T, b: T|
        tag(a) == tag(b) ==> ((#[trigger] within(a, b) == Ordering::Equal) <==> a == b)
    &&& forall|a: T, b: T, c: T|
        #![trigger within(a, b), within(b, c)]
        tag(a) == tag(b) && tag(b) == tag(c) && within(a, b) == Ordering::Less && within(b, c)
            == Ordering::Less ==> within(a, c) == Ordering::Less
}

/// Whether an optional value is there: its tag.
pub open spec fn present<T>() -> spec_fn(Option<T>) -> int {
    |x: Option<T>|
        if x is Some {
            1int
        } else {
            0int
        }
}

/// Two optional values that are both there, by `by`; any other two are one shape.
pub open spec fn present_values<T>(
    by: spec_fn(T, T) -> Ordering,
) -> spec_fn(Option<T>, Option<T>) -> Ordering {
    |x: Option<T>, y: Option<T>|
        match (x, y) {
            (Option::Some(u), Option::Some(v)) => by(u, v),
            _ => Ordering::Equal,
        }
}

/// An optional value: an absent one before every value there, and two that are
/// there by `by`, as the sum `none | some(T)` is ordered.
pub open spec fn optional<T>(
    by: spec_fn(T, T) -> Ordering,
) -> spec_fn(Option<T>, Option<T>) -> Ordering {
    tagged(present(), present_values(by))
}

/// Two lists from position `at` on: while both have an element there, the
/// elements by `by` and then the rest; where one has none, it is first, as an
/// absent value is, so a prefix is before what extends it.
pub open spec fn list_from<T>(
    a: Seq<T>,
    b: Seq<T>,
    by: spec_fn(T, T) -> Ordering,
    at: int,
) -> Ordering
    decreases a.len() - at,
{
    if at < a.len() && at < b.len() {
        then(by(a[at], b[at]), list_from(a, b, by, at + 1))
    } else {
        truth(at < a.len(), at < b.len())
    }
}

/// A list, element by element, a prefix before what extends it.
pub open spec fn list<T>(by: spec_fn(T, T) -> Ordering) -> spec_fn(Seq<T>, Seq<T>) -> Ordering {
    |a: Seq<T>, b: Seq<T>| list_from(a, b, by, 0)
}

/// An integer's comparison is a total order.
pub proof fn lemma_integer_is_total()
    ensures
        is_total_order(by_integer()),
{
    let cmp = by_integer();
    assert forall|a: int, b: int| #[trigger] cmp(a, b) == reversed(cmp(b, a)) by {
        assert(cmp(a, b) == integer(a, b));
        assert(cmp(b, a) == integer(b, a));
    }
    assert forall|a: int, b: int| (#[trigger] cmp(a, b) == Ordering::Equal) <==> a == b by {
        assert(cmp(a, b) == integer(a, b));
    }
    assert forall|a: int, b: int, c: int|
        #![trigger cmp(a, b), cmp(b, c)]
        cmp(a, b) == Ordering::Less && cmp(b, c) == Ordering::Less implies cmp(a, c)
            == Ordering::Less by {
        assert(cmp(a, b) == integer(a, b));
        assert(cmp(b, c) == integer(b, c));
        assert(cmp(a, c) == integer(a, c));
    }
}

/// A truth's comparison is a total order.
pub proof fn lemma_truth_is_total()
    ensures
        is_total_order(by_truth()),
{
    let cmp = by_truth();
    assert forall|a: bool, b: bool| #[trigger] cmp(a, b) == reversed(cmp(b, a)) by {
        assert(cmp(a, b) == truth(a, b));
        assert(cmp(b, a) == truth(b, a));
    }
    assert forall|a: bool, b: bool| (#[trigger] cmp(a, b) == Ordering::Equal) <==> a == b by {
        assert(cmp(a, b) == truth(a, b));
    }
    assert forall|a: bool, b: bool, c: bool|
        #![trigger cmp(a, b), cmp(b, c)]
        cmp(a, b) == Ordering::Less && cmp(b, c) == Ordering::Less implies cmp(a, c)
            == Ordering::Less by {
        assert(cmp(a, b) == truth(a, b));
        assert(cmp(b, c) == truth(b, c));
        assert(cmp(a, c) == truth(a, c));
    }
}

/// A byte's comparison is a total order.
pub proof fn lemma_byte_is_total()
    ensures
        is_total_order(by_byte()),
{
    let cmp = by_byte();
    assert forall|a: u8, b: u8| #[trigger] cmp(a, b) == reversed(cmp(b, a)) by {
        assert(cmp(a, b) == byte(a, b));
        assert(cmp(b, a) == byte(b, a));
    }
    assert forall|a: u8, b: u8| (#[trigger] cmp(a, b) == Ordering::Equal) <==> a == b by {
        assert(cmp(a, b) == byte(a, b));
    }
    assert forall|a: u8, b: u8, c: u8|
        #![trigger cmp(a, b), cmp(b, c)]
        cmp(a, b) == Ordering::Less && cmp(b, c) == Ordering::Less implies cmp(a, c)
            == Ordering::Less by {
        assert(cmp(a, b) == byte(a, b));
        assert(cmp(b, c) == byte(b, c));
        assert(cmp(a, c) == byte(a, c));
    }
}

/// The combinator keeps a total order: a value of two parts, each compared by a
/// total order, is compared by one, and so is a record of any number of fields.
pub proof fn lemma_pair_is_total<A, B>(
    first: spec_fn(A, A) -> Ordering,
    second: spec_fn(B, B) -> Ordering,
)
    requires
        is_total_order(first),
        is_total_order(second),
    ensures
        is_total_order(pair(first, second)),
{
    let cmp = pair(first, second);
    assert forall|x: (A, B), y: (A, B)| #[trigger] cmp(x, y) == reversed(cmp(y, x)) by {
        assert(cmp(x, y) == then(first(x.0, y.0), second(x.1, y.1)));
        assert(cmp(y, x) == then(first(y.0, x.0), second(y.1, x.1)));
        assert(first(x.0, y.0) == reversed(first(y.0, x.0)));
        assert(second(x.1, y.1) == reversed(second(y.1, x.1)));
    }
    assert forall|x: (A, B), y: (A, B)| (#[trigger] cmp(x, y) == Ordering::Equal) <==> x == y by {
        assert(cmp(x, y) == then(first(x.0, y.0), second(x.1, y.1)));
        assert((first(x.0, y.0) == Ordering::Equal) <==> x.0 == y.0);
        assert((second(x.1, y.1) == Ordering::Equal) <==> x.1 == y.1);
    }
    assert forall|x: (A, B), y: (A, B), z: (A, B)|
        #![trigger cmp(x, y), cmp(y, z)]
        cmp(x, y) == Ordering::Less && cmp(y, z) == Ordering::Less implies cmp(x, z)
            == Ordering::Less by {
        assert(cmp(x, y) == then(first(x.0, y.0), second(x.1, y.1)));
        assert(cmp(y, z) == then(first(y.0, z.0), second(y.1, z.1)));
        assert(cmp(x, z) == then(first(x.0, z.0), second(x.1, z.1)));
        assert((first(x.0, y.0) == Ordering::Equal) <==> x.0 == y.0);
        assert((first(y.0, z.0) == Ordering::Equal) <==> y.0 == z.0);
        assert((first(x.0, z.0) == Ordering::Equal) <==> x.0 == z.0);
    }
}

/// The combinator keeps a total order over shapes: a value compared by its tag
/// and then within its shape by a total order of each shape is compared by one.
pub proof fn lemma_tagged_is_total<T>(tag: spec_fn(T) -> int, within: spec_fn(T, T) -> Ordering)
    requires
        is_total_within(tag, within),
    ensures
        is_total_order(tagged(tag, within)),
{
    let cmp = tagged(tag, within);
    assert forall|x: T, y: T| #[trigger] cmp(x, y) == reversed(cmp(y, x)) by {
        assert(cmp(x, y) == then(integer(tag(x), tag(y)), within(x, y)));
        assert(cmp(y, x) == then(integer(tag(y), tag(x)), within(y, x)));
        if tag(x) == tag(y) {
            assert(within(x, y) == reversed(within(y, x)));
        }
    }
    assert forall|x: T, y: T| (#[trigger] cmp(x, y) == Ordering::Equal) <==> x == y by {
        assert(cmp(x, y) == then(integer(tag(x), tag(y)), within(x, y)));
        if tag(x) == tag(y) {
            assert((within(x, y) == Ordering::Equal) <==> x == y);
        }
    }
    assert forall|x: T, y: T, z: T|
        #![trigger cmp(x, y), cmp(y, z)]
        cmp(x, y) == Ordering::Less && cmp(y, z) == Ordering::Less implies cmp(x, z)
            == Ordering::Less by {
        assert(cmp(x, y) == then(integer(tag(x), tag(y)), within(x, y)));
        assert(cmp(y, z) == then(integer(tag(y), tag(z)), within(y, z)));
        assert(cmp(x, z) == then(integer(tag(x), tag(z)), within(x, z)));
        if tag(x) == tag(y) && tag(y) == tag(z) {
            assert(within(x, y) == Ordering::Less && within(y, z) == Ordering::Less);
            assert(within(x, z) == Ordering::Less);
        }
    }
}

/// An optional value's comparison is a total order where its value's is: it is
/// [`tagged`] by whether the value is there.
pub proof fn lemma_optional_is_total<T>(by: spec_fn(T, T) -> Ordering)
    requires
        is_total_order(by),
    ensures
        is_total_order(optional(by)),
{
    let tag = present::<T>();
    let within = present_values(by);
    assert forall|a: Option<T>, b: Option<T>|
        tag(a) == tag(b) implies #[trigger] within(a, b) == reversed(within(b, a)) by {
        match (a, b) {
            (Option::Some(u), Option::Some(v)) => {
                assert(within(a, b) == by(u, v));
                assert(within(b, a) == by(v, u));
                assert(by(u, v) == reversed(by(v, u)));
            },
            _ => {
                assert(a is None && b is None);
                assert(within(a, b) == Ordering::Equal);
                assert(within(b, a) == Ordering::Equal);
            },
        }
    }
    assert forall|a: Option<T>, b: Option<T>|
        tag(a) == tag(b) implies ((#[trigger] within(a, b) == Ordering::Equal) <==> a == b) by {
        match (a, b) {
            (Option::Some(u), Option::Some(v)) => {
                assert(within(a, b) == by(u, v));
                assert((by(u, v) == Ordering::Equal) <==> u == v);
            },
            _ => {
                assert(a is None && b is None);
                assert(within(a, b) == Ordering::Equal);
            },
        }
    }
    assert forall|a: Option<T>, b: Option<T>, c: Option<T>|
        #![trigger within(a, b), within(b, c)]
        tag(a) == tag(b) && tag(b) == tag(c) && within(a, b) == Ordering::Less && within(b, c)
            == Ordering::Less implies within(a, c) == Ordering::Less by {
        match (a, b, c) {
            (Option::Some(u), Option::Some(v), Option::Some(w)) => {
                assert(within(a, b) == by(u, v));
                assert(within(b, c) == by(v, w));
                assert(within(a, c) == by(u, w));
            },
            _ => {
                assert(a is None && b is None);
                assert(within(a, b) == Ordering::Equal);
            },
        }
    }
    lemma_tagged_is_total(tag, within);
}

/// Two lists from `at` on compare as their reverse reversed.
pub proof fn lemma_list_reversed<T>(a: Seq<T>, b: Seq<T>, by: spec_fn(T, T) -> Ordering, at: int)
    requires
        is_total_order(by),
    ensures
        list_from(a, b, by, at) == reversed(list_from(b, a, by, at)),
    decreases a.len() - at,
{
    if at < a.len() && at < b.len() {
        lemma_list_reversed(a, b, by, at + 1);
        assert(by(a[at], b[at]) == reversed(by(b[at], a[at])));
    }
}

/// Two lists from `at` on compare equal exactly when they are as long and
/// hold one element at each position from `at` on.
pub proof fn lemma_list_equal<T>(a: Seq<T>, b: Seq<T>, by: spec_fn(T, T) -> Ordering, at: int)
    requires
        is_total_order(by),
        0 <= at <= a.len(),
        at <= b.len(),
    ensures
        (list_from(a, b, by, at) == Ordering::Equal) <==> (a.len() == b.len() && forall|i: int|
            at <= i < a.len() ==> #[trigger] a[i] == b[i]),
    decreases a.len() - at,
{
    if at < a.len() && at < b.len() {
        lemma_list_equal(a, b, by, at + 1);
        assert((by(a[at], b[at]) == Ordering::Equal) <==> a[at] == b[at]);
    }
}

/// Of three lists from `at` on, the first below the second below the third is
/// below the third.
pub proof fn lemma_list_transitive<T>(
    a: Seq<T>,
    b: Seq<T>,
    c: Seq<T>,
    by: spec_fn(T, T) -> Ordering,
    at: int,
)
    requires
        is_total_order(by),
        0 <= at,
        at <= a.len(),
        at <= b.len(),
        at <= c.len(),
        list_from(a, b, by, at) == Ordering::Less,
        list_from(b, c, by, at) == Ordering::Less,
    ensures
        list_from(a, c, by, at) == Ordering::Less,
    decreases a.len() - at,
{
    if at < a.len() && at < b.len() && at < c.len() {
        let (x, y, z) = (a[at], b[at], c[at]);
        assert((by(x, y) == Ordering::Equal) <==> x == y);
        assert((by(y, z) == Ordering::Equal) <==> y == z);
        assert((by(x, z) == Ordering::Equal) <==> x == z);
        if by(x, y) == Ordering::Equal && by(y, z) == Ordering::Equal {
            lemma_list_transitive(a, b, c, by, at + 1);
        }
    }
}

/// A list's comparison is a total order where its elements' is, so is a text's
/// and a byte string's.
pub proof fn lemma_list_is_total<T>(by: spec_fn(T, T) -> Ordering)
    requires
        is_total_order(by),
    ensures
        is_total_order(list(by)),
{
    let cmp = list(by);
    assert forall|a: Seq<T>, b: Seq<T>| #[trigger] cmp(a, b) == reversed(cmp(b, a)) by {
        assert(cmp(a, b) == list_from(a, b, by, 0));
        assert(cmp(b, a) == list_from(b, a, by, 0));
        lemma_list_reversed(a, b, by, 0);
    }
    assert forall|a: Seq<T>, b: Seq<T>| (#[trigger] cmp(a, b) == Ordering::Equal) <==> a == b by {
        assert(cmp(a, b) == list_from(a, b, by, 0));
        lemma_list_equal(a, b, by, 0);
        if a.len() == b.len() && forall|i: int| 0 <= i < a.len() ==> #[trigger] a[i] == b[i] {
            assert(a =~= b);
        }
    }
    assert forall|a: Seq<T>, b: Seq<T>, c: Seq<T>|
        #![trigger cmp(a, b), cmp(b, c)]
        cmp(a, b) == Ordering::Less && cmp(b, c) == Ordering::Less implies cmp(a, c)
            == Ordering::Less by {
        assert(cmp(a, b) == list_from(a, b, by, 0));
        assert(cmp(b, c) == list_from(b, c, by, 0));
        assert(cmp(a, c) == list_from(a, c, by, 0));
        lemma_list_transitive(a, b, c, by, 0);
    }
}

} // verus!
