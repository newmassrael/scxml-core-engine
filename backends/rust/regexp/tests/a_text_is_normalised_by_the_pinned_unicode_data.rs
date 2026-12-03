// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The normal forms of a text meet the conformance data of the pinned Unicode version, and grow a
//! text by no more than their bounds (docs/adr/0149, D5; docs/adr/0188, D7).
//!
//! The data is `unicode/NormalizationTest.txt` of the version the pin names. Each line of it holds
//! five columns, c1 to c5 (a source, its NFC, NFD, NFKC and NFKD), and the invariants of its header
//! are the conformance of an implementation: for NFC, c2 is NFC(c1), NFC(c2) and NFC(c3), and c4 is
//! NFC(c4) and NFC(c5); for NFKC, c4 is NFKC of every column; every code point assigned in the
//! version and not listed in part 1 is its own normal form.
//!
//! A bound of growth is a bound on a whole text, which no table of lines can show. It is shown from
//! the two facts it rests on: the decomposition of a text is the decompositions of its code points
//! put in canonical order, so the decomposition of no text grows past the most one code point
//! grows; and canonical composition replaces two code points by one never longer in UTF-8 than the
//! two. Both are checked over every scalar value of the data.
//!
//! A text is stabilised when none of its code points is unassigned (docs/adr/0188, D2); the test of
//! one is held to the code points it names and to the law that the NFKC of a stabilised text is
//! stabilised. The laws the model reads of the normal forms (docs/adr/0188, D3) are held on every
//! column of the data.

use std::collections::BTreeSet;

use icu_normalizer::properties::{CanonicalDecompositionBorrowed, Decomposed};
use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_properties::props::{GeneralCategory, NoncharacterCodePoint};
use icu_properties::{CodePointMapData, CodePointSetData};
use sce_rust_regexp::{
    is_nfc, is_nfkc, is_stabilized, nfc, nfkc, NFC_GROWTH, NFKC_GROWTH, UNICODE_VERSION,
};

const DATA: &str = include_str!("../../../../unicode/NormalizationTest.txt");

/// One line of the data: its part, its five columns and its line number in the file.
struct Line {
    part: u8,
    columns: [String; 5],
    number: usize,
}

/// The text a column states as code points in hexadecimal, separated by spaces.
fn text(column: &str, number: usize) -> String {
    column
        .split(' ')
        .map(|hex| {
            u32::from_str_radix(hex, 16)
                .ok()
                .and_then(char::from_u32)
                .unwrap_or_else(|| {
                    panic!("line {number}: {hex:?} is a scalar value in hexadecimal")
                })
        })
        .collect()
}

/// Every data line of the file, in its order.
fn lines() -> Vec<Line> {
    let mut part = None;
    let mut lines = Vec::new();
    for (index, line) in DATA.lines().enumerate() {
        let number = index + 1;
        let data = line.split('#').next().unwrap_or_default().trim();
        if data.is_empty() {
            continue;
        }
        if let Some(name) = data.strip_prefix("@Part") {
            part = Some(
                name.parse::<u8>()
                    .unwrap_or_else(|_| panic!("line {number}: {data:?} names a part")),
            );
            continue;
        }
        let fields: Vec<&str> = data.split(';').collect();
        assert!(
            fields.len() == 6 && fields[5].is_empty(),
            "line {number}: five columns, each ended by a semicolon: {data:?}"
        );
        lines.push(Line {
            part: part.unwrap_or_else(|| panic!("line {number}: a data line follows a part")),
            columns: std::array::from_fn(|column| text(fields[column], number)),
            number,
        });
    }
    lines
}

/// The code points part 1 lists, one on each of its lines: every code point whose normal forms
/// are not all itself.
fn listed(lines: &[Line]) -> BTreeSet<char> {
    lines
        .iter()
        .filter(|line| line.part == 1)
        .map(|line| {
            let mut chars = line.columns[0].chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => c,
                _ => panic!(
                    "line {}: a line of part 1 lists one code point",
                    line.number
                ),
            }
        })
        .collect()
}

/// Every scalar value the data assigns: of a General_Category other than `Cn`.
fn assigned() -> impl Iterator<Item = char> {
    let category = CodePointMapData::<GeneralCategory>::new();
    (0..=u32::from(char::MAX))
        .filter_map(char::from_u32)
        .filter(move |&c| category.get(c) != GeneralCategory::Unassigned)
}

fn nfc_of(text: &str) -> String {
    let mut out = String::new();
    nfc(text, &mut out).expect("a String takes every write");
    out
}

fn nfkc_of(text: &str) -> String {
    let mut out = String::new();
    nfkc(text, &mut out).expect("a String takes every write");
    out
}

/// The most a normaliser's decomposition multiplies the UTF-8 length of one code point, rounded
/// up, over every scalar value.
fn largest_growth(decomposition: DecomposingNormalizerBorrowed<'static>) -> usize {
    (0..=u32::from(char::MAX))
        .filter_map(char::from_u32)
        .map(|c| {
            let mut out = String::new();
            decomposition
                .normalize_to(c.encode_utf8(&mut [0; 4]), &mut out)
                .expect("a String takes every write");
            out.len().div_ceil(c.len_utf8())
        })
        .max()
        .expect("there are scalar values")
}

#[test]
fn the_conformance_data_is_of_the_runtimes_unicode_version() {
    assert_eq!(
        DATA.lines().next(),
        Some(format!("# NormalizationTest-{UNICODE_VERSION}.txt").as_str()),
        "unicode/NormalizationTest.txt is the data of the version sce-rust-regexp reads"
    );
}

#[test]
fn the_nfc_conformance_data_of_the_pinned_unicode_passes() {
    let lines = lines();
    // The parts of Unicode 17.0.0's file, at least: a reader that skipped lines would pass on
    // fewer.
    for (part, floor) in [
        (0, 40),
        (1, 17_000),
        (2, 1_900),
        (3, 190),
        (4, 700),
        (5, 30),
    ] {
        let count = lines.iter().filter(|line| line.part == part).count();
        assert!(
            count >= floor,
            "part {part} has {count} lines, at least {floor} expected"
        );
    }
    for line in &lines {
        let [c1, c2, c3, c4, c5] = &line.columns;
        for (column, source) in [(1, c1), (2, c2), (3, c3)] {
            assert_eq!(
                &nfc_of(source),
                c2,
                "line {}: NFC(c{column}) is c2",
                line.number
            );
        }
        for (column, source) in [(4, c4), (5, c5)] {
            assert_eq!(
                &nfc_of(source),
                c4,
                "line {}: NFC(c{column}) is c4",
                line.number
            );
        }
        for (column, source) in line.columns.iter().enumerate() {
            assert_eq!(
                is_nfc(source),
                nfc_of(source) == *source,
                "line {}: is_nfc(c{}) is whether NFC leaves it as it is",
                line.number,
                column + 1
            );
        }
    }

    let listed = listed(&lines);
    let mut unlisted = 0usize;
    for c in assigned().filter(|c| !listed.contains(c)) {
        let own = c.to_string();
        assert_eq!(
            nfc_of(&own),
            own,
            "U+{:04X} is not in part 1, so NFC leaves it",
            u32::from(c)
        );
        assert!(
            is_nfc(&own),
            "U+{:04X} is not in part 1, so it is in NFC",
            u32::from(c)
        );
        unlisted += 1;
    }
    assert!(
        unlisted > 200_000,
        "{unlisted} assigned code points outside part 1: the data assigns more"
    );
}

#[test]
fn nfc_grows_a_text_at_most_three_times() {
    // The decomposition of a text is its code points' decompositions in canonical order, so no
    // text's NFD grows past the most one code point's does.
    assert_eq!(
        largest_growth(DecomposingNormalizerBorrowed::new_nfd()),
        NFC_GROWTH,
        "the most one code point grows under NFD is NFC_GROWTH"
    );
    // Canonical composition joins a pair of code points into the one that decomposes to it, never
    // longer in UTF-8 than the pair, so NFC never grows a text past its NFD.
    let canonical = CanonicalDecompositionBorrowed::new();
    for c in (0..=u32::from(char::MAX)).filter_map(char::from_u32) {
        if let Decomposed::Expansion(first, second) = canonical.decompose(c) {
            assert!(
                c.len_utf8() <= first.len_utf8() + second.len_utf8(),
                "U+{:04X} is longer than the pair it composes from",
                u32::from(c)
            );
        }
    }
    // The bound is reached: U+1D160, four bytes, is three code points of four in NFC, which a
    // composition exclusion keeps apart.
    assert_eq!(nfc_of("\u{1D160}"), "\u{1D158}\u{1D165}\u{1D16E}");
    assert_eq!(nfc_of("\u{1D160}").len(), NFC_GROWTH * "\u{1D160}".len());
    for line in lines() {
        for (column, source) in line.columns.iter().enumerate() {
            assert!(
                nfc_of(source).len() <= NFC_GROWTH * source.len(),
                "line {}: NFC(c{}) grows past NFC_GROWTH",
                line.number,
                column + 1
            );
        }
    }
}

#[test]
fn the_nfkc_conformance_data_of_the_pinned_unicode_passes() {
    let lines = lines();
    assert!(lines.len() >= 20_000, "{} data lines", lines.len());
    for line in &lines {
        let c4 = &line.columns[3];
        for (column, source) in line.columns.iter().enumerate() {
            assert_eq!(
                &nfkc_of(source),
                c4,
                "line {}: NFKC(c{}) is c4",
                line.number,
                column + 1
            );
            assert_eq!(
                is_nfkc(source),
                nfkc_of(source) == *source,
                "line {}: is_nfkc(c{}) is whether NFKC leaves it as it is",
                line.number,
                column + 1
            );
        }
    }

    let listed = listed(&lines);
    for c in assigned().filter(|c| !listed.contains(c)) {
        let own = c.to_string();
        assert_eq!(
            nfkc_of(&own),
            own,
            "U+{:04X} is not in part 1, so NFKC leaves it",
            u32::from(c)
        );
        assert!(
            is_nfkc(&own),
            "U+{:04X} is not in part 1, so it is in NFKC",
            u32::from(c)
        );
    }
}

#[test]
fn nfkc_grows_a_text_at_most_its_pinned_factor() {
    // The compatibility decomposition of a text is its code points' in canonical order, and the
    // canonical composition that follows never lengthens it (held in
    // nfc_grows_a_text_at_most_three_times), so no text's NFKC grows past the most one code point
    // grows under NFKD.
    assert_eq!(
        largest_growth(DecomposingNormalizerBorrowed::new_nfkd()),
        NFKC_GROWTH,
        "the most one code point grows under NFKD is NFKC_GROWTH"
    );
    // The bound is reached: U+FDFA, three bytes, is eighteen code points of 33 bytes in NFKC.
    assert_eq!(nfkc_of("\u{FDFA}").chars().count(), 18);
    assert_eq!(nfkc_of("\u{FDFA}").len(), NFKC_GROWTH * "\u{FDFA}".len());
    for line in lines() {
        for (column, source) in line.columns.iter().enumerate() {
            assert!(
                nfkc_of(source).len() <= NFKC_GROWTH * source.len(),
                "line {}: NFKC(c{}) grows past NFKC_GROWTH",
                line.number,
                column + 1
            );
        }
    }
}

#[test]
fn a_text_with_a_reserved_code_point_is_not_stabilized() {
    // U+0378 is unassigned in the Greek block; a later version may assign it a decomposition.
    assert!(!is_stabilized("\u{378}"));
    assert!(!is_stabilized("a\u{378}"));
    assert!(!is_stabilized("\u{378}a"));
    // A noncharacter is Cn too, and designated permanently: it never gains a decomposition.
    assert!(is_stabilized("\u{FDD0}"));
    assert!(is_stabilized("\u{10FFFF}"));
    // Assigned code points of every kind: letters, a compatibility character, private use.
    assert!(is_stabilized(""));
    assert!(is_stabilized("pass word 7"));
    assert!(is_stabilized("\u{FF50}\u{FB01}\u{2126}\u{FDFA}\u{E000}"));

    // The noncharacters are U+FDD0 to U+FDEF and the last two code points of every plane, 66 in
    // all (the Unicode Standard, section 23.7), and the data says so.
    let noncharacter = CodePointSetData::new::<NoncharacterCodePoint>();
    let by_rule = |c: u32| (0xFDD0..=0xFDEF).contains(&c) || c & 0xFFFE == 0xFFFE;
    let mut count = 0;
    for c in (0..=u32::from(char::MAX)).filter_map(char::from_u32) {
        let code = u32::from(c);
        assert_eq!(
            noncharacter.contains(c),
            by_rule(code),
            "U+{code:04X} is a noncharacter exactly when the rule says so"
        );
        if by_rule(code) {
            count += 1;
            assert!(is_stabilized(c.encode_utf8(&mut [0; 4])));
        }
    }
    assert_eq!(count, 66);

    // Every code point part 1 lists is assigned, so stabilised, and so is its NFKC.
    for line in lines() {
        for (column, source) in line.columns.iter().enumerate() {
            assert!(
                is_stabilized(source) && is_stabilized(&nfkc_of(source)),
                "line {}: c{} and its NFKC are stabilised",
                line.number,
                column + 1
            );
        }
    }
}

#[test]
fn the_laws_the_model_reads_hold_on_every_line() {
    for line in lines() {
        for (column, source) in line.columns.iter().enumerate() {
            let k = nfkc_of(source);
            let at = format!("line {}, c{}", line.number, column + 1);
            assert_eq!(nfkc_of(&k), k, "{at}: NFKC is idempotent");
            assert_eq!(nfc_of(&k), k, "{at}: the NFC of an NFKC is itself");
            assert_eq!(nfkc_of(&nfc_of(source)), k, "{at}: NFKC after NFC is NFKC");
            assert!(
                is_nfkc(&k) && is_nfc(&k),
                "{at}: an NFKC is in NFKC and NFC"
            );
        }
    }
}
