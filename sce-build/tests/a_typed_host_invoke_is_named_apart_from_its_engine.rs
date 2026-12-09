// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0213, step 8b: every name the typed interface of a host-run
//! `<invoke>` is given is built from the invoke's id, and none of them is a
//! name the engine or the machine fixes, nor a name another invoke's id
//! spells.
//!
//! The ids are read from the engines and the machines, not written here: the
//! rest of every function an engine or a machine has that begins as the typed
//! completion once did (`complete_`, `complete` and a capital), and on C11
//! what goes before the end of every type a machine fixes that ends as a typed
//! record does (`_request_t`, `_result_t`). Each such id once wrote, on some
//! backend, a name the engine or the machine already had: an
//! `<invoke id="host_invoke">` typed with a result was given the engine's own
//! `complete_host_invoke`. Beside them stand two invokes whose names met on C11
//! while the id came first in a record's name, `complete_x`'s request and
//! `x_request_t`'s completion, and `probe`, which the shape of each name is
//! read off.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use regex::Regex;
use sce_build::filters::to_pascal_case;
use sce_build::forge::host_invoker_interface::{
    c11_record_stem, render_c11, render_cpp, render_kotlin, render_rust, COMPLETION_HALF,
    COMPLETION_HALF_CAMEL, POSTED_COMPLETION_HALF,
};
use sce_build::generator::Language;
use sce_build::model::{Invoke, SCXMLModel};
use sce_build::parser::SCXMLParser;
use sce_build::reader_names::{machine_members, reserved, Reserved};

/// The machine's name, as C11 spells its symbols and as the other backends
/// spell its types.
const MACHINE: &str = "typed_names";
const MACHINE_PASCAL: &str = "TypedNames";

/// The id each name's shape is read off: a word no fixed name holds.
const PROBE: &str = "probe";

const REQUEST_SCHEMA: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       name="ask_request"
       sce:kind="event-schema"
       sce:event-name="ask.request">
  <datamodel>
    <data id="scope" sce:type="string[64]" sce:direction="in"/>
  </datamodel>
</scxml>"#;

const RESULT_SCHEMA: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       name="ask_result"
       sce:kind="event-schema"
       sce:event-name="ask.result">
  <datamodel>
    <data id="granted" sce:type="bool" sce:direction="in"/>
  </datamodel>
</scxml>"#;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Whether `id` is an id in lower snake_case, each word letters and then
/// digits, which the backends write as it is (`invoke_identifier`).
fn is_lower_snake(id: &str) -> bool {
    !id.is_empty()
        && id.split('_').all(|word| {
            let digits = word.trim_start_matches(|c: char| c.is_ascii_lowercase());
            digits.len() < word.len() && digits.chars().all(|c| c.is_ascii_digit())
        })
}

/// `pascal`, the rest of a camelCase name, in snake_case.
fn snake_of(pascal: &str) -> String {
    let mut snake = String::new();
    for c in pascal.chars() {
        if c.is_ascii_uppercase() {
            if !snake.is_empty() {
                snake.push('_');
            }
            snake.push(c.to_ascii_lowercase());
        } else {
            snake.push(c);
        }
    }
    snake
}

/// Every function the Rust runtime declares, by name: those of the engine and
/// of the state it derefs to among them.
fn rust_runtime_functions() -> BTreeSet<String> {
    let function = Regex::new(r"\bfn\s+([a-z_][a-z0-9_]*)").expect("a pattern");
    let mut found = BTreeSet::new();
    let mut pending = vec![repo_root().join("backends/rust/runtime/src")];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("a directory of the runtime") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let source = std::fs::read_to_string(&path).expect("a source of the runtime");
                found.extend(
                    function
                        .captures_iter(&source)
                        .map(|caps| caps[1].to_string()),
                );
            }
        }
    }
    found
}

/// The invokes the document types, by id: whether each names a request and
/// whether a result. Read off the engines and the machines (the module's
/// documentation says how), with the two C11 met and the probe.
fn invokes_read_off_the_engines(
    rust_functions: &BTreeSet<String>,
) -> BTreeMap<String, (bool, bool)> {
    let mut typed: Vec<(String, bool, bool)> = Vec::new();
    for name in rust_functions {
        if let Some(rest) = name.strip_prefix("complete_") {
            typed.push((rest.to_string(), false, true));
        }
    }
    for language in [Language::Cpp, Language::Kotlin] {
        for name in &machine_members(language).names {
            for half in ["complete", "postComplete"] {
                let rest = name
                    .strip_prefix(half)
                    .filter(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()));
                if let Some(rest) = rest {
                    typed.push((snake_of(rest), false, true));
                }
            }
        }
    }
    let c11 = reserved(Language::C11);
    for name in &c11.names {
        if let Some(rest) = name.strip_prefix("complete_") {
            typed.push((rest.to_string(), false, true));
        }
        if let Some(rest) = name.strip_suffix("_request_t") {
            typed.push((rest.to_string(), true, false));
        }
        if let Some(rest) = name.strip_suffix("_result_t") {
            typed.push((rest.to_string(), false, true));
        }
    }
    // A name C11 builds behind `complete_` from a name of another kind
    // (`complete_link_dial_<kind>`) is met by an id that goes on as that name
    // does.
    for prefix in &c11.prefixes {
        if let Some(rest) = prefix.strip_prefix("complete_") {
            typed.push((format!("{rest}kind"), false, true));
        }
    }
    typed.push(("complete_x".to_string(), true, false));
    typed.push(("x_request_t".to_string(), false, true));
    typed.push((PROBE.to_string(), true, true));
    let mut ids: BTreeMap<String, (bool, bool)> = BTreeMap::new();
    for (id, request, result) in typed {
        if is_lower_snake(&id) {
            let entry = ids.entry(id).or_default();
            entry.0 |= request;
            entry.1 |= result;
        }
    }
    // Without these the engines were not read: the Rust engine completes a
    // host-run invocation through `complete_host_invoke`, and a C11 machine
    // holds what one was started with in `<machine>_host_request_t`.
    assert!(
        ids.get("host_invoke").is_some_and(|(_, result)| *result),
        "the engines' `complete_host_invoke` is read: {ids:?}"
    );
    assert!(
        ids.get("host").is_some_and(|(request, _)| *request),
        "C11's `<machine>_host_request_t` is read: {ids:?}"
    );
    ids
}

/// The document that types every invoke of `ids`, written beside its two
/// schemas in a directory of its own for `case` and read as the generator reads
/// it, each invoke served by the host.
fn model_of(case: &str, ids: &BTreeMap<String, (bool, bool)>) -> SCXMLModel {
    let invokes: String = ids
        .iter()
        .map(|(id, (request, result))| {
            let request_attr = if *request {
                r#" sce:request="AskRequest""#
            } else {
                ""
            };
            let result_attr = if *result {
                r#" sce:result="AskResult""#
            } else {
                ""
            };
            let param = if *request {
                r#"<param name="scope" expr="'s'"/>"#
            } else {
                ""
            };
            format!(
                "    <invoke type=\"x-app-host\" id=\"{id}\"{request_attr}{result_attr}>{param}</invoke>\n"
            )
        })
        .collect();
    let document = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       name="{MACHINE}" version="1.0" initial="asking" datamodel="ecmascript">
  <sce:import kind="event-schema" src="ask_request.scxml" as="AskRequest"/>
  <sce:import kind="event-schema" src="ask_result.scxml" as="AskResult"/>
  <state id="asking">
{invokes}  </state>
</scxml>"#
    );
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("a_typed_host_invoke_is_named_apart_from_its_engine")
        .join(case);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    std::fs::write(dir.join("ask_request.scxml"), REQUEST_SCHEMA).expect("the request's schema");
    std::fs::write(dir.join("ask_result.scxml"), RESULT_SCHEMA).expect("the result's schema");
    let path = dir.join(format!("{MACHINE}.scxml"));
    std::fs::write(&path, &document).expect("the statechart");
    let path = path.to_str().expect("a UTF-8 path");
    let mut model = SCXMLParser::new()
        .parse_file(path)
        .unwrap_or_else(|_| panic!("the document parses:\n{document}"));
    sce_build::analyzer::analyze(&mut model, path);
    for state in model.states.values_mut() {
        for invoke in &mut state.invokes {
            if let Invoke::Unsupported(info) = invoke {
                info.host_served = true;
            }
        }
    }
    model
}

/// What a name built from `spelled`, an id as the backend writes it, holds
/// before the id and after it.
fn around<'n>(name: &'n str, spelled: &str) -> (&'n str, &'n str) {
    let at = name
        .find(spelled)
        .unwrap_or_else(|| panic!("`{name}` is built from `{spelled}`"));
    (&name[..at], &name[at + spelled.len()..])
}

/// Whether `fixed` is a name a built name of `half` and `tail` spells for
/// some id: it begins with the half and ends with the tail, and what stands
/// between begins as an id does in the case the backend writes it in.
fn spells(fixed: &str, half: &str, tail: &str, pascal: bool) -> bool {
    fixed.len() > half.len() + tail.len()
        && fixed.starts_with(half)
        && fixed.ends_with(tail)
        && fixed[half.len()..].starts_with(|c: char| {
            c.is_ascii_digit()
                || if pascal {
                    c.is_ascii_uppercase()
                } else {
                    c.is_ascii_lowercase()
                }
        })
}

/// The rule of docs/adr/0213, "What a lane builds from an invoke's id", for
/// the `shapes` (each a half and a tail) a backend builds names of from an
/// invoke's id in one namespace, whose fixed names are `fixed`: no fixed name
/// is one a shape spells, no name built from another document name begins as
/// a half does or begins one, and two shapes whose halves begin one another
/// have tails neither of which ends the other.
fn holds_apart(backend: &str, shapes: &BTreeSet<(String, String)>, fixed: &Reserved, pascal: bool) {
    for (half, tail) in shapes {
        for name in &fixed.names {
            assert!(
                !spells(name, half, tail, pascal),
                "{backend}: `{name}` is a name `{half}<id>{tail}` spells"
            );
        }
        for prefix in &fixed.prefixes {
            assert!(
                !(prefix.starts_with(half.as_str()) || half.starts_with(prefix.as_str())),
                "{backend}: `{prefix}<name>` and `{half}<id>{tail}` are one name for some two names"
            );
        }
        for (other_half, other_tail) in shapes {
            if (half, tail) == (other_half, other_tail) {
                continue;
            }
            let halves_meet =
                half.starts_with(other_half.as_str()) || other_half.starts_with(half.as_str());
            let tails_meet =
                tail.ends_with(other_tail.as_str()) || other_tail.ends_with(tail.as_str());
            assert!(
                !(halves_meet && tails_meet),
                "{backend}: `{half}<id>{tail}` and `{other_half}<id>{other_tail}` are one name for some two ids"
            );
        }
    }
}

/// The names a regex's first group finds in `text`.
fn found(pattern: &str, text: &str) -> Vec<String> {
    Regex::new(pattern)
        .expect("a pattern")
        .captures_iter(text)
        .map(|caps| caps[1].to_string())
        .collect()
}

/// Rust: the typed completion is a function of the engine, through the trait
/// `<Machine>HostInvokers` the engine implements, and the engine's own function
/// of the same name is the one a call by method syntax reaches. Turns red where
/// the trait declares a function the runtime declares, and where a function of
/// the runtime begins as the completion does.
#[test]
fn the_rust_engine_has_no_function_a_typed_completion_is_named() {
    let functions = rust_runtime_functions();
    let ids = invokes_read_off_the_engines(&functions);
    let model = model_of("rust", &ids);
    let rendered = render_rust(&model, MACHINE_PASCAL, "", "", false, &[]);
    let head = format!("pub trait {MACHINE_PASCAL}HostInvokers {{\n");
    let body = rendered
        .split_once(head.as_str())
        .and_then(|(_, rest)| rest.split_once("\n}\n"))
        .map(|(body, _)| body)
        .unwrap_or_else(|| panic!("the trait `{head}` is written:\n{rendered}"));
    let declared: BTreeSet<String> = found(r"\bfn\s+([a-z_][a-z0-9_]*)", body)
        .into_iter()
        .collect();
    for (id, (_, result)) in &ids {
        let completion = format!("{COMPLETION_HALF}{id}");
        assert_eq!(
            declared.contains(&completion),
            *result,
            "`<invoke id=\"{id}\">` is completed through `{completion}` where it has a result:\n{body}"
        );
    }
    for name in &declared {
        assert!(
            !functions.contains(name),
            "`{name}` of `{MACHINE_PASCAL}HostInvokers` is a function of the Rust runtime"
        );
    }
    let shapes: BTreeSet<(String, String)> = declared
        .iter()
        .filter(|name| name.contains(PROBE))
        .map(|name| {
            let (half, tail) = around(name, PROBE);
            (half.to_string(), tail.to_string())
        })
        .collect();
    assert_eq!(shapes.len(), 1, "the probe is completed once: {shapes:?}");
    let runtime = Reserved {
        names: functions,
        ..Reserved::default()
    };
    holds_apart("rust", &shapes, &runtime, false);
}

/// C++ and Kotlin: the typed completion and its posted twin are members of the
/// machine, which extends the engine. On C++ a member of the engine's name was
/// hidden by it, and the member's own body called the engine's. Turns red where
/// the machine writes a completion its engine or its templates name, and where
/// a member of either begins as a completion does.
#[test]
fn no_member_of_a_cpp_or_kotlin_machine_is_named_as_a_typed_completion() {
    let ids = invokes_read_off_the_engines(&rust_runtime_functions());
    let model = model_of("cpp_kotlin", &ids);
    for (language, members, pattern) in [
        (
            Language::Cpp,
            render_cpp(&model, &[]).members,
            r"(?m)^    bool ([A-Za-z_][A-Za-z0-9_]*)\(uint64_t token, const ",
        ),
        (
            Language::Kotlin,
            render_kotlin(&model, MACHINE_PASCAL).members,
            r"(?m)^    fun ([A-Za-z_][A-Za-z0-9_]*)\(token: Long, result: ",
        ),
    ] {
        let backend = language.canonical_name();
        let written: BTreeSet<String> = found(pattern, &members).into_iter().collect();
        for (id, (_, result)) in &ids {
            let pascal = to_pascal_case(id.clone());
            for half in [COMPLETION_HALF_CAMEL, POSTED_COMPLETION_HALF] {
                let completion = format!("{half}{pascal}");
                assert_eq!(
                    written.contains(&completion),
                    *result,
                    "{backend}: `<invoke id=\"{id}\">` is completed through `{completion}` where it has a result:\n{members}"
                );
            }
        }
        let fixed = machine_members(language);
        for name in &written {
            assert!(
                !fixed.names.contains(name),
                "{backend}: `{name}` is a member the machine or its engine has"
            );
        }
        let probe = to_pascal_case(PROBE.to_string());
        let shapes: BTreeSet<(String, String)> = written
            .iter()
            .filter(|name| name.contains(probe.as_str()))
            .map(|name| {
                let (half, tail) = around(name, &probe);
                (half.to_string(), tail.to_string())
            })
            .collect();
        assert_eq!(
            shapes.len(),
            2,
            "{backend}: the probe is completed directly and through the inbox: {shapes:?}"
        );
        holds_apart(backend, &shapes, &fixed, true);
    }
}

/// C11: one namespace holds every name of a machine, so a typed record whose
/// name began with the id was a type the machine fixes
/// (`<machine>_host_request_t`) or the completion of another invoke, and a
/// completion behind `complete_` was a function the machine defines. Turns red
/// where two names of the interface are one, where one is a name every C11
/// machine has, and where a fixed name or another of the interface's shapes
/// spells a name of one of its shapes.
#[test]
fn a_c11_machine_holds_every_name_of_its_typed_interface_once() {
    let ids = invokes_read_off_the_engines(&rust_runtime_functions());
    let model = model_of("c11", &ids);
    let Ok(interface) = render_c11(&model, MACHINE, "TYPED_NAMES_DATA_LEN", &[]) else {
        panic!("the C11 interface is written");
    };
    let types = found(r"(?m)^\} ([A-Za-z_][A-Za-z0-9_]*);", &interface.decls);
    let defined = found(
        r"(?m)^(?:static )?(?:bool|void) ([A-Za-z_][A-Za-z0-9_]*)\(",
        &interface.defs,
    );
    let type_set: BTreeSet<&String> = types.iter().collect();
    let defined_set: BTreeSet<&String> = defined.iter().collect();
    assert_eq!(
        type_set.len(),
        types.len(),
        "a type is declared twice: {types:?}"
    );
    assert_eq!(
        defined_set.len(),
        defined.len(),
        "a function is defined twice: {defined:?}"
    );
    for function in &defined_set {
        assert!(
            !type_set.contains(function),
            "`{function}` is a type and a function of the machine"
        );
    }
    let symbols = format!("{MACHINE}_");
    let fixed = reserved(Language::C11);
    let mut built: Vec<String> = Vec::new();
    for (id, (request, result)) in &ids {
        let request_t = format!("{}_t", c11_record_stem(MACHINE, id, "Request"));
        let result_stem = c11_record_stem(MACHINE, id, "Result");
        let result_t = format!("{result_stem}_t");
        let wire = format!("{result_stem}_wire");
        let completion = format!("{symbols}{COMPLETION_HALF}{id}");
        assert_eq!(
            type_set.contains(&request_t),
            *request,
            "`{request_t}`: {types:?}"
        );
        assert_eq!(
            type_set.contains(&result_t),
            *result,
            "`{result_t}`: {types:?}"
        );
        assert_eq!(
            defined_set.contains(&wire),
            *result,
            "`{wire}`: {defined:?}"
        );
        assert_eq!(
            defined_set.contains(&completion),
            *result,
            "`{completion}`: {defined:?}"
        );
        if *request {
            built.push(request_t);
        }
        if *result {
            built.extend([result_t, wire, completion]);
        }
    }
    for name in &built {
        let own = name
            .strip_prefix(symbols.as_str())
            .unwrap_or_else(|| panic!("`{name}` is a symbol of the machine"));
        assert!(
            !fixed.covers(own, MACHINE),
            "`{name}` is a name every C11 machine has"
        );
    }
    let shapes: BTreeSet<(String, String)> = built
        .iter()
        .filter(|name| name.contains(PROBE))
        .map(|name| {
            let own = name.strip_prefix(symbols.as_str()).unwrap_or(name);
            let (half, tail) = around(own, PROBE);
            (half.to_string(), tail.to_string())
        })
        .collect();
    assert_eq!(
        shapes.len(),
        4,
        "the probe's request, result, writer and completion: {shapes:?}"
    );
    holds_apart("c11", &shapes, fixed, false);
}
