// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The `c11-mcu` gate weighs and runs the set of machines docs/adr/0110 names
//! (D3), and its budget holds a figure for each of them and for nothing else.
//!
//! Three places name the set: the record, the gate's `C11_MCU_SET`, and the
//! budget's `<MACHINE>_<FIGURE>` lines. A machine the record names and the gate
//! does not is a claim nothing measures; one the gate weighs and the budget does
//! not is a figure no budget holds (the gate refuses it as unmeasured, which is
//! loud, but only once it runs); one the budget holds and the gate no longer
//! weighs is a figure nothing reads. Each is read here from the file itself.
//!
//! The one scenario the gate replays that no other lane does, the footprint
//! probe's (`backends/c/mcu/scenarios/plain_footprint_probe.json`), is held to the
//! vocabulary and to its machine as every committed scenario is, so the table the
//! gate generates from it is one the generator accepts.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const GATE: &str = include_str!("../../scripts/gates/c11-mcu.sh");
const BUDGET: &str = include_str!("../../backends/c/mcu/footprint.budget");
const PROBE_SCENARIO: &str =
    include_str!("../../backends/c/mcu/scenarios/plain_footprint_probe.json");
const RECORD: &str = include_str!(
    "../../docs/adr/0110-a-c11-machine-core-is-freestanding-and-a-gate-weighs-and-runs-it-on-an-mcu.md"
);

/// The four figures the budget holds for each machine.
const FIGURES: &[&str] = &["TEXT", "RODATA", "DATA", "BSS"];

/// The budget's name for the one engine every machine of an image shares
/// (docs/adr/0224), weighed once, whose figures name no machine of the set.
const SHARED_ENGINE: &str = "shared_engine";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

/// The entries of the gate's `C11_MCU_SET=( ... )`, each split on `|`.
fn gate_entries() -> Vec<Vec<String>> {
    let mut inside = false;
    let mut entries = Vec::new();
    for line in GATE.lines() {
        let line = line.trim();
        if line == "C11_MCU_SET=(" {
            inside = true;
            continue;
        }
        if inside && line == ")" {
            break;
        }
        if inside {
            let entry = line.trim_matches('"');
            entries.push(entry.split('|').map(str::to_string).collect());
        }
    }
    entries
}

/// The machines the record's D3 names: the first backticked name of each bullet
/// of the list that follows "The set,", by its last path segment.
fn record_set() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut inside = false;
    for line in RECORD.lines() {
        if line.starts_with("The set,") {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(bullet) = line.strip_prefix("- ") {
            let name = bullet
                .split('`')
                .nth(1)
                .unwrap_or_else(|| panic!("a bullet of D3's set names no machine: {line}"));
            names.insert(name.rsplit('/').next().unwrap_or(name).to_string());
        } else if line.starts_with(char::is_alphabetic) && !names.is_empty() {
            break;
        }
    }
    names
}

/// What the budget holds a figure for, lower-cased, each with the figures it
/// holds: the machines and the shared engine.
fn budget_figures() -> Vec<(String, String)> {
    BUDGET
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .filter_map(|(name, _)| {
            FIGURES.iter().find_map(|figure| {
                name.strip_suffix(&format!("_{figure}"))
                    .map(|machine| (machine.to_lowercase(), (*figure).to_string()))
            })
        })
        .collect()
}

/// The machines the budget holds a figure for, each with the figures it holds.
fn budget_set() -> Vec<(String, String)> {
    budget_figures()
        .into_iter()
        .filter(|(machine, _)| machine != SHARED_ENGINE)
        .collect()
}

/// The names the budget holds with `suffix`, lower-cased and without it.
fn budget_names_ending(suffix: &str) -> BTreeSet<String> {
    BUDGET
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .filter_map(|(name, _)| name.strip_suffix(suffix).map(str::to_lowercase))
        .collect()
}

/// The machines of the gate's `PAIR=( ... )`.
fn gate_pair() -> Vec<String> {
    GATE.lines()
        .find_map(|line| line.trim().strip_prefix("PAIR=("))
        .and_then(|rest| rest.strip_suffix(')'))
        .expect("scripts/gates/c11-mcu.sh declares PAIR=( ... ) on one line")
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

#[test]
fn the_gate_the_budget_and_the_record_name_one_set() {
    let record = record_set();
    assert_eq!(
        record.len(),
        7,
        "D3 of docs/adr/0110 names seven units after \"The set,\"; the reader found {record:?}"
    );
    let gate: BTreeSet<String> = gate_entries()
        .iter()
        .map(|entry| entry[0].clone())
        .collect();
    assert_eq!(
        gate, record,
        "scripts/gates/c11-mcu.sh's C11_MCU_SET and the set docs/adr/0110 D3 names differ"
    );

    let figures = budget_set();
    let budgeted: BTreeSet<String> = figures.iter().map(|(m, _)| m.clone()).collect();
    assert_eq!(
        budgeted, gate,
        "backends/c/mcu/footprint.budget holds figures for another set than the gate weighs"
    );
    for machine in &budgeted {
        for figure in FIGURES {
            assert!(
                figures
                    .iter()
                    .any(|(m, f)| m == machine && f.as_str() == *figure),
                "the budget holds no {figure} of {machine}"
            );
        }
    }
}

/// docs/adr/0224: the budget weighs the shared engine once, with every figure a
/// machine has; each machine it holds an inline figure for is one the gate
/// weighs, and the gate's pair is two distinct machines of its set.
#[test]
fn the_budget_weighs_the_shared_engine_once_and_the_pair_is_of_the_set() {
    let engine: BTreeSet<String> = budget_figures()
        .into_iter()
        .filter(|(machine, _)| machine == SHARED_ENGINE)
        .map(|(_, figure)| figure)
        .collect();
    let all: BTreeSet<String> = FIGURES.iter().map(|figure| (*figure).to_string()).collect();
    assert_eq!(
        engine, all,
        "backends/c/mcu/footprint.budget holds every figure of the shared engine, SHARED_ENGINE_<FIGURE>"
    );
    assert!(
        BUDGET
            .lines()
            .any(|line| line.starts_with("ONE_MACHINE_GROWTH_BYTES=")),
        "the budget states what one machine alone may pay for the shared engine"
    );

    let machines: BTreeMap<String, String> = gate_entries()
        .iter()
        .map(|entry| (entry[0].clone(), entry[1].clone()))
        .collect();
    let inline = budget_names_ending("_INLINE_CODE");
    assert!(
        !inline.is_empty(),
        "the budget keeps the inline code of the machines it weighed"
    );
    for machine in &inline {
        assert_eq!(
            machines.get(machine).map(String::as_str),
            Some("machine"),
            "{machine}'s inline code is held, and it is no machine the gate weighs"
        );
    }

    let pair = gate_pair();
    assert_eq!(pair.len(), 2, "the gate's pair is two machines: {pair:?}");
    assert_ne!(
        pair[0], pair[1],
        "the gate's pair is two distinct machines: {pair:?}"
    );
    for machine in &pair {
        assert_eq!(
            machines.get(machine).map(String::as_str),
            Some("machine"),
            "the gate's pair names {machine}, which is no machine of its set"
        );
    }
}

#[test]
fn every_document_and_scenario_the_gate_names_is_in_the_tree() {
    let entries = gate_entries();
    assert!(entries.len() >= 7, "the gate's set read as {entries:?}");
    for entry in &entries {
        assert_eq!(
            entry.len(),
            4,
            "an entry is name|kind|document|driver: {entry:?}"
        );
        let kind = entry[1].as_str();
        assert!(
            ["machine", "codec", "algorithm"].contains(&kind),
            "an entry's kind is `machine`, `codec` or `algorithm`: {entry:?}"
        );
        assert!(
            repo_root().join(&entry[2]).is_file(),
            "{} names the document {}, which is not in the tree",
            entry[0],
            entry[2]
        );
        // A machine is driven by the scenario it replays, and a unit generated
        // alone by the C program that drives it on the board.
        let driver = if kind == "machine" {
            "scenario"
        } else {
            "program"
        };
        assert!(
            repo_root().join(&entry[3]).is_file(),
            "{} names the {driver} {}, which is not in the tree",
            entry[0],
            entry[3]
        );
        if kind == "machine" {
            assert!(
                entry[3].ends_with(".json"),
                "a machine's driver is its scenario's JSON: {entry:?}"
            );
        } else {
            assert!(
                entry[3].starts_with("backends/c/mcu/") && entry[3].ends_with(".c"),
                "a unit generated alone is driven by a program of the board's: {entry:?}"
            );
        }
    }
}

#[test]
fn the_footprint_probes_scenario_is_usable_against_its_machine() {
    use sce_build::scenario_replay::{machine_problems, problems, MachineFacts};
    let document = repo_root().join("sce-build/tests/fixtures/no_std/plain_footprint_probe.scxml");
    let model = sce_build::parser::SCXMLParser::new()
        .parse_file(document.to_str().expect("a UTF-8 path"))
        .expect("the probe parses");
    let facts = MachineFacts::of(&model, "plain_footprint_probe").expect("its facts read");
    let scenario: serde_json::Value =
        serde_json::from_str(PROBE_SCENARIO).expect("the scenario is JSON");
    let mut found = problems(&scenario);
    found.extend(machine_problems(&scenario, &facts));
    assert!(
        found.is_empty(),
        "the footprint probe's scenario has problems: {:?}",
        found
            .iter()
            .map(|p| format!("{} {}: {}", p.path, p.code, p.detail))
            .collect::<Vec<_>>()
    );
}
