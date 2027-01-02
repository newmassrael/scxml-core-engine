// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the tests of this package run that the generator writes, generated in-process into OUT_DIR:
//
//   - the views of `sce-build/tests/fixtures/view/` and every record they read and write
//     (docs/adr/0151, steps 5 and 8 of its order of work), which `forge_view`,
//     `forge_view_decimals`, `forge_view_everyone`, `forge_view_json_object`,
//     `forge_view_members`, `forge_view_named_viewer` and `forge_view_pages` hold to the
//     reference evaluator;
//   - `asset_desk` of the same directory, a machine that keeps JSON objects of no schema in the
//     records of a map and holds a view of it (docs/adr/0163, "Amendment (2026-12-27)"), which
//     `forge_view_json_object` runs;
//   - the turnstile of the properties judge's fixture and its twin with one transition taken out
//     (docs/adr/0115, D15; docs/adr/0156, D16), which `a_scenario_of_the_turnstile_is_its_run`
//     replays each scenario on;
//   - the placard of the same fixture, whose child is the standard record list, with the event
//     schemas and the records both import (docs/adr/0261), which
//     `a_scenario_hands_a_child_what_a_peer_sent_it` replays inputs on;
//   - the configuration of `sce-build/tests/fixtures/test_profile/codec_reference/` with its
//     component, its port type and the codecs and records those name (docs/adr/0102, C-2), whose
//     codec door `a_codec_message_is_the_value_the_reference_decodes` hands the values of the
//     numerical reference.
//
// A generated file opens with inner attributes, which `include!` cannot take, so each is declared
// as a module by `#[path]`, in a file a test includes. A unit names the ones it is generated with
// as its siblings (`super::task`), so the views and the machine stand side by side in one.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use sce_gen_emit::forge::parser::parse_forge_with_imports;
use sce_gen_emit::forge::record_view::named_messages;
use sce_gen_emit::forge::stdlib::names_standard;
use sce_gen_emit::generator::{GeneratedOutput, Language};
use sce_gen_emit::import_closure::{walk, UnitKind, WalkOptions};
use sce_gen_emit::{
    compile_forge_from_parsed, compile_forge_with_imports, compile_message_units,
    compile_rust_shared_bodies, compile_scxml_lang_typed, compile_set, find_template_dir_for,
    load_forge_source, DesignLints, DocumentLabel, ForgeCompileOptions,
};

/// The views, the board of D1 lifted over its viewers among them, the records they read and write
/// and the documents of relations they read.
const VIEWS: &[&str] = &[
    "task",
    "project",
    "person",
    "task_line",
    "task_lines",
    "board_row",
    "hours_row",
    "task_due",
    "open_board",
    "floating_hours",
    "top_tasks",
    "tuple",
    "access",
    "board",
    "asset",
    "asset_owner",
    "asset_line",
    "asset_lines",
    "asset_group",
    "asset_removed",
    "asset_list",
    "asset_owners",
    "event",
    "event_line",
    "event_after",
    "event_page",
    "event_entry",
    "event_entry_after",
    "event_entry_page",
    "name_count",
    "name_count_after",
    "name_count_page",
    "task_due_after",
    "task_due_page",
    "resource_events",
    "resource_log",
    "resource_names",
    "latest_events",
    "project_tasks",
    "open_access",
    "open_tasks",
    "open_count",
    "open_counts",
    "seats",
    "seated_tasks",
    "named_tuple",
    "named_access",
    "named_tasks",
    "principal_access",
    "principal_tasks",
    "entry",
    "entry_line",
    "entry_after",
    "entry_page",
    "labelled_entries",
    "seen_entries",
    "sale",
    "sale_rate",
    "sale_fee",
    "shop_total",
    "price_count",
    "shop_totals",
    "sale_fees",
    "price_counts",
];

/// The machine that holds a view, among the views it names.
const VIEW_MACHINE: &str = "asset_desk";

/// The machine TLC gives scenarios and paths of, and the one a path has to part on.
const TURNSTILES: &[&str] = &["turnstile", "turnstile_altered"];

/// The machine whose child an event comes to in a scenario: it starts the standard record list,
/// which its own run generates in-line (docs/adr/0261).
const PLACARD: &str = "formal_properties/placard.scxml";

/// The configuration whose codecs the numerical reference states values of, below the fixtures.
const CODEC_CONFIGURATION: &str =
    "test_profile/codec_reference/codec_reference_configuration.scxml";

fn main() {
    // The library goes as deep as a document asks of it, and the thread of a script's `main` has
    // what its platform gives a program.
    sce_gen_emit::stack::run(script);
}

fn script() {
    println!("cargo:rerun-if-changed=build.rs");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let fixtures = Path::new("../../../sce-build/tests/fixtures");

    let views = fixtures.join("view");
    println!("cargo:rerun-if-changed={}", views.display());
    let mut mounted = String::new();
    for name in VIEWS {
        let document = views.join(format!("{name}.scxml"));
        let text = std::fs::read_to_string(&document)
            .unwrap_or_else(|e| panic!("read {}: {e}", document.display()));
        let output = compile_forge_with_imports(
            &text,
            DocumentLabel::symmetric(name),
            Language::Rust,
            &views,
            &ForgeCompileOptions::default(),
        )
        .unwrap_or_else(|e| panic!("generate {}: {e}", document.display()));
        for (filename, code) in output.files {
            let file = out_dir.join(&filename);
            write(&file, &code);
            mount(&mut mounted, &file);
        }
    }
    for (filename, code) in machine(&views.join(format!("{VIEW_MACHINE}.scxml"))).files {
        let file = out_dir.join(&filename);
        write(&file, &code);
        mount(&mut mounted, &file);
    }
    write(&out_dir.join("views.rs"), &mounted);

    // The design-time lints refuse the twin for what makes it one, a transition that can never be
    // taken, so they are not asked, as `sce-codegen generate` does not ask them without `--lint`.
    let options = ForgeCompileOptions {
        design_lints: DesignLints::NotAsked,
        ..ForgeCompileOptions::default()
    };
    let mut mounted = String::new();
    for name in TURNSTILES {
        let document = fixtures.join(format!("formal_properties/{name}.scxml"));
        println!("cargo:rerun-if-changed={}", document.display());
        let set = compile_set(
            &[document.as_path()],
            &[],
            &find_template_dir_for(Language::Rust),
            Language::Rust,
            &options,
            None,
        )
        .unwrap_or_else(|e| panic!("generate {}: {e}", document.display()));
        for (filename, code) in set.outputs.into_iter().flat_map(|one| one.output.files) {
            let file = out_dir.join(&filename);
            write(&file, &code);
            mount(&mut mounted, &file);
        }
    }
    write(&out_dir.join("turnstiles.rs"), &mounted);

    for (module, document) in [
        ("codec_reference", CODEC_CONFIGURATION),
        ("placard", PLACARD),
    ] {
        let units = out_dir.join(module);
        std::fs::create_dir_all(&units)
            .unwrap_or_else(|e| panic!("create {}: {e}", units.display()));
        let mut mounted = String::new();
        for (filename, code) in units_reached(&fixtures.join(document)) {
            let file = units.join(&filename);
            write(&file, &code);
            mount(&mut mounted, &file);
        }
        write(&out_dir.join(format!("{module}.rs")), &mounted);
    }
}

/// The files of the document at `root` and of every document it reaches, by their names: what
/// `sce-codegen generate --with-imports` writes of it, each unit, the bodies its codecs share
/// (docs/adr/0225, D6) and the units of the record views of its message types (docs/adr/0102,
/// section 1.1).
fn units_reached(root: &Path) -> BTreeMap<String, String> {
    let named = root.to_str().expect("a path of text").to_string();
    let units = walk(&[named], WalkOptions::default())
        .unwrap_or_else(|refusal| panic!("read what {} reaches: {refusal:?}", root.display()));
    let options = ForgeCompileOptions::default();
    let mut outputs = Vec::new();
    let mut views = Vec::new();
    for unit in units {
        let document = &unit.document;
        // A standard document is no file here: it is part of the generator this script links, which
        // runs it again when one changes.
        if !names_standard(Path::new(document)) {
            println!("cargo:rerun-if-changed={document}");
        }
        match unit.kind {
            // A test component is a statechart (docs/SCE_TEST_PROFILE.md §11.5).
            UnitKind::Statechart => {
                outputs.push(machine(Path::new(document)));
                continue;
            }
            UnitKind::Forge => {}
        }
        let source = load_forge_source(Path::new(document), &[])
            .unwrap_or_else(|e| panic!("read {document}: {e}"));
        let text = source.text();
        let label = DocumentLabel::for_input_path(document);
        let directory = Path::new(document)
            .parent()
            .expect("a document stands in a directory");
        let parsed = parse_forge_with_imports(text, label)
            .unwrap_or_else(|e| panic!("parse {document}: {e}"))
            .unwrap_or_else(|| panic!("{document} is of no forge kind"));
        views.extend(
            named_messages(&parsed, directory, Language::Rust).unwrap_or_else(|(e, line)| {
                panic!("read the messages of {document}: {line:?} {e}")
            }),
        );
        outputs.push(
            compile_forge_from_parsed(&parsed, label, Language::Rust, directory, &options)
                .unwrap_or_else(|e| panic!("generate {document}: {e}")),
        );
    }
    let shared =
        compile_rust_shared_bodies(outputs.iter().flat_map(|output| &output.shared), &options)
            .unwrap_or_else(|e| panic!("generate the shared bodies of {}: {e}", root.display()));
    let messages = compile_message_units(&views, Language::Rust, &options)
        .unwrap_or_else(|e| panic!("generate the messages of {}: {e}", root.display()));

    let mut files = BTreeMap::new();
    for (filename, code) in outputs
        .into_iter()
        .chain([shared, messages])
        .flat_map(|output| output.files)
    {
        assert!(
            files.insert(filename.clone(), code).is_none(),
            "two units of {} write {filename}",
            root.display()
        );
    }
    files
}

/// The machine of the statechart at `document` and those of its in-line children, of whose imports
/// the units are written apart. None of the host's own surfaces is declared: what is served is what
/// SCE serves with no declaration.
fn machine(document: &Path) -> GeneratedOutput {
    let path = document.to_str().expect("a path of text");
    compile_scxml_lang_typed(path, &find_template_dir_for(Language::Rust), Language::Rust)
        .unwrap_or_else(|e| panic!("generate {path}: {e}"))
}

/// Declare the generated `file` as a module of its stem in `mounted`. What a generated unit gives
/// is its contract, unused here only where no test asks for it.
fn mount(mounted: &mut String, file: &Path) {
    let module = file
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a generated file has a stem of text");
    writeln!(
        mounted,
        "#[path = {:?}]\n#[allow(unused)]\npub mod {module};",
        file.display().to_string()
    )
    .expect("a string is written to");
}

fn write(file: &Path, text: &str) {
    std::fs::write(file, text).unwrap_or_else(|e| panic!("write {}: {e}", file.display()));
}
