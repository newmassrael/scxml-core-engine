// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A regular expression supplied at run time is a value of `regexp[N]` (docs/adr/0149, D3): a
//! text read by RFC 9485's grammar when it is made, whose automaton is counted without being
//! built, and refused past its bound of states there, never compiled. A value made is then
//! tested by simulating the automaton built into storage its two bounds size.

use sce_rust_regexp::{check_value, Error, Reason, Space};

/// The library number of `regexp_nfa_states` (docs/adr/0149, D2, item 2).
const STATES: usize = 1024;

#[test]
fn a_run_time_regexp_is_refused_past_its_bound_when_made() {
    // A short text with a million states: a thousand copies of a thousand, and the accepting
    // state. It is counted from the text and refused, with nothing built.
    assert_eq!(
        check_value::<16>("(a{1000}){1000}", STATES),
        Err(Error::TooLarge {
            states: 1_000_001,
            bound: STATES,
        })
    );
    // At the bound, and one past it.
    assert_eq!(
        check_value::<8>("a{1023}", STATES).map(|measure| measure.states),
        Ok(1024)
    );
    assert_eq!(
        check_value::<8>("a{1024}", STATES),
        Err(Error::TooLarge {
            states: 1025,
            bound: STATES,
        })
    );
    // A text that is no I-Regexp is refused where the grammar stops, before any count.
    assert_eq!(
        check_value::<8>("(a{9}", STATES),
        Err(Error::Invalid {
            offset: 5,
            reason: Reason::UnexpectedEnd,
        })
    );
}

#[test]
fn a_run_time_regexp_is_tested_by_the_automaton_its_bounds_hold() {
    let mut space = Space::<STATES, 32>::new();
    let slug = "[a-z0-9]+(-[a-z0-9]+)*";
    assert!(check_value::<32>(slug, STATES).is_ok());
    assert!(space.matches_value(slug, b"an-id-7"));
    assert!(!space.matches_value(slug, b"An id"));
    assert!(space.search_value(slug, b"An id"));
    // The same storage builds the next value it is handed.
    assert!(space.matches_value(r"\p{Lu}{2}", "\u{c9}A".as_bytes()));
    assert!(!space.search_value("x", b"An id"));
}

#[test]
#[should_panic(expected = "is an I-Regexp of at most 4 states")]
fn a_value_past_the_bound_it_was_checked_to_stops_the_program() {
    // Five states (four characters and the accepting state) in storage of four: a value no
    // check made.
    Space::<4, 8>::new().matches_value("abcd", b"abcd");
}
