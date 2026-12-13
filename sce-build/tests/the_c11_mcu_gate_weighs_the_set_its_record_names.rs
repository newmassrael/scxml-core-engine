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

/// The value the budget gives `name`, its quotes taken off.
fn budget_value(name: &str) -> Option<String> {
    BUDGET
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.trim().trim_matches('\'').to_string())
}

/// The engine's units, by their file stems: the C sources of
/// backends/c/runtime/engine.
fn engine_units() -> BTreeSet<String> {
    let directory = repo_root().join("backends/c/runtime/engine");
    std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("read {}: {error}", directory.display()))
        .map(|entry| entry.expect("an entry of the engine's directory").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "c"))
        .filter_map(|path| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .map(str::to_string)
        })
        .collect()
}

/// docs/adr/0224, sections 7 and 11: the budget weighs the shared engine once,
/// with every figure a machine has, and holds what each unit of the set links
/// of it, the units by name and their code, in place of the one-machine bound
/// that section withdrew; the gate's pair is two distinct machines of its set.
#[test]
fn the_budget_weighs_the_engine_once_and_what_each_unit_links_of_it() {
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
    for withdrawn in ["ONE_MACHINE_GROWTH_BYTES", "_INLINE_CODE"] {
        assert!(
            !BUDGET
                .lines()
                .filter(|line| !line.starts_with('#'))
                .any(|line| line.split_once('=').is_some_and(|(name, _)| name.ends_with(withdrawn))),
            "docs/adr/0224, section 11 withdrew the one-machine bound, and the budget holds {withdrawn} again"
        );
    }

    let machines: BTreeMap<String, String> = gate_entries()
        .iter()
        .map(|entry| (entry[0].clone(), entry[1].clone()))
        .collect();
    let names: BTreeSet<String> = machines.keys().cloned().collect();
    for suffix in ["_ENGINE_UNITS", "_ENGINE_CODE"] {
        assert_eq!(
            budget_names_ending(suffix),
            names,
            "the budget holds <UNIT>{suffix} for each unit the gate weighs and for no other"
        );
    }
    let units = engine_units();
    for (name, kind) in &machines {
        let key = format!("{}_ENGINE_UNITS", name.to_uppercase());
        let value = budget_value(&key).expect("each unit's engine units are named");
        if kind != "machine" {
            assert_eq!(
                value, "none",
                "{name} is generated alone and driven by a program that runs no machine, so it links no engine unit"
            );
            continue;
        }
        let named: Vec<&str> = value.split(' ').collect();
        let mut ordered = named.clone();
        ordered.sort_unstable();
        ordered.dedup();
        assert_eq!(
            named, ordered,
            "{key} names each unit once, in name order, as the gate reads them off the map: {value}"
        );
        for unit in named {
            assert!(
                units.contains(unit),
                "{key} names {unit}, which is no unit of backends/c/runtime/engine"
            );
        }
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

/// Where `needle` stands in the gate, which holds it.
fn gate_offset(needle: &str) -> usize {
    GATE.find(needle)
        .unwrap_or_else(|| panic!("scripts/gates/c11-mcu.sh holds no `{needle}`"))
}

/// Every verdict is said before the gate fails on one: a figure the budget
/// does not hold yet must not hide a figure out of its band. From 2026-12-05,
/// when the lent map joined the set unmeasured, the gate ended on the missing
/// figure before it printed what was out of band, and four machines' figures
/// moved past their bands with no run saying so (docs/adr/0224, section 11).
#[test]
fn the_gate_says_every_verdict_before_it_fails_on_one() {
    let out_of_band = gate_offset(r#"printf '  [c11-mcu] %s\n' "${OUT_OF_BAND[@]}""#);
    let unmeasured = gate_offset(r#"printf '    %s\n' "${MEASURED[@]}""#);
    // The verdicts are judged once every unit is weighed, the pair linked and
    // the report written.
    let judged = gate_offset(r#"sce_gate_step "report: $REPORT""#);
    let fails: Vec<usize> = GATE
        .match_indices("sce_gate_fail")
        .map(|(at, _)| at)
        .filter(|at| *at > judged)
        .collect();
    assert!(
        !fails.is_empty(),
        "the gate fails on no verdict after it writes its report"
    );
    for at in fails {
        let line = GATE[at..].lines().next().unwrap_or_default();
        assert!(
            at > out_of_band && at > unmeasured,
            "the gate fails ({line}) before it says which figures are out of band and which unmeasured"
        );
    }
}

/// A figure is reported with what it is made of: the sections of a unit's own
/// objects and of the engine's units its image links, one function or object
/// each under D3's flags, so the decision a figure asks for reads its
/// attribution from the run that measured it (docs/adr/0224, section 11).
#[test]
fn the_gate_reports_what_each_figure_is_made_of() {
    let sizes = gate_offset("section_sizes() {");
    assert!(
        GATE[sizes..].contains("arm-none-eabi-size -A -d"),
        "section_sizes reads every section of an object, as `sections` sums them"
    );
    let flags_at = gate_offset("CFLAGS=(");
    let flags = &GATE[flags_at
        ..flags_at
            + GATE[flags_at..]
                .find(')')
                .expect("the gate's CFLAGS=( ... ) closes")];
    for flag in ["-ffunction-sections", "-fdata-sections"] {
        assert!(
            flags.contains(flag),
            "a section is one function or one object only under {flag}: {flags}"
        );
    }
    let attributed =
        gate_offset(r#"section_sizes "${machine_objects[@]}" ${members[@]+"${members[@]}"}"#);
    assert!(
        GATE[attributed..].contains(r#"cat "$OUT/$name/attribution.md""#),
        "each unit's attribution is written into the report"
    );
    assert!(
        GATE.contains(r#"cat "$OUT/engine/units.md""#),
        "the engine's units are reported one by one"
    );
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
