// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! An SCXML child its parent's content model does not admit is refused, in
//! both pipelines and at the command line, rather than dropped; and so is an
//! element that lacks a child its content model requires.
//!
//! # What was wrong
//!
//! The parsers ask each element for its children by name, and
//! `schemas/sce-forge.xsd` takes every W3C element laxly, so a child written
//! where no reader asks for it was never read. Reported 2026-12-03: a
//! `<transition>` written as a child of `<scxml>` was dropped by
//! `sce-codegen generate` with exit 0, the `<assign>` inside it never ran,
//! and the generated surface listed no input for its event.
//!
//! # What is held
//!
//! * The table `sce_build::scxml_content_model::content_models` reads, from
//!   `sce/src/parsing/scxml_content_model.json`, the file the Interpreter's
//!   parser reads too, is the Recommendation's "Children" section, element
//!   by element, read from the specification the ledger holds
//!   (`docs/spec/scxml/.atomic/epub`) and not from a copy kept here; the
//!   pairs it makes exclusive, the order it keeps and the children of which
//!   it requires one are each the specification's own words.
//! * Every document this repository commits, the W3C conformance documents
//!   among them, keeps its content model, but for the cross-producer
//!   fixtures written to be refused, each by the record it is written for:
//!   the check refuses nothing else the tree writes.
//! * An `<initial>` that holds no `<transition>`, and a statechart whose
//!   root holds no state, are refused at their own tag, with the codes the
//!   wire gives a lacked element and an empty collection; a declaration's
//!   root, which holds no state, is not.
//! * The document that was reported is refused at the `<transition>`, through
//!   the statechart parser and through the binary; the forge parser refuses
//!   the same; and every element the table defines refuses one child it does
//!   not take, at that child, naming itself.

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::parser::SCXMLParser;
use sce_build::scxml_content_model::{
    content_model, content_models, outside_content_model, Child, Children, Occurs, Origin, Role,
};
use sce_build::{DocumentLabel, Pipeline};

const CODE: &str = "\"validation/unexpected-child-element\"";

/// Read each element's "Children" section out of the specification's own
/// text: the children its list names, with how often each occurs, whether the
/// section says the children are executable content, and whether it says they
/// are a value carried as written. An element with no such section (`<elseif>`,
/// `<else>`) maps to no children.
///
/// An item that states no count but calls the child optional (`<initial>` in
/// a `<state>`, `<donedata>` in a `<final>`) is read as zero or one, which is
/// what the schema's `maxOccurs` says of both.
const SPEC_CHILDREN: &str = r#"
import zipfile, re, json, sys, html

s = zipfile.ZipFile(sys.argv[1]).read('OEBPS/spec.xhtml').decode('utf-8')

def plain(fragment):
    return html.unescape(re.sub(r'\s+', ' ', re.sub(r'<[^>]*>', ' ', fragment)).strip())

out = {}
current = None
for m in re.finditer(r'<h([2-4])[^>]*>(.*?)</h\1>', s, re.S):
    text = re.sub(r'\s+', ' ', re.sub(r'<[^>]*>', '', m.group(2))).strip()
    element = re.match(r'^\d+\.\d+ &lt;(\w+)&gt;$', text)
    if element:
        current = element.group(1)
        out.setdefault(current, {'children': {}, 'executable': False, 'value': False, 'text': ''})
    elif re.match(r'^\d+\.\d+\.\d+ Children$', text) and current:
        rest = s[m.end():]
        nxt = re.search(r'<h[2-4][ >]', rest)
        section = rest[:nxt.start()] if nxt else rest
        entry = out[current]
        for item in re.findall(r'<li>(.*?)</li>', section, re.S):
            words = plain(item)
            named = re.match(r'^<(\w+)>', words)
            if not named:
                continue
            if re.search(r'[Oo]ccurs once', words):
                occurs = 'once'
            elif re.search(r'(0|zero) or (1|one) times', words):
                occurs = 'at-most-one'
            elif re.search(r'(0|zero) or more', words):
                occurs = 'any'
            elif re.search(r'\b[Oo]ptional\b', words):
                occurs = 'at-most-one'
            else:
                occurs = None
            entry['children'][named.group(1)] = occurs
        words = plain(section)
        entry['text'] = words
        entry['executable'] = bool(re.search(r'children[^.]*?(are|consist of)[^.]*?executable content', words))
        entry['value'] = bool(re.search(r'in-line specification|XML from any namespace', words))
print(json.dumps(out))
"#;

fn epub() -> PathBuf {
    common::repository::root().join("docs/spec/scxml/.atomic/epub/scxml-REC-20150901.epub")
}

fn python_present() -> bool {
    Command::new("python3")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn occurs_word(occurs: Occurs) -> &'static str {
    match occurs {
        Occurs::Any => "any",
        Occurs::AtMostOne => "at-most-one",
        Occurs::Once => "once",
    }
}

#[test]
fn the_table_is_the_recommendations_children_section_for_every_element() {
    if !python_present() {
        assert!(
            std::env::var_os("SCE_REQUIRE_ALL_COMPILERS").is_none(),
            "python3 is required (SCE_REQUIRE_ALL_COMPILERS is set) and is absent"
        );
        eprintln!("python3 absent: the table was not compared with the specification");
        return;
    }
    let out = Command::new("python3")
        .args(["-I", "-c", SPEC_CHILDREN])
        .arg(epub())
        .output()
        .expect("python3 runs the extraction");
    assert!(
        out.status.success(),
        "the extraction failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let spec: BTreeMap<String, serde_json::Value> =
        serde_json::from_slice(&out.stdout).expect("the extraction is a JSON object");
    assert!(
        spec.len() >= 25,
        "only {} element(s) read from the specification: {:?}",
        spec.len(),
        spec.keys().collect::<Vec<_>>()
    );

    let mut wrong = Vec::new();
    for (element, section) in &spec {
        let Some(model) = content_model(element) else {
            wrong.push(format!(
                "  <{element}>: in the specification, not in the table"
            ));
            continue;
        };
        let written: BTreeMap<String, String> = section["children"]
            .as_object()
            .expect("children is an object")
            .iter()
            .map(|(name, occurs)| {
                (
                    name.clone(),
                    occurs.as_str().unwrap_or("unstated").to_string(),
                )
            })
            .collect();
        let kind = if section["value"].as_bool() == Some(true) {
            "value"
        } else if section["executable"].as_bool() == Some(true) {
            "executable content"
        } else {
            "listed children"
        };
        let (held_kind, listed): (&str, &[Child]) = match &model.children {
            Children::Only(listed) => ("listed children", listed.as_slice()),
            Children::ExecutableContentAnd(listed) => ("executable content", listed.as_slice()),
            Children::Value => ("value", &[]),
        };
        if held_kind != kind {
            wrong.push(format!(
                "  <{element}>: the specification says its children are {kind}, the table {held_kind}"
            ));
        }
        // SCE's own children in the SCXML namespace are not the
        // Recommendation's, so they are not compared with its text.
        let held: BTreeMap<String, String> = listed
            .iter()
            .filter(|child| child.origin == Origin::Recommendation)
            .map(|child| (child.name.clone(), occurs_word(child.occurs).to_string()))
            .collect();
        if held != written {
            wrong.push(format!(
                "  <{element}>: the specification lists {written:?}, the table holds {held:?}"
            ));
        }
    }
    for model in content_models() {
        if !spec.contains_key(model.element.as_str()) {
            wrong.push(format!(
                "  <{}>: in the table, not in the specification",
                model.element
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "the table is not the specification's:\n{}",
        wrong.join("\n")
    );

    // The pairs a parent takes one of, and the order it keeps, are each the
    // specification's sentence, except the one pair SCE's reader of native
    // blocks needs.
    let text = |element: &str| {
        spec[element]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    let exclusive: Vec<(&str, &str, &str)> = content_models()
        .iter()
        .flat_map(|model| {
            model
                .exclusive
                .iter()
                .map(move |(a, b)| (model.element.as_str(), a.as_str(), b.as_str()))
        })
        .collect();
    assert_eq!(
        exclusive,
        vec![
            ("donedata", "content", "param"),
            ("script", "cpp", "kt"),
            ("send", "content", "param"),
        ]
    );
    assert!(
        text("donedata").contains("but not both"),
        "{}",
        text("donedata")
    );
    assert!(
        text("send").contains("MUST NOT specify \"namelist\" or <param> with <content>"),
        "{}",
        text("send")
    );
    let before: Vec<(&str, &str, &str)> = content_models()
        .iter()
        .flat_map(|model| {
            model
                .before
                .iter()
                .map(move |(a, b)| (model.element.as_str(), a.as_str(), b.as_str()))
        })
        .collect();
    assert_eq!(before, vec![("if", "elseif", "else")]);
    assert!(
        text("if").contains("<else> MUST occur after all <elseif> tags"),
        "{}",
        text("if")
    );

    // The one element that requires one child among several, and the
    // sentence that requires it. A child required alone is the "Occurs once"
    // of its own item, compared with the list above.
    let holds_one_of: Vec<(&str, Vec<&str>)> = content_models()
        .iter()
        .filter(|model| !model.holds_one_of.is_empty())
        .map(|model| {
            (
                model.element.as_str(),
                model.holds_one_of.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        holds_one_of,
        vec![("scxml", vec!["state", "parallel", "final"])]
    );
    assert!(
        text("scxml").contains(
            "A conformant SCXML document MUST have at least one <state>, <parallel> or <final> child."
        ),
        "{}",
        text("scxml")
    );
}

/// The committed documents written to be refused, each with the one record
/// it is written for: the cross-producer fixtures that hold both engines to
/// the same refusal. Repository-relative, as git stores them.
const REFUSED_ON_PURPOSE: &[(&str, &str)] = &[
    (
        "tests/parsing/fixtures/cross_producer/semantic_initial_without_transition/main.scxml",
        "<initial> holds no <transition>, and it takes exactly one",
    ),
    (
        "tests/parsing/fixtures/cross_producer/semantic_no_states/main.scxml",
        "<scxml> holds no <state>, <parallel> or <final>, and a statechart's <scxml> holds at least one of them",
    ),
    (
        "tests/parsing/fixtures/cross_producer/semantic_outside_content_model/main.scxml",
        "<transition> is not a child of <scxml>",
    ),
];

#[test]
fn no_document_this_tree_commits_breaks_its_content_model_but_those_written_to() {
    let root = common::repository::root();
    let documents = common::repository::files_git_tracks(&["*.scxml"]);
    assert!(
        documents.len() > 600,
        "found only {} committed SCXML documents; an empty sweep passes for the wrong reason",
        documents.len()
    );
    let (mut read, mut found) = (0usize, BTreeMap::<String, Vec<String>>::new());
    for path in &documents {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let Ok(document) = roxmltree::Document::parse(&text) else {
            continue;
        };
        read += 1;
        // The root's role is the pipeline's that reads the document: a
        // statechart's root holds its states, a declaration's holds none.
        let role = match sce_build::classify_document(&text) {
            Pipeline::Scxml => Role::Statechart,
            Pipeline::Forge => Role::Declaration,
        };
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        for outside in outside_content_model(&document.root_element(), role) {
            found.entry(relative.clone()).or_default().push(format!(
                "{}: {}",
                outside.row,
                outside.message()
            ));
        }
    }
    assert!(read > 600, "only {read} committed document(s) parse as XML");

    let mut wrong = Vec::new();
    for (path, said) in REFUSED_ON_PURPOSE {
        match found.remove(*path) {
            Some(records) if records.len() == 1 && records[0].contains(said) => {}
            Some(records) => wrong.push(format!(
                "  {path}: written to be refused once, as \"{said}\", and refused as {records:?}"
            )),
            None => wrong.push(format!(
                "  {path}: written to be refused, as \"{said}\", and not refused (or not committed)"
            )),
        }
    }
    for (path, records) in &found {
        for record in records {
            wrong.push(format!("  {path}:{record}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "the tree's documents and their content models disagree:\n{}",
        wrong.join("\n")
    );
}

/// The document that was reported: the `<transition>` is a child of the root.
const TRANSITION_UNDER_THE_ROOT: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="a" datamodel="sce-static">
  <datamodel>
    <data id="n" sce:type="uint32" expr="0"/>
  </datamodel>
  <transition event="go">
    <assign location="n" expr="n + 1"/>
  </transition>
  <state id="a"/>
</scxml>
"#;

/// The first record `error` emits: its code, `actual`, row, column and
/// message. The records are the located refusal's, as the command line emits
/// them: the bare error under it knows no file, so its records carry no
/// location to place a row in.
fn record_of(
    error: &sce_build::forge::error::Located<sce_build::forge::error::ForgeError>,
) -> (String, Option<String>, Option<u32>, Option<u32>, String) {
    let record = error.to_diagnostics().remove(0);
    let (line, col) = record
        .location
        .as_ref()
        .map_or((None, None), |l| (l.line, l.col));
    (
        serde_json::to_string(&record.code).expect("a code serialises"),
        record.actual,
        line,
        col,
        record.message,
    )
}

#[test]
fn the_transition_under_the_root_is_refused_where_it_is_written() {
    let outcome =
        SCXMLParser::new().parse_string(TRANSITION_UNDER_THE_ROOT, "transition_under_the_root");
    let Err(refusal) = outcome else {
        panic!("the document is built, not refused");
    };
    let (code, actual, line, col, message) = record_of(&refusal);
    assert_eq!(
        (code.as_str(), actual.as_deref(), line, col),
        (CODE, Some("transition"), Some(6), Some(4)),
        "{message}"
    );
    assert!(
        message.contains("<transition> is not a child of <scxml>")
            && message.contains("<state>, <parallel>, <initial> or <history>"),
        "{message}"
    );
}

/// An `<initial>` written with no `<transition>`: §scxml-3.6.2's "Occurs
/// once" is one at least as well as one at most.
const INITIAL_WITHOUT_TRANSITION: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">
  <state id="p">
    <initial/>
    <state id="c"/>
  </state>
</scxml>
"#;

/// A statechart whose root holds no state: §scxml-3.2.2's "at least one".
const ROOT_WITHOUT_STATE: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0">
  <datamodel/>
</scxml>
"#;

#[test]
fn an_element_lacking_a_child_it_requires_is_refused_at_its_own_tag() {
    for (document, code, line, col, said) in [
        (
            INITIAL_WITHOUT_TRANSITION,
            "\"validation/missing-element\"",
            4,
            6,
            "<initial> holds no <transition>, and it takes exactly one",
        ),
        (
            ROOT_WITHOUT_STATE,
            "\"validation/empty-collection\"",
            2,
            2,
            "<scxml> holds no <state>, <parallel> or <final>, and a statechart's <scxml> holds at \
             least one of them",
        ),
    ] {
        let outcome = SCXMLParser::new().parse_string(document, "lacking");
        let Err(refusal) = outcome else {
            panic!("the document is built, not refused: {document}");
        };
        let (got_code, actual, got_line, got_col, message) = record_of(&refusal);
        assert_eq!(
            (got_code.as_str(), actual, got_line, got_col),
            (code, None, Some(line), Some(col)),
            "{message}"
        );
        assert_eq!(message, said);
    }
}

/// A declaration of another `sce:kind` wears the `<scxml>` root and holds no
/// state, and the forge parser does not ask it for one.
#[test]
fn a_declaration_root_holding_no_state_is_read() {
    let path = common::repository::root().join("tests/forge/resources/codec_cbor_map.scxml");
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    assert!(
        !text.contains("<state") && !text.contains("<parallel") && !text.contains("<final"),
        "the fixture holds a state, so it proves nothing here"
    );
    let outcome = sce_build::forge::parser::parse_forge_with_imports(
        &text,
        DocumentLabel::symmetric("codec_cbor_map"),
    );
    assert!(
        matches!(outcome, Ok(Some(_))),
        "a declaration holding no state is refused or not read: {:?}",
        outcome.err()
    );
}

/// A document in which `parent` stands where its own parent takes it, and
/// holds `inner`, so the only child out of place is `inner`.
fn placed(parent: &str, inner: &str) -> String {
    let body = match parent {
        "scxml" => format!(r#"{inner}<state id="p"/>"#),
        "state" => format!(r#"<state id="p">{inner}</state>"#),
        "parallel" => format!(r#"<parallel id="p">{inner}</parallel>"#),
        "transition" => {
            format!(r#"<state id="p"><transition event="e">{inner}</transition></state>"#)
        }
        "initial" => format!(
            r#"<state id="p"><initial>{inner}<transition target="c"/></initial><state id="c"/></state>"#
        ),
        "final" => format!(r#"<final id="p">{inner}</final>"#),
        "onentry" | "onexit" => format!(r#"<state id="p"><{parent}>{inner}</{parent}></state>"#),
        "history" => format!(
            r#"<state id="p"><history id="h">{inner}<transition target="c"/></history><state id="c"/></state>"#
        ),
        "raise" | "if" | "foreach" | "log" | "script" | "send" | "cancel" => {
            format!(r#"<state id="p"><onentry><{parent}>{inner}</{parent}></onentry></state>"#)
        }
        "elseif" | "else" => format!(
            r#"<state id="p"><onentry><if cond="true"><{parent}>{inner}</{parent}></if></onentry></state>"#
        ),
        "datamodel" => format!(r#"<datamodel>{inner}</datamodel><state id="p"/>"#),
        "donedata" => format!(r#"<final id="p"><donedata>{inner}</donedata></final>"#),
        "param" => format!(
            r#"<state id="p"><onentry><send event="e"><param name="x" expr="1">{inner}</param></send></onentry></state>"#
        ),
        "invoke" => format!(r#"<state id="p"><invoke type="scxml">{inner}</invoke></state>"#),
        "finalize" => format!(
            r#"<state id="p"><invoke type="scxml"><finalize>{inner}</finalize></invoke></state>"#
        ),
        other => panic!("no place is written for <{other}>; add one beside the others"),
    };
    format!("<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\">\n{body}\n</scxml>\n")
}

#[test]
fn every_element_refuses_one_child_it_does_not_take_at_that_child() {
    let mut judged = 0usize;
    let mut wrong = Vec::new();
    for model in content_models() {
        if matches!(model.children, Children::Value) {
            continue;
        }
        let probe = ["donedata", "transition"]
            .into_iter()
            .find(|name| model.occurs(name).is_none())
            .expect("every element that is not a value refuses one of the two");
        let text = placed(&model.element, &format!("<{probe}/>"));
        let at = text
            .rfind(&format!("<{probe}"))
            .expect("the probe is written");
        let row = text[..at].matches('\n').count() as u32 + 1;
        let col = text[..at]
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count() as u32
            + 2;
        judged += 1;
        let outcome = SCXMLParser::new().parse_string(&text, "placed");
        let Err(refusal) = outcome else {
            wrong.push(format!(
                "  <{}>: <{probe}> was built, not refused",
                model.element
            ));
            continue;
        };
        let (code, actual, line, column, message) = record_of(&refusal);
        let expected = (CODE, Some(probe), Some(row), Some(col));
        let observed = (code.as_str(), actual.as_deref(), line, column);
        if observed != expected
            || !message.contains(&format!("<{probe}> is not a child of <{}>", model.element))
        {
            wrong.push(format!(
                "  <{}>: expected {expected:?}, refused as {observed:?}: {message}",
                model.element
            ));
        }
    }
    assert!(judged >= 20, "only {judged} element(s) judged");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A forge document is read by the other parser, which refuses the same.
#[test]
fn the_forge_parser_refuses_the_same() {
    let path = common::repository::root().join("tests/forge/resources/codec_cbor_map.scxml");
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    assert_eq!(sce_build::classify_document(&text), Pipeline::Forge);
    let at = text
        .find("<datamodel>")
        .expect("the fixture has a datamodel");
    let placed = format!("{}<transition event=\"go\"/>{}", &text[..at], &text[at..]);
    let row = text[..at].matches('\n').count() as u32 + 1;
    let outcome = sce_build::forge::parser::parse_forge_with_imports(
        &placed,
        DocumentLabel::symmetric("codec_cbor_map"),
    );
    let Err(refusal) = outcome else {
        panic!("the document is built, not refused");
    };
    let (code, actual, line, _, message) = record_of(&refusal);
    assert_eq!(
        (code.as_str(), actual.as_deref(), line),
        (CODE, Some("transition"), Some(row)),
        "{message}"
    );
}

#[test]
fn the_command_line_exits_nonzero_for_check_and_for_generate() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("scxml-content-model-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch directory");
    let document = dir.join("transition_under_the_root.scxml");
    std::fs::write(&document, TRANSITION_UNDER_THE_ROOT).expect("the document is written");
    let out = dir.join("out");
    std::fs::create_dir_all(&out).expect("output directory");

    let check = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["check", "-l", "rust"])
        .arg(&document)
        .output()
        .expect("sce-codegen runs");
    let generate = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["generate"])
        .arg(&document)
        .args(["-l", "rust", "-o"])
        .arg(&out)
        .output()
        .expect("sce-codegen runs");
    let json = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["--error-format=json", "check"])
        .arg(&document)
        .args(["-l", "rust"])
        .output()
        .expect("sce-codegen runs");
    let _ = std::fs::remove_dir_all(&dir);

    for (what, output) in [("check", &check), ("generate", &generate)] {
        let streams = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !output.status.success(),
            "{what} accepted a <transition> under <scxml>: {streams}"
        );
        assert!(
            streams.contains("unexpected-child-element")
                || streams.contains("is not a child of <scxml>"),
            "{what} refused it for another reason: {streams}"
        );
    }

    // The wire record stands at the <transition> tag.
    let records: Vec<serde_json::Value> = String::from_utf8_lossy(&json.stderr)
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('{'))
        .map(|line| serde_json::from_str(line).expect("one JSON record per line"))
        .collect();
    let record = records
        .iter()
        .find(|r| r["code"] == "validation/unexpected-child-element")
        .unwrap_or_else(|| panic!("no unexpected-child-element record: {records:?}"));
    assert_eq!(
        (
            record["actual"].as_str(),
            record["location"]["line"].as_u64(),
            record["location"]["col"].as_u64()
        ),
        (Some("transition"), Some(6), Some(4)),
        "the record does not stand at the <transition>: {record}"
    );
}
