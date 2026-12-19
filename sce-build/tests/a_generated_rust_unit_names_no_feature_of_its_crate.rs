// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A generated Rust unit names no feature of the crate that includes it
//! (docs/adr/0053, amendment of 2026-12-07).
//!
//! A `cfg(feature = ...)` written into a unit is read against the features of
//! the crate the unit is compiled in, not the runtime's: a crate that declares
//! no such feature meets `unexpected_cfgs`, which `-D warnings` makes an
//! error, and one that declares it carries a line that exists only for code it
//! never wrote. What exists only with an allocator is declared through the
//! runtime's `with_alloc!`, and a bounded collection holds its slots in the
//! runtime's `slots::Slots`, so the runtime asks its own feature where it is
//! built.
//!
//! The rule is over every Rust kind: each document of `tests/forge/resources`
//! is printed as it is, and a codec's view besides, and a bounded collection
//! with its element and a statechart are printed through the set compiler.
//! No `cfg` predicate of any printed file names a feature but one its document
//! declares itself: a feature a document declares (docs/adr/0072, docs/adr/0057,
//! docs/adr/0199) is the document's, spelled by its author for the crate they
//! build, and the generator prints it because the document names it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::{
    compile_forge_with_imports, compile_scxml_with_imports, DocumentLabel, ForgeCompileOptions,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The kind a document declares on its root, `None` for a statechart.
fn declared_kind(text: &str) -> Option<String> {
    let at = text.find("sce:kind=\"")? + "sce:kind=\"".len();
    let len = text[at..].find('"')?;
    Some(text[at..at + len].to_string())
}

/// The features a document declares itself: the value of every `feature`
/// attribute in `text` (an arm's, docs/adr/0072; a known identity's,
/// docs/adr/0199).
fn declared_features(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("feature=\"") {
        let start = from + at;
        let open = start + "feature=\"".len();
        from = open;
        // An attribute of another name that only ends in `feature` is not it.
        if !text[..start]
            .chars()
            .next_back()
            .is_some_and(char::is_whitespace)
        {
            continue;
        }
        if let Some(len) = text[open..].find('"') {
            found.insert(text[open..open + len].to_string());
        }
    }
    found
}

/// The feature each `feature = "..."` of `predicate` names.
fn features_named(predicate: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = predicate[from..].find("feature") {
        let start = from + at;
        from = start + "feature".len();
        let rest = predicate[from..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('"') else {
            continue;
        };
        if let Some(len) = rest.find('"') {
            found.push(rest[..len].to_string());
        }
    }
    found
}

/// A file printed for the rule: its name, its text, and the features the
/// document it was printed from declares itself.
struct Printed {
    name: String,
    text: String,
    declared: BTreeSet<String>,
}

/// The predicate of every `cfg(..)`, `cfg_attr(..)` and `cfg!(..)` in
/// `source`: the text between the opening parenthesis and the one that
/// closes it.
fn cfg_predicates(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for opener in ["cfg(", "cfg_attr(", "cfg!("] {
        let mut from = 0;
        while let Some(at) = source[from..].find(opener) {
            let start = from + at;
            let open = start + opener.len();
            from = open;
            // A name that only ends in `cfg` is not the attribute.
            let before = source[..start].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let mut depth = 1usize;
            let mut end = open;
            for (offset, c) in source[open..].char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end = open + offset;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            found.push(source[open..end].to_string());
        }
    }
    found
}

/// The Rust files of every document of `tests/forge/resources`, each with
/// the features its document declares, and the kinds that printed one. A
/// document the forge route does not print alone (a statechart, a kind with no
/// Rust unit, one whose imports reach outside the directory) prints nothing
/// here.
fn printed_resources() -> (Vec<Printed>, Vec<String>) {
    let resources = repo_root().join("tests/forge/resources");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&resources)
        .expect("read tests/forge/resources")
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "scxml"))
        .collect();
    paths.sort();
    let mut files = Vec::new();
    let mut kinds = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(&path).expect("read a resource");
        let Some(kind) = declared_kind(&text) else {
            continue;
        };
        let declared = declared_features(&text);
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("a resource has a UTF-8 stem")
            .to_string();
        let plain = ForgeCompileOptions::default();
        let viewed = ForgeCompileOptions {
            views: true,
            ..ForgeCompileOptions::default()
        };
        let options: &[&ForgeCompileOptions] = if kind == "codec" {
            &[&plain, &viewed]
        } else {
            &[&plain]
        };
        for options in options {
            let Ok(output) = compile_forge_with_imports(
                &text,
                DocumentLabel::symmetric(&stem),
                Language::Rust,
                &resources,
                options,
            ) else {
                continue;
            };
            let rust: Vec<Printed> = output
                .files
                .into_iter()
                .filter(|(name, _)| name.ends_with(".rs"))
                .map(|(name, text)| Printed {
                    name,
                    text,
                    declared: declared.clone(),
                })
                .collect();
            if !rust.is_empty() && !kinds.contains(&kind) {
                kinds.push(kind.clone());
            }
            files.extend(rust);
        }
    }
    (files, kinds)
}

/// A codec, a bounded collection of it, and a statechart, printed through the
/// set compiler, each file as (file name, text).
fn printed_set() -> Vec<(String, String)> {
    let dir = tempfile::tempdir().expect("tempdir");
    let codec = dir.path().join("entry.scxml");
    std::fs::write(
        &codec,
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="entry" version="1.0">
  <datamodel>
    <sce:field id="key_expr_id" sce:type="uint32" sce:byte="0" sce:bit-size="32"/>
    <sce:field id="callback_id" sce:type="uint32" sce:byte="4" sce:bit-size="32"/>
  </datamodel>
</scxml>"##,
    )
    .expect("write the codec");
    let collection = dir.path().join("entries.scxml");
    std::fs::write(
        &collection,
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="bounded-collection" name="entries" version="1.0">
  <sce:element-type>entry</sce:element-type>
  <sce:capacity const="4"/>
</scxml>"##,
    )
    .expect("write the collection");
    let machine = dir.path().join("door.scxml");
    std::fs::write(
        &machine,
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       initial="closed" datamodel="ecmascript" name="door">
  <datamodel>
    <data id="opened" expr="0"/>
  </datamodel>
  <state id="closed">
    <transition event="open" target="open">
      <assign location="opened" expr="opened + 1"/>
    </transition>
  </state>
  <state id="open">
    <transition event="close" cond="opened &lt; 3" target="closed"/>
    <transition event="close" target="done"/>
  </state>
  <final id="done"/>
</scxml>
"##,
    )
    .expect("write the machine");
    let template_dir = sce_build::find_template_dir_for(Language::Rust);
    let options = ForgeCompileOptions::default();
    let mut files = Vec::new();
    let forge = compile_scxml_with_imports(
        &[],
        &[codec.as_path(), collection.as_path()],
        &template_dir,
        Language::Rust,
        &options,
        None,
    )
    .expect("the codec and its collection print");
    let statechart = compile_scxml_with_imports(
        &[machine.as_path()],
        &[],
        &template_dir,
        Language::Rust,
        &options,
        None,
    )
    .expect("the statechart prints");
    for (_, output) in forge.into_iter().chain(statechart) {
        files.extend(
            output
                .files
                .into_iter()
                .filter(|(name, _)| name.ends_with(".rs")),
        );
    }
    files
}

#[test]
fn no_printed_rust_unit_names_a_feature_of_the_crate_that_includes_it() {
    let (mut files, kinds) = printed_resources();
    // The kinds whose Rust a consumer includes, each printed at least once, so
    // a route that stopped printing one cannot pass the rule by printing
    // nothing.
    for kind in [
        "algorithm",
        "codec",
        "condition",
        "enum",
        "event-schema",
        "filter",
        "interpolation",
        "lookup",
        "observer",
        "procedure",
        "timer",
        "transform",
        "validator",
    ] {
        assert!(
            kinds.iter().any(|printed| printed == kind),
            "no document of tests/forge/resources printed a Rust unit of the kind `{kind}`; \
             printed: {kinds:?}"
        );
    }
    let set = printed_set();
    assert!(
        set.iter()
            .any(|(_, text)| text.contains("::sce_forge_runtime::slots::Slots<")),
        "the bounded collection printed no slots of the runtime"
    );
    assert!(
        set.iter().any(|(name, _)| name.ends_with("_sm.rs")),
        "the statechart printed no machine"
    );
    files.extend(set.into_iter().map(|(name, text)| Printed {
        name,
        text,
        declared: BTreeSet::new(),
    }));
    // A codec declares what exists only with an allocator through the
    // runtime, which is what this rule asks of it.
    assert!(
        files
            .iter()
            .any(|printed| printed.text.contains("sce_forge_runtime::with_alloc! {")),
        "no codec declared its heap-backed facade through the runtime's `with_alloc!`"
    );

    // A document of the directory declares a feature of its own, so the rule
    // reads a feature its document names as the author's, not as a violation.
    assert!(
        files.iter().any(|printed| cfg_predicates(&printed.text)
            .iter()
            .flat_map(|predicate| features_named(predicate))
            .any(|feature| printed.declared.contains(&feature))),
        "no document of tests/forge/resources printed a feature it declares itself"
    );

    let mut violations = Vec::new();
    for printed in &files {
        for predicate in cfg_predicates(&printed.text) {
            if !predicate.contains("feature") {
                continue;
            }
            let named = features_named(&predicate);
            if named.is_empty() || named.iter().any(|f| !printed.declared.contains(f)) {
                violations.push(format!("  {}: cfg({predicate})", printed.name));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "a printed Rust unit names a feature of the crate that includes it; what \
         exists only with a runtime's feature is declared through the runtime \
         (`with_alloc!`, `slots::Slots`), which reads its own feature where it is \
         built (docs/adr/0053, amendment of 2026-12-07):\n{}",
        violations.join("\n")
    );
}

#[test]
fn a_document_declares_the_features_its_attributes_name() {
    let text = "<sce:known id=\"0x02\" feature=\"gated-known\" keep=\"shm\"/>\n\
                <sce:arm tag=\"1\"\n     feature=\"extra\"/>\n\
                <sce:x sce:features=\"not-this\" my-feature=\"nor-this\"/>\n";
    assert_eq!(
        declared_features(text),
        BTreeSet::from(["extra".to_string(), "gated-known".to_string()])
    );
}

#[test]
fn a_predicate_names_each_feature_it_tests() {
    assert_eq!(
        features_named("all(not(feature = \"a\"), feature=\"b\", test)"),
        vec!["a".to_string(), "b".to_string()]
    );
    assert!(features_named("target_has_atomic = \"64\"").is_empty());
}

#[test]
fn a_cfg_predicate_is_read_to_the_parenthesis_that_closes_it() {
    let source = "#[cfg(all(test, not(feature = \"x\")))]\nfn a() {}\n\
                  #[cfg_attr(feature = \"y\", inline)]\nfn b() {}\n\
                  const C: bool = cfg!(target_has_atomic = \"64\");\n\
                  fn my_cfg(x: u8) {}\n";
    assert_eq!(
        cfg_predicates(source),
        vec![
            "all(test, not(feature = \"x\"))".to_string(),
            "feature = \"y\", inline".to_string(),
            "target_has_atomic = \"64\"".to_string(),
        ]
    );
}
