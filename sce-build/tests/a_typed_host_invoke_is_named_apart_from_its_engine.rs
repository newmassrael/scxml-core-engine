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
//!
//! Step 8c holds the names built from an invoke's `type` (the invoker a host
//! implements, its registration, and on C11 its table and adapter) apart from
//! the names of every other kind in the namespace they are written to. The
//! types are read off the same way: every registration an engine or a machine
//! has gives the type a registration once spelled it as.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use regex::Regex;
use sce_build::filters::to_pascal_case;
use sce_build::forge::host_invoker_interface::{
    c11_invoker_stem, c11_record_stem, render_c11, render_cpp, render_kotlin, render_rust,
    type_identifier, COMPLETION_HALF, COMPLETION_HALF_CAMEL, POSTED_COMPLETION_HALF,
    REGISTRATION_HALF,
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

/// The type each name built from an invoke's `type` is read off, as [`PROBE`]
/// is for an id: a word no fixed name and no id of these documents holds.
const TYPE_PROBE: &str = "sample";

/// The type of every invoke the tests of step 8b type.
const HOST_TYPE: &str = "x-app-host";

/// A typed invoke of a test document: its type, its id, and whether it names
/// a request and whether a result.
type TypedInvoke = (String, String, bool, bool);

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

/// The document that types every invoke of `ids`, each of [`HOST_TYPE`]
/// ([`model_with`]).
fn model_of(case: &str, ids: &BTreeMap<String, (bool, bool)>) -> SCXMLModel {
    let invokes: Vec<TypedInvoke> = ids
        .iter()
        .map(|(id, (request, result))| (HOST_TYPE.to_string(), id.clone(), *request, *result))
        .collect();
    model_with(case, &invokes)
}

/// The document that types every invoke of `typed`, written beside its two
/// schemas in a directory of its own for `case` and read as the generator reads
/// it, each invoke served by the host.
fn model_with(case: &str, typed: &[TypedInvoke]) -> SCXMLModel {
    let invokes: String = typed
        .iter()
        .map(|(invoke_type, id, request, result)| {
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
                "    <invoke type=\"{invoke_type}\" id=\"{id}\"{request_attr}{result_attr}>{param}</invoke>\n"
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

/// Every function `defs`, C source of file-scope definitions, defines, whatever
/// stands before its name: the section macro of its machine, `static` and any
/// type it returns. A list of the qualifiers a function may have read no function
/// at all once each was given one more, so each definition's end is counted too:
/// a function that is not read here is a red and not an absent name.
fn c_functions_defined(defs: &str) -> Vec<String> {
    let defined = found(
        r"(?m)^[A-Za-z_][^;(){}\n]*?\b([A-Za-z_][A-Za-z0-9_]*)\(",
        defs,
    );
    let ends = defs.lines().filter(|line| *line == "}").count();
    assert_eq!(
        defined.len(),
        ends,
        "{ends} function(s) end in the machine's source and these are read: {defined:?}\n{defs}"
    );
    defined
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
    let defined = c_functions_defined(&interface.defs);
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

/// The typed invokes the tests of step 8c write, each with a type of its own.
/// The types are read off the engines and the machines, as the ids are: every
/// function or member named as a registration once was
/// (`register_<type>_invoker`, `register<Type>Invoker`) gives its type, and
/// every name C11 builds behind `register_` from another kind of name
/// (`register_link_sender_<link>`) gives a type that goes on as that name
/// does. Beside them stand `complete-invoke-q`, whose adapter was the
/// completion of the invoke `q_invoker_adapter`; three spellings of one type
/// that a fold made one; and [`TYPE_PROBE`], typed with both records under
/// the id [`PROBE`].
fn types_read_off_the_engines(rust_functions: &BTreeSet<String>) -> Vec<TypedInvoke> {
    let c11 = reserved(Language::C11);
    let mut types: BTreeSet<String> = BTreeSet::new();
    for name in rust_functions.iter().chain(&c11.names) {
        let rest = name
            .strip_prefix("register_")
            .and_then(|rest| rest.strip_suffix("_invoker"));
        if let Some(rest) = rest {
            types.insert(rest.replace('_', "-"));
        }
    }
    for language in [Language::Cpp, Language::Kotlin] {
        for name in &machine_members(language).names {
            let rest = name
                .strip_prefix("register")
                .and_then(|rest| rest.strip_suffix("Invoker"))
                .filter(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()));
            if let Some(rest) = rest {
                types.insert(snake_of(rest).replace('_', "-"));
            }
        }
    }
    for prefix in &c11.prefixes {
        if let Some(rest) = prefix.strip_prefix("register_") {
            types.insert(format!("{rest}x").replace('_', "-"));
        }
    }
    types.retain(|invoke_type| is_lower_snake(&invoke_type.replace('-', "_")));
    // Without these the engines were not read: the Rust engine and a C11
    // machine register a Mesh request's invoker through
    // `register_mesh_rpc_invoker`, and a C11 machine a link's sender through
    // `<machine>_register_link_sender_<link>`.
    for read in ["mesh-rpc", "link-sender-x"] {
        assert!(types.contains(read), "`{read}` is read: {types:?}");
    }
    let mut typed: Vec<TypedInvoke> = types
        .into_iter()
        .enumerate()
        .map(|(n, invoke_type)| (invoke_type, format!("t{n}"), false, true))
        .collect();
    typed.push((
        "complete-invoke-q".to_string(),
        "q_invoker_adapter".to_string(),
        false,
        true,
    ));
    for (n, folded) in ["camera-v1", "camera_v1", "camera.v1"]
        .into_iter()
        .enumerate()
    {
        typed.push((folded.to_string(), format!("c{n}"), false, true));
    }
    typed.push((TYPE_PROBE.to_string(), PROBE.to_string(), true, true));
    typed
}

/// docs/adr/0213, step 8c: C11 writes the names built from an invoke's type
/// (the invoker table, its tag, its adapter and its registration) in the one
/// namespace that holds the names built from an invoke's id, those built from
/// a link's name and those every machine fixes. Written with the type first
/// (`<machine>_<type>_invoker_t`, `<machine>_register_<type>_invoker`), the
/// adapter of `complete-invoke-q` was the completion of the invoke
/// `q_invoker_adapter`, the registration of `link-sender-x` was the
/// registration of a link's sender, the registration of `mesh-rpc` was the
/// machine's own, and the three spellings of `camera-v1` were one table. Turns
/// red where two names of the interface are one, where a name built from a
/// type is one every C11 machine has, and where a shape the names of a type
/// are built in meets a shape of an id's, a fixed name or a name built from
/// another kind.
#[test]
fn a_c11_machine_holds_the_names_built_from_an_invokes_type_apart() {
    let typed = types_read_off_the_engines(&rust_runtime_functions());
    let model = model_with("c11_types", &typed);
    let Ok(interface) = render_c11(&model, MACHINE, "TYPED_NAMES_DATA_LEN", &[]) else {
        panic!("the C11 interface is written");
    };
    let declared = found(r"(?m)^\} ([A-Za-z_][A-Za-z0-9_]*);", &interface.decls)
        .into_iter()
        .chain(found(
            r"(?m)^typedef struct ([A-Za-z_][A-Za-z0-9_]*) \{",
            &interface.decls,
        ))
        .chain(c_functions_defined(&interface.defs));
    let mut every: BTreeMap<String, usize> = BTreeMap::new();
    for name in declared {
        *every.entry(name).or_default() += 1;
    }
    for (name, count) in &every {
        assert_eq!(*count, 1, "`{name}` is declared {count} times");
    }
    let symbols = format!("{MACHINE}_");
    let fixed = reserved(Language::C11);
    let mut shapes: BTreeSet<(String, String)> = BTreeSet::new();
    for (invoke_type, id, request, result) in &typed {
        let stem = c11_invoker_stem(MACHINE, invoke_type);
        let built = [
            format!("{stem}_t"),
            format!("{stem}_s"),
            format!("{stem}_adapter"),
            format!(
                "{symbols}{REGISTRATION_HALF}{}",
                type_identifier(invoke_type)
            ),
        ];
        for name in &built {
            assert_eq!(
                every.get(name),
                Some(&1),
                "`<invoke type=\"{invoke_type}\">` is given `{name}` once: {every:?}"
            );
            let own = name
                .strip_prefix(symbols.as_str())
                .unwrap_or_else(|| panic!("`{name}` is a symbol of the machine"));
            assert!(
                !fixed.covers(own, MACHINE),
                "`{name}` is a name every C11 machine has"
            );
        }
        if id == PROBE {
            assert!(*request && *result, "the probe is typed with both records");
            let request_t = format!("{}_t", c11_record_stem(MACHINE, id, "Request"));
            let result_stem = c11_record_stem(MACHINE, id, "Result");
            for name in [
                request_t,
                format!("{result_stem}_t"),
                format!("{result_stem}_wire"),
                format!("{symbols}{COMPLETION_HALF}{id}"),
            ] {
                let own = name.strip_prefix(symbols.as_str()).unwrap_or(&name);
                let (half, tail) = around(own, PROBE);
                shapes.insert((half.to_string(), tail.to_string()));
            }
        }
        if invoke_type == TYPE_PROBE {
            for name in &built {
                let own = name.strip_prefix(symbols.as_str()).unwrap_or(name);
                let (half, tail) = around(own, TYPE_PROBE);
                shapes.insert((half.to_string(), tail.to_string()));
            }
        }
    }
    assert_eq!(
        shapes.len(),
        8,
        "the probe's request, result, writer and completion, and the probe type's \
         table, tag, adapter and registration: {shapes:?}"
    );
    holds_apart("c11", &shapes, fixed, false);
}

/// docs/adr/0213, step 8c: a host registers a typed invoker through a function
/// of the engine on Rust, and through a member of the machine, which extends
/// its engine, on Kotlin and C++. Written `register_<type>_invoker` and
/// `register<Type>Invoker`, the registration of an `<invoke type="mesh-rpc">`
/// was the Rust and Kotlin engines' own `register_mesh_rpc_invoker`, and the
/// three spellings of `camera-v1` registered under one name. Rust and Kotlin
/// write it behind `register_invoker_of_` and `registerInvokerOf`, which no
/// function of either engine begins with; C++, whose static engine registers
/// through `registerInvoker` alone, keeps `register<Type>Invoker`. Turns red
/// where a registration is a function the engine or the machine has, where two
/// types register under one name, and where the shape of a registration spells
/// a name the engine or the machine fixes.
#[test]
fn no_registration_of_a_typed_invoker_is_a_function_its_engine_has() {
    let functions = rust_runtime_functions();
    let typed = types_read_off_the_engines(&functions);
    let model = model_with("registrations", &typed);
    let rust = Reserved {
        names: functions,
        ..Reserved::default()
    };
    let probe_pascal = to_pascal_case(TYPE_PROBE.to_string());
    for (backend, fixed, written, pattern, probe, pascal) in [
        (
            "rust",
            rust,
            render_rust(&model, MACHINE_PASCAL, "", "", false, &[]),
            r"\bfn\s+([a-z_][a-z0-9_]*)<I\b[^>]*>\(&mut self, invoker: I",
            TYPE_PROBE,
            false,
        ),
        (
            "kotlin",
            machine_members(Language::Kotlin),
            render_kotlin(&model, MACHINE_PASCAL).members,
            r"(?m)^    fun ([A-Za-z_][A-Za-z0-9_]*)\(invoker: ",
            probe_pascal.as_str(),
            true,
        ),
        (
            "cpp",
            machine_members(Language::Cpp),
            render_cpp(&model, &[]).members,
            r"(?m)^    void ([A-Za-z_][A-Za-z0-9_]*)\(std::shared_ptr<",
            probe_pascal.as_str(),
            true,
        ),
    ] {
        let registrations = found(pattern, &written);
        let distinct: BTreeSet<&String> = registrations.iter().collect();
        assert_eq!(
            distinct.len(),
            registrations.len(),
            "{backend}: two types register under one name: {registrations:?}"
        );
        assert_eq!(
            registrations.len(),
            typed.len(),
            "{backend}: each type is registered once: {registrations:?}"
        );
        for name in &registrations {
            assert!(
                !fixed.names.contains(name),
                "{backend}: `{name}` is a function its engine or its machine has"
            );
        }
        let shapes: BTreeSet<(String, String)> = registrations
            .iter()
            .filter(|name| name.contains(probe))
            .map(|name| {
                let (half, tail) = around(name, probe);
                (half.to_string(), tail.to_string())
            })
            .collect();
        assert_eq!(
            shapes.len(),
            1,
            "{backend}: the probe type is registered once: {shapes:?}"
        );
        holds_apart(backend, &shapes, &fixed, pascal);
    }
}
