// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A regular expression a document writes, compiled when the machine is built (docs/adr/0149, D2).
//!
//! The second argument of `matches(text, r)` and `search(text, r)` is a string literal, an
//! I-Regexp (RFC 9485). The build reads it by RFC 9485's grammar and builds Thompson's automaton
//! over code points, refusing a text that is not an I-Regexp (`expression/invalid-regexp`) and an
//! automaton of more states than the named bound `regexp_nfa_states` (library number 1024,
//! `expression/regexp-too-large`), on every lane alike. On the lane that serves the tests it then
//! expands each class from the pinned Unicode data into the byte ranges of its UTF-8, determinises
//! by the subset construction until its states pass the named bound `regexp_states` (library
//! number 4096), and makes the result minimal (Hopcroft 1971). The machine prints that table, and
//! where the construction stopped, Thompson's automaton with its classes' ranges: RE2's fallback
//! from the deterministic automaton to the simulation (Cox 2010), both linear in the text. Each
//! bound is moved by `sce-codegen --limit name=N` (ADR 0050).
//!
//! Every construction is `sce-rust-regexp`'s, the crate a machine tests its texts with, so the
//! language the build prints and the one a run reads rest on one reader and one expansion of
//! classes (D4).

use std::cell::RefCell;
use std::collections::BTreeMap;

use sce_rust_regexp::{Compiled, Expanded, Printed, Reason, Refused, Step, Test};

use crate::forge::expr::rust_tree::{RustExpr, RustStmt};

/// The name of the bound of the states of Thompson's automaton over code points, and its
/// library number (docs/adr/0149, D2, item 2): the bound a value of `regexp[N]` is held to (D3).
pub const NFA_STATES: (&str, u32) = ("regexp_nfa_states", 1024);

/// The name of the bound of the states the subset construction reaches before it stops, and its
/// library number (docs/adr/0149, D2, item 3).
pub const STATES: (&str, u32) = ("regexp_states", 4096);

/// What the build prints for a regular expression a document writes (docs/adr/0149, D2, item 4).
#[derive(Clone, Debug)]
pub enum Automaton {
    /// The minimal deterministic automaton over bytes, as a walk reads it: held apart, since its
    /// class of each byte is a quarter of a kilobyte inline.
    Table(Box<Printed>),
    /// Thompson's automaton with its classes' ranges, where the subset construction stopped at
    /// `regexp_states`.
    Thompson(Expanded),
}

/// The test of a text `name` calls: `matches` or `search` (docs/adr/0149, D1).
pub fn test_named(name: &str) -> Option<Test> {
    match name {
        "matches" => Some(Test::Matches),
        "search" => Some(Test::Search),
        _ => None,
    }
}

/// The name a document calls `test` by.
pub fn test_name(test: Test) -> &'static str {
    match test {
        Test::Matches => "matches",
        Test::Search => "search",
    }
}

/// The bound of the states of Thompson's automaton this build is held to.
fn nfa_states() -> usize {
    crate::limits::resolve(NFA_STATES.0, NFA_STATES.1) as usize
}

/// The bound of the states of Thompson's automaton a value of `regexp[N]` is held to where it is
/// made or read (docs/adr/0149, D3): the build's `regexp_nfa_states`, which a reader of every lane
/// is handed as a number, so a text the build refuses as a literal is one every run refuses as a
/// value.
pub fn nfa_state_bound() -> u32 {
    crate::limits::resolve(NFA_STATES.0, NFA_STATES.1)
}

/// `regexp` read and built into Thompson's automaton, refused as docs/adr/0149, D2, items 1 and
/// 2 refuse it. Judged on every lane, so a document is refused alike whatever it is built for.
pub fn compiled(regexp: &str) -> Result<Compiled, Refused> {
    Compiled::new(regexp, nfa_states())
}

/// What the build prints for `regexp` tested by `test`: its minimal table when the subset
/// construction stays within `regexp_states`, and Thompson's automaton otherwise.
pub fn automaton(regexp: &str, test: Test) -> Result<Automaton, Refused> {
    let compiled = compiled(regexp)?;
    let bound = crate::limits::resolve(STATES.0, STATES.1) as usize;
    Ok(match compiled.deterministic(test, bound) {
        Ok(dfa) => Automaton::Table(Box::new(dfa.minimal().print())),
        Err(_) => Automaton::Thompson(compiled.expanded()),
    })
}

/// How a machine reads a text by the automaton of a literal: what its time is a term of
/// (docs/adr/0149, D7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walk {
    /// The printed table: one step for each byte.
    Table,
    /// Thompson's automaton of this many states, simulated: each entered once at most for each
    /// code point, and once more where the walk starts.
    Simulated {
        /// The states of the automaton, its accepting state among them.
        states: usize,
    },
}

/// What a walk is remembered by: the regular expression, whether the test searches, and the two
/// bounds the build of its automaton reads.
type WalkOf = (String, bool, u32, u32);

thread_local! {
    /// The walks [`walk`] answered on the thread: the cost of a document asks for the walk of one
    /// literal as often as it reads the expression it stands in, and a subset construction is made
    /// once for all of them.
    static WALKS: RefCell<BTreeMap<WalkOf, Walk>> = const { RefCell::new(BTreeMap::new()) };
}

/// How a machine reads a text by `regexp` tested by `test`, by the automaton the build prints of
/// it ([`automaton`]).
pub fn walk(regexp: &str, test: Test) -> Result<Walk, Refused> {
    let of = (
        regexp.to_string(),
        test == Test::Search,
        nfa_state_bound(),
        crate::limits::resolve(STATES.0, STATES.1),
    );
    if let Some(known) = WALKS.with(|walks| walks.borrow().get(&of).copied()) {
        return Ok(known);
    }
    let read = match automaton(regexp, test)? {
        Automaton::Table(_) => Walk::Table,
        Automaton::Thompson(expanded) => Walk::Simulated {
            states: expanded.states(),
        },
    };
    WALKS.with(|walks| walks.borrow_mut().insert(of, read));
    Ok(read)
}

/// What RFC 9485's grammar found where it stops, as a refusal says it.
pub fn reason_text(reason: Reason) -> &'static str {
    match reason {
        Reason::UnexpectedEnd => {
            "the text ends where the grammar needs more: an open group, class, escape or quantifier"
        }
        Reason::Unexpected => "a character the grammar has no place for there",
        Reason::NothingToRepeat => {
            "a quantifier with nothing to repeat, or after another quantifier"
        }
        Reason::Escape => "a backslash before a character that is no escape of I-Regexp",
        Reason::Category => {
            "a `\\p{..}` or `\\P{..}` that names no General Category value or group"
        }
        Reason::EmptyClass => "a class with nothing in it",
        Reason::RangeOutOfOrder => "a range of a class whose first character is past its last",
        Reason::QuantifierOutOfOrder => {
            "a range quantifier whose least count is more than its most"
        }
    }
}

/// The runtime a printed automaton is read with, and a normal form of a text computed with
/// ([`crate::forge::normal_form`]): `sce-rust-regexp`, named through the forge runtime's
/// re-export under its feature `regexp`, so a unit or machine names no crate but the runtime
/// (docs/adr/0053, amendment of 2026-12-07).
pub(crate) const RUNTIME: &str = "::sce_forge_runtime::regexp";

/// The items of a block that reads the pinned Unicode data through [`RUNTIME`]: the Unicode version
/// the unit was built against, and the assertion, evaluated when the unit is compiled, that it is
/// the runtime's own (docs/adr/0149, D4), which fails with `broken`.
pub(crate) fn rust_unicode_version(broken: &str) -> Vec<String> {
    vec![
        format!(
            "const UNICODE_VERSION: &str = \"{}\"",
            sce_rust_regexp::UNICODE_VERSION
        ),
        format!(
            "const _: () = assert!({RUNTIME}::is_unicode_version(UNICODE_VERSION), \"{broken}\")"
        ),
    ]
}

/// The Rust a machine tests the bytes `bytes` (an expression of `&[u8]`) by `test` with: a
/// block whose items are the automaton's constants, the Unicode version its classes were expanded
/// from and the assertion that it is the runtime's own (docs/adr/0149, D4), and whose value is the
/// walk (D2, item 4). The automaton is printed where it is read, so a unit holds the constants of
/// the tests it makes and nothing else, and its parts are checked when the unit is compiled: the
/// table or the automaton is made by a `const fn` in a constant.
pub(crate) fn rust_test(automaton: &Automaton, test: Test, bytes: RustExpr) -> RustExpr {
    let mut items = rust_unicode_version(
        "an automaton built from one Unicode version runs on a runtime of another",
    );
    let walk = match automaton {
        Automaton::Table(printed) => {
            let states = printed.accepting().len();
            let id = state_type(states);
            items.push(format!(
                "const SCE_REGEXP_CLASSES: [u8; 256] = [{}]",
                listed(printed.classes().iter())
            ));
            items.push(format!(
                "const SCE_REGEXP_NEXT: [{id}; {}] = [{}]",
                printed.transitions().len(),
                listed(printed.transitions().iter())
            ));
            items.push(format!(
                "const SCE_REGEXP_ACCEPTING: [bool; {states}] = [{}]",
                listed(printed.accepting().iter())
            ));
            let dead = match printed.dead() {
                Some(dead) => format!("Some({dead})"),
                None => "None".to_string(),
            };
            items.push(format!(
                "const SCE_REGEXP_TABLE: {RUNTIME}::Table<'static, {id}> = \
                 match {RUNTIME}::Table::<{id}>::printed(&SCE_REGEXP_CLASSES, &SCE_REGEXP_NEXT, \
                 &SCE_REGEXP_ACCEPTING, {}, {dead}) {{ Ok(table) => table, Err(_) => \
                 panic!(\"the build printed a table whose parts disagree\") }}",
                printed.start()
            ));
            // The table of a search accepts a text some part of which is in the language, so
            // one walk answers both tests (D1).
            RustExpr::atom("SCE_REGEXP_TABLE")
                .method("matches", vec![bytes, RustExpr::atom("&mut ()")])
        }
        Automaton::Thompson(expanded) => {
            let states = expanded.states();
            items.push(format!(
                "const SCE_REGEXP_STATES: [{RUNTIME}::State; {states}] = [{}]",
                expanded
                    .steps()
                    .map(state_constructor)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            let classes: Vec<String> = expanded
                .classes()
                .map(|(first, len)| format!("{RUNTIME}::Class::ranges({first}, {len})"))
                .collect();
            items.push(format!(
                "const SCE_REGEXP_CLASSES: [{RUNTIME}::Class; {}] = [{}]",
                classes.len(),
                classes.join(", ")
            ));
            let ranges: Vec<String> = expanded
                .ranges()
                .map(|(first, last)| format!("{RUNTIME}::Range::new({first}, {last})"))
                .collect();
            items.push(format!(
                "const SCE_REGEXP_RANGES: [{RUNTIME}::Range; {}] = [{}]",
                ranges.len(),
                ranges.join(", ")
            ));
            items.push(format!(
                "const SCE_REGEXP_AUTOMATON: {RUNTIME}::Thompson<'static, {states}> = \
                 match {RUNTIME}::Thompson::printed(&SCE_REGEXP_STATES, &SCE_REGEXP_CLASSES, \
                 &SCE_REGEXP_RANGES, {}, {}) {{ Ok(automaton) => automaton, Err(_) => \
                 panic!(\"the build printed an automaton whose parts disagree\") }}",
                expanded.start(),
                expanded.accept()
            ));
            RustExpr::atom("SCE_REGEXP_AUTOMATON").method(
                test_name(test),
                vec![
                    bytes,
                    RustExpr::atom(format!("&mut {RUNTIME}::Scratch::new()")),
                ],
            )
        }
    };
    RustExpr::block(items.into_iter().map(RustStmt::Item).collect(), walk)
}

/// The call that tests `bytes`, the UTF-8 bytes of a text, against `regexp`, a value of
/// `regexp[N]` of at most `bound` bytes (docs/adr/0149, D3): its automaton built and simulated
/// in inline storage of the build's `regexp_nfa_states` and of `bound`, in a block that asserts
/// the unit's Unicode version as a literal's does (D5), since a value's `\p{..}` is read of the
/// runtime's data. The call answers the failure of a text that is none, which `?` hands on.
pub(crate) fn rust_value_test(
    test: Test,
    bytes: RustExpr,
    regexp: RustExpr,
    bound: &str,
) -> RustExpr {
    let items = rust_unicode_version(
        "a regular expression checked by one Unicode version is tested by a runtime of another",
    );
    let call = RustExpr::path_call(
        format!(
            "::sce_forge_runtime::algorithm::{}_value::<{}, {bound}>",
            test_name(test),
            nfa_state_bound()
        ),
        vec![bytes, regexp],
    )
    .tried();
    RustExpr::block(items.into_iter().map(RustStmt::Item).collect(), call)
}

/// The narrowest unsigned type that numbers `states` states (docs/adr/0067).
fn state_type(states: usize) -> &'static str {
    if states <= 1 << 8 {
        "u8"
    } else if states <= 1 << 16 {
        "u16"
    } else {
        "u32"
    }
}

/// `values` written one after another, as the elements of an array.
fn listed<T: std::fmt::Display>(values: impl Iterator<Item = T>) -> String {
    values
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The constructor of `sce_rust_regexp::State` that makes `step`.
fn state_constructor(step: Step) -> String {
    match step {
        Step::CodePoint { code_point, next } => {
            format!("{RUNTIME}::State::code_point({code_point}, {next})")
        }
        Step::Dot { next } => format!("{RUNTIME}::State::dot({next})"),
        Step::Class { class, next } => format!("{RUNTIME}::State::class({class}, {next})"),
        Step::Split { first, second } => format!("{RUNTIME}::State::split({first}, {second})"),
        Step::Accept => format!("{RUNTIME}::State::ACCEPT"),
    }
}
