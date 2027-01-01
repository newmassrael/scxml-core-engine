// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A particle of Korean takes the form of the sound its word ends in, the word as the language
//! writes it (docs/adr/0158, D4): a text, a number in its grouping, a date or a time.

#![cfg(feature = "format")]

use std::borrow::Cow;

use sce_rust_text::{
    CivilDate, CivilDateTime, Digits, Formatter, Length, NumberOptions, Operand, Pair, Part,
    Placed, Plan, Precision, Value, Variant, Writes,
};

/// The word `value` is written as, and the particle `pair` after it.
fn said(value: Value<'_>, writes: Writes, pair: Pair) -> String {
    let word = Placed {
        operand: Operand::Argument(0),
        written: Cow::Borrowed("$word"),
        writes,
        particle: Some(pair),
    };
    let plan = Plan {
        selectors: Cow::Borrowed(&[]),
        variants: Cow::Owned(vec![Variant {
            keys: Cow::Borrowed(&[]),
            pattern: Cow::Owned(vec![Part::Placed(word)]),
        }]),
    };
    let formatter = Formatter::new("ko", |_| Some(0)).expect("a language");
    let text = formatter
        .format(&plan, &[value])
        .expect("a value that is written");
    // The isolates around a value, which another test holds.
    text.trim_start_matches(|c: char| ('\u{2066}'..='\u{2068}').contains(&c))
        .trim_end_matches('\u{2069}')
        .to_string()
}

const fn number(least: i16, most: i16) -> Writes {
    Writes::Number(NumberOptions::of(Digits::of_fraction(least, most)))
}

#[test]
fn a_particle_follows_the_final_sound_of_its_word() {
    for (word, pair, written) in [
        ("사과", Pair::Topic, "사과는"),
        ("수박", Pair::Topic, "수박은"),
        ("사과", Pair::Subject, "사과가"),
        ("수박", Pair::Subject, "수박이"),
        ("사과", Pair::Object, "사과를"),
        ("수박", Pair::Object, "수박을"),
        ("사과", Pair::With, "사과와"),
        ("수박", Pair::With, "수박과"),
        ("학교", Pair::Toward, "학교로"),
        ("서울", Pair::Toward, "서울로"),
        ("부산", Pair::Toward, "부산으로"),
        ("서울", Pair::Topic, "서울은"),
        ("SCE", Pair::Topic, "SCE은(는)"),
        ("SCE", Pair::Toward, "SCE으로(로)"),
        ("50%", Pair::Subject, "50%이(가)"),
    ] {
        assert_eq!(said(Value::Text(word), Writes::Text, pair), written);
    }

    for (integer, pair, written) in [
        (1, Pair::Topic, "1은"),
        (1, Pair::Toward, "1로"),
        (2, Pair::Topic, "2는"),
        (3, Pair::Toward, "3으로"),
        (10, Pair::Topic, "10은"),
        (20, Pair::Topic, "20은"),
        (100, Pair::Topic, "100은"),
        (105, Pair::Topic, "105는"),
        (1_000, Pair::Topic, "1,000은"),
        (20_000, Pair::Topic, "20,000은"),
        (1_000_000, Pair::Topic, "1,000,000은"),
        (1_000_000_000_000, Pair::Topic, "1,000,000,000,000는"),
        (-5, Pair::Topic, "-5는"),
    ] {
        assert_eq!(said(Value::Integer(integer), number(0, 0), pair), written);
    }

    assert_eq!(said(Value::Real(3.5), number(0, 3), Pair::Topic), "3.5는");
    let two = Value::Decimal {
        coefficient: 20,
        scale: 1,
    };
    assert_eq!(said(two, number(1, 1), Pair::Topic), "2.0은");
    assert_eq!(said(two, number(0, 1), Pair::Topic), "2는");

    let date = CivilDate {
        year: 2027,
        month: 1,
        day: 2,
    };
    let long = said(Value::Date(date), Writes::Date(Length::Long), Pair::Toward);
    assert_eq!(long, "2027년 1월 2일로");
    // The point after the day is not read, so the sound before it is not either.
    let medium = said(Value::Date(date), Writes::Date(Length::Medium), Pair::Topic);
    assert_eq!(medium, "2027. 1. 2.은(는)");
    // The digits of a clock are read with a unit that is not written.
    let moment = Value::DateTime(CivilDateTime {
        date,
        hour: 15,
        minute: 5,
        second: 0,
    });
    let time = Writes::Time(Length::Medium, Precision::Minute);
    assert_eq!(said(moment, time, Pair::Topic), "오후 3:05은(는)");
}
