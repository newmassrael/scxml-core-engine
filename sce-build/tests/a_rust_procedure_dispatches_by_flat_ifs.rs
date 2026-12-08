// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The Rust a procedure generates dispatches its entry actions, its
//! transitions and its assignments as flat `if`s, names the boxed closures it
//! holds, and has `Default`.
//!
//! The shape it replaced was a `match` over the state with an `if` per
//! transition inside each arm. Whenever a state held one entry action or one
//! transition, that was a `match` of one arm or of none, or an arm whose whole
//! body was one `if`, and clippy refuses each under `-D warnings`
//! (`single_match`, `match_single_binding`, `collapsible_match`,
//! `collapsible_if`); it refuses a public type with a `new()` and no `Default`
//! (`new_without_default`) and a `Box<dyn Fn(..) -> ..>` field
//! (`type_complexity`) as well. No workspace lint reached that code: the
//! catalog compiles it only in the conformance crate with its `alloc` feature
//! on. These read the shape off the generated text.
//!
//! What the document names (a datum, a helper) is held as `v_<snake_case
//! name>`, the member a statechart's variable is held as (docs/adr/0213), so
//! that no name a document gives is a field, a parameter or a local the
//! template writes for itself. Before, a datum `doneData` was a second field
//! `done_data` of the struct, an input `handler` a second parameter of
//! `execute`, and an input `sm` was replaced by the machine `execute` builds.
//! The last tests ask it of every name the template gives, read off the
//! template.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::generator::Language;
use sce_build::{
    compile_forge_with_imports, load_forge_source, DocumentLabel, ForgeCompileOptions,
};

fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The Rust a catalog procedure generates, under the label the conformance
/// crate compiles it under.
fn generated(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    let loaded =
        load_forge_source(&path, &[]).unwrap_or_else(|e| panic!("expand {}: {e}", path.display()));
    let output = compile_forge_with_imports(
        loaded.text(),
        DocumentLabel::symmetric(name),
        Language::Rust,
        &resources(),
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("generate {name}: {e}"));
    output
        .files
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Entry actions, transitions and assignments of a procedure with sends,
/// guards and an assignment, each a flat `if`; the guard is parenthesised whole.
#[test]
fn a_procedure_with_guards_and_sends_dispatches_by_flat_ifs() {
    let code = generated("procedure_security_access");
    for line in [
        "        if state == State::SendTesterPresent {",
        "        if state == State::Done {",
        "        if state == State::SendTesterPresent && event == Event::Ok {",
        "        if state == State::Retry && event == Event::None && (self.v_retry_count < self.v_max_retries) {",
        "        if source == State::Retry && tr_index == 0 {",
    ] {
        assert!(
            code.lines().any(|l| l == line),
            "the dispatch line `{line}` is missing:\n{code}"
        );
    }
    // The fallback arm of a `match` over the state is the shape that was a
    // `match` of one arm or of none.
    assert!(
        !code.contains("_ => {}"),
        "a dispatch is still a `match` with an empty fallback arm:\n{code}"
    );
}

/// The boxed closures the policy holds are named, and the policy has `Default`.
#[test]
fn a_procedure_names_its_boxed_closures_and_has_default() {
    let code = generated("procedure_security_access");
    for line in [
        "type BoxedServiceHandler = Box<dyn Fn(&ProcedureServiceRequest) -> ProcedureServiceResponse>;",
        "type ComputeKeyHelper = Box<dyn Fn(&[u8]) -> Vec<u8>>;",
        "    service_handler: Option<BoxedServiceHandler>,",
        "    v_compute_key: ComputeKeyHelper,",
        "impl Default for ProcedureSecurityAccess {",
    ] {
        assert!(
            code.lines().any(|l| l == line),
            "the line `{line}` is missing:\n{code}"
        );
    }
}

/// A procedure with no entry action reads the state it is asked about once,
/// and dispatches nothing on it.
#[test]
fn a_procedure_with_no_entry_action_reads_its_state_once() {
    let code = generated("procedure_linear");
    assert!(
        code.lines()
            .any(|l| l == "        let _ = state; // no state has an entry action"),
        "the entry dispatch of a procedure with none is not empty:\n{code}"
    );
    assert!(
        code.lines()
            .any(|l| l == "        if state == State::StageC && event == Event::None {"),
        "an eventless transition is not one flat `if`:\n{code}"
    );
    assert!(
        !code.contains("_ => {}"),
        "a dispatch is still a `match` with an empty fallback arm:\n{code}"
    );
}

/// The procedure template, as the generator reads it.
fn template() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tools/codegen/templates/forge/rust/procedure.rs.jinja2");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The identifier `text` begins with, empty when it begins with none.
fn leading_identifier(text: &str) -> &str {
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

/// Whether `name` is one a document's snake_case name could be: it begins
/// with a lowercase letter or an underscore, and is not the underscore alone.
fn is_a_snake_name(name: &str) -> bool {
    name != "_"
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c == '_')
}

/// Every name the template writes for itself: a field, a parameter or a field
/// of a literal (`name: ` at the head of a line), a function (`fn name`) and
/// a local (`let name`), read off the template's code with its comments left
/// out. A name the template takes from the document is a `{{ … }}`, which is
/// no identifier and is not read.
fn names_the_template_gives() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut in_comment = false;
    for line in template().lines() {
        let mut code = String::new();
        let mut rest = line;
        loop {
            if in_comment {
                match rest.find("#}") {
                    Some(end) => {
                        rest = &rest[end + 2..];
                        in_comment = false;
                    }
                    None => break,
                }
            } else {
                match rest.find("{#") {
                    Some(start) => {
                        code.push_str(&rest[..start]);
                        rest = &rest[start + 2..];
                        in_comment = true;
                    }
                    None => {
                        code.push_str(rest);
                        break;
                    }
                }
            }
        }
        let code = code.split("//").next().unwrap_or_default();
        let head = code.trim_start();
        let head = head.strip_prefix("pub ").unwrap_or(head);
        let name = leading_identifier(head);
        if head[name.len()..].starts_with(": ") {
            names.insert(name.to_string());
        }
        for (at, _) in code.match_indices("fn ") {
            names.insert(leading_identifier(&code[at + 3..]).to_string());
        }
        for (at, _) in code.match_indices("let ") {
            let bound = &code[at + 4..];
            let bound = bound.strip_prefix("mut ").unwrap_or(bound);
            names.insert(leading_identifier(bound).to_string());
        }
    }
    names.retain(|name| is_a_snake_name(name));
    names
}

/// The Rust of the catalog procedure `procedure_security_access` with its
/// name `from` written as `to`, or the code of the refusal a document that
/// uses the name is given.
fn renamed(from: &str, to: &str) -> Result<String, &'static str> {
    let path = resources().join("procedure_security_access.scxml");
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    assert!(text.contains(from), "the fixture no longer names `{from}`");
    compile_forge_with_imports(
        &text.replace(from, to),
        DocumentLabel::symmetric("procedure_probe"),
        Language::Rust,
        &resources(),
        &ForgeCompileOptions::default(),
    )
    .map(|output| {
        output
            .files
            .into_iter()
            .map(|(_, code)| code)
            .collect::<Vec<_>>()
            .join("\n")
    })
    .map_err(|refusal| refusal.error.to_diagnostics()[0].code.as_str())
}

/// The names declared one to a line as `name: …` (after an optional `pub `)
/// between the first line of `code` that `opens` and the next line that is
/// `close`: the fields of a struct, the parameters of a function.
fn declared_between(code: &str, opens: impl Fn(&str) -> bool, close: &str) -> Vec<String> {
    code.lines()
        .skip_while(|line| !opens(line))
        .skip(1)
        .take_while(|line| *line != close)
        .filter_map(|line| {
            let line = line.trim_start();
            let line = line.strip_prefix("pub ").unwrap_or(line);
            let name = leading_identifier(line);
            (!name.is_empty() && line[name.len()..].starts_with(':')).then(|| name.to_string())
        })
        .collect()
}

/// The functions of the struct's own `impl` block, in the order written.
fn own_functions(code: &str) -> Vec<String> {
    code.lines()
        .skip_while(|line| !(line.starts_with("impl ") && !line.contains(" for ")))
        .skip(1)
        .take_while(|line| *line != "}")
        .filter_map(|line| line.strip_prefix("    pub fn "))
        .map(|rest| leading_identifier(rest).to_string())
        .collect()
}

/// The names of `names` written more than once.
fn repeated(names: &[String]) -> Vec<&str> {
    let mut seen = BTreeSet::new();
    names
        .iter()
        .map(String::as_str)
        .filter(|name| !seen.insert(*name))
        .collect()
}

/// What the generated procedure declares once and cannot declare twice: the
/// fields of its struct, the functions of its own `impl`, and the parameters
/// of `execute`, which are also apart from the machine `execute` builds.
fn assert_each_name_is_declared_once(code: &str, why: &str) {
    let fields = declared_between(code, |line| line.starts_with("pub struct "), "}");
    assert!(fields.len() >= 3, "{why}: the struct was not read:\n{code}");
    assert_eq!(
        repeated(&fields),
        Vec::<&str>::new(),
        "{why}: a field of the struct is declared twice:\n{code}"
    );
    let functions = own_functions(code);
    assert!(
        functions.iter().any(|name| name == "set_service_handler"),
        "{why}: the struct's functions were not read:\n{code}"
    );
    assert_eq!(
        repeated(&functions),
        Vec::<&str>::new(),
        "{why}: a function of the struct is defined twice:\n{code}"
    );
    let parameters = declared_between(
        code,
        |line| line == "pub fn execute(",
        ") -> ProcedureRunResult {",
    );
    assert_eq!(
        parameters.first().map(String::as_str),
        Some("handler"),
        "{why}: the parameters of execute were not read:\n{code}"
    );
    assert_eq!(
        repeated(&parameters),
        Vec::<&str>::new(),
        "{why}: a parameter of execute is declared twice:\n{code}"
    );
    assert!(
        !parameters.iter().any(|name| name == "sm"),
        "{why}: a parameter of execute is the machine it builds:\n{code}"
    );
}

/// A datum and a helper are held under the prefix, read and written there,
/// and set by the name their author gave. Turns red where
/// `rust_procedure_member` spells a member as the snake_case name alone.
#[test]
fn a_procedure_holds_what_its_document_names_under_the_variables_prefix() {
    let code = generated("procedure_security_access");
    for line in [
        "    v_ecu_addr: u32,",
        "    v_retry_count: i32,",
        "    pub fn set_ecu_addr(&mut self, value: u32) {",
        "        self.v_ecu_addr = value;",
        "    pub fn set_compute_key(&mut self, f: impl Fn(&[u8]) -> Vec<u8> + 'static) {",
        "        self.v_compute_key = Box::new(f);",
        "    sm.set_compute_key(v_compute_key);",
        "    sm.set_ecu_addr(v_ecu_addr);",
        "            self.v_retry_count = self.v_retry_count + 1;",
    ] {
        assert!(
            code.lines().any(|l| l == line),
            "the line `{line}` is missing:\n{code}"
        );
    }
    assert!(
        code.contains("(self.v_compute_key)(&self.v_seed)"),
        "the helper is not called through its member on the datum's:\n{code}"
    );
    assert_each_name_is_declared_once(&code, "procedure_security_access");
}

/// The template writes no name of its own in the prefix, so a member a
/// document's name is held as is never one the template declares. Turns red
/// where a field, a function or a local of the template begins `v_`.
#[test]
fn the_procedure_template_names_nothing_in_the_variables_prefix() {
    let given = names_the_template_gives();
    for expected in [
        "service_handler",
        "done_data",
        "pending_event_data",
        "handler",
        "sm",
        "set_service_handler",
        "run_to_completion",
    ] {
        assert!(
            given.contains(expected),
            "`{expected}` was not read off the template: {given:?}"
        );
    }
    let prefixed: Vec<&String> = given.iter().filter(|name| name.starts_with("v_")).collect();
    assert!(
        prefixed.is_empty(),
        "the template names {prefixed:?} in the prefix a document's names are held under"
    );
}

/// Every name the template gives, as an internal datum, as an input and as a
/// helper of a procedure the catalog generates: each is refused by name before
/// anything is generated (a word a backend reserves, a setter every procedure
/// has) or generates a struct, an `impl` and an `execute` that declare each of
/// their names once. Turns red where a datum, a helper or a parameter of
/// `execute` is spelled without the prefix: `doneData` is then a second
/// `done_data` of the struct, and `handler` a second parameter.
#[test]
fn a_procedure_takes_every_name_its_template_gives_as_a_name_of_the_document() {
    let mut generated_as_a_datum = BTreeSet::new();
    for name in names_the_template_gives() {
        for (role, from) in [
            ("an internal datum", "maxRetries"),
            ("an input", "ecuAddr"),
            ("a helper", "computeKey"),
        ] {
            match renamed(from, &name) {
                Ok(code) => {
                    assert_each_name_is_declared_once(&code, &format!("`{name}` as {role}"));
                    if from == "maxRetries" {
                        generated_as_a_datum.insert(name.clone());
                    }
                }
                Err(code) => assert!(
                    code.starts_with("validation/"),
                    "`{name}` as {role} is refused, and not as a name a document may not \
                     use: {code}"
                ),
            }
        }
    }
    // The names of the claim's kind: a field of the struct, a parameter and a
    // local of `execute`.
    for name in [
        "done_data",
        "pending_event_data",
        "service_handler",
        "handler",
        "sm",
    ] {
        assert!(
            generated_as_a_datum.contains(name),
            "`{name}` did not generate as an internal datum: {generated_as_a_datum:?}"
        );
    }
}
