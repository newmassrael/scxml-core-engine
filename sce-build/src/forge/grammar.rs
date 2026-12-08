// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The grammar of a text codec (docs/adr/0163, D1 to D4): its rules inlined
//! into one tree, the tree held to the checks of D2 and the bindings of D3, the
//! printer's domain computed (D4), and the plan the runtime's reader walks
//! (`sce_forge_runtime::grammar::text`) folded from it.
//!
//! No rule reaches itself here (D5's forms are not built), so the inlined tree
//! is a regular expression over the occurrences of its terminals, each
//! occurrence a position of its own: FIRST and FOLLOW are Glushkov's sets of
//! positions (Berry and Sethi 1986), and the terminals expected where the
//! reader stands are those of the positions that can come next. A point's
//! scanner is the product of the automata of the terminals expected there,
//! each state labelled by the terminal it reads (check 3). Check 5 searches the
//! product of a scanner with the printed languages of the positions that
//! follow, which decides it exactly for a regular grammar; check 6 compares the
//! image of what a terminal reads under its conversion with what it reads; D4
//! compares what a value prints with what is read where it is printed.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use sce_rust_regexp::{Dfa, Edge, Lookahead, Out, PastBound, Printed, Refused, Test, Transducer};

use crate::forge::codec_totality::{Refusal, RefusalKind};
use crate::forge::error::{ExprError, ForgeError, GenerateError, ValidationError};
use crate::forge::model::{
    CodecEncoding, CodecModel, GrammarLiteral, GrammarModel, GrammarPart, GrammarRead, GrammarRule,
    GrammarTokenValue, SceType,
};
use crate::forge::print::TEXT_CODEC_LANES;
use crate::forge::standard_host::HostLane;
use crate::forge::value_type::{
    ScopedEnum, ScopedRecord, ScopedUnion, TypeOf, TypeScope, ValueType,
};

/// The name of the bound of the states of a point's scanner and of every
/// automaton a check of it builds, and its library number (docs/adr/0163, D2):
/// the number docs/adr/0149 gives `regexp_states` for the same budget.
pub const SCANNER_STATES: (&str, u32) = ("grammar_scanner_states", 4096);

/// The name of the bound of the bits of Reps's tables a codec's points hold for
/// a text at its input bound, and its library number (docs/adr/0163, D2, check
/// 4): 8 KiB.
pub const SCAN_TABLE_BITS: (&str, u32) = ("grammar_scan_table_bits", 65536);

/// The terminal a scanner reads where the text ends, as the runtime numbers it
/// (`sce_forge_runtime::grammar::text::END`).
pub const END: u32 = u32::MAX;

/// The bytes an automaton reads.
const BYTES: usize = 256;

/// The states this build holds each automaton of a grammar to.
fn scanner_bound() -> usize {
    crate::limits::resolve(SCANNER_STATES.0, SCANNER_STATES.1) as usize
}

/// The bits of Reps's tables this build lets a codec's points hold.
pub fn scan_table_bound() -> u64 {
    u64::from(crate::limits::resolve(SCAN_TABLE_BITS.0, SCAN_TABLE_BITS.1))
}

/// Refuse the codec `m` for `lane` when it is a text a grammar reads and the
/// lane is not one of [`TEXT_CODEC_LANES`] (docs/adr/0185, D8): a text codec
/// is served where its reader is printed, and every other lane names it,
/// itself and the lanes that serve it (`codegen/text-codec-not-served`).
/// Asked once the grammar has been held to its checks, so a grammar that fails
/// one is refused alike on every lane.
pub fn refuse_unserved(m: &CodecModel, lane: HostLane) -> Result<(), GenerateError> {
    if m.encoding != CodecEncoding::Grammar || TEXT_CODEC_LANES.contains(&lane) {
        return Ok(());
    }
    Err(GenerateError::CodegenTextCodecNotServed {
        construct: format!("codec '{}' (sce:encoding=\"grammar\")", m.name),
        lane,
        served_by: TEXT_CODEC_LANES,
        at: m.source_location.clone(),
    })
}

/// Which check of docs/adr/0163, D2 and D3 a grammar fails: each its own
/// diagnostic code, `grammar/<check>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// A token or a literal that reads the empty text (check 1).
    EmptyToken,
    /// A token no binding the root reaches reads (check 1).
    UnboundToken,
    /// A choice, an option or a list the next terminal does not decide (check 2).
    NotLl1,
    /// A rule that reaches itself (check 2, D5).
    RecursiveRule,
    /// Two terminals expected at one point that read one text, neither declared to win
    /// (check 3).
    TerminalsOverlap,
    /// Reps's tables past `grammar_scan_table_bits` (check 4).
    ScanTableTooLarge,
    /// A printed lexeme that the text printed after it would extend (check 5).
    TokensMerge,
    /// A literal its point reads as another terminal (check 5).
    CanonicalSpellingNotRead,
    /// A value read by a token whose printed text the token does not read back (check 6).
    ReadValueNotPrintable,
    /// An automaton of a point past `grammar_scanner_states` (D2).
    ScannerTooLarge,
    /// A token that reads a lexeme its conversion does not (D3).
    ConversionMismatch,
    /// A binding that does not fit the field or the type it binds (D3).
    BindingMismatch,
}

/// A grammar refused by `check`: the element, its name, and why.
fn refusal(
    codec: &str,
    check: Check,
    element: &str,
    name: &str,
    detail: String,
    line: Option<u32>,
) -> ForgeError {
    ForgeError::from(ValidationError::Grammar {
        check,
        codec: codec.to_string(),
        element: element.to_string(),
        name: name.to_string(),
        detail,
    })
    .at_line(line)
}

/// A text as a refusal shows it: in backticks, every character that is not
/// printable escaped, and the empty text named.
fn shown(text: &[u8]) -> String {
    if text.is_empty() {
        return "the empty text".to_string();
    }
    format!("`{}`", String::from_utf8_lossy(text).escape_debug())
}

// ── The plan ──────────────────────────────────────────────────────────────

/// What the build prints for a grammar codec and what a binder of its type
/// writes (docs/adr/0163, D6): the runtime's `Plan`, the sites its binder
/// answers, and the places its printer refuses a value (D4).
#[derive(Debug, Clone)]
pub struct TextPlan {
    /// Every node, a node naming those below it by their index here.
    pub nodes: Vec<PlanNode>,
    /// Every point, each the scanner of the terminals expected there.
    pub points: Vec<PlanPoint>,
    /// The node the whole text is read by.
    pub root: u32,
    /// The most steps a place a refusal names holds.
    pub depth: usize,
    /// Every site, by its number: where a token's lexeme is converted into, or
    /// a value begun.
    pub sites: Vec<Site>,
    /// The places the printer refuses a value at (D4), each `notInLanguage`.
    pub refusals: Vec<Refusal>,
    /// The text each literal is printed as, by its terminal: the text the
    /// document writes it as, which every point it is expected at reads as
    /// itself (D2, check 5). A token's terminal has none: its text is its
    /// value's.
    pub literals: BTreeMap<u32, String>,
    /// The states of the scanners of the tabulated points, summed.
    pub tabulated_states: usize,
    /// How many points walk with Reps's table.
    pub tabulated: usize,
}

impl TextPlan {
    /// The narrowest unsigned integer that numbers every state of every
    /// point's scanner: the state type the plan is printed with.
    pub fn state_type(&self) -> &'static str {
        let most = self
            .points
            .iter()
            .filter_map(|point| point.table.as_ref())
            .map(|table| table.accepting().len())
            .max()
            .unwrap_or(0);
        if most <= 1 << 8 {
            "u8"
        } else if most <= 1 << 16 {
            "u16"
        } else {
            "u32"
        }
    }

    /// The bits of Reps's tables a read of a text of `len` bytes holds: one
    /// for each byte and each state of a tabulated point's scanner (check 4).
    pub fn scan_table_bits(&self, len: u64) -> u64 {
        len.saturating_mul(self.tabulated_states as u64)
    }
}

/// One node of a plan, as the runtime's `Node` holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanNode {
    /// Each part in its order.
    Seq(Vec<u32>),
    /// A terminal read and bound to nothing.
    Literal { point: u32, terminal: u32 },
    /// A terminal read and its lexeme handed to the binder at `site`.
    Token {
        point: u32,
        terminal: u32,
        site: u32,
    },
    /// A member of a record, read by `body`.
    Field { member: String, body: u32 },
    /// A value there when the next terminal is among `starts`.
    Optional {
        point: u32,
        starts: Vec<u32>,
        site: u32,
        body: u32,
    },
    /// A list of elements, each read by `body`.
    List(PlanList),
    /// One alternative of several, chosen by the next terminal.
    Choice {
        point: u32,
        alternatives: Vec<PlanAlternative>,
    },
    /// The end of the text.
    End { point: u32 },
}

/// A list of a plan, as the runtime's `List` holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanList {
    pub first: u32,
    pub next: u32,
    pub starts: Vec<u32>,
    pub prefix: Option<u32>,
    pub separator: Option<u32>,
    pub site: u32,
    pub body: u32,
    pub min: u32,
    pub max: u32,
}

/// An alternative of a choice: taken when the next terminal is among `starts`,
/// and begun at `site`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanAlternative {
    pub starts: Vec<u32>,
    pub site: u32,
    pub body: u32,
}

/// A point of a plan: the scanner of the terminals expected there.
#[derive(Debug, Clone)]
pub struct PlanPoint {
    /// The scanner in the form a walk reads; `None` where only the end of the
    /// text is expected.
    pub table: Option<Printed>,
    /// The terminal each state of the table reads, `END` where it reads none.
    pub ends: Vec<u32>,
    /// Where its Reps's table is kept: the states of the tabulated points
    /// before it, and how many they are; `None` where the scanner reads a
    /// bounded number of bytes past each token (check 4).
    pub tabulation: Option<(usize, usize)>,
    /// Whether the text may end here.
    pub end: bool,
}

/// One step from the value a text is read into to the place a site writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathStep {
    /// A field of a record, or of a union's case record.
    Field(String),
    /// The value an optional holds once it is present.
    Present,
    /// The last element of a list, the one being read.
    Last,
    /// The record of the union's case of this name, the case the value holds.
    Case(String),
}

/// What a binder does at a site.
#[derive(Debug, Clone, PartialEq)]
pub enum SiteAction {
    /// Convert a token's lexeme into the place, of type `ty`.
    Token {
        value: GrammarTokenValue,
        lower: bool,
        ty: ValueType,
    },
    /// Make the optional at the place present.
    Present,
    /// Add an element to the list at the place.
    Push,
    /// Make the union at the place hold its case of this name.
    Case(String),
    /// Make the enum at the place this variant.
    Variant(String),
}

/// A site of a plan: the place it writes and what it writes there.
#[derive(Debug, Clone, PartialEq)]
pub struct Site {
    pub path: Vec<PathStep>,
    pub action: SiteAction,
}

/// The plan of the grammar codec `m`, its imports naming the types of `scope`,
/// held to every check of docs/adr/0163, D2 and D3 that does not depend on the
/// text a reader is given; check 4's bound on Reps's tables is judged where a
/// statement reads a text of a known bound.
pub fn plan(m: &CodecModel, scope: &TypeScope) -> Result<TextPlan, ForgeError> {
    let line = m.source_location.as_ref().and_then(|l| l.line);
    let Some(grammar) = &m.grammar else {
        return Err(refusal(
            &m.name,
            Check::BindingMismatch,
            "codec",
            &m.name,
            "declares sce:encoding=\"grammar\" and holds no grammar".to_string(),
            line,
        ));
    };
    let mut analysis = Analysis::new(&m.name, grammar, scope, line)?;
    analysis.plan()
}

/// The places the encode of the grammar codec `m` refuses a value (D4), or none
/// where its grammar is refused: the refusal is reported where the codec is
/// checked, and a codec refused has no encode.
pub fn refusals(m: &CodecModel, scope: &TypeScope) -> Vec<Refusal> {
    plan(m, scope).map(|plan| plan.refusals).unwrap_or_default()
}

// ── Automata ──────────────────────────────────────────────────────────────

/// The automaton whose states are the keys `explore` reaches from `start` by
/// `step`, numbered in the order a breadth-first search reaches them, each
/// accepting where `accepts` says. Every key set used here is finite and
/// small (a literal's positions, a numeral's comparisons), so the search ends.
fn explore<K: Ord + Clone>(
    start: K,
    step: impl Fn(&K, u8) -> K,
    accepts: impl Fn(&K) -> bool,
) -> Dfa {
    let mut index: BTreeMap<K, u32> = BTreeMap::new();
    let mut keys: Vec<K> = vec![start.clone()];
    index.insert(start, 0);
    let mut next: Vec<u32> = Vec::new();
    let mut at = 0;
    while let Some(key) = keys.get(at).cloned() {
        for byte in 0..=u8::MAX {
            let to = step(&key, byte);
            let id = match index.get(&to) {
                Some(&id) => id,
                None => {
                    let id = keys.len() as u32;
                    index.insert(to.clone(), id);
                    keys.push(to);
                    id
                }
            };
            next.push(id);
        }
        at += 1;
    }
    let accepting = keys.iter().map(accepts).collect();
    Dfa::new(0, next, accepting).expect("a search of every key's transitions is a whole automaton")
}

/// The automaton of `text`, in either case of its ASCII letters where
/// `insensitive`: the positions along the text, and one past it for every
/// other byte.
fn literal_dfa(text: &[u8], insensitive: bool) -> Dfa {
    let dead = text.len() + 1;
    explore(
        0usize,
        |&at, byte| match text.get(at) {
            Some(&want)
                if want == byte
                    || (insensitive && want.is_ascii_alphabetic() && want ^ 0x20 == byte) =>
            {
                at + 1
            }
            _ => dead,
        },
        |&at| at == text.len(),
    )
}

/// The texts of no ASCII capital letter: what a `case="ascii-lower"` token
/// prints, and what a value of it may hold (D3, D4).
fn no_capitals() -> Dfa {
    explore(
        false,
        |&dead, byte| dead || byte.is_ascii_uppercase(),
        |&dead| !dead,
    )
}

/// The texts of well-formed UTF-8 that hold no U+0000: every value of a
/// `string[N]` within its bound (docs/adr/0087, section 2.3). The states are
/// the continuation bytes still owed and the narrower range the second byte of
/// `E0`, `ED`, `F0` and `F4` sequences takes (RFC 3629, section 4).
fn utf8_text() -> Dfa {
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    enum Owed {
        Whole,
        One,
        Two,
        Three,
        AfterE0,
        AfterEd,
        AfterF0,
        AfterF4,
        Dead,
    }
    let continuation = |byte: u8| (0x80..=0xBF).contains(&byte);
    explore(
        Owed::Whole,
        move |&owed, byte| match owed {
            Owed::Whole => match byte {
                0x01..=0x7F => Owed::Whole,
                0xC2..=0xDF => Owed::One,
                0xE0 => Owed::AfterE0,
                0xED => Owed::AfterEd,
                0xE1..=0xEC | 0xEE..=0xEF => Owed::Two,
                0xF0 => Owed::AfterF0,
                0xF1..=0xF3 => Owed::Three,
                0xF4 => Owed::AfterF4,
                _ => Owed::Dead,
            },
            Owed::One if continuation(byte) => Owed::Whole,
            Owed::Two if continuation(byte) => Owed::One,
            Owed::Three if continuation(byte) => Owed::Two,
            Owed::AfterE0 if (0xA0..=0xBF).contains(&byte) => Owed::One,
            Owed::AfterEd if (0x80..=0x9F).contains(&byte) => Owed::One,
            Owed::AfterF0 if (0x90..=0xBF).contains(&byte) => Owed::Two,
            Owed::AfterF4 if (0x80..=0x8F).contains(&byte) => Owed::Two,
            _ => Owed::Dead,
        },
        |&owed| owed == Owed::Whole,
    )
}

/// The digit `byte` spells in `radix`: either case where `any_case`, lower
/// case only otherwise.
fn digit(byte: u8, radix: u32, any_case: bool) -> Option<u32> {
    let byte = if any_case {
        byte.to_ascii_lowercase()
    } else {
        byte
    };
    match byte {
        b'0'..=b'9' => Some(u32::from(byte - b'0')),
        b'a'..=b'f' => Some(u32::from(byte - b'a') + 10),
        _ => None,
    }
    .filter(|&value| value < radix)
}

/// The radix of an integer conversion.
fn radix(value: GrammarTokenValue) -> u32 {
    match value {
        GrammarTokenValue::Hex => 16,
        GrammarTokenValue::Decimal | GrammarTokenValue::Text => 10,
    }
}

/// The numerals an integer conversion reads (D3): a `-` at most, then digits
/// of the radix, a hexadecimal digit in either case.
fn numerals_read(value: GrammarTokenValue) -> Dfa {
    let radix = radix(value);
    // 0: before the sign, 1: after it, 2: after a digit, 3: no numeral.
    explore(
        0u8,
        move |&state, byte| match (state, byte) {
            (0, b'-') => 1,
            (0..=2, _) if digit(byte, radix, true).is_some() => 2,
            _ => 3,
        },
        |&state| state == 2,
    )
}

/// The numerals an integer conversion prints (D3): no leading zero, a `-`
/// below zero and never before zero, lower-case digits.
fn numerals_printed(value: GrammarTokenValue) -> Dfa {
    let radix = radix(value);
    // 0: start, 1: after the sign, 2: zero, 3: digits after a nonzero one, 4: none.
    explore(
        0u8,
        move |&state, byte| {
            let digit = digit(byte, radix, false);
            match (state, byte, digit) {
                (0, b'-', _) => 1,
                (0, _, Some(0)) => 2,
                (1, _, Some(0)) => 4,
                (0 | 1, _, Some(_)) => 3,
                (3, _, Some(_)) => 3,
                _ => 4,
            }
        },
        |&state| state == 2 || state == 3,
    )
}

/// How the numerals of a magnitude compare with a bound's, digit by digit.
fn compared(digit: u32, bound: Option<&u32>) -> Ordering {
    bound.map_or(Ordering::Greater, |bound| digit.cmp(bound))
}

/// The digits of `value` in `radix`, the most significant first.
fn digits_of(mut value: u128, radix: u32) -> Vec<u32> {
    let mut digits = Vec::new();
    loop {
        digits.push((value % u128::from(radix)) as u32);
        value /= u128::from(radix);
        if value == 0 {
            break;
        }
    }
    digits.reverse();
    digits
}

/// The printed numerals of the magnitudes from `low` to `high`, `low <= high`:
/// `0` where `low` is zero, and every numeral of no leading zero between them,
/// decided digit by digit against the digits of both bounds.
fn magnitudes(low: u128, high: u128, radix: u32) -> Dfa {
    let low_digits = digits_of(low, radix);
    let high_digits = digits_of(high, radix);
    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
    enum At {
        Start,
        Zero,
        /// `len` digits read, compared with the low and the high bound's.
        Digits(usize, Ordering, Ordering),
        Dead,
    }
    let step = |at: &At, byte: u8| -> At {
        let Some(digit) = digit(byte, radix, false) else {
            return At::Dead;
        };
        match at {
            At::Start if digit == 0 => At::Zero,
            At::Start => At::Digits(
                1,
                compared(digit, low_digits.first()),
                compared(digit, high_digits.first()),
            ),
            At::Digits(len, by_low, by_high) if *len < high_digits.len() => {
                let by_low = if *len >= low_digits.len() {
                    Ordering::Greater
                } else if *by_low == Ordering::Equal {
                    compared(digit, low_digits.get(*len))
                } else {
                    *by_low
                };
                let by_high = if *by_high == Ordering::Equal {
                    compared(digit, high_digits.get(*len))
                } else {
                    *by_high
                };
                At::Digits(len + 1, by_low, by_high)
            }
            _ => At::Dead,
        }
    };
    let accepts = |at: &At| match at {
        At::Zero => low == 0,
        At::Digits(len, by_low, by_high) => {
            let above_low =
                *len > low_digits.len() || (*len == low_digits.len() && *by_low != Ordering::Less);
            let below_high = *len < high_digits.len()
                || (*len == high_digits.len() && *by_high != Ordering::Greater);
            above_low && below_high
        }
        At::Start | At::Dead => false,
    };
    explore(At::Start, step, accepts)
}

/// The printed numerals of every integer from `low` to `high` (D4): the
/// magnitudes at or above zero, and `-` before the magnitudes below it.
fn numerals_of_range(low: i128, high: i128, radix: u32, bound: usize) -> Result<Dfa, PastBound> {
    let mut language = Dfa::none();
    if high >= 0 {
        language = language.union(&magnitudes(low.max(0) as u128, high as u128, radix), bound)?;
    }
    if low < 0 {
        let least = if high < 0 { high.unsigned_abs() } else { 1 };
        let below = literal_dfa(b"-", false)
            .concatenation(&magnitudes(least, low.unsigned_abs(), radix), bound)?;
        language = language.union(&below, bound)?;
    }
    Ok(language)
}

/// Each state's transitions, a row of 256 for each.
fn rows(dfa: &Dfa) -> Vec<u32> {
    (0..dfa.states() as u32)
        .flat_map(|state| (0..=u8::MAX).map(move |byte| dfa.step(state, byte)))
        .collect()
}

/// Whether an accepting state can be reached from each state.
fn live(next: &[u32], accepting: &[bool]) -> Vec<bool> {
    let states = accepting.len();
    let mut back: Vec<Vec<u32>> = vec![Vec::new(); states];
    for (from, row) in next.chunks(BYTES).enumerate() {
        for &to in row {
            let into = &mut back[to as usize];
            if into.last() != Some(&(from as u32)) {
                into.push(from as u32);
            }
        }
    }
    let mut live = accepting.to_vec();
    let mut stack: Vec<u32> = (0..states as u32).filter(|&s| live[s as usize]).collect();
    while let Some(state) = stack.pop() {
        for &from in &back[state as usize] {
            if !live[from as usize] {
                live[from as usize] = true;
                stack.push(from);
            }
        }
    }
    live
}

/// A language with what a search of it needs: each state's liveness.
struct Lang {
    dfa: Dfa,
    live: Vec<bool>,
}

impl Lang {
    fn of(dfa: Dfa) -> Self {
        let accepting: Vec<bool> = (0..dfa.states() as u32).map(|s| dfa.accepts(s)).collect();
        let live = live(&rows(&dfa), &accepting);
        Lang { dfa, live }
    }
}

/// A point's scanner (D2, check 3): the product of the automata of the
/// terminals expected there, each state labelled by the terminal it reads.
struct Scanner {
    /// The transitions, a row of 256 for each state.
    next: Vec<u32>,
    /// The terminal each state reads, `END` where it reads none.
    labels: Vec<u32>,
    /// Whether some state that reads a terminal can be reached from each.
    live: Vec<bool>,
}

impl Scanner {
    fn step(&self, state: u32, byte: u8) -> u32 {
        self.next[state as usize * BYTES + usize::from(byte)]
    }

    /// The state `text` leads to from the start.
    fn run(&self, text: &[u8]) -> u32 {
        text.iter().fold(0, |state, &byte| self.step(state, byte))
    }

    /// The scanner as an automaton accepting where `reads` holds of a label.
    fn accepting(&self, reads: impl Fn(u32) -> bool) -> Dfa {
        let accepting = self.labels.iter().map(|&label| reads(label)).collect();
        Dfa::new(0, self.next.clone(), accepting).expect("a scanner is a whole automaton")
    }

    /// The texts the scanner reads as `terminal`, each by itself.
    fn reads(&self, terminal: u32) -> Dfa {
        self.accepting(|label| label == terminal)
    }
}

/// How a conversion's read and print compose (D3, check 6): a finite
/// transducer from what a token reads to what its value prints as.
struct Conversion {
    finals: Vec<Option<Vec<u8>>>,
    edges: Vec<Edge>,
}

impl Conversion {
    /// The conversion of `value`, `lower` for `case="ascii-lower"`; `None`
    /// where every lexeme prints as itself.
    fn of(value: GrammarTokenValue, lower: bool) -> Option<Conversion> {
        let edge = |from: u32, first: u8, last: u8, to: u32, out: Vec<Out>| Edge {
            from,
            first,
            last,
            to,
            out,
        };
        match value {
            GrammarTokenValue::Text if !lower => None,
            GrammarTokenValue::Text => Some(Conversion {
                finals: vec![Some(Vec::new())],
                edges: vec![
                    edge(0, 0x00, b'A' - 1, 0, vec![Out::Read]),
                    edge(0, b'Z' + 1, 0xFF, 0, vec![Out::Read]),
                ]
                .into_iter()
                .chain((b'A'..=b'Z').map(|capital| {
                    edge(
                        0,
                        capital,
                        capital,
                        0,
                        vec![Out::Byte(capital.to_ascii_lowercase())],
                    )
                }))
                .collect(),
            }),
            GrammarTokenValue::Decimal | GrammarTokenValue::Hex => {
                // 0: start, 1: after "-", 2: zeros, 3: "-" and zeros, 4: digits,
                // 5: "-" and digits. A leading zero is dropped, a "-" written
                // before the first digit that is not zero, and "0" where none is.
                let mut edges = vec![
                    edge(0, b'-', b'-', 1, Vec::new()),
                    edge(0, b'0', b'0', 2, Vec::new()),
                    edge(1, b'0', b'0', 3, Vec::new()),
                    edge(2, b'0', b'0', 2, Vec::new()),
                    edge(3, b'0', b'0', 3, Vec::new()),
                ];
                let mut digit_ranges: Vec<(u8, u8, Out)> = vec![(b'1', b'9', Out::Read)];
                if value == GrammarTokenValue::Hex {
                    digit_ranges.push((b'a', b'f', Out::Read));
                    digit_ranges.extend((b'A'..=b'F').map(|capital| {
                        (capital, capital, Out::Byte(capital.to_ascii_lowercase()))
                    }));
                }
                for &(first, last, out) in &digit_ranges {
                    edges.push(edge(0, first, last, 4, vec![out]));
                    edges.push(edge(2, first, last, 4, vec![out]));
                    edges.push(edge(1, first, last, 5, vec![Out::Byte(b'-'), out]));
                    edges.push(edge(3, first, last, 5, vec![Out::Byte(b'-'), out]));
                    edges.push(edge(4, first, last, 4, vec![out]));
                    edges.push(edge(5, first, last, 5, vec![out]));
                }
                edges.push(edge(4, b'0', b'0', 4, vec![Out::Read]));
                edges.push(edge(5, b'0', b'0', 5, vec![Out::Read]));
                Some(Conversion {
                    finals: vec![
                        None,
                        None,
                        Some(b"0".to_vec()),
                        Some(b"0".to_vec()),
                        Some(Vec::new()),
                        Some(Vec::new()),
                    ],
                    edges,
                })
            }
        }
    }

    fn transducer(&self) -> Transducer {
        Transducer::new(0, self.finals.clone(), self.edges.clone())
            .expect("a conversion's transducer names only its own states")
    }

    /// A text of `read` this conversion prints as `printed`: a breadth-first
    /// search of the read automaton's states, the transducer's, and how much of
    /// `printed` is written.
    fn preimage(&self, read: &Dfa, printed: &[u8]) -> Option<Vec<u8>> {
        type Key = (u32, u32, usize);
        let start: Key = (read.start(), 0, 0);
        let mut parent: BTreeMap<Key, Option<(Key, u8)>> = BTreeMap::new();
        parent.insert(start, None);
        let mut queue = vec![start];
        let mut head = 0;
        while let Some(&key) = queue.get(head) {
            head += 1;
            let (state, own, written) = key;
            let rest = &printed[written..];
            let ends_here = self.finals[own as usize]
                .as_ref()
                .is_some_and(|end| end.as_slice() == rest);
            if read.accepts(state) && ends_here {
                let mut text = Vec::new();
                let mut at = key;
                while let Some(Some((from, byte))) = parent.get(&at) {
                    text.push(*byte);
                    at = *from;
                }
                text.reverse();
                return Some(text);
            }
            for edge in self.edges.iter().filter(|edge| edge.from == own) {
                for byte in edge.first..=edge.last {
                    let out: Vec<u8> = edge
                        .out
                        .iter()
                        .map(|out| match *out {
                            Out::Byte(written) => written,
                            Out::Read => byte,
                        })
                        .collect();
                    if !rest.starts_with(&out) {
                        continue;
                    }
                    let to: Key = (read.step(state, byte), edge.to, written + out.len());
                    if let std::collections::btree_map::Entry::Vacant(slot) = parent.entry(to) {
                        slot.insert(Some((key, byte)));
                        queue.push(to);
                    }
                }
            }
        }
        None
    }
}

// ── The grammar read ──────────────────────────────────────────────────────

/// A terminal of the grammar: a token, or a literal text, which every point it
/// is expected at scans by its automaton.
struct Terminal {
    /// How a refusal names it: the token's name, or the literal's text.
    name: String,
    element: &'static str,
    line: Option<u32>,
    /// Its language, minimal.
    dfa: Dfa,
    /// The terminals it wins over where both read one text (`over`).
    over: BTreeSet<u32>,
    /// The token it is, by its index; `None` for a literal.
    token: Option<usize>,
    /// A literal's text, as it is printed.
    text: Vec<u8>,
}

/// One node of the inlined tree. A node's parts are numbered before it, so the
/// tree is read bottom-up in the order of its numbers and top-down in reverse.
#[derive(Debug, Clone)]
enum Item {
    Seq(Vec<usize>),
    /// A terminal read; a token's lexeme bound at `site`.
    Term {
        term: u32,
        site: Option<u32>,
    },
    Field {
        member: String,
        body: usize,
    },
    Optional {
        site: u32,
        body: usize,
        at: Place,
    },
    List {
        prefix: Option<usize>,
        separator: Option<usize>,
        site: u32,
        body: usize,
        min: u32,
        max: u32,
        at: Place,
    },
    Choice {
        alternatives: Vec<Alternative>,
        at: Place,
    },
    End,
}

/// An alternative of a choice: the case or variant it reads.
#[derive(Debug, Clone)]
struct Alternative {
    name: String,
    site: u32,
    body: usize,
}

/// Where a part of the grammar stands, as a refusal names it.
#[derive(Debug, Clone)]
struct Place {
    element: &'static str,
    name: String,
    line: Option<u32>,
}

/// The rules inlined into one tree from the first, each part bound to its
/// rule's type (D3).
#[derive(Default)]
struct Tree {
    items: Vec<Item>,
    sites: Vec<Site>,
    /// The rules being inlined, outermost first.
    stack: Vec<usize>,
    /// The rules the tree reached.
    reached: BTreeSet<usize>,
    /// The tokens a binding of the tree reads.
    read: BTreeSet<usize>,
    /// The places the printer refuses a value at for want of an alternative (D4).
    refusals: Vec<Refusal>,
}

impl Tree {
    fn push(&mut self, item: Item) -> usize {
        self.items.push(item);
        self.items.len() - 1
    }

    fn site(&mut self, path: Vec<PathStep>, action: SiteAction) -> u32 {
        self.sites.push(Site { path, action });
        (self.sites.len() - 1) as u32
    }
}

/// `path` and one more step.
fn extended(path: &[PathStep], step: PathStep) -> Vec<PathStep> {
    let mut extended = path.to_vec();
    extended.push(step);
    extended
}

/// How a refusal of the printer names the place `path` leads to: its fields'
/// and cases' names.
fn element_of(path: &[PathStep]) -> String {
    let names: Vec<&str> = path
        .iter()
        .filter_map(|step| match step {
            PathStep::Field(name) | PathStep::Case(name) => Some(name.as_str()),
            PathStep::Present | PathStep::Last => None,
        })
        .collect();
    if names.is_empty() {
        "the value".to_string()
    } else {
        names.join(".")
    }
}

/// What a rule's type is, as its parts bind it.
#[derive(Clone, Copy)]
enum Shape<'s> {
    Record(&'s ScopedRecord),
    Union(&'s ScopedUnion),
    Enum(&'s ScopedEnum),
}

fn shape<'s>(ty: &ValueType, scope: &'s TypeScope) -> Option<Shape<'s>> {
    match ty {
        TypeOf::Record { alias } => scope.records.get(alias).map(Shape::Record),
        TypeOf::Union { alias } => scope.unions.get(alias).map(Shape::Union),
        TypeOf::Scalar(SceType::Enum(reference)) => {
            scope.enums.get(&reference.alias).map(Shape::Enum)
        }
        _ => None,
    }
}

/// Whether two documents are one: by their identities where both were read
/// from a file, by their names otherwise.
fn same_document(identity: &str, name: &str, other_identity: &str, other_name: &str) -> bool {
    if identity.is_empty() || other_identity.is_empty() {
        name == other_name
    } else {
        identity == other_identity
    }
}

/// Whether `a`, named in `a_scope`, and `b`, named in `b_scope`, are one
/// record, union or enum: what a binding is held to here, and the variable a
/// `<sce:lift codec>` writes is held to where the statechart is judged
/// (docs/adr/0163, D12).
pub(crate) fn same_type(
    a: &ValueType,
    a_scope: &TypeScope,
    b: &ValueType,
    b_scope: &TypeScope,
) -> bool {
    match (shape(a, a_scope), shape(b, b_scope)) {
        (Some(Shape::Record(x)), Some(Shape::Record(y))) => {
            same_document(&x.identity, &x.name, &y.identity, &y.name)
        }
        (Some(Shape::Union(x)), Some(Shape::Union(y))) => {
            same_document(&x.identity, &x.name, &y.identity, &y.name)
        }
        (Some(Shape::Enum(x)), Some(Shape::Enum(y))) => {
            x.name == y.name && x.holds_the_values_of(y)
        }
        _ => false,
    }
}

/// Whether a token of conversion `value` binds a place of `ty` (D3): a text
/// into a `string[N]`, a numeral into an integer.
fn takes(value: GrammarTokenValue, ty: &ValueType) -> bool {
    match value {
        GrammarTokenValue::Text => matches!(ty, TypeOf::Text { .. }),
        GrammarTokenValue::Decimal | GrammarTokenValue::Hex => {
            matches!(ty, TypeOf::Scalar(scalar) if scalar.int_value_range().is_some())
        }
    }
}

/// A token's expression refused as a document's expression is
/// (docs/adr/0149, D2).
fn regexp_refusal(regexp: &str, refused: Refused) -> ForgeError {
    match refused {
        Refused::Invalid { offset, reason } => ForgeError::from(ExprError::InvalidRegexp {
            regexp: regexp.to_string(),
            offset,
            reason: crate::forge::regexp_literal::reason_text(reason),
        }),
        Refused::TooLarge { states, bound } => ForgeError::from(ExprError::RegexpTooLarge {
            regexp: regexp.to_string(),
            states,
            bound,
        }),
    }
}

/// The union or the enum a rule's cases choose among.
#[derive(Clone, Copy)]
enum Cased<'s> {
    Union(&'s ScopedUnion),
    Enum(&'s ScopedEnum),
}

/// The sets each node of the tree is decided by (Aho et al. §4.4.2): whether
/// it reads the empty text, the occurrences it can begin with, and those that
/// can come after it.
struct Sets {
    nullable: Vec<bool>,
    first: Vec<BTreeSet<usize>>,
    follow: Vec<BTreeSet<usize>>,
}

impl Sets {
    /// The sets of every node of `items`, the last of which is the root. A
    /// list decides as one that may be empty: its count is judged as it is
    /// read, not by the next terminal.
    fn of(items: &[Item]) -> Sets {
        let mut nullable = vec![false; items.len()];
        let mut first: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); items.len()];
        for (at, item) in items.iter().enumerate() {
            let (empty, begins) = match item {
                Item::Term { .. } | Item::End => (false, BTreeSet::from([at])),
                Item::Seq(parts) => {
                    let mut begins = BTreeSet::new();
                    let mut empty = true;
                    for &part in parts {
                        begins.extend(first[part].iter().copied());
                        if !nullable[part] {
                            empty = false;
                            break;
                        }
                    }
                    (empty, begins)
                }
                Item::Field { body, .. } => (nullable[*body], first[*body].clone()),
                Item::Optional { body, .. } => (true, first[*body].clone()),
                Item::List { prefix, body, .. } => (true, first[prefix.unwrap_or(*body)].clone()),
                Item::Choice { alternatives, .. } => (
                    alternatives
                        .iter()
                        .any(|alternative| nullable[alternative.body]),
                    alternatives
                        .iter()
                        .flat_map(|alternative| first[alternative.body].iter().copied())
                        .collect(),
                ),
            };
            nullable[at] = empty;
            first[at] = begins;
        }
        let mut follow: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); items.len()];
        for at in (0..items.len()).rev() {
            let after = follow[at].clone();
            match &items[at] {
                Item::Seq(parts) => {
                    let mut tail = after;
                    for &part in parts.iter().rev() {
                        follow[part] = tail.clone();
                        if !nullable[part] {
                            tail.clear();
                        }
                        tail.extend(first[part].iter().copied());
                    }
                }
                Item::Field { body, .. } | Item::Optional { body, .. } => follow[*body] = after,
                Item::List {
                    prefix,
                    separator,
                    body,
                    ..
                } => {
                    for opening in prefix.iter().chain(separator.iter()) {
                        follow[*opening] = first[*body].clone();
                    }
                    let mut goes_on = first[separator.unwrap_or(*body)].clone();
                    goes_on.extend(after.iter().copied());
                    follow[*body] = goes_on;
                }
                Item::Choice { alternatives, .. } => {
                    for alternative in alternatives {
                        follow[alternative.body] = after.clone();
                    }
                }
                Item::Term { .. } | Item::End => {}
            }
        }
        Sets {
            nullable,
            first,
            follow,
        }
    }
}

/// The terminal of an occurrence: its own, or `END` for the end of the text.
fn term_of(items: &[Item], occurrence: usize) -> u32 {
    match items[occurrence] {
        Item::Term { term, .. } => term,
        _ => END,
    }
}

/// The terminals of a set of occurrences.
fn terms(items: &[Item], occurrences: &BTreeSet<usize>) -> BTreeSet<u32> {
    occurrences
        .iter()
        .map(|&occurrence| term_of(items, occurrence))
        .collect()
}

/// The sets of terminals the plan's points scan for, each numbered once.
#[derive(Default)]
struct Interned {
    sets: Vec<BTreeSet<u32>>,
    ids: BTreeMap<BTreeSet<u32>, usize>,
}

impl Interned {
    fn id(&mut self, set: BTreeSet<u32>) -> usize {
        if let Some(&id) = self.ids.get(&set) {
            return id;
        }
        self.sets.push(set.clone());
        self.ids.insert(set, self.sets.len() - 1);
        self.sets.len() - 1
    }
}

/// What check 5's search reads: the tree, what follows each occurrence, the
/// context each is read in after another, and the language each prints in each
/// context.
struct Follows<'a> {
    items: &'a [Item],
    follow: &'a [BTreeSet<usize>],
    after: &'a BTreeMap<usize, usize>,
    langs: &'a BTreeMap<(u32, usize), Lang>,
}

/// A merge check 5 found: the text, the length of the printed lexeme it
/// begins with, and the terminal the scanner reads it as.
struct Merge {
    text: Vec<u8>,
    lexeme: usize,
    read_as: u32,
}

/// A node of check 5's search: the scanner's state, whether the lexeme of the
/// occurrence checked is printed whole, and the occurrence being printed, its
/// context and its printed language's state.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Reading {
    state: u32,
    past: bool,
    occurrence: usize,
    context: usize,
    at: u32,
}

impl Follows<'_> {
    /// Check 5 for `occurrence` read in `context` by `scanner`: a printed
    /// lexeme of it followed by a nonempty prefix of what the printer can write
    /// after it, across every occurrence that can follow, that the scanner reads
    /// as a terminal. A breadth-first search of the scanner's states with each
    /// printed language's, so the merge found is a shortest one.
    fn merge(&self, scanner: &Scanner, context: usize, occurrence: usize) -> Option<Merge> {
        let lang = |occurrence: usize, context: usize| {
            self.langs.get(&(term_of(self.items, occurrence), context))
        };
        let start = Reading {
            state: 0,
            past: false,
            occurrence,
            context,
            at: lang(occurrence, context)?.dfa.start(),
        };
        let mut parent: BTreeMap<Reading, Option<(Reading, Option<u8>)>> = BTreeMap::new();
        parent.insert(start, None);
        let mut queue = vec![start];
        let mut head = 0;
        while let Some(&reading) = queue.get(head) {
            head += 1;
            let Some(printed) = lang(reading.occurrence, reading.context) else {
                continue;
            };
            let mut reached: Vec<(Reading, Option<u8>)> = Vec::new();
            if printed.dfa.accepts(reading.at) {
                let context = self.after.get(&reading.occurrence).copied();
                for &next in &self.follow[reading.occurrence] {
                    let (Some(context), Item::Term { .. }) = (context, &self.items[next]) else {
                        continue;
                    };
                    if let Some(next_lang) = lang(next, context) {
                        let to = Reading {
                            state: reading.state,
                            past: true,
                            occurrence: next,
                            context,
                            at: next_lang.dfa.start(),
                        };
                        reached.push((to, None));
                    }
                }
            }
            for byte in 0..=u8::MAX {
                let at = printed.dfa.step(reading.at, byte);
                if !printed.live[at as usize] {
                    continue;
                }
                let state = scanner.step(reading.state, byte);
                if reading.past && scanner.labels[state as usize] != END {
                    let mut bytes: Vec<(u8, bool)> = vec![(byte, true)];
                    let mut back = reading;
                    while let Some(Some((from, edge))) = parent.get(&back) {
                        if let Some(edge) = edge {
                            bytes.push((*edge, back.past));
                        }
                        back = *from;
                    }
                    bytes.reverse();
                    return Some(Merge {
                        lexeme: bytes.iter().filter(|(_, past)| !past).count(),
                        text: bytes.into_iter().map(|(byte, _)| byte).collect(),
                        read_as: scanner.labels[state as usize],
                    });
                }
                if !scanner.live[state as usize] {
                    continue;
                }
                reached.push((
                    Reading {
                        state,
                        at,
                        ..reading
                    },
                    Some(byte),
                ));
            }
            for (to, edge) in reached {
                if let std::collections::btree_map::Entry::Vacant(slot) = parent.entry(to) {
                    slot.insert(Some((reading, edge)));
                    queue.push(to);
                }
            }
        }
        None
    }
}

/// A grammar codec being read and checked.
struct Analysis<'g> {
    codec: &'g str,
    /// The row of the codec's root, where a refusal of the whole codec stands.
    line: Option<u32>,
    grammar: &'g GrammarModel,
    scope: &'g TypeScope,
    tokens: BTreeMap<&'g str, usize>,
    rules: BTreeMap<&'g str, usize>,
    terminals: Vec<Terminal>,
    literals: BTreeMap<(Vec<u8>, bool), u32>,
    scanners: BTreeMap<BTreeSet<u32>, Scanner>,
}

impl<'g> Analysis<'g> {
    /// The grammar's names resolved and its terminals built: the tokens first,
    /// numbered as declared, then each literal text at its first use.
    fn new(
        codec: &'g str,
        grammar: &'g GrammarModel,
        scope: &'g TypeScope,
        line: Option<u32>,
    ) -> Result<Self, ForgeError> {
        let mut analysis = Analysis {
            codec,
            line,
            grammar,
            scope,
            tokens: BTreeMap::new(),
            rules: BTreeMap::new(),
            terminals: Vec::new(),
            literals: BTreeMap::new(),
            scanners: BTreeMap::new(),
        };
        analysis.names()?;
        analysis.token_terminals()?;
        for rule in &grammar.rules {
            analysis.literal_terminals(&rule.body)?;
        }
        Ok(analysis)
    }

    fn refuse(
        &self,
        check: Check,
        element: &str,
        name: &str,
        detail: String,
        line: Option<u32>,
    ) -> ForgeError {
        refusal(self.codec, check, element, name, detail, line.or(self.line))
    }

    fn mismatch(&self, element: &str, name: &str, detail: String, line: Option<u32>) -> ForgeError {
        self.refuse(Check::BindingMismatch, element, name, detail, line)
    }

    fn too_large(
        &self,
        element: &str,
        name: &str,
        past: PastBound,
        line: Option<u32>,
    ) -> ForgeError {
        self.refuse(
            Check::ScannerTooLarge,
            element,
            name,
            format!(
                "an automaton its checks build reaches {} states, past the bound \
                 grammar_scanner_states={}: raise it with --limit grammar_scanner_states=N",
                past.states, past.bound
            ),
            line,
        )
    }

    /// How a refusal shows a terminal.
    fn shown_terminal(&self, terminal: u32) -> String {
        match self.terminals.get(terminal as usize) {
            None => "the end of the text".to_string(),
            Some(found) if found.token.is_some() => format!("the token `{}`", found.name),
            Some(found) => format!("the literal `{}`", found.name),
        }
    }

    /// How a refusal names the terminals expected at a point.
    fn shown_expected(&self, expected: &BTreeSet<u32>) -> String {
        let shown: Vec<String> = expected.iter().map(|&t| self.shown_terminal(t)).collect();
        shown.join(", ")
    }

    fn names(&mut self) -> Result<(), ForgeError> {
        let grammar = self.grammar;
        for (at, token) in grammar.tokens.iter().enumerate() {
            if self.tokens.insert(token.name.as_str(), at).is_some() {
                return Err(self.mismatch(
                    "token",
                    &token.name,
                    "is declared twice, and a binding names one token by its name".to_string(),
                    token.line,
                ));
            }
        }
        for (at, rule) in grammar.rules.iter().enumerate() {
            if self.rules.insert(rule.name.as_str(), at).is_some() {
                return Err(self.mismatch(
                    "rule",
                    &rule.name,
                    "is declared twice, and a binding names one rule by its name".to_string(),
                    rule.line,
                ));
            }
        }
        if grammar.rules.is_empty() {
            return Err(self.mismatch(
                "codec",
                self.codec,
                "declares no rule, and its first rule reads the whole text".to_string(),
                None,
            ));
        }
        Ok(())
    }

    /// The tokens named in an `over`, as terminals.
    fn over(
        &self,
        names: &[String],
        element: &str,
        name: &str,
        line: Option<u32>,
    ) -> Result<BTreeSet<u32>, ForgeError> {
        names
            .iter()
            .map(|over| {
                self.tokens
                    .get(over.as_str())
                    .map(|&at| at as u32)
                    .ok_or_else(|| {
                        self.mismatch(
                            element,
                            name,
                            format!("wins over `{over}`, which names no token of the grammar"),
                            line,
                        )
                    })
            })
            .collect()
    }

    /// Each token's terminal, held to check 1 and to its conversion (D3).
    fn token_terminals(&mut self) -> Result<(), ForgeError> {
        let grammar = self.grammar;
        let bound = scanner_bound();
        for (index, token) in grammar.tokens.iter().enumerate() {
            let line = token.line.or(self.line);
            let compiled = crate::forge::regexp_literal::compiled(&token.regexp)
                .map_err(|refused| regexp_refusal(&token.regexp, refused).at_line(line))?;
            let dfa = compiled
                .deterministic(Test::Matches, bound)
                .map_err(|past| self.too_large("token", &token.name, past, token.line))?
                .minimal();
            if dfa.accepts(dfa.start()) {
                return Err(self.refuse(
                    Check::EmptyToken,
                    "token",
                    &token.name,
                    "reads the empty text, and every token reads at least one byte, so the \
                     reader moves on with each one (D2, check 1): a part that may be absent \
                     is an option"
                        .to_string(),
                    token.line,
                ));
            }
            if token.lower && token.value != GrammarTokenValue::Text {
                return Err(self.refuse(
                    Check::ConversionMismatch,
                    "token",
                    &token.name,
                    "declares case=\"ascii-lower\", which only a text conversion reads by"
                        .to_string(),
                    token.line,
                ));
            }
            if token.value != GrammarTokenValue::Text {
                let outside = dfa
                    .difference(&numerals_read(token.value), bound)
                    .map_err(|past| self.too_large("token", &token.name, past, token.line))?;
                if let Some(lexeme) = outside.witness() {
                    return Err(self.refuse(
                        Check::ConversionMismatch,
                        "token",
                        &token.name,
                        format!(
                            "reads {}, which its conversion does not: an integer is read from a \
                             `-` at most and then digits of its radix",
                            shown(&lexeme)
                        ),
                        token.line,
                    ));
                }
            }
            let over = self.over(&token.over, "token", &token.name, token.line)?;
            self.terminals.push(Terminal {
                name: token.name.clone(),
                element: "token",
                line: token.line,
                dfa,
                over,
                token: Some(index),
                text: Vec::new(),
            });
        }
        Ok(())
    }

    /// The terminal of each literal of `parts`, at any depth.
    fn literal_terminals(&mut self, parts: &[GrammarPart]) -> Result<(), ForgeError> {
        for part in parts {
            match part {
                GrammarPart::Literal { literal } => {
                    self.literal_terminal(literal)?;
                }
                GrammarPart::Optional { prefix, .. } => {
                    if let Some(literal) = prefix {
                        self.literal_terminal(literal)?;
                    }
                }
                GrammarPart::List {
                    prefix, separator, ..
                } => {
                    for literal in prefix.iter().chain(separator.iter()) {
                        self.literal_terminal(literal)?;
                    }
                }
                GrammarPart::Cases { cases } => {
                    for case in cases {
                        self.literal_terminals(&case.body)?;
                    }
                }
                GrammarPart::Field { .. } => {}
            }
        }
        Ok(())
    }

    /// The terminal of `literal`, one for each text and case: made at its first
    /// use, and winning over the tokens every use names.
    fn literal_terminal(&mut self, literal: &GrammarLiteral) -> Result<u32, ForgeError> {
        let over = self.over(&literal.over, "literal", &literal.text, literal.line)?;
        let key = (literal.text.as_bytes().to_vec(), literal.insensitive);
        if let Some(&id) = self.literals.get(&key) {
            self.terminals[id as usize].over.extend(over);
            return Ok(id);
        }
        if literal.text.is_empty() {
            return Err(self.refuse(
                Check::EmptyToken,
                "literal",
                &literal.text,
                "is empty, and every terminal reads at least one byte (D2, check 1)".to_string(),
                literal.line,
            ));
        }
        let id = self.terminals.len() as u32;
        self.terminals.push(Terminal {
            name: literal.text.clone(),
            element: "literal",
            line: literal.line,
            dfa: literal_dfa(literal.text.as_bytes(), literal.insensitive),
            over,
            token: None,
            text: literal.text.as_bytes().to_vec(),
        });
        self.literals.insert(key, id);
        Ok(id)
    }

    // ── Inlining and binding (D3) ──────────────────────────────────────────

    fn literal_item(&self, tree: &mut Tree, literal: &GrammarLiteral) -> usize {
        let key = (literal.text.as_bytes().to_vec(), literal.insensitive);
        let term = *self
            .literals
            .get(&key)
            .expect("every literal was given its terminal before the rules were inlined");
        tree.push(Item::Term { term, site: None })
    }

    /// The tree rule `index` reads, inlined at `path`, its parts bound to its
    /// type.
    fn rule(&self, tree: &mut Tree, index: usize, path: &[PathStep]) -> Result<usize, ForgeError> {
        let rule = &self.grammar.rules[index];
        if let Some(at) = tree.stack.iter().position(|&open| open == index) {
            let cycle: Vec<&str> = tree.stack[at..]
                .iter()
                .map(|&open| self.grammar.rules[open].name.as_str())
                .chain([rule.name.as_str()])
                .collect();
            return Err(self.refuse(
                Check::RecursiveRule,
                "rule",
                &rule.name,
                format!(
                    "reaches itself through {}, and a rule that reaches itself is read with a \
                     stack, which none of the forms that bound one is declared to bound (D5)",
                    cycle.join(" -> ")
                ),
                rule.line,
            ));
        }
        tree.stack.push(index);
        tree.reached.insert(index);
        let body = match shape(&rule.sce_type, self.scope) {
            Some(Shape::Record(record)) => self.record(tree, rule, &rule.body, record, path)?,
            Some(Shape::Union(union)) => self.cases(tree, rule, Cased::Union(union), path)?,
            Some(Shape::Enum(enumeration)) => {
                self.cases(tree, rule, Cased::Enum(enumeration), path)?
            }
            None => {
                return Err(self.mismatch(
                    "rule",
                    &rule.name,
                    format!(
                        "is of {}, and a rule binds a record, a union or an enum the codec \
                         imports",
                        rule.sce_type
                    ),
                    rule.line,
                ))
            }
        };
        tree.stack.pop();
        Ok(body)
    }

    /// The field `name` of `record`, bound once.
    fn field<'r>(
        &self,
        rule: &GrammarRule,
        record: &'r ScopedRecord,
        name: &str,
        bound: &mut BTreeSet<&'r str>,
    ) -> Result<&'r ValueType, ForgeError> {
        let Some((declared, ty)) = record.fields.iter().find(|(field, _)| field == name) else {
            return Err(self.mismatch(
                "rule",
                &rule.name,
                format!("binds `{name}`, which is no field of {}", record.name),
                rule.line,
            ));
        };
        if !bound.insert(declared.as_str()) {
            return Err(self.mismatch(
                "rule",
                &rule.name,
                format!(
                    "binds the field `{name}` twice, and each field is bound exactly once, so \
                     a text is read into one value"
                ),
                rule.line,
            ));
        }
        Ok(ty)
    }

    /// The parts of a record's rule or of a union's case, each field of
    /// `record` bound exactly once, in the order the document writes them.
    fn record(
        &self,
        tree: &mut Tree,
        rule: &GrammarRule,
        parts: &[GrammarPart],
        record: &ScopedRecord,
        path: &[PathStep],
    ) -> Result<usize, ForgeError> {
        let mut bound: BTreeSet<&str> = BTreeSet::new();
        let mut seq = Vec::new();
        for part in parts {
            let item = match part {
                GrammarPart::Literal { literal } => self.literal_item(tree, literal),
                GrammarPart::Field { name, read } => {
                    let ty = self.field(rule, record, name, &mut bound)?;
                    if matches!(ty, TypeOf::Optional { .. } | TypeOf::List { .. }) {
                        return Err(self.mismatch(
                            "rule",
                            &rule.name,
                            format!(
                                "binds the field `{name}` of {ty} by <sce:field>, and an \
                                 optional field is bound by <sce:option>, a list by <sce:list>"
                            ),
                            rule.line,
                        ));
                    }
                    let at = extended(path, PathStep::Field(name.clone()));
                    let body = self.read(tree, rule, read, ty, &record.scope, &at)?;
                    tree.push(Item::Field {
                        member: name.clone(),
                        body,
                    })
                }
                GrammarPart::Optional {
                    field,
                    prefix,
                    value,
                } => {
                    let ty = self.field(rule, record, field, &mut bound)?;
                    let TypeOf::Optional { elem } = ty else {
                        return Err(self.mismatch(
                            "rule",
                            &rule.name,
                            format!(
                                "binds the field `{field}` of {ty} by <sce:option>, which \
                                 binds an optional<T>"
                            ),
                            rule.line,
                        ));
                    };
                    let at = extended(path, PathStep::Field(field.clone()));
                    let site = tree.site(at.clone(), SiteAction::Present);
                    let mut inner = Vec::new();
                    if let Some(prefix) = prefix {
                        inner.push(self.literal_item(tree, prefix));
                    }
                    let present = extended(&at, PathStep::Present);
                    inner.push(self.read(tree, rule, value, elem, &record.scope, &present)?);
                    let body = tree.push(Item::Seq(inner));
                    let optional = tree.push(Item::Optional {
                        site,
                        body,
                        at: Place {
                            element: "option",
                            name: field.clone(),
                            line: rule.line,
                        },
                    });
                    tree.push(Item::Field {
                        member: field.clone(),
                        body: optional,
                    })
                }
                GrammarPart::List {
                    field,
                    prefix,
                    separator,
                    element,
                } => {
                    let ty = self.field(rule, record, field, &mut bound)?;
                    let TypeOf::List { elem, max } = ty else {
                        return Err(self.mismatch(
                            "rule",
                            &rule.name,
                            format!(
                                "binds the field `{field}` of {ty} by <sce:list>, which binds a \
                                 list<T>[N]"
                            ),
                            rule.line,
                        ));
                    };
                    let at = extended(path, PathStep::Field(field.clone()));
                    let site = tree.site(at.clone(), SiteAction::Push);
                    let prefix = prefix
                        .as_ref()
                        .map(|prefix| self.literal_item(tree, prefix));
                    let separator = separator
                        .as_ref()
                        .map(|separator| self.literal_item(tree, separator));
                    let last = extended(&at, PathStep::Last);
                    let body = self.read(tree, rule, element, elem, &record.scope, &last)?;
                    let list = tree.push(Item::List {
                        prefix,
                        separator,
                        site,
                        body,
                        min: max.min,
                        max: max.max,
                        at: Place {
                            element: "list",
                            name: field.clone(),
                            line: rule.line,
                        },
                    });
                    tree.push(Item::Field {
                        member: field.clone(),
                        body: list,
                    })
                }
                GrammarPart::Cases { .. } => {
                    return Err(self.mismatch(
                        "rule",
                        &rule.name,
                        format!(
                            "holds <sce:cases> in a rule of the record {}, and cases bind a \
                             union's cases or an enum's variants",
                            record.name
                        ),
                        rule.line,
                    ))
                }
            };
            seq.push(item);
        }
        if let Some((name, _)) = record
            .fields
            .iter()
            .find(|(name, _)| !bound.contains(name.as_str()))
        {
            return Err(self.mismatch(
                "rule",
                &rule.name,
                format!(
                    "binds no part to the field `{name}` of {}, and each field is bound \
                     exactly once, so what is printed is all of the value",
                    record.name
                ),
                rule.line,
            ));
        }
        Ok(tree.push(Item::Seq(seq)))
    }

    /// The tree `read` reads into a place of `ty`, named in `ty_scope`, at
    /// `path`.
    fn read(
        &self,
        tree: &mut Tree,
        rule: &GrammarRule,
        read: &GrammarRead,
        ty: &ValueType,
        ty_scope: &TypeScope,
        path: &[PathStep],
    ) -> Result<usize, ForgeError> {
        match read {
            GrammarRead::Token(name) => {
                let Some(&token) = self.tokens.get(name.as_str()) else {
                    return Err(self.mismatch(
                        "rule",
                        &rule.name,
                        format!("reads the token `{name}`, which the grammar does not declare"),
                        rule.line,
                    ));
                };
                let declared = &self.grammar.tokens[token];
                if !takes(declared.value, ty) {
                    return Err(self.mismatch(
                        "rule",
                        &rule.name,
                        format!(
                            "reads the token `{name}` into a place of {ty}, and a text \
                             conversion binds a string[N], an integer conversion an integer"
                        ),
                        rule.line,
                    ));
                }
                tree.read.insert(token);
                let site = tree.site(
                    path.to_vec(),
                    SiteAction::Token {
                        value: declared.value,
                        lower: declared.lower,
                        ty: ty.clone(),
                    },
                );
                Ok(tree.push(Item::Term {
                    term: token as u32,
                    site: Some(site),
                }))
            }
            GrammarRead::Rule(name) => {
                let Some(&index) = self.rules.get(name.as_str()) else {
                    return Err(self.mismatch(
                        "rule",
                        &rule.name,
                        format!("reads the rule `{name}`, which the grammar does not declare"),
                        rule.line,
                    ));
                };
                let called = &self.grammar.rules[index];
                if !same_type(&called.sce_type, self.scope, ty, ty_scope) {
                    return Err(self.mismatch(
                        "rule",
                        &rule.name,
                        format!(
                            "reads the rule `{name}` of {} into a place of {ty}",
                            called.sce_type
                        ),
                        rule.line,
                    ));
                }
                self.rule(tree, index, path)
            }
        }
    }

    /// A case's parts where its case or variant holds no record: literals only.
    fn literals_only(
        &self,
        tree: &mut Tree,
        rule: &GrammarRule,
        parts: &[GrammarPart],
        case: &str,
    ) -> Result<usize, ForgeError> {
        let mut seq = Vec::new();
        for part in parts {
            let GrammarPart::Literal { literal } = part else {
                return Err(self.mismatch(
                    "case",
                    case,
                    format!(
                        "binds a value in the rule `{}`, and its case holds no record",
                        rule.name
                    ),
                    rule.line,
                ));
            };
            seq.push(self.literal_item(tree, literal));
        }
        Ok(tree.push(Item::Seq(seq)))
    }

    /// The parts of a union's or an enum's rule: literals around one
    /// `<sce:cases>`, whose alternatives each read a case or a variant.
    fn cases(
        &self,
        tree: &mut Tree,
        rule: &GrammarRule,
        cased: Cased<'_>,
        path: &[PathStep],
    ) -> Result<usize, ForgeError> {
        let mut seq = Vec::new();
        let mut chosen = false;
        for part in &rule.body {
            match part {
                GrammarPart::Literal { literal } => seq.push(self.literal_item(tree, literal)),
                GrammarPart::Cases { cases } if !chosen => {
                    chosen = true;
                    if cases.is_empty() {
                        return Err(self.mismatch(
                            "rule",
                            &rule.name,
                            "holds <sce:cases> of no case".to_string(),
                            rule.line,
                        ));
                    }
                    let mut named: BTreeSet<&str> = BTreeSet::new();
                    let mut alternatives = Vec::new();
                    for case in cases {
                        if !named.insert(case.name.as_str()) {
                            return Err(self.mismatch(
                                "case",
                                &case.name,
                                format!("is an alternative of the rule `{}` twice", rule.name),
                                case.line,
                            ));
                        }
                        let (site, body) = match cased {
                            Cased::Union(union) => {
                                let Some(declared) =
                                    union.cases.iter().find(|c| c.variant.name == case.name)
                                else {
                                    return Err(self.mismatch(
                                        "case",
                                        &case.name,
                                        format!("is no case of the union {}", union.name),
                                        case.line,
                                    ));
                                };
                                let site =
                                    tree.site(path.to_vec(), SiteAction::Case(case.name.clone()));
                                let body = match &declared.record {
                                    Some(alias) => {
                                        let Some(record) = union.scope.records.get(alias) else {
                                            return Err(self.mismatch(
                                                "case",
                                                &case.name,
                                                format!(
                                                    "holds the record {alias}, which the union {} \
                                                     does not import",
                                                    union.name
                                                ),
                                                case.line,
                                            ));
                                        };
                                        let within =
                                            extended(path, PathStep::Case(case.name.clone()));
                                        self.record(tree, rule, &case.body, record, &within)?
                                    }
                                    None => {
                                        self.literals_only(tree, rule, &case.body, &case.name)?
                                    }
                                };
                                (site, body)
                            }
                            Cased::Enum(enumeration) => {
                                if !enumeration.variants.iter().any(|v| v.name == case.name) {
                                    return Err(self.mismatch(
                                        "case",
                                        &case.name,
                                        format!("is no variant of the enum {}", enumeration.name),
                                        case.line,
                                    ));
                                }
                                let site = tree
                                    .site(path.to_vec(), SiteAction::Variant(case.name.clone()));
                                (
                                    site,
                                    self.literals_only(tree, rule, &case.body, &case.name)?,
                                )
                            }
                        };
                        alternatives.push(Alternative {
                            name: case.name.clone(),
                            site,
                            body,
                        });
                    }
                    // D4: a case or a variant no alternative reads has no text.
                    let (what, declared): (&str, Vec<&str>) = match cased {
                        Cased::Union(union) => (
                            "case",
                            union
                                .cases
                                .iter()
                                .map(|c| c.variant.name.as_str())
                                .collect(),
                        ),
                        Cased::Enum(enumeration) => (
                            "variant",
                            enumeration
                                .variants
                                .iter()
                                .map(|v| v.name.as_str())
                                .collect(),
                        ),
                    };
                    for missing in declared.into_iter().filter(|name| !named.contains(name)) {
                        tree.refusals.push(Refusal {
                            kind: RefusalKind::NotInLanguage,
                            element: element_of(path),
                            reason: format!(
                                "the {what} `{missing}` has no alternative in the rule `{}`, \
                                 so a value of it has no text",
                                rule.name
                            ),
                        });
                    }
                    let choice = tree.push(Item::Choice {
                        alternatives,
                        at: Place {
                            element: "rule",
                            name: rule.name.clone(),
                            line: rule.line,
                        },
                    });
                    seq.push(choice);
                }
                GrammarPart::Cases { .. } => {
                    return Err(self.mismatch(
                        "rule",
                        &rule.name,
                        "holds <sce:cases> twice, and a rule of a union or an enum chooses once"
                            .to_string(),
                        rule.line,
                    ))
                }
                GrammarPart::Field { .. }
                | GrammarPart::Optional { .. }
                | GrammarPart::List { .. } => {
                    return Err(self.mismatch(
                        "rule",
                        &rule.name,
                        format!(
                            "binds a field in a rule of {}, which has none: a case's fields are \
                             bound within its <sce:case>",
                            rule.sce_type
                        ),
                        rule.line,
                    ))
                }
            }
        }
        if !chosen {
            return Err(self.mismatch(
                "rule",
                &rule.name,
                format!(
                    "is of {} and holds no <sce:cases>, and a rule of a union or an enum reads \
                     one of its cases",
                    rule.sce_type
                ),
                rule.line,
            ));
        }
        Ok(tree.push(Item::Seq(seq)))
    }

    // ── The checks of D2 and the plan ──────────────────────────────────────

    /// The tree, held to checks 1 to 6 and folded into the plan the runtime
    /// walks.
    fn plan(&mut self) -> Result<TextPlan, ForgeError> {
        let grammar = self.grammar;
        let first_rule = &grammar.rules[0];
        if !same_type(
            &first_rule.sce_type,
            self.scope,
            &grammar.sce_type,
            self.scope,
        ) {
            return Err(self.mismatch(
                "rule",
                &first_rule.name,
                format!(
                    "is the first rule, which reads the whole text, and is of {}, where the \
                     codec's sce:type is {}",
                    first_rule.sce_type, grammar.sce_type
                ),
                first_rule.line,
            ));
        }
        let mut tree = Tree::default();
        let body = self.rule(&mut tree, 0, &[])?;
        let end = tree.push(Item::End);
        let root = tree.push(Item::Seq(vec![body, end]));
        // Every rule is bound to its type, whether the first reaches it or not.
        for index in 0..grammar.rules.len() {
            if !tree.reached.contains(&index) {
                self.rule(&mut Tree::default(), index, &[])?;
            }
        }
        for (index, token) in grammar.tokens.iter().enumerate() {
            if !tree.read.contains(&index) {
                return Err(self.refuse(
                    Check::UnboundToken,
                    "token",
                    &token.name,
                    "is read by no binding the first rule reaches, and a token's lexeme is a \
                     value's (D2, check 1)"
                        .to_string(),
                    token.line,
                ));
            }
        }
        let items = &tree.items;
        let sets = Sets::of(items);
        self.decided(items, &sets)?;

        // The points: the terminals expected where each node reads one.
        let expected_at = |item: usize| -> BTreeSet<u32> {
            let mut expected = terms(items, &sets.first[item]);
            if sets.nullable[item] {
                expected.extend(terms(items, &sets.follow[item]));
            }
            expected
        };
        let mut points = Interned::default();
        let mut point_of: Vec<Option<usize>> = vec![None; items.len()];
        let mut next_point_of: Vec<Option<usize>> = vec![None; items.len()];
        let mut parts_of_lists: BTreeSet<usize> = BTreeSet::new();
        for (at, item) in items.iter().enumerate() {
            match item {
                Item::Term { term, .. } => point_of[at] = Some(points.id(BTreeSet::from([*term]))),
                Item::End => point_of[at] = Some(points.id(BTreeSet::from([END]))),
                Item::Optional { .. } | Item::Choice { .. } => {
                    point_of[at] = Some(points.id(expected_at(at)));
                }
                Item::List {
                    prefix,
                    separator,
                    body,
                    ..
                } => {
                    point_of[at] = Some(points.id(expected_at(at)));
                    let mut goes_on = terms(items, &sets.first[separator.unwrap_or(*body)]);
                    goes_on.extend(terms(items, &sets.follow[at]));
                    next_point_of[at] = Some(points.id(goes_on));
                    parts_of_lists.extend(prefix.iter().chain(separator.iter()).copied());
                }
                Item::Seq(_) | Item::Field { .. } => {}
            }
        }
        for at in &parts_of_lists {
            point_of[*at] = None;
        }

        // The contexts a terminal is read in: what is expected after each
        // occurrence, and at the start.
        let mut contexts = Interned::default();
        let start = contexts.id(terms(items, &sets.first[root]));
        let mut after: BTreeMap<usize, usize> = BTreeMap::new();
        let mut read_in: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        let occurrence = |at: usize| matches!(items[at], Item::Term { .. });
        for &begins in sets.first[root].iter().filter(|&&at| occurrence(at)) {
            read_in.entry(begins).or_default().insert(start);
        }
        for at in (0..items.len()).filter(|&at| occurrence(at)) {
            let context = contexts.id(terms(items, &sets.follow[at]));
            after.insert(at, context);
            for &next in sets.follow[at].iter().filter(|&&next| occurrence(next)) {
                read_in.entry(next).or_default().insert(context);
            }
        }

        // Check 3, and the bound on every scanner: each point's and each
        // context's scanner built.
        for set in points.sets.iter().chain(contexts.sets.iter()) {
            if !self.scanners.contains_key(set) {
                let scanner = self.scanner(set)?;
                self.scanners.insert(set.clone(), scanner);
            }
        }
        let scanner_of = |context: usize| -> &Scanner { &self.scanners[&contexts.sets[context]] };
        self.spelled(&contexts.sets)?;
        self.converted(&contexts.sets)?;

        // Check 5: the language each occurrence prints where it is read, and
        // the search of what follows it.
        let bound = scanner_bound();
        let mut langs: BTreeMap<(u32, usize), Lang> = BTreeMap::new();
        for (&at, read) in &read_in {
            let term = term_of(items, at);
            for &context in read {
                if langs.contains_key(&(term, context)) {
                    continue;
                }
                let printed = self
                    .printed_language(term, scanner_of(context), bound)
                    .map_err(|past| self.too_large_terminal(term, past))?;
                langs.insert((term, context), Lang::of(printed));
            }
        }
        let follows = Follows {
            items,
            follow: &sets.follow,
            after: &after,
            langs: &langs,
        };
        for (&at, read) in &read_in {
            for &context in read {
                if let Some(merge) = follows.merge(scanner_of(context), context, at) {
                    let term = term_of(items, at);
                    let found = &self.terminals[term as usize];
                    let (lexeme, rest) = merge.text.split_at(merge.lexeme);
                    return Err(self.refuse(
                        Check::TokensMerge,
                        found.element,
                        &found.name,
                        format!(
                            "is printed as {} and may be followed by {}, and where {} may come \
                             next the text {} is read as {}: the printed text would not read \
                             back as what was printed (D2, check 5)",
                            shown(lexeme),
                            shown(rest),
                            self.shown_expected(&contexts.sets[context]),
                            shown(&merge.text),
                            self.shown_terminal(merge.read_as)
                        ),
                        found.line,
                    ));
                }
            }
        }

        // D4: where a value of a token's place prints as no text the token
        // reads where it is printed.
        let mut refusals = tree.refusals.clone();
        for (&at, read) in &read_in {
            let Item::Term {
                term,
                site: Some(site),
            } = items[at]
            else {
                continue;
            };
            let place = &tree.sites[site as usize];
            let SiteAction::Token { value, lower, ty } = &place.action else {
                continue;
            };
            let mut domain: Option<Dfa> = None;
            for &context in read {
                let reads = scanner_of(context).reads(term);
                domain = Some(match domain {
                    None => reads,
                    Some(domain) => domain
                        .intersection(&reads, bound)
                        .map_err(|past| self.too_large_terminal(term, past))?,
                });
            }
            let Some(mut domain) = domain else {
                continue;
            };
            let name = &self.terminals[term as usize].name;
            let unprinted = match ty {
                TypeOf::Text { max } => {
                    if *lower {
                        domain = domain
                            .intersection(&no_capitals(), bound)
                            .map_err(|past| self.too_large_terminal(term, past))?;
                    }
                    utf8_text()
                        .difference(&domain, bound)
                        .map_err(|past| self.too_large_terminal(term, past))?
                        .witness()
                        .filter(|text| text.len() <= max.max as usize)
                }
                TypeOf::Scalar(scalar) => match scalar.int_value_range() {
                    Some((low, high)) => numerals_of_range(low, high, radix(*value), bound)
                        .and_then(|numerals| numerals.difference(&domain, bound))
                        .map_err(|past| self.too_large_terminal(term, past))?
                        .witness(),
                    None => None,
                },
                _ => None,
            };
            if let Some(text) = unprinted {
                refusals.push(Refusal {
                    kind: RefusalKind::NotInLanguage,
                    element: element_of(&place.path),
                    reason: format!(
                        "a value {} prints as no text the token `{name}` reads where it is \
                         printed",
                        shown(&text)
                    ),
                });
            }
        }

        // The plan: one node for each item but a list's prefix and separator,
        // which the list's node takes itself.
        let mut number: Vec<u32> = vec![u32::MAX; items.len()];
        let mut kept = 0u32;
        for (at, slot) in number.iter_mut().enumerate() {
            if !parts_of_lists.contains(&at) {
                *slot = kept;
                kept += 1;
            }
        }
        let point = |at: usize| point_of[at].expect("every node that reads has a point") as u32;
        let nodes: Vec<PlanNode> = items
            .iter()
            .enumerate()
            .filter(|(at, _)| !parts_of_lists.contains(at))
            .map(|(at, item)| match item {
                Item::Seq(parts) => PlanNode::Seq(parts.iter().map(|&part| number[part]).collect()),
                Item::Term { term, site: None } => PlanNode::Literal {
                    point: point(at),
                    terminal: *term,
                },
                Item::Term {
                    term,
                    site: Some(site),
                } => PlanNode::Token {
                    point: point(at),
                    terminal: *term,
                    site: *site,
                },
                Item::Field { member, body } => PlanNode::Field {
                    member: member.clone(),
                    body: number[*body],
                },
                Item::Optional { site, body, .. } => PlanNode::Optional {
                    point: point(at),
                    starts: terms(items, &sets.first[*body]).into_iter().collect(),
                    site: *site,
                    body: number[*body],
                },
                Item::List {
                    prefix,
                    separator,
                    site,
                    body,
                    min,
                    max,
                    ..
                } => PlanNode::List(PlanList {
                    first: point(at),
                    next: next_point_of[at].expect("every list has a point after its elements")
                        as u32,
                    starts: terms(items, &sets.first[*body]).into_iter().collect(),
                    prefix: prefix.map(|prefix| term_of(items, prefix)),
                    separator: separator.map(|separator| term_of(items, separator)),
                    site: *site,
                    body: number[*body],
                    min: *min,
                    max: *max,
                }),
                Item::Choice { alternatives, .. } => PlanNode::Choice {
                    point: point(at),
                    alternatives: alternatives
                        .iter()
                        .map(|alternative| PlanAlternative {
                            starts: self
                                .predicted(items, &sets, at, alternative.body)
                                .into_iter()
                                .collect(),
                            site: alternative.site,
                            body: number[alternative.body],
                        })
                        .collect(),
                },
                Item::End => PlanNode::End { point: point(at) },
            })
            .collect();
        let mut depth = vec![0usize; items.len()];
        for (at, item) in items.iter().enumerate() {
            depth[at] = match item {
                Item::Seq(parts) => parts.iter().map(|&part| depth[part]).max().unwrap_or(0),
                Item::Field { body, .. } | Item::List { body, .. } => depth[*body] + 1,
                Item::Optional { body, .. } => depth[*body],
                Item::Choice { alternatives, .. } => alternatives
                    .iter()
                    .map(|alternative| depth[alternative.body])
                    .max()
                    .unwrap_or(0),
                Item::Term { .. } | Item::End => 0,
            };
        }
        let mut printed_points = Vec::with_capacity(points.sets.len());
        let mut tabulated_states = 0;
        let mut tabulated = 0;
        for set in &points.sets {
            let end = set.contains(&END);
            if set.iter().all(|&terminal| terminal == END) {
                printed_points.push(PlanPoint {
                    table: None,
                    ends: Vec::new(),
                    tabulation: None,
                    end,
                });
                continue;
            }
            let scanner = &self.scanners[set];
            let dfa = scanner.accepting(|label| label != END);
            let (printed, numbers) = dfa.print_numbered();
            let mut ends = vec![END; printed.accepting().len()];
            for (state, number) in numbers.iter().enumerate() {
                if let Some(number) = number {
                    ends[*number as usize] = scanner.labels[state];
                }
            }
            let tabulation = match dfa.lookahead() {
                Lookahead::Unbounded { .. } => {
                    let at = (tabulated_states, tabulated);
                    tabulated_states += printed.accepting().len();
                    tabulated += 1;
                    Some(at)
                }
                Lookahead::Bounded { .. } => None,
            };
            printed_points.push(PlanPoint {
                table: Some(printed),
                ends,
                tabulation,
                end,
            });
        }
        Ok(TextPlan {
            nodes,
            points: printed_points,
            root: number[root],
            depth: depth[root],
            sites: tree.sites.clone(),
            refusals,
            literals: self
                .terminals
                .iter()
                .enumerate()
                .filter(|(_, terminal)| terminal.token.is_none())
                .map(|(number, terminal)| {
                    (
                        number as u32,
                        String::from_utf8_lossy(&terminal.text).into_owned(),
                    )
                })
                .collect(),
            tabulated_states,
            tabulated,
        })
    }

    fn too_large_terminal(&self, terminal: u32, past: PastBound) -> ForgeError {
        let found = &self.terminals[terminal as usize];
        self.too_large(found.element, &found.name, past, found.line)
    }

    /// The terminals an alternative of the choice `choice` is taken on: those it
    /// begins with, and what follows the choice where it reads the empty text.
    fn predicted(&self, items: &[Item], sets: &Sets, choice: usize, body: usize) -> BTreeSet<u32> {
        let mut predicted = terms(items, &sets.first[body]);
        if sets.nullable[body] {
            predicted.extend(terms(items, &sets.follow[choice]));
        }
        predicted
    }

    /// Check 2 (Aho et al. §4.4.3): every option, list and choice decided by
    /// the next terminal.
    fn decided(&self, items: &[Item], sets: &Sets) -> Result<(), ForgeError> {
        let conflict = |place: &Place, detail: String| {
            self.refuse(
                Check::NotLl1,
                place.element,
                &place.name,
                detail,
                place.line,
            )
        };
        for (at, item) in items.iter().enumerate() {
            let after = terms(items, &sets.follow[at]);
            match item {
                Item::Optional {
                    body, at: place, ..
                } => {
                    if sets.nullable[*body] {
                        return Err(conflict(
                            place,
                            "reads its value from the empty text too, so the next terminal \
                             cannot tell it present from absent"
                                .to_string(),
                        ));
                    }
                    let begins = terms(items, &sets.first[*body]);
                    if let Some(&both) = begins.intersection(&after).next() {
                        return Err(conflict(
                            place,
                            format!(
                                "can begin with {}, which can also come after it, so the next \
                                 terminal cannot tell it present from absent",
                                self.shown_terminal(both)
                            ),
                        ));
                    }
                }
                Item::List {
                    prefix,
                    separator,
                    body,
                    at: place,
                    ..
                } => {
                    if sets.nullable[*body] {
                        return Err(conflict(
                            place,
                            "reads an element from the empty text, so a list of it has no end"
                                .to_string(),
                        ));
                    }
                    let opens = terms(items, &sets.first[prefix.unwrap_or(*body)]);
                    if let Some(&both) = opens.intersection(&after).next() {
                        return Err(conflict(
                            place,
                            format!(
                                "begins with {}, which can also come after it, so the next \
                                 terminal cannot tell an empty list from one that begins",
                                self.shown_terminal(both)
                            ),
                        ));
                    }
                    let goes_on = terms(items, &sets.first[separator.unwrap_or(*body)]);
                    if let Some(&both) = goes_on.intersection(&after).next() {
                        return Err(conflict(
                            place,
                            format!(
                                "goes on after an element with {}, which can also come after \
                                 the list, so the next terminal cannot tell where it ends",
                                self.shown_terminal(both)
                            ),
                        ));
                    }
                }
                Item::Choice {
                    alternatives,
                    at: place,
                } => {
                    let predicted: Vec<BTreeSet<u32>> = alternatives
                        .iter()
                        .map(|alternative| self.predicted(items, sets, at, alternative.body))
                        .collect();
                    for (one, first) in predicted.iter().enumerate() {
                        for (other, second) in predicted.iter().enumerate().skip(one + 1) {
                            if let Some(&both) = first.intersection(second).next() {
                                return Err(conflict(
                                    place,
                                    format!(
                                        "has the alternatives `{}` and `{}`, which can both \
                                         begin with {}, so the next terminal cannot choose \
                                         between them",
                                        alternatives[one].name,
                                        alternatives[other].name,
                                        self.shown_terminal(both)
                                    ),
                                ));
                            }
                        }
                    }
                }
                Item::Seq(_) | Item::Term { .. } | Item::Field { .. } | Item::End => {}
            }
        }
        Ok(())
    }

    /// The scanner of the terminals `expected` at a point (check 3): the
    /// product of their automata, reached from the start, each state reading
    /// the terminal that accepts there, or the one declared to win over every
    /// other that does. Two that accept one text with neither winning are
    /// refused with the shortest such text.
    fn scanner(&self, expected: &BTreeSet<u32>) -> Result<Scanner, ForgeError> {
        let members: Vec<&Terminal> = expected
            .iter()
            .filter(|&&terminal| terminal != END)
            .map(|&terminal| &self.terminals[terminal as usize])
            .collect();
        let ids: Vec<u32> = expected.iter().copied().filter(|&t| t != END).collect();
        let bound = scanner_bound();
        let start: Vec<u32> = members.iter().map(|member| member.dfa.start()).collect();
        let mut index: BTreeMap<Vec<u32>, u32> = BTreeMap::new();
        index.insert(start.clone(), 0);
        let mut keys: Vec<Vec<u32>> = vec![start];
        let mut parents: Vec<Option<(u32, u8)>> = vec![None];
        let mut next: Vec<u32> = Vec::new();
        let mut at = 0;
        while let Some(key) = keys.get(at).cloned() {
            for byte in 0..=u8::MAX {
                let to: Vec<u32> = key
                    .iter()
                    .zip(&members)
                    .map(|(&state, member)| member.dfa.step(state, byte))
                    .collect();
                let id = match index.get(&to) {
                    Some(&id) => id,
                    None => {
                        if keys.len() >= bound {
                            return Err(self.refuse(
                                Check::ScannerTooLarge,
                                "point",
                                &self.shown_expected(expected),
                                format!(
                                    "is a point whose scanner reaches more than {bound} states, \
                                     past the bound grammar_scanner_states={bound}: raise it \
                                     with --limit grammar_scanner_states=N"
                                ),
                                None,
                            ));
                        }
                        let id = keys.len() as u32;
                        index.insert(to.clone(), id);
                        keys.push(to);
                        parents.push(Some((at as u32, byte)));
                        id
                    }
                };
                next.push(id);
            }
            at += 1;
        }
        let mut labels = Vec::with_capacity(keys.len());
        for (state, key) in keys.iter().enumerate() {
            let reads: Vec<u32> = key
                .iter()
                .zip(&members)
                .zip(&ids)
                .filter(|&((&own, member), _)| member.dfa.accepts(own))
                .map(|(_, &terminal)| terminal)
                .collect();
            let wins = |winner: u32| {
                reads.iter().all(|&other| {
                    other == winner || self.terminals[winner as usize].over.contains(&other)
                })
            };
            let label = match reads.as_slice() {
                [] => END,
                [one] => *one,
                _ => match reads.iter().copied().find(|&winner| wins(winner)) {
                    Some(winner) => winner,
                    None => {
                        let neither = |a: u32, b: u32| {
                            !self.terminals[a as usize].over.contains(&b)
                                && !self.terminals[b as usize].over.contains(&a)
                        };
                        let (one, other) = reads
                            .iter()
                            .enumerate()
                            .flat_map(|(i, &a)| reads[i + 1..].iter().map(move |&b| (a, b)))
                            .find(|&(a, b)| neither(a, b))
                            .unwrap_or((reads[0], reads[1]));
                        let mut text = Vec::new();
                        let mut back = state as u32;
                        while let Some((from, byte)) = parents[back as usize] {
                            text.push(byte);
                            back = from;
                        }
                        text.reverse();
                        let found = &self.terminals[one as usize];
                        return Err(self.refuse(
                            Check::TerminalsOverlap,
                            found.element,
                            &found.name,
                            format!(
                                "and {} both read {} where {} may come next, and neither is \
                                 declared to win over the other: a text read two ways is no one \
                                 value (D2, check 3)",
                                self.shown_terminal(other),
                                shown(&text),
                                self.shown_expected(expected)
                            ),
                            found.line,
                        ));
                    }
                },
            };
            labels.push(label);
        }
        let accepting: Vec<bool> = labels.iter().map(|&label| label != END).collect();
        let live = live(&next, &accepting);
        Ok(Scanner { next, labels, live })
    }

    /// Check 5's spelling: each literal expected in a context is read there
    /// as itself, since the printer writes it as written.
    fn spelled(&self, contexts: &[BTreeSet<u32>]) -> Result<(), ForgeError> {
        for expected in contexts {
            let scanner = &self.scanners[expected];
            for &terminal in expected.iter().filter(|&&terminal| terminal != END) {
                let found = &self.terminals[terminal as usize];
                if found.token.is_some() {
                    continue;
                }
                let read_as = scanner.labels[scanner.run(&found.text) as usize];
                if read_as != terminal {
                    return Err(self.refuse(
                        Check::CanonicalSpellingNotRead,
                        found.element,
                        &found.name,
                        format!(
                            "is printed as written, and where {} may come next its text is read \
                             as {}",
                            self.shown_expected(expected),
                            self.shown_terminal(read_as)
                        ),
                        found.line,
                    ));
                }
            }
        }
        Ok(())
    }

    /// Check 6: in each context, every lexeme a token reads converts to a
    /// value that prints as a text the token reads back there. The image of
    /// what it reads under its conversion is compared with what it reads; a
    /// text of the difference is the printed witness, and a text it is printed
    /// from the read one.
    fn converted(&self, contexts: &[BTreeSet<u32>]) -> Result<(), ForgeError> {
        let bound = scanner_bound();
        for expected in contexts {
            let scanner = &self.scanners[expected];
            for &terminal in expected.iter().filter(|&&terminal| terminal != END) {
                let found = &self.terminals[terminal as usize];
                let Some(token) = found.token else {
                    continue;
                };
                let declared = &self.grammar.tokens[token];
                let Some(conversion) = Conversion::of(declared.value, declared.lower) else {
                    continue;
                };
                let reads = scanner.reads(terminal);
                let unread = reads
                    .image(&conversion.transducer(), bound)
                    .and_then(|image| image.difference(&reads, bound))
                    .map_err(|past| self.too_large_terminal(terminal, past))?;
                let Some(printed) = unread.witness() else {
                    continue;
                };
                let read = conversion.preimage(&reads, &printed).unwrap_or_default();
                let read_as = scanner.labels[scanner.run(&printed) as usize];
                return Err(self.refuse(
                    Check::ReadValueNotPrintable,
                    found.element,
                    &found.name,
                    format!(
                        "reads {} where {} may come next, whose value prints as {}, which is \
                         read there as {}: what is read would not print back (D2, check 6)",
                        shown(&read),
                        self.shown_expected(expected),
                        shown(&printed),
                        if read_as == END {
                            "no terminal".to_string()
                        } else {
                            self.shown_terminal(read_as)
                        }
                    ),
                    found.line,
                ));
            }
        }
        Ok(())
    }

    /// The lexemes the printer writes for `terminal` where `scanner` reads it:
    /// a literal's text as written, a token's canonical spellings (D3) that it
    /// reads there.
    fn printed_language(
        &self,
        terminal: u32,
        scanner: &Scanner,
        bound: usize,
    ) -> Result<Dfa, PastBound> {
        let reads = scanner.reads(terminal);
        let found = &self.terminals[terminal as usize];
        let printed = match found.token {
            None => literal_dfa(&found.text, false),
            Some(token) => {
                let declared = &self.grammar.tokens[token];
                match declared.value {
                    GrammarTokenValue::Text if !declared.lower => return Ok(reads),
                    GrammarTokenValue::Text => no_capitals(),
                    integer => numerals_printed(integer),
                }
            }
        };
        reads.intersection(&printed, bound)
    }
}
