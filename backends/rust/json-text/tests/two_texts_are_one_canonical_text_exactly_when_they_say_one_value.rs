// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Two texts have one canonical text exactly when they say one value (docs/adr/0163, "Amendment
//! (2026-12-25)", A2 and A8): held against a reference that keeps each number as an exact
//! fraction, over values generated from a seed. A value is spelled in random orders, spacings,
//! escapes and exponents, and read back as one text; that text reads as itself; and two values
//! have one text exactly when the reference calls them equal.

use std::fmt::Write as _;

use sce_json_text::object::{Frame, Room, Span};
use sce_json_text::SliceSink;

/// How many values are generated, each from a seed of its own, which a failure names.
const VALUES: u64 = 3000;

/// Steele, Lea and Flood's generator (OOPSLA 2014), whose every seed is a good one.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number below `bound`.
    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }

    fn one_in(&mut self, count: usize) -> bool {
        self.below(count) == 0
    }

    fn of<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}

// ── the reference ───────────────────────────────────────────────────────────

/// A value as the reference holds it.
#[derive(Clone, Debug)]
enum Value {
    Null,
    Bool(bool),
    Number(Number),
    Text(String),
    Array(Vec<Value>),
    /// The members, no name twice, in no order that says anything.
    Object(Vec<(String, Value)>),
}

/// The number `digits * 10^exponent`, its sign beside it.
#[derive(Clone, Debug)]
struct Number {
    negative: bool,
    /// At least one decimal digit, the first no zero unless it is the only one.
    digits: String,
    exponent: i32,
}

/// A natural number, its limbs in base 10^9, the least first, with no zero limb at the end.
#[derive(Debug, PartialEq, Eq)]
struct Natural(Vec<u64>);

impl Natural {
    const BASE: u64 = 1_000_000_000;

    fn of_digits(digits: &str) -> Self {
        let mut limbs = Vec::new();
        let mut rest = digits.as_bytes();
        while !rest.is_empty() {
            let (more, limb) = rest.split_at(rest.len().saturating_sub(9));
            limbs.push(limb.iter().fold(0, |n, d| n * 10 + u64::from(d - b'0')));
            rest = more;
        }
        Self(limbs).trimmed()
    }

    fn power_of_ten(power: u32) -> Self {
        Self::of_digits(&format!("1{}", "0".repeat(power as usize)))
    }

    fn times(&self, other: &Self) -> Self {
        let mut limbs = vec![0; self.0.len() + other.0.len() + 1];
        for (i, a) in self.0.iter().enumerate() {
            let mut carry = 0;
            for (j, b) in other.0.iter().enumerate() {
                let sum = limbs[i + j] + a * b + carry;
                limbs[i + j] = sum % Self::BASE;
                carry = sum / Self::BASE;
            }
            limbs[i + other.0.len()] += carry;
        }
        Self(limbs).trimmed()
    }

    fn trimmed(mut self) -> Self {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
        self
    }
}

impl Number {
    /// The magnitude as a fraction, its numerator and its denominator.
    fn fraction(&self) -> (Natural, Natural) {
        let digits = Natural::of_digits(&self.digits);
        let power = Natural::power_of_ten(self.exponent.unsigned_abs());
        if self.exponent < 0 {
            (digits, power)
        } else {
            (digits.times(&power), Natural(vec![1]))
        }
    }

    /// Whether the two are one number: by the products across, and either zero is zero.
    fn is(&self, other: &Self) -> bool {
        let ((a, b), (c, d)) = (self.fraction(), other.fraction());
        let zero = a.0.is_empty() && c.0.is_empty();
        zero || (self.negative == other.negative && a.times(&d) == c.times(&b))
    }
}

impl Value {
    /// Whether the two are one value: an object by its members whatever their order, an array by
    /// its elements in theirs, a number by its fraction and a text by its characters.
    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => a.is(b),
            (Value::Text(a), Value::Text(b)) => a == b,
            (Value::Array(a), Value::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.is(b))
            }
            (Value::Object(a), Value::Object(b)) => {
                a.len() == b.len()
                    && a.iter().all(|(name, value)| {
                        b.iter()
                            .any(|(other, held)| other == name && held.is(value))
                    })
            }
            _ => false,
        }
    }
}

// ── the values ──────────────────────────────────────────────────────────────

/// Characters a reader could get wrong: the ones an escape spells, the ones on either side of the
/// line between one UTF-16 unit and two, a letter and its accent apart and together, and a few
/// that say nothing, so names are often close and texts often equal.
const CHARACTERS: [char; 20] = [
    'a',
    'b',
    'e',
    '0',
    ' ',
    '#',
    '"',
    '\\',
    '/',
    '\u{8}',
    '\n',
    '\t',
    '\u{1}',
    '\u{1f}',
    '\u{7f}',
    '\u{e9}',
    '\u{301}',
    '\u{d7ff}',
    '\u{ff5e}',
    '\u{1f600}',
];

fn text(rng: &mut Rng) -> String {
    let count = rng.below(5);
    (0..count).map(|_| rng.of(&CHARACTERS)).collect()
}

fn number(rng: &mut Rng) -> Number {
    let count = 1 + rng.of(&[0, 0, 1, 3, 16, 25]);
    let digits: String = (0..count)
        .map(|_| rng.of(&['0', '0', '1', '5', '9']))
        .collect();
    let digits = digits.trim_start_matches('0');
    let reach = rng.of(&[1, 4, 30, 420]);
    Number {
        negative: rng.one_in(2),
        digits: if digits.is_empty() { "0" } else { digits }.to_string(),
        exponent: rng.below(2 * reach + 1) as i32 - reach as i32,
    }
}

/// A value of at most `depth` levels.
fn value(rng: &mut Rng, depth: usize) -> Value {
    match rng.below(if depth == 0 { 6 } else { 9 }) {
        0 => Value::Null,
        1 => Value::Bool(rng.one_in(2)),
        2 | 3 => Value::Number(number(rng)),
        4 | 5 => Value::Text(text(rng)),
        6 => Value::Array((0..rng.below(4)).map(|_| value(rng, depth - 1)).collect()),
        _ => object(rng, depth),
    }
}

/// An object of at most `depth` levels, itself among them.
fn object(rng: &mut Rng, depth: usize) -> Value {
    let mut members: Vec<(String, Value)> = Vec::new();
    for _ in 0..rng.below(6) {
        let name = text(rng);
        if members.iter().all(|(held, _)| *held != name) {
            members.push((name, value(rng, depth - 1)));
        }
    }
    Value::Object(members)
}

/// `held` with some of its numbers said by other digits, which is the same value, and, where
/// `changed`, one part in ten replaced, which is most often another one.
fn beside(rng: &mut Rng, held: &Value, changed: bool) -> Value {
    if changed && rng.one_in(10) {
        return value(rng, 0);
    }
    match held {
        Value::Number(number) => {
            let zeros = rng.below(3);
            Value::Number(Number {
                negative: number.negative,
                digits: if number.digits == "0" {
                    number.digits.clone()
                } else {
                    number.digits.clone() + &"0".repeat(zeros)
                },
                exponent: number.exponent - zeros as i32,
            })
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| beside(rng, item, changed))
                .collect(),
        ),
        Value::Object(members) => Value::Object(
            members
                .iter()
                .map(|(name, value)| (name.clone(), beside(rng, value, changed)))
                .collect(),
        ),
        Value::Null | Value::Bool(_) | Value::Text(_) => held.clone(),
    }
}

// ── the spellings ───────────────────────────────────────────────────────────

fn space(rng: &mut Rng, out: &mut String) {
    while rng.one_in(4) {
        out.push(rng.of(&[' ', '\t', '\n', '\r']));
    }
}

fn spell_text(rng: &mut Rng, text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        let short = match c {
            '"' => Some("\\\""),
            '\\' => Some("\\\\"),
            '/' => Some("\\/"),
            '\u{8}' => Some("\\b"),
            '\n' => Some("\\n"),
            '\t' => Some("\\t"),
            _ => None,
        };
        let raw = c >= ' ' && c != '"' && c != '\\';
        match (rng.below(3), short) {
            (0, Some(short)) => out.push_str(short),
            (1 | 2, _) if raw => out.push(c),
            _ => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    if rng.one_in(2) {
                        write!(out, "\\u{unit:04x}").expect("a string takes every piece");
                    } else {
                        write!(out, "\\u{unit:04X}").expect("a string takes every piece");
                    }
                }
            }
        }
    }
    out.push('"');
}

fn spell_number(rng: &mut Rng, number: &Number, out: &mut String) {
    let zero = number.digits == "0";
    if number.negative {
        out.push('-');
    }
    // Zeros after the last digit, and the point any number of places before the end.
    let zeros = if zero { 0 } else { rng.below(4) };
    let digits = number.digits.clone() + &"0".repeat(zeros);
    let places = rng.below(digits.len() + 4);
    let padded = format!(
        "{}{digits}",
        "0".repeat((places + 1).saturating_sub(digits.len()))
    );
    let (whole, fraction) = padded.split_at(padded.len() - places);
    out.push_str(whole);
    if places > 0 {
        out.push('.');
        out.push_str(fraction);
    }
    let exponent = number.exponent - zeros as i32 + places as i32;
    if exponent != 0 || rng.one_in(3) {
        out.push(rng.of(&['e', 'E']));
        if exponent < 0 {
            out.push('-');
        } else if rng.one_in(2) {
            out.push('+');
        }
        out.push_str(&"0".repeat(rng.below(3)));
        write!(out, "{}", exponent.unsigned_abs()).expect("a string takes every piece");
    }
}

fn spell(rng: &mut Rng, value: &Value, out: &mut String) {
    space(rng, out);
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => spell_number(rng, number, out),
        Value::Text(text) => spell_text(rng, text, out),
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                spell(rng, item, out);
            }
            space(rng, out);
            out.push(']');
        }
        Value::Object(members) => {
            let mut left: Vec<&(String, Value)> = members.iter().collect();
            out.push('{');
            while !left.is_empty() {
                let (name, value) = left.swap_remove(rng.below(left.len()));
                space(rng, out);
                spell_text(rng, name, out);
                space(rng, out);
                out.push(':');
                spell(rng, value, out);
                if !left.is_empty() {
                    out.push(',');
                }
            }
            space(rng, out);
            out.push('}');
        }
    }
    space(rng, out);
}

fn spelled(rng: &mut Rng, value: &Value) -> String {
    let mut out = String::new();
    spell(rng, value, &mut out);
    out
}

/// The canonical text of `text`, in a room no value generated here is past.
fn canonical(text: &str) -> String {
    let mut bytes = vec![0; 1 << 16];
    let mut frames = [Frame::EMPTY; 8];
    let mut spans = vec![Span::EMPTY; 4096];
    let room = Room {
        bytes: &mut bytes,
        frames: &mut frames,
        spans: &mut spans,
    };
    let value = room
        .read(text)
        .unwrap_or_else(|refusal| panic!("{refusal:?}: {text}"));
    let mut held = vec![0; value.len()];
    value
        .write(&mut SliceSink::new(&mut held))
        .expect("the length is the text's");
    String::from_utf8(held).expect("a canonical text is UTF-8")
}

#[test]
fn a_value_has_one_text_and_two_values_have_two() {
    // How often two values beside each other were one, and were two: a generator that made only
    // one of the two would hold half of the claim.
    let mut one = 0;
    let mut two = 0;
    for seed in 0..VALUES {
        let rng = &mut Rng(seed);
        let held = object(rng, 4);
        let first = spelled(rng, &held);
        let text = canonical(&first);
        let second = spelled(rng, &held);
        assert_eq!(
            canonical(&second),
            text,
            "seed {seed}: {first} and {second}"
        );
        assert_eq!(canonical(&text), text, "seed {seed}: the text of the text");
        for changed in [false, true] {
            let Value::Object(members) = beside(rng, &held, changed) else {
                continue;
            };
            let other = Value::Object(members);
            let third = spelled(rng, &other);
            let same = held.is(&other);
            assert!(
                same || changed,
                "seed {seed}: the reference reads {third} as another"
            );
            assert_eq!(
                canonical(&third) == text,
                same,
                "seed {seed}: {first} and {third}"
            );
            if same {
                one += 1;
            } else {
                two += 1;
            }
        }
    }
    assert!(
        one >= VALUES && two >= VALUES / 10,
        "{one} equal, {two} not"
    );
}

/// The reference is held to values whose answer is known, so a wrong reference does not agree
/// with a wrong reader by itself.
#[test]
fn the_reference_compares_numbers_by_their_value() {
    let number = |negative: bool, digits: &str, exponent: i32| Number {
        negative,
        digits: digits.to_string(),
        exponent,
    };
    for (a, b, same) in [
        (number(false, "1", 0), number(false, "10", -1), true),
        (number(false, "0", 7), number(true, "0", -3), true),
        (number(false, "1", 0), number(true, "1", 0), false),
        (number(false, "1", 400), number(false, "10", 399), true),
        (number(false, "1", 400), number(false, "1", 399), false),
        (
            number(false, "9007199254740993", 0),
            number(false, "9007199254740992", 0),
            false,
        ),
        (number(false, "1000000000", 0), number(false, "1", 9), true),
        (
            number(false, "999999999999999999", 1),
            number(false, "9999999999999999990", 0),
            true,
        ),
    ] {
        assert_eq!(a.is(&b), same, "{a:?} beside {b:?}");
        assert_eq!(b.is(&a), same, "{b:?} beside {a:?}");
    }
}
