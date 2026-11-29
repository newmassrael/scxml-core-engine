// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The two forms a build prints agree with the simulation (docs/adr/0149, D7, second item): for
//! every regular expression of the corpus and each of the two tests, the deterministic automaton
//! over bytes, its minimal automaton, the table printed from it and Thompson's automaton with its
//! classes expanded each give the simulation's answer on every byte sequence up to a length over
//! an alphabet that spells ASCII, two- and three-byte UTF-8 and the bytes no UTF-8 holds there;
//! and on a sequence that is not UTF-8 every one of them answers false.

use sce_rust_regexp::{Compiled, Test};

/// The corpus: RFC 9485's kinds of atom and quantifier, classes written and named, a negated
/// class, the dot, and a family a backtracking matcher takes exponential time on.
const CORPUS: [&str; 16] = [
    "",
    "a",
    "(a|b)*abb",
    "[a-z0-9]+(-[a-z0-9]+)*",
    "a{2,3}",
    "(ab){0,2}b?",
    ".",
    ".*-",
    "[^a]",
    "[^a-z]+",
    r"\p{L}+",
    r"\P{L}",
    r"[\p{Ll}\p{N}]*-",
    "(a|\u{e9})*",
    "[\\-\u{20ac}]",
    "(a|b)*a(a|b){2}",
];

/// The bytes the texts are drawn from: `a`, `b`, `-`, `1`, the two bytes of U+00E9, the three of
/// U+20AC, and a byte no UTF-8 holds.
const ALPHABET: [u8; 10] = [b'a', b'b', b'-', b'1', 0xC3, 0xA9, 0xE2, 0x82, 0xAC, 0xFF];

/// The longest text drawn.
const LONGEST: usize = 4;

/// Every text over `ALPHABET` of at most `LONGEST` bytes, the empty one among them.
fn texts() -> Vec<Vec<u8>> {
    let mut all = vec![Vec::new()];
    let mut layer: Vec<Vec<u8>> = vec![Vec::new()];
    for _ in 0..LONGEST {
        layer = layer
            .iter()
            .flat_map(|text| {
                ALPHABET.iter().map(move |&byte| {
                    let mut longer = text.clone();
                    longer.push(byte);
                    longer
                })
            })
            .collect();
        all.extend(layer.iter().cloned());
    }
    all
}

#[test]
fn the_printed_table_and_the_simulation_agree_on_every_short_byte_sequence() {
    let texts = texts();
    for regexp in CORPUS {
        let compiled = Compiled::new(regexp, 1024)
            .unwrap_or_else(|refused| panic!("{regexp:?} is built: {refused:?}"));
        let expanded = compiled.expanded();
        assert_eq!(expanded.states(), compiled.states(), "{regexp:?}");
        for test in [Test::Matches, Test::Search] {
            let dfa = compiled
                .deterministic(test, 1 << 16)
                .unwrap_or_else(|past| panic!("{regexp:?} {test:?} is determinised: {past:?}"));
            let minimal = dfa.minimal();
            assert!(
                minimal.states() <= dfa.states(),
                "{regexp:?} {test:?}: the minimal automaton has more states"
            );
            let printed = minimal.print();
            let table = printed.table();
            for text in &texts {
                let simulated = compiled.test(test, text);
                let said = [
                    ("the subset construction", dfa.matches(text)),
                    ("the minimal automaton", minimal.matches(text)),
                    ("the printed table", table.matches(text, &mut ())),
                    ("the expanded automaton", expanded.test(test, text)),
                ];
                for (form, answer) in said {
                    assert_eq!(
                        answer, simulated,
                        "{regexp:?} {test:?} on {text:02X?}: {form} says {answer}, the simulation \
                         {simulated}"
                    );
                }
                if std::str::from_utf8(text).is_err() {
                    assert!(
                        !simulated,
                        "{regexp:?} {test:?} accepts {text:02X?}, which is not UTF-8"
                    );
                }
            }
        }
    }
}
