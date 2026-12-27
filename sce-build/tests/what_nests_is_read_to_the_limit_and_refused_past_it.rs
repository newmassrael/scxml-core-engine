// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a document holds may hold itself: an element another, an operand
//! another, a type another. The generator reads [`DEEPEST`] levels of it and
//! refuses one more in words, at the level that is too many
//! (`sce_build::nesting`). Neither end is silent: at the limit a document is
//! generated and runs as it is written, and far past it the refusal is still
//! what stops the generator, never the end of its stack.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sce_build::nesting::DEEPEST;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The lines of `said` that are JSON records.
fn records(said: &[u8]) -> Vec<serde_json::Value> {
    String::from_utf8_lossy(said)
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('{'))
        .map(|line| serde_json::from_str(line).expect("one JSON record per line"))
        .collect()
}

/// `sce-codegen <args>` on the file `document`, its records as JSON.
fn codegen(args: &[&str], document: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--error-format=json")
        .arg("--workspace-root")
        .arg(repo_root())
        .args(args)
        .arg(document)
        .output()
        .expect("sce-codegen starts")
}

/// The one refusal `sce-codegen check` answers `document` with: its code, the
/// name of the file it is placed in and its row.
fn refusal(document: &Path) -> (String, String, u64) {
    let checked = codegen(&["check"], document);
    let said = records(&checked.stderr);
    let [refused] = said.as_slice() else {
        panic!(
            "one refusal of {}, and {:?} with {}",
            document.display(),
            checked.status.code(),
            String::from_utf8_lossy(&checked.stderr)
        );
    };
    let file = refused["location"]["file"].as_str().unwrap_or_default();
    (
        refused["code"].as_str().unwrap_or_default().to_string(),
        Path::new(file)
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        refused["location"]["line"].as_u64().unwrap_or_default(),
    )
}

/// Checks `document`, which the generator must take.
fn taken(document: &Path) {
    let checked = codegen(&["check"], document);
    assert!(
        checked.status.success(),
        "{} is taken: {}",
        document.display(),
        String::from_utf8_lossy(&checked.stderr)
    );
}

fn written(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("write the document");
    path
}

/// The first of `count` states `s1`, `s2`, ... each within the one before and
/// each on a row of its own, `outermost` being what the first holds beside it and
/// `innermost` what the last holds.
fn states(count: usize, outermost: &str, innermost: &str) -> String {
    let mut text = String::new();
    for state in 1..=count {
        text.push_str(&format!("<state id=\"s{state}\">\n"));
        if state == 1 {
            text.push_str(outermost);
        }
    }
    text.push_str(innermost);
    text.push_str(&"</state>\n".repeat(count));
    text
}

/// The statechart `deep` that holds `body`, its first row the element `<scxml>`.
fn statechart(body: &str) -> String {
    format!(
        "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" \
         xmlns:xi=\"http://www.w3.org/2001/XInclude\" version=\"1.0\" initial=\"s1\" \
         datamodel=\"sce-static\" name=\"deep\">\n{body}</scxml>\n"
    )
}

/// Turns red if an element past the limit is read, if the last within it is
/// not, or if the refusal is placed anywhere but at the first that is too deep.
#[test]
fn an_element_is_read_to_the_limit_and_refused_at_the_first_past_it() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    // The root is the first level, and the states are the others.
    taken(&written(
        dir.path(),
        "deep.scxml",
        &statechart(&states(DEEPEST - 1, "", "")),
    ));
    for past in [DEEPEST, 20 * DEEPEST] {
        let deep = written(dir.path(), "past.scxml", &statechart(&states(past, "", "")));
        assert_eq!(
            refusal(&deep),
            (
                "xml/too-deep".to_string(),
                "past.scxml".to_string(),
                1 + DEEPEST as u64
            ),
            "{past} states within one another"
        );
    }
}

/// Turns red if what an include or a template adds is not counted with what it
/// is added to, or is placed in the document that asked for it.
#[test]
fn what_an_include_or_a_template_adds_is_counted_where_it_lands() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let most = DEEPEST - 1;
    let host = most - 10;
    // Each within the limit by itself, and ten states past it together with
    // the ten that are left to it: the eleventh is refused.
    let fragment = |root: &str| {
        let inner = states(20, "", "").replace("id=\"s", "id=\"t");
        format!("<{root}>\n{inner}</{root}>\n")
    };
    written(dir.path(), "included.xml", &fragment("fragment"));
    written(
        dir.path(),
        "shared.sce-template.xml",
        &fragment("sce:template").replacen(
            "<sce:template>",
            "<sce:template xmlns:sce=\"http://sce.dev/ext\" \
             xmlns=\"http://www.w3.org/2005/07/scxml\">",
            1,
        ),
    );
    for (name, directive, holds) in [
        (
            "including.scxml",
            "<xi:include href=\"included.xml\"/>\n",
            "included.xml",
        ),
        (
            "using.scxml",
            "<sce:use template=\"shared.sce-template.xml\"/>\n",
            "shared.sce-template.xml",
        ),
    ] {
        let document = written(dir.path(), name, &statechart(&states(host, "", directive)));
        assert_eq!(
            refusal(&document),
            ("xml/too-deep".to_string(), holds.to_string(), 12),
            "{name}"
        );
    }
}

/// Turns red if an expression past the limit is read or one at it is not, and
/// if its refusal does not name what is wrong with it.
#[test]
fn an_expression_of_a_document_is_read_to_the_limit_and_refused_past_it() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let algorithm = |expression: &str| {
        format!(
            "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" \
             xmlns:sce=\"http://sce.dev/ext\" sce:kind=\"algorithm\" name=\"deep\" \
             version=\"1.0\">\n\
             <sce:signature>\n\
             <sce:param name=\"given\" type=\"uint8\"/>\n\
             <sce:return type=\"uint8\"/>\n\
             </sce:signature>\n\
             <sce:body>\n\
             <sce:return expr=\"{expression}\"/>\n\
             </sce:body>\n\
             </scxml>\n"
        )
    };
    let parenthesised =
        |levels: usize| format!("{}given{}", "(".repeat(levels), ")".repeat(levels));
    taken(&written(
        dir.path(),
        "deep.scxml",
        &algorithm(&parenthesised(DEEPEST)),
    ));
    for past in [DEEPEST + 1, 40 * DEEPEST] {
        let deep = written(dir.path(), "past.scxml", &algorithm(&parenthesised(past)));
        assert_eq!(
            refusal(&deep),
            (
                "expression/too-deep".to_string(),
                "past.scxml".to_string(),
                7
            ),
            "{past} parentheses within one another"
        );
    }
}

/// A text that nests as many levels as it is asked for.
type Nested = fn(usize) -> String;

/// What a reader of the generator says of a text it does not read.
type Reader = fn(&str) -> Result<(), String>;

fn forge(text: &str) -> Result<(), String> {
    match sce_build::forge::expr::parse_to_ast(text) {
        Ok(_) => Ok(()),
        Err(refused) => Err(refused.error.to_string()),
    }
}

fn ecmascript(text: &str) -> Result<(), String> {
    match sce_build::ecmascript::parser::parse_expression(text) {
        Ok(_) => Ok(()),
        Err(refused) => Err(refused.error.to_string()),
    }
}

fn script(text: &str) -> Result<(), String> {
    match sce_build::ecmascript::parser::parse_script(text) {
        Ok(_) => Ok(()),
        Err(refused) => Err(refused.error.to_string()),
    }
}

fn a_type(text: &str) -> Result<(), String> {
    match sce_build::forge::value_type::WrittenType::read(text) {
        Ok(_) => Ok(()),
        Err(refused) => Err(refused.rule()),
    }
}

fn term(text: &str) -> Result<(), String> {
    match sce_build::forge::limit_term::read(text, true) {
        Ok(_) => Ok(()),
        Err(refused) => Err(refused.to_string()),
    }
}

fn present_if(text: &str) -> Result<(), String> {
    sce_build::forge::present_if::parse(text).map(|_| ())
}

fn duration(text: &str) -> Result<(), String> {
    sce_build::test_component::duration::parse(text).map(|_| ())
}

fn around(open: &str, held: &str, close: &str, levels: usize) -> String {
    format!("{}{held}{}", open.repeat(levels), close.repeat(levels))
}

fn parentheses(levels: usize) -> String {
    around("(", "x", ")", levels)
}

fn negations(levels: usize) -> String {
    around("!", "x", "", levels)
}

/// A chain, whose every operator holds what stands before it.
fn sums(levels: usize) -> String {
    around("", "x", " + x", levels)
}

fn members(levels: usize) -> String {
    around("", "x", ".y", levels)
}

fn conditionals(levels: usize) -> String {
    around("x ? x : ", "x", "", levels)
}

fn indices(levels: usize) -> String {
    around("x[", "x", "]", levels)
}

/// Each reader that goes a level deeper for each a text holds, with every way
/// its text has of nesting and the most it reads of it.
const READERS: &[(&str, Nested, Reader, usize)] = &[
    ("an expression in parentheses", parentheses, forge, DEEPEST),
    ("an expression negated", negations, forge, DEEPEST),
    ("a chain of an expression", sums, forge, DEEPEST),
    ("a path of an expression", members, forge, DEEPEST),
    ("an expression's conditionals", conditionals, forge, DEEPEST),
    ("an expression's indices", indices, forge, DEEPEST),
    (
        "ECMAScript in parentheses",
        parentheses,
        ecmascript,
        DEEPEST,
    ),
    ("ECMAScript negated", negations, ecmascript, DEEPEST),
    ("a chain of ECMAScript", sums, ecmascript, DEEPEST),
    ("a path of ECMAScript", members, ecmascript, DEEPEST),
    (
        "ECMAScript's conditionals",
        conditionals,
        ecmascript,
        DEEPEST,
    ),
    ("ECMAScript's indices", indices, ecmascript, DEEPEST),
    (
        "ECMAScript's arrays",
        |levels| around("[", "x", "]", levels),
        ecmascript,
        DEEPEST,
    ),
    // A function is an expression, and its body a statement that holds one:
    // two levels each.
    (
        "ECMAScript's functions",
        |levels| around("function () { return ", "x", "; }", levels),
        ecmascript,
        DEEPEST / 2,
    ),
    // The statement within the last block is a level, and what it says
    // another.
    (
        "a script's blocks",
        |levels| around("if (x) { ", "x;", " }", levels),
        script,
        DEEPEST - 2,
    ),
    // The element of the last list is the last level.
    (
        "a type",
        |levels| around("list<", "uint8", ">[2]", levels),
        a_type,
        DEEPEST - 1,
    ),
    (
        "a bound in parentheses",
        |levels| format!("list<uint8>[{}]", around("(", "$N", ")", levels)),
        a_type,
        DEEPEST,
    ),
    (
        "a bound divided over and over",
        |levels| format!("list<uint8>[{}]", around("", "$N", " / 2", levels)),
        a_type,
        DEEPEST,
    ),
    (
        "a term of limits",
        |levels| around("(", "$N", ")", levels),
        term,
        DEEPEST,
    ),
    (
        "the greatest of a term's",
        |levels| around("max(1, ", "$N", ")", levels),
        term,
        DEEPEST,
    ),
    (
        "a presence in parentheses",
        parentheses,
        present_if,
        DEEPEST,
    ),
    ("a presence negated", negations, present_if, DEEPEST),
    ("a duration in parentheses", parentheses, duration, DEEPEST),
    ("a chain of a duration", sums, duration, DEEPEST),
];

/// Turns red if a reader stops short of the limit, goes past it, or reaches the
/// end of its stack in place of refusing.
#[test]
fn every_reader_of_what_nests_reads_it_to_the_limit_and_refuses_one_level_more() {
    // On the stack the generator works on, as every caller of these is.
    sce_build::stack::run(|| {
        for &(what, nested, read, most) in READERS {
            if let Err(refused) = read(&nested(most)) {
                panic!("{what}, {most} levels: {refused}");
            }
            for past in [most + 1, 100 * DEEPEST] {
                match read(&nested(past)) {
                    Ok(()) => panic!("{what}, {past} levels: read"),
                    Err(refused) => assert!(
                        refused.contains(&format!("{DEEPEST} levels deep")),
                        "{what}, {past} levels: {refused}"
                    ),
                }
            }
        }
    });
}

/// Turns red if a source of the generator gives a text to the XML reader by
/// itself, which descends without a limit.
#[test]
fn every_text_of_a_document_is_read_through_the_one_door() {
    let checkout = repo_root();
    let mut sources = common::generator_sources::files(&checkout);
    sources.extend(common::generator_sources::rust_files_under(
        &checkout.join("sce-build-wasm/src"),
    ));
    let mut calls: Vec<(String, usize)> = Vec::new();
    for source in sources {
        let text = std::fs::read_to_string(&source).expect("a source is read");
        let called = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .filter(|line| line.contains("Document::parse"))
            .count();
        if called > 0 {
            let name = source.strip_prefix(&checkout).unwrap_or(&source);
            calls.push((name.display().to_string(), called));
        }
    }
    calls.sort();
    assert_eq!(
        calls,
        [
            // Its test of a document type declaration, which the generator's
            // reader refuses.
            ("sce-build/src/attribute_spelling.rs".to_string(), 1),
            // The door.
            ("sce-build/src/nesting.rs".to_string(), 1),
        ],
        "sce_build::nesting::document reads the text of a document"
    );
}

/// Turns red if the walk from the initial state down to its leaf ends at any
/// number of its own.
#[test]
fn a_machine_of_states_nested_to_the_limit_names_its_leaf_as_its_initial_state() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    // The root is a level.
    let leaf = DEEPEST - 1;
    let document = written(dir.path(), "deep.scxml", &statechart(&states(leaf, "", "")));
    let out = dir.path().join("out");
    let generated = codegen(
        &["generate", "-l", "c11", "-o", &out.to_string_lossy()],
        &document,
    );
    assert!(
        generated.status.success(),
        "the machine generates: {}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let machine = std::fs::read_to_string(out.join("deep_sm.c")).expect("the machine is read");
    let (_, body) = machine
        .split_once("deep_initial_state(void) {")
        .expect("the machine names its initial state");
    let named = body.trim_start().lines().next();
    assert_eq!(named, Some(format!("return DEEP_STATE_S{leaf};").as_str()));
}

/// The most states a C11 machine has, which its header asserts.
const C11_STATES: usize = 32;

/// A machine whose states nest deeper than the 20 steps at which the walks over
/// them once ended, run in C11.
///
/// Turns red if either ends there again: the machine then names a state that is
/// no leaf as its initial one, or leaves and enters the source of an internal
/// transition, whose target is below it.
#[test]
fn a_machine_of_deep_states_starts_in_its_leaf_and_keeps_its_internal_transition() {
    let Some(cc) = sce_build::toolchain::locate_any(&["gcc", "cc"]) else {
        sce_build::toolchain::skipped(
            "a_machine_of_deep_states_starts_in_its_leaf_and_keeps_its_internal_transition: no C \
             compiler on PATH",
        );
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch directory");
    let leaf = C11_STATES;
    let logs = |on: &str, label: &str| format!("<{on}><log label=\"{label}\"/></{on}>\n");
    let document = written(
        dir.path(),
        "deep.scxml",
        &statechart(&states(
            leaf,
            &format!(
                "{}{}<transition event=\"again\" type=\"internal\" target=\"s{leaf}\"/>\n",
                logs("onentry", "the outermost is entered"),
                logs("onexit", "the outermost is left"),
            ),
            &logs("onentry", "the leaf is entered"),
        )),
    );
    let out = dir.path().join("out");
    let generated = codegen(
        &["generate", "-l", "c11", "-o", &out.to_string_lossy()],
        &document,
    );
    assert!(
        generated.status.success(),
        "the machine generates: {}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let driver = written(
        dir.path(),
        "driver.c",
        &format!(
            r#"#include "deep_sm.h"
#include <string.h>
int main(void) {{
    static deep_t sm;
    static deep_event_with_meta_t again;
    if (deep_initial_state() != DEEP_STATE_S{leaf}) {{
        return 2;
    }}
    if (deep_init(&sm) != DEEP_START_OK) {{
        return 3;
    }}
    if (!deep_in_state(&sm, DEEP_STATE_S{leaf})) {{
        return 4;
    }}
    memset(&again, 0, sizeof again);
    again.event = DEEP_EVENT_AGAIN;
    deep_raise_external(&sm, &again);
    deep_step(&sm);
    if (!deep_in_state(&sm, DEEP_STATE_S{leaf})) {{
        return 5;
    }}
    deep_destroy(&sm);
    return 0;
}}
"#
        ),
    );
    let bin = dir.path().join("driver");
    let runtime = repo_root().join("backends/c/runtime");
    let built = Command::new(&cc)
        .args(["-std=c11", "-O0", "-Wall", "-Wextra", "-Werror", "-I"])
        .arg(runtime.join("include"))
        .arg("-I")
        .arg(repo_root().join("backends/c/forge-runtime/include"))
        .arg("-I")
        .arg(&out)
        .arg(out.join("deep_sm.c"))
        // docs/adr/0224: the one engine every C11 machine runs on.
        .args(common::c_engine::engine_sources())
        .arg(runtime.join("posix/log.c"))
        .arg(runtime.join("text/real_text.c"))
        .arg(&driver)
        .arg("-o")
        .arg(&bin)
        .output()
        .expect("run the C compiler");
    assert!(
        built.status.success(),
        "the machine and the driver build: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&bin).output().expect("run the driver");
    assert_eq!(
        (
            ran.status.code(),
            String::from_utf8_lossy(&ran.stderr).as_ref()
        ),
        (
            Some(0),
            "the outermost is entered\nthe leaf is entered\nthe leaf is entered\n"
        )
    );
}
