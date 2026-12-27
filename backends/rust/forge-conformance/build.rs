// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// build.rs for the cross-language numerical conformance harness (Rust half).
//
// Code generation runs in-process via sce_build, into OUT_DIR, in the steps
// numbered below:
//
//   - every fixture listed in tests/forge/conformance/fixtures.json, compiled
//     by compile_forge_with_imports() (Steps 1-2), and again in the two forms
//     of docs/adr/0180, D8, every codec printed and every codec a table
//     (Step 2b);
//
//   - the per-fixture test harness, rendered from
//     tools/codegen/templates/forge/rust/conformance/harness.rs.jinja2 into
//     the file `conformance::harness_filename(Language::Rust)` names (Step 3);
//
//   - the fixtures the round-trip tests include that the catalog does not
//     list (Steps 4-5).
//
// Each integration test under tests/ `include!`s what it needs from OUT_DIR,
// so no committed Rust test code exists for the numerical harness — the
// single source of truth is the fixture catalog and the conformance template.
//
// This script belongs to this crate and not to `sce-forge-runtime`, whose
// tests it once served. A build script runs for every consumer of its
// package, so there it compiled the whole generator and regenerated this
// catalog for every crate that depended on the runtime — each throwaway
// crate `forge_conformance` compiles a generated codec into, every
// consumer's build — none of which read a byte of it. Here it runs only
// when these tests are built.

use sce_build::action::jobs::Jobs;
use sce_build::forge::body_reads::{ColdCodecs, InlineDecode};
use sce_build::forge::cross_print::CrossLowering;
use sce_build::forge::shared_bodies::SharedItem;
use sce_build::parser::SCXMLParser;
use sce_build::{
    analyzer, compile_forge_with_imports,
    conformance::{self, Fixture, Manifest},
    emit_carried_children, emit_model_artifacts,
    generator::Language,
    host_processor_analyzer, load_forge_source, CarriedChildRun, DocumentLabel, EmittedChild,
    ForgeCompileOptions, ModelEmitOptions, RunDigest,
};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// One generation of this script, which runs beside the others: it reads
/// documents and answers what it made of them, and writes nothing, prints
/// nothing and reads nothing another one makes. What it refuses it panics with,
/// naming its document.
type Generation<'a> = Box<dyn Fn() -> Generated + Sync + 'a>;

/// What a [`Generation`] made, which `main` writes and tells Cargo of in the
/// order the generations were asked for, whichever ended first.
struct Generated {
    /// The files it read that no watch of a whole directory covers.
    watched: Vec<PathBuf>,
    /// The files it made, in the order to write them.
    files: Vec<(PathBuf, String)>,
    /// What the steps after the generations read of a fixture of the catalog.
    fixture: Option<GeneratedFixture>,
}

/// A fixture of the catalog as Steps 2b and 7 read it.
struct GeneratedFixture {
    /// Its sweep, of a codec the source round trip drives plainly.
    sweep: Option<SourceSweep>,
    /// The modules its generation wrote.
    modules: Vec<String>,
    /// Its two forms of docs/adr/0180, D8.
    forms: Vec<GeneratedForm>,
}

/// A fixture in one of the two forms of docs/adr/0180, D8.
struct GeneratedForm {
    /// The form's name, which is its directory's.
    form: &'static str,
    /// The bodies its codecs share.
    shared: Vec<SharedItem>,
    /// Its modules: the file, the module's name and its code.
    modules: Vec<(PathBuf, String, String)>,
}

fn main() {
    // The library goes as deep as a document asks of it, and the thread of a
    // script's `main` has what its platform gives a program.
    sce_build::stack::run(script);
}

fn script() {
    // First: Cargo names its jobserver by descriptors this process was started
    // with, which are looked for before a file is opened.
    let jobs = Jobs::of_environment(NonZeroUsize::MIN);
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set by cargo");
    let manifest_dir =
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set by cargo");
    let resource_dir = Path::new(&manifest_dir)
        .join("../../../tests/forge/resources")
        .canonicalize()
        .expect("canonicalize tests/forge/resources");
    let manifest_path = Path::new(&manifest_dir)
        .join("../../../tests/forge/conformance/fixtures.json")
        .canonicalize()
        .expect("canonicalize fixtures.json");
    let template_base = Path::new(&manifest_dir)
        .join("../../../tools/codegen/templates")
        .canonicalize()
        .expect("canonicalize tools/codegen/templates");

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", resource_dir.display());
    println!("cargo:rerun-if-changed={}", manifest_path.display());
    println!(
        "cargo:rerun-if-changed={}",
        template_base.join("forge/rust").display()
    );
    // The forge/rust templates include and import the shared macros (the codec
    // decode body among them), so an edit there changes what is generated here
    // as much as one to the templates themselves.
    println!(
        "cargo:rerun-if-changed={}",
        template_base.join("_macros").display()
    );

    // Step 1: fixture catalog — single source of truth for which SCXML files
    // participate in the conformance harness across all 5 languages.
    let manifest =
        Manifest::load(&manifest_path).unwrap_or_else(|e| panic!("load conformance manifest: {e}"));

    // Step 2: generate each fixture's Rust code into OUT_DIR.
    //
    // With `views`: a view is additive (ADR 0049), so everything a fixture
    // generated without it is still here, and compiling the catalog with the
    // option on is what shows that the view of every codec shape it holds is
    // code that compiles. The tests that read a view are
    // `forge_view_round_trip.rs`.
    //
    // Every codec has a source interface (ADR 0058), and its `encode` is the one
    // that reads it. `forge_source_round_trip` reads what Step 7 records here.
    let options = Arc::new(ForgeCompileOptions {
        views: true,
        ..ForgeCompileOptions::default()
    });
    // A fixture Rust refuses by name is not scheduled for it, and the harness
    // rendered in Step 3 does not ask for its code: the one answer the
    // harness and every other language's build read (a codec whose lines are
    // records waits on each backend, docs/adr/0014).
    let written = jobs
        .in_order(&manifest.fixtures, |fixture| {
            let written =
                conformance::lang_supports_fixture(fixture, Language::Rust, &resource_dir)
                    .unwrap_or_else(|e| panic!("schedule {}: {e}", fixture.name));
            Ok::<_, std::io::Error>(written)
        })
        .unwrap_or_else(|e| panic!("schedule the catalog: {e}"));
    let scheduled: Vec<&Fixture> = manifest
        .fixtures
        .iter()
        .zip(written)
        .filter_map(|(fixture, written)| written.then_some(fixture))
        .collect();

    // Step 2b input: the catalog read as one set with a list of hot roots that
    // names no codec (docs/adr/0180, D1, D8), so every codec is off the hot
    // path, generated once with every codec printed (`ColdCodecs::Printed`) and
    // once with every codec a table where a table states its forms
    // (`ColdCodecs::Tables`). `forge_table_differential` holds the two to one
    // answer and `forge_table_round_trip` holds the tables to their frames.
    let documents: Vec<String> = scheduled
        .iter()
        .map(|fixture| fixture.document_path(&resource_dir).display().to_string())
        .collect();
    let sites = sce_build::forge::body_reads::of_documents(&documents, &[], |_| true);
    let none_hot = sites
        .hot_codecs(core::iter::empty::<&str>())
        .unwrap_or_else(|e| panic!("a list that names no codec is a list: {e}"));
    let table_forms_dir = Path::new(&out_dir).join(TABLE_FORMS);
    let table_form_options: Vec<(&'static str, ForgeCompileOptions)> = [
        ("printed", ColdCodecs::Printed),
        ("tables", ColdCodecs::Tables),
    ]
    .into_iter()
    .map(|(form, cold_codecs)| {
        let dir = table_forms_dir.join(form);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("create {}: {e}", dir.display()));
        (
            form,
            ForgeCompileOptions {
                views: true,
                inline_decode: InlineDecode::Codecs(none_hot.clone()),
                body_reads: sites.clone(),
                cold_codecs,
                ..ForgeCompileOptions::default()
            },
        )
    })
    .collect();
    // Every generation of this script, in the order its files are written: the
    // catalog's fixtures here, and what the steps below ask for. They run side
    // by side once all are gathered (`Jobs`).
    let mut generations: Vec<Generation> = Vec::new();
    for fixture in scheduled {
        let (resource_dir, out_dir) = (&resource_dir, Path::new(&out_dir));
        let (options, form_options) = (&options, &table_form_options);
        generations.push(Box::new(move || {
            generate_fixture(fixture, resource_dir, out_dir, options, form_options)
        }));
    }

    // Step 3: render the cross-language test harness from the shared template.
    generations.push(Box::new(|| {
        let harness =
            conformance::render_harness(&manifest, Language::Rust, &template_base, &resource_dir)
                .unwrap_or_else(|e| panic!("render conformance harness: {e}"));
        let target = Path::new(&out_dir).join(conformance::harness_filename(Language::Rust));
        Generated {
            watched: Vec::new(),
            files: vec![(target, harness.source)],
            fixture: None,
        }
    }));

    // Step 4: RFC variant-default-uniformity Rust runtime round-
    // trip — generate the 3 default-marker fixtures outside the
    // conformance manifest (they're not part of the numerical-conformance
    // catalog; they exist solely to prove the Default-emission contract
    // at runtime, not to assert numerical oracle values). The three
    // sources are placed under a shared parent module so the outer
    // codec's `use super::codec_default_marker_arm_*` references resolve.
    //
    // The generated sources are post-processed to strip the leading
    // `#![doc = "SCE-MAP: ..."]` inner attribute so the round-trip
    // integration test can `include!()` them inside parent `mod {}`
    // blocks (inner attributes are not permitted at that injection
    // position). The same trace info is preserved as a regular
    // `// SCE-MAP:` comment on the following line of the generated
    // source, so the stripped attribute carries no unique information.
    generate_stripped_fixtures(
        &mut generations,
        &[
            "codec_default_marker_arm_a",
            "codec_default_marker_arm_b",
            "codec_variant_default_marker",
        ],
        &resource_dir,
        &out_dir,
        &options,
    );

    // Step 5: owned->borrowed projection round-trip. The *fallible*
    // `try_as_borrowed` path (`try_project_bounded` over a bounded list,
    // plus embed / present-if / list of a fallible body) has no
    // test-vector sidecar — that gate rejects repeat / tlv-chain /
    // present-if codecs — so generate the nested-fallible codecs (and
    // their locator leaf) here for an explicit runtime round-trip +
    // overflow assertion in `forge_nested_round_trip.rs`.
    generate_stripped_fixtures(
        &mut generations,
        &[
            "codec_zenoh_locator",
            "codec_nested_body",
            "codec_nested_parent",
        ],
        &resource_dir,
        &out_dir,
        &options,
    );

    // Step 6: queue kind (RFC §synth-5-P). The generator's output for a
    // queue is a module that names a runtime queue type over the element
    // codec's struct; until it is compiled, nothing shows that the names it
    // writes are the names the runtime has. One queue per bounded algorithm
    // row, sharing one element codec under a parent module so the queues'
    // `use super::queue_conformance_event` resolves. The intrusive queues hold
    // the same element: their nodes are the runtime's `Node` over it (ADR 0088),
    // and so do the locked and sequential rings of a queue that drops, evicts or
    // closes, or that one context owns (ADR 0157 D3).
    generate_stripped_fixtures(
        &mut generations,
        &[
            "queue_conformance_event",
            "queue_conformance_spsc",
            "queue_conformance_scq",
            "queue_conformance_intrusive",
            "queue_conformance_intrusive_many",
            "queue_conformance_segmented",
            "queue_conformance_segmented_many",
            "queue_conformance_locked",
            "queue_conformance_sequential",
        ],
        &resource_dir,
        &out_dir,
        &options,
    );

    // The documents of this crate's own tests that the catalog does not list.
    let source_fixtures = Path::new(&manifest_dir).join("fixtures");
    println!("cargo:rerun-if-changed={}", source_fixtures.display());

    // Step 7b: an arm compiled under a build feature (docs/adr/0072). The first
    // variant imports the default-marker arms Step 4 generates and has a
    // catch-all; the second imports the peek-byte arms of the catalog (Step 2)
    // and has none. This crate's `gated-arm` feature decides whether their
    // gated arms are compiled, and `forge_feature_gated_arm.rs` decodes the
    // same frames in either build.
    generate_stripped_fixtures(
        &mut generations,
        &[
            "codec_feature_gated_arm",
            "codec_feature_gated_arm_no_catch_all",
            "codec_gated_held_a",
            "codec_gated_held_b",
            "codec_feature_gated_arm_held",
        ],
        &source_fixtures,
        &out_dir,
        &options,
    );

    // A payload laid out by a marker entry its chain knows only in a build with
    // a feature (docs/adr/0229, D8, amendment of 2026-12-17), over the
    // catalog's `codec_zenoh_ext_entry` and `codec_chain_has_marker_slice`
    // (Step 2). This crate's `gated-known` feature decides whether the chain
    // knows the marker, and `forge_chain_gated_marker.rs` reads the same
    // frames in either build.
    generate_stripped_fixtures(
        &mut generations,
        &["codec_chain_has_gated_marker"],
        &source_fixtures,
        &out_dir,
        &options,
    );

    // A chain that writes the identities it keeps from fields of their own
    // (docs/adr/0180, amendment of 2026-12-18), over the catalog's
    // `codec_zenoh_ext_entry` and `codec_zenoh_value_entry` (Step 2): with
    // the entries after them as its list, with no list, a twin that holds the
    // chain as its list, and the value of a query written after no marker.
    // `forge_chain_kept.rs` holds each to the frames of the twin.
    generate_stripped_fixtures(
        &mut generations,
        &[
            "codec_chain_kept",
            "codec_chain_kept_listed",
            "codec_chain_kept_unlisted",
            "codec_chain_kept_query",
        ],
        &source_fixtures,
        &out_dir,
        &options,
    );

    // Step 7b''': an arm a build without its feature crosses (docs/adr/0072,
    // amendment of 2026-12-15): the query arm and the catch-all of a request
    // whose put arm every build reads, the query's extensions the catalog's
    // `codec_zenoh_ext_entry` (Step 2). This crate's `crossed-arm` feature
    // decides whether the query is compiled, and `forge_crossed_arm.rs`
    // reads the same frames in either build. The request's crossing is
    // printed here, a function per routine of its program, and the program's
    // words read by the runtime's interpreter in `crossed_table`, which
    // `forge_crossed_arm_by_table.rs` reads (section H of the amendment).
    generate_stripped_fixtures(
        &mut generations,
        &[
            "codec_crossed_put",
            "codec_crossed_query",
            "codec_crossed_request",
        ],
        &source_fixtures,
        &out_dir,
        &Arc::new(ForgeCompileOptions {
            cross_lowering: CrossLowering::Printed,
            ..ForgeCompileOptions::clone(&options)
        }),
    );
    let crossed_table = Path::new(&out_dir).join("crossed_table");
    std::fs::create_dir_all(&crossed_table)
        .unwrap_or_else(|e| panic!("create {}: {e}", crossed_table.display()));
    generate_stripped_fixtures(
        &mut generations,
        &["codec_crossed_request"],
        &source_fixtures,
        &crossed_table.display().to_string(),
        &Arc::new(ForgeCompileOptions {
            cross_lowering: CrossLowering::Table,
            ..ForgeCompileOptions::clone(&options)
        }),
    );

    // Step 7b'''': a writer that reads its source where it lies (docs/adr/0232).
    // Each document is the catalog's (Step 2) stating `sce:source="in-place"`
    // on its root and nothing else, so the twin is the same codec read from a
    // consumer's value where it lies: a variant with an arm entry and a
    // catch-all (`codec_zenoh_push_body` over its two arms), and a chain
    // placed by identity (`codec_chain_placed` over its entry).
    // `forge_in_place_writer.rs` holds each twin's bytes and counts to the
    // catalog's.
    generate_in_place_twins(
        &mut generations,
        &[
            "codec_zenoh_put",
            "codec_zenoh_del",
            "codec_zenoh_push_body",
            "codec_chain_admit_entry",
            "codec_chain_placed",
        ],
        &resource_dir,
        &out_dir,
        &options,
    );

    // Step 7b'': a gated arm compiled under a build feature (docs/adr/0201):
    // the sliced arm of a ZBuf body, whose slices are the catalog's
    // `codec_zenoh_value_slice` (Step 2). The same `gated-arm` feature decides
    // whether the arm is compiled, and `forge_feature_gated_group.rs` decodes
    // the same frames in either build.
    generate_stripped_fixtures(
        &mut generations,
        &["codec_feature_gated_zbuf"],
        &source_fixtures,
        &out_dir,
        &options,
    );

    // Step 7b': a chain inside a body a length bounds (docs/adr/0130). The body
    // is the catalog's `codec_tlv_chain_basic` (Step 2), whose chain is read
    // while bytes remain; `forge_chain_within_length.rs` reads the view with a
    // chain hook and holds the hook to every entry of that chain.
    generate_stripped_fixtures(
        &mut generations,
        &["codec_chain_within_length"],
        &source_fixtures,
        &out_dir,
        &options,
    );

    // Step 7c: a CBOR map whose entries hold a bounded list of records
    // (docs/adr/0085, Landing order step 3a). The codec and the event schema of its
    // record are `sce-build`'s fixtures, which no generated tree hashes. The codec
    // holds each record in the payload type of the schema's own unit, which it
    // names through `use super::cbor_causal_entry;`, so the schema is generated
    // beside it and `forge_cbor_record_list.rs` includes both as sibling modules
    // and holds the codec to its bytes and its refusals.
    let record_list_fixtures = Path::new(&manifest_dir)
        .join("../../../sce-build/tests/fixtures/cbor_codec")
        .canonicalize()
        .expect("canonicalize sce-build/tests/fixtures/cbor_codec");
    println!("cargo:rerun-if-changed={}", record_list_fixtures.display());
    generate_stripped_fixtures(
        &mut generations,
        &["cbor_causal_entry", "codec_cbor_record_list"],
        &record_list_fixtures,
        &out_dir,
        &options,
    );

    // A record whose byte string and whose record may each be absent
    // (docs/adr/0055), from the same fixtures: the units of its schema and of
    // the record it holds, and the CBOR codec that writes it, which
    // `forge_cbor_sealed.rs` includes as sibling modules and holds to the bytes
    // that tell an absent byte string from an empty one.
    generate_stripped_fixtures(
        &mut generations,
        &["cbor_sealed_spot", "cbor_sealed_entry", "codec_cbor_sealed"],
        &record_list_fixtures,
        &out_dir,
        &options,
    );

    // Step 7c': a CBOR map of an entry of every constructor of the language
    // (docs/adr/0101, Landing order step 4a, "Conformance" item 1). The codec and
    // the enums, records and union it reaches are the corpus's own documents,
    // which no generated tree hashes. The codec names each of them through
    // `use super::<module>;`, so all are generated beside it, and
    // `forge_cbor_composed.rs` includes them as sibling modules and holds the
    // codec to the corpus's cases, variants and rejects.
    let composed_fixtures = Path::new(&manifest_dir)
        .join("../../../tests/forge/conformance/codec_cbor_composed")
        .canonicalize()
        .expect("canonicalize tests/forge/conformance/codec_cbor_composed");
    println!("cargo:rerun-if-changed={}", composed_fixtures.display());
    generate_stripped_fixtures(
        &mut generations,
        &[
            "cbor_composed_level",
            "cbor_composed_color",
            "cbor_composed_code",
            "cbor_composed_point",
            "cbor_composed_reading",
            "cbor_composed_revised",
            "cbor_composed_card",
            "cbor_composed_batch",
            "cbor_composed_kind",
            "cbor_composed_choice",
            "codec_cbor_composed",
        ],
        &composed_fixtures,
        &out_dir,
        &options,
    );

    // Step 7c'': the printed codecs of the records a COSE operation signs by
    // name (docs/adr/0109, D9), each a map of its record under key 0, which
    // `forge_cbor_payload_record.rs` holds byte for byte to the runtime's
    // record codec (`codec_cbor_payload_record` of the corpus). The note is
    // the static datamodel fixtures' own schema, generated beside the codec
    // that names it through `use super::schema_cose_note;`.
    generate_stripped_fixtures(
        &mut generations,
        &[
            "cbor_payload_leaves",
            "codec_cbor_payload_leaves",
            "codec_cbor_payload_note",
        ],
        &composed_fixtures,
        &out_dir,
        &options,
    );
    let static_fixtures = Path::new(&manifest_dir)
        .join("../../../sce-build/tests/fixtures/static_datamodel")
        .canonicalize()
        .expect("canonicalize sce-build/tests/fixtures/static_datamodel");
    generate_stripped_fixtures(
        &mut generations,
        &["schema_cose_note"],
        &static_fixtures,
        &out_dir,
        &options,
    );

    // Step 7d: the CBOR codecs the pin of docs/adr/0101 step 0 captures
    // (tests/forge/cbor_pin), with every document they import, into a
    // directory of their own, where `forge_cbor_pin.rs` includes them as
    // sibling modules. Only for the `cbor-pin` feature, which that test
    // requires and nothing else enables: the capture asks for it
    // (scripts/capture_cbor_pin.sh).
    if std::env::var_os("CARGO_FEATURE_CBOR_PIN").is_some() {
        generate_cbor_pin_documents(&mut generations, &manifest_dir, &out_dir, &options);
    }

    // Step 8: broadcast-log kind (ADR 0062). The generator's output for a log is a
    // module that names the runtime's log over the element codec's struct and
    // stores the element's wire bytes; until it is compiled, nothing shows that
    // the names it writes are the names the runtime has, or that the bytes it
    // packs read back. Unlike the queue's, a log is generated from its document
    // SET, because a slot is sized from the element document's largest encoded
    // size, which only the set compile reads. The second log's retention is a
    // deploy key, resolved against `BROADCAST_LOG_DEPLOY`.
    let in_resources = |name: &str| resource_dir.join(format!("{name}.scxml"));
    generate_broadcast_log_set(
        &mut generations,
        &[
            "broadcast_log_conformance_event",
            "broadcast_log_conformance_record",
            "broadcast_log_conformance_literal",
            "broadcast_log_conformance_deployed",
        ]
        .map(in_resources),
        BROADCAST_LOG_DEPLOY,
        &out_dir,
    );
    // The same kind for a target without 64-bit atomics, which the runtime gives a
    // narrow row: a 32-bit stamp that wraps. The deploy names the target, so the
    // generator chooses the row from it, and states the pause the design relies on,
    // which the narrow stamp is judged against. Two sets, one for each way the row
    // hands out its one publisher: a target with compare-and-swap (the swap or
    // `split`) and one with loads and stores only (`split`). Both compile here, on
    // the host, because the narrow row's width is a parameter and not a target cfg.
    // Their documents are this crate's own, beside the element they store, which
    // is the resources' (the source hash of a tree generated from the resources
    // reads every document there, and these are not its).
    let element = in_resources("broadcast_log_conformance_event");
    generate_broadcast_log_set(
        &mut generations,
        &[
            element.clone(),
            source_fixtures.join("broadcast_log_conformance_narrow.scxml"),
        ],
        BROADCAST_LOG_NARROW_DEPLOY,
        &out_dir,
    );
    generate_broadcast_log_set(
        &mut generations,
        &[
            element,
            source_fixtures.join("broadcast_log_conformance_ownership.scxml"),
        ],
        BROADCAST_LOG_OWNERSHIP_DEPLOY,
        &out_dir,
    );
    // Logs over elements whose codec asks its caller for what its wire form does not
    // carry (ADR 0062, "Caller inputs are part of the element"): one flag input,
    // and a variant whose tag the caller gives. The log stores each in a context
    // word of the entry, so these compile the typed `publish` and `read` that carry
    // them and show a reader gets back what the publisher gave. Their documents are
    // shared by every backend's conformance lane, so they are in
    // `tests/forge/conformance/broadcast_log_context/` and not in the resources (the
    // source hash of a tree generated from the resources reads every document there).
    let context_fixtures = Path::new(&manifest_dir)
        .join("../../../tests/forge/conformance/broadcast_log_context")
        .canonicalize()
        .expect("canonicalize tests/forge/conformance/broadcast_log_context");
    println!("cargo:rerun-if-changed={}", context_fixtures.display());
    generate_broadcast_log_set(
        &mut generations,
        &[
            "broadcast_log_conformance_flagged_event",
            "broadcast_log_conformance_flagged",
        ]
        .map(|name| context_fixtures.join(format!("{name}.scxml"))),
        BROADCAST_LOG_DEPLOY,
        &out_dir,
    );
    generate_broadcast_log_set(
        &mut generations,
        &[
            "broadcast_log_conformance_choice_small",
            "broadcast_log_conformance_choice_large",
            "broadcast_log_conformance_choice",
            "broadcast_log_conformance_chosen",
        ]
        .map(|name| context_fixtures.join(format!("{name}.scxml"))),
        BROADCAST_LOG_DEPLOY,
        &out_dir,
    );
    // A log over an element that is a CBOR map with a string and a byte string, each
    // stating its bound (ADR 0062). The map decodes them to views of the buffer a
    // read decodes from, so the log stores the bytes and hands back the map's owned
    // form, which this compiles and uses. The documents are in
    // `tests/forge/conformance/broadcast_log_text/` and not in the resources, whose
    // documents the generated trees' source hash reads.
    let text_fixtures = Path::new(&manifest_dir)
        .join("../../../tests/forge/conformance/broadcast_log_text")
        .canonicalize()
        .expect("canonicalize tests/forge/conformance/broadcast_log_text");
    println!("cargo:rerun-if-changed={}", text_fixtures.display());
    generate_broadcast_log_set(
        &mut generations,
        &[
            "broadcast_log_conformance_text_event",
            "broadcast_log_conformance_text",
        ]
        .map(|name| text_fixtures.join(format!("{name}.scxml"))),
        BROADCAST_LOG_DEPLOY,
        &out_dir,
    );

    // Step 9: a link that carries the events it declares (docs/adr/0106, #142).
    // The generator's link names the framer and the codecs its rows encode by,
    // and the transmit pool, as sibling modules, and calls their decode, encode
    // and slot functions; until it is compiled, nothing shows those are the
    // names the codecs and the pool have. `forge_link_events.rs` includes each
    // as a sibling module and drives `pump` and `send` over a driver whose wire
    // loops back. `link_events_session` decodes the values of its rows by codecs
    // of their own behind the framer's bytes (docs/adr/0111, D1).
    // `link_events_stream`, `link_events_counted`, `link_events_header` and
    // `link_events_judged` read a stream by the length their framer's header
    // states (docs/adr/0111, amendment of 2026-12-07), one for each way a header
    // can or cannot lose where frames start. `link_events_audited` names the
    // event its refusals are posted as, which the machine of Step 16 takes.
    // `link_events_blocking` and `link_events_stream_blocking` declare
    // `block`, a policy of the C11 lane's bounded inbox, which a Rust link is
    // written past (docs/adr/0111, D2, as amended 2026-12-08), and
    // `link_events_signalling` declares `signal-event`, whose event the
    // machine of Step 17 holds. `link_events_spoken` and
    // `link_events_spoken_pooled` are the links the machine of Step 19 sends
    // over, and `link_events_talked` the one the machine of Step 20 both hears
    // and speaks over. `link_events_gathered` and `link_events_gathered_datagram`
    // receive into the pool `link_events_rx_pool`, a slot for each frame, which
    // is lent to the frame's events (docs/adr/0111, D2 and D4, amendment of
    // 2026-12-08), and so do `link_events_gathered_notes`, whose notes the
    // machine of Step 22 views in their slots, `link_events_talked`, whose
    // frames the machine of Step 20 is handed in theirs, and
    // `link_events_carried`, which frames by a header of four numbers alone and
    // whose byte strings the machine of Step 23 hands its host where they lie.
    // The documents are shared with the C11 arm, in
    // `tests/forge/conformance/link_events/`.
    let link_fixtures = Path::new(&manifest_dir)
        .join("../../../tests/forge/conformance/link_events")
        .canonicalize()
        .expect("canonicalize tests/forge/conformance/link_events");
    println!("cargo:rerun-if-changed={}", link_fixtures.display());
    generate_stripped_fixtures(
        &mut generations,
        &[
            "link_events_frame",
            "link_events_query",
            "link_events_tx_pool",
            "link_events_pooled",
            "link_events_direct",
            "link_events_batching",
            "link_events_item",
            "link_events_batch",
            "link_events_greeting",
            "link_events_session",
            "link_events_audited",
            "link_events_blocking",
            "link_events_signalling",
            "link_events_note",
            "link_events_noted",
            "stream_header_frame",
            "stream_header_message",
            "link_events_stream",
            "link_events_counted",
            "link_events_header",
            "link_events_kind",
            "link_events_kinded_frame",
            "link_events_judged",
            "link_events_stream_blocking",
            "link_events_rx_pool",
            "link_events_gathered",
            "link_events_gathered_datagram",
            "link_events_gathered_notes",
            "link_events_spoken",
            "link_events_spoken_pooled",
            "link_events_turn",
            "link_events_turn_frame",
            "link_events_talked",
            "link_events_carried_head",
            "link_events_carried_can",
            "link_events_carried_data",
            "link_events_carried",
            "link_events_copied",
            "link_events_kept",
        ],
        &link_fixtures,
        &out_dir,
        &options,
    );

    // Step 10: the buffer-pool kind's lending contract (docs/adr/0111 D4). An
    // owner's pool and a shared one, whose books differ in every transition;
    // `forge_buffer_pool.rs` runs `pool_contract.json` beside them against
    // each pool's lending type, and holds each pool over its own storage to
    // its layout. The documents and the contract are shared with the C11 arm,
    // in `tests/forge/conformance/buffer_pool/`.
    let pool_fixtures = Path::new(&manifest_dir)
        .join("../../../tests/forge/conformance/buffer_pool")
        .canonicalize()
        .expect("canonicalize tests/forge/conformance/buffer_pool");
    println!("cargo:rerun-if-changed={}", pool_fixtures.display());
    generate_stripped_fixtures(
        &mut generations,
        &["pool_conformance_owner", "pool_conformance_shared"],
        &pool_fixtures,
        &out_dir,
        &options,
    );

    // Step 11: the maintained circuit of a view (docs/adr/0151, steps 5 and 8
    // of its order of work). Views of `sce-build/tests/fixtures/view/`, the board
    // of D1 lifted over its viewers and the document of relations it reads among
    // them, and every record they read and write, each a sibling module a
    // circuit names through `super::`; `forge_view.rs` holds each circuit's
    // value to the reference evaluator after every change. They go to `OUT_DIR/view`,
    // apart from the catalog's fixtures, some of which carry the same names.
    let view_fixtures = Path::new(&manifest_dir)
        .join("../../../sce-build/tests/fixtures/view")
        .canonicalize()
        .expect("canonicalize sce-build/tests/fixtures/view");
    println!("cargo:rerun-if-changed={}", view_fixtures.display());
    let view_dir = Path::new(&out_dir).join("view");
    std::fs::create_dir_all(&view_dir)
        .unwrap_or_else(|e| panic!("create {}: {e}", view_dir.display()));
    generate_stripped_fixtures(
        &mut generations,
        VIEW_DOCUMENTS,
        &view_fixtures,
        view_dir.to_str().expect("OUT_DIR is UTF-8"),
        &Arc::default(),
    );
    // A machine that keeps JSON objects of no schema in the records of a map, and
    // holds a view of it (docs/adr/0163, "Amendment (2026-12-27)");
    // `forge_view_json_object.rs` runs it.
    let view_templates = template_base.join(Language::Rust.template_subdir());
    generate_statechart_module(
        &mut generations,
        "asset_desk",
        &view_fixtures,
        &view_templates,
        view_dir.to_str().expect("OUT_DIR is UTF-8"),
    );

    // Step 12: the door of the handles a host holds of what a machine keeps
    // for it (docs/adr/0111, D3, as amended 2026-12-05). A statechart of
    // `tests/forge/conformance/link_events/` keeps the subscribers of its
    // host's peers, and `forge_link_events.rs` runs each subscriber's outputs
    // as frames over the link of Step 9: the host takes its handles from the
    // machine's door, ends them by saying so or drops them, and the machine
    // counts each end it is told. The document is shared with the C11 arm
    // (`backends/c/tests/integration/test_a_host_handle_ends_by_saying_so.c`).
    let rust_templates = template_base.join(Language::Rust.template_subdir());
    println!("cargo:rerun-if-changed={}", rust_templates.display());
    generate_statechart_module(
        &mut generations,
        "link_events_subscribers",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 13: a machine that dials the links it imports (docs/adr/0111, D1,
    // as amended 2026-12-06). `link_events_dialer` asks for instances of the
    // stream `link_events_dialed` and the datagram link
    // `link_events_datagram`, and `forge_link_dials.rs` answers each dial as
    // its host: it completes, fails or lets pass the deadline of each, opens
    // and closes instances of its own, and saves and restores the machine.
    // The C11 machine of the same document is driven the same way by
    // backends/c/tests/integration/test_a_machine_dials_the_links_it_imports.c.
    generate_statechart_module(
        &mut generations,
        "link_events_dialer",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 14: a machine that receives the events its link's rows raise
    // (docs/adr/0111, D2, as amended 2026-12-07). `link_events_sessions`
    // imports the link `link_events_session` of Step 9, whose module and
    // framer's its coupling names by the sibling convention, and
    // `forge_link_events.rs` pumps frames over the loopback into it: under
    // the drive, each event processed in the pump's call, and off it, posted
    // into the engine's inbox.
    generate_statechart_module(
        &mut generations,
        "link_events_sessions",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 15: a machine whose link's row carries a text and a byte string
    // (docs/adr/0124, as amended 2026-12-07). `link_events_notes` imports the
    // link `link_events_noted` of Step 9 and reads each note in its borrowed
    // form, the name and the tag slices of the slot the pump decoded the frame
    // in; `forge_link_events.rs` holds what it keeps of them past the slot.
    generate_statechart_module(
        &mut generations,
        "link_events_notes",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 15, the host's side: two machines that hand their host what a row
    // carries (docs/adr/0124, amendment of 2026-12-08, "a host action's
    // argument reads the record its event carries"). `link_events_relay`
    // imports the link `link_events_session` of Step 9 and hands its host an
    // item's sequence number and the message id of its frame;
    // `link_events_teller` imports `link_events_noted` and hands its host a
    // note's name and tag, lent for the call, and the two values of the handle
    // the note came in on. `forge_link_events.rs` drives each on the host its
    // own text records its calls with.
    for machine in ["link_events_relay", "link_events_teller"] {
        generate_statechart_module(
            &mut generations,
            machine,
            &link_fixtures,
            &rust_templates,
            &out_dir,
        );
    }

    // Step 16: a machine that is told what its link refused (docs/adr/0111,
    // D2, as amended 2026-12-08). `link_events_auditor` imports the link
    // `link_events_audited` of Step 9, which names the event its refusals are
    // posted as, and `forge_link_events.rs` hands it each refusal of the
    // link's pump through its coupling: where the frame was refused and why,
    // each a value of the machine's own enum, and the framer's value where
    // the framer read it.
    generate_statechart_module(
        &mut generations,
        "link_events_auditor",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 17: a machine whose link signals its backpressure (docs/adr/0111,
    // D2, as amended 2026-12-08). `link_events_signalled` imports the link
    // `link_events_signalling` of Step 9, which names the event a machine is
    // told by of the events its inbox had no room for. The machine holds the
    // event's type and a transition on it; the inbox `forge_link_events.rs`
    // posts into has no bound, so it takes every event and the machine is
    // never told one was lost.
    generate_statechart_module(
        &mut generations,
        "link_events_signalled",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 18: a machine whose link names the listeners its host accepts
    // instances on (docs/adr/0111, D1, as amended 2026-12-08).
    // `link_events_server` imports the stream `link_events_served`, which names
    // two, and `forge_link_dials.rs` accepts an instance on each as its host:
    // the machine reads the listener each came in on from the event of its
    // open, and a dial's completion names none. The C11 machine of the same
    // document is driven the same way by
    // backends/c/tests/integration/test_a_machine_reads_the_listener_an_instance_came_in_on.c.
    generate_statechart_module(
        &mut generations,
        "link_events_server",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 19: a machine that sends over the links it imports (docs/adr/0111,
    // D3, as amended 2026-12-08). `link_events_speaker` imports
    // `link_events_spoken` and `link_events_spoken_pooled` of Step 9 and
    // hands an instance of each one value of a row with
    // `<send type="sce:link">`; `forge_link_sends.rs` registers a sender of
    // each as its host, which hands the value to the instance's own `send`,
    // and reads what a send that fails raises.
    generate_statechart_module(
        &mut generations,
        "link_events_speaker",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 20: a machine that talks to itself (docs/adr/0111, D2 and D3, order
    // step 5). `link_events_talker` imports `link_events_talked` of Step 9,
    // sends a turn over an instance of it and answers each turn it hears;
    // `forge_link_loopback.rs` stands the instances on a wire that brings
    // back what they send, pumping each over the link's receive pool, so the
    // receive coupling and the send hold each other end to end, and records
    // the run its trace port tells, which the C11 machine of the same document
    // is held to
    // (backends/c/tests/integration/test_a_machine_talks_to_itself_over_a_loopback_link.c,
    // sce-build/tests/a_machine_talks_to_itself_the_same_in_every_lane.rs).
    generate_statechart_module(
        &mut generations,
        "link_events_talker",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 20, a server's side: a machine that keeps each instance of its link
    // alive (docs/adr/0111, amendment of 2026-12-14). `link_events_keepalive`
    // imports `link_events_kept` of Step 9, whose host accepts instances on
    // two listeners, and the schema of its timer, whose field holds a handle
    // of that link; `forge_link_keepalive.rs` accepts instances as its host,
    // lets each timer come due on the host's clock and closes an instance, so
    // the send its timer makes then fails the table's check and the timer is
    // not armed again. A failed send and a request of message id 3 ask the
    // host to close instances (`<sce:link-close>`, D3, as amended 2026-12-14),
    // which the test's dialer records and completes.
    generate_statechart_module(
        &mut generations,
        "link_events_keepalive",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 21: the statements over a graph (docs/adr/0165, step 5 of its order
    // of work), over generated machines. `graph_cases_integer` and
    // `graph_cases_text` of `tests/forge/conformance/graph_machines/` are the
    // machines `forge_graph.rs` replays the cases of `graph_cases.json`
    // through, one for each kind of key a statechart builds the tables of, and
    // `graph_acl` keeps the memberships `sce:std/acl/acl_membership` walks as
    // a graph, which the same test holds the algorithm's answer to. Machines of
    // the Rust lane alone, the lane that lowers a graph.
    let graph_fixtures = Path::new(&manifest_dir)
        .join("../../../tests/forge/conformance/graph_machines")
        .canonicalize()
        .expect("canonicalize tests/forge/conformance/graph_machines");
    println!("cargo:rerun-if-changed={}", graph_fixtures.display());
    // The records the machines' tables hold are held in the types their units
    // declare (docs/adr/0108, D6 item 4), which a machine names as sibling
    // modules through `super::`: each link and each entry of the one table
    // that is vertices and arcs at once. The membership `graph_acl` holds is
    // the catalog's `acl_edge`, which Steps 1-2 wrote.
    generate_stripped_fixtures(
        &mut generations,
        &[
            "graph_cases_integer_link",
            "graph_cases_integer_up",
            "graph_cases_text_link",
            "graph_cases_text_up",
        ],
        &graph_fixtures,
        &out_dir,
        &Arc::default(),
    );
    for machine in ["graph_cases_integer", "graph_cases_text", "graph_acl"] {
        generate_statechart_module(
            &mut generations,
            machine,
            &graph_fixtures,
            &rust_templates,
            &out_dir,
        );
    }

    // Step 22: a machine whose posted events hold the slot of their frame
    // (docs/adr/0111, D4, as amended 2026-12-09). `link_events_keeper` imports
    // `link_events_gathered_notes` of Step 9, which receives into the shared
    // pool `link_events_rx_pool`; its post is handed the pool and the index of
    // the frame's slot, and the record it queues views the note's name and tag
    // where they lie. `forge_link_events.rs` holds the slot to the life of
    // those views.
    generate_statechart_module(
        &mut generations,
        "link_events_keeper",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 23: a machine whose duties are lent the byte strings its posted
    // events view in their slots (docs/adr/0111, D4, as amended 2026-12-09;
    // docs/adr/0124, amendment of 2026-12-08). `link_events_carrier` imports
    // `link_events_carried` of Step 9, which frames by a header of four
    // numbers alone and receives into the shared pool `link_events_rx_pool`;
    // two of its rows decode a payload that ends in a byte string, one bounded
    // at 262140 bytes, and the machine hands each to a duty of its host.
    // `forge_link_events.rs` holds the duty's bytes to the slot the wire wrote
    // them in.
    generate_statechart_module(
        &mut generations,
        "link_events_carrier",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 24: the same machine over the same link receiving into no pool
    // (docs/adr/0111, D2, amendment of 2026-12-09, "A copy holds the bytes it
    // has"). `link_events_copier` imports `link_events_copied` of Step 9, whose
    // user data is bounded at 262140 bytes; its post copies each byte string
    // onto the heap, so none of its events holds an array of that bound, and
    // it keeps the user data in a variable of the whole bound, written where
    // the variable stands (docs/adr/0175, D10).
    // `a_machine_receives_a_row_far_larger_than_its_stack.rs` runs it on a
    // stack far smaller than the bound.
    generate_statechart_module(
        &mut generations,
        "link_events_copier",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 25: the machine of Step 24 with a child it forwards every event to
    // (docs/adr/0111, D2, amendment of 2026-12-09, "A machine that reads
    // text"). `link_events_forwarder` imports `link_events_copied` of Step 9
    // and starts a child with autoforward, so its own readers read the text of
    // every event: each row is posted and processed with that text, and a row
    // handed to it as text alone is lifted out of it, onto the heap. The child
    // is written beside it (`generate_statechart_module`).
    // `a_machine_that_reads_the_wire_receives_a_row_far_larger_than_its_stack.rs`
    // runs it on a stack far smaller than the bound.
    generate_statechart_module(
        &mut generations,
        "link_events_forwarder",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 26: the shape of a deployment's server over a byte stream, whose
    // stack one event takes is measured (docs/adr/0111, amendment of
    // 2026-12-09, "the stack one event takes, measured"). `stream_peer_link`
    // frames a TCP stream by its eight-byte header's length and receives into
    // no pool; its bulk row's body is bounded at 262140 bytes. The machine
    // `stream_peer_server` imports it and hands each segment and each body to
    // a duty of its host. `one_event_stays_within_its_stack_bound.rs` measures
    // a step and a pump's call of each of its rows, and of the rows of
    // `link_events_carrier` of Step 23.
    generate_stripped_fixtures(
        &mut generations,
        &[
            "stream_peer_header",
            "stream_peer_short",
            "stream_peer_bulk",
            "stream_peer_link",
        ],
        &link_fixtures,
        &out_dir,
        &options,
    );
    generate_statechart_module(
        &mut generations,
        "stream_peer_server",
        &link_fixtures,
        &rust_templates,
        &out_dir,
    );

    // Step 27: a slot lent on (docs/adr/0111, D7). `link_events_lender`
    // imports `link_events_carried`, which receives into the shared pool
    // `link_events_rx_pool`, and lends the user data of each frame it serves
    // to its host's duty as the view of the frame's slot; `link_events_gate`
    // imports no link, and is lent such a view by its host through the schema
    // `link_events_gate_request`, whose body says `sce:lent="true"`, and lends
    // it on to a duty of its own. `forge_link_events.rs` hands the view from
    // the one machine's host to the other's and holds every slot to the pool's
    // book.
    for machine in ["link_events_lender", "link_events_gate"] {
        generate_statechart_module(
            &mut generations,
            machine,
            &link_fixtures,
            &rust_templates,
            &out_dir,
        );
    }

    // Every generation the steps above asked for, side by side on the slots
    // Cargo's jobserver gives, and what they made written in the order they
    // were asked for: of two that make one file, the later one's stands.
    let made = jobs
        .in_order(&generations, |generate| Ok::<_, std::io::Error>(generate()))
        .unwrap_or_else(|e| panic!("run the generations of this script: {e}"));
    let mut sweeps: Vec<SourceSweep> = Vec::new();
    let mut codec_modules: Vec<String> = Vec::new();
    // The modules of both forms by name, and the codecs whose value states its
    // layout in the table form.
    let mut form_codes: BTreeMap<String, String> = BTreeMap::new();
    let mut laid_out: BTreeSet<String> = BTreeSet::new();
    // The bodies each form's codecs share, which the form's module of shared
    // bodies holds beside its codec modules (docs/adr/0225, D6).
    let mut form_shared: BTreeMap<&str, Vec<SharedItem>> = BTreeMap::new();
    for generated in made {
        for path in &generated.watched {
            println!("cargo:rerun-if-changed={}", path.display());
        }
        for (target, code) in &generated.files {
            write_file(target, code);
        }
        let Some(fixture) = generated.fixture else {
            continue;
        };
        sweeps.extend(fixture.sweep);
        codec_modules.extend(fixture.modules);
        for GeneratedForm {
            form,
            shared,
            modules,
        } in fixture.forms
        {
            form_shared.entry(form).or_default().extend(shared);
            for (target, stem, code) in modules {
                write_file(&target, &code);
                if form == "tables" && code.contains(TABLE_IMPL) {
                    laid_out.insert(stem.clone());
                }
                form_codes.entry(stem).or_default().push_str(&code);
            }
        }
    }

    // Step 7: the sweeps of `forge_source_round_trip`, one for each codec of the
    // catalog whose generated file holds a source interface (docs/adr/0058),
    // gathered from Step 2: a codec whose shape the round trip holds is one the
    // catalog lists, with its byte cases (docs/adr/0081 §5).
    codec_modules.sort();
    codec_modules.dedup();
    write_source_sweeps(&out_dir, &codec_modules, &sweeps);
    // Step 2b output: each form's module of the bodies its codecs share
    // (docs/adr/0225, D6), a module of the form whichever codec names it; the
    // two forms' trees; and one line for each codec the table form lays out,
    // of those the sweeps drive.
    for (form, form_options) in &table_form_options {
        let items = form_shared.remove(form).unwrap_or_default();
        let module = sce_build::compile_rust_shared_bodies(&items, form_options)
            .unwrap_or_else(|e| panic!("the shared bodies of the {form} form print: {e}"));
        let code: String = module.files.into_iter().map(|(_, text)| text).collect();
        let stem = sce_build::forge::shared_bodies::MODULE;
        form_codes
            .entry(stem.to_string())
            .or_default()
            .push_str(&code);
        let target = table_forms_dir
            .join(form)
            .join(sce_build::forge::shared_bodies::file_name());
        write_file(&target, &strip_inner_doc(&code));
    }
    write_table_forms(&table_forms_dir, &sweeps, &laid_out, &form_codes);
}

/// Write `text` to `target`.
fn write_file(target: &Path, text: &str) {
    std::fs::write(target, text).unwrap_or_else(|e| panic!("write {}: {e}", target.display()));
}

/// The directory of `OUT_DIR` the two forms of docs/adr/0180, D8 are written to.
const TABLE_FORMS: &str = "table_forms";

/// The catalog's `fixture`: its Rust with `options`, for `out_dir`, and its two
/// forms with each of `form_options`, for a directory each
/// (docs/adr/0180, D8).
fn generate_fixture(
    fixture: &Fixture,
    resource_dir: &Path,
    out_dir: &Path,
    options: &ForgeCompileOptions,
    form_options: &[(&'static str, ForgeCompileOptions)],
) -> Generated {
    // Where the manifest says — `<name>.scxml` here, or a standard document it
    // names by `sce:std/...` — asked of the one answer every language's build
    // uses.
    let scxml_path = fixture.document_path(resource_dir);
    let base_dir = scxml_path
        .parent()
        .map_or_else(|| resource_dir.to_path_buf(), Path::to_path_buf);
    // A document the catalog names outside the resources (an algorithm of the
    // statechart fixtures, docs/adr/0108 step 7b) is an input of its own, which
    // the watch of the resources does not cover.
    let mut watched = Vec::new();
    if !sce_build::forge::stdlib::names_standard(&scxml_path) {
        watched.push(scxml_path.clone());
    }

    // Read + expand. Handing raw bytes to the compiler generates a fixture with
    // its templated nodes missing, and says nothing.
    //
    // The label is the one `FixtureDocument::label` gives: the compile gate of
    // `conformance.rs` compiles these same fixtures under it, and it names the
    // unit the compile writes, which the harness includes. Two producers of one
    // fixture must not disagree about what to call it.
    let loaded = load_forge_source(&scxml_path, &[])
        .unwrap_or_else(|e| panic!("expand {}: {e}", scxml_path.display()));

    // Template and XInclude targets are inputs to this build; without them a
    // fixture's template can be edited and the generated code stays stale with
    // nothing reporting it.
    watched.extend(loaded.deps.iter().cloned());

    // A fixture that gives its document arguments runs the instance they make
    // (docs/adr/0166, D6): they are in force for every compile of it, as
    // `generate` puts the command line's in force, and the unit the compile
    // writes is the one the fixture is named for.
    let document = fixture.document(resource_dir);
    let label = document
        .label(&fixture.name)
        .unwrap_or_else(|e| panic!("label of {}: {e}", fixture.name));
    let _arguments = document
        .scope()
        .unwrap_or_else(|e| panic!("arguments of {}: {e}", fixture.name));
    let output =
        compile_forge_with_imports(loaded.text(), label, Language::Rust, &base_dir, options)
            .unwrap_or_else(|e| panic!("sce-build codegen failed for {}: {e}", fixture.name));
    // The harness rendered in Step 3 includes the unit from this file.
    let included = conformance::rust_unit_file(&fixture.name);
    assert!(
        output
            .files
            .iter()
            .any(|(filename, _)| *filename == included),
        "the harness includes {included} for {}, and its compile writes {:?}",
        fixture.name,
        output
            .files
            .iter()
            .map(|(filename, _)| filename)
            .collect::<Vec<_>>()
    );

    // Step 2b: the same document in the two forms of docs/adr/0180, D8, each in
    // a directory of its own.
    let forms = form_options
        .iter()
        .map(|(form, form_options)| {
            let generated = compile_forge_with_imports(
                loaded.text(),
                label,
                Language::Rust,
                &base_dir,
                form_options,
            )
            .unwrap_or_else(|e| {
                panic!(
                    "sce-build codegen ({form}) failed for {}: {e}",
                    fixture.name
                )
            });
            let dir = out_dir.join(TABLE_FORMS).join(form);
            GeneratedForm {
                form,
                shared: generated.shared,
                modules: generated
                    .files
                    .iter()
                    .filter_map(|(filename, code)| {
                        let stem = module_of(filename)?.to_string();
                        Some((dir.join(filename), stem, strip_inner_doc(code)))
                    })
                    .collect(),
            }
        })
        .collect();

    // Step 7 input: a codec with a source interface is swept against its own
    // `encode`, from the frames its document holds as test vectors.
    let source_trait = format!(
        "pub trait {}Source",
        sce_build::filters::to_pascal_case(fixture.name.clone())
    );
    let has_source = output
        .files
        .iter()
        .any(|(_, code)| code.contains(&source_trait));
    let sweep = codec_sweep(&fixture.name, loaded.text())
        .filter(|sweep| has_source && sweep.plain)
        .map(|mut sweep| {
            (sweep.view, sweep.owned, sweep.value) = value_forms(&output.files, &fixture.name);
            sweep
        });

    Generated {
        watched,
        // The numerical-conformance harness `include!()`s each fixture inside a
        // parent `mod {}`, where a leading `#![doc = "SCE-MAP: ..."]` inner
        // attribute is illegal — strip it (same lossless treatment Step 4
        // applies; the trace info survives as the sibling `// SCE-MAP:` comment
        // line).
        files: output
            .files
            .iter()
            .map(|(filename, code)| (out_dir.join(filename), strip_inner_doc(code)))
            .collect(),
        fixture: Some(GeneratedFixture {
            sweep,
            // Every file the catalog generates is a module of the sweep, whatever
            // it is: a codec names the enums and the codecs it imports as
            // siblings.
            modules: output
                .files
                .iter()
                .filter_map(|(filename, _)| module_of(filename).map(str::to_string))
                .collect(),
            forms,
        }),
    }
}

/// The module the generated file `filename` is included as beside its
/// siblings. A codec's test sidecar is none: it is a test of its own and names
/// its codec by `use super::*`.
fn module_of(filename: &str) -> Option<&str> {
    filename
        .strip_suffix(".rs")
        .filter(|stem| !stem.ends_with("_test"))
}

/// Generate the statechart `name` of `dir` to Rust into
/// `OUT_DIR/<name>_machine.rs`, as the module `<name>_sm`: a generated
/// machine opens with inner attributes, which `include!` does not accept where
/// a test includes it but a module body does. Each child the document carries
/// (`<invoke><content>`) is a machine of its own, written beside it as the
/// module `<stem>_sm` the parent's machine reaches it by
/// (`super::<stem>_sm`), as a run of `generate` writes it beside the parent's.
///
/// Asked for here, and run with the others of `generations`.
fn generate_statechart_module(
    generations: &mut Vec<Generation>,
    name: &'static str,
    dir: &Path,
    template_dir: &Path,
    out_dir: &str,
) {
    let document = dir.join(format!("{name}.scxml"));
    let template_dir = template_dir.to_path_buf();
    let target = Path::new(out_dir).join(format!("{name}_machine.rs"));
    generations.push(Box::new(move || Generated {
        watched: Vec::new(),
        files: vec![(
            target.clone(),
            statechart_module(name, &document, &template_dir),
        )],
        fixture: None,
    }));
}

/// The text [`generate_statechart_module`] writes for the statechart `name`
/// at `document`.
fn statechart_module(name: &str, document: &Path, template_dir: &Path) -> String {
    let document = document.to_str().expect("a path of text");
    let mut model = SCXMLParser::new()
        .parse_file(document)
        .unwrap_or_else(|e| panic!("parse {document}: {e:?}"));
    analyzer::analyze(&mut model, document);
    // The host surfaces as every entry point declares them: none of the host's
    // own, so what is served is what SCE serves with no declaration, a dial of a
    // link among them (docs/adr/0111, D1).
    host_processor_analyzer::declare_host_surfaces(&mut model, &[], &[])
        .unwrap_or_else(|e| panic!("declare the host surfaces of {document}: {e}"));
    let output = emit_model_artifacts(
        &model,
        template_dir,
        name,
        document,
        Language::Rust,
        &ModelEmitOptions::default(),
    )
    .unwrap_or_else(|e| panic!("generate {document}: {e:?}"));
    let [(_, machine)] = output.files.as_slice() else {
        panic!(
            "a statechart writes one Rust file, {name} wrote {}",
            output.files.len()
        );
    };
    let mut modules = format!("pub mod {name}_sm {{\n{machine}\n}}\n");
    let children = emit_carried_children(
        &model,
        template_dir,
        &CarriedChildRun {
            document,
            language: Language::Rust,
            host_processor_types: &[],
            host_invoker_types: &[],
            digest: RunDigest::Unavailable("the build script of sce-forge-conformance"),
        },
        &model.name,
        &ModelEmitOptions::default(),
    )
    .unwrap_or_else(|e| panic!("generate the children of {document}: {e:?}"));
    for EmittedChild { child, output } in &children {
        let [(_, machine)] = output.files.as_slice() else {
            panic!(
                "a child writes one Rust file, {} of {name} wrote {}",
                child.stem,
                output.files.len()
            );
        };
        modules.push_str(&format!("pub mod {}_sm {{\n{machine}\n}}\n", child.stem));
    }
    modules
}

/// The documents of Step 11: the records first, then the views that read and
/// write them.
const VIEW_DOCUMENTS: &[&str] = &[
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
];

/// Frames a codec's document gives as its wire oracle in a comment, for a codec
/// that cannot carry test vectors (the grammar holds only always-present
/// fields), and whose frames a random draw does not reach: a length that must
/// match the body that follows it.
const DOCUMENTED_FRAMES: &[(&str, &[&[u8]])] = &[
    (
        "codec_zenoh_source_info_ext",
        &[&[0x04, 0x00, 0xAB, 0x2A, 0x07]],
    ),
    (
        "codec_tlv_chain_basic",
        &[&[0x01, 0x10, 0x03, 0x41, 0x42, 0x43, 0x20, 0x01, 0x58]],
    ),
    ("codec_repeat_basic", &[&[0x02, 0x00, 0x01, 0x00, 0x02]]),
    // A map with its four required entries (a 16-byte id, a text, a number and
    // a byte string), and the same with both optional entries (urgent, a
    // deadline) after them.
    (
        "codec_cbor_map",
        &[
            &[
                0xA4, 0x00, 0x50, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A,
                0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x01, 0x62, 0x61, 0x62, 0x03, 0x01, 0x05, 0x41, 0xAA,
            ],
            &[
                0xA6, 0x00, 0x50, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A,
                0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x01, 0x62, 0x61, 0x62, 0x03, 0x01, 0x05, 0x41, 0xAA,
                0x07, 0xF5, 0x0C, 0x18, 0x2A,
            ],
        ],
    ),
    // The mesh envelope: its six required entries (a 16-byte id, two texts, two
    // enum values and a byte string), and the same with a subject and a
    // deadline after them.
    (
        "envelope",
        &[
            &[
                0xA6, 0x00, 0x50, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A,
                0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x01, 0x62, 0x61, 0x62, 0x02, 0x62, 0x65, 0x76, 0x03,
                0x01, 0x04, 0x01, 0x05, 0x41, 0xAA,
            ],
            &[
                0xA8, 0x00, 0x50, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A,
                0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x01, 0x62, 0x61, 0x62, 0x02, 0x62, 0x65, 0x76, 0x03,
                0x01, 0x04, 0x01, 0x05, 0x41, 0xAA, 0x06, 0x61, 0x73, 0x0C, 0x18, 0x2A,
            ],
        ],
    ),
    // Components of content lines. Enums by the text of a variant, a list of
    // enum lines, lines that are records with a required and an optional
    // parameter, a TEXT with an escape.
    (
        "codec_content_line_enums",
        &[
            b"BEGIN:VEVENT\r\nUID:u1\r\nSTATUS:COMPLETED\r\nCLASS:PRIVATE\r\n\
              X-HISTORY:NEEDS-ACTION\r\nX-HISTORY:IN-PROCESS\r\n\
              ATTENDEE;ROLE=CHAIR;PARTSTAT=COMPLETED:mailto:a@x\r\n\
              ATTENDEE;ROLE=NON-PARTICIPANT:b\r\nX-STEP;NOTE=hi:IN-PROCESS\r\n\
              COMMENT:a\\, b\r\nEND:VEVENT\r\n",
        ],
    ),
    // Required and optional strings with parameters, a list of lines, numbers and
    // a boolean, a TEXT with an escape.
    (
        "codec_content_line_event",
        &[
            b"BEGIN:VEVENT\r\nUID:e1\r\nDTSTART;TZID=Asia/Seoul:20261008T090000\r\n\
              SUMMARY:Hello\\, world\r\nORGANIZER;CN=Kim:mailto:k@x\r\n\
              EXDATE:20261009\r\nEXDATE:20261010\r\nSEQUENCE:3\r\nPRIORITY:-2\r\n\
              X-ALL-DAY:TRUE\r\nEND:VEVENT\r\n",
        ],
    ),
    // Records with parameters, a record whose line holds a list of values with a
    // parameter, one line of a TEXT list with an escaped separator, and a list
    // cut at a semicolon.
    (
        "codec_content_line_records",
        &[
            b"BEGIN:VEVENT\r\nUID:r1\r\nATTENDEE;CN=Lee;ROLE=CHAIR:mailto:l@x\r\n\
              ATTENDEE;ROLE=OPT:m\r\nEXDATE;TZID=UTC:20261001,20261002\r\n\
              EXDATE:20261003\r\nCATEGORIES:a\\,b,c\r\nGEO:37.5;127.0\r\nEND:VEVENT\r\n",
        ],
    ),
    // Required lists: two lines, a list of values, and two records.
    (
        "codec_content_line_required_lists",
        &[
            b"BEGIN:VEVENT\r\nUID:u\r\nTAG:t1\r\nTAG:t2\r\nCATS:a,b\r\nREC;KIND=k:v1\r\n\
              REC:v2\r\nEND:VEVENT\r\n",
        ],
    ),
    // Texts and lists of no bound (docs/adr/0077 §7): a TEXT description, two
    // attendee records, one named, a line of categories and the two resources
    // the one stated bound allows.
    (
        "codec_content_line_open",
        &[
            b"BEGIN:VEVENT\r\nUID:o1\r\nDESCRIPTION:a\\, b\r\nATTENDEE;CN=Lee:mailto:l@x\r\n\
              ATTENDEE:mailto:m@x\r\nCATEGORIES:p,q,r\r\nRESOURCES:room\r\nRESOURCES:desk\r\n\
              END:VEVENT\r\n",
        ],
    ),
    // A chain a later field is gated on. The first frame holds an entry of kind
    // 7 and none of kind 9, so the priority and the checksum are on the wire;
    // the second is wide and holds a 9, so the checksum is not.
    (
        "codec_chain_has_tagged",
        &[
            &[0x00, 0x07, 0x00, 0x55, 0x11, 0x12, 0x34],
            &[0x01, 0x09, 0x01, 0xAA, 0x03, 0x00, 0xBB, 0x22],
        ],
    ),
    // Two lists of one count, the second gated: the first frame holds the links
    // alone, the second the links and as many weights (docs/adr/0065 §6 R5).
    (
        "codec_repeat_unconditional_count",
        &[
            &[0x00, 0x02, 0xCA, 0xFE, 0xBE, 0xEF],
            &[0x01, 0x02, 0xCA, 0xFE, 0xBE, 0xEF, 0x11, 0x11, 0x22, 0x22],
        ],
    ),
    // The marker extension (0x12) in the chain brings the slice count in place
    // of the payload; without the chain the payload is on the wire. The third
    // frame has the marker between two other extensions (0x92: the marker with
    // a successor), the place a value holds and writes back
    // (docs/adr/0065 §6 R6a).
    (
        "codec_chain_has_marker",
        &[
            &[0x80, 0x12, 0x00],
            &[0x00, 0x01, 0xAA],
            &[0x80, 0x81, 0x92, 0x03, 0x00],
        ],
    ),
    // An entry that follows the marker (0x4) has the long value; the others the
    // short one. The second frame has the entry's tag too.
    (
        "codec_chain_prev_carrier",
        &[
            &[0x00, 0x84, 0x11, 0x01, 0x22, 0x33],
            &[0x01, 0x84, 0x11, 0x77, 0x01, 0x22, 0x33, 0x77],
        ],
    ),
    // Two entries: the first says another follows, the second does not. The
    // second frame gives the first entry a body.
    (
        "codec_zenoh_ext_envelope",
        &[&[0x00, 0x80, 0x01], &[0x00, 0xA0, 0x05, 0x01]],
    ),
    // A text to the end of its frame, and the same text the rest of a body a
    // parent bounds by its size: a random draw seldom makes UTF-8, or a size
    // that matches the body after it (docs/adr/0099, amendment of 2026-12-17).
    (
        "codec_text_tail",
        &[
            &[0x01, 0x6F, 0x6B],
            &[0x02, 0x68, 0xC3, 0xA9, 0x6C, 0x6C, 0x6F],
            &[0x03],
        ],
    ),
    (
        "codec_text_tail_parent",
        &[&[0x03, 0x01, 0x6F, 0x6B, 0x7E], &[0x01, 0x03, 0x00]],
    ),
    // A frame at the least end of each range, and one inside each with a count
    // of two bytes of its VLE: a frame holds a value inside four ranges and two
    // byte strings of a byte other than zero, which a random draw seldom makes
    // (docs/adr/0100 §6).
    (
        "codec_value_constraints",
        &[
            &[0x01, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01],
            &[
                0x25, 0x12, 0x34, 0x32, 0x02, 0xAC, 0x02, 0x00, 0x07, 0x09, 0x00,
            ],
        ],
    ),
];

/// What `forge_source_round_trip` sweeps one codec with.
struct SourceSweep {
    /// The fixture's name, which is the module the codec is included as.
    name: String,
    /// The frames the document holds as test vectors: the seeds of the sweep.
    seeds: Vec<Vec<u8>>,
    /// Whether its `decode` and `encode` can be driven plainly: a codec that
    /// takes a flag-input or a tag from its caller is driven by its parent.
    plain: bool,
    /// Whether the codec has a view of its own (not the builder under another
    /// name), and an owned form: each is swept as a source of the same value.
    view: bool,
    owned: bool,
    /// Whether a chain of the codec states which entries it admits
    /// (docs/adr/0173 decision 5): its view is then read as an observer, as
    /// the eager decode reads, to be compared with it.
    admits: bool,
    /// The value type the sweep decodes into, relative to the codec's module:
    /// the codec's name at its default profile, or `{Name}In<Heap>` for a codec
    /// `Inline` does not hold, which has no default profile (docs/adr/0077 §7).
    value: String,
}

impl SourceSweep {
    /// The bytes a one-byte change of a seed is drawn from: the bytes the seeds
    /// hold, and the values a flag or a length takes at its edges.
    fn pool(&self) -> Vec<u8> {
        let mut pool: Vec<u8> = vec![0x00, 0x01, 0x02, 0x03, 0x80, 0x81, 0xff];
        for seed in &self.seeds {
            for &b in seed {
                if !pool.contains(&b) {
                    pool.push(b);
                }
            }
        }
        pool.sort_unstable();
        pool
    }

    /// The seeds as the literal of a `Vec<Vec<u8>>`'s entries.
    fn seeds_literal(&self) -> String {
        self.seeds
            .iter()
            .map(|s| format!("vec!{s:?}"))
            .collect::<Vec<String>>()
            .join(", ")
    }
}

/// The forms the generated `files` of the codec `name` hold: whether a view
/// type of its own and an owned type, and the value type a sweep names.
fn value_forms(files: &[(String, String)], name: &str) -> (bool, bool, String) {
    let ty = sce_build::filters::to_pascal_case(name.to_string());
    let (view, owned) = (
        format!("pub struct {ty}View"),
        format!("pub struct {ty}Owned"),
    );
    // The name is declared by itself, a struct or an alias, and not only as
    // the prefix of `{ty}In`, `{ty}Wire` or another item.
    let declares = |code: &str| {
        ["pub struct ", "pub type "].iter().any(|item| {
            [" ", "<", ";"]
                .iter()
                .any(|after| code.contains(&format!("{item}{ty}{after}")))
        })
    };
    let value = if files.iter().any(|(_, code)| declares(code)) {
        ty.clone()
    } else {
        format!("{ty}In<::sce_forge_runtime::codec::Heap>")
    };
    (
        files.iter().any(|(_, code)| code.contains(&view)),
        files.iter().any(|(_, code)| code.contains(&owned)),
        value,
    )
}

/// The sweep of the codec `name` read from `text`, or `None` when the document
/// is no codec.
fn codec_sweep(name: &str, text: &str) -> Option<SourceSweep> {
    use sce_build::forge::model::ForgeDocument;
    let parsed =
        sce_build::forge::parser::parse_forge_with_imports(text, DocumentLabel::symmetric(name))
            .unwrap_or_else(|e| panic!("parse {name}: {e}"))?;
    let ForgeDocument::Codec(m) = &parsed.document else {
        return None;
    };
    let caller_tag = m
        .variant
        .as_ref()
        .is_some_and(|v| v.tag_field.is_none() && v.peek_byte.is_none());
    let mut seeds: Vec<Vec<u8>> = m.test_vectors.iter().map(|v| v.hex.clone()).collect();
    for (codec, frames) in DOCUMENTED_FRAMES {
        if *codec == name {
            seeds.extend(frames.iter().map(|frame| frame.to_vec()));
        }
    }
    let admits = m.fields.iter().any(|f| {
        matches!(
            &f.bit_size,
            sce_build::forge::model::BitSize::TlvChain {
                admission: Some(_),
                ..
            }
        )
    });
    Some(SourceSweep {
        name: name.to_string(),
        seeds,
        plain: m.flag_inputs.is_empty() && !caller_tag,
        view: false,
        owned: false,
        admits,
        value: String::new(),
    })
}

/// Write the sweeps: the codecs as modules, then one `sweep_codec!` for each
/// codec that has a source interface.
fn write_source_sweeps(out_dir: &str, modules: &[String], sweeps: &[SourceSweep]) {
    let mut text = String::from("// Written by build.rs (Step 7).\npub mod codecs {\n");
    for name in modules {
        text.push_str(&format!(
            "    pub mod {name} {{\n        include!(concat!(env!(\"OUT_DIR\"), \"/{name}.rs\"));\n    }}\n"
        ));
    }
    text.push_str("}\n\n");
    for sweep in sweeps {
        let ty = sce_build::filters::to_pascal_case(sweep.name.clone());
        let pool = sweep.pool();
        let seeds = sweep.seeds_literal();
        // The view and the party it is read as to be compared with the eager
        // decode, which reads as an observer: `decode`, with no hook, where no
        // chain states its admission, and the observer's hook where one does.
        let view = if sweep.view {
            let party = if sweep.admits {
                "observer"
            } else {
                "participant"
            };
            format!("codecs::{}::{ty}View, {party}", sweep.name)
        } else {
            String::new()
        };
        let owned = if sweep.owned {
            format!("codecs::{}::{ty}Owned", sweep.name)
        } else {
            String::new()
        };
        text.push_str(&format!(
            "sweep_codec!({name}, codecs::{name}::{value}, codecs::{name}::{ty}Wire, &{pool:?}, vec![{seeds}], [{view}], [{owned}]);\n",
            name = sweep.name,
            value = sweep.value,
        ));
    }
    let target = Path::new(out_dir).join("source_sweeps.rs");
    std::fs::write(&target, text).unwrap_or_else(|e| panic!("write {}: {e}", target.display()));
}

/// What a generated unit holds where its codec's value states its layout
/// (docs/adr/0180, D3): the sealed impl of the runtime's `TableType`.
const TABLE_IMPL: &str = "::sce_forge_runtime::table::TableType for";

/// The modules a generated unit names as its siblings (`super::<module>`),
/// which an include of it needs beside it.
fn siblings(code: &str) -> impl Iterator<Item = &str> + '_ {
    code.match_indices("super::")
        .filter_map(move |(at, prefix)| {
            let rest = &code[at + prefix.len()..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            if end > 0 {
                Some(&rest[..end])
            } else {
                None
            }
        })
}

/// The value type of the codec `name` at an owning profile, relative to its
/// module, read from its unit `code`: `{Name}In<Heap>` where the value takes a
/// profile, whose form at the default profile borrows the frame's bytes and
/// text (docs/adr/0077 §7), and the codec's name where it takes none, which
/// borrows nothing.
fn owning_value(code: &str, name: &str) -> String {
    let ty = sce_build::filters::to_pascal_case(name.to_string());
    if code.contains(&format!("pub struct {ty}In<")) {
        format!("{ty}In<::sce_forge_runtime::codec::Heap>")
    } else {
        ty
    }
}

/// Write the two forms of docs/adr/0180, D8 under `dir`: `trees_printed.rs`
/// and `trees_tables.rs`, each the modules of its form that the codecs `laid_out`
/// lays out and every module they name, read from `codes`; and one line for each
/// such codec the sweeps drive, `table_differential!` in `differential.rs` and
/// `table_round_trip!` in `round_trip.rs`, each beside the list of them, and a
/// second `table_differential!` of the view of each that has one of its own.
fn write_table_forms(
    dir: &Path,
    sweeps: &[SourceSweep],
    laid_out: &BTreeSet<String>,
    codes: &BTreeMap<String, String>,
) {
    let swept: Vec<&SourceSweep> = sweeps
        .iter()
        .filter(|sweep| laid_out.contains(&sweep.name))
        .collect();
    let mut modules: BTreeSet<&str> = BTreeSet::new();
    let mut pending: Vec<&str> = swept.iter().map(|sweep| sweep.name.as_str()).collect();
    while let Some(module) = pending.pop() {
        if !modules.insert(module) {
            continue;
        }
        if let Some(code) = codes.get(module) {
            pending.extend(siblings(code).filter(|sibling| codes.contains_key(*sibling)));
        }
    }
    let write = |name: &str, text: String| {
        let target = dir.join(name);
        std::fs::write(&target, text).unwrap_or_else(|e| panic!("write {}: {e}", target.display()));
    };
    for form in ["printed", "tables"] {
        let mut text = format!("// Written by build.rs (Step 2b).\npub mod {form} {{\n");
        for module in &modules {
            text.push_str(&format!(
                "    pub mod {module} {{\n        include!(concat!(env!(\"OUT_DIR\"), \"/table_forms/{form}/{module}.rs\"));\n    }}\n"
            ));
        }
        text.push_str("}\n");
        write(&format!("trees_{form}.rs"), text);
    }
    let listed: Vec<String> = swept
        .iter()
        .map(|sweep| format!("{:?}", sweep.name))
        .collect();
    let list = format!(
        "/// The codecs of the catalog the table form lays out (docs/adr/0180, D8).\nconst LAID_OUT: &[&str] = &[{}];\n",
        listed.join(", ")
    );
    let mut differential = format!("// Written by build.rs (Step 2b).\n{list}");
    let mut round_trip = differential.clone();
    // A codec whose view is a type of its own lays the view out too, which is
    // held to the printed view as the value is (docs/adr/0180, D2).
    let views: Vec<String> = swept
        .iter()
        .filter(|sweep| sweep.view)
        .map(|sweep| format!("{:?}", sweep.name))
        .collect();
    differential.push_str(&format!(
        "/// The codecs of the catalog whose own view the table form lays out.\nconst VIEWS_LAID_OUT: &[&str] = &[{}];\n",
        views.join(", ")
    ));
    for sweep in &swept {
        let ty = sce_build::filters::to_pascal_case(sweep.name.clone());
        let (name, value) = (&sweep.name, &sweep.value);
        let (pool, seeds) = (sweep.pool(), sweep.seeds_literal());
        differential.push_str(&format!(
            "table_differential!({name}, {name}, printed::{name}::{value}, printed::{name}::{ty}Wire, tables::{name}::{value}, &{pool:?}, vec![{seeds}]);\n"
        ));
        if sweep.view {
            differential.push_str(&format!(
                "table_differential!({name}_view, {name}, printed::{name}::{ty}View, printed::{name}::{ty}Wire, tables::{name}::{ty}View, &{pool:?}, vec![{seeds}]);\n"
            ));
        }
        let owning = codes
            .get(name.as_str())
            .map(|code| owning_value(code, name))
            .unwrap_or_else(|| panic!("the table form writes no unit of {name}"));
        round_trip.push_str(&format!(
            "table_round_trip!({name}, tables::{name}::{value}, tables::{name}::{owning}, &{pool:?}, vec![{seeds}]);\n"
        ));
    }
    write("differential.rs", differential);
    write("round_trip.rs", round_trip);
}

/// Generate each named forge SCXML to Rust into `OUT_DIR`, stripping the
/// inner attributes so the result can be `include!()`-ed inside a parent
/// `mod {}` by the round-trip integration tests.
///
/// Asked for here, one generation for each name, and run with the others of
/// `generations`.
fn generate_stripped_fixtures(
    generations: &mut Vec<Generation>,
    names: &[&'static str],
    resource_dir: &Path,
    out_dir: &str,
    options: &Arc<ForgeCompileOptions>,
) {
    for &name in names {
        let resource_dir = resource_dir.to_path_buf();
        let out_dir = PathBuf::from(out_dir);
        let options = Arc::clone(options);
        generations.push(Box::new(move || {
            let scxml_path = resource_dir.join(format!("{name}.scxml"));
            let loaded = load_forge_source(&scxml_path, &[])
                .unwrap_or_else(|e| panic!("expand {}: {e}", scxml_path.display()));
            let output = compile_forge_with_imports(
                loaded.text(),
                DocumentLabel::symmetric(name),
                Language::Rust,
                &resource_dir,
                &options,
            )
            .unwrap_or_else(|e| panic!("sce-build codegen failed for {name}: {e}"));
            Generated {
                watched: loaded.deps,
                files: stripped_into(&out_dir, &output.files),
                fixture: None,
            }
        }));
    }
}

/// The generated `files` as files of `dir` a parent `mod {}` includes
/// ([`strip_inner_attributes`]).
fn stripped_into(dir: &Path, files: &[(String, String)]) -> Vec<(PathBuf, String)> {
    files
        .iter()
        .map(|(filename, code)| (dir.join(filename), strip_inner_attributes(code)))
        .collect()
}

/// The statement that makes a codec's twin of [`generate_in_place_twins`]
/// read its source where it lies (docs/adr/0232), written on the root beside
/// the kind.
const IN_PLACE_ROOT: (&str, &str) = (
    "sce:kind=\"codec\"",
    "sce:kind=\"codec\" sce:source=\"in-place\"",
);

/// Generate the twin of each named catalog document whose writer reads its
/// source where it lies (docs/adr/0232) to Rust into `OUT_DIR/in_place`, apart
/// from the catalog's own modules, which carry the same names. The twin is
/// the document with [`IN_PLACE_ROOT`] stated on its root and nothing else,
/// written to `OUT_DIR/in_place_documents` so the twins import one another
/// by the names the documents give: a codec read where it lies holds only
/// codecs read where they lie.
fn generate_in_place_twins(
    generations: &mut Vec<Generation>,
    names: &[&'static str],
    resource_dir: &Path,
    out_dir: &str,
    options: &Arc<ForgeCompileOptions>,
) {
    let documents = Path::new(out_dir).join("in_place_documents");
    let modules = Path::new(out_dir).join("in_place");
    for dir in [&documents, &modules] {
        std::fs::create_dir_all(dir).unwrap_or_else(|e| panic!("create {}: {e}", dir.display()));
    }
    let (kind, stated) = IN_PLACE_ROOT;
    // Every twin is written here, before any generation runs: a twin imports the
    // twins of the codecs its document imports.
    for name in names {
        let scxml_path = resource_dir.join(format!("{name}.scxml"));
        let loaded = load_forge_source(&scxml_path, &[])
            .unwrap_or_else(|e| panic!("expand {}: {e}", scxml_path.display()));
        for dep in &loaded.deps {
            println!("cargo:rerun-if-changed={}", dep.display());
        }
        assert_eq!(
            loaded.text().matches(kind).count(),
            1,
            "{name} states its kind once, on its root"
        );
        let target = documents.join(format!("{name}.scxml"));
        write_file(&target, &loaded.text().replacen(kind, stated, 1));
    }
    for &name in names {
        let (documents, modules) = (documents.clone(), modules.clone());
        let options = Arc::clone(options);
        generations.push(Box::new(move || {
            let twin = documents.join(format!("{name}.scxml"));
            let text = std::fs::read_to_string(&twin)
                .unwrap_or_else(|e| panic!("read {}: {e}", twin.display()));
            let output = compile_forge_with_imports(
                &text,
                DocumentLabel::symmetric(name),
                Language::Rust,
                &documents,
                &options,
            )
            .unwrap_or_else(|e| panic!("sce-build codegen failed for the in-place {name}: {e}"));
            Generated {
                watched: Vec::new(),
                files: stripped_into(&modules, &output.files),
                fixture: None,
            }
        }));
    }
}

/// The documents the CBOR pin's Rust driver includes, by the directory under
/// the repository root that holds them: the eight codecs of
/// `tests/forge/cbor_pin/cases.json` and every enum and event schema they
/// import, each generated as a module the codecs name through `super::`.
const CBOR_PIN_DOCUMENTS: &[(&str, &[&str])] = &[
    (
        "stdlib/mesh",
        &[
            "envelope",
            "pattern_kind",
            "payload_codec",
            "rpc_status",
            "causal_entry",
        ],
    ),
    ("tests/forge/resources", &["codec_cbor_map", "enum_uds_nrc"]),
    (
        "tests/forge/conformance/broadcast_log_text",
        &["broadcast_log_conformance_text_event"],
    ),
    (
        "tests/forge/conformance/codec_cbor_open_enum",
        &["codec_cbor_open_enum"],
    ),
    (
        "sce-build/tests/fixtures/cbor_codec",
        &[
            "codec_cbor_signed_enum",
            "cbor_signed_status",
            "codec_cbor_record_list",
            "codec_cbor_record_list_bytes",
            "codec_cbor_record_list_least",
            "cbor_causal_entry",
            "cbor_digest_entry",
        ],
    ),
];

/// Generate [`CBOR_PIN_DOCUMENTS`] to Rust into `OUT_DIR/cbor_pin`, apart from
/// the catalog's fixtures, some of which carry the same names.
fn generate_cbor_pin_documents(
    generations: &mut Vec<Generation>,
    manifest_dir: &str,
    out_dir: &str,
    options: &Arc<ForgeCompileOptions>,
) {
    let root = Path::new(manifest_dir)
        .join("../../..")
        .canonicalize()
        .expect("canonicalize the repository root");
    let pin_dir = Path::new(out_dir).join("cbor_pin");
    std::fs::create_dir_all(&pin_dir)
        .unwrap_or_else(|e| panic!("create {}: {e}", pin_dir.display()));
    let pin_out = pin_dir.to_str().expect("OUT_DIR is UTF-8");
    for (directory, names) in CBOR_PIN_DOCUMENTS {
        let directory = root
            .join(directory)
            .canonicalize()
            .unwrap_or_else(|e| panic!("canonicalize {directory}: {e}"));
        println!("cargo:rerun-if-changed={}", directory.display());
        generate_stripped_fixtures(generations, names, &directory, pin_out, options);
    }
}

/// The deploy the broadcast-log set is generated for: machine `mcu_node`, whose
/// limit `event_retention` is the retention of
/// `broadcast_log_conformance_deployed`.
const BROADCAST_LOG_DEPLOY: &str = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      mcu_node:
        source: mcu_node.scxml
        limits:
          event_retention: 5
"#;

/// The deploy of the log whose target has compare-and-swap but no 64-bit atomics
/// (`thumbv7em-none-eabihf`, whose widest read-modify-write atomic is 32 bits), which
/// the generator reads to give the log the narrow row. It states the longest pause
/// in publishes the design relies on for the log `broadcast_log_conformance_narrow`.
const BROADCAST_LOG_NARROW_DEPLOY: &str = r#"
version: "1.0"
topology:
  ecu1:
    target: thumbv7em-none-eabihf
    machines:
      mcu_node:
        source: mcu_node.scxml
        queues:
          broadcast_log_conformance_narrow:
            min_wrap_ops: 1000000
"#;

/// The deploy of the log whose target has loads and stores alone
/// (`thumbv6m-none-eabi`): the narrow row again, whose one publisher is a matter of
/// ownership.
const BROADCAST_LOG_OWNERSHIP_DEPLOY: &str = r#"
version: "1.0"
topology:
  ecu1:
    target: thumbv6m-none-eabi
    machines:
      mcu_node:
        source: mcu_node.scxml
        queues:
          broadcast_log_conformance_ownership:
            min_wrap_ops: 1000000
"#;

/// Generate the documents at `paths` to Rust as one document set, for the machine
/// of the deploy `deploy_text` (`mcu_node` in each), into `OUT_DIR`, stripping the
/// inner attributes so each result can be `include!()`-ed inside a parent `mod {}`.
///
/// A set and not one document at a time, because a broadcast log's generated
/// module is written from numbers its document does not give: the largest
/// encoded size of its element, read from the element document, a retention
/// that is a deploy key, and the atomics of the target the deploy names. Only the
/// set compile resolves them (`ForgeCompileOptions::broadcast_log_resolutions`).
///
/// Asked for here, and run with the others of `generations`.
fn generate_broadcast_log_set(
    generations: &mut Vec<Generation>,
    paths: &[PathBuf],
    deploy_text: &'static str,
    out_dir: &str,
) {
    let paths = paths.to_vec();
    let out_dir = PathBuf::from(out_dir);
    generations.push(Box::new(move || Generated {
        watched: Vec::new(),
        files: broadcast_log_set(&paths, deploy_text, &out_dir),
        fixture: None,
    }));
}

/// The files [`generate_broadcast_log_set`] writes for its set.
fn broadcast_log_set(
    paths: &[PathBuf],
    deploy_text: &str,
    out_dir: &Path,
) -> Vec<(PathBuf, String)> {
    let documents: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let deploy = sce_build::mesh::deploy::parse_deploy_str(deploy_text)
        .unwrap_or_else(|e| panic!("parse the broadcast-log deploy: {e:?}"));
    let options = ForgeCompileOptions {
        target_machine: Some("mcu_node".to_string()),
        ..ForgeCompileOptions::default()
    };
    let outputs = sce_build::compile_scxml_with_imports(
        &[],
        &documents,
        &sce_build::find_template_dir_for(Language::Rust),
        Language::Rust,
        &options,
        Some(&deploy),
    )
    .unwrap_or_else(|e| panic!("sce-build codegen failed for the broadcast-log set: {e}"));
    // The deploy's own artifacts (a scheduler, a session runtime) are named
    // after the machine and not after a document; they are not this test's.
    outputs
        .iter()
        .filter(|(basename, _)| basename.ends_with(".scxml"))
        .flat_map(|(_, output)| stripped_into(out_dir, &output.files))
        .collect()
}

/// Drop every inner attribute line (`#![doc = ...]`, and the `#![allow(...)]`
/// a module-shaped template such as the queue's opens with), for the same
/// reason `strip_inner_doc` drops the doc one: none is legal at an
/// `include!` injection point. The including `mod` carries the `allow`s
/// instead, as outer attributes.
fn strip_inner_attributes(code: &str) -> String {
    code.lines()
        .filter(|line| !line.trim_start().starts_with("#!["))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Drop the leading `#![doc = "SCE-MAP: ..."]` inner attribute so the
/// generated fixture can be `include!()`-ed inside a parent `mod {}` (inner
/// attributes are illegal at an `include!` injection point). Lossless — the
/// same trace lands on the sibling `// SCE-MAP:` comment line.
fn strip_inner_doc(code: &str) -> String {
    code.lines()
        .filter(|line| !line.trim_start().starts_with("#![doc"))
        .collect::<Vec<_>>()
        .join("\n")
}
