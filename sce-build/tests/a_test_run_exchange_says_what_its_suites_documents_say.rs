// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What an exchange of the test run protocol says of its suite is what the
//! suite's documents say (docs/adr/0247, D3 and D12). The exchanges under
//! `sce-build/tests/fixtures/test_run_exchanges/` are written by hand and
//! every backend's executable is held to them, so one that disagrees with its
//! documents would ask a runtime for a frame no suite has.
//!
//! The `suite` frame is worked out here from the documents: the features of the
//! suite's model, its module parameters with their words, their defaults and
//! their types, and for each test case what its components read and what its
//! configuration's maps hand the system adapter. The names a refusal gives, and
//! what a run says crossed, are held to the same documents.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::lane_corpus::{read, sce_build, unit_name, CorpusSuite, CORPUS};
use sce_build::forge::import_source::ImportSource;
use sce_build::forge::model::{
    octets_type_name, FeaturesModel, ForgeDocument, ForgeImport, ParsedForge, SceType,
    TestCaseModel, TestConfigurationModel, TestExecute, TestMapValue, TestPortMessage,
    TestPortTypeModel, TestSuiteModel,
};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::test_profile::decimal_integer;
use sce_build::forge::value_type::{TypeOf, ValueType};
use sce_build::presence_condition::{self, PresenceCondition};
use sce_build::DocumentLabel;
use serde_json::{json, Value};

/// The suite whose values a person is asked for. It is none of the corpus,
/// which every backend runs, until each hands an adapter what a map gives
/// (`codegen_matrix::MAP_PARAMETER_BACKENDS`).
const BENCH: &str = "tests/fixtures/test_profile/bench/bench_suite.scxml";

/// The suite whose system port takes in octets its codec does not read. It is
/// none of the corpus either, which every backend runs, until each reads the
/// messages of a codec (`codegen_matrix::CODEC_MESSAGE_BACKENDS`).
const UNREADABLE_OCTETS: &str =
    "tests/fixtures/test_profile/unreadable_octets/unreadable_octets_suite.scxml";

/// A document of a suite, as the parser reads it.
struct Document {
    path: PathBuf,
    parsed: ParsedForge,
}

impl Document {
    fn at(path: PathBuf) -> Self {
        let label = path.display().to_string();
        let parsed = parse_forge_with_imports(
            &read(&path),
            DocumentLabel {
                identifier: &unit_name(&path),
                diagnostic_label: &label,
            },
        )
        .unwrap_or_else(|e| panic!("{label} parses: {e:?}"))
        .unwrap_or_else(|| panic!("{label} is a forge document"));
        Document { path, parsed }
    }

    fn dir(&self) -> &Path {
        self.path.parent().expect("a document is in a directory")
    }

    /// The import named `alias`.
    fn import(&self, alias: &str) -> &ForgeImport {
        self.parsed
            .imports
            .iter()
            .find(|import| import.alias == alias)
            .unwrap_or_else(|| panic!("{} imports nothing as {alias}", self.path.display()))
    }

    /// The path of the document imported as `alias`.
    fn path_of(&self, alias: &str) -> PathBuf {
        self.dir().join(&self.import(alias).src)
    }

    /// The document imported as `alias`.
    fn imported(&self, alias: &str) -> Document {
        Document::at(self.path_of(alias))
    }

    fn of_another_kind(&self) -> ! {
        panic!(
            "{} is a {}",
            self.path.display(),
            self.parsed.document.kind()
        )
    }

    fn suite(&self) -> &TestSuiteModel {
        match &self.parsed.document {
            ForgeDocument::TestSuite(model) => model,
            _ => self.of_another_kind(),
        }
    }

    fn features(&self) -> &FeaturesModel {
        match &self.parsed.document {
            ForgeDocument::FeatureModel(model) => model,
            _ => self.of_another_kind(),
        }
    }

    fn test_case(&self) -> &TestCaseModel {
        match &self.parsed.document {
            ForgeDocument::TestCase(model) => model,
            _ => self.of_another_kind(),
        }
    }

    fn configuration(&self) -> &TestConfigurationModel {
        match &self.parsed.document {
            ForgeDocument::TestConfiguration(model) => model,
            _ => self.of_another_kind(),
        }
    }

    fn port_type(&self) -> &TestPortTypeModel {
        match &self.parsed.document {
            ForgeDocument::TestPortType(model) => model,
            _ => self.of_another_kind(),
        }
    }
}

/// The document of the suite named `name`, of the corpus, [`BENCH`] or
/// [`UNREADABLE_OCTETS`].
fn suite_named(name: &str) -> Document {
    let path = CORPUS
        .iter()
        .map(CorpusSuite::path)
        .chain([BENCH, UNREADABLE_OCTETS].map(|suite| sce_build().join(suite)))
        .find(|path| unit_name(path) == name)
        .unwrap_or_else(|| panic!("no document is known of the suite {name}"));
    Document::at(path)
}

/// Each test case of `suite` in run order: its place in the suite, its document
/// and the configuration it runs in.
fn test_cases(suite: &Document) -> Vec<(&TestExecute, Document, Document)> {
    suite
        .suite()
        .executes
        .iter()
        .map(|execute| {
            let case = suite.imported(&execute.test_case);
            let configuration = case.imported(&case.test_case().configuration);
            (execute, case, configuration)
        })
        .collect()
}

/// The module parameters the component `configuration` imports as `alias`
/// reads.
fn read_by(configuration: &Document, alias: &str) -> Vec<String> {
    let source = ImportSource::read(configuration.dir(), configuration.import(alias))
        .unwrap_or_else(|e| panic!("{alias} of {}: {e}", configuration.path.display()));
    let model = source
        .parse_test_component()
        .unwrap_or_else(|e| panic!("{alias} parses: {e:?}"))
        .unwrap_or_else(|| panic!("{alias} is a test component"));
    model
        .test_component
        .unwrap_or_else(|| panic!("{alias} declares what a test component has"))
        .module_parameters
}

/// The type `ty` of a module parameter of `suite` as a `suite` frame says it.
fn type_said(suite: &Document, ty: &ValueType) -> Value {
    match ty {
        TypeOf::Scalar(SceType::Enum(reference)) => {
            let declared = suite.imported(&reference.alias);
            let ForgeDocument::Enum(model) = &declared.parsed.document else {
                declared.of_another_kind()
            };
            let variants: Vec<&str> = model.variants.iter().map(|v| v.name.as_str()).collect();
            json!({"base": "enum", "name": unit_name(&declared.path), "variants": variants})
        }
        TypeOf::Scalar(scalar) => json!({"base": scalar.as_attr()}),
        TypeOf::Text { max } => json!({"base": "string", "bound": max.max.to_string()}),
        TypeOf::Bytes { max } => json!({"base": "bytes", "bound": max.max.to_string()}),
        other => panic!("{other} is no type of a module parameter"),
    }
}

/// The literal `written` of `ty` in the one text a value of it has in a
/// frame: octets in upper-case digits, a number with no zero before it, a text
/// as it is.
fn value_said(ty: &ValueType, written: &str) -> String {
    match ty {
        TypeOf::Text { .. } => written.to_string(),
        TypeOf::Bytes { .. } => written.trim().to_ascii_uppercase(),
        _ => match decimal_integer(written) {
            Some(number) => number.to_string(),
            None => written.trim().to_string(),
        },
    }
}

/// The `suite` frame of `suite` in `world`, as its documents say it.
fn suite_said(suite: &Document, world: &[&str]) -> Value {
    let model = suite.suite();
    let features = model.features.as_ref().map(|alias| suite.imported(alias));
    let declared = features.as_ref().map(|document| document.features());

    let selected = |requires: &Option<String>| match (requires, declared) {
        (None, _) => true,
        (Some(text), Some(declared)) => {
            let features = declared.feature_model();
            let chosen = features
                .select(world.iter().copied())
                .unwrap_or_else(|e| panic!("the world {world:?} is one: {e}"));
            let expr = presence_condition::parse(text).expect("a selection is a condition");
            PresenceCondition::resolve(&expr, &features)
                .expect("a selection names features of the model")
                .holds_in(&chosen)
        }
        (Some(text), None) => panic!("the selection {text} is over no model"),
    };

    let module_parameters: Vec<Value> = model
        .module_parameters
        .iter()
        .map(|parameter| {
            let mut said = json!({
                "name": parameter.id,
                "secret": parameter.secret,
                "type": type_said(suite, &parameter.parameter_type),
            });
            if let Some(description) = &parameter.description {
                said["description"] = json!(description);
            }
            if let Some(value) = &parameter.value {
                said["default"] = json!(value_said(&parameter.parameter_type, value));
            }
            said
        })
        .collect();

    let test_cases: Vec<Value> = test_cases(suite)
        .iter()
        .map(|(execute, case, configuration)| {
            let arrangement = configuration.configuration();
            let read: BTreeSet<String> = std::iter::once(&arrangement.mtc)
                .chain(arrangement.ptcs.iter().map(|ptc| &ptc.component))
                .flat_map(|alias| read_by(configuration, alias))
                .collect();
            let handed: BTreeSet<&str> = arrangement
                .maps
                .iter()
                .flat_map(|map| &map.params)
                .filter_map(|param| match &param.given {
                    TestMapValue::ModuleParameter(id) => Some(id.as_str()),
                    TestMapValue::Value(_) => None,
                })
                .collect();
            let mut said = json!({
                "name": case.test_case().name,
                "selected": selected(&execute.requires),
                "module_parameters": read,
                "test_bed_values": handed,
            });
            if let Some(description) = &case.test_case().description {
                said["description"] = json!(description);
            }
            if let Some(guard) = execute.guard_us {
                said["guard_us"] = json!(guard.to_string());
            }
            said
        })
        .collect();

    let features: Vec<Value> = declared
        .iter()
        .flat_map(|declared| &declared.features)
        .map(|feature| json!({"name": feature.name, "requires": feature.requires}))
        .collect();
    json!({
        "kind": "suite",
        "features": features,
        "module_parameters": module_parameters,
        "test_cases": test_cases,
    })
}

/// One exchange: its name, the suite it is of, the first request and the
/// frames, each line that is JSON.
struct Exchange {
    name: String,
    suite: String,
    request: Value,
    frames: Vec<Value>,
}

fn exchanges() -> Vec<Exchange> {
    let dir = sce_build().join("tests/fixtures/test_run_exchanges");
    let lines = |text: String| -> Vec<Value> {
        text.lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    };
    let mut exchanges: Vec<Exchange> = std::fs::read_dir(&dir)
        .expect("the exchanges are a directory")
        .map(|entry| {
            let dir = entry.expect("an entry").path();
            let index: Value = serde_json::from_str(&read(&dir.join("exchange.json")))
                .unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
            Exchange {
                name: unit_name(&dir),
                suite: text_of(&index["suite"]).to_string(),
                request: lines(read(&dir.join("stdin.jsonl")))
                    .into_iter()
                    .next()
                    .unwrap_or_default(),
                frames: lines(read(&dir.join("stdout.jsonl"))),
            }
        })
        .collect();
    exchanges.sort_by(|left, right| left.name.cmp(&right.name));
    exchanges
}

fn text_of(value: &Value) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("{value} is a text"))
}

/// The members `name` of the objects of the list `list`.
fn names(list: &Value) -> Vec<&str> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|one| text_of(&one["name"]))
        .collect()
}

/// `hello` names the suite and the version its document gives it, and a `suite`
/// frame is the one the documents say, member for member, in the world its
/// `describe` names. The exchanges describe two suites, one that uses every form
/// a document has for a person and one that uses none.
#[test]
fn an_exchange_describes_its_suite_as_the_documents_do() {
    let mut described = BTreeSet::new();
    for exchange in exchanges() {
        let suite = suite_named(&exchange.suite);
        for frame in &exchange.frames {
            if frame["kind"] == "hello" {
                let said = &frame["suite"];
                assert_eq!(said["name"], suite.suite().name, "{}", exchange.name);
                assert_eq!(
                    said.get("version").map(text_of),
                    suite.suite().version.as_deref(),
                    "{}",
                    exchange.name
                );
            }
            if frame["kind"] == "suite" {
                let world: Vec<&str> = exchange.request["world"]
                    .as_array()
                    .expect("a describe has its world")
                    .iter()
                    .map(text_of)
                    .collect();
                assert_eq!(*frame, suite_said(&suite, &world), "{}", exchange.name);
                described.insert(exchange.suite.clone());
            }
        }
    }
    assert_eq!(
        described,
        BTreeSet::from(["bench_suite".to_string(), "job_suite".to_string()])
    );
}

/// The refusals of an `end` stand in the order docs/adr/0247, D4, gives them:
/// features, test cases, module parameters, each in the order the suite
/// declares them, and what it does not declare after; and a name is refused as
/// `unknown` exactly where the documents declare none.
#[test]
fn a_refusal_names_what_the_documents_declare() {
    const SUBJECTS: [(&str, &str); 3] = [
        ("feature", "features"),
        ("test-case", "test_cases"),
        ("module-parameter", "module_parameters"),
    ];
    let mut refused = BTreeSet::new();
    for exchange in exchanges() {
        let Some(refusals) = exchange
            .frames
            .iter()
            .find_map(|frame| frame["refusals"].as_array())
        else {
            continue;
        };
        if refusals.iter().any(|one| one["subject"] == "request") {
            continue;
        }
        let said = suite_said(&suite_named(&exchange.suite), &[]);
        let mut owed = Vec::new();
        for (subject, list) in SUBJECTS {
            let declared = names(&said[list]);
            let of_the_subject: Vec<&Value> = refusals
                .iter()
                .filter(|one| one["subject"] == subject)
                .collect();
            for one in &of_the_subject {
                assert_eq!(
                    one["reason"] == "unknown",
                    !declared.contains(&text_of(&one["name"])),
                    "{}: {one}",
                    exchange.name
                );
            }
            owed.extend(declared.iter().flat_map(|name| {
                of_the_subject
                    .iter()
                    .filter(move |one| one["name"] == **name)
                    .copied()
            }));
            owed.extend(
                of_the_subject
                    .iter()
                    .filter(|one| one["reason"] == "unknown")
                    .copied(),
            );
        }
        assert_eq!(
            refusals.iter().collect::<Vec<_>>(),
            owed,
            "{}",
            exchange.name
        );
        refused.insert(exchange.name);
    }
    assert_eq!(
        refused,
        BTreeSet::from([
            "refuses_everything_that_does_not_fit".to_string(),
            "refuses_two_values".to_string(),
        ])
    );
}

/// The message types the port type of the system port `port` of
/// `configuration` carries where `travels` holds of the message, by the name a
/// trace and a log give them; none where the configuration has no such port.
fn carried(
    configuration: &Document,
    port: &str,
    travels: impl Fn(&TestPortMessage) -> bool,
) -> BTreeSet<String> {
    let Some(port) = configuration
        .configuration()
        .system_ports
        .iter()
        .find(|declared| declared.id == port)
    else {
        return BTreeSet::new();
    };
    let port_type = configuration.imported(&port.port_type);
    port_type
        .port_type()
        .messages
        .iter()
        .filter(|message| travels(message))
        .map(|message| match message.octets() {
            Some(max) => octets_type_name(max),
            None => unit_name(&port_type.path_of(&message.schema)),
        })
        .collect()
}

/// A run that started is of a test case of its suite: its MTC is of the type
/// the test case's configuration gives it, and what crossed, and what no
/// adapter took, is of a message type the system port it names carries that
/// way. A failure of a system port is of one the configuration declares.
#[test]
fn a_run_of_an_exchange_is_one_of_its_documents() {
    let mut started = BTreeSet::new();
    for exchange in exchanges() {
        let Some(name) = exchange
            .frames
            .iter()
            .find(|frame| frame["kind"] == "started")
            .map(|frame| text_of(&frame["test_case"]))
        else {
            continue;
        };
        let suite = suite_named(&exchange.suite);
        let cases = test_cases(&suite);
        let (_, _, configuration) = cases
            .iter()
            .find(|(_, case, _)| case.test_case().name == name)
            .unwrap_or_else(|| panic!("{}: {name} is of its suite", exchange.name));
        let arrangement = configuration.configuration();
        for frame in &exchange.frames {
            let crossed = [
                (&frame["crossing"], frame["direction"] != "input"),
                (&frame["unsent"], true),
            ];
            for (message, sent) in crossed {
                let Some(port) = message["port"].as_str() else {
                    continue;
                };
                let types = carried(configuration, port, |m| {
                    if sent {
                        m.direction.is_out()
                    } else {
                        m.direction.is_in()
                    }
                });
                assert!(
                    types.contains(text_of(&message["type"])),
                    "{}: {message} is one of {types:?}",
                    exchange.name
                );
            }
            let record = &frame["record"];
            if record["kind"] == "component-created" && record["component"] == "mtc" {
                assert_eq!(
                    text_of(&record["type"]),
                    unit_name(&configuration.path_of(&arrangement.mtc)),
                    "{}",
                    exchange.name
                );
            }
            if let Some(port) = frame["failure"]["system_port"].as_str() {
                assert!(
                    arrangement.system_ports.iter().any(|p| p.id == port),
                    "{}: {port} is a system port",
                    exchange.name
                );
            }
        }
        started.insert(exchange.suite);
    }
    assert!(started.contains("bench_suite"), "{started:?}");
}
