// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A document's generated code is a function of the document and of what its
// imports reach, and of nothing else. The route that brings it to the
// generator, `sce-codegen check|generate <doc>` alone or a document set that
// holds it beside other documents, does not change what it means: one route
// refusing it while the other accepts it, or the two printing it apart, would
// give one document two meanings.
//
// Nor is a document printed apart for being called by another document of its
// set: whether a Rust function is hinted `#[inline]` is read from its own
// document and imports (SCE_FORGE.md §4.12). Measured 2026-12-05 while the hint
// was written only on a leaf no document of its set imported: a build that
// generated one tree in several runs wrote a leaf one run reached by an import
// and another named on its own with different bytes, and refused the tree.
//
// Measured 2026-11-23 before the element of a collection was read at its
// import: an algorithm that walks a bounded collection typed each item from
// the element's schema only when a document set held the element document
// too. Generated alone, the item was a record whose members were registered
// nowhere, so a misspelled field passed every backend, and the Go it printed
// read the field of an element Go presents through a method as a struct
// field, which does not compile.

use std::path::{Path, PathBuf};

use sce_build::forge::codegen_matrix::{emitting, emitting_in_part};
use sce_build::forge::model::ForgeKind;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::{CompileError, ForgeCompileOptions};

const GO_PREFIX: &str = "example.com/generated";

fn resource(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/resources")
        .join(name)
}

fn options_for(lang: Language) -> ForgeCompileOptions {
    let mut options = ForgeCompileOptions::default();
    if matches!(lang, Language::Go) {
        options.go_module_prefix = Some(GO_PREFIX.to_string());
    }
    options
}

/// The document generated alone, as `sce-codegen generate <doc>` generates it.
fn alone(document: &Path, lang: Language) -> Result<GeneratedOutput, CompileError> {
    sce_build::compile_forge_file(document, lang, &[], &options_for(lang))
}

/// The document generated in the set `members`, the document among them, as
/// `sce-codegen orchestrate --forge ...` generates it.
fn in_set(
    document: &Path,
    members: &[PathBuf],
    lang: Language,
) -> Result<GeneratedOutput, CompileError> {
    let members: Vec<&Path> = members.iter().map(PathBuf::as_path).collect();
    let outputs = sce_build::compile_scxml_with_imports(
        &[],
        &members,
        &sce_build::find_template_dir_for(lang),
        lang,
        &options_for(lang),
        None,
    )?;
    let name = document
        .file_name()
        .and_then(|name| name.to_str())
        .expect("a document file name");
    Ok(outputs
        .into_iter()
        .find(|(basename, _)| basename == name)
        .unwrap_or_else(|| panic!("{name}: the set generated no output for it"))
        .1)
}

/// A document that walks a bounded collection, and the set an orchestrated
/// build generates it in.
struct Walker {
    document: &'static str,
    /// Its element, its collection and what else it imports; the set is these
    /// and the document itself, last.
    beside: &'static [&'static str],
    /// The backends the set generates on.
    langs: Vec<Language>,
}

fn walkers() -> Vec<Walker> {
    vec![
        Walker {
            document: "algorithm_bc_iter_minimal.scxml",
            beside: &["subscription_entry.scxml", "local_sub_table.scxml"],
            // A backend that writes an algorithm in part (Swift) lowers the
            // walk of a collection, so it is held to it too.
            langs: emitting_in_part(ForgeKind::Algorithm).collect(),
        },
        Walker {
            document: "algorithm_keyexpr_match_first.scxml",
            beside: &[
                "subscription_entry.scxml",
                "local_sub_table.scxml",
                "algorithm_keyexpr_intersect_exact.scxml",
            ],
            langs: emitting(ForgeKind::Algorithm).collect(),
        },
        Walker {
            document: "algorithm_keyexpr_field_match.scxml",
            beside: &[
                "keyexpr_entry.scxml",
                "local_keyexpr_table.scxml",
                "algorithm_bytes_equal.scxml",
            ],
            langs: emitting(ForgeKind::Algorithm).collect(),
        },
    ]
}

/// What a document set prints for each document that walks a collection, it
/// prints for the document alone, file for file, on every backend.
#[test]
fn a_document_that_walks_a_collection_prints_alike_alone_and_in_a_set() {
    for Walker {
        document,
        beside,
        langs,
    } in walkers()
    {
        let path = resource(document);
        let mut members: Vec<PathBuf> = beside.iter().copied().map(resource).collect();
        members.push(path.clone());
        assert!(!langs.is_empty(), "{document}: no backend to compare on");
        for lang in langs {
            let set = in_set(&path, &members, lang)
                .unwrap_or_else(|e| panic!("{document} ({lang:?}): the set refused it: {e}"));
            let single = alone(&path, lang)
                .unwrap_or_else(|e| panic!("{document} ({lang:?}): generated alone, refused: {e}"));
            assert_eq!(
                single.files, set.files,
                "{document} ({lang:?}): generated alone, it prints otherwise than in a set"
            );
        }
    }
}

/// A leaf, an algorithm that calls no function a document generates.
const LEAF: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="route_even" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="n % 2 === 0"/>
  </sce:body>
</scxml>
"#;

/// An algorithm that calls the leaf it imports, and is no leaf itself.
const CALLER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="route_pick" version="1.0">
  <sce:import kind="algorithm" src="route_even.scxml" as="even"/>
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:if cond="even(n)">
      <sce:return expr="1"/>
    </sce:if>
    <sce:return expr="0"/>
  </sce:body>
</scxml>
"#;

/// Every file `output` holds, joined.
fn text_of(output: &GeneratedOutput) -> String {
    output
        .files
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// A leaf another document of its set calls prints as it does alone, file for
/// file, on every backend that writes an algorithm: in Rust it keeps the
/// `#[inline]` a leaf carries (SCE_FORGE.md §4.12) in the set as well, and its
/// caller, no leaf, carries none in either.
#[test]
fn a_leaf_its_set_calls_prints_alike_alone_and_in_the_set() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let leaf = tmp.path().join("route_even.scxml");
    let caller = tmp.path().join("route_pick.scxml");
    std::fs::write(&leaf, LEAF).expect("write the leaf");
    std::fs::write(&caller, CALLER).expect("write its caller");
    let members = [leaf.clone(), caller];

    let langs: Vec<Language> = emitting(ForgeKind::Algorithm).collect();
    assert!(!langs.is_empty(), "no backend writes an algorithm");
    for lang in langs {
        let set = in_set(&leaf, &members, lang)
            .unwrap_or_else(|e| panic!("route_even ({lang:?}): the set refused it: {e}"));
        let single = alone(&leaf, lang)
            .unwrap_or_else(|e| panic!("route_even ({lang:?}): generated alone, refused: {e}"));
        assert_eq!(
            single.files, set.files,
            "route_even ({lang:?}): a leaf its set calls prints otherwise than alone"
        );
    }

    let rust_leaf = text_of(&in_set(&leaf, &members, Language::Rust).expect("the Rust leaf"));
    assert!(
        rust_leaf.contains("#[inline]\npub fn route_even("),
        "a leaf its set calls is hinted inline:\n{rust_leaf}"
    );
    let rust_caller =
        text_of(&in_set(&members[1], &members, Language::Rust).expect("the Rust caller"));
    assert!(
        rust_caller.contains("pub fn route_pick(")
            && !rust_caller.contains("#[inline]\npub fn route_pick("),
        "a caller of a generated function is not hinted inline:\n{rust_caller}"
    );
}

/// The Go a document alone prints reads the element's field as the element
/// presents it, through its method: the line that did not compile while the
/// element was read only by a document set.
#[test]
fn a_document_alone_reads_the_field_of_a_printed_go_element_by_its_method() {
    let path = resource("algorithm_bc_iter_minimal.scxml");
    let code = text_of(&alone(&path, Language::Go).expect("the Go of the document alone"));
    assert!(
        code.contains("entry.CallbackId()"),
        "the element's field is read through its method:\n{code}"
    );
}

/// The element a compile reads is an input of the compile, listed beside the
/// documents its imports reach, so a build that regenerates on a change of
/// any input regenerates on a change of the element.
#[test]
fn the_element_of_a_collection_is_an_input_of_the_document_that_walks_it() {
    let path = resource("algorithm_bc_iter_minimal.scxml");
    let single = alone(&path, Language::Rust).expect("the Rust of the document alone");
    let element = std::fs::canonicalize(resource("subscription_entry.scxml")).expect("resolves");
    let collection = std::fs::canonicalize(resource("local_sub_table.scxml")).expect("resolves");
    assert!(
        single.deps.contains(&element),
        "the element is an input: {:?}",
        single.deps
    );
    assert!(
        single.deps.contains(&collection),
        "the collection is an input: {:?}",
        single.deps
    );
}
