// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// §scxml-5.3 — a typed reader never lands on a member the generated type
// already carries.
//
// `reader_names` reads the reserved names off the templates, and a template
// does not show every name it produces: a member built from a document id
// (`history_<state>`, `<machine>_on_entry_<state>`) is a prefix in the
// template and a whole name only in the output. So this renders real
// documents in every backend, scans each output for the members it defines,
// and holds every one of them to the reserved set. A member some template
// grows that the scan of the templates does not see fails here, rather than
// as a reader that duplicates it in somebody's generated code.
//
// And the half the reserved set exists for: a document whose `<data>` ids
// are the names that broke — keywords, members, ids that fold together —
// generates in every backend, with each refusal published in the manifest.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::str::FromStr;

use sce_build::forge::codegen_matrix::emitting;
use sce_build::forge::model::ForgeKind;
use sce_build::generator::Language;
use sce_build::reader_names::{
    c_type_names, c_type_names_written, emitted_members, rendered_members, reserved, reserved_in,
    rust_policy_methods, Case, Spellings, NOT_DECLARED,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn out_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sce-reader-names-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

/// Generate `fixture` for `language` into a fresh directory; return the
/// manifest and the artifacts' paths.
fn generate(
    fixture: &Path,
    language: Language,
    extra: &[&str],
    tag: &str,
) -> (serde_json::Value, Vec<PathBuf>) {
    let dir = out_dir(tag);
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("generate")
        .arg(fixture)
        .args(["-l", language.canonical_name(), "-o"])
        .arg(&dir)
        .args(extra)
        .current_dir(repo_root())
        .output()
        .expect("sce-codegen runs");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{} {}: generation failed:\n{}",
        fixture.display(),
        language.canonical_name(),
        String::from_utf8_lossy(&out.stderr)
    );
    let manifest: serde_json::Value =
        serde_json::from_str(stdout.lines().last().expect("a manifest line"))
            .expect("the manifest is JSON");
    let artifacts = manifest["artifacts"]
        .as_array()
        .expect("artifacts")
        .iter()
        .map(|a| PathBuf::from(a["path"].as_str().expect("artifact path")))
        .collect();
    (manifest, artifacts)
}

/// The document's own model, analyzed as the generator analyzes it.
fn model(fixture: &Path) -> sce_build::model::SCXMLModel {
    let path = fixture.to_string_lossy();
    let mut model = sce_build::parser::SCXMLParser::new()
        .parse_file(&path)
        .expect("fixture parses");
    sce_build::analyzer::analyze(&mut model, &path);
    model
}

/// Documents whose outputs between them reach the members a generated type
/// can carry: parallel regions and history, a local `<invoke>` with
/// `<finalize>`, host-run invokes, and a large real machine.
fn fixtures() -> Vec<(PathBuf, Vec<&'static str>)> {
    let root = repo_root();
    vec![
        (root.join("sce-build/tests/fixtures/no_std/parallel_history_probe.scxml"), vec![]),
        (
            root.join("sce-build/tests/fixtures/host_processor/statechart_host_invoker.scxml"),
            vec!["--host-invoker", "x-sce-host"],
        ),
        (
            root.join(
                "integration_resources/empty_finalize_updates_the_location/empty_finalize_updates_the_location.scxml",
            ),
            vec![],
        ),
        (root.join("examples/ai_loop/ai_loop.scxml"), vec![]),
    ]
}

#[test]
fn every_member_a_generated_type_defines_is_reserved() {
    let mut unreserved: BTreeSet<String> = BTreeSet::new();
    for (index, (fixture, extra)) in fixtures().into_iter().enumerate() {
        let model = model(&fixture);
        // A backend that emits nothing yet defines no member of a generated
        // type; its reserved words are held by `reader_names`' own tests.
        for language in emitting(ForgeKind::Statechart) {
            let readers: BTreeSet<String> = model
                .readable_variables
                .iter()
                .filter_map(|v| v.reader.as_ref())
                .map(|r| {
                    r.get(language)
                        .trim_start_matches("r#")
                        .trim_matches('`')
                        .to_string()
                })
                .collect();
            // What the generator adds beside the templates for this document,
            // which reader naming reserves for it.
            let emitted = emitted_members(language, &model);
            let (_, artifacts) = generate(
                &fixture,
                language,
                &extra,
                &format!("{index}-{}", language.canonical_name()),
            );
            // Every machine the run emitted — a local `<invoke>`'s child is
            // one too — is read with its own C11 symbol prefix.
            for artifact in artifacts {
                let source = std::fs::read_to_string(&artifact).expect("artifact reads");
                let stem = artifact.file_stem().unwrap_or_default().to_string_lossy();
                let machine = stem.strip_suffix("_sm").unwrap_or(&stem);
                for name in rendered_members(language, &source, &format!("{machine}_")) {
                    if !readers.contains(&name)
                        && !reserved(language).covers(&name, machine)
                        && !emitted.contains(&name)
                    {
                        unreserved.insert(format!(
                            "{} `{name}` in {}",
                            language.canonical_name(),
                            artifact.file_name().unwrap_or_default().to_string_lossy()
                        ));
                    }
                }
            }
        }
    }
    assert!(
        unreserved.is_empty(),
        "generated output defines members `reader_names::reserved` does not know of, so a \
         reader could be given one of these names:\n  {}",
        unreserved.into_iter().collect::<Vec<_>>().join("\n  ")
    );
}

/// docs/adr/0213, D6: a variable named as a function of another generated Rust
/// type keeps its reader in every backend. `taken` of
/// `tests/integration/inbox_probe.scxml` is a function of the Rust host
/// handles' door and none of the policy's. While a Rust reader was asked of
/// every function the Rust templates declare, the variable had no reader in
/// any backend, and the C++ and C11 hosts that read it back through `taken()`
/// and `inbox_probe_taken()` did not compile.
#[test]
fn a_variable_named_as_a_function_of_another_rust_type_keeps_its_reader() {
    // What makes the case: some generated Rust type has the function, and the
    // policy does not.
    assert!(reserved(Language::Rust).covers("taken", "inbox_probe"));
    assert!(!rust_policy_methods().covers("taken", ""));

    let fixture = repo_root().join("tests/integration/inbox_probe.scxml");
    let model = model(&fixture);
    assert!(
        model.unreadable_variables.is_empty(),
        "{:?}",
        model.unreadable_variables
    );
    let reader = model
        .readable_variables
        .iter()
        .find(|v| v.id == "taken")
        .and_then(|v| v.reader.clone())
        .expect("`taken` has a reader");
    assert_eq!(reader.rust, "taken");
    assert_eq!(reader.cpp, "taken");
    assert_eq!(reader.c11, "taken");

    for (language, defined) in [
        (
            Language::Cpp,
            "::std::optional<::std::string> taken() const {",
        ),
        (Language::Rust, "pub fn taken(&self) -> Option<String> {"),
        (Language::C11, "inbox_probe_taken("),
    ] {
        let (manifest, artifacts) = generate(
            &fixture,
            language,
            &["--host-invoker", "x-sce-host"],
            &format!("taken-{}", language.canonical_name()),
        );
        assert!(
            manifest
                .get("unreadable_variables")
                .is_none_or(|refused| refused.as_array().is_some_and(Vec::is_empty)),
            "{}: {manifest}",
            language.canonical_name()
        );
        let written: String = artifacts
            .iter()
            .map(|artifact| std::fs::read_to_string(artifact).expect("artifact reads"))
            .collect();
        assert!(
            written.contains(defined),
            "{}: the reader `{defined}` is not written",
            language.canonical_name()
        );
    }
}

/// The functions each `impl` of a generated Rust policy defines.
#[derive(Default)]
struct PolicyFunctions(BTreeSet<String>);

impl<'ast> syn::visit::Visit<'ast> for PolicyFunctions {
    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        let of = match item.self_ty.as_ref() {
            syn::Type::Path(path) => path.path.segments.last().map(|last| last.ident.to_string()),
            _ => None,
        };
        if of.is_some_and(|of| of.ends_with("Policy")) {
            for member in &item.items {
                if let syn::ImplItem::Fn(function) = member {
                    let name = function.sig.ident.to_string();
                    self.0.insert(name.trim_start_matches("r#").to_string());
                }
            }
        }
        syn::visit::visit_item_impl(self, item);
    }
}

/// docs/adr/0213, D6, read off what is written: every function a generated
/// Rust policy defines is one `reader_names::rust_policy_methods` holds, a
/// reader of the document's variables, or one the generator spells beside the
/// templates for the document. A Rust reader is asked of the policy's functions
/// alone, so a function the policy gains that the scan of its templates does
/// not see fails here, by name, rather than as a reader that declares it twice.
#[test]
fn every_function_a_rust_policy_defines_is_one_a_reader_is_asked_of() {
    let mut unheld: BTreeSet<String> = BTreeSet::new();
    for (index, (fixture, extra)) in fixtures().into_iter().enumerate() {
        let model = model(&fixture);
        let readers: BTreeSet<String> = model
            .readable_variables
            .iter()
            .filter_map(|v| v.reader.as_ref())
            .map(|r| r.rust.trim_start_matches("r#").to_string())
            .collect();
        let emitted = emitted_members(Language::Rust, &model);
        let (_, artifacts) = generate(&fixture, Language::Rust, &extra, &format!("policy-{index}"));
        for artifact in artifacts
            .iter()
            .filter(|artifact| artifact.extension().is_some_and(|ext| ext == "rs"))
        {
            let source = std::fs::read_to_string(artifact).expect("artifact reads");
            let tree = syn::parse_file(&source).expect("the generated machine parses as Rust");
            let mut functions = PolicyFunctions::default();
            syn::visit::Visit::visit_file(&mut functions, &tree);
            for name in functions.0 {
                if !readers.contains(&name)
                    && !name.starts_with("sce_")
                    && !rust_policy_methods().covers(&name, "")
                    && !emitted.contains(&name)
                {
                    unheld.insert(format!(
                        "`{name}` in {}",
                        artifact.file_name().unwrap_or_default().to_string_lossy()
                    ));
                }
            }
        }
    }
    assert!(
        unheld.is_empty(),
        "a generated Rust policy defines functions `reader_names::rust_policy_methods` does \
         not hold, so a reader could be given one of these names:\n  {}",
        unheld.into_iter().collect::<Vec<_>>().join("\n  ")
    );
}

/// docs/adr/0213, D14: every type name a generated C11 or C++ file writes where
/// a scope looks its ordinary identifiers up is one a document cannot name a
/// variable, a parameter or a member: one `reader_names::c_type_names` holds,
/// or a keyword the backend reserves already (`wchar_t` in C++). That set is
/// read from the templates and from the spelling of each scalar type; a type
/// the generator comes to write by another path (a Rust emitter's own text)
/// fails here, by name. A type built from a machine's name, under the C11
/// symbol prefix of a machine the run emitted, is the document's and is not one.
#[test]
fn every_type_name_a_c_output_writes_unqualified_is_held() {
    let mut unheld: BTreeSet<String> = BTreeSet::new();
    for (index, (fixture, extra)) in fixtures().into_iter().enumerate() {
        for language in emitting(ForgeKind::Statechart)
            .filter(|language| matches!(language, Language::C11 | Language::Cpp))
        {
            let (_, artifacts) = generate(
                &fixture,
                language,
                &extra,
                &format!("types-{index}-{}", language.canonical_name()),
            );
            // Every machine the run emitted, a local `<invoke>`'s child among
            // them, prefixes the types built from its name.
            let prefixes: Vec<String> = artifacts
                .iter()
                .map(|artifact| {
                    let stem = artifact.file_stem().unwrap_or_default().to_string_lossy();
                    format!("{}_", stem.strip_suffix("_sm").unwrap_or(&stem))
                })
                .collect();
            for artifact in &artifacts {
                let source = std::fs::read_to_string(artifact).expect("artifact reads");
                for name in c_type_names_written(language, &source) {
                    let built = prefixes
                        .iter()
                        .any(|prefix| name.starts_with(prefix.as_str()));
                    let held =
                        c_type_names(language).contains(&name) || reserved_word(language, &name);
                    if !built && !held {
                        unheld.insert(format!(
                            "{} `{name}` in {}",
                            language.canonical_name(),
                            artifact.file_name().unwrap_or_default().to_string_lossy()
                        ));
                    }
                }
            }
        }
    }
    assert!(
        unheld.is_empty(),
        "generated C11 or C++ writes types `reader_names::c_type_names` does not hold, so a \
         document could name a parameter or a member as one:\n  {}",
        unheld.into_iter().collect::<Vec<_>>().join("\n  ")
    );
}

/// Whether `language` reserves `spelled`, asked of the one keyword list
/// `reader_names` keeps for every backend.
fn reserved_word(language: Language, spelled: &str) -> bool {
    let mut spellings: Spellings = NOT_DECLARED;
    let column = Language::ALL
        .iter()
        .position(|l| *l == language)
        .expect("a language of Language::ALL");
    spellings[column] = &[Case::Verbatim];
    reserved_in(spelled, &spellings).is_some()
}

#[test]
fn names_that_broke_generation_now_generate_and_say_why_they_have_no_reader() {
    // The integration fixture every backend's driver also compiles and runs.
    let fixture =
        repo_root().join("integration_resources/typed_reader_names/typed_reader_names.scxml");
    let expected_refusals: BTreeSet<(&str, &str)> = [
        ("auto", "keyword"),
        ("self", "keyword"),
        ("new", "member-collision"),
        ("start", "member-collision"),
        ("t", "member-collision"),
        ("a-b", "duplicate-spelling"),
    ]
    .into_iter()
    .collect();
    for language in emitting(ForgeKind::Statechart) {
        let (manifest, _) = generate(
            &fixture,
            language,
            &[],
            &format!("names-{}", language.canonical_name()),
        );
        let refused: BTreeSet<(String, String)> = manifest["unreadable_variables"]
            .as_array()
            .unwrap_or_else(|| panic!("no unreadable_variables: {manifest}"))
            .iter()
            .map(|u| {
                (
                    u["var"].as_str().unwrap_or("").to_string(),
                    u["reason"].as_str().unwrap_or("").to_string(),
                )
            })
            .collect();
        let expected: BTreeSet<(String, String)> = expected_refusals
            .iter()
            .map(|(v, r)| (v.to_string(), r.to_string()))
            .collect();
        assert_eq!(
            refused,
            expected,
            "{}: {manifest}",
            language.canonical_name()
        );
    }

    // The escaped keywords keep their readers, spelled each language's way.
    let model = model(&fixture);
    let reader = |id: &str| {
        model
            .readable_variables
            .iter()
            .find(|v| v.id == id)
            .and_then(|v| v.reader.clone())
            .unwrap_or_else(|| panic!("`{id}` has a reader"))
    };
    assert_eq!(reader("box").rust, "r#box");
    assert_eq!(reader("object").kotlin, "`object`");
    assert_eq!(reader("pass").python, "pass_");
    assert_eq!(reader("screen-rules").cpp, "screen_rules");
    assert_eq!(
        Language::from_str("c11")
            .map(|l| reader("a_b").get(l).to_string())
            .ok()
            .as_deref(),
        Some("a_b")
    );
}
