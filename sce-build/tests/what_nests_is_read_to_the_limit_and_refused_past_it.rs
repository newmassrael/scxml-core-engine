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

use sce_build::forge::error::{ForgeError, GenerateError};
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::nesting::DEEPEST;
use sce_build::CompileError;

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

/// The statechart `deep` whose one transition holds `levels` of content within
/// one another, of each of `kinds` in turn: an `<if>`, the `<else>` of one or a
/// `<foreach>`. Each level begins on a row of its own, the first on
/// [`CONTENT_BEGINS`], and assigns a number of its own once the level it holds
/// has ended ([`number_of`]).
fn content(datamodel: &str, kinds: &[&str], levels: usize) -> String {
    let picked = match datamodel {
        "sce-static" => "sce:type=\"list&lt;uint8&gt;\" sce:capacity=\"1\"",
        _ => "expr=\"[1]\"",
    };
    let total = match datamodel {
        "sce-static" => "sce:type=\"uint32\" expr=\"0\"",
        _ => "expr=\"0\"",
    };
    let kind = |level: usize| kinds[level % kinds.len()];
    let assign = |level: usize| {
        let number = number_of(level);
        format!("<assign location=\"total\" expr=\"{number}\"/>")
    };
    let opened: String = (0..levels)
        .map(|level| match kind(level) {
            "if" => format!("<if cond=\"total === {level}\">\n"),
            "else" => format!("<if cond=\"total === {level}\"><else/>\n"),
            "foreach" => format!("<foreach array=\"picked\" item=\"v{level}\">\n"),
            other => panic!("no content is made of {other}"),
        })
        .collect();
    let closed: String = (0..levels)
        .rev()
        .map(|level| {
            let element = if kind(level) == "foreach" {
                "foreach"
            } else {
                "if"
            };
            format!("{}</{element}>\n", assign(level))
        })
        .collect();
    format!(
        "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" \
         version=\"1.0\" initial=\"s\" datamodel=\"{datamodel}\" name=\"deep\">\n\
         <datamodel><data id=\"picked\" {picked}/><data id=\"total\" {total}/></datamodel>\n\
         <state id=\"s\"><transition event=\"go\" type=\"internal\">\n\
         {opened}{closed}</transition></state>\n\
         </scxml>\n"
    )
}

/// The row the first level of [`content`] begins on.
const CONTENT_BEGINS: usize = 4;

/// What level `level` of [`content`] assigns, a number nothing else of a
/// generated file writes.
fn number_of(level: usize) -> usize {
    40_000 + level
}

/// The most levels of [`content`] a document holds: its root, its state and
/// its transition stand around them, and what the last level holds within it.
const MOST_CONTENT: usize = DEEPEST - 4;

/// The content the tests below nest.
const CONTENT: [&[&str]; 4] = [&["if"], &["else"], &["foreach"], &["foreach", "if"]];

fn generated(document: &str, language: Language) -> Result<GeneratedOutput, CompileError> {
    let templates = sce_build::template_registry::embedded_templates_for(language);
    // On the stack the generator works on, as every caller of it is.
    sce_build::stack::run(|| {
        if document.contains("sce:kind=\"algorithm\"") {
            let label = sce_build::DocumentLabel::symmetric("deep.scxml");
            return sce_build::compile_forge_from_string(document, label, language);
        }
        sce_build::compile_from_string_lang_typed(document, "deep.scxml", &templates, language)
    })
}

/// The largest number up to `all` that a document of `written` is generated of in
/// `language`. One of a single level is.
fn most(all: usize, language: Language, written: impl Fn(usize) -> String) -> usize {
    let taken = |count| generated(&written(count), language).is_ok();
    if taken(all) {
        return all;
    }
    let (mut most, mut refused) = (1, all);
    if let Err(said) = generated(&written(most), language) {
        panic!("{language:?}: {said}\n{}", written(most));
    }
    while refused - most > 1 {
        let count = (most + refused) / 2;
        if taken(count) {
            most = count;
        } else {
            refused = count;
        }
    }
    most
}

/// Whose compiler a refusal names where content goes past what it reads; none
/// for a language whose compilers read all a document holds.
fn compiler_named(language: Language) -> Option<&'static str> {
    match language {
        Language::Python => Some("CPython"),
        Language::Cpp | Language::C11 => Some("MSVC"),
        Language::Swift => Some("Swift compiler"),
        Language::Kotlin => Some("kotlinc"),
        Language::Rust | Language::Go => None,
    }
}

/// Turns red unless the document is refused at `line`, for its content, by the
/// name of the compiler that reads no more.
fn refused_for_its_compiler(document: &str, language: Language, line: usize, what: &str) {
    let refused = generated(document, language).expect_err("one more is refused");
    let compiler = compiler_named(language)
        .unwrap_or_else(|| panic!("{what}: every compiler reads all of a document, and {refused}"));
    assert!(
        matches!(
            refused.error,
            ForgeError::Generate(ref error)
                if matches!(**error, GenerateError::UnsupportedFeature { .. })
        ) && refused.error.to_string().contains(compiler),
        "{what}: {refused}"
    );
    assert_eq!(
        refused.location.line,
        u32::try_from(line).ok(),
        "{what}: {refused}"
    );
}

/// The code of `document` in `language`, every file of it.
fn code(document: &str, language: Language, what: &str) -> String {
    let output =
        generated(document, language).unwrap_or_else(|refused| panic!("{what}: {refused}"));
    output.files.into_iter().map(|(_, code)| code).collect()
}

/// Turns red if a level of content is lost between a document and its code, if
/// a language takes content no compiler of it reads and says nothing, or if the
/// refusal is placed anywhere but at the element whose content no longer fits.
#[test]
fn content_is_generated_as_deep_as_the_compilers_of_its_language_read() {
    for datamodel in ["sce-static", "ecmascript"] {
        for kinds in CONTENT {
            for &language in Language::ALL {
                let what = format!("{datamodel}, {language:?}, {kinds:?}");
                let nested = |levels| content(datamodel, kinds, levels);
                let most = most(MOST_CONTENT, language, nested);
                let code = code(&nested(most), language, &what);
                for level in 0..most {
                    let number = number_of(level).to_string();
                    assert!(code.contains(&number), "{what}: level {level} of {most}");
                }
                if most < MOST_CONTENT {
                    let line = CONTENT_BEGINS + most;
                    refused_for_its_compiler(&nested(most + 1), language, line, &what);
                }
            }
        }
    }
}

/// The statechart `deep` whose one transition holds an `<if>` of `branches`
/// `<elseif>`s, on [`CONTENT_BEGINS`], each of which stands on a row of its own
/// ([`row_of_branch`]) and assigns a number of its own ([`number_of`]).
fn chain(datamodel: &str, branches: usize) -> String {
    let content = content(datamodel, &["if"], 1);
    let (before, after) = content
        .split_once("<assign")
        .expect("the one level assigns");
    let branches: String = (1..=branches)
        .map(|branch| {
            let number = number_of(branch);
            format!(
                "<assign location=\"total\" expr=\"{branch}\"/>\n\
                 <elseif cond=\"total === {number}\"/>\n\
                 <assign location=\"total\" expr=\"{number}\"/>\n"
            )
        })
        .collect();
    format!("{before}{branches}<assign{after}")
}

/// The row the `<elseif>` stands on that is the `branch` of [`chain`], from one.
/// What the `<if>` or the `<elseif>` before it assigns stands on two rows.
fn row_of_branch(branch: usize) -> usize {
    CONTENT_BEGINS + 3 * branch - 1
}

/// More `<elseif>`s than the compilers of some languages read.
const MOST_BRANCHES: usize = 300;

/// An `<elseif>` holds no other, and a language that writes it as an `if` within
/// the `else` before it nests one a branch.
///
/// Turns red if a branch is lost, if a chain no compiler reads is generated, or
/// if the refusal is placed anywhere but at the `<elseif>` that is one too many.
#[test]
fn a_chain_of_elseifs_is_generated_as_long_as_the_compilers_of_its_language_read() {
    for datamodel in ["sce-static", "ecmascript"] {
        for &language in Language::ALL {
            let what = format!("{datamodel}, {language:?}");
            let chained = |branches| chain(datamodel, branches);
            let most = most(MOST_BRANCHES, language, chained);
            let code = code(&chained(most), language, &what);
            for branch in 1..=most {
                let number = number_of(branch).to_string();
                assert!(code.contains(&number), "{what}: branch {branch} of {most}");
            }
            if most < MOST_BRANCHES {
                let line = row_of_branch(most + 1);
                refused_for_its_compiler(&chained(most + 1), language, line, &what);
            }
        }
    }
}

/// The most sums within one another that an expression of a document holds: each
/// is a level, and so are its parentheses.
const MOST_SUMS: usize = DEEPEST / 2 - 1;

/// An expression nests in the code as the content does, and an action that no
/// other holds is one like any other.
///
/// Turns red if an expression no compiler reads is generated, or if the refusal
/// is placed anywhere but at the action whose expression it is.
#[test]
fn an_expression_of_an_action_is_generated_as_deep_as_the_compilers_of_its_language_read() {
    let assigned = |sums: usize| {
        let sum = format!("{}total{}", "total + (".repeat(sums), ")".repeat(sums));
        let content = content("sce-static", &["if"], 1);
        let action = format!("<assign location=\"total\" expr=\"{sum}\"/>\n");
        // After the `<if>`, which stands on two rows.
        content.replacen("</transition>", &format!("{action}</transition>"), 1)
    };
    for &language in Language::ALL {
        let what = format!("{language:?}");
        let most = most(MOST_SUMS, language, assigned);
        if most < MOST_SUMS {
            let line = CONTENT_BEGINS + 2;
            refused_for_its_compiler(&assigned(most + 1), language, line, &what);
        }
    }
}

/// The algorithm `deep` whose body holds `levels` blocks within one another, of
/// each of `kinds` in turn: a `<sce:if>`, the `<sce:else>` of one, a
/// `<sce:while>` or a `<sce:foreach>`.
/// Each level begins on a row of its own, the first on [`BLOCKS_BEGIN`], and
/// assigns a number of its own on it ([`number_of`]).
fn blocks(kinds: &[&str], levels: usize) -> String {
    let kind = |level: usize| kinds[level % kinds.len()];
    let opened: String = (0..levels)
        .map(|level| {
            let number = number_of(level);
            let block = match kind(level) {
                "if" => format!("<sce:if cond=\"a === {level}\">"),
                "else" => format!(
                    "<sce:if cond=\"a === {level}\"><sce:assign target=\"b\" expr=\"0\"/><sce:else>"
                ),
                "while" => format!("<sce:while cond=\"b === {level}\" max-iter=\"2\">"),
                "foreach" => format!("<sce:foreach item=\"v{level}\" in=\"held\">"),
                other => panic!("no block is a {other}"),
            };
            format!("{block}<sce:assign target=\"b\" expr=\"{number}\"/>\n")
        })
        .collect();
    let closed: String = (0..levels)
        .rev()
        .map(|level| match kind(level) {
            "else" => "</sce:else></sce:if>\n".to_string(),
            block => format!("</sce:{block}>\n"),
        })
        .collect();
    format!(
        "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" \
         version=\"1.0\" sce:kind=\"algorithm\" name=\"deep\">\n\
         <sce:signature><sce:param name=\"a\" type=\"uint32\"/>\
         <sce:param name=\"held\" type=\"list&lt;uint32&gt;[4]\"/>\
         <sce:return type=\"uint32\"/></sce:signature>\n\
         <sce:body><sce:var name=\"b\" type=\"uint32\" init=\"0\"/>\n\
         {opened}{closed}<sce:return expr=\"b\"/></sce:body>\n\
         </scxml>\n"
    )
}

/// The row the first level of [`blocks`] begins on.
const BLOCKS_BEGIN: usize = 4;

/// The most levels of [`blocks`] a document holds: its root and its body stand
/// around them, and what the last assigns within it. An `<sce:else>` stands in
/// its `<sce:if>`, so a level of it is two elements.
fn most_blocks(kinds: &[&str]) -> usize {
    let elements = if kinds.contains(&"else") { 2 } else { 1 };
    (DEEPEST - 3) / elements
}

/// The blocks the tests below nest.
const BLOCKS: [&[&str]; 5] = [
    &["if"],
    &["else"],
    &["while"],
    &["foreach"],
    &["foreach", "if", "while"],
];

/// Turns red if a level of an algorithm is lost between its document and its
/// code, if a language takes one that no compiler of it reads and says nothing,
/// or if the refusal is placed anywhere but at the statement whose content no
/// longer fits.
#[test]
fn an_algorithm_is_generated_as_deep_as_the_compilers_of_its_language_read() {
    for kinds in BLOCKS {
        for &language in Language::ALL {
            let what = format!("{language:?}, {kinds:?}");
            let nested = |levels| blocks(kinds, levels);
            let all = most_blocks(kinds);
            let most = most(all, language, nested);
            let code = code(&nested(most), language, &what);
            for level in 0..most {
                let number = number_of(level).to_string();
                assert!(code.contains(&number), "{what}: level {level} of {most}");
            }
            if most < all {
                let line = BLOCKS_BEGIN + most;
                refused_for_its_compiler(&nested(most + 1), language, line, &what);
            }
        }
    }
}

/// CPython reads the least of any compiler, and is asked itself.
///
/// Turns red if a limit of Python's lets through what its compiler refuses.
#[test]
fn python_compiles_the_deepest_content_that_is_generated_in_it() {
    let purpose = "compile the deepest content that is generated in Python";
    let Some(python) = sce_build::toolchain::require_or_skip("python3", purpose) else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch directory");
    let compile = |what: &str, all: usize, nested: &dyn Fn(usize) -> String| {
        let most = most(all, Language::Python, nested);
        assert!(most < all, "{what}: {most} levels");
        let code = code(&nested(most), Language::Python, what);
        let module = written(dir.path(), "deep_sm.py", &code);
        let compiled = Command::new(&python)
            .args([
                "-I",
                "-c",
                "import sys; compile(open(sys.argv[1], encoding='utf-8').read(), sys.argv[1], 'exec')",
            ])
            .arg(&module)
            .output()
            .expect("python3 starts");
        assert!(
            compiled.status.success(),
            "{what}: {most} levels, {}",
            String::from_utf8_lossy(&compiled.stderr)
        );
    };
    for datamodel in ["sce-static", "ecmascript"] {
        for kinds in CONTENT {
            let what = format!("{datamodel}, {kinds:?}");
            compile(&what, MOST_CONTENT, &|levels| {
                content(datamodel, kinds, levels)
            });
        }
    }
    for kinds in BLOCKS {
        let what = format!("an algorithm, {kinds:?}");
        compile(&what, most_blocks(kinds), &|levels| blocks(kinds, levels));
    }
}
