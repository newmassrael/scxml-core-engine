// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A regular expression supplied at run time is a value of `regexp[N]` (docs/adr/0149, D3): a
//! text read by RFC 9485's grammar when it is made, whose automaton is counted without being
//! built, and refused past its bound of states there, never compiled. A value made is then
//! tested by simulating the automaton built into storage its two bounds size.

use sce_rust_regexp::{check_value, Error, Reason, Shortage, Space};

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
    assert_eq!(space.matches_value(slug, b"an-id-7"), Ok(true));
    assert_eq!(space.matches_value(slug, b"An id"), Ok(false));
    assert_eq!(space.search_value(slug, b"An id"), Ok(true));
    // The same storage builds the next value it is handed.
    assert_eq!(
        space.matches_value(r"\p{Lu}{2}", "\u{c9}A".as_bytes()),
        Ok(true)
    );
    assert_eq!(space.search_value("x", b"An id"), Ok(false));
}

#[test]
fn a_text_no_check_made_is_refused_and_never_tested() {
    // Five states (four characters and the accepting state) in storage of four: refused as
    // the check refuses it, by both tests.
    let mut space = Space::<4, 8>::new();
    let past = Err(Error::TooLarge {
        states: 5,
        bound: 4,
    });
    assert_eq!(space.matches_value("abcd", b"abcd"), past);
    assert_eq!(space.search_value("abcd", b"abcd"), past);
    // A text that is no I-Regexp, where the grammar stops.
    assert_eq!(
        space.matches_value("a(", b"a"),
        Err(Error::Invalid {
            offset: 2,
            reason: Reason::UnexpectedEnd,
        })
    );
    // A text longer than the bytes the storage holds for it finds its classes short.
    assert_eq!(
        Space::<64, 2>::new().matches_value("[a][b][c]", b"abc"),
        Err(Error::Storage(Shortage::Classes))
    );
    // The storage still builds a value that fits it.
    assert_eq!(space.matches_value("ab", b"ab"), Ok(true));
}
