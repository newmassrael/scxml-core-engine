// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Every gate written before a gate was a formula (docs/adr/0100 §1.3) means
//! what it did: a disjunction of clauses, each an atom negated or not.
//!
//! The old reading is written here again, from the grammar it had and not
//! from the parser, and held against the formula the parser reads for every
//! `sce:present-if` of the documents of the repository: the formula is the
//! same clauses in the same order (so every printer, which prints a gate's
//! clauses, prints what it printed), has the truth table of the old reading,
//! and judges two gates of one document the same exactly where the old
//! reading did (the co-gating of a gated list and its count, of a gated field
//! and its length).

use std::path::{Path, PathBuf};

use sce_build::forge::model::{PresentIfAtom, PresentIfPredicate};
use sce_build::forge::present_if;

/// One clause as the grammar before the formula read it: an atom, and whether
/// a leading `!` negates it.
type OldClause = (PresentIfAtom, bool);

/// The repository root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate sits in the repository")
        .to_path_buf()
}

/// Every `.scxml` document under `dir`, outside build output and hidden
/// directories (worktrees among them).
fn documents_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !name.starts_with('.') && name != "target" && name != "node_modules" {
                documents_under(&path, out);
            }
        } else if name.ends_with(".scxml") {
            out.push(path);
        }
    }
}

/// `text` without its XML comments, which quote gates as prose.
fn without_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("<!--") {
        out.push_str(&rest[..at]);
        rest = rest[at..]
            .find("-->")
            .map_or("", |end| &rest[at + end + 3..]);
    }
    out.push_str(rest);
    out
}

/// The value of every `sce:present-if` attribute of `text`, outside its
/// comments, its entities undone.
fn gates_of(text: &str) -> Vec<String> {
    let text = without_comments(text);
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("sce:present-if=") {
        rest = &rest[at + "sce:present-if=".len()..];
        let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            continue;
        };
        rest = &rest[1..];
        let Some(end) = rest.find(quote) else {
            break;
        };
        out.push(
            rest[..end]
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&apos;", "'")
                .replace("&amp;", "&"),
        );
        rest = &rest[end + 1..];
    }
    out
}

/// A number as a codec writes one: decimal, `0x` or `0b`.
fn number(text: &str) -> u64 {
    let text = text.trim();
    let parsed = if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16)
    } else if let Some(bin) = text.strip_prefix("0b").or_else(|| text.strip_prefix("0B")) {
        u64::from_str_radix(bin, 2)
    } else {
        text.parse()
    };
    parsed.unwrap_or_else(|e| panic!("'{text}' is a number of a gate: {e}"))
}

/// `raw` as the grammar before the formula read it: clauses joined by `||`,
/// each `carrier.flag`, `input` or `chain.has(value)`, with an optional
/// leading `!`.
fn old_reading(raw: &str) -> Vec<OldClause> {
    raw.split("||")
        .map(|clause| {
            let clause = clause.trim();
            let (negate, body) = match clause.strip_prefix('!') {
                Some(body) => (true, body.trim()),
                None => (false, clause),
            };
            let atom = if let Some((chain, value)) = body.split_once(".has(") {
                let value = value
                    .trim()
                    .strip_suffix(')')
                    .unwrap_or_else(|| panic!("'{raw}': a chain clause ends with ')'"))
                    .trim();
                PresentIfAtom::chain(chain.trim(), number(value), value)
            } else if let Some((carrier, flag)) = body.split_once('.') {
                PresentIfAtom::local(carrier.trim(), flag.trim())
            } else {
                PresentIfAtom::input(body)
            };
            (atom, negate)
        })
        .collect()
}

/// The formula the old reading states.
fn formula_of(clauses: &[OldClause]) -> PresentIfPredicate {
    let mut each: Vec<PresentIfPredicate> = clauses
        .iter()
        .map(|(atom, negate)| PresentIfPredicate::literal(atom.clone(), *negate))
        .collect();
    if each.len() == 1 {
        each.remove(0)
    } else {
        PresentIfPredicate::Or(each)
    }
}

/// Every gate of the repository, by the document that writes it.
fn gates_by_document() -> Vec<(PathBuf, Vec<String>)> {
    let mut paths = Vec::new();
    documents_under(&root(), &mut paths);
    paths.sort();
    paths
        .into_iter()
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            let gates = gates_of(&text);
            (!gates.is_empty()).then_some((path, gates))
        })
        .collect()
}

/// The formula of every gate is its old clauses, in their order, each negated
/// as it was, so a printer that prints a gate's clauses prints what it did;
/// and its truth table is the old reading's.
#[test]
fn every_gate_of_the_repository_is_the_clauses_it_was() {
    let documents = gates_by_document();
    let count: usize = documents.iter().map(|(_, gates)| gates.len()).sum();
    assert!(
        count >= 50,
        "the repository holds the gates this test reads; found {count}"
    );
    for (path, gates) in &documents {
        for raw in gates {
            let old = old_reading(raw);
            let formula = present_if::parse(raw)
                .unwrap_or_else(|why| panic!("{}: '{raw}' parses: {why}", path.display()));
            let clauses = formula.clauses().unwrap_or_else(|| {
                panic!(
                    "{}: '{raw}' is a disjunction of clauses, read as {formula:?}",
                    path.display()
                )
            });
            let new: Vec<OldClause> = clauses
                .iter()
                .map(|clause| (clause.atom.clone(), clause.negate))
                .collect();
            assert_eq!(new, old, "{}: '{raw}' reads its clauses", path.display());
            assert!(
                formula.same_meaning(&formula_of(&old)),
                "{}: '{raw}' has the truth table of its old reading",
                path.display()
            );
            assert_eq!(
                formula.to_string(),
                formula_of(&old).to_string(),
                "{}: '{raw}' is spelled as its old reading",
                path.display()
            );
        }
    }
}

/// Two gates of one document are the same gate for the co-gating rules exactly
/// where the old reading held them equal.
#[test]
fn the_co_gating_judgement_of_every_pair_of_gates_is_unchanged() {
    for (path, gates) in gates_by_document() {
        let read: Vec<(Vec<OldClause>, PresentIfPredicate)> = gates
            .iter()
            .map(|raw| {
                let formula = present_if::parse(raw)
                    .unwrap_or_else(|why| panic!("{}: '{raw}' parses: {why}", path.display()));
                (old_reading(raw), formula)
            })
            .collect();
        for (at, (old_a, a)) in read.iter().enumerate() {
            for (old_b, b) in &read[at + 1..] {
                assert_eq!(
                    a.same_meaning(b),
                    old_a == old_b,
                    "{}: '{a}' and '{b}' are judged the same gate as they were",
                    path.display()
                );
            }
        }
    }
}

/// The old reading of this file is the grammar it was: a negated clause, a
/// disjunction, a chain's membership in hex and an input each read as such,
/// so the two tests above compare the formula with that grammar and not with
/// a reading that agrees with anything.
#[test]
fn the_old_reading_is_the_grammar_before_the_formula() {
    assert_eq!(
        old_reading("!head.A || urgent || entries.has(0x12)"),
        vec![
            (PresentIfAtom::local("head", "A"), true),
            (PresentIfAtom::input("urgent"), false),
            (PresentIfAtom::chain("entries", 0x12, "0x12"), false),
        ]
    );
    assert_eq!(
        gates_of(
            r#"<!-- sce:present-if="parent.<flag>" --><f sce:present-if="a.X || b.Y"/>
               <g sce:present-if='!c'/>"#
        ),
        vec!["a.X || b.Y".to_string(), "!c".to_string()]
    );
}
