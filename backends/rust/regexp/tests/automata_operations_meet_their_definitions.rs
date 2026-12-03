// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The operations on automata a grammar's checks are decided with, and the walks a scanner reads
//! tokens with, each held to its definition (docs/adr/0163, D2 and Order of work, step 2): on
//! every text up to a length over a small alphabet, for automata drawn from recorded seeds and
//! for the textbook's cases, the operation's automaton accepts exactly the texts its definition
//! names. The walks of the core are run with an allocator that counts, and take nothing from the
//! heap.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::BTreeSet;

use sce_rust_regexp::{
    failure_bits, Dfa, Edge, Grammar, Lookahead, Malformed, Munch, Out, PastBound, Shortage, Space,
    Steps, Symbol, Table, Tabulation, Transducer,
};

/// Counts the allocations made on each thread, so a test reads only its own.
struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

// Every call goes to the system allocator unchanged; the count is a thread-local cell that needs
// no allocation of its own.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn allocations() -> u64 {
    ALLOCATIONS.with(Cell::get)
}

/// The bound every construction here is held to: the library number of `grammar_scanner_states`.
const BOUND: usize = 4096;

/// The complete automaton of `accepting.len()` states whose transitions are `edges`, every other
/// byte going to `otherwise`.
fn automaton(start: u32, accepting: &[bool], edges: &[(u32, u8, u32)], otherwise: u32) -> Dfa {
    let mut next = vec![otherwise; accepting.len() * 256];
    for &(from, byte, to) in edges {
        next[from as usize * 256 + usize::from(byte)] = to;
    }
    Dfa::new(start, next, accepting.to_vec()).expect("the parts make an automaton")
}

/// Seeds recorded in this file, drawn by SplitMix64, so every run tests the same automata.
struct Seeds(u64);

impl Seeds {
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.draw() % bound
    }
}

/// An automaton of one to three states over `letters`, with one more state that every other
/// byte goes to and that accepts nothing; its accepting states and transitions drawn.
fn drawn(seeds: &mut Seeds, letters: &[u8]) -> Dfa {
    let states = 1 + seeds.below(3) as u32;
    let accepting: Vec<bool> = (0..=states)
        .map(|state| state < states && seeds.below(2) == 1)
        .collect();
    let mut edges = Vec::new();
    for from in 0..states {
        for &letter in letters {
            edges.push((from, letter, seeds.below(u64::from(states) + 1) as u32));
        }
    }
    automaton(0, &accepting, &edges, states)
}

/// Every text over `letters` (sorted) of at most `longest` bytes, shortest first and, among
/// texts of one length, least first.
fn texts(letters: &[u8], longest: usize) -> Vec<Vec<u8>> {
    let mut all = vec![Vec::new()];
    let mut layer: Vec<Vec<u8>> = vec![Vec::new()];
    for _ in 0..longest {
        layer = layer
            .iter()
            .flat_map(|text| {
                letters.iter().map(move |&letter| {
                    let mut longer = text.clone();
                    longer.push(letter);
                    longer
                })
            })
            .collect();
        all.extend(layer.iter().cloned());
    }
    all
}

#[test]
fn union_intersection_and_difference_are_the_operations_on_languages() {
    let mut seeds = Seeds(0x0163_0002_0000_0001);
    let all = texts(b"abc", 6);
    for _ in 0..200 {
        let (a, b) = (drawn(&mut seeds, b"ab"), drawn(&mut seeds, b"ab"));
        let union = a.union(&b, BOUND).expect("within the bound");
        let intersection = a.intersection(&b, BOUND).expect("within the bound");
        let difference = a.difference(&b, BOUND).expect("within the bound");
        for text in &all {
            let (in_a, in_b) = (a.matches(text), b.matches(text));
            assert_eq!(union.matches(text), in_a || in_b, "union, {text:?}");
            assert_eq!(
                intersection.matches(text),
                in_a && in_b,
                "intersection, {text:?}"
            );
            assert_eq!(
                difference.matches(text),
                in_a && !in_b,
                "difference, {text:?}"
            );
        }
    }

    // The product stops once its states pass the bound, naming one more than the bound.
    let a = Dfa::literal(b"a", BOUND).expect("three states");
    let b = Dfa::literal(b"b", BOUND).expect("three states");
    assert_eq!(
        a.union(&b, 1),
        Err(PastBound {
            states: 2,
            bound: 1
        })
    );
    assert!(a.union(&b, BOUND).is_ok());
    assert_eq!(
        Dfa::literal(b"abc", 4),
        Err(PastBound {
            states: 5,
            bound: 4
        })
    );
}

#[test]
fn a_concatenation_reads_every_split_of_the_text() {
    let mut seeds = Seeds(0x0163_0002_0000_0002);
    let all = texts(b"abc", 6);
    for _ in 0..200 {
        let (a, b) = (drawn(&mut seeds, b"ab"), drawn(&mut seeds, b"ab"));
        let both = a.concatenation(&b, BOUND).expect("within the bound");
        for text in &all {
            let split = (0..=text.len()).any(|at| a.matches(&text[..at]) && b.matches(&text[at..]));
            assert_eq!(both.matches(text), split, "{text:?}");
        }
    }
    let a = Dfa::literal(b"a", BOUND).expect("three states");
    let b = Dfa::literal(b"b", BOUND).expect("three states");
    let ab = a.concatenation(&b, BOUND).expect("within the bound");
    assert!(ab.matches(b"ab") && !ab.matches(b"a") && !ab.matches(b"ba"));
    assert_eq!(
        a.concatenation(&b, 1),
        Err(PastBound {
            states: 2,
            bound: 1
        })
    );
}

#[test]
fn the_closure_of_prefixes_holds_every_text_a_text_of_the_language_begins_with() {
    let mut seeds = Seeds(0x0163_0002_0000_0003);
    let all = texts(b"abc", 6);
    // A drawn automaton has at most four states, so a text that can be extended into the
    // language can be by at most three bytes.
    let extensions = texts(b"ab", 3);
    for _ in 0..200 {
        let a = drawn(&mut seeds, b"ab");
        let prefixes = a.prefixes();
        for text in &all {
            let begins = extensions.iter().any(|rest| {
                let mut whole = text.clone();
                whole.extend_from_slice(rest);
                a.matches(&whole)
            });
            assert_eq!(prefixes.matches(text), begins, "{text:?}");
        }
    }
}

#[test]
fn a_witness_is_the_least_text_of_the_language() {
    let mut seeds = Seeds(0x0163_0002_0000_0004);
    // Every other byte leads where nothing is accepted, so the least text over all bytes is one
    // over these two; and a language of four states with a text has one of at most three bytes.
    let all = texts(b"ab", 4);
    for _ in 0..300 {
        let a = drawn(&mut seeds, b"ab");
        let least = all.iter().find(|text| a.matches(text)).cloned();
        assert_eq!(a.witness(), least);
    }
    assert_eq!(Dfa::none().witness(), None);
    assert_eq!(
        Dfa::literal(b"text", BOUND).expect("six states").witness(),
        Some(b"text".to_vec())
    );
}

/// A transducer as this test reads it: a start, the bytes written where a text may end, and the
/// transitions, which the crate's [`Transducer`] is built from and this test runs by itself.
struct Machine {
    start: u32,
    finals: Vec<Option<Vec<u8>>>,
    edges: Vec<Edge>,
}

impl Machine {
    fn transducer(&self) -> Transducer {
        Transducer::new(self.start, self.finals.clone(), self.edges.clone())
            .expect("the parts make a transducer")
    }

    /// Every text the machine writes for `text`: each run that reads all of it and ends where a
    /// text may end.
    fn writes(&self, text: &[u8]) -> BTreeSet<Vec<u8>> {
        let mut runs: Vec<(u32, Vec<u8>)> = vec![(self.start, Vec::new())];
        for &byte in text {
            let mut longer = Vec::new();
            for (state, written) in &runs {
                for edge in &self.edges {
                    if edge.from == *state && (edge.first..=edge.last).contains(&byte) {
                        let mut more = written.clone();
                        more.extend(edge.out.iter().map(|out| match *out {
                            Out::Byte(out) => out,
                            Out::Read => byte,
                        }));
                        longer.push((edge.to, more));
                    }
                }
            }
            runs = longer;
        }
        runs.into_iter()
            .filter_map(|(state, mut written)| {
                let end = self.finals[state as usize].as_ref()?;
                written.extend_from_slice(end);
                Some(written)
            })
            .collect()
    }
}

fn edge(from: u32, first: u8, last: u8, to: u32, out: Vec<Out>) -> Edge {
    Edge {
        from,
        first,
        last,
        to,
        out,
    }
}

#[test]
fn the_image_of_a_language_is_what_the_transducer_writes_for_its_texts() {
    // `ascii-lower` over `A`, `a` and `b`.
    let lower = Machine {
        start: 0,
        finals: vec![Some(Vec::new())],
        edges: vec![
            edge(0, b'A', b'A', 0, vec![Out::Byte(b'a')]),
            edge(0, b'a', b'b', 0, vec![Out::Read]),
        ],
    };
    // A numeral's leading zeros left out, `a` the zero and `b` the other digit, and `a` for
    // a numeral of zeros alone: `decimal` read and printed.
    let numeral = Machine {
        start: 0,
        finals: vec![None, Some(b"a".to_vec()), Some(Vec::new())],
        edges: vec![
            edge(0, b'a', b'a', 1, Vec::new()),
            edge(0, b'b', b'b', 2, vec![Out::Read]),
            edge(1, b'a', b'a', 1, Vec::new()),
            edge(1, b'b', b'b', 2, vec![Out::Read]),
            edge(2, b'a', b'b', 2, vec![Out::Read]),
        ],
    };
    // A byte written twice: an image longer than its text.
    let twice = Machine {
        start: 0,
        finals: vec![Some(Vec::new())],
        edges: vec![
            edge(0, b'a', b'a', 0, vec![Out::Read, Out::Read]),
            edge(0, b'b', b'b', 0, vec![Out::Read]),
        ],
    };
    // Two runs for one text: `a` written as either letter.
    let either = Machine {
        start: 0,
        finals: vec![Some(Vec::new())],
        edges: vec![
            edge(0, b'a', b'a', 0, vec![Out::Byte(b'a')]),
            edge(0, b'a', b'a', 0, vec![Out::Byte(b'b')]),
            edge(0, b'b', b'b', 0, vec![Out::Read]),
        ],
    };
    let mut seeds = Seeds(0x0163_0002_0000_0005);
    // Each image text of at most five bytes has a text of at most eight that is written as it:
    // no machine here writes fewer bytes than it reads but by leaving out leading zeros, and a
    // drawn automaton of four states takes at most three of them to reach any state it can.
    let images = texts(b"ab", 5);
    for (name, machine, letters) in [
        ("lower", &lower, &b"Aab"[..]),
        ("numeral", &numeral, &b"ab"[..]),
        ("twice", &twice, &b"ab"[..]),
        ("either", &either, &b"ab"[..]),
    ] {
        let transducer = machine.transducer();
        let longest = if letters.len() == 3 { 5 } else { 8 };
        let inputs = texts(letters, longest);
        for _ in 0..60 {
            let a = drawn(&mut seeds, letters);
            let image = a.image(&transducer, BOUND).expect("within the bound");
            let written: BTreeSet<Vec<u8>> = inputs
                .iter()
                .filter(|text| a.matches(text))
                .flat_map(|text| machine.writes(text))
                .collect();
            for text in &images {
                assert_eq!(
                    image.matches(text),
                    written.contains(text),
                    "{name}: {text:?}"
                );
            }
        }
    }
    let all = automaton(0, &[true], &[], 0);
    assert_eq!(
        all.image(&twice.transducer(), 1),
        Err(PastBound {
            states: 2,
            bound: 1
        })
    );
    assert_eq!(
        Dfa::none().image(&twice.transducer(), BOUND),
        Ok(Dfa::none())
    );
}

/// The tokens `a` and `a*b` as one automaton: state 1 accepts `a`, state 2 has read `aa` and
/// more and accepts nothing, state 3 accepts `a*b`, state 4 is dead.
fn a_or_a_star_b() -> Dfa {
    automaton(
        0,
        &[false, true, false, true, false],
        &[
            (0, b'a', 1),
            (0, b'b', 3),
            (1, b'a', 2),
            (1, b'b', 3),
            (2, b'a', 2),
            (2, b'b', 3),
        ],
        4,
    )
}

#[test]
fn the_read_past_a_tokens_end_is_bounded_exactly_when_no_cycle_allows_more() {
    let mut seeds = Seeds(0x0163_0002_0000_0006);
    let all = texts(b";ab", 8);
    for _ in 0..200 {
        let a = drawn(&mut seeds, b"ab");
        let printed = a.print();
        let table = printed.table();
        // The most bytes a walk from the start reads past the end of the token it accepts.
        let most = all
            .iter()
            .filter_map(|text| {
                let mut steps = Steps::default();
                let munch = table.longest_match(text, 0, &mut steps)?;
                Some(steps.0 as usize - munch.end)
            })
            .max()
            .unwrap_or(0);
        match a.lookahead() {
            Lookahead::Bounded { bytes, order } => {
                assert_eq!(most, bytes, "{a:?}");
                assert!(bytes < a.states());
                let place = |state: u32| order.iter().position(|&s| s == state);
                for (at, &state) in order.iter().enumerate() {
                    assert!(!a.accepts(state));
                    for byte in 0..=u8::MAX {
                        if let Some(to) = place(a.step(state, byte)) {
                            assert!(to > at, "{state} goes back to {:?}", order[to]);
                        }
                    }
                }
            }
            Lookahead::Unbounded { cycle } => {
                assert!(most >= a.states(), "{a:?} read only {most} past a token");
                for (at, &state) in cycle.iter().enumerate() {
                    let to = cycle[(at + 1) % cycle.len()];
                    assert!(!a.accepts(state));
                    assert!((0..=u8::MAX).any(|byte| a.step(state, byte) == to));
                }
            }
        }
    }

    // The textbook's two cases: `a` and `a*b` read a run of `a`s to its end for each `a`;
    // `ab` and `abcd` read at most two bytes past `ab`, as `abc;` does.
    assert_eq!(
        a_or_a_star_b().lookahead(),
        Lookahead::Unbounded { cycle: vec![2] }
    );
    let ab_or_abcd = automaton(
        0,
        &[false, false, true, false, true, false],
        &[(0, b'a', 1), (1, b'b', 2), (2, b'c', 3), (3, b'd', 4)],
        5,
    );
    assert_eq!(
        ab_or_abcd.lookahead(),
        Lookahead::Bounded {
            bytes: 2,
            order: vec![3]
        }
    );
}

/// The longest prefix of `text[from..]` the automaton accepts, by its definition.
fn longest(a: &Dfa, text: &[u8], from: usize) -> Option<usize> {
    (from..=text.len())
        .rev()
        .find(|&end| a.matches(&text[from..end]))
}

/// The tokens a walk reads from the start of a text, each from the end of the one before, until
/// none or an empty one is read.
fn tokens(mut munch: impl FnMut(usize) -> Option<Munch<u32>>) -> Vec<Munch<u32>> {
    let mut read = Vec::new();
    let mut from = 0;
    while let Some(token) = munch(from) {
        if token.end == from {
            break;
        }
        from = token.end;
        read.push(token);
    }
    read
}

#[test]
fn the_longest_match_is_its_definition_and_reps_table_keeps_a_text_linear() {
    let mut seeds = Seeds(0x0163_0002_0000_0007);
    let all = texts(b";ab", 6);
    for _ in 0..150 {
        let a = drawn(&mut seeds, b"ab");
        let printed = a.print();
        let table = printed.table();
        for text in &all {
            for from in 0..=text.len() {
                let munch = table.longest_match(text, from, &mut ());
                assert_eq!(munch.map(|m| m.end), longest(&a, text, from), "{text:?}");
                assert!(munch.is_none_or(|m| table.accepts(m.state)));
            }
            assert_eq!(table.longest_match(text, text.len() + 1, &mut ()), None);
            let plain = tokens(|from| table.longest_match(text, from, &mut ()));
            let mut storage = vec![0u8; failure_bits(text.len(), table.states()).div_ceil(8)];
            let mut tabulated =
                Tabulation::new(table, text, &mut storage).expect("storage of the bits");
            assert_eq!(tokens(|from| tabulated.longest_match(from, &mut ())), plain);
        }
    }

    // Over a run of `a`s, `a` and `a*b` read the rest of the run for each token, quadratic in
    // the run; with Reps's table each configuration is recorded once, and the run is linear.
    let printed = a_or_a_star_b().print();
    let table = printed.table();
    let text = vec![b'a'; 1 << 12];
    let states = table.states();
    let most = 2 * text.len() * (states + 2) + 2;

    let mut steps = Steps::default();
    let plain = tokens(|from| table.longest_match(&text, from, &mut steps));
    assert_eq!(plain.len(), text.len());
    assert!(
        steps.0 as usize > most,
        "the walk alone took {} steps",
        steps.0
    );

    let mut storage = vec![0u8; failure_bits(text.len(), states).div_ceil(8)];
    let mut tabulated = Tabulation::new(table, &text, &mut storage).expect("storage of the bits");
    let mut steps = Steps::default();
    assert_eq!(
        tokens(|from| tabulated.longest_match(from, &mut steps)),
        plain
    );
    assert!(steps.0 as usize <= most, "the table took {} steps", steps.0);

    let mut short = [0u8; 1];
    assert_eq!(
        Tabulation::new(table, &text, &mut short).err(),
        Some(Shortage::Failures)
    );
}

#[test]
fn a_walk_taken_up_again_over_the_bits_it_recorded_reads_as_one_walk() {
    let mut seeds = Seeds(0x0163_0002_0000_0010);
    let all = texts(b";ab", 6);
    for _ in 0..100 {
        let (a, b) = (drawn(&mut seeds, b"ab"), drawn(&mut seeds, b"ab"));
        let (printed_a, printed_b) = (a.print(), b.print());
        let (table_a, table_b) = (printed_a.table(), printed_b.table());
        for text in &all {
            let mut bits_a = vec![0u8; failure_bits(text.len(), table_a.states()).div_ceil(8)];
            let mut bits_b = vec![0u8; failure_bits(text.len(), table_b.states()).div_ceil(8)];
            // The two tables read the tokens in turn, each walk taken up again at each token over
            // the bits it recorded at the tokens before: each reads what a walk alone reads.
            let (mut from, mut first) = (0, true);
            loop {
                let (table, bits) = if first {
                    (table_a, &mut bits_a)
                } else {
                    (table_b, &mut bits_b)
                };
                let munch = Tabulation::resume(table, text, bits)
                    .expect("storage of the bits")
                    .longest_match(from, &mut ());
                assert_eq!(munch, table.longest_match(text, from, &mut ()), "{text:?}");
                match munch {
                    Some(token) if token.end > from => from = token.end,
                    _ => break,
                }
                first = !first;
            }
        }
    }

    // Taken up again, a walk keeps what it recorded: over a run of `a`s, `a` and `a*b` stay
    // linear when each token is read by a walk of its own over the one storage, and a storage
    // too short is refused as it is when the walk starts.
    let printed = a_or_a_star_b().print();
    let table = printed.table();
    let text = vec![b'a'; 1 << 12];
    let states = table.states();
    let most = 2 * text.len() * (states + 2) + 2;
    let mut storage = vec![0u8; failure_bits(text.len(), states).div_ceil(8)];
    let mut steps = Steps::default();
    let read = tokens(|from| {
        Tabulation::resume(table, &text, &mut storage)
            .expect("storage of the bits")
            .longest_match(from, &mut steps)
    });
    assert_eq!(read.len(), text.len());
    assert!(steps.0 as usize <= most, "the walks took {} steps", steps.0);
    let mut short = [0u8; 1];
    assert_eq!(
        Tabulation::resume(table, &text, &mut short).err(),
        Some(Shortage::Failures)
    );
}

#[test]
fn each_state_the_printed_form_keeps_is_walked_to_its_number() {
    let mut seeds = Seeds(0x0163_0002_0000_0011);
    let all = texts(b";ab", 6);
    for _ in 0..150 {
        let a = drawn(&mut seeds, b"ab");
        let (printed, numbers) = a.print_numbered();
        assert_eq!(printed, a.print());
        assert_eq!(numbers.len(), a.states());
        let table = printed.table();
        for text in &all {
            let (mut state, mut row) = (a.start(), table.start());
            for at in 0..=text.len() {
                match numbers[state as usize] {
                    Some(number) => assert_eq!(row, number, "{a:?} {text:?}"),
                    None => assert_eq!(Some(row), table.dead(), "{a:?} {text:?}"),
                }
                if let Some(&byte) = text.get(at) {
                    state = a.step(state, byte);
                    row = table.step(row, byte);
                }
            }
        }
    }
}

/// What a test grammar derives, by its definition: for every stretch of `text`, whether each
/// rule derives it, to a fixed point, the terminals read by their automata.
fn derives(terminals: &[Dfa], rules: &[Vec<Vec<Symbol>>], text: &[u8]) -> Vec<Vec<Vec<bool>>> {
    let n = text.len();
    let mut table = vec![vec![vec![false; n + 1]; n + 1]; rules.len()];
    loop {
        let mut grew = false;
        for (rule, alternatives) in rules.iter().enumerate() {
            for sequence in alternatives {
                for from in 0..=n {
                    // Where a reading of the sequence's parts so far, begun at `from`, can end.
                    let mut ends: Vec<bool> = (0..=n).map(|at| at == from).collect();
                    for symbol in sequence {
                        let mut after = vec![false; n + 1];
                        for at in (0..=n).filter(|&at| ends[at]) {
                            for (to, reached) in after.iter_mut().enumerate().skip(at) {
                                *reached |= match *symbol {
                                    Symbol::Terminal(t) => {
                                        terminals[t as usize].matches(&text[at..to])
                                    }
                                    Symbol::Rule(r) => table[r as usize][at][to],
                                };
                            }
                        }
                        ends = after;
                    }
                    for to in (from..=n).filter(|&to| ends[to]) {
                        if !table[rule][from][to] {
                            table[rule][from][to] = true;
                            grew = true;
                        }
                    }
                }
            }
        }
        if !grew {
            return table;
        }
    }
}

struct Case {
    name: &'static str,
    automaton: Dfa,
    terminals: Vec<Dfa>,
    rules: Vec<Vec<Vec<Symbol>>>,
    letters: &'static [u8],
    longest: usize,
}

fn literal(text: &[u8]) -> Dfa {
    Dfa::literal(text, BOUND).expect("a short literal")
}

#[test]
fn the_reachability_of_a_grammar_is_the_states_its_texts_and_their_prefixes_reach() {
    use Symbol::{Rule, Terminal};
    // Every byte turns the parity of the length.
    let parity_edges: Vec<(u32, u8, u32)> = (0..=u8::MAX)
        .flat_map(|byte| [(0, byte, 1), (1, byte, 0)])
        .collect();
    let cases = [
        // Balanced brackets, against the depth modulo three.
        Case {
            name: "brackets",
            automaton: automaton(
                0,
                &[true, false, false, false],
                &[
                    (0, b'(', 1),
                    (1, b'(', 2),
                    (2, b'(', 0),
                    (0, b')', 2),
                    (1, b')', 0),
                    (2, b')', 1),
                ],
                3,
            ),
            terminals: vec![literal(b"("), literal(b")")],
            rules: vec![vec![
                vec![Terminal(0), Rule(0), Terminal(1), Rule(0)],
                vec![],
            ]],
            letters: b"()x",
            longest: 6,
        },
        // A terminal of a regular language with a loop, against the parity of its `b`s.
        Case {
            name: "loop",
            automaton: automaton(
                0,
                &[false, false, false],
                &[
                    (0, b'a', 0),
                    (0, b'b', 1),
                    (0, b'c', 0),
                    (1, b'a', 1),
                    (1, b'b', 0),
                    (1, b'c', 1),
                ],
                2,
            ),
            terminals: vec![
                automaton(0, &[false, true, false], &[(0, b'a', 1), (1, b'b', 1)], 2),
                literal(b"c"),
            ],
            rules: vec![vec![vec![Terminal(0), Rule(0)], vec![Terminal(1)]]],
            letters: b"abc",
            longest: 6,
        },
        // Sums of names and bracketed sums, every text of odd length, against the parity of the
        // length: no text takes a state to itself, and prefixes take each state to both.
        Case {
            name: "sums",
            automaton: automaton(0, &[false, false], &parity_edges, 0),
            terminals: vec![literal(b"n"), literal(b"+"), literal(b"("), literal(b")")],
            rules: vec![
                vec![vec![Rule(2), Rule(1)]],
                vec![vec![Terminal(1), Rule(2), Rule(1)], vec![]],
                vec![vec![Terminal(0)], vec![Terminal(2), Rule(0), Terminal(3)]],
            ],
            letters: b"()+n",
            longest: 5,
        },
        // A rule that derives nothing, and one whose alternative passes through it: no text, and
        // so no prefix, comes of either.
        Case {
            name: "nothing",
            automaton: automaton(
                0,
                &[false, false, false],
                &[
                    (0, b'a', 1),
                    (1, b'a', 0),
                    (0, b'b', 0),
                    (1, b'b', 1),
                    (0, b'c', 0),
                    (1, b'c', 1),
                ],
                2,
            ),
            terminals: vec![literal(b"a"), literal(b"b"), literal(b"c")],
            rules: vec![
                vec![vec![Terminal(0), Rule(0)]],
                vec![vec![Terminal(1)], vec![Rule(0), Terminal(2)]],
            ],
            letters: b"abc",
            longest: 4,
        },
    ];
    for case in cases {
        let grammar = Grammar::new(case.terminals.clone(), case.rules.clone())
            .expect("the symbols name the grammar's parts");
        let summaries = case.automaton.reachability(&grammar);
        let states = case.automaton.states() as u32;
        let run = |from: u32, text: &[u8]| {
            text.iter()
                .fold(from, |state, &byte| case.automaton.step(state, byte))
        };
        let mut whole = vec![BTreeSet::new(); case.rules.len()];
        let mut prefixes = vec![BTreeSet::new(); case.rules.len()];
        for text in texts(case.letters, case.longest) {
            let table = derives(&case.terminals, &case.rules, &text);
            for (rule, derived) in table.iter().enumerate() {
                if !derived[0][text.len()] {
                    continue;
                }
                for from in 0..states {
                    whole[rule].insert((from, run(from, &text)));
                    for end in 1..=text.len() {
                        prefixes[rule].insert((from, run(from, &text[..end])));
                    }
                }
            }
        }
        for (rule, (whole, prefixes)) in whole.iter().zip(&prefixes).enumerate() {
            let rule = rule as u32;
            let found: BTreeSet<(u32, u32)> = summaries.whole(rule).pairs().collect();
            assert_eq!(&found, whole, "{}: the texts of rule {rule}", case.name);
            let found: BTreeSet<(u32, u32)> = summaries.prefixes(rule).pairs().collect();
            assert_eq!(
                &found, prefixes,
                "{}: the prefixes of rule {rule}",
                case.name
            );
        }
    }
    let sums_whole: Vec<(u32, u32)> = {
        let grammar = Grammar::new(
            vec![literal(b"n"), literal(b"+"), literal(b"("), literal(b")")],
            vec![
                vec![vec![Rule(2), Rule(1)]],
                vec![vec![Terminal(1), Rule(2), Rule(1)], vec![]],
                vec![vec![Terminal(0)], vec![Terminal(2), Rule(0), Terminal(3)]],
            ],
        )
        .expect("the symbols name the grammar's parts");
        automaton(0, &[false, false], &parity_edges, 0)
            .reachability(&grammar)
            .whole(0)
            .pairs()
            .collect()
    };
    assert_eq!(sums_whole, vec![(0, 1), (1, 0)]);
}

#[test]
fn parts_that_make_no_automaton_are_refused() {
    assert_eq!(Dfa::new(0, Vec::new(), Vec::new()), Err(Malformed::Shape));
    assert_eq!(
        Dfa::new(0, vec![0; 255], vec![false]),
        Err(Malformed::Shape)
    );
    let mut next = vec![0; 512];
    next[300] = 2;
    assert_eq!(
        Dfa::new(0, next, vec![false, true]),
        Err(Malformed::Target { state: 1 })
    );
    assert_eq!(
        Dfa::new(2, vec![0; 512], vec![false, true]),
        Err(Malformed::Start)
    );

    let classes = [0u8; 256];
    let mut wide = [0u8; 256];
    wide[b'x' as usize] = 2;
    let next = [1u32, 1, 1, 1];
    let accepting = [true, false];
    assert!(Table::new(&classes, &next, &accepting, 0, Some(1)).is_ok());
    assert_eq!(
        Table::new(&classes, &next[..3], &accepting, 0, None).err(),
        Some(Malformed::Shape)
    );
    assert_eq!(
        Table::new(&wide, &next, &accepting, 0, None).err(),
        Some(Malformed::Class { byte: b'x' })
    );
    assert_eq!(
        Table::new(&classes, &[0u32, 2, 1, 1], &accepting, 0, None).err(),
        Some(Malformed::Target { state: 0 })
    );
    assert_eq!(
        Table::new(&classes, &next, &accepting, 2, None).err(),
        Some(Malformed::Start)
    );
    assert_eq!(
        Table::new(&classes, &next, &accepting, 0, Some(0)).err(),
        Some(Malformed::Dead)
    );
    assert_eq!(
        Table::new(&classes, &[1u32, 1, 0, 1], &accepting, 0, Some(1)).err(),
        Some(Malformed::Dead)
    );

    assert_eq!(
        Transducer::new(0, Vec::new(), Vec::new()).err(),
        Some(Malformed::Shape)
    );
    assert_eq!(
        Transducer::new(1, vec![None], Vec::new()).err(),
        Some(Malformed::Start)
    );
    assert_eq!(
        Transducer::new(0, vec![None], vec![edge(0, b'a', b'a', 1, Vec::new())]).err(),
        Some(Malformed::Target { state: 0 })
    );
    assert_eq!(
        Transducer::new(0, vec![None], vec![edge(0, b'b', b'a', 0, Vec::new())]).err(),
        Some(Malformed::Shape)
    );

    assert_eq!(
        Grammar::new(
            vec![literal(b"a")],
            vec![vec![vec![Symbol::Terminal(0)]], vec![vec![Symbol::Rule(2)]]]
        )
        .err(),
        Some(Malformed::Target { state: 1 })
    );
    assert_eq!(
        Grammar::new(Vec::new(), vec![vec![vec![Symbol::Terminal(0)]]]).err(),
        Some(Malformed::Target { state: 0 })
    );
}

#[test]
fn the_core_walks_with_no_heap() {
    // The core is compiled with no heap: `alloc` is in reach only under the build's feature, and
    // no module of the core names it.
    let lib = include_str!("../src/lib.rs");
    let lines: Vec<&str> = lib.lines().collect();
    let declared: Vec<usize> = (0..lines.len())
        .filter(|&at| lines[at].trim() == "extern crate alloc;")
        .collect();
    assert_eq!(declared.len(), 1, "alloc is declared once");
    assert!(declared
        .iter()
        .all(|&at| at > 0 && lines[at - 1].trim() == "#[cfg(feature = \"build\")]"));
    for (name, source) in [
        ("walk.rs", include_str!("../src/walk.rs")),
        ("simulate.rs", include_str!("../src/simulate.rs")),
        ("nfa.rs", include_str!("../src/nfa.rs")),
        ("printed.rs", include_str!("../src/printed.rs")),
        ("syntax.rs", include_str!("../src/syntax.rs")),
        ("utf8.rs", include_str!("../src/utf8.rs")),
    ] {
        assert!(!source.contains("alloc::"), "{name} names alloc");
    }

    // And its walks take nothing from the heap: a printed table read by both walks, and an
    // I-Regexp built and matched, with only the storage this frame holds.
    let printed = a_or_a_star_b().print();
    let text = b"aaab;aab";
    let mut storage = [0u8; 16];
    let mut space = Space::<64, 32>::new();
    let before = allocations();
    let table = Table::new(
        printed.classes(),
        printed.transitions(),
        printed.accepting(),
        printed.start(),
        printed.dead(),
    )
    .expect("the printed parts agree");
    let first = table.longest_match(text, 0, &mut ());
    let mut tabulated = Tabulation::new(table, text, &mut storage).expect("storage of the bits");
    let mut ends = [0usize; 8];
    let mut count = 0;
    let mut from = 0;
    while let Some(token) = tabulated.longest_match(from, &mut ()) {
        if token.end == from || count == ends.len() {
            break;
        }
        ends[count] = token.end;
        count += 1;
        from = token.end;
    }
    let mut slug = space
        .compile("[a-z0-9]+(-[a-z0-9]+)*")
        .expect("within the storage");
    let (whole, part) = (slug.matches(b"an-id-7"), slug.search(b"An id"));
    let after = allocations();
    assert_eq!(after - before, 0, "the walks allocated");
    assert_eq!(first.map(|token| token.end), Some(4));
    assert_eq!(&ends[..count], &[4]);
    assert!(whole && part);
}
