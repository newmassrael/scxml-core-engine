// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Every TTCN-3 export of the fixtures is held by the validator of ADR 0091
//! answer 12 (docs/SCE_TEST_PROFILE.md §9.4), which shares no code with the
//! exporter: it reads the suite's documents, the two modules and the witness
//! with readers of its own and finds no violation of its three checks, the
//! places and entries, the form of each place, and the order of each `alt`
//! and block with the exit and entry sets it computes itself. An export
//! changed in one place, in its modules or in its witness, is found, and
//! named by the code of what changed.

use crate::common;

use std::path::{Path, PathBuf};

use common::profile_suite::{
    write_event_schema, write_file, write_suite_of_component, write_suite_of_shared_states,
    write_suite_that_includes, SETTLING,
};
use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::ttcn3_export::{export_suite, ExportError, Ttcn3Export};
use sce_ttcn3_validator::coverage::{self, ModulePlaces};
use sce_ttcn3_validator::documents::{Directory, Documents};
use sce_ttcn3_validator::place::Segment;
use sce_ttcn3_validator::{ttcn3, validate, validate_directory, witness, Export, Violation};

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn job_suite() -> PathBuf {
    manifest_dir().join("tests/fixtures/test_profile/job_suite.scxml")
}

fn kind_example_suite() -> PathBuf {
    manifest_dir().join("kind-examples/test-suite.scxml")
}

/// The suite whose component nests its states: blocks that exit and enter
/// more than one state, an internal transition, a targetless branch and a
/// default entry with content.
fn nested_suite() -> PathBuf {
    manifest_dir().join("tests/fixtures/ttcn3_export/nested_suite.scxml")
}

/// The suite whose system port carries a content-line codec, a CBOR codec
/// and a binary codec bound to a consumer's module (docs/adr/0102, C-4).
fn codecs_suite() -> PathBuf {
    manifest_dir().join("tests/fixtures/ttcn3_export/codecs_suite.scxml")
}

/// Every suite of the fixtures the export is held to
/// (`a_test_suite_is_exported_to_ttcn3`), the nested suite, and the boundary
/// suite of the lane's corpus (docs/SCE_TTCN3_LANE.md §12), which the lane
/// exports as it exports every suite of the corpus.
fn suites() -> Vec<PathBuf> {
    vec![
        job_suite(),
        manifest_dir().join("tests/fixtures/test_profile/runtime/runtime_suite.scxml"),
        kind_example_suite(),
        manifest_dir().join("tests/fixtures/ttcn3_export/orders_suite.scxml"),
        nested_suite(),
        manifest_dir().join("tests/fixtures/test_profile/boundary/boundary_suite.scxml"),
        codecs_suite(),
        manifest_dir().join("tests/fixtures/test_profile/instant/instant_suite.scxml"),
        manifest_dir().join("tests/fixtures/test_profile/codec_message/codec_message_suite.scxml"),
        manifest_dir()
            .join("tests/fixtures/test_profile/codec_message/codec_message_tagged_suite.scxml"),
        manifest_dir().join("tests/fixtures/ttcn3_export/cookie_suite.scxml"),
        keepalive_suite(),
        octets_message_suite(),
        unreadable_octets_suite(),
        link_suite(),
        manifest_dir().join("tests/fixtures/test_profile/bench/bench_suite.scxml"),
    ]
}

/// The suite whose maps hand the system adapter what their port type declares
/// (docs/adr/0247, D12), one of a port of the MTC and one of a port of a PTC.
fn link_suite() -> PathBuf {
    manifest_dir().join("tests/fixtures/ttcn3_export/link_suite.scxml")
}

/// The suite whose testers start a timer for a duration computed from the
/// module parameters (docs/SCE_TEST_PROFILE.md §4.7).
fn keepalive_suite() -> PathBuf {
    manifest_dir().join("tests/fixtures/ttcn3_export/keepalive_suite.scxml")
}

fn octets_message_suite() -> PathBuf {
    manifest_dir().join("tests/fixtures/test_profile/octets_message/octets_message_suite.scxml")
}

/// The suite whose system port takes in octets its codec may not read
/// (docs/adr/0102, amendment of 2026-12-26).
fn unreadable_octets_suite() -> PathBuf {
    manifest_dir()
        .join("tests/fixtures/test_profile/unreadable_octets/unreadable_octets_suite.scxml")
}

/// The function of the job suite's tester, and the place of the `alt` of its
/// state `requesting`, whose alternatives are its receive branch and then its
/// timeout branch.
const TESTER: &str = "f_job_tester_in_tester_and_helper";

fn requesting_alt() -> serde_json::Value {
    serde_json::json!([{"function": TESTER}, {"label": "requesting"}, {"statement": 1}])
}

/// `text` with the alternative that begins with `first` and the one after it,
/// which begins with `second`, in the other order. Each alternative of an
/// `alt` at the top of a label stands four spaces in and ends with its own
/// closing brace there.
fn swapped_alternatives(text: &str, first: &str, second: &str) -> String {
    const END: &str = "\n    }\n";
    let start = text.find(first).expect("the first alternative");
    let middle = start + text[start..].find(second).expect("the second alternative");
    let end = middle + text[middle..].find(END).expect("the end of the second") + END.len();
    format!(
        "{}{}{}{}",
        &text[..start],
        &text[middle..end],
        &text[start..middle],
        &text[end..]
    )
}

fn exported(path: &Path) -> Ttcn3Export {
    export_suite(path, &[]).unwrap_or_else(|refused| match refused {
        ExportError::Refused(e) => panic!("{} is refused: {e:?}", path.display()),
        ExportError::NotASuite(what) => panic!("{what}"),
    })
}

/// The violations of the export of `suite` whose texts are these.
fn violations(
    suite: &Path,
    types_module: &str,
    behaviour_module: &str,
    witness: &str,
) -> Vec<Violation> {
    validate(
        suite,
        &[],
        &Export {
            types_module,
            behaviour_module,
            witness,
        },
    )
    .unwrap_or_else(|error| panic!("{} is not validated: {error}", suite.display()))
}

/// The code of each violation, in order of the codes.
fn codes(found: &[Violation]) -> Vec<&'static str> {
    let mut codes: Vec<&'static str> = found.iter().map(Violation::code).collect();
    codes.sort_unstable();
    codes
}

/// Each violation on its line, for a message.
fn lines(found: &[Violation]) -> String {
    found
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

fn witness_of(export: &Ttcn3Export) -> serde_json::Value {
    serde_json::from_str(&export.witness).expect("a witness is JSON")
}

/// The position of the entry of `node` and `rule` among the entries of
/// `witness`.
fn position(witness: &serde_json::Value, node: &str, rule: &str) -> usize {
    witness["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .position(|entry| entry["construct"]["node"] == node && entry["rule"] == rule)
        .unwrap_or_else(|| panic!("no entry ({node}, {rule})"))
}

/// The violations of the job suite's export with its witness changed by
/// `change`.
fn with_witness_changed(change: impl FnOnce(&mut serde_json::Value)) -> Vec<Violation> {
    let suite = job_suite();
    let export = exported(&suite);
    let mut witness = witness_of(&export);
    change(&mut witness);
    let text = serde_json::to_string_pretty(&witness).expect("a witness is JSON");
    violations(
        &suite,
        &export.types_module,
        &export.behaviour_module,
        &text,
    )
}

#[test]
fn every_export_of_the_fixtures_has_no_violation() {
    for suite in suites() {
        let export = exported(&suite);
        let found = violations(
            &suite,
            &export.types_module,
            &export.behaviour_module,
            &export.witness,
        );
        assert!(found.is_empty(), "{}:\n{}", suite.display(), lines(&found));
    }
}

/// A configuration may import a component it gives no part, as its MTC or as a
/// PTC. Where that component invokes a PTC, which one it creates is a
/// configuration's to say, so the export writes its component type and no
/// function (§9.2, E5), and nothing its function would hold is owed.
#[test]
fn a_component_that_invokes_and_has_no_part_is_owed_its_type_alone() {
    let runtime = manifest_dir().join("tests/fixtures/test_profile/runtime");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    for entry in std::fs::read_dir(&runtime).expect("the runtime suite's directory") {
        let path = entry.expect("an entry of the directory").path();
        if path
            .extension()
            .is_some_and(|extension| extension == "scxml")
        {
            let name = path.file_name().expect("a file has a name");
            std::fs::copy(&path, scratch.path().join(name))
                .unwrap_or_else(|e| panic!("copy {}: {e}", path.display()));
        }
    }
    let configuration = scratch.path().join("asking_configuration.scxml");
    let text = std::fs::read_to_string(&configuration).expect("the configuration");
    let mtc = "<sce:mtc ";
    assert!(text.contains(mtc), "{text}");
    let import = r#"<sce:import kind="test-component" src="coordinator.scxml" as="Coordinator"/>"#;
    std::fs::write(
        &configuration,
        text.replacen(mtc, &format!("{import}\n  {mtc}"), 1),
    )
    .expect("the configuration is written");
    let suite = scratch.path().join("asking_suite.scxml");
    std::fs::write(
        &suite,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-suite" name="asking_suite">
  <sce:import kind="test-case" src="answers_the_job.scxml" as="AnswersTheJob"/>
  <sce:module-parameter id="job" type="uint32" value="7"/>
  <sce:execute test-case="AnswersTheJob"/>
</scxml>
"#,
    )
    .expect("the suite is written");
    let export = exported(&suite);
    assert!(
        export
            .behaviour_module
            .contains("type component coordinator {"),
        "{}",
        export.behaviour_module
    );
    assert!(
        !export.behaviour_module.contains("f_coordinator"),
        "{}",
        export.behaviour_module
    );
    let found = violations(
        &suite,
        &export.types_module,
        &export.behaviour_module,
        &export.witness,
    );
    assert!(found.is_empty(), "{}", lines(&found));
}

/// The files the export writes are read from their directory, named by the
/// suite's unit name, a comment before each module the header a written
/// module carries.
#[test]
fn an_export_written_to_a_directory_is_validated_from_it() {
    let suite = kind_example_suite();
    let export = exported(&suite);
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in export.files() {
        let text = if name.ends_with(".ttcn") {
            format!("// A comment before the module.\n{text}\n")
        } else {
            text
        };
        std::fs::write(dir.path().join(&name), text)
            .unwrap_or_else(|e| panic!("write {name}: {e}"));
    }
    let found = validate_directory(&suite, &[], dir.path())
        .unwrap_or_else(|error| panic!("{} is not validated: {error}", suite.display()));
    assert!(found.is_empty(), "{}", lines(&found));
}

/// A statement deleted from a block moves the statements after it up one:
/// the last place of the block the witness names is gone, each of the four
/// places after the deleted one holds the statement the witness names the
/// next place by, and the block ends before the statements it owes do.
#[test]
fn a_statement_deleted_from_the_behaviour_module_is_found() {
    let suite = job_suite();
    let export = exported(&suite);
    let deleted = export
        .behaviour_module
        .replacen("      deadline.stop;\n", "", 1);
    assert_ne!(
        deleted, export.behaviour_module,
        "the receive branch of `requesting` stops the deadline"
    );
    let found = violations(&suite, &export.types_module, &deleted, &export.witness);
    assert_eq!(
        codes(&found),
        [
            "block-order",
            "form",
            "form",
            "form",
            "form",
            "location-dangling"
        ],
        "{}",
        lines(&found)
    );
}

/// `text` without the `count` lines from the one that begins with `first`,
/// which one line does.
fn without_lines(text: &str, first: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let begins: Vec<usize> = (0..lines.len())
        .filter(|&index| lines[index].starts_with(first))
        .collect();
    let [at] = begins[..] else {
        panic!("one line begins with {first:?}: {begins:?} of\n{text}");
    };
    [&lines[..at], &lines[at + count..]].concat().join("\n")
}

/// `witness` with no location of what stands at `path` of `module` or in it,
/// each entry still there; that one location named `path` itself is asserted.
fn without_locations(
    mut witness: serde_json::Value,
    module: &str,
    path: &serde_json::Value,
) -> String {
    let prefix = path.as_array().expect("a path");
    let mut named = 0;
    for entry in witness["entries"].as_array_mut().expect("entries") {
        entry["produced"]
            .as_array_mut()
            .expect("produced")
            .retain(|location| {
                let at = location["path"].as_array().expect("a path");
                named += usize::from(location["module"] == module && at == prefix);
                location["module"] != module || !at.starts_with(prefix)
            });
    }
    assert_eq!(named, 1, "one location of {module} names {path}");
    serde_json::to_string_pretty(&witness).expect("a witness is JSON")
}

/// The violations of the export of `suite` that leaves `path` out: the
/// `count` lines of it from the one that begins with `first`, and each
/// location of the witness that names it or what stands in it.
fn left_out(
    suite: &Path,
    first: &str,
    count: usize,
    path: &serde_json::Value,
) -> (String, Vec<Violation>) {
    let export = exported(suite);
    let in_types = ["type", "external-function"]
        .iter()
        .any(|kind| path[0].get(kind).is_some());
    let module = if in_types {
        format!("{}_Types", export.suite)
    } else {
        export.suite.clone()
    };
    let witness = without_locations(witness_of(&export), &module, path);
    let (types_module, behaviour_module) = if in_types {
        let changed = without_lines(&export.types_module, first, count);
        (changed, export.behaviour_module)
    } else {
        let changed = without_lines(&export.behaviour_module, first, count);
        (export.types_module, changed)
    };
    let found = violations(suite, &types_module, &behaviour_module, &witness);
    (module, found)
}

/// A definition, a member of a component type, a reference to a PTC and an
/// `execute` that neither the module nor the witness holds, the entry of its
/// construct still there, is found by what the suite's documents owe
/// (docs/SCE_TEST_PROFILE.md §9.4, **The validator**, 1).
#[test]
fn a_definition_neither_the_module_nor_the_witness_holds_is_found() {
    let octets = octets_message_suite();
    for (suite, first, count, path) in [
        (
            job_suite(),
            "type integer int64 (",
            1,
            serde_json::json!([{"type": "int64"}]),
        ),
        (
            octets.clone(),
            "type octetstring octets_16 ",
            1,
            serde_json::json!([{"type": "octets_16"}]),
        ),
        (
            octets.clone(),
            "external function dec_octets_16(",
            1,
            serde_json::json!([{"external-function": "dec_octets_16"}]),
        ),
        (
            octets,
            "type record unreadable_octets {",
            4,
            serde_json::json!([{"type": "unreadable_octets"}]),
        ),
        (
            codecs_suite(),
            "external function enc_codecs_note(",
            1,
            serde_json::json!([{"external-function": "enc_codecs_note"}]),
        ),
        (
            codecs_suite(),
            "import from beacon_types all;",
            1,
            serde_json::json!([{"import": "beacon_types"}]),
        ),
        (
            job_suite(),
            "modulepar uint32 elapsed_limit",
            1,
            serde_json::json!([{"modulepar": "elapsed_limit"}]),
        ),
        (
            job_suite(),
            "modulepar boolean PICS_JOB_RETRY;",
            1,
            serde_json::json!([{"modulepar": "PICS_JOB_RETRY"}]),
        ),
        (
            job_suite(),
            "  timer settle;",
            1,
            serde_json::json!([{"component-type": "job_tester"}, {"timer": "settle"}]),
        ),
        (
            job_suite(),
            "  var helper v_helper := null;",
            1,
            serde_json::json!([{"function": TESTER}, {"local": "v_helper"}]),
        ),
        (
            job_suite(),
            "function f_helper() runs on helper {",
            10,
            serde_json::json!([{"function": "f_helper"}]),
        ),
        (
            job_suite(),
            "testcase completes_in_time()",
            4,
            serde_json::json!([{"testcase": "completes_in_time"}]),
        ),
        (
            job_suite(),
            "  if (PICS_JOB_TIMEOUT and PICS_JOB_RETRY) {",
            3,
            serde_json::json!([{"control": "job_suite"}, {"statement": 0}]),
        ),
    ] {
        let (module, found) = left_out(&suite, first, count, &path);
        assert_eq!(
            codes(&found),
            ["location-missing"],
            "{first}: {}",
            lines(&found)
        );
        let place = format!("location-missing: {module} {path}: ");
        assert!(lines(&found).starts_with(&place), "{}", lines(&found));
    }
}

/// The local a receive branch stores its message in, left out of the function
/// and of the witness, its entry with it, which no table of the rules requires:
/// the branch that stores in it is found.
#[test]
fn a_message_stored_in_no_local_of_its_function_is_found() {
    let suite = job_suite();
    let export = exported(&suite);
    let behaviour = without_lines(
        &export.behaviour_module,
        "  var job_status v_job_status;",
        1,
    );
    let mut witness = witness_of(&export);
    let entries = witness["entries"].as_array_mut().expect("entries");
    let before = entries.len();
    entries.retain(|entry| entry["construct"]["node"] != "received job_status");
    assert_eq!(entries.len() + 1, before, "one local of a received message");
    let witness = serde_json::to_string_pretty(&witness).expect("a witness is JSON");
    let found = violations(&suite, &export.types_module, &behaviour, &witness);
    assert_eq!(codes(&found), ["form"], "{}", lines(&found));
    assert!(
        lines(&found).contains("stores its message in 'v_job_status'"),
        "{}",
        lines(&found)
    );
}

/// Every place of every export of the fixtures that has a name is owed: left
/// out of its module and of the witness with all that stands in it, it is the
/// one finding of the first check. The local of a received message is the
/// second check's, by the branch that stores in it.
#[test]
fn every_named_place_of_the_exports_is_owed_by_the_documents() {
    let mut kinds: Vec<&'static str> = Vec::new();
    for suite in suites() {
        let export = exported(&suite);
        let directory = suite.parent().expect("a directory").to_path_buf();
        let file = suite.file_name().expect("a file").to_string_lossy();
        let documents = Documents::read(&Directory::new(directory), &file)
            .unwrap_or_else(|error| panic!("{}: {error}", suite.display()));
        let whole = witness::read(&export.witness).expect("a witness");
        let types_name = format!("{}_Types", export.suite);
        let modules: Vec<ModulePlaces> = [&export.types_module, &export.behaviour_module]
            .into_iter()
            .map(|text| {
                let module = ttcn3::parse(text).expect("a module");
                let mut places = ttcn3::imports(&module, &types_name);
                places.extend(ttcn3::places(&module));
                ModulePlaces {
                    module: module.name,
                    places,
                }
            })
            .collect();
        for entry in &whole.entries {
            if entry.construct.node.starts_with("received ") {
                continue;
            }
            for location in &entry.produced {
                let last = location.path.last().expect("a place has a path");
                if matches!(
                    last,
                    Segment::Statement(_)
                        | Segment::Then(_)
                        | Segment::Else(_)
                        | Segment::Alternative(_)
                ) {
                    continue;
                }
                let stands = |module: &str, path: &[Segment]| {
                    module != location.module || !path.starts_with(&location.path)
                };
                let mut modules = modules.clone();
                for read in &mut modules {
                    let ModulePlaces { module, places } = read;
                    places.retain(|path| stands(module, path));
                }
                let mut witness = whole.clone();
                for entry in &mut witness.entries {
                    entry
                        .produced
                        .retain(|location| stands(&location.module, &location.path));
                }
                let mut found = coverage::places(&modules, &witness);
                found.extend(coverage::entries(&documents, &witness));
                found.extend(coverage::owed(&documents, &modules, &witness));
                assert!(
                    matches!(
                        found.as_slice(),
                        [Violation::LocationMissing { module, path, construct, rule }]
                            if *module == location.module
                                && *path == location.path
                                && *construct == entry.construct
                                && *rule == entry.rule
                    ),
                    "{} {:?}:\n{}",
                    suite.display(),
                    location.path,
                    lines(&found)
                );
                kinds.push(last.kind());
            }
        }
    }
    kinds.sort_unstable();
    kinds.dedup();
    assert_eq!(
        kinds,
        [
            "component-type",
            "control",
            "external-function",
            "function",
            "import",
            "label",
            "local",
            "modulepar",
            "port",
            "port-type",
            "template",
            "testcase",
            "timer",
            "type",
            "var",
        ]
    );
}

/// Two alternatives swapped in the text, the witness unchanged: each place
/// holds the alternative of the other branch, which is not the form of the
/// branch its entry names. The order the witness gives is P3's, so it is no
/// `alt-order`.
#[test]
fn alternatives_swapped_in_the_text_are_each_of_another_form() {
    let suite = job_suite();
    let export = exported(&suite);
    let swapped = swapped_alternatives(
        &export.behaviour_module,
        "    [] sut.receive(",
        "    [] deadline.timeout",
    );
    assert_ne!(swapped, export.behaviour_module);
    let found = violations(&suite, &export.types_module, &swapped, &export.witness);
    let codes = codes(&found);
    assert!(codes.contains(&"form"), "{}", lines(&found));
    assert!(!codes.contains(&"alt-order"), "{}", lines(&found));
}

/// Two alternatives swapped in the text and in the witness alike, as an
/// export that wrote its parent's branch first would be: every place has its
/// form, and the order of the alternatives is not P3's.
#[test]
fn alternatives_out_of_the_order_of_p3_are_found() {
    let suite = job_suite();
    let export = exported(&suite);
    let swapped = swapped_alternatives(
        &export.behaviour_module,
        "    [] sut.receive(",
        "    [] deadline.timeout",
    );
    let mut witness = witness_of(&export);
    let alt = requesting_alt();
    let prefix = alt.as_array().expect("a path");
    for entry in witness["entries"].as_array_mut().expect("entries") {
        for location in entry["produced"].as_array_mut().expect("produced") {
            let path = location["path"].as_array_mut().expect("a path");
            if path.len() > prefix.len() && path[..prefix.len()] == prefix[..] {
                let position = path[prefix.len()]["alternative"]
                    .as_u64()
                    .expect("an alternative");
                path[prefix.len()] = serde_json::json!({"alternative": 1 - position});
            }
        }
    }
    let text = serde_json::to_string_pretty(&witness).expect("a witness is JSON");
    let found = violations(&suite, &export.types_module, &swapped, &text);
    assert_eq!(codes(&found), ["alt-order"], "{}", lines(&found));
}

/// An onexit dropped from a block of the nested suite: the block ends before
/// the statements it owes do.
#[test]
fn an_onexit_dropped_from_a_block_is_found() {
    let suite = nested_suite();
    let export = exported(&suite);
    let dropped = export
        .behaviour_module
        .replacen("      log(\"leaving first\");\n", "", 1);
    assert_ne!(
        dropped, export.behaviour_module,
        "the branch of `first` to `second` exits `first`"
    );
    let found = violations(&suite, &export.types_module, &dropped, &export.witness);
    let codes = codes(&found);
    assert!(codes.contains(&"block-order"), "{}", lines(&found));
    assert!(
        codes
            .iter()
            .all(|code| ["block-order", "form", "location-dangling"].contains(code)),
        "{}",
        lines(&found)
    );
}

/// A timer started for another duration than the document's.
#[test]
fn a_timer_started_for_another_duration_is_found() {
    let suite = job_suite();
    let export = exported(&suite);
    let changed = export
        .behaviour_module
        .replacen("settle.start(0.5);", "settle.start(0.25);", 1);
    assert_ne!(
        changed, export.behaviour_module,
        "settling starts its timer for 500ms"
    );
    let found = violations(&suite, &export.types_module, &changed, &export.witness);
    assert_eq!(codes(&found), ["form"], "{}", lines(&found));
}

/// A timer started for another fraction than the one its `durationexpr` is,
/// one whose truncated sum the document never wrote, and one started for its
/// default where the document computes a duration.
#[test]
fn a_timer_started_for_another_fraction_is_found() {
    let suite = keepalive_suite();
    let export = exported(&suite);
    let written = "keepalive.start(int2float(lease * 1000000 / per) / 1000000.0);";
    for changed in [
        export.behaviour_module.replacen(
            written,
            "keepalive.start(int2float(per * 1000000 / lease) / 1000000.0);",
            1,
        ),
        export.behaviour_module.replacen(
            written,
            "keepalive.start(int2float(lease / per * 1000000) / 1000000.0);",
            1,
        ),
        export
            .behaviour_module
            .replacen(written, "keepalive.start;", 1),
    ] {
        assert_ne!(
            changed, export.behaviour_module,
            "the keepalive tester starts its timer for a third of the lease"
        );
        let found = violations(&suite, &export.types_module, &changed, &export.witness);
        assert_eq!(codes(&found), ["form"], "{}", lines(&found));
    }
}

/// A receive that stores another field of the message than the branch's
/// value redirect (-1 §22.2.2), and one that stores none.
#[test]
fn a_value_redirect_of_another_field_is_found() {
    let suite = manifest_dir().join("tests/fixtures/ttcn3_export/cookie_suite.scxml");
    let export = exported(&suite);
    let written = "-> value (cookie := messages[1].initiation.cookie)";
    for changed in [
        export.behaviour_module.replacen(
            written,
            "-> value (cookie := messages[0].initiation.cookie)",
            1,
        ),
        export
            .behaviour_module
            .replacen(&format!(" {written}"), "", 1),
    ] {
        assert_ne!(
            changed, export.behaviour_module,
            "the tester's receive stores the cookie of the second chunk"
        );
        let found = violations(&suite, &export.types_module, &changed, &export.witness);
        assert_eq!(codes(&found), ["form"], "{}", lines(&found));
    }
}

/// A module parameter with a default the suite does not give it, and one
/// without the default the suite gives it (docs/SCE_TEST_PROFILE.md §11.8). The
/// comment that says what a value is belongs to no construct, and is no
/// violation.
#[test]
fn a_module_parameter_is_held_to_the_default_of_the_document() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    write_event_schema(
        dir.path(),
        "report",
        "probe.report",
        "",
        "    <data id=\"elapsed_ms\" sce:type=\"uint32\" sce:direction=\"in\"/>\n",
    );
    let suite = write_suite_of_component(
        dir.path(),
        "report",
        "waiting",
        "",
        "  <state id=\"waiting\">\n    <transition sce:receive=\"sut\" target=\"done\"/>\n  \
         </state>\n  <final id=\"done\"/>\n",
        "  <sce:module-parameter id=\"limit\" type=\"uint32\" description=\"The longest wait; it \
         is given.\"/>\n  <sce:module-parameter id=\"spare\" type=\"uint32\" value=\"5\"/>\n",
    );
    let export = exported(&suite);
    let judged = |from: &str, to: &str| {
        let changed = export.behaviour_module.replacen(from, to, 1);
        assert!(
            export.behaviour_module.contains(from),
            "`{from}` stands in\n{}",
            export.behaviour_module
        );
        violations(&suite, &export.types_module, &changed, &export.witness)
    };
    let stated = "// The longest wait; it is given.\nmodulepar uint32 limit;\n";
    let found = judged(stated, stated);
    assert!(found.is_empty(), "{}", lines(&found));
    let found = judged(stated, "modulepar uint32 limit := 5;\n");
    assert_eq!(codes(&found), ["form"], "{}", lines(&found));
    let found = judged("modulepar uint32 spare := 5;", "modulepar uint32 spare;");
    assert_eq!(codes(&found), ["form"], "{}", lines(&found));
}

/// Each way a module can say otherwise than the documents what a map hands the
/// system adapter (docs/adr/0247, D12): a port type that declares a map
/// parameter of another type, or one fewer; a map, of the MTC's port and of a
/// PTC's, that hands no parameter, another module parameter or another literal,
/// or names its parameters in another order; a PTC's port mapped to another
/// port of the system; and a function that names no system, or another's.
#[test]
fn what_a_map_hands_the_adapter_is_held_to_the_documents() {
    let suite = link_suite();
    let export = exported(&suite);
    for (from, to) in [
        ("    in link_side opened_by,\n", "    in uint8 opened_by,\n"),
        ("    in link_side opened_by,\n", ""),
        (
            " param (link_address := device_address, link_key := access_key, opened_by := tester, \
             attempts := 3)",
            "",
        ),
        (
            "link_address := device_address, link_key := access_key",
            "link_key := access_key, link_address := device_address",
        ),
        ("link_key := access_key", "link_key := device_address"),
        ("opened_by := tester", "opened_by := device"),
        ("attempts := 3", "attempts := 4"),
        ("the \"\"second\"\" link", "the \"\"third\"\" link"),
        ("'0A0B0C0D'O", "'0A0B0C0E'O"),
        ("opened_by := second_opened_by", "opened_by := device"),
        (
            "map(v_listener:own, system:second)",
            "map(v_listener:own, system:first)",
        ),
        (
            "runs on link_tester system link_configuration {\n  var",
            "runs on link_tester {\n  var",
        ),
        (
            "runs on link_tester system link_configuration {\n  var",
            "runs on link_tester system link_tester {\n  var",
        ),
        (
            "function f_link_listener() runs on link_listener {",
            "function f_link_listener() runs on link_listener system link_configuration {",
        ),
    ] {
        assert!(
            export.behaviour_module.contains(from),
            "`{from}` stands in\n{}",
            export.behaviour_module
        );
        let changed = export.behaviour_module.replacen(from, to, 1);
        let found = violations(&suite, &export.types_module, &changed, &export.witness);
        assert_eq!(codes(&found), ["form"], "`{to}`: {}", lines(&found));
    }
}

/// A branch whose witness claims it exits no state, where it exits
/// `requesting`.
#[test]
fn a_claim_of_the_wrong_exit_set_is_found() {
    let found = with_witness_changed(|witness| {
        let mut alternative = requesting_alt();
        alternative
            .as_array_mut()
            .expect("a path")
            .push(serde_json::json!({"alternative": 0}));
        let mut edited = 0;
        for entry in witness["entries"].as_array_mut().expect("entries") {
            for location in entry["produced"].as_array_mut().expect("produced") {
                if location["path"] == alternative {
                    location["claim"]["exited"] = serde_json::json!([]);
                    edited += 1;
                }
            }
        }
        assert_eq!(edited, 1, "the receive branch of `requesting` is one place");
    });
    assert_eq!(codes(&found), ["exit-set"], "{}", lines(&found));
}

/// A statement the export does not write is a parse violation of its
/// module.
#[test]
fn a_construct_outside_the_exported_subset_is_a_parse_violation() {
    let suite = job_suite();
    let export = exported(&suite);
    let changed = export
        .behaviour_module
        .replacen("goto settling;", "repeat;", 1);
    assert_ne!(changed, export.behaviour_module);
    let found = violations(&suite, &export.types_module, &changed, &export.witness);
    assert_eq!(codes(&found), ["parse"], "{}", lines(&found));
}

/// A location the witness names twice.
#[test]
fn a_place_the_witness_names_twice_is_found() {
    let found = with_witness_changed(|witness| {
        let at = position(witness, "state 'settling'", "E6");
        let produced = witness["entries"][at]["produced"]
            .as_array_mut()
            .expect("produced");
        let label = produced[0].clone();
        produced.push(label);
    });
    assert_eq!(codes(&found), ["place-named-twice"], "{}", lines(&found));
}

/// An entry dropped from the witness leaves its construct without it and
/// its place named by none.
#[test]
fn an_entry_dropped_from_the_witness_is_found() {
    let found = with_witness_changed(|witness| {
        let at = position(witness, "state 'settling'", "E6");
        witness["entries"]
            .as_array_mut()
            .expect("entries")
            .remove(at);
    });
    assert_eq!(
        codes(&found),
        ["construct-missing", "place-unnamed"],
        "{}",
        lines(&found)
    );
}

/// An entry that names a node the documents do not hold: the construct it
/// names is no construct, and the one it stood for has no entry.
#[test]
fn an_entry_whose_node_is_renamed_is_found() {
    let found = with_witness_changed(|witness| {
        let at = position(witness, "state 'settling'", "E7");
        witness["entries"][at]["construct"]["node"] = serde_json::json!("state 'settled'");
    });
    assert_eq!(
        codes(&found),
        ["construct-dangling", "construct-missing"],
        "{}",
        lines(&found)
    );
}

/// An entry written twice.
#[test]
fn an_entry_written_twice_is_found() {
    let found = with_witness_changed(|witness| {
        let at = position(witness, "sce:test-timer 'settle'", "E4");
        let entries = witness["entries"].as_array_mut().expect("entries");
        let entry = entries[at].clone();
        entries.insert(at, entry);
    });
    // The two entries name one place twice, as well as being one entry
    // twice.
    assert_eq!(
        codes(&found),
        ["entry-duplicate", "place-named-twice"],
        "{}",
        lines(&found)
    );
}

/// The violations of the codecs suite's export with its types module and
/// its behaviour module changed by `types` and `behaviour`, each change
/// asserted to land.
fn codecs_changed(types: (&str, &str), behaviour: (&str, &str)) -> Vec<Violation> {
    let suite = codecs_suite();
    let export = exported(&suite);
    let change = |text: &str, (from, to): (&str, &str)| {
        if from.is_empty() {
            return text.to_string();
        }
        let changed = text.replacen(from, to, 1);
        assert_ne!(changed, text, "the export holds {from:?}");
        changed
    };
    violations(
        &suite,
        &change(&export.types_module, types),
        &change(&export.behaviour_module, behaviour),
        &export.witness,
    )
}

/// docs/adr/0102, section 1.4: the record view of a codec carries the
/// `encode` attribute of its encoding and version, which the validator reads
/// from the codec's document: another encoding, or none, is the wrong form of
/// the view.
#[test]
fn a_codec_view_with_another_encode_attribute_is_found() {
    let found = codecs_changed(
        (
            "with { encode \"sce-cbor/2\" }",
            "with { encode \"sce-content-line/2\" }",
        ),
        ("", ""),
    );
    assert_eq!(codes(&found), ["form"], "{}", lines(&found));
    let found = codecs_changed((" with { encode \"sce-cbor/2\" }", ""), ("", ""));
    assert_eq!(codes(&found), ["form"], "{}", lines(&found));
}

/// docs/adr/0102, section 4.1: the line record of a repeated property holds
/// its parameters and then its value, as the validator derives it from the
/// content-line codec on its own; a field dropped from it is found.
#[test]
fn a_line_record_that_drops_a_parameter_is_found() {
    let found = codecs_changed(
        (
            "  universal charstring attendeeCn optional, // at most 24 bytes of UTF-8\n",
            "",
        ),
        ("", ""),
    );
    assert_eq!(codes(&found), ["form"], "{}", lines(&found));
}

/// docs/adr/0102, amendment of 2026-12-23: the types module declares the
/// octets message type of a bound with the length of the bound, which the
/// validator reads from the port type on its own; another length is found.
#[test]
fn an_octets_message_type_of_another_length_is_found() {
    let suite = octets_message_suite();
    let export = exported(&suite);
    let types = export.types_module.replacen(
        "type octetstring octets_16 length (0 .. 16);",
        "type octetstring octets_16 length (0 .. 17);",
        1,
    );
    assert_ne!(types, export.types_module);
    let found = violations(&suite, &types, &export.behaviour_module, &export.witness);
    assert_eq!(codes(&found), ["form"], "{}", lines(&found));
    assert!(
        lines(&found).contains("its length is (0 .. 17)"),
        "{}",
        lines(&found)
    );
}

/// docs/adr/0102, amendment of 2026-12-26: the validator reads from the
/// documents which port types take octets in, and holds the record of those no
/// codec reads to them: a port type that leaves it out, one that lists it and
/// takes no octets in, a record with another field, one declared for a port type
/// that declares none, and none declared at all, are each found.
#[test]
fn the_record_of_unread_octets_is_held_to_the_port_types() {
    let suite = octets_message_suite();
    let export = exported(&suite);
    let changed = |types: (&str, &str), behaviour: (&str, &str)| {
        let change = |text: &str, (from, to): (&str, &str)| {
            let changed = text.replacen(from, to, 1);
            assert!(
                from.is_empty() || changed != text,
                "the export holds {from:?}"
            );
            changed
        };
        violations(
            &suite,
            &change(&export.types_module, types),
            &change(&export.behaviour_module, behaviour),
            &export.witness,
        )
    };
    for (what, types, behaviour) in [
        (
            "a port type that leaves it out",
            ("", ""),
            (
                "  inout octets_16;\n  in unreadable_octets;\n",
                "  inout octets_16;\n",
            ),
        ),
        (
            "a port type that sends octets and takes none in",
            ("", ""),
            (
                "  in octets_message_ack;\n",
                "  in octets_message_ack;\n  in unreadable_octets;\n",
            ),
        ),
        (
            "a record that does not say of which type the octets were to be",
            ("  charstring message_type,\n", ""),
            ("", ""),
        ),
        (
            "a record of a text of another kind",
            (
                "  charstring message_type,",
                "  universal charstring message_type,",
            ),
            ("", ""),
        ),
    ] {
        let found = changed(types, behaviour);
        assert_eq!(codes(&found), ["form"], "{what}: {}", lines(&found));
    }

    // Declared for the port type before the one that takes octets in first.
    let mut witness = witness_of(&export);
    let entry = |witness: &serde_json::Value, document: &str| {
        witness["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .position(|entry| entry["construct"]["document"] == document && entry["rule"] == "E1")
            .unwrap_or_else(|| panic!("no entry of {document} by E1"))
    };
    let echo = entry(&witness, "octets_message_echo_port.scxml");
    let place = witness["entries"][echo]["produced"][0].clone();
    assert_eq!(
        place["path"],
        serde_json::json!([{"type": "unreadable_octets"}])
    );
    witness["entries"]
        .as_array_mut()
        .expect("entries")
        .remove(echo);
    let dropped = serde_json::to_string_pretty(&witness).expect("a witness is JSON");
    let found = violations(
        &suite,
        &export.types_module,
        &export.behaviour_module,
        &dropped,
    );
    assert_eq!(
        codes(&found),
        ["construct-missing", "place-unnamed"],
        "{}",
        lines(&found)
    );
    let aux = entry(&witness, "octets_message_aux_port.scxml");
    witness["entries"][aux]["produced"]
        .as_array_mut()
        .expect("produced")
        .push(place);
    let moved = serde_json::to_string_pretty(&witness).expect("a witness is JSON");
    let found = violations(
        &suite,
        &export.types_module,
        &export.behaviour_module,
        &moved,
    );
    assert_eq!(
        codes(&found),
        ["construct-missing", "form"],
        "{}",
        lines(&found)
    );
    assert!(
        lines(&found).contains("octets_message_aux_port.scxml takes no octets in"),
        "{}",
        lines(&found)
    );
}

/// docs/adr/0102, section 1.4: a codec function is declared for a type a
/// system port carries alone; one declared for the record only the connected
/// control ports carry is found.
#[test]
fn a_codec_function_of_a_type_no_system_port_carries_is_found() {
    let suite = codecs_suite();
    let export = exported(&suite);
    let types = export.types_module.replacen(
        "external function enc_codecs_note(",
        "external function enc_codecs_signal(in codecs_signal msg) return octetstring;\n\
         external function enc_codecs_note(",
        1,
    );
    assert_ne!(types, export.types_module);
    let mut witness = witness_of(&export);
    let at = witness["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .position(|entry| {
            entry["construct"]["document"] == "codecs_signal.scxml" && entry["rule"] == "E1"
        })
        .expect("the signal's entry");
    witness["entries"][at]["produced"]
        .as_array_mut()
        .expect("produced")
        .push(serde_json::json!({
            "module": "codecs_suite_Types",
            "path": [{"external-function": "enc_codecs_signal"}]
        }));
    let text = serde_json::to_string_pretty(&witness).expect("a witness is JSON");
    let found = violations(&suite, &types, &export.behaviour_module, &text);
    assert_eq!(codes(&found), ["form"], "{}", lines(&found));
    assert!(
        lines(&found).contains("no system port carries codecs_signal"),
        "{}",
        lines(&found)
    );
}

/// docs/adr/0102, section 1.4 (E16): the behaviour module imports each
/// consumer's module a binding names. An import of a module no binding names
/// is a place no entry names, and the wrong form of one the suite's E16 entry
/// names; a bound module the behaviour module does not import leaves that
/// entry naming a place no module holds.
#[test]
fn an_import_of_a_consumer_module_is_held_to_the_bindings() {
    let found = codecs_changed(
        ("", ""),
        (
            "import from beacon_types all;",
            "import from other_types all;",
        ),
    );
    assert_eq!(
        codes(&found),
        ["location-dangling", "place-unnamed"],
        "{}",
        lines(&found)
    );
    let found = codecs_changed(("", ""), ("import from beacon_types all;\n", ""));
    assert_eq!(codes(&found), ["location-dangling"], "{}", lines(&found));
}

/// A suite whose components hold the states of one file by an
/// `<xi:include>`, and which includes a module parameter itself, is read
/// with the meaning the export reads it with: its export has no violation.
#[test]
fn an_export_of_states_two_components_include_has_no_violation() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let suite = write_suite_of_shared_states(dir.path());
    let export = exported(&suite);
    let found = violations(
        &suite,
        &export.types_module,
        &export.behaviour_module,
        &export.witness,
    );
    assert!(found.is_empty(), "{}", lines(&found));
}

/// An export wrong in what an include brought is found as one wrong
/// anywhere else, and named by the component that includes it, the row and
/// the file it is written in: here the second component does not log what the
/// entry of the shared state logs, and the first does.
#[test]
fn a_statement_of_an_included_state_left_out_of_one_component_is_found() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let suite = write_suite_of_shared_states(dir.path());
    let export = exported(&suite);
    let logged = "log(\"settling\");\n";
    assert_eq!(
        export.behaviour_module.matches(logged).count(),
        2,
        "{}",
        export.behaviour_module
    );
    let second = export
        .behaviour_module
        .find("function f_second_tester")
        .expect("the second component's function");
    let at = second
        + export.behaviour_module[second..]
            .find(logged)
            .expect("the statement");
    let changed = format!(
        "{}{}",
        &export.behaviour_module[..at],
        &export.behaviour_module[at + logged.len()..]
    );
    let found = violations(&suite, &export.types_module, &changed, &export.witness);
    let row = SETTLING
        .lines()
        .position(|line| line.contains("<state id=\"settling\""))
        .expect("the state")
        + 1;
    let named = format!(
        "second_tester.scxml state 'settling' / onentry 1 / log 1 (row {row} of \
         shared/settling.xml)"
    );
    assert!(lines(&found).contains(&named), "{}", lines(&found));
    assert!(!lines(&found).contains("probe_tester"), "{}", lines(&found));
}

/// A part of one state that ends the case of [`write_suite_that_includes`],
/// its default namespace the SCXML one.
const SETTLED: &str = r#"<fragment xmlns="http://www.w3.org/2005/07/scxml">
  <state id="settled"><transition target="done"/></state>
</fragment>
"#;

/// The export's code for the refusal of `suite`, exported with
/// `include_dirs`.
fn export_refusal(suite: &Path, include_dirs: &[PathBuf]) -> String {
    match export_suite(suite, include_dirs) {
        Err(ExportError::Refused(refused)) => {
            let records = refused.to_diagnostics();
            let record =
                serde_json::to_value(records[0].written_by(sce_build::GENERATOR_SOURCE_DIGEST))
                    .expect("a record is JSON");
            record["code"].as_str().expect("a code").to_string()
        }
        Err(ExportError::NotASuite(what)) => panic!("{what}"),
        Ok(_) => panic!("{} is exported", suite.display()),
    }
}

/// What the validator says of the documents of the suite `probe_suite.scxml`
/// in `directory`, which it does not read.
fn reading_refusal(directory: &Directory) -> String {
    match Documents::read(directory, "probe_suite.scxml") {
        Ok(_) => panic!("the suite is read"),
        Err(error) => error.to_string(),
    }
}

/// The names the witness of `export` gives the files of the constructs an
/// include brought, each once.
fn included_files(export: &Ttcn3Export) -> Vec<String> {
    let mut files: Vec<String> = witness_of(export)["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .filter_map(|entry| entry["construct"].get("file"))
        .map(|file| file.as_str().expect("a file is a text").to_string())
        .collect();
    files.sort_unstable();
    files.dedup();
    files
}

/// Each form of an include the subset does not accept
/// (docs/SCE_ACCEPTED_SUBSET.md §2.7) is refused by the export and, by a
/// reader that shares nothing with it, by the validator, which names the row
/// and what is wrong there.
#[test]
fn an_include_the_subset_does_not_accept_is_refused_by_both_readers() {
    /// The files beside a document, each by its name and its text.
    type Files = Vec<(String, String)>;
    let chain = |files: usize| -> Files {
        (1..=files)
            .map(|at| {
                let text = if at == files {
                    SETTLED.to_string()
                } else {
                    format!(
                        "<fragment xmlns:xi=\"http://www.w3.org/2001/XInclude\">\
                         <xi:include href=\"{}.xml\"/></fragment>",
                        at + 1
                    )
                };
                (format!("{at}.xml"), text)
            })
            .collect()
    };
    let part = |name: &str, text: &str| vec![(name.to_string(), text.to_string())];
    let settled = || part("part.xml", SETTLED);
    let cases: Vec<(&str, Files, &str, &str)> = vec![
        (
            "<xi:include/>",
            settled(),
            "xml/xinclude-missing-href",
            "has no href",
        ),
        (
            "<xi:include href=\"\"/>",
            settled(),
            "xml/xinclude-missing-href",
            "has no href",
        ),
        (
            "<xi:include href=\"part.xml\" parse=\"text\"/>",
            settled(),
            "xml/xinclude-unsupported",
            "has parse=\"text\"",
        ),
        (
            "<xi:include href=\"part.xml\" xpointer=\"element(/1/1)\"/>",
            settled(),
            "xml/xinclude-unsupported",
            "has an xpointer",
        ),
        (
            "<xi:include href=\"part.xml\"><xi:fallback/></xi:include>",
            settled(),
            "xml/xinclude-unsupported",
            "holds an <xi:fallback>",
        ),
        (
            "<xi:include href=\"part.xml\"/>",
            part("part.xml", "<state id=\"alone\"/>"),
            "xml/xinclude-unsupported",
            "<state>, which holds none",
        ),
        (
            "<xi:include href=\"absent.xml\"/>",
            settled(),
            "xml/xinclude-not-found",
            "the file 'absent.xml' of an <xi:include> cannot be read",
        ),
        (
            "<xi:include href=\"parts\"/>",
            part("parts/part.xml", SETTLED),
            "xml/xinclude-read-error",
            "the file 'parts' of an <xi:include> cannot be read",
        ),
        (
            "<xi:include href=\"part.xml\"/>",
            part("part.xml", "<fragment><state></fragment>"),
            "xml/xinclude-malformed",
            "part.xml",
        ),
        (
            "<xi:include href=\"part.xml\"/>",
            part(
                "part.xml",
                "<fragment xmlns:xi=\"http://www.w3.org/2001/XInclude\">\
                 <xi:include href=\"part.xml\"/></fragment>",
            ),
            "xml/xinclude-cycle",
            "includes 'part.xml', which includes it",
        ),
        (
            "<xi:include href=\"1.xml\"/>",
            chain(10),
            "xml/xinclude-too-deep",
            "the last of 9 files included one inside another",
        ),
    ];
    for (written, files, code, said) in cases {
        let dir = tempfile::tempdir().expect("a scratch directory");
        let suite = write_suite_that_includes(dir.path(), &format!("  {written}\n"));
        for (name, text) in &files {
            write_file(dir.path(), name, text);
        }
        assert_eq!(export_refusal(&suite, &[]), code, "{written}: {files:?}");
        let refusal = reading_refusal(&Directory::new(dir.path()));
        assert!(refusal.contains(said), "{written}: {refusal}");
    }
}

/// The export expands the includes of a suite and of a test component, and
/// of no other document: one in a port type is refused by both readers.
#[test]
fn an_include_in_a_document_of_another_kind_is_refused_by_both_readers() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let suite = write_suite_that_includes(dir.path(), "");
    write_file(dir.path(), "part.xml", SETTLED);
    let port = dir.path().join("probe_port.scxml");
    let text = std::fs::read_to_string(&port).expect("the port type");
    std::fs::write(
        &port,
        text.replacen(
            "</scxml>",
            "  <xi:include xmlns:xi=\"http://www.w3.org/2001/XInclude\" href=\"part.xml\"/>\n</scxml>",
            1,
        ),
    )
    .expect("the port type is written");
    assert_eq!(export_refusal(&suite, &[]), "xml/preprocessor-not-run");
    let refusal = reading_refusal(&Directory::new(dir.path()));
    assert!(
        refusal.contains("probe_port.scxml") && refusal.contains("it holds an <xi:include>"),
        "{refusal}"
    );
}

/// Each form of an include the subset accepts is read by both readers with
/// one meaning: the export has no violation, and the witness names the file
/// that was read by its way from the suite's directory.
#[test]
fn an_include_the_subset_accepts_is_read_by_both_readers() {
    let xi = "xmlns:xi=\"http://www.w3.org/2001/XInclude\"";
    let held = |dir: &Path, include_dirs: &[PathBuf], suite: &Path| {
        let export = export_suite(suite, include_dirs).unwrap_or_else(|refused| match refused {
            ExportError::Refused(e) => panic!("{} is refused: {e:?}", dir.display()),
            ExportError::NotASuite(what) => panic!("{what}"),
        });
        let found = validate(
            suite,
            include_dirs,
            &Export {
                types_module: &export.types_module,
                behaviour_module: &export.behaviour_module,
                witness: &export.witness,
            },
        )
        .unwrap_or_else(|error| panic!("{} is not validated: {error}", suite.display()));
        assert!(found.is_empty(), "{}", lines(&found));
        included_files(&export)
    };

    // One inside another, as many as are read; `parse` as it is by default; a
    // part that names no namespace, which its place gives it.
    let dir = tempfile::tempdir().expect("a scratch directory");
    let suite = write_suite_that_includes(
        dir.path(),
        "  <xi:include href=\"parts/1.xml\" parse=\"xml\"/>\n",
    );
    for at in 1..9 {
        write_file(
            dir.path(),
            &format!("parts/{at}.xml"),
            &format!(
                "<fragment {xi}><xi:include href=\"{}.xml\"/></fragment>",
                at + 1
            ),
        );
    }
    write_file(
        dir.path(),
        "parts/9.xml",
        "<fragment>\n<state id=\"settled\"><transition target=\"done\"/></state></fragment>",
    );
    assert_eq!(held(dir.path(), &[], &suite), ["parts/9.xml"]);

    // Out of the suite's directory, by a relative path and by an absolute one.
    for absolute in [false, true] {
        let dir = tempfile::tempdir().expect("a scratch directory");
        write_file(dir.path(), "common/settled.xml", SETTLED);
        let href = if absolute {
            dir.path().join("common/settled.xml").display().to_string()
        } else {
            "../common/settled.xml".to_string()
        };
        let below = dir.path().join("suites");
        std::fs::create_dir(&below).expect("the suite's directory");
        let suite =
            write_suite_that_includes(&below, &format!("  <xi:include href=\"{href}\"/>\n"));
        assert_eq!(
            held(&below, &[], &suite),
            ["../common/settled.xml"],
            "{href}"
        );
    }

    // From the working directory, where nothing nearer has the file: the
    // witness names the file that was read, not the name it was asked by.
    let fixture = "tests/fixtures/ttcn3_export/shared/settled.xml";
    assert!(
        Path::new(fixture).is_file(),
        "the tests run in the directory of their package"
    );
    let dir = tempfile::tempdir().expect("a scratch directory");
    let suite =
        write_suite_that_includes(dir.path(), &format!("  <xi:include href=\"{fixture}\"/>\n"));
    let files = held(dir.path(), &[], &suite);
    let [file] = files.as_slice() else {
        panic!("{files:?}");
    };
    assert!(
        file.starts_with("../") && file.ends_with(&format!("/{fixture}")),
        "{file}"
    );
}

/// The include directories of an export are searched for what the suite
/// includes and for nothing a component does, by both readers.
#[test]
fn an_include_directory_is_searched_for_the_suite_alone_by_both_readers() {
    let common = tempfile::tempdir().expect("a scratch directory");
    write_file(
        common.path(),
        "limits.xml",
        "<fragment xmlns:sce=\"http://sce.dev/ext\">\n\
         <sce:module-parameter id=\"limit\" type=\"uint8\" value=\"1\"/></fragment>\n",
    );
    write_file(common.path(), "settled.xml", SETTLED);
    let include_dirs = [common.path().to_path_buf()];

    let dir = tempfile::tempdir().expect("a scratch directory");
    let suite = write_suite_that_includes(dir.path(), "");
    let text = std::fs::read_to_string(&suite).expect("the suite");
    std::fs::write(
        &suite,
        text.replacen(
            "  <sce:execute",
            "  <xi:include xmlns:xi=\"http://www.w3.org/2001/XInclude\" href=\"limits.xml\"/>\n  \
             <sce:execute",
            1,
        ),
    )
    .expect("the suite is written");
    let export = export_suite(&suite, &include_dirs)
        .unwrap_or_else(|_| panic!("{} is exported", suite.display()));
    let export_of = |export: &Ttcn3Export| {
        validate(
            &suite,
            &include_dirs,
            &Export {
                types_module: &export.types_module,
                behaviour_module: &export.behaviour_module,
                witness: &export.witness,
            },
        )
    };
    let found = export_of(&export).expect("the suite is validated");
    assert!(found.is_empty(), "{}", lines(&found));
    assert!(
        export.behaviour_module.contains("limit"),
        "{}",
        export.behaviour_module
    );
    assert_eq!(export_refusal(&suite, &[]), "xml/xinclude-not-found");
    let alone = Directory::new(dir.path());
    assert!(reading_refusal(&alone).contains("'limits.xml'"));

    let dir = tempfile::tempdir().expect("a scratch directory");
    let suite = write_suite_that_includes(dir.path(), "  <xi:include href=\"settled.xml\"/>\n");
    assert_eq!(
        export_refusal(&suite, &include_dirs),
        "xml/xinclude-not-found"
    );
    let refusal = reading_refusal(&Directory::new(dir.path()).searching(&include_dirs));
    assert!(refusal.contains("'settled.xml'"), "{refusal}");
}

/// A witness that names an included state by the document alone, by another
/// file or by another row names no construct of the suite, and leaves the
/// one it should have named without its entry.
#[test]
fn a_witness_wrong_in_where_an_included_state_is_written_is_found() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let suite = write_suite_of_shared_states(dir.path());
    let export = exported(&suite);
    type Change = fn(&mut serde_json::Value);
    let changes: [(&str, Change); 3] = [
        ("no file", |construct| {
            construct
                .as_object_mut()
                .expect("a construct")
                .remove("file")
                .expect("the file of an included state");
        }),
        ("another file", |construct| {
            construct["file"] = serde_json::json!("settling.xml");
        }),
        ("another row", |construct| {
            let line = construct["line"].as_u64().expect("a row");
            construct["line"] = serde_json::json!(line + 1);
        }),
    ];
    for (what, change) in changes {
        let mut witness = witness_of(&export);
        let entry = position(&witness, "state 'settling'", "E6");
        change(&mut witness["entries"][entry]["construct"]);
        let text = serde_json::to_string_pretty(&witness).expect("a witness is JSON");
        let found = violations(
            &suite,
            &export.types_module,
            &export.behaviour_module,
            &text,
        );
        let codes = codes(&found);
        assert!(
            codes.contains(&"construct-dangling") && codes.contains(&"construct-missing"),
            "{what}:\n{}",
            lines(&found)
        );
    }
}
