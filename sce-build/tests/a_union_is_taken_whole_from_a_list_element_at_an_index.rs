// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A union variable takes a list's element at an index whole on every lane
//! (docs/adr/0099, section 5.3; docs/adr/0092, section 6.1 item 5), held to
//! the `shapes.picked` transition of
//! `sce-build/tests/fixtures/static_datamodel/static_union.scxml`:
//!
//! * The element is read by the lane's checked read of an index (SCE_FORGE.md
//!   §3.4.1), which fails `out-of-range` for an index outside the list and
//!   answers no union in its place: a thrown failure (Rust, Swift, Kotlin,
//!   Python) or a recorded one beside the language's own default of the type
//!   (C++, Go), or beside the list's first element read in place (C11;
//!   docs/adr/0099, section 2.2; docs/adr/0175, D11).
//! * The copy is written only after the read completed, and a failed read
//!   raises `error.execution` and ends the block (§scxml-4.9).
//! * A union that may be absent takes the same element as its present value.
//!
//! What the generated machines do at run time is held by the scenario
//! `static_union.json`, replayed on every lane.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::{compile_scxml_lang_typed, find_template_dir_for};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel/static_union.scxml")
}

/// Every file `language` generates for the fixture, one after the other.
fn machine(language: Language) -> String {
    compile_scxml_lang_typed(
        fixture().to_str().expect("a utf-8 path"),
        &find_template_dir_for(language),
        language,
    )
    .unwrap_or_else(|e| panic!("{language:?} takes a union whole from a list's element: {e:?}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n")
}

/// `code` holds each of `lines`.
fn holds(code: &str, lines: &[&str]) {
    for line in lines {
        assert!(code.contains(line), "expected `{line}` in:\n{code}");
    }
}

/// What every lane raises in place of the failed copy.
const RAISED: &[&str] = &[
    "<assign location='picked'>: an integer operation overflowed or failed",
    "<assign location='picked_maybe'>: an integer operation overflowed or failed",
];

/// Pinned by `RustTarget::element_at` (`sce-build/src/forge/static_lowering.rs`):
/// the element owns its parts, so it is read by reference and cloned out of the
/// list, and the runtime's `?` leaves the statement before the write.
#[test]
fn rust_reads_the_element_by_reference_and_clones_it_out() {
    holds(
        &machine(Language::Rust),
        &[
            "self.v_picked = sce_forge_runtime::algorithm::at_ref(&ev.many, ev.at)?.clone();",
            "self.v_picked_maybe = Some(sce_forge_runtime::algorithm::at_ref(&ev.many, ev.at)?.clone());",
        ],
    );
}

/// Pinned by `SwiftTarget::receiving_write_of`: the local names the variable's
/// type, and the write is in the `do` after the throwing read.
#[test]
fn swift_holds_the_read_in_a_local_of_the_variables_type() {
    let code = machine(Language::Swift);
    holds(
        &code,
        &[
            "let sceValue: StaticUnionUnionShapeUnion = (try Checked.at(self.pendingShapesPickedPayload.many, \
             self.pendingShapesPickedPayload.at)); self.vPicked = sceValue }",
            "let sceValue: StaticUnionUnionShapeUnion? = (try Checked.at(self.pendingShapesPickedPayload.many, \
             self.pendingShapesPickedPayload.at)); self.vPickedMaybe = sceValue }",
        ],
    );
    holds(&code, RAISED);
}

/// Pinned by `KotlinTarget::record_at`: the runtime's checked read throws
/// before the assignment.
#[test]
fn kotlin_reads_the_element_through_the_checked_read() {
    let code = machine(Language::Kotlin);
    holds(
        &code,
        &[
            "vPicked = com.sce.forge.runtime.SceChecked.at(pendingShapesPickedPayload!!.many, \
             (pendingShapesPickedPayload!!.at).toLong()); false }",
            "vPickedMaybe = com.sce.forge.runtime.SceChecked.at(pendingShapesPickedPayload!!.many, \
             (pendingShapesPickedPayload!!.at).toLong()); false }",
        ],
    );
    holds(&code, RAISED);
}

/// Pinned by `PythonTarget::record_at` and the Python copy of a union.
#[test]
fn python_copies_the_element_the_checked_read_answers() {
    holds(
        &machine(Language::Python),
        &[
            "self.v_picked = sce_algorithm.whole_copy(sce_algorithm.at(self._pending_shapes_picked_payload.many, \
             self._pending_shapes_picked_payload.at))",
            "self.v_picked_maybe = sce_algorithm.whole_copy(sce_algorithm.at(\
             self._pending_shapes_picked_payload.many, self._pending_shapes_picked_payload.at))",
        ],
    );
}

/// Pinned by `GoTarget::record_at` and `GoTarget::receiving_write`: the value
/// is computed into a local and written only when no failure was recorded.
#[test]
fn go_writes_the_element_only_when_no_failure_was_recorded() {
    let code = machine(Language::Go);
    holds(
        &code,
        &[
            "sceValue := scealgorithm.At(&sceFailure, p.pendingShapesPickedPayload.many[:], \
             int64(p.pendingShapesPickedPayload.at)); if sceFailure.Failed() {",
            "sceValue := optional.Some(scealgorithm.At(&sceFailure, p.pendingShapesPickedPayload.many[:], \
             int64(p.pendingShapesPickedPayload.at))); if sceFailure.Failed() {",
            "return true }; p.vPicked = sceValue; return false }()",
        ],
    );
    holds(&code, RAISED);
}

/// Pinned by `CppTarget::record_at` and `CppTarget::receiving_write`.
#[test]
fn cpp_writes_the_element_only_when_no_failure_was_recorded() {
    let code = machine(Language::Cpp);
    holds(
        &code,
        &["auto sce_value = SCE::Forge::Checked::at(sce_failure_, pendingShapesPickedPayload_.many,"],
    );
    holds(&code, RAISED);
}

/// Pinned by `CTarget::record_at`, `CTarget::receiving_write_of` and
/// `CTarget::put`: the element is read in the list's own place, the first
/// element standing for a failed read, which is never written (docs/adr/0099,
/// section 2.2); it is taken into the member of the scratch's `made` union of
/// the variable's type, and the variable takes it from there, so no value of
/// the type stands in a local (docs/adr/0175, D11).
#[test]
fn c11_writes_the_element_only_when_no_failure_was_recorded() {
    let code = machine(Language::C11);
    let element = "((*sm->event_data.as.shapes_picked).many).data[\
                   sce_forge_checked_held_index_from_i(&sce_failure_, \
                   (int64_t)((*sm->event_data.as.shapes_picked).at), \
                   ((*sm->event_data.as.shapes_picked).many).len, \
                   sizeof(((*sm->event_data.as.shapes_picked).many).data) / \
                   sizeof(((*sm->event_data.as.shapes_picked).many).data[0])) ? \
                   ((*sm->event_data.as.shapes_picked).at) : 0]";
    let union = "sm->scratch.made.of_static_union_union_union_shape";
    let optional = "sm->scratch.made.of_sce_optional_record_static_union_union_union_shape";
    holds(
        &code,
        &[
            element,
            &format!("{union} = "),
            &format!("memset(&({optional}), 0, sizeof({optional})); ({optional}).value = "),
            &format!("({optional}).present = true;"),
            &format!("sm->policy.v_picked = {union};"),
            &format!("sm->policy.v_picked_maybe = {optional};"),
            "        static_union_union_union_shape_t of_static_union_union_union_shape;",
            "        sce_optional_record_static_union_union_union_shape_t \
             of_sce_optional_record_static_union_union_union_shape;",
            "    } made;",
        ],
    );
    assert!(
        !code.contains("static_union_union_union_shape_t sce_value =")
            && !code.contains("sce_optional_record_static_union_union_union_shape_t sce_value ="),
        "no value of the variable's type stands in a local:\n{code}"
    );
    holds(&code, RAISED);
}

// ── A list itself reached through an index (docs/adr/0099, "Still open
//    (2026-11-16)" item 3): the `shapes.grouped` and `shapes.rowed` transitions,
//    the list a group at an index holds and a row at an index of a list of rows.
//    Each index is read by the lane's checked read in turn, the outer read nested
//    in the inner one as written, so an index outside either list fails the copy.

/// Pinned by `RustTarget::element_within`: the outer element is a reference, a
/// list of lists read through its slice and a field's list through a borrow.
#[test]
fn rust_reads_each_index_in_turn_through_the_outer_reference() {
    holds(
        &machine(Language::Rust),
        &[
            "self.v_picked = sce_forge_runtime::algorithm::at_ref(&sce_forge_runtime::algorithm::at_ref(\
             &ev.groups, ev.at)?.shapes, ev.inner)?.clone();",
            "self.v_picked = sce_forge_runtime::algorithm::at_ref(sce_forge_runtime::algorithm::at_ref(\
             &ev.rows, ev.at)?.as_slice(), ev.inner)?.clone();",
        ],
    );
}

/// A union taken whole from an element of a list that may be absent, where a test
/// proves the list present: the runtime's proven read answers a reference to the
/// list, which is read by its slice, asked for by name, as every index of an
/// expression reads one (`rust_list_slice`, `sce-build/src/forge/expr.rs`).
///
/// Turns red where `RustTarget::element_at` hands the reference to the read as it
/// is, whose type Rust 1.88 reads from the slice expected of it (E0308).
#[test]
fn rust_reads_an_element_of_a_present_list_through_its_slice() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel");
    let dir = tempfile::tempdir().expect("tempdir");
    for sibling in [
        "enum_shape_kind.scxml",
        "shape_radius.scxml",
        "shape_rect.scxml",
        "shape_label.scxml",
        "shape_path.scxml",
        "union_shape.scxml",
    ] {
        std::fs::copy(fixtures.join(sibling), dir.path().join(sibling)).expect("copy a sibling");
    }
    let schema = std::fs::read_to_string(fixtures.join("event_shapes_picked.scxml"))
        .expect("read the schema of the shapes to pick from");
    let list = "list&lt;union:Shape&gt;[3]";
    assert!(
        schema.contains(list),
        "the schema holds the list:\n{schema}"
    );
    std::fs::write(
        dir.path().join("event_shapes_picked.scxml"),
        schema.replace(list, &format!("optional&lt;{list}&gt;")),
    )
    .expect("write the schema whose list may be absent");
    let path = dir.path().join("present_shapes.scxml");
    std::fs::write(
        &path,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="present_shapes">
  <sce:import kind="enum" src="enum_shape_kind.scxml" as="Kind"/>
  <sce:import kind="event-schema" src="shape_radius.scxml" as="Radius"/>
  <sce:import kind="event-schema" src="shape_rect.scxml" as="Rect"/>
  <sce:import kind="event-schema" src="shape_label.scxml" as="Label"/>
  <sce:import kind="event-schema" src="shape_path.scxml" as="Path"/>
  <sce:import kind="union" src="union_shape.scxml" as="Shape"/>
  <sce:import kind="event-schema" src="event_shapes_picked.scxml" as="Picked"/>
  <datamodel>
    <data id="picked_maybe" sce:type="optional&lt;union:Shape&gt;" expr="null" sce:direction="out"/>
  </datamodel>
  <state id="idle">
    <transition event="shapes.picked" type="internal">
      <if cond="_event.data.many !== null">
        <assign location="picked_maybe" expr="_event.data.many.value[_event.data.at]"/>
      </if>
    </transition>
  </state>
</scxml>
"#,
    )
    .expect("write the machine");
    let code = compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &find_template_dir_for(Language::Rust),
        Language::Rust,
    )
    .unwrap_or_else(|e| panic!("Rust takes a union out of a present list: {e:?}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n");
    holds(
        &code,
        &[
            "self.v_picked_maybe = Some(sce_forge_runtime::algorithm::at_ref(\
             sce_forge_runtime::optional::proven_ref(&ev.many).as_slice(), ev.at)?.clone());",
        ],
    );
}

/// docs/adr/0099, section 5.3: a union variable takes the element of a list, and
/// nothing read past one: a union a field of an element holds is read through the
/// index, which can fail where the copy has no element to answer for, so the
/// document is refused where it is read, for every lane. The item of a
/// `<foreach>` is taken instead. Turns red where `union_assign`
/// (`sce-build/src/forge/static_datamodel.rs`) does not ask
/// `taken_past_an_element`.
#[test]
fn a_union_past_an_element_is_refused_where_the_document_is_read() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel");
    let dir = tempfile::tempdir().expect("tempdir");
    for sibling in [
        "enum_shape_kind.scxml",
        "shape_radius.scxml",
        "shape_rect.scxml",
        "shape_label.scxml",
        "shape_path.scxml",
        "union_shape.scxml",
    ] {
        std::fs::copy(fixtures.join(sibling), dir.path().join(sibling)).expect("copy a sibling");
    }
    for (name, event, imported, field) in [
        (
            "holder",
            "shape.held",
            r#"<sce:import kind="union" src="union_shape.scxml" as="Shape"/>"#,
            r#"<data id="shape" sce:type="union:Shape" sce:direction="in"/>"#,
        ),
        (
            "holders",
            "shapes.held",
            r#"<sce:import kind="event-schema" src="holder.scxml" as="Holder"/>"#,
            r#"<data id="held" sce:type="list&lt;record:Holder&gt;[2]" sce:direction="in"/>"#,
        ),
    ] {
        std::fs::write(
            dir.path().join(format!("{name}.scxml")),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="{event}">
  {imported}
  <datamodel>
    {field}
  </datamodel>
</scxml>
"#
            ),
        )
        .expect("write a schema");
    }
    let judged = |taken: &str| {
        let path = dir.path().join("held_shapes.scxml");
        std::fs::write(
            &path,
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="held_shapes">
  <sce:import kind="enum" src="enum_shape_kind.scxml" as="Kind"/>
  <sce:import kind="event-schema" src="shape_radius.scxml" as="Radius"/>
  <sce:import kind="event-schema" src="shape_rect.scxml" as="Rect"/>
  <sce:import kind="event-schema" src="shape_label.scxml" as="Label"/>
  <sce:import kind="event-schema" src="shape_path.scxml" as="Path"/>
  <sce:import kind="union" src="union_shape.scxml" as="Shape"/>
  <sce:import kind="event-schema" src="holder.scxml" as="Holder"/>
  <sce:import kind="event-schema" src="holders.scxml" as="Holders"/>
  <datamodel>
    <data id="picked" sce:type="optional&lt;union:Shape&gt;" expr="null"/>
  </datamodel>
  <state id="idle">
    <transition event="shapes.held" type="internal">
      {taken}
    </transition>
  </state>
</scxml>
"#
            ),
        )
        .expect("write the machine");
        sce_build::parser::SCXMLParser::new().parse_file(path.to_str().expect("a utf-8 path"))
    };
    let refusal = judged(r#"<assign location="picked" expr="_event.data.held[0].shape"/>"#)
        .expect_err("a union past an element is taken by no lane")
        .to_string();
    for named in [
        r#"<assign location="picked" expr="_event.data.held[0].shape">"#,
        "`_event.data.held[0].shape` is read through an index or at a key",
    ] {
        assert!(refusal.contains(named), "expected {named}: {refusal}");
    }
    judged(
        r#"<foreach array="_event.data.held" item="one"><assign location="picked" expr="one.shape"/></foreach>"#,
    )
    .unwrap_or_else(|refusal| panic!("the item's union is taken whole: {refusal}"));
}

/// Pinned by `StaticTarget::element_within`'s nesting and `SwiftTarget::record_at`.
#[test]
fn swift_reads_each_index_in_turn_each_read_marked() {
    holds(
        &machine(Language::Swift),
        &[
            "(try Checked.at((try Checked.at(self.pendingShapesGroupedPayload.groups, \
             self.pendingShapesGroupedPayload.at)).shapes, self.pendingShapesGroupedPayload.inner))",
            "(try Checked.at((try Checked.at(self.pendingShapesRowedPayload.rows, \
             self.pendingShapesRowedPayload.at)), self.pendingShapesRowedPayload.inner))",
        ],
    );
}

/// Pinned by `StaticTarget::element_within`'s nesting and `KotlinTarget::record_at`.
#[test]
fn kotlin_reads_each_index_in_turn_through_the_checked_read() {
    holds(
        &machine(Language::Kotlin),
        &[
            "com.sce.forge.runtime.SceChecked.at(com.sce.forge.runtime.SceChecked.at(\
             pendingShapesGroupedPayload!!.groups, (pendingShapesGroupedPayload!!.at).toLong()).shapes, \
             (pendingShapesGroupedPayload!!.inner).toLong())",
            "com.sce.forge.runtime.SceChecked.at(com.sce.forge.runtime.SceChecked.at(\
             pendingShapesRowedPayload!!.rows, (pendingShapesRowedPayload!!.at).toLong()), \
             (pendingShapesRowedPayload!!.inner).toLong())",
        ],
    );
}

/// Pinned by `StaticTarget::element_within`'s nesting and `PythonTarget::record_at`.
#[test]
fn python_reads_each_index_in_turn_through_the_checked_read() {
    holds(
        &machine(Language::Python),
        &[
            "sce_algorithm.at(sce_algorithm.at(self._pending_shapes_grouped_payload.groups, \
             self._pending_shapes_grouped_payload.at).shapes, self._pending_shapes_grouped_payload.inner)",
            "sce_algorithm.at(sce_algorithm.at(self._pending_shapes_rowed_payload.rows, \
             self._pending_shapes_rowed_payload.at), self._pending_shapes_rowed_payload.inner)",
        ],
    );
}

/// Pinned by `StaticTarget::element_within`'s nesting and `GoTarget::record_at`: a
/// Go list is a slice, which a slice expression takes whether or not it is
/// addressable, so the inner list is sliced out of the outer read as it stands.
#[test]
fn go_reads_each_index_in_turn_into_the_statements_failure() {
    holds(
        &machine(Language::Go),
        &[
            "scealgorithm.At(&sceFailure, scealgorithm.At(&sceFailure, p.pendingShapesGroupedPayload.groups[:], \
             int64(p.pendingShapesGroupedPayload.at)).shapes[:], int64(p.pendingShapesGroupedPayload.inner))",
            "scealgorithm.At(&sceFailure, scealgorithm.At(&sceFailure, p.pendingShapesRowedPayload.rows[:], \
             int64(p.pendingShapesRowedPayload.at))[:], int64(p.pendingShapesRowedPayload.inner))",
        ],
    );
}

/// Pinned by `StaticTarget::element_within`'s nesting and `CppTarget::record_at`.
#[test]
fn cpp_reads_each_index_in_turn_into_the_statements_failure() {
    holds(
        &machine(Language::Cpp),
        &[
            "SCE::Forge::Checked::at(sce_failure_, SCE::Forge::Checked::at(sce_failure_, \
             pendingShapesGroupedPayload_.groups, ",
            "SCE::Forge::Checked::at(sce_failure_, SCE::Forge::Checked::at(sce_failure_, \
             pendingShapesRowedPayload_.rows, ",
            ").shapes, ",
        ],
    );
}

/// Pinned by `StaticTarget::element_within`'s nesting and `CTarget::record_at`: the
/// inner read's range is the length of the list the outer read answers, the
/// list the outer list's first element holds where the outer index failed, so
/// the inner index is read within the list it indexes either way.
#[test]
fn c11_reads_each_index_in_turn_into_the_statements_failure() {
    holds(
        &machine(Language::C11),
        &[
            "data[sce_forge_checked_held_index_from_i(&sce_failure_, \
             (int64_t)((*sm->event_data.as.shapes_grouped).inner), ",
            "((*sm->event_data.as.shapes_grouped).groups).data[\
             sce_forge_checked_held_index_from_i(&sce_failure_, \
             (int64_t)((*sm->event_data.as.shapes_grouped).at), \
             ((*sm->event_data.as.shapes_grouped).groups).len, \
             sizeof(((*sm->event_data.as.shapes_grouped).groups).data) / \
             sizeof(((*sm->event_data.as.shapes_grouped).groups).data[0])) ? \
             ((*sm->event_data.as.shapes_grouped).at) : 0]",
            "data[sce_forge_checked_held_index_from_i(&sce_failure_, \
             (int64_t)((*sm->event_data.as.shapes_rowed).inner), ",
            "((*sm->event_data.as.shapes_rowed).rows).data[\
             sce_forge_checked_held_index_from_i(&sce_failure_, \
             (int64_t)((*sm->event_data.as.shapes_rowed).at), \
             ((*sm->event_data.as.shapes_rowed).rows).len, \
             sizeof(((*sm->event_data.as.shapes_rowed).rows).data) / \
             sizeof(((*sm->event_data.as.shapes_rowed).rows).data[0])) ? \
             ((*sm->event_data.as.shapes_rowed).at) : 0]",
        ],
    );
}
