// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A record's field takes a composed value whole (docs/adr/0223): from a place
//! that holds one, a list, a map or a set variable among them (D1), and from a
//! call of an imported algorithm that returns one (D1 and D2), where the value's
//! type fits the field's (docs/adr/0086, section 5.1). And an algorithm's
//! parameter holds a list of texts (D6), which a statechart lends by the name of
//! a list variable of the same element.
//!
//! Held to `sce-build/tests/fixtures/static_datamodel/static_whole_field.scxml`
//! (a call's list and a list variable into a field, on every lane) and
//! `static_code_bits.scxml` (a list of texts and a map lent to an algorithm,
//! its list and the map taken whole into fields, on the lanes that hold a list
//! of texts and a map), whose scenarios replay them on each lane; and to
//! `tests/forge/resources/algorithm_code_bits.scxml`, the conformance fixture
//! of a list of texts handed to an algorithm's parameter. This file holds what
//! the judge and the lowerings answer for them, and the refusals of a value
//! whose type does not fit.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::{
    compile_scxml_lang_typed, compile_scxml_with_imports, find_template_dir_for,
    ForgeCompileOptions,
};

/// The fixture directory, where the schemas and algorithms lie beside the machines.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel")
}

/// Every file `language` generates of the statechart at `path`, one after the
/// other, or the generator's refusal of it.
fn generated(language: Language, path: &Path) -> Result<String, String> {
    compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &find_template_dir_for(language),
        language,
    )
    .map(|output| {
        output
            .files
            .into_iter()
            .map(|(_, code)| code)
            .collect::<Vec<_>>()
            .join("\n")
    })
    .map_err(|e| format!("{e:?}"))
}

/// Every file `language` generates of the statechart at `path` and the forge
/// documents of the fixture directory it imports, `imported`, as one build set,
/// or the generator's refusal of it: the Go lane is given the module path the
/// imports are written under, which a set that imports a document needs there.
fn generated_set(language: Language, path: &Path, imported: &[&str]) -> Result<String, String> {
    let mut options = ForgeCompileOptions::default();
    if language == Language::Go {
        options.go_module_prefix = Some("example.com/generated".to_string());
    }
    let imported: Vec<PathBuf> = imported.iter().map(|name| fixtures().join(name)).collect();
    let imported: Vec<&Path> = imported.iter().map(PathBuf::as_path).collect();
    compile_scxml_with_imports(
        &[path],
        &imported,
        &find_template_dir_for(language),
        language,
        &options,
        None,
    )
    .map(|outputs| {
        outputs
            .into_iter()
            .flat_map(|(_, output)| output.files)
            .map(|(_, code)| code)
            .collect::<Vec<_>>()
            .join("\n")
    })
    .map_err(|e| format!("{e:?}"))
}

/// The forge documents `static_whole_field.scxml` imports.
const WHOLE_FIELD_IMPORTS: [&str; 3] = [
    "schema_grant.scxml",
    "schema_grant_set.scxml",
    "algorithm_slot_bits.scxml",
];

/// The forge documents `static_code_bits.scxml` imports.
const CODE_BITS_IMPORTS: [&str; 5] = [
    "schema_release.scxml",
    "schema_release_slot.scxml",
    "schema_release_code.scxml",
    "schema_release_index.scxml",
    "algorithm_code_bits.scxml",
];

/// A statechart named `machine` written beside a copy of each fixture of
/// `beside`, so its imports resolve, with `replaced` files written in place of
/// the fixtures of their name.
fn written(
    machine: &str,
    beside: &[&str],
    replaced: &[(&str, &str)],
) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in beside {
        std::fs::copy(fixtures().join(name), dir.path().join(name)).expect("copy a fixture");
    }
    for (name, text) in replaced {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    let path = dir.path().join("whole_misfit.scxml");
    std::fs::write(&path, machine).expect("write the statechart");
    (dir, path)
}

/// A statechart that keeps a grant (`schema_grant.scxml`, whose `bits` is a
/// `list<uint32>[2]`) and a list variable `kept` of the type `kept`, and whose
/// one transition writes `expr` into `grant.bits`. It imports `SlotBits` only
/// where `expr` calls it, since an imported algorithm nothing calls is refused.
fn grant_machine(kept: &str, expr: &str) -> String {
    let call = if expr.contains("SlotBits") {
        r#"
  <sce:import kind="algorithm" src="algorithm_slot_bits.scxml" as="SlotBits"/>"#
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="whole_misfit">
  <sce:import kind="event-schema" src="schema_grant.scxml" as="Grant"/>{call}
  <datamodel>
    <data id="grant" sce:type="record:Grant">
      <sce:set name="id" expr="0"/>
    </data>
    <data id="kept" sce:type="{kept}"/>
  </datamodel>
  <state id="open">
    <transition event="go" type="internal">
      <assign location="grant.bits" expr="{expr}"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// The same grant, its `bits` a list of `bound` elements.
fn grant_schema(bound: u32) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_grant" sce:event-name="grant.kept">
  <datamodel>
    <data id="id" sce:type="uint32" sce:direction="in"/>
    <data id="bits" sce:type="list&lt;uint32&gt;[{bound}]" sce:direction="in"/>
  </datamodel>
</scxml>
"#
    )
}

/// Pinned by `StaticDatamodel::composed_field_from_call` and `whole_variable`
/// (`sce-build/src/forge/static_datamodel.rs`) and by the lowering's
/// `whole_into_field` (`static_lowering.rs`): a call's list and a list variable
/// are taken whole into a record's field on every lane. Turns red where the judge
/// refuses either as no place that holds one ("nothing in an expression makes a
/// composed value"), or where a lane's lowering refuses the write.
#[test]
fn every_lane_takes_a_calls_list_and_a_list_variable_whole_into_a_records_field() {
    let path = fixtures().join("static_whole_field.scxml");
    for &language in Language::ALL {
        let code = generated_set(language, &path, &WHOLE_FIELD_IMPORTS).unwrap_or_else(|e| {
            panic!("{language:?} takes a list whole into a record's field: {e}")
        });
        assert!(
            !code.is_empty(),
            "{language:?} wrote nothing of static_whole_field"
        );
    }
}

/// The Interpreter lowers the same machine, the call made where the field is
/// written (docs/adr/0223, D2).
#[test]
fn the_interpreter_takes_a_calls_list_whole_into_a_records_field() {
    let path = fixtures().join("static_whole_field.scxml");
    sce_build::forge::static_js::lower_file_set(path.to_str().expect("a utf-8 path"), Vec::new())
        .unwrap_or_else(|e| panic!("the Interpreter lowers static_whole_field: {e:?}"));
}

/// Pinned by `StaticSlot::TextList` (`sce-build/src/forge/type_ctx.rs`) and the
/// Rust and C11 adapters' arms of it (`static_lowering.rs`): a list of texts the
/// machine keeps is lent to an algorithm's parameter, and a map variable is taken
/// whole into a record's field, on the lanes that hold both. Turns red where the
/// import refuses the parameter ("a statechart does not hand an algorithm the
/// list"), where the judge refuses the map ("taken whole only by an <assign> to a
/// map variable"), or where an adapter has no arm for the list.
#[test]
fn rust_c11_and_the_interpreter_lend_a_list_of_texts_and_take_a_map_into_a_field() {
    let path = fixtures().join("static_code_bits.scxml");
    for language in [Language::Rust, Language::C11] {
        generated(language, &path).unwrap_or_else(|e| {
            panic!("{language:?} lends a list of texts and takes a map into a field: {e}")
        });
    }
    sce_build::forge::static_js::lower_file_set(path.to_str().expect("a utf-8 path"), Vec::new())
        .unwrap_or_else(|e| panic!("the Interpreter lowers static_code_bits: {e:?}"));
}

/// ... and a lane that holds no list of texts in a statechart's variable refuses
/// the machine by name, as it refuses every such variable, and never in part: by
/// the variable, or by the call that is handed it and the map, where the lane
/// lowers no such call.
///
/// The machine is judged alone, as the Rust and C11 lanes are above: generated
/// as a set, it is refused first by the unit of `schema_release.scxml`, whose
/// record holds a map, which no unit of an event schema declares yet
/// (docs/adr/0108, D13). Go reads an import only under the module path a set
/// gives it, so Go is judged as the set, and refused there.
#[test]
fn a_lane_that_holds_no_list_of_texts_refuses_the_machine_by_name() {
    let path = fixtures().join("static_code_bits.scxml");
    for language in [
        Language::Cpp,
        Language::Kotlin,
        Language::Python,
        Language::Swift,
    ] {
        let refusal = generated(language, &path)
            .expect_err("a lane that holds no list of texts refuses the machine");
        assert!(
            refusal.contains("codes") || refusal.contains("slots") || refusal.contains("CodeBits"),
            "{language:?}: {refusal}"
        );
    }
    let refusal = generated_set(Language::Go, &path, &CODE_BITS_IMPORTS)
        .expect_err("Go refuses the set that holds the machine");
    assert!(
        refusal.contains("codes")
            || refusal.contains("slots")
            || refusal.contains("CodeBits")
            || refusal.contains("the field `seen`"),
        "Go: {refusal}"
    );
}

/// Pinned by the `fits` of `composed_field_from_call`: a call whose list holds
/// more than the field does not fit it, and is refused by name, naming the field
/// and the callee. Turns red where a call is taken into a field of any bound.
#[test]
fn a_call_whose_list_does_not_fit_the_field_is_refused_by_name() {
    let schema = grant_schema(1);
    let (_dir, path) = written(
        &grant_machine("list&lt;uint32&gt;[1]", "SlotBits(1, 2)"),
        &["algorithm_slot_bits.scxml"],
        &[("schema_grant.scxml", schema.as_str())],
    );
    let refusal =
        generated(Language::Rust, &path).expect_err("a list of two does not fit a field of one");
    assert!(
        refusal.contains("takes what `SlotBits` returns whole only where its type fits"),
        "{refusal}"
    );
}

/// docs/adr/0086, section 7.3: a list an element of a list holds is read through
/// an index, which can fail, so a field takes none whole and the document is
/// refused where it is read, for every lane. Turns red where
/// `composed_field_copy` (`sce-build/src/forge/static_datamodel.rs`) does not
/// ask `taken_through_an_index`.
#[test]
fn a_list_an_element_holds_is_not_taken_into_a_field_through_an_index() {
    let (_dir, path) = written(
        &grant_machine("list&lt;record:Grant&gt;[2]", "kept[0].bits"),
        &["schema_grant.scxml"],
        &[],
    );
    let refusal = generated(Language::Rust, &path).expect_err("the read of an element can fail");
    assert!(
        refusal.contains("StaticDatamodelRule")
            && refusal.contains("`kept[0].bits` is read through an index or at a key"),
        "{refusal}"
    );
}

/// ... and a list variable of a larger bound does not fit it either, refused as
/// a list variable's copy is. Turns red where `whole_variable` takes a variable
/// without judging its type against the field's.
#[test]
fn a_list_variable_that_does_not_fit_the_field_is_refused_by_name() {
    let (_dir, path) = written(
        &grant_machine("list&lt;uint32&gt;[4]", "kept"),
        &["schema_grant.scxml", "algorithm_slot_bits.scxml"],
        &[],
    );
    let refusal =
        generated(Language::Rust, &path).expect_err("a list of four does not fit a field of two");
    assert!(refusal.contains("kept"), "{refusal}");
}

/// ... while one of a smaller bound fits it (docs/adr/0086, section 5.1), as a
/// list variable takes one. Turns red where the judge asks for equal bounds.
#[test]
fn a_list_variable_of_a_smaller_bound_fits_the_field() {
    let (_dir, path) = written(
        &grant_machine("list&lt;uint32&gt;[1]", "kept"),
        &["schema_grant.scxml", "algorithm_slot_bits.scxml"],
        &[],
    );
    generated(Language::Rust, &path)
        .unwrap_or_else(|e| panic!("a list of one fits a field of two: {e}"));
}

/// Pinned by `StaticScope::text_list_argument` (`type_ctx.rs`): a list of
/// texts is lent where it stands, so its element is the parameter's own, and a
/// list of `string[32]` lent to a parameter of `string[64]` is refused by
/// name. Turns red where the element is judged by `fits`, which would hand the
/// algorithm buffers of another bound.
#[test]
fn a_list_of_texts_of_another_element_is_refused_by_name() {
    let machine = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="whole_misfit">
  <sce:import kind="event-schema" src="schema_release.scxml" as="Release"/>
  <sce:import kind="algorithm" src="algorithm_code_bits.scxml" as="CodeBits"/>
  <datamodel>
    <data id="codes" sce:type="list&lt;string[32]&gt;[8]"/>
    <data id="slots" sce:type="map&lt;string[64], uint32&gt;[16]"/>
    <data id="entry" sce:type="record:Release">
      <sce:set name="id" expr="0"/>
    </data>
  </datamodel>
  <state id="open">
    <transition event="go" type="internal">
      <assign location="entry.required" expr="CodeBits(codes, slots)"/>
    </transition>
  </state>
</scxml>
"#;
    let (_dir, path) = written(
        machine,
        &["schema_release.scxml", "algorithm_code_bits.scxml"],
        &[],
    );
    let refusal = generated(Language::Rust, &path)
        .expect_err("a list of string[32] is no list of string[64]");
    assert!(
        refusal.contains("which a list of texts is lent to only by a list of the same element"),
        "{refusal}"
    );
}

/// Pinned by `WrittenType::parameter_view` (`value_type.rs`) and each lane's
/// spelling of the parameter (`generator.rs`): an algorithm's parameter of
/// `list<string[N]>[M]` is generated on every lane. Turns red where a lane
/// refuses the parameter ("no backend lowers its string there yet").
#[test]
fn every_lane_generates_an_algorithm_that_takes_a_list_of_texts() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/resources/algorithm_code_bits.scxml");
    for &language in Language::ALL {
        sce_build::compile_forge_file(
            &path,
            language,
            &[],
            &sce_build::ForgeCompileOptions::default(),
        )
        .unwrap_or_else(|e| {
            panic!(
                "{language:?} generates an algorithm that takes a list of texts: {}",
                e.error
            )
        });
    }
}

/// ... while a local or a return of the type is still no slot of an algorithm
/// (docs/adr/0223, D6): only a parameter holds it, as the caller's.
#[test]
fn a_local_list_of_texts_is_still_refused_by_name() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("algorithm_texts_local.scxml");
    std::fs::write(
        &path,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="texts_local" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint32"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="names" type="list&lt;string[8]&gt;[2]"/>
    <sce:return expr="n"/>
  </sce:body>
</scxml>
"#,
    )
    .expect("write the algorithm");
    let refusal = sce_build::compile_forge_file(
        &path,
        Language::Rust,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .err()
    .map(|e| e.error.to_string())
    .expect("a local list of texts is refused");
    assert!(
        refusal.contains("in an algorithm is a type of the language"),
        "{refusal}"
    );
}
