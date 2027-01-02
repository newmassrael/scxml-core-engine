// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The suite image (docs/adr/0242, D3; docs/SCE_SUITE_IMAGE.md): a component's
//! rows are the rows of `DocumentTables::of`, its bytes are a function of it,
//! and bytes that are not an image are refused.

use std::path::{Path, PathBuf};

use sce_build::document_tables::{DocumentTables, StateKind, TargetRef};
use sce_build::forge::expr::program_tree::{Class, Instr, Stmt, TimerStart};
use sce_build::generator::Language;
use sce_build::model::SCXMLModel;
use sce_build::suite_image::program::{Content, VariableStart};
use sce_build::suite_image::template::Matcher;
use sce_build::suite_image::types::{IntType, TypeDescriptor};
use sce_build::suite_image::{
    ImageComponent, ImageError, Provenance, SuiteImage, ABSENT, SECOND_BIT, SUITE_IMAGE_STATUS,
    TARGET_NONE, TOP_BIT,
};
use sce_build::test_component::snapshot::SnapshotBranch;
use sce_build::test_component::Verdict;

fn profile_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile")
}

/// Every test component under `dir` the C++ lane lowers, with its name.
fn components(dir: &Path, found: &mut Vec<(String, SCXMLModel)>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            components(&path, found);
            continue;
        }
        if path
            .extension()
            .is_none_or(|extension| extension != "scxml")
        {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("fixture");
        let name = path
            .file_stem()
            .expect("stem")
            .to_string_lossy()
            .into_owned();
        if name.starts_with("refused_") || !text.contains("sce:kind=\"test-component\"") {
            continue;
        }
        let mut parser = sce_build::statechart_parser(&[], None);
        let model = parser
            .parse_file(path.to_str().expect("path"))
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        if let Ok(lowered) = sce_build::test_component::snapshot::lower(&model, Language::Cpp) {
            found.push((name, lowered));
        }
    }
}

fn lowered_components() -> Vec<(String, SCXMLModel)> {
    let mut found = Vec::new();
    components(&profile_dir(), &mut found);
    assert!(
        found.len() >= 10,
        "only {} components were lowered",
        found.len()
    );
    found
}

fn image_of(found: &[(String, SCXMLModel)]) -> SuiteImage {
    SuiteImage {
        provenance: Provenance {
            generator: "g".repeat(64),
            documents: "d".repeat(64),
        },
        types: Vec::new(),
        configurations: Vec::new(),
        test_cases: Vec::new(),
        templates: Vec::new(),
        suite: None,
        components: found
            .iter()
            .map(|(name, model)| {
                ImageComponent::of(name, model).unwrap_or_else(|error| panic!("{name}: {error}"))
            })
            .collect(),
    }
}

fn targets_of(component: &ImageComponent, word: u16) -> Vec<TargetRef> {
    let decode = |word: u16| {
        if word & TOP_BIT != 0 {
            TargetRef::History(word & !TOP_BIT)
        } else {
            TargetRef::State(word)
        }
    };
    if word == TARGET_NONE {
        Vec::new()
    } else if word & SECOND_BIT != 0 && word & TOP_BIT == 0 {
        let at = usize::from(word & !SECOND_BIT);
        let count = usize::from(component.pool[at]);
        component.pool[at + 1..at + 1 + count]
            .iter()
            .map(|&entry| decode(entry))
            .collect()
    } else {
        vec![decode(word)]
    }
}

/// The rows read back from the bytes are the rows of the tables, and each
/// transition is enabled by the events the selection answers.
#[test]
fn the_rows_of_an_image_are_the_rows_of_the_tables() {
    let found = lowered_components();
    let bytes = image_of(&found).to_bytes().expect("bytes");
    let read = SuiteImage::from_bytes(&bytes).expect("read");
    assert_eq!(read.components.len(), found.len());

    for ((name, model), component) in found.iter().zip(&read.components) {
        let tables = DocumentTables::of(model).expect("tables");
        assert_eq!(&component.name, name);
        assert_eq!(component.initial, tables.initial, "{name}");
        assert_eq!(component.bounds, tables.bounds, "{name}");

        assert_eq!(component.states.len(), tables.states.len(), "{name}");
        for (row, state) in component.states.iter().zip(&tables.states) {
            assert_eq!(row.name, state.id, "{name}");
            assert_eq!(row.parent, state.parent.unwrap_or(ABSENT), "{name}");
            assert_eq!(row.last_descendant, state.last_descendant, "{name}");
            let kind = match row.kind_initial >> 14 {
                0 => StateKind::Atomic,
                1 => StateKind::Compound,
                2 => StateKind::Parallel,
                _ => StateKind::Final,
            };
            assert_eq!(kind, state.kind, "{name}");
            let initial = row.kind_initial & ABSENT;
            assert_eq!(initial, state.initial.unwrap_or(ABSENT), "{name}");
        }
        assert_eq!(component.histories.len(), tables.histories.len(), "{name}");
        for (row, history) in component.histories.iter().zip(&tables.histories) {
            assert_eq!(row.deep_parent & !TOP_BIT, history.parent, "{name}");
            assert_eq!(row.deep_parent & TOP_BIT != 0, history.deep, "{name}");
            assert_eq!(row.default_transition, history.default, "{name}");
        }
        assert_eq!(
            component.transitions.len(),
            tables.transitions.len(),
            "{name}"
        );
        for (row, transition) in component.transitions.iter().zip(&tables.transitions) {
            let source = row.flags_source & ABSENT;
            assert_eq!(source, transition.source.unwrap_or(ABSENT), "{name}");
            assert_eq!(row.flags_source & TOP_BIT != 0, transition.internal);
            assert_eq!(row.flags_source & SECOND_BIT != 0, transition.has_content);
            assert_eq!(
                targets_of(component, row.targets),
                tables.targets[transition.targets.range()],
                "{name}"
            );
        }

        let events: Vec<&str> = model.events.iter().map(String::as_str).collect();
        assert_eq!(component.events, events, "{name}");
        let selection = tables.selection(model, &events).expect("selection");
        assert_eq!(component.selection.first_written, selection.first_written);
        let null = events.len() as u16;
        for (&at, numbers) in component.selection.triggers.iter().zip(&selection.triggers) {
            let listed: Vec<u16> = if at == ABSENT {
                Vec::new()
            } else {
                let at = usize::from(at);
                let count = usize::from(component.selection.trigger_events[at]);
                component.selection.trigger_events[at + 1..at + 1 + count].to_vec()
            };
            let mut expected: Vec<u16> = numbers
                .iter()
                .map(|&event| if event == null { 0 } else { event + 1 })
                .collect();
            expected.sort_unstable();
            assert_eq!(listed, expected, "{name}");
        }
    }
}

/// Every test suite under `dir` that is no refusal fixture.
fn suites(dir: &Path, found: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            suites(&path, found);
            continue;
        }
        let name = path
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        if path
            .extension()
            .is_some_and(|extension| extension == "scxml")
            && !name.starts_with("refused_")
            && std::fs::read_to_string(&path)
                .expect("fixture")
                .contains("sce:kind=\"test-suite\"")
        {
            found.push(path);
        }
    }
}

fn provenance() -> Provenance {
    Provenance {
        generator: "g".repeat(64),
        documents: "d".repeat(64),
    }
}

fn compiled(path: &Path) -> Result<SuiteImage, String> {
    sce_build::compile_suite_image(
        path,
        &[],
        &sce_build::ForgeCompileOptions::default(),
        provenance(),
    )
    .map_err(|error| format!("{error}"))
}

/// Every suite of the profile's fixtures that C++ generates is read into an
/// image, which reads back as it was made and is the same bytes each time.
#[test]
fn every_suite_c_plus_plus_generates_has_an_image() {
    let mut found = Vec::new();
    suites(&profile_dir(), &mut found);
    assert!(found.len() >= 5, "only {} suites were found", found.len());

    let mut refusals = Vec::new();
    let mut images = 0;
    for path in &found {
        let generated = sce_build::compile_forge_file(
            path,
            Language::Cpp,
            &[],
            &sce_build::ForgeCompileOptions::default(),
        );
        if generated.is_err() {
            continue;
        }
        match compiled(path) {
            Ok(image) => {
                images += 1;
                let bytes = image.to_bytes().expect("bytes");
                let read = SuiteImage::from_bytes(&bytes)
                    .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
                assert_eq!(read, image, "{}", path.display());
                let again = compiled(path).expect("the image again");
                assert_eq!(
                    again.to_bytes().expect("bytes"),
                    bytes,
                    "{}",
                    path.display()
                );
            }
            Err(refusal) => refusals.push(format!("{}: {refusal}", path.display())),
        }
    }
    assert!(refusals.is_empty(), "no image of:\n{}", refusals.join("\n"));
    assert!(images >= 5, "only {images} images were made");
}

/// The tables of the job suite are the tables of its documents: its
/// executions name its test cases, each of which names a configuration, whose
/// component types name components of the image.
#[test]
fn the_tables_of_a_suite_are_the_tables_of_its_documents() {
    let image = compiled(&profile_dir().join("job_suite.scxml")).expect("image");
    let suite = image.suite.as_ref().expect("a suite");
    assert_eq!(suite.name, "job_suite");
    assert!(!suite.executes.is_empty());
    for execute in &suite.executes {
        let case = &image.test_cases[execute.test_case as usize];
        let configuration = &image.configurations[case.configuration as usize];
        let mtc = &configuration.component_types[configuration.mtc as usize];
        assert!((mtc.component as usize) < image.components.len());
    }
}

/// The behaviour of job_tester is in its image: the values its variables start
/// at, what its states and branches run, and what each branch matches.
#[test]
fn a_component_runs_what_its_document_says() {
    let image = compiled(&profile_dir().join("job_suite.scxml")).expect("image");
    let tester = image
        .components
        .iter()
        .find(|component| component.name == "job_tester")
        .expect("the suite's main component");
    let program = &tester.program;

    let variables: Vec<&str> = program
        .variables
        .iter()
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(variables, ["elapsed_limit", "elapsed"]);
    let VariableStart::Parameter(ty) = program.variables[0].1 else {
        panic!("a module parameter: {:?}", program.variables[0].1);
    };
    assert_eq!(
        image.types[ty as usize],
        TypeDescriptor::Int(IntType {
            bits: 32,
            signed: false
        }),
        "the type job_tester.scxml declares for elapsed_limit"
    );
    assert_eq!(
        program.variables[1].1,
        VariableStart::Value(Instr::Int(
            Class::Int {
                signed: false,
                bits: 32
            },
            0
        ))
    );

    let state = |name: &str| {
        tester
            .states
            .iter()
            .position(|row| row.name == name)
            .unwrap_or_else(|| panic!("the state {name}"))
    };
    let entry = &program.states[state("requesting")].entry[0];
    assert!(
        matches!(&entry[0], Content::Send { port, .. } if port == "sut"),
        "{entry:?}"
    );
    assert_eq!(
        entry[1],
        Content::Statement(Stmt::StartTimer(
            "deadline".to_string(),
            TimerStart::Micros(2_000_000)
        )),
        "the lowering of §12.3 gives a start with no duration its timer's"
    );
    assert_eq!(
        program.states[state("settling")].entry[0],
        [Content::Statement(Stmt::StartTimer(
            "settle".to_string(),
            TimerStart::Micros(500_000)
        ))]
    );

    let received = program
        .transitions
        .iter()
        .find(|transition| {
            matches!(
                transition.branch,
                Some(SnapshotBranch::Receive {
                    template: Some(_),
                    ..
                })
            )
        })
        .expect("the receive branch");
    assert_eq!(
        received.guard.matched,
        Some(vec![Instr::Field("elapsed_limit".to_string())])
    );
    assert!(
        matches!(
            &received.content[..],
            [
                Content::Statement(Stmt::StopTimer(_)),
                Content::Statement(Stmt::Assign(Instr::Field(_), _)),
                Content::Send { .. }
            ]
        ),
        "{:?}",
        received.content
    );

    let verdicts: Vec<Verdict> = program
        .transitions
        .iter()
        .flat_map(|transition| &transition.content)
        .filter_map(|content| match content {
            Content::Statement(Stmt::SetVerdict(verdict, _)) => Some(*verdict),
            _ => None,
        })
        .collect();
    assert_eq!(verdicts, [Verdict::Fail, Verdict::Pass]);
}

/// The templates job_tester sends and receives by are in the image: a matcher
/// for each, and a value for the specific ones.
#[test]
fn a_template_matches_what_its_document_says() {
    let image = compiled(&profile_dir().join("job_suite.scxml")).expect("image");
    let template = |name: &str| {
        image
            .templates
            .iter()
            .find(|template| template.name == name)
            .unwrap_or_else(|| panic!("the template {name}"))
    };
    let report = template("job_report");
    assert!(report.value.is_some(), "a specific template");

    let every = template("every_matcher");
    assert_eq!(every.value, None);
    assert_eq!(every.parameters.len(), 1);
    let Matcher::All(fields) = &every.matcher else {
        panic!("a record is matched field by field: {:?}", every.matcher);
    };
    assert_eq!(fields.len(), 6, "a matcher for each field");
    // `any-value` with `ifpresent` and a length holds where `note` is absent.
    assert!(
        matches!(&fields[1], Matcher::Any(parts) if matches!(parts[0], Matcher::Absent(_))),
        "{:?}",
        fields[1]
    );
    assert!(matches!(&fields[4], Matcher::Absent(_)), "{:?}", fields[4]);
    assert!(
        fields
            .iter()
            .any(|f| matches!(f, Matcher::Template { unit, .. } if unit == "elapsed_at_most")),
        "{fields:?}"
    );
    assert!(image
        .templates
        .iter()
        .any(|template| template.name == "elapsed_at_most"));

    // The image that holds them reads back.
    let bytes = image.to_bytes().expect("bytes");
    assert_eq!(SuiteImage::from_bytes(&bytes).expect("read"), image);
}

/// The files of the profile's test components C++ lowers.
fn component_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
            .expect("fixtures")
            .map(|entry| entry.expect("entry").path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(&path, found);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "scxml")
                && !path
                    .file_name()
                    .expect("name")
                    .to_string_lossy()
                    .starts_with("refused_")
                && std::fs::read_to_string(&path)
                    .expect("fixture")
                    .contains("sce:kind=\"test-component\"")
            {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    walk(&profile_dir(), &mut found);
    found
}

/// Every test component of the profile's fixtures the C++ lane generates has a
/// program: none needs a construct the instruction set has no form for.
#[test]
fn every_test_component_has_a_program() {
    let mut refused = Vec::new();
    let mut programs = 0;
    for path in component_files() {
        let generated = sce_build::statechart_parser(&[], None)
            .parse_file(path.to_str().expect("path"))
            .ok()
            .is_some_and(|model| {
                sce_build::test_component::snapshot::lower(&model, Language::Cpp).is_ok()
            });
        if !generated {
            continue;
        }
        match sce_build::compile_image_component(&path, &sce_build::ForgeCompileOptions::default())
        {
            Ok(_) => programs += 1,
            Err(refusal) => refused.push(format!("{}: {refusal}", path.display())),
        }
    }
    assert_eq!(
        refused,
        Vec::<String>::new(),
        "{programs} components had a program"
    );
    assert!(programs >= 10, "only {programs} programs");
}

/// The image of one document of the fixtures.
fn document_image(file: &str) -> Result<SuiteImage, String> {
    sce_build::compile_document_image(
        &profile_dir().join(file),
        &[],
        &sce_build::ForgeCompileOptions::default(),
        provenance(),
    )
    .map_err(|error| format!("{error}"))
}

/// Each document of the profile has an image of what it reaches and no more,
/// with the same rows and templates as the suite's image holds of it, which
/// reads back as it was made; a document of another kind has none.
#[test]
fn a_document_has_the_image_of_what_it_reaches() {
    let suite = compiled(&profile_dir().join("job_suite.scxml")).expect("the suite's image");
    let made = |file: &str| {
        let image = document_image(file).unwrap_or_else(|error| panic!("{file}: {error}"));
        assert!(image.suite.is_none(), "{file}: only a suite's holds one");
        let read = SuiteImage::from_bytes(&image.to_bytes().expect("bytes"))
            .unwrap_or_else(|error| panic!("{file}: {error}"));
        assert_eq!(read, image, "{file}");
        for component in &image.components {
            let held = suite
                .components
                .iter()
                .find(|held| held.name == component.name)
                .unwrap_or_else(|| panic!("{file}: {} is not in the suite", component.name));
            assert_eq!(component.states, held.states, "{file}");
            assert_eq!(component.transitions, held.transitions, "{file}");
            assert_eq!(component.selection, held.selection, "{file}");
        }
        for template in &image.templates {
            assert!(
                suite
                    .templates
                    .iter()
                    .any(|held| held.name == template.name),
                "{file}: {} is not in the suite",
                template.name
            );
        }
        image
    };

    let tester = made("job_tester.scxml");
    assert_eq!(tester.components.len(), 1);
    assert_eq!(tester.components[0].name, "job_tester");
    assert!(!tester.templates.is_empty(), "the templates it uses");
    assert!(tester.configurations.is_empty() && tester.test_cases.is_empty());

    let template = made("job_report.scxml");
    assert!(template.components.is_empty());
    assert!(!template.templates.is_empty());

    let configuration = made("tester_and_helper.scxml");
    assert_eq!(configuration.configurations.len(), 1);
    assert!(configuration.test_cases.is_empty());
    assert_eq!(configuration.components.len(), 2);

    let case = made("completes_in_time.scxml");
    assert_eq!(case.test_cases.len(), 1);
    assert_eq!(case.configurations.len(), 1);
    assert_eq!(case.components.len(), 2);

    for other in ["job_port.scxml", "job_status.scxml"] {
        let refusal = document_image(other).expect_err(other);
        assert!(refusal.contains("has no image"), "{other}: {refusal}");
    }
    assert_eq!(
        document_image("job_suite.scxml").expect("image"),
        suite,
        "a suite's document image is its suite image"
    );
}

/// A branch's value redirect reads parts of the message where they stand, and
/// a loop over a list of the message reads the list, each crossing no unit.
#[test]
fn a_part_of_a_message_is_read_where_it_stands() {
    let compiled = |file: &str| {
        sce_build::compile_image_component(
            &profile_dir().join("received").join(file),
            &sce_build::ForgeCompileOptions::default(),
        )
        .unwrap_or_else(|error| panic!("{file}: {error}"))
    };
    let storer = compiled("line_storer.scxml");
    let take = &storer
        .program
        .transitions
        .iter()
        .find(|transition| !transition.take.is_empty())
        .expect("the receive branch")
        .take;
    let written: Vec<String> = take.iter().map(Stmt::to_string).collect();
    assert_eq!(
        written,
        [
            r#"(assign (field "item") (member (payload) "sku"))"#,
            r#"(assign (field "count") (member (payload) "quantity"))"#,
            r#"(assign (field "paint") (member (payload) "color"))"#,
        ]
    );

    let reader = compiled("parts_reader.scxml");
    let loops: Vec<&str> = reader
        .program
        .transitions
        .iter()
        .flat_map(|transition| &transition.content)
        .filter_map(|content| match content {
            Content::Foreach { head, .. } => Some(head.item.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(loops, ["blob", "cells", "row"]);
}

/// Two emissions of the same components are the same bytes, and reading an
/// image and writing it again gives it back.
#[test]
fn an_image_is_a_function_of_what_it_holds() {
    let found = lowered_components();
    let first = image_of(&found).to_bytes().expect("bytes");
    let again = image_of(&found).to_bytes().expect("bytes");
    assert_eq!(first, again);
    let reread = SuiteImage::from_bytes(&first).expect("read");
    assert_eq!(reread.to_bytes().expect("bytes"), first);
}

/// An image cut short anywhere, and one of another version or with a byte past
/// its end, is refused and not read in part.
#[test]
fn bytes_that_are_not_an_image_are_refused() {
    let found = lowered_components();
    let bytes = image_of(&found[..1]).to_bytes().expect("bytes");
    for length in 0..bytes.len() {
        assert!(
            matches!(
                SuiteImage::from_bytes(&bytes[..length]),
                Err(ImageError::Malformed(_))
            ),
            "a prefix of {length} bytes was read"
        );
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(SuiteImage::from_bytes(&longer).is_err());
    let mut another_version = bytes.clone();
    another_version[8] = 2;
    assert!(SuiteImage::from_bytes(&another_version).is_err());
    let mut another_magic = bytes;
    another_magic[0] = b'X';
    assert!(SuiteImage::from_bytes(&another_magic).is_err());
}

/// A row that names a state the component has not is refused.
#[test]
fn a_row_that_names_what_is_not_there_is_refused() {
    let found = lowered_components();
    let mut image = image_of(&found[..1]);
    image.components[0].states[0].last_descendant = 0x3000;
    let bytes = image.to_bytes().expect("bytes");
    assert!(matches!(
        SuiteImage::from_bytes(&bytes),
        Err(ImageError::Malformed(_))
    ));
}

/// The status the document states is the status the producer states
/// (SCE_WIRE_CONTRACTS.md).
#[test]
fn the_document_states_the_status_of_the_surface() {
    let document = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/SCE_SUITE_IMAGE.md"),
    )
    .expect("the document of the layout");
    let stated = document
        .lines()
        .find_map(|line| line.strip_prefix("x-sce-schema-status:"))
        .expect("a status line");
    assert_eq!(stated.trim(), SUITE_IMAGE_STATUS);
}

/// The PTCs a component creates are in its image with the states that invoke
/// them, and so is the length a macrostep is cut at (P9, docs/adr/0242, D6).
#[test]
fn a_component_creates_what_its_document_invokes() {
    let found = lowered_components();
    let bytes = image_of(&found).to_bytes().expect("bytes");
    let read = SuiteImage::from_bytes(&bytes).expect("read");

    let mut creators = 0;
    for ((name, model), component) in found.iter().zip(&read.components) {
        let declared = model
            .test_component
            .as_ref()
            .map_or(&[][..], |profile| profile.invocations.as_slice());
        let held: Vec<(&str, &str)> = component
            .invocations
            .iter()
            .map(|invocation| {
                (
                    component.states[usize::from(invocation.state)]
                        .name
                        .as_str(),
                    invocation.ptc.as_str(),
                )
            })
            .collect();
        let written: Vec<(&str, &str)> = declared
            .iter()
            .map(|invocation| {
                (
                    invocation.state.as_str(),
                    invocation.id.as_deref().expect("an id"),
                )
            })
            .collect();
        assert_eq!(held, written, "{name}");
        assert!(component.ceiling > 0, "{name}");
        creators += usize::from(!held.is_empty());
    }
    assert!(creators > 0, "no component of the fixtures creates a PTC");
}
