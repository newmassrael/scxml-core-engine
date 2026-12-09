// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a procedure's document names (a datum, a helper) is held under the
//! prefix a statechart's variable is held under on the same backend
//! (docs/adr/0213, D10): `v_<snake_case name>` in C++, C11 and Python,
//! `v<PascalCase name>` in Kotlin, Go and Swift. Rust is held to the same in
//! `a_rust_procedure_dispatches_by_flat_ifs`.
//!
//! Before, C++ wrote a datum `doneData` as a second `doneData_` of the
//! class, Go an input `handler` as a second parameter of `newPolicy`,
//! Kotlin a datum `serviceHandler` as a property that hid the base's, and C11
//! an input `current` as the local its decision tree walks with. Python kept
//! a list of the names its class owned and shifted a datum off them, and Swift
//! refused a variable named for a member of the class.
//!
//! The host's names stay the author's: the setter (`set<PascalCase name>`,
//! `set_<snake_case name>`) and, where a caller may write it, the parameter of
//! `execute` (Kotlin, Python).
//!
//! The last tests rename a datum, an input and a helper of a catalog procedure
//! to every name the backend's own template writes, and to a few the runtime's
//! base classes hold. Each renaming is refused when the document is validated
//! or generates the code of the catalog procedure with the member, the setter
//! and the named parameter exchanged and no other name moved: a name of the
//! document reaches the generated code in those three spellings and in no
//! other.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use regex::Regex;
use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::forge::generator::{procedure_member, procedure_wrapper_param};
use sce_build::generator::Language;
use sce_build::reader_names::{code_only, Case};
use sce_build::template_lexing::{classify, classify_template, Syntax};
use sce_build::{compile_forge_with_imports, DocumentLabel, ForgeCompileOptions};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn resources() -> PathBuf {
    repository().join("tests/forge/resources")
}

/// The catalog procedure `fixture`, as written.
fn document(fixture: &str) -> String {
    let path = resources().join(format!("{fixture}.scxml"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// Everything `language` generates for `text`, a document of the catalog
/// procedure `fixture`, or the code of the refusal the document is given.
fn generate(text: &str, fixture: &str, language: Language) -> Result<String, &'static str> {
    let options = ForgeCompileOptions {
        // A Go document is generated into a module.
        go_module_prefix: Some("github.com/test/procedure".to_string()),
        ..ForgeCompileOptions::default()
    };
    compile_forge_with_imports(
        text,
        DocumentLabel::symmetric(fixture),
        language,
        &resources(),
        &options,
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

/// The code `language` generates for the catalog procedure `fixture`.
fn generated(fixture: &str, language: Language) -> String {
    generate(&document(fixture), fixture, language)
        .unwrap_or_else(|code| panic!("{fixture} is refused for {language:?}: {code}"))
}

fn assert_holds(code: &str, fragments: &[&str], language: Language) {
    for fragment in fragments {
        assert!(
            code.contains(fragment),
            "{language:?}: `{fragment}` is missing:\n{code}"
        );
    }
}

fn assert_holds_none(code: &str, fragments: &[&str], language: Language) {
    for fragment in fragments {
        assert!(
            !code.contains(fragment),
            "{language:?}: `{fragment}` is still written:\n{code}"
        );
    }
}

/// Turns red where `render_procedure_cpp` or its template spells a member, a
/// parameter of `execute` or a read of one as the name and a `_`.
#[test]
fn a_cpp_procedure_holds_its_data_and_helpers_under_the_prefix() {
    let code = generated("procedure_security_access", Language::Cpp);
    assert_holds(
        &code,
        &[
            "uint32_t v_ecu_addr{};",
            "int32_t v_max_retries = 3;",
            "void setEcuAddr(uint32_t value) {",
            "v_ecu_addr = value;",
            "v_compute_key = std::move(fn);",
            "req.addr = std::to_string(v_ecu_addr);",
            "req.payload = v_compute_key(v_seed);",
            "if (v_retry_count < v_max_retries) {",
            "v_seed = std::move(_scope_tmp);",
            "v_retry_count = v_retry_count + 1;",
            "sm.setComputeKey(std::move(v_compute_key));",
            "sm.setEcuAddr(v_ecu_addr);",
        ],
        Language::Cpp,
    );
    assert_holds_none(
        &code,
        &["ecuAddr_", "seed_ ", "computeKey_", "retryCount_"],
        Language::Cpp,
    );
}

/// Turns red where `render_procedure_go` or its template spells a field of
/// the policy, a parameter of `newPolicy` and `Execute` or a read of one as
/// the name alone.
#[test]
fn a_go_procedure_holds_its_data_and_helpers_under_the_prefix() {
    let code = generated("procedure_security_access", Language::Go);
    assert_holds(
        &code,
        &[
            "\tvEcuAddr\tuint32\n",
            "\tvComputeKey func([]byte) []byte\n",
            "func newPolicy(handler forge.ServiceHandler, vComputeKey func([]byte) []byte, vEcuAddr uint32) *policy {",
            "\tif vComputeKey == nil {",
            "\t\tvEcuAddr: vEcuAddr,",
            "\t\tvMaxRetries: 3,",
            "\t\tvComputeKey: vComputeKey,",
            "fmt.Sprint(p.vEcuAddr)",
            "Payload: p.vComputeKey(p.vSeed),",
            "if p.vRetryCount < p.vMaxRetries {",
            "p.vSeed = scopeTmp",
            "p.vRetryCount = p.vRetryCount + 1",
            "func Execute(handler forge.ServiceHandler, vComputeKey func([]byte) []byte, vEcuAddr uint32) forge.ProcedureRunResult {",
            "p := newPolicy(handler, vComputeKey, vEcuAddr)",
        ],
        Language::Go,
    );
    assert_holds_none(
        &code,
        &["p.ecuAddr", "p.seed", "p.computeKey", "\tecuAddr\t"],
        Language::Go,
    );
}

/// Turns red where `render_procedure_kotlin` drops the rename of a datum or a
/// helper to its property, where the template spells the property as the
/// name alone, or where the wrapper's parameter stops being the author's.
#[test]
fn a_kotlin_procedure_holds_its_data_and_helpers_under_the_prefix() {
    let code = generated("procedure_security_access", Language::Kotlin);
    assert_holds(
        &code,
        &[
            "private var vEcuAddr: UInt = 0u",
            "private var vMaxRetries: Int = 3",
            "private var vComputeKey: (ByteArray) -> ByteArray = ",
            "fun setComputeKey(fn: (ByteArray) -> ByteArray) {",
            "this.vComputeKey = fn",
            "this.vEcuAddr = value",
            "addr = (vEcuAddr).toString(),",
            "payload = vComputeKey(vSeed),",
            "if (vRetryCount < vMaxRetries) return Triple(",
            "vSeed = scopeTmp",
            "vRetryCount = vRetryCount + 1",
            "    computeKey: (ByteArray) -> ByteArray,\n    ecuAddr: UInt",
            "sm.setComputeKey(computeKey)",
            "sm.setEcuAddr(ecuAddr)",
        ],
        Language::Kotlin,
    );
    assert_holds_none(
        &code,
        &["private var ecuAddr", "this.ecuAddr", "= computeKey(seed)"],
        Language::Kotlin,
    );
}

/// Turns red where `render_procedure_c_l2` or its template spells a member of
/// the state, a parameter of the execute function or a read of one as the
/// snake_case name alone.
#[test]
fn a_c11_procedure_holds_its_data_and_helpers_under_the_prefix() {
    let code = generated("procedure_security_access", Language::C11);
    assert_holds(
        &code,
        &[
            "uint32_t v_ecu_addr;",
            "int32_t v_max_retries;",
            "sce_forge_bytes_t (*v_compute_key)(sce_forge_bytes_t);",
            "(uint64_t)(_st->v_ecu_addr)",
            "_req.payload = _st->v_compute_key(_st->v_seed);",
            "if (_st->v_retry_count < _st->v_max_retries) {",
            "_st->v_seed = _scope_tmp;",
            "_st->v_retry_count = _st->v_retry_count + 1;",
            "sce_forge_bytes_t (*v_compute_key)(sce_forge_bytes_t),\n    uint32_t v_ecu_addr) {",
            "_st.v_compute_key = v_compute_key;",
            "_st.v_ecu_addr = v_ecu_addr;",
            "_st.v_max_retries = 3;",
        ],
        Language::C11,
    );
    assert_holds_none(
        &code,
        &["_st->ecu_addr", "_st->seed", "_st.compute_key", " ecu_addr"],
        Language::C11,
    );
}

/// A decision tree is one function whose parameters are the inputs and whose
/// local is `current`. Turns red where `render_procedure_c` declares a
/// parameter, or reads one, as the snake_case name alone.
#[test]
fn a_c11_decision_tree_takes_its_inputs_under_the_prefix() {
    let code = generated("procedure_diamond", Language::C11);
    assert_holds(
        &code,
        &[
            "(uint16_t v_sensor_value, const char *v_mode) {",
            "(void)v_sensor_value;",
            "(void)v_mode;",
            "if (v_sensor_value > 1000) {",
            "sce_text_compare(v_mode, \"strict\") == 0",
        ],
        Language::C11,
    );
    assert_holds_none(&code, &[" sensor_value", "*mode", "(mode"], Language::C11);
}

/// Turns red where `render_procedure_python` or its template stores a datum
/// or a helper as `self._<name>`, the attribute the class's own are stored
/// as, or where the wrapper's parameter stops being the author's.
#[test]
fn a_python_procedure_holds_its_data_and_helpers_under_the_prefix() {
    let code = generated("procedure_security_access", Language::Python);
    assert_holds(
        &code,
        &[
            "self.v_ecu_addr: int = 0",
            "self.v_max_retries: int = 3",
            "self.v_compute_key: Callable[[bytes], bytes] = _unset_helper_raiser(\"computeKey\", \"set_compute_key\")",
            "def set_compute_key(self, fn: Callable[[bytes], bytes]) -> None:",
            "self.v_compute_key = fn",
            "def set_ecu_addr(self, value: int) -> None:",
            "self.v_ecu_addr = value",
            "addr=str(self.v_ecu_addr),",
            "payload=self.v_compute_key(self.v_seed),",
            "if self.v_retry_count < self.v_max_retries:",
            "self.v_retry_count = self.v_retry_count + 1",
            "    compute_key: Callable[[bytes], bytes],\n    ecu_addr: int,\n",
            "sm.set_compute_key(compute_key)",
            "sm.set_ecu_addr(ecu_addr)",
        ],
        Language::Python,
    );
    assert_holds_none(
        &code,
        &["self._ecu_addr", "self._seed", "self._compute_key"],
        Language::Python,
    );
}

/// Turns red where `render_procedure_swift` drops the rename of a variable or
/// a helper to its property, or where the template spells the property or the
/// parameter of `execute` as the name alone.
#[test]
fn a_swift_procedure_holds_its_data_and_helpers_under_the_prefix() {
    let code = generated("procedure_security_access", Language::Swift);
    assert_holds(
        &code,
        &[
            "private var vEcuAddr: UInt32 = 0",
            "private var vMaxRetries: Int32 = 3",
            "private var vComputeKey: ([UInt8]) -> [UInt8] = ",
            "public func setComputeKey(_ fn: @escaping ([UInt8]) -> [UInt8]) {",
            "self.vComputeKey = fn",
            "self.vEcuAddr = value",
            "addr: String(vEcuAddr))",
            "payload: vComputeKey(vSeed))",
            "if vRetryCount < vMaxRetries {",
            "vSeed = sceValue",
            "vRetryCount = vRetryCount + 1",
            "_ vComputeKey: @escaping ([UInt8]) -> [UInt8],\n        _ vEcuAddr: UInt32",
            "sceMachine.setComputeKey(vComputeKey)",
            "sceMachine.setEcuAddr(vEcuAddr)",
        ],
        Language::Swift,
    );
    assert_holds_none(
        &code,
        &[
            "private var ecuAddr",
            "self.ecuAddr",
            "payload: computeKey(seed)",
        ],
        Language::Swift,
    );
}

/// The first line of `code` that begins, after its indentation, with `start`.
fn line_starting<'a>(code: &'a str, start: &str, language: Language) -> &'a str {
    code.lines()
        .map(str::trim_start)
        .find(|line| line.starts_with(start))
        .unwrap_or_else(|| panic!("{language:?}: no line begins `{start}`:\n{code}"))
}

/// An internal datum's initial value is written where the record is built,
/// and on three backends an input is in reach there: a Kotlin property reads
/// the properties declared before it, Go's `newPolicy` has the input as its
/// parameter, and C11's execute function has stored it in its state. Turns
/// red where one of the three writes the initial value with no rename, so it
/// reads the input by the name the document gave it, which nothing declares.
#[test]
fn an_initial_value_reads_an_input_where_the_backend_holds_it() {
    let input = r#"<data id="ecuAddr" sce:type="uint32" sce:direction="in"/>"#;
    let text = document("procedure_security_access");
    assert!(
        text.contains(input),
        "the fixture no longer declares {input}"
    );
    let text = text.replace(
        input,
        &format!(
            r#"{input}
    <data id="firstAddr" expr="ecuAddr" sce:type="uint32" sce:direction="internal"/>"#
        ),
    );
    let of = |language: Language| {
        generate(&text, "procedure_security_access", language)
            .unwrap_or_else(|code| panic!("{language:?} refuses an initial value: {code}"))
    };

    let kotlin = of(Language::Kotlin);
    let line = line_starting(&kotlin, "private var vFirstAddr:", Language::Kotlin);
    assert!(line.contains("vEcuAddr"), "{line}");

    let go = of(Language::Go);
    let line = line_starting(&go, "vFirstAddr:", Language::Go);
    assert!(line.contains("vEcuAddr") && !line.contains("p."), "{line}");

    let c11 = of(Language::C11);
    let line = line_starting(&c11, "_st.v_first_addr =", Language::C11);
    assert!(line.contains("_st.v_ecu_addr"), "{line}");
}

/// An input named for the function the runtime hands an event's data to
/// (docs/adr/0213, step 6d): the setter is the host's, `set` and the input's
/// name, and the runtime's function is the generator's, `sce` and its name,
/// so each is defined once. Turns red where a template names the runtime's
/// function `setPendingEventData`, `set_pending_event_data` or
/// `SetPendingEventData` again: on C++ and Rust the input's setter is then a
/// second function of that name, and Go writes the old name.
#[test]
fn an_input_named_for_the_runtimes_function_has_a_setter_of_its_own() {
    let fixture = "procedure_security_access";
    let text = document(fixture).replace("ecuAddr", "pendingEventData");
    for (language, setter, setters, runtime) in [
        (
            Language::Cpp,
            "void setPendingEventData(",
            1,
            "void sceSetPendingEventData(std::string data) {",
        ),
        (
            Language::Rust,
            "fn set_pending_event_data(",
            1,
            "fn sce_set_pending_event_data(&mut self, data: String) {",
        ),
        (
            Language::Go,
            ") SetPendingEventData(",
            0,
            "SceSetPendingEventData(d string)",
        ),
    ] {
        let code = generate(&text, fixture, language)
            .unwrap_or_else(|code| panic!("{language:?}: `pendingEventData` is refused: {code}"));
        assert_eq!(
            code.matches(setter).count(),
            setters,
            "{language:?}: `{setter}` is not written {setters} time(s):\n{code}"
        );
        assert_holds(&code, &[runtime], language);
    }
}

/// The identifiers of `source` that are code, with how often each is
/// written: comments and literals are blanked first.
fn names_of(source: &str, syntax: Syntax) -> BTreeMap<String, usize> {
    let word = Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").expect("a fixed pattern");
    let mut names = BTreeMap::new();
    for name in word.find_iter(&code_only(source, &classify(source, syntax))) {
        *names.entry(name.as_str().to_string()).or_default() += 1;
    }
    names
}

/// The names the runtime's base of a procedure holds on some backend, which
/// the template of that backend need not write.
const NAMES_OF_THE_RUNTIME: &[&str] = &[
    "serviceHandler",
    "doneData",
    "pendingEventData",
    "runToCompletion",
    "setServiceHandler",
    "noneEvent",
    "handler",
    "sm",
    "current",
    "state",
    "event",
    "policy",
    "p",
];

/// Every name a document may be asked to take for `language`: each identifier
/// the backend's procedure template writes in its code (a `{{ … }}` is what
/// the document gives and is left out), the same without the underscores a
/// backend puts around a name of its own, and the runtime's.
fn names_to_take(language: Language) -> BTreeSet<String> {
    let directory = repository()
        .join("tools/codegen/templates/forge")
        .join(language.forge_template_subdir());
    let templates: Vec<PathBuf> = std::fs::read_dir(&directory)
        .unwrap_or_else(|e| panic!("read {}: {e}", directory.display()))
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("procedure."))
        })
        .collect();
    assert_eq!(templates.len(), 1, "{language:?}: {templates:?}");
    let text = std::fs::read_to_string(&templates[0])
        .unwrap_or_else(|e| panic!("read {}: {e}", templates[0].display()));
    let code = code_only(
        &text,
        &classify_template(&text, Syntax::of_language(language)),
    );
    let tag = Regex::new(r"(?s)\{\{.*?\}\}|\{%.*?%\}").expect("a fixed pattern");
    let code = tag.replace_all(&code, " ");
    let word = Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").expect("a fixed pattern");
    let mut names: BTreeSet<String> = NAMES_OF_THE_RUNTIME
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    for name in word.find_iter(&code) {
        names.insert(name.as_str().to_string());
        names.insert(name.as_str().trim_matches('_').to_string());
    }
    // `_event` is the document language's own name, read by the fixture.
    names.retain(|name| !name.is_empty() && !name.starts_with("_event"));
    assert!(
        names.len() > NAMES_OF_THE_RUNTIME.len() + 20,
        "{language:?}: the template was not read: {names:?}"
    );
    names
}

/// How `language` spells what a host calls to set the input or the helper
/// `name`; `None` where the values are handed to the function that builds
/// the procedure and there is no setter.
fn setter(name: &str, language: Language) -> Option<String> {
    match language {
        Language::Cpp | Language::Kotlin | Language::Swift => {
            Some(format!("set{}", Case::Pascal.spell(name)))
        }
        Language::Python | Language::Rust => Some(format!("set_{}", Case::Snake.spell(name))),
        Language::Go | Language::C11 => None,
    }
}

/// What the generated code spells from the name of a datum: its member, and
/// for an input or a helper its setter and the parameter a caller may name.
fn spellings(name: &str, held_only: bool, language: Language) -> Vec<String> {
    let mut spelled = vec![procedure_member(name, language)];
    if !held_only {
        spelled.extend(setter(name, language));
        spelled.extend(procedure_wrapper_param(name, language));
    }
    spelled
}

/// The catalog procedure `fixture` with its name `from` written as each name of
/// [`names_to_take`]: refused when the document is validated, or generated as
/// the catalog procedure is with the spellings of `from` exchanged for those of
/// the name and every other name written as often as before.
fn assert_a_name_moves_only_its_own_spellings(
    fixture: &str,
    from: &str,
    held_only: bool,
    language: Language,
) {
    let text = document(fixture);
    assert!(text.contains(from), "{fixture} no longer names `{from}`");
    let syntax = Syntax::of_language(language);
    let base = names_of(&generated(fixture, language), syntax);
    let of_from = spellings(from, held_only, language);
    for spelled in &of_from {
        assert!(
            base.contains_key(spelled),
            "{language:?}: {fixture} does not write `{spelled}` for `{from}`: {base:?}"
        );
    }
    let mut generated_for = 0usize;
    for to in names_to_take(language) {
        let code = match generate(&text.replace(from, &to), fixture, language) {
            Ok(code) => code,
            Err(code) => {
                assert!(
                    code.starts_with("validation/"),
                    "{language:?}: `{to}` for `{from}` of {fixture} is refused, and not as \
                     a name a document may not use: {code}"
                );
                continue;
            }
        };
        generated_for += 1;
        let of_to = spellings(&to, held_only, language);
        let mut expected: BTreeMap<String, usize> = BTreeMap::new();
        for (name, count) in &base {
            let name = of_from
                .iter()
                .position(|spelled| spelled == name)
                .map_or(name, |at| &of_to[at]);
            *expected.entry(name.clone()).or_default() += count;
        }
        let got = names_of(&code, syntax);
        let moved: Vec<String> = expected
            .keys()
            .chain(got.keys())
            .filter(|name| expected.get(*name) != got.get(*name))
            .map(|name| {
                format!(
                    "`{name}` {}x, expected {}x",
                    got.get(name).copied().unwrap_or(0),
                    expected.get(name).copied().unwrap_or(0)
                )
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        assert!(
            moved.is_empty(),
            "{language:?}: `{to}` for `{from}` of {fixture} moves other names than its \
             own {of_to:?}: {moved:?}\n{code}"
        );
    }
    assert!(
        generated_for > 20,
        "{language:?}: {generated_for} names generated for `{from}` of {fixture}"
    );
}

/// An internal datum, an input and a helper of a procedure with sends, guards
/// and assignments, and an input of a decision tree, each by every name of
/// [`names_to_take`].
fn assert_every_name_the_template_gives_is_a_name_of_the_document(language: Language) {
    assert_a_name_moves_only_its_own_spellings(
        "procedure_security_access",
        "maxRetries",
        true,
        language,
    );
    assert_a_name_moves_only_its_own_spellings(
        "procedure_security_access",
        "ecuAddr",
        false,
        language,
    );
    assert_a_name_moves_only_its_own_spellings(
        "procedure_security_access",
        "computeKey",
        false,
        language,
    );
    assert_a_name_moves_only_its_own_spellings("procedure_diamond", "sensorValue", false, language);
}

/// Turns red where a C++ procedure spells a name of the document outside its
/// member and its setter: `doneData` was a second `doneData_`.
#[test]
fn a_cpp_procedure_takes_every_name_its_template_gives() {
    assert_every_name_the_template_gives_is_a_name_of_the_document(Language::Cpp);
}

/// Turns red where a Go procedure spells a name of the document outside its
/// field: `handler` was a second parameter of `newPolicy`.
#[test]
fn a_go_procedure_takes_every_name_its_template_gives() {
    assert_every_name_the_template_gives_is_a_name_of_the_document(Language::Go);
}

/// Turns red where a Kotlin procedure spells a name of the document outside
/// its property, its setter and the wrapper's parameter: `serviceHandler`
/// hid the base's property, and a parameter `sm` was the machine.
#[test]
fn a_kotlin_procedure_takes_every_name_its_template_gives() {
    assert_every_name_the_template_gives_is_a_name_of_the_document(Language::Kotlin);
}

/// Turns red where a C11 procedure spells a name of the document outside its
/// member and its parameter: an input `current` was the tree's own local.
#[test]
fn a_c11_procedure_takes_every_name_its_template_gives() {
    assert_every_name_the_template_gives_is_a_name_of_the_document(Language::C11);
}

/// Turns red where a Python procedure spells a name of the document outside
/// its attribute, its setter and the wrapper's parameter.
#[test]
fn a_python_procedure_takes_every_name_its_template_gives() {
    assert_every_name_the_template_gives_is_a_name_of_the_document(Language::Python);
}

/// Turns red where a Swift procedure spells a name of the document outside
/// its property and its setter: `doneData` was refused for this backend
/// alone.
#[test]
fn a_swift_procedure_takes_every_name_its_template_gives() {
    assert_every_name_the_template_gives_is_a_name_of_the_document(Language::Swift);
}
