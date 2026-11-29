// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A unit that prints an automaton holds it in constants and makes its table or its Thompson's
//! automaton in a constant (docs/adr/0149, D2, item 4; D4): the constructors are `const fn`s that
//! refuse parts that disagree, so a unit whose parts disagree does not compile, and the Unicode
//! version the unit declares is asserted against the runtime's when it compiles. The constants
//! below are written as a unit writes them; the tests hold each refusal, and hold the automaton
//! printed from a build's to the build's own answers.

use sce_rust_regexp::{
    is_unicode_version, Class, Compiled, Malformed, Range, Scratch, State, Step, Table, Test,
    Thompson, UNICODE_VERSION,
};

/// The Unicode version a unit declares, asserted as a unit asserts it.
const DECLARED: &str = "17.0.0";
const _: () = assert!(
    is_unicode_version(DECLARED),
    "an automaton built from one Unicode version runs on a runtime of another"
);

/// `a+` over bytes: the class of `a` and of every other byte, a start, an accepting state and a
/// dead one.
const CLASSES: [u8; 256] = {
    let mut classes = [0u8; 256];
    classes[b'a' as usize] = 1;
    classes
};
const NEXT: [u8; 6] = [2, 1, 2, 1, 2, 2];
const ACCEPTING: [bool; 3] = [false, true, false];
const TABLE: Table<'static, u8> =
    match Table::<u8>::printed(&CLASSES, &NEXT, &ACCEPTING, 0, Some(2)) {
        Ok(table) => table,
        Err(_) => panic!("the table's parts disagree"),
    };

/// `a|[b-d]` as Thompson's automaton: a split, the two reads and the accepting state.
const STATES: [State; 4] = [
    State::split(1, 2),
    State::code_point(0x61, 3),
    State::class(0, 3),
    State::ACCEPT,
];
const THOMPSON_CLASSES: [Class; 1] = [Class::ranges(0, 1)];
const RANGES: [Range; 1] = [Range::new(0x62, 0x64)];
const THOMPSON: Thompson<'static, 4> =
    match Thompson::printed(&STATES, &THOMPSON_CLASSES, &RANGES, 0, 3) {
        Ok(automaton) => automaton,
        Err(_) => panic!("the automaton's parts disagree"),
    };

#[test]
fn the_unicode_version_is_asserted_by_its_bytes() {
    assert!(is_unicode_version(UNICODE_VERSION));
    assert!(!is_unicode_version("16.0.0"));
    assert!(!is_unicode_version("17.0"));
    assert!(!is_unicode_version("17.0.00"));
}

#[test]
fn a_table_made_in_a_constant_is_walked_as_one_made_at_run_time() {
    let made = Table::new(&CLASSES, &NEXT, &ACCEPTING, 0, Some(2)).expect("the parts agree");
    let texts: [&[u8]; 6] = [b"", b"a", b"aaa", b"ab", b"b", b"aa\xFF"];
    for text in texts {
        assert_eq!(
            TABLE.matches(text, &mut ()),
            made.matches(text, &mut ()),
            "{text:?}"
        );
    }
    assert!(TABLE.matches(b"aaaa", &mut ()));
    assert!(!TABLE.matches(b"", &mut ()));
    assert!(!TABLE.matches(b"aab", &mut ()));
}

#[test]
fn a_table_whose_parts_disagree_is_refused_as_table_new_refuses_it() {
    let wide = [0u8; 256].map(|_| 2);
    assert_eq!(
        Table::<u8>::printed(&wide, &NEXT, &ACCEPTING, 0, Some(2)).map(|_| ()),
        Err(Malformed::Class { byte: 0 })
    );
    let astray: [u8; 6] = [2, 1, 2, 7, 2, 2];
    assert_eq!(
        Table::<u8>::printed(&CLASSES, &astray, &ACCEPTING, 0, Some(2)).map(|_| ()),
        Err(Malformed::Target { state: 1 })
    );
    assert_eq!(
        Table::<u8>::printed(&CLASSES, &NEXT, &ACCEPTING, 3, Some(2)).map(|_| ()),
        Err(Malformed::Start)
    );
    assert_eq!(
        Table::<u8>::printed(&CLASSES, &NEXT, &ACCEPTING, 0, Some(1)).map(|_| ()),
        Err(Malformed::Dead)
    );
    assert_eq!(
        Table::<u8>::printed(&CLASSES, &NEXT[..5], &ACCEPTING, 0, Some(2)).map(|_| ()),
        Err(Malformed::Shape)
    );
    assert_eq!(
        Table::<u8>::printed(&CLASSES, &astray, &ACCEPTING, 0, Some(2)).map(|_| ()),
        Table::new(&CLASSES, &astray, &ACCEPTING, 0, Some(2)).map(|_| ())
    );
}

#[test]
fn a_thompson_automaton_made_in_a_constant_tests_texts() {
    let mut scratch = Scratch::new();
    let cases: [(&[u8], bool, bool); 6] = [
        (b"a", true, true),
        (b"c", true, true),
        (b"e", false, false),
        (b"xbx", false, true),
        (b"", false, false),
        (b"b\xFF", false, false),
    ];
    for (text, whole, part) in cases {
        assert_eq!(
            THOMPSON.matches(text, &mut scratch),
            whole,
            "matches {text:?}"
        );
        assert_eq!(THOMPSON.search(text, &mut scratch), part, "search {text:?}");
    }
}

#[test]
fn a_thompson_automaton_whose_parts_disagree_is_refused() {
    let refused = |states: &[State; 4], classes: &[Class], ranges: &[Range], start, accept| {
        Thompson::printed(states, classes, ranges, start, accept).map(|_| ())
    };
    assert_eq!(
        refused(&STATES, &THOMPSON_CLASSES, &RANGES, 4, 3),
        Err(Malformed::Start)
    );
    assert_eq!(
        refused(&STATES, &THOMPSON_CLASSES, &RANGES, 0, 4),
        Err(Malformed::Start)
    );
    assert_eq!(
        refused(&STATES, &THOMPSON_CLASSES, &RANGES, 0, 1),
        Err(Malformed::Shape)
    );
    let astray = [
        State::split(1, 9),
        State::code_point(0x61, 3),
        State::class(0, 3),
        State::ACCEPT,
    ];
    assert_eq!(
        refused(&astray, &THOMPSON_CLASSES, &RANGES, 0, 3),
        Err(Malformed::Target { state: 0 })
    );
    assert_eq!(
        refused(&STATES, &[], &RANGES, 0, 3),
        Err(Malformed::Target { state: 2 })
    );
    assert_eq!(
        refused(&STATES, &[Class::ranges(0, 2)], &RANGES, 0, 3),
        Err(Malformed::Shape)
    );
    let unordered = [Range::new(0x62, 0x64), Range::new(0x61, 0x61)];
    assert_eq!(
        refused(&STATES, &[Class::ranges(0, 2)], &unordered, 0, 3),
        Err(Malformed::Shape)
    );
}

/// The automaton a build prints where its subset construction stops, made again from its steps,
/// classes and ranges by the constructors a unit calls, answers every text as the build's
/// simulation does.
#[test]
fn an_expanded_automaton_printed_and_made_again_answers_as_the_build() {
    let compiled = Compiled::new(r"[\p{L}a]+|x.", 1024).expect("an I-Regexp");
    let expanded = compiled.expanded();
    let states: [State; 6] = expanded
        .steps()
        .map(|step| match step {
            Step::CodePoint { code_point, next } => State::code_point(code_point, next),
            Step::Dot { next } => State::dot(next),
            Step::Class { class, next } => State::class(class, next),
            Step::Split { first, second } => State::split(first, second),
            Step::Accept => State::ACCEPT,
        })
        .collect::<Vec<State>>()
        .try_into()
        .unwrap_or_else(|states: Vec<State>| panic!("six states, not {}", states.len()));
    let classes: Vec<Class> = expanded
        .classes()
        .map(|(first, len)| Class::ranges(first, len))
        .collect();
    let ranges: Vec<Range> = expanded
        .ranges()
        .map(|(first, last)| Range::new(first, last))
        .collect();
    assert!(
        ranges.len() > 500,
        "the letters are expanded into their ranges"
    );
    let automaton = Thompson::printed(
        &states,
        &classes,
        &ranges,
        expanded.start(),
        expanded.accept(),
    )
    .expect("the parts a build prints agree");
    let mut scratch = Scratch::new();
    for text in [
        "a",
        "Zebra",
        "\u{416}\u{4e00}",
        "x1",
        "x",
        "1",
        "a1",
        "x\u{e9}",
        "",
    ] {
        for test in [Test::Matches, Test::Search] {
            let printed = match test {
                Test::Matches => automaton.matches(text.as_bytes(), &mut scratch),
                Test::Search => automaton.search(text.as_bytes(), &mut scratch),
            };
            assert_eq!(
                printed,
                compiled.test(test, text.as_bytes()),
                "{test:?} {text:?}"
            );
        }
    }
}
