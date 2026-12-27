// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// build.rs for the world simulation: the documents under `machines/`, the shared
// documents every backend replays (`sheet_peer`, `todo_peer`, `presence_peer`, with their schemas,
// under `sce-build/tests/fixtures/static_datamodel/`), and the standard ones they
// import, are generated in-process by sce_gen_commands into OUT_DIR, and a tests file mounts
// them through `machines.rs`, which this script writes. Nothing generated is
// committed, so there is no tree to regenerate or to drift.
//
// The shared documents are read from the fixture directory and not kept here as well:
// a run of this world is written out as the scenarios the other backends replay
// (tests/a_world_run_is_what_every_backend_replays.rs), and they replay the machines
// of that directory, so the machine that ran and the machine that is replayed are one
// file.
//
// A generated statechart calls the algorithms it imports as siblings of its own
// (`super::lww_write`), and an algorithm the record schemas and algorithms it
// imports the same way, so every module is mounted side by side in one file, under
// the name of its source (a statechart's `_sm` suffix is left off). A generated file
// opens with inner attributes and doc comments, which `include!` cannot take, so each
// is declared as a module by `#[path]`.
//
// The machines of the simulation hosts' conformance kit are read from the kit, as
// the shared documents are from their directory: a machine that calls a seam is
// generated with the seam's unit and the seam's simulated world beside it
// (docs/adr/0178, D6), and a machine whose host serves it an invocation type with
// that type declared (docs/SCE_SIM_HOST.md section 2.5).
//
// The world runs on an application processor, as a server and the devices of
// people do, so every machine is built for the class `ap` (docs/adr/0086,
// section 16.3): each text, byte string, list and map it holds grows on the heap
// up to its bound, and neither a machine nor an event it carries, the change of a
// shared list among them, is as large as its bounds.

use std::path::Path;

use sce_gen_commands::generator::Language;
use sce_gen_commands::mesh::deploy::PlatformClass;
use sce_gen_commands::{compile_forge_with_imports, DocumentLabel, ForgeCompileOptions};

/// The shared to-do list, which the builds with other bounds are of.
const TODO_PEER: &str = "../../../sce-build/tests/fixtures/static_datamodel/todo_peer.scxml";

/// The to-do list built with its bounds moved (`sce:limit`, docs/SCE_ACCEPTED_SUBSET.md
/// §2.15), each under the name it is mounted by (`machines::tiny::todo_peer`): `tiny`
/// holds a handful, so that a test reaches the end of the room in a few writes, and
/// `large` is the room of a team of twenty with a great many events, the build a server
/// has. Every backend runs it: C11 holds the storage of its calls in the machine
/// (docs/adr/0082) and replays the to-do list's scenarios at these bounds
/// (`c11_integration_static_large`).
const TIERS: &[(&str, &[(&str, u32)])] = &[
    ("tiny", &[("merge_values", 16), ("merge_entries", 48)]),
    (
        "large",
        &[("merge_values", 65_536), ("merge_entries", 65_536)],
    ),
];

/// The statecharts.
const STATECHARTS: &[&str] = &[
    "machines/echo_client.scxml",
    "machines/echo_server.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_peer.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/todo_peer.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/presence_peer.scxml",
    "machines/todo_wide_sender.scxml",
    // Two builds of one deployment, each with its own revision of one schema
    // (docs/adr/0044).
    "machines/revision_older.scxml",
    "machines/revision_newer.scxml",
    // The machines of the simulation hosts' conformance kit (docs/adr/0178,
    // D8), which every lane's host runs: read from the kit and not kept here
    // as well, so the machine this host runs is the one the kit's fixtures
    // were written of.
    "../../../tests/forge/conformance/sim_host/sim_door.scxml",
    "../../../tests/forge/conformance/sim_host/sim_spin.scxml",
    "../../../tests/forge/conformance/sim_host/sim_latch.scxml",
    "../../../tests/forge/conformance/sim_host/sim_latch_at_start.scxml",
    // A report a model drafts and a person submits, which calls the standard
    // generation seam (docs/adr/0239, D10).
    "machines/report_draft.scxml",
];

/// The seam the kit's machines call and the enumeration it answers with,
/// generated beside them as the documents of [`FORGE`] are. Kept apart from
/// [`FORGE`], whose documents the builds of the to-do list with other bounds
/// are made of, and which the kit is no part of.
const KIT_FORGE: &[&str] = &[
    "../../../tests/forge/conformance/sim_host/latch_outcome.scxml",
    "../../../tests/forge/conformance/sim_host/latch.scxml",
];

/// The standard library's link seam and the enumerations it answers with,
/// generated beside the machines as the documents of [`FORGE`] are, for its
/// simulated world, which a test calls call after call
/// (a_simulated_world_answers_what_its_contract_admits_call_after_call).
const LINK_FORGE: &[&str] = &[
    "../../../stdlib/link/tx_result.scxml",
    "../../../stdlib/seam/init_outcome.scxml",
    "../../../stdlib/link/link_tx.scxml",
];

/// The standard generation seam, its record and enumeration, and what the
/// report that calls it imports: the draft it lifts the answer into and the
/// refusal of a lift (docs/adr/0239, D10), generated beside the machines as
/// the documents of [`FORGE`] are.
const MODEL_FORGE: &[&str] = &[
    "../../../stdlib/model/generation_outcome.scxml",
    "../../../stdlib/model/generation_answered.scxml",
    "../../../stdlib/model/generation.scxml",
    "../../../stdlib/lift/refusal_code.scxml",
    "../../../stdlib/lift/refusal.scxml",
    "machines/week_draft.scxml",
];

/// The seams of [`KIT_FORGE`], [`LINK_FORGE`] and [`MODEL_FORGE`] whose
/// simulated world (docs/adr/0178, D6) is written beside the seam's own unit:
/// the kit's, which the kit's machines that call it are run over, link_tx,
/// and the generation seam, under which the report is run with every answer
/// its contract admits.
const SIMULATED: &[&str] = &[
    "../../../tests/forge/conformance/sim_host/latch.scxml",
    "../../../stdlib/link/link_tx.scxml",
    "../../../stdlib/model/generation.scxml",
];

/// The machine of the kit whose host serves it an invocation type, which a
/// machine's build declares (`compile_scxml_with_host_processors`), with the
/// types it is served.
const KIT_SERVED: &[(&str, &[&str])] = &[(
    "../../../tests/forge/conformance/sim_host/sim_job.scxml",
    &["x-sim-job"],
)];

/// The algorithms and record schemas the statecharts import, the standard ones from
/// the library of this repository and the others from `machines/`. A statechart is
/// generated without them, so each is generated here, by name.
const FORGE: &[&str] = &[
    "../../../stdlib/merge/hlc_timestamp.scxml",
    "../../../stdlib/merge/hlc_compare.scxml",
    "../../../stdlib/merge/hlc_send.scxml",
    "../../../stdlib/merge/hlc_receive.scxml",
    "../../../stdlib/merge/lww_cell.scxml",
    "../../../stdlib/merge/lww_write.scxml",
    "../../../stdlib/merge/orset_entry.scxml",
    "../../../stdlib/merge/orset_union.scxml",
    "../../../stdlib/merge/orset_live.scxml",
    "../../../stdlib/merge/orset_observed.scxml",
    "../../../stdlib/merge/mv_value.scxml",
    "../../../stdlib/merge/mv_value_holds.scxml",
    "../../../stdlib/merge/mv_value_keep.scxml",
    "../../../stdlib/merge/mv_value_drop.scxml",
    // The change of the shared list the to-do list sends and takes, the standard list's own
    // (docs/adr/0085, section 1.4).
    "../../../stdlib/shared/record_op.scxml",
    "../../../stdlib/shared/record_change.scxml",
    "../../../stdlib/merge/rga_node.scxml",
    "../../../stdlib/merge/rga_gone.scxml",
    "../../../stdlib/merge/rga_insert.scxml",
    "../../../stdlib/merge/rga_holds.scxml",
    "../../../stdlib/merge/rga_remove.scxml",
    "../../../stdlib/merge/sheet_value.scxml",
    "../../../stdlib/merge/sheet_shown.scxml",
    "../../../stdlib/merge/sheet_apply.scxml",
    "../../../stdlib/merge/sheet_settle.scxml",
    "../../../stdlib/merge/sheet_show.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_cell.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_edit.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_formula.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_join.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_row.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_gone.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_add_row.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_drop_row.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_col.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_gone_col.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_add_col.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/sheet_drop_col.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/todo_join.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/todo_edit.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/todo_agenda.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/event_occurrence.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/event_later.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/event_schedule.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/event_latest.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/event_conflict.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/event_selects.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/event_agenda.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/event_member.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/event_roster.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/todo_role.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/todo_zone.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/todo_room.scxml",
    "../../../stdlib/time/utc_from_local.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/presence_join.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/presence_beat.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/presence_alive.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/presence_seen.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/presence_left.scxml",
    "../../../sce-build/tests/fixtures/static_datamodel/presence_expire.scxml",
    "machines/todo_shout.scxml",
    "machines/todo_wide_op.scxml",
    "machines/todo_wide_change.scxml",
    "machines/revision_reading_1.scxml",
    "machines/revision_reading_2.scxml",
];

fn main() {
    // The library goes as deep as a document asks of it, and the thread of a
    // script's `main` has what its platform gives a program.
    sce_gen_commands::stack::run(script);
}

fn script() {
    println!("cargo:rerun-if-changed=build.rs");
    for document in STATECHARTS
        .iter()
        .chain(FORGE)
        .chain(KIT_FORGE)
        .chain(LINK_FORGE)
        .chain(MODEL_FORGE)
        .chain(KIT_SERVED.iter().map(|(document, _)| document))
    {
        println!("cargo:rerun-if-changed={document}");
    }
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR");

    generate_forge(FORGE, Path::new(&out_dir));
    generate_forge(KIT_FORGE, Path::new(&out_dir));
    generate_forge(LINK_FORGE, Path::new(&out_dir));
    generate_forge(MODEL_FORGE, Path::new(&out_dir));
    for seam in SIMULATED {
        generate_simulated_world(seam, Path::new(&out_dir));
    }
    sce_gen_commands::compile_scxml_for_class(STATECHARTS, PlatformClass::Ap);
    for (document, types) in KIT_SERVED {
        let types: Vec<String> = types.iter().map(|served| served.to_string()).collect();
        sce_gen_commands::compile_scxml_with_host_processors(&[*document], &[], &types);
    }

    // The to-do list again, built with its bounds moved (`sce:limit`), each build in a
    // directory of its own and mounted as a module of its own: a machine and the
    // algorithms it calls are siblings of one another, and the build that is given other
    // numbers is another set of them, not the same one.
    for (tier, limits) in TIERS {
        let given = sce_gen_commands::limits::Limits::parse(
            limits.iter().map(|(name, value)| format!("{name}={value}")),
        )
        .unwrap_or_else(|e| panic!("the limits of {tier}: {e}"));
        let _scope = sce_gen_commands::limits::scope(&given);
        let tier_dir = Path::new(&out_dir).join(tier);
        std::fs::create_dir_all(&tier_dir).expect("a directory for the build");
        let documents: Vec<&str> = FORGE
            .iter()
            .copied()
            .filter(|document| is_part_of_the_todo_list(document))
            .collect();
        generate_forge(&documents, &tier_dir);
        // `compile_scxml_for_class` writes where `OUT_DIR` says; this script is the only thing that
        // reads it from here on.
        std::env::set_var("OUT_DIR", &tier_dir);
        sce_gen_commands::compile_scxml_for_class(&[TODO_PEER], PlatformClass::Ap);
        std::env::set_var("OUT_DIR", &out_dir);
    }

    // The name of the generator these machines are of, which a test reads when it runs
    // (tests/common/kotlin.rs): a constant of it would compile every test again for each line
    // of the generator, whatever the line changes in what is generated.
    std::fs::write(
        Path::new(&out_dir).join("generator.txt"),
        sce_gen_commands::GENERATOR_SOURCE_DIGEST,
    )
    .expect("write generator.txt");

    let mut mounted = mount(Path::new(&out_dir), "");
    for (tier, _) in TIERS {
        mounted.push_str(&format!("pub mod {tier} {{\n"));
        mounted.push_str(&mount(&Path::new(&out_dir).join(tier), "    "));
        mounted.push_str("}\n");
    }
    std::fs::write(Path::new(&out_dir).join("machines.rs"), mounted).expect("write machines.rs");
}

/// The standard algorithms and schemas under `documents`, generated into `out_dir`.
fn generate_forge(documents: &[&str], out_dir: &Path) {
    for document in documents {
        let path = Path::new(document);
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {document}: {e}"));
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("a document has a name");
        let base_dir = path.parent().expect("a document sits in a directory");
        let output = compile_forge_with_imports(
            &text,
            DocumentLabel::symmetric(name),
            Language::Rust,
            base_dir,
            &ForgeCompileOptions::default(),
        )
        .unwrap_or_else(|e| panic!("generate {document}: {e}"));
        for (filename, code) in output.files {
            let target = out_dir.join(&filename);
            std::fs::write(&target, code)
                .unwrap_or_else(|e| panic!("write {}: {e}", target.display()));
        }
    }
}

/// The simulated world of the seam `document` (docs/adr/0178, D6), written into
/// `out_dir` beside the seam's own unit, which [`generate_forge`] writes.
fn generate_simulated_world(document: &str, out_dir: &Path) {
    let path = Path::new(document);
    let name = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a document has a name");
    let code = sce_gen_commands::seam_sim_world_file(path, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|e| panic!("the simulated world of {document}: {e}"))
        .unwrap_or_else(|| panic!("{document} is no seam"));
    let target = out_dir.join(sce_gen_commands::seam_sim_world_name(name));
    std::fs::write(&target, code).unwrap_or_else(|e| panic!("write {}: {e}", target.display()));
}

/// Whether the to-do list's build needs `document`: the sheet, the registers of a
/// sheet's rows, the presence list and the machines of this crate are not part of it.
fn is_part_of_the_todo_list(document: &str) -> bool {
    let name = Path::new(document)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    !document.starts_with("machines/")
        && !["sheet_", "rga_", "lww_", "presence_"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

/// The `#[path]` mounts of the generated files of `dir`, one module each, indented.
fn mount(dir: &Path, indent: &str) -> String {
    let mut modules: Vec<(String, String)> = Vec::new();
    for entry in std::fs::read_dir(dir).expect("a generated directory is readable") {
        let path = entry.expect("an entry").path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !name.ends_with(".rs") || name == "machines.rs" || name.ends_with(".include.rs") {
            continue;
        }
        let stem = name.trim_end_matches(".rs");
        let module = stem.strip_suffix("_sm").unwrap_or(stem);
        modules.push((module.to_string(), path.display().to_string()));
    }
    modules.sort();
    let mut mounted = String::new();
    for (module, path) in &modules {
        mounted.push_str(&format!(
            "{indent}#[path = {path:?}]\n{indent}#[allow(unused)]\n{indent}pub mod {module};\n"
        ));
    }
    mounted
}
