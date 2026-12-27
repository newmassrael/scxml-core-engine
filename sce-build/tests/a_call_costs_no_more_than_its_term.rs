// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The term of a call's cost bounds the ticks a run of it spends
//! (docs/adr/0169, D2 item 5). The Rust backend, asked to count
//! (`ForgeCompileOptions::count_ticks`), adds before each statement the ticks
//! it spends of its own to the runtime's count (`sce_forge_runtime::ticks`),
//! each length of a parameter read at the argument the call was handed. A
//! program calls each algorithm at several lengths, takes the count after each
//! call, and each count is held to the term at those lengths:
//!
//! * `xor_all`, one walk, and `xor_framed`, a call of it at its frame, spend
//!   exactly their terms: every statement of theirs runs as often as the term
//!   counts it;
//! * `tally`, whose round takes one of two branches, spends its term where
//!   every round takes the larger and less where every round takes the
//!   smaller;
//! * `triangle`, a loop whose counter starts one past the counter of the loop
//!   around it, spends exactly its term, whose inner passes are the count of
//!   pairs of its length.
//!
//! A rule of the term that counts less than a run spends (a walk not
//! multiplied by its length, a branch read as its smaller arm, a loop's passes
//! dropped, a callee read at its own bound) turns a count past its term.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::cost_term::{document_cost, AlgorithmCost, ImportCost};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::term::Atom;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The fixture `name`, under `sce-build/tests/fixtures/cost_budget`.
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/cost_budget")
        .join(format!("{name}.scxml"))
}

/// What a call of the fixture `name` costs, its imports read beside it.
fn cost(name: &str) -> AlgorithmCost {
    let path = fixture(name);
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    let parsed = parse_forge_with_imports(
        &text,
        DocumentLabel {
            identifier: name,
            diagnostic_label: name,
        },
    )
    .unwrap_or_else(|e| panic!("{name} parses: {}", e.error))
    .expect("an algorithm");
    match document_cost(
        &parsed.document,
        &parsed.imports,
        path.parent().expect("a directory"),
    ) {
        Some(ImportCost::Algorithm(cost)) => cost,
        other => panic!("{name} has a cost: {other:?}"),
    }
}

/// The value of `cost`'s term where each parameter is `lengths` long.
fn at(cost: &AlgorithmCost, lengths: &[(&str, u64)]) -> u128 {
    cost.term
        .value(&|atom: &Atom| match atom {
            Atom::Size { of, .. } => lengths
                .iter()
                .find(|(name, _)| name == of)
                .map(|(_, length)| u128::from(*length)),
            Atom::Limit { value, .. } => Some(u128::from(*value)),
            Atom::BuildLimit { .. } => None,
        })
        .unwrap_or_else(|| panic!("`{}` reads a length no run gives", cost.term))
}

fn counting() -> ForgeCompileOptions {
    ForgeCompileOptions {
        count_ticks: true,
        ..ForgeCompileOptions::default()
    }
}

/// The Rust unit of the fixture `name`, generated with `options`.
fn unit(name: &str, options: &ForgeCompileOptions) -> String {
    let output = sce_build::compile_forge_file(&fixture(name), Language::Rust, &[], options)
        .unwrap_or_else(|e| panic!("{name} does not generate on Rust: {}", e.error));
    output
        .files
        .into_iter()
        .find(|(file, _)| file.strip_suffix(".rs") == Some(name))
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{name}: no Rust unit named for it"))
}

/// A body counts its ticks only where the build asks: the unit of a build
/// that does not is the one it always was.
#[test]
fn a_body_counts_its_ticks_only_where_the_build_asks() {
    let counted = unit("xor_all", &counting());
    assert!(
        counted.contains("::sce_forge_runtime::ticks::add(2);"),
        "the local's two ticks are counted:\n{counted}"
    );
    assert!(
        counted.contains("::sce_forge_runtime::ticks::add(2 + data.len() as u64);"),
        "the walk counts its fetch and a tick a round, at the argument's length:\n{counted}"
    );
    let plain = unit("xor_all", &ForgeCompileOptions::default());
    assert!(!plain.contains("ticks::add"), "{plain}");
}

/// Only the Rust backend counts: another asked to is refused, never left to
/// write a unit that counts nothing.
#[test]
fn another_backend_asked_to_count_is_refused() {
    for &language in Language::ALL
        .iter()
        .filter(|&&language| language != Language::Rust)
    {
        let options = ForgeCompileOptions {
            go_module_prefix: Some("example.com/probe".to_string()),
            ..counting()
        };
        match sce_build::compile_forge_file(&fixture("xor_all"), language, &[], &options) {
            Ok(_) => panic!("{} counted ticks", language.canonical_name()),
            Err(refusal) => assert!(
                refusal
                    .error
                    .to_string()
                    .contains("counted by the Rust backend alone"),
                "{}: {}",
                language.canonical_name(),
                refusal.error
            ),
        }
    }
}

/// One call the program makes: the Rust that makes it, the algorithm it
/// calls, the length of each parameter, and whether the run spends exactly
/// the term (every statement runs as often as the term counts it) or less.
struct Run {
    call: String,
    algorithm: &'static str,
    lengths: Vec<(&'static str, u64)>,
    exact: bool,
}

fn runs() -> Vec<Run> {
    let mut runs = Vec::new();
    for n in [0u64, 1, 5, 64] {
        runs.push(Run {
            call: format!("xor_all::xor_all(&[0xa5u8; {n}])"),
            algorithm: "xor_all",
            lengths: vec![("data", n)],
            exact: true,
        });
    }
    for n in [0u64, 3, 16] {
        runs.push(Run {
            call: format!("xor_framed::xor_framed(&[0x5au8; {n}])"),
            algorithm: "xor_framed",
            lengths: vec![("frame", n)],
            exact: true,
        });
    }
    for n in [0u64, 1, 32] {
        // Every byte past 127: every round takes the larger branch.
        runs.push(Run {
            call: format!("tally::tally(&[0xf0u8; {n}])"),
            algorithm: "tally",
            lengths: vec![("data", n)],
            exact: true,
        });
    }
    for n in [0u64, 1, 2, 5, 32] {
        // Every pair once: C(n, 2) inner passes, each a statement the term
        // counts.
        runs.push(Run {
            call: format!("triangle::triangle(&[0x3cu8; {n}])"),
            algorithm: "triangle",
            lengths: vec![("data", n)],
            exact: true,
        });
    }
    for n in [1u64, 32] {
        // Every byte at most 127: every round takes the smaller branch.
        runs.push(Run {
            call: format!("tally::tally(&[0x01u8; {n}])"),
            algorithm: "tally",
            lengths: vec![("data", n)],
            exact: false,
        });
    }
    runs
}

/// The terms the runs are held to, as the analysis writes them.
#[test]
fn the_terms_of_the_counted_algorithms_are_the_rules_sums() {
    assert_eq!(cost("xor_all").term.to_string(), "5*|data| + 6");
    assert_eq!(cost("xor_framed").term.to_string(), "5*|frame| + 9");
    assert_eq!(cost("tally").term.to_string(), "13*|data| + 45");
    assert_eq!(
        cost("triangle").term.to_string(),
        "14*C(|data|,2) + 17*|data| + 11"
    );
}

/// Each algorithm is generated to count, compiled into one program with the
/// runtime's `ticks`, and run: each call's count is at most its term at the
/// lengths of its arguments, and exactly the term where every statement runs
/// as often as the term counts it.
#[test]
fn a_counted_call_spends_no_more_than_its_term() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "count the ticks of a generated algorithm",
    ) else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch directory");
    let mut modules = String::new();
    for name in ["xor_all", "xor_framed", "tally", "triangle"] {
        std::fs::write(
            dir.path().join(format!("{name}.rs")),
            unit(name, &counting()),
        )
        .expect("write the unit");
        modules.push_str(&format!("mod {name};\n"));
    }
    let runs = runs();
    let mut main = String::new();
    for (i, run) in runs.iter().enumerate() {
        main.push_str(&format!(
            "    ::sce_forge_runtime::ticks::take();\n    \
             let _ = {};\n    \
             println!(\"{i}:{{}}\", ::sce_forge_runtime::ticks::take());\n",
            run.call
        ));
    }
    std::fs::write(
        dir.path().join("main.rs"),
        format!("{modules}\nfn main() {{\n{main}}}\n"),
    )
    .expect("write the program");
    let runtime = tempfile::tempdir().expect("a scratch directory for the runtime");
    let built = Command::new(&rustc)
        .args(["--edition=2021", "main.rs", "-o", "probe"])
        .args(common::rust_runtime::rustc_flags_with(
            runtime.path(),
            &["ticks"],
        ))
        .current_dir(dir.path())
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the counting program does not compile:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(dir.path().join("probe"))
        .output()
        .expect("the program runs");
    assert!(
        ran.status.success(),
        "the counting program fails:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let printed = String::from_utf8_lossy(&ran.stdout).to_string();
    let counts: Vec<u128> = printed
        .lines()
        .map(|line| {
            line.split_once(':')
                .and_then(|(_, count)| count.trim().parse().ok())
                .unwrap_or_else(|| panic!("a count per line: {printed}"))
        })
        .collect();
    assert_eq!(counts.len(), runs.len(), "one count per call:\n{printed}");
    let costs: Vec<(&str, AlgorithmCost)> = ["xor_all", "xor_framed", "tally", "triangle"]
        .into_iter()
        .map(|name| (name, cost(name)))
        .collect();
    let mut wrong = Vec::new();
    for (run, count) in runs.iter().zip(&counts) {
        let (_, cost) = costs
            .iter()
            .find(|(name, _)| *name == run.algorithm)
            .expect("a cost of each algorithm");
        let term = at(cost, &run.lengths);
        let holds = if run.exact {
            *count == term
        } else {
            *count < term
        };
        if !holds {
            wrong.push(format!(
                "{}: spent {count}, the term `{}` is {term} at {:?} ({})",
                run.call,
                cost.term,
                run.lengths,
                if run.exact { "exactly" } else { "less" }
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
