// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A parameter is data independent only where every operation on it moves it
//! (docs/adr/0166, D7, step 4 of its order of work): the condition of each
//! type parameter is computed once from the generic's tree, from its own
//! operations on a value of the parameter, the calls of an algorithm
//! parameter whose signature names it, the CBOR codecs imported at it, and,
//! through each import of another generic at it, that generic's operations on
//! the parameter the argument is given to. A literal written as a value of
//! the parameter is a constant of its type. A parameter only moved meets
//! Wolper's condition (`Moved`), one only moved and compared for equality its
//! extension (`MovedAndCompared`), and one any other operation reaches meets
//! neither, named by the first such operation.
//!
//! The generics are those of `common::generic_documents`, the documents the
//! check once is tested on (step 3), and an import's generic is written beside
//! its importer in a directory of its own.

use crate::common;

use std::collections::BTreeMap;
use std::path::Path;

use common::generic_documents::{
    algorithm, codec, importer_of, parse, write_record_and_codec, LABEL,
};
use sce_build::forge::data_independence::{conditions, Condition, Witness};
use tempfile::tempdir;

/// The condition of each type parameter of the generic `text`, whose imports
/// are read from `dir`.
fn conditions_of(text: &str, dir: &Path) -> BTreeMap<String, Condition> {
    conditions(&parse(text), text, LABEL, dir)
        .unwrap_or_else(|e| panic!("the condition is computed: {e:?}"))
}

/// The condition of the one type parameter `name` of the generic `text`,
/// which imports nothing.
fn condition_of(text: &str, name: &str) -> Condition {
    let dir = tempdir().expect("tempdir");
    conditions_of(text, dir.path())
        .remove(name)
        .unwrap_or_else(|| panic!("the parameter `{name}` has a condition"))
}

/// The operation a condition of neither names.
fn neither(condition: Condition) -> Witness {
    match condition {
        Condition::Neither(witness) => witness,
        other => panic!("neither condition, got {other:?}"),
    }
}

/// The 1-based line of `text` that first holds `needle`.
fn line_holding(text: &str, needle: &str) -> u32 {
    let index = text
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("a line holds {needle}"));
    u32::try_from(index + 1).expect("a line number fits")
}

// ── Moved ───────────────────────────────────────────────────────────────────

#[test]
fn a_parameter_only_moved_meets_wolpers_condition() {
    // id(x: $T) -> $T, the value returned as it came.
    let text = algorithm(
        r#"  <sce:type-param name="T" of="fixed"/>"#,
        r#"    <sce:param name="x" type="$T"/>
    <sce:return type="$T"/>"#,
        r#"    <sce:return expr="x"/>"#,
    );
    assert_eq!(condition_of(&text, "T"), Condition::Moved);
    // A written document declares no parameter, and has no condition.
    let dir = tempdir().expect("tempdir");
    let written = algorithm(
        "",
        r#"    <sce:param name="x" type="uint8"/>
    <sce:return type="uint8"/>"#,
        r#"    <sce:return expr="x"/>"#,
    );
    assert!(conditions_of(&written, dir.path()).is_empty());
}

// ── Moved and compared ──────────────────────────────────────────────────────

#[test]
fn a_parameter_compared_by_key_meets_the_extension_with_equality() {
    // `===` on two values of a key.
    let compared = algorithm(
        r#"  <sce:type-param name="K" of="key"/>"#,
        r#"    <sce:param name="a" type="$K"/>
    <sce:param name="b" type="$K"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="a === b"/>"#,
    );
    assert_eq!(condition_of(&compared, "K"), Condition::MovedAndCompared);
    // A map keyed by it tells its keys apart by equality.
    let keyed = algorithm(
        r#"  <sce:type-param name="K" of="key"/>"#,
        r#"    <sce:param name="m" type="map&lt;$K, uint8&gt;[64]"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="true"/>"#,
    );
    assert_eq!(condition_of(&keyed, "K"), Condition::MovedAndCompared);
}

// ── Neither ─────────────────────────────────────────────────────────────────

#[test]
fn a_parameter_an_algorithm_arguments_call_compares_meets_neither() {
    // first_of: whether a comes before b, by the algorithm parameter before.
    let text = algorithm(
        r#"  <sce:type-param name="T" of="key"/>
  <sce:algorithm-param name="before">
    <sce:signature>
      <sce:param name="x" type="$T"/>
      <sce:param name="y" type="$T"/>
      <sce:return type="bool"/>
    </sce:signature>
  </sce:algorithm-param>"#,
        r#"    <sce:param name="a" type="$T"/>
    <sce:param name="b" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="before(a, b)"/>"#,
    );
    let witness = neither(condition_of(&text, "T"));
    assert_eq!(
        witness.location.line,
        Some(line_holding(&text, "before(a, b)"))
    );
    assert_eq!(witness.location.file, "probe.scxml");
    assert!(
        witness.sentence.contains("`before`"),
        "{}",
        witness.sentence
    );
    assert!(witness.through.is_empty());
}

/// docs/adr/0207, D1 and D4: a map or a set whose type names an algorithm
/// parameter as its order calls it with two keys where an absent key is put,
/// so a type parameter its signature names is compared by more than equality.
#[test]
fn a_parameter_the_order_of_a_set_compares_meets_neither() {
    let text = algorithm(
        r#"  <sce:type-param name="T" of="key"/>
  <sce:algorithm-param name="before">
    <sce:signature>
      <sce:param name="x" type="$T"/>
      <sce:param name="y" type="$T"/>
      <sce:return type="bool"/>
    </sce:signature>
  </sce:algorithm-param>"#,
        r#"    <sce:param name="xs" type="set&lt;$T, order:before&gt;[64]"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="true"/>"#,
    );
    let witness = neither(condition_of(&text, "T"));
    assert_eq!(
        witness.location.line,
        Some(line_holding(&text, "order:before"))
    );
    assert!(
        witness.sentence.contains("`before`")
            && witness
                .sentence
                .contains("the order of `set<$T, order:before>[64]`"),
        "{}",
        witness.sentence
    );
    assert!(witness.through.is_empty());
}

#[test]
fn a_parameter_a_cbor_codec_reads_meets_neither() {
    let dir = tempdir().expect("tempdir");
    write_record_and_codec(dir.path(), "entry", "cbor");
    // An algorithm that imports the codec at $T: the codec reads its bytes.
    let importer = importer_of("entry cbor");
    let witness = neither(
        conditions_of(&importer, dir.path())
            .remove("T")
            .expect("the parameter T has a condition"),
    );
    assert_eq!(
        witness.location.line,
        Some(line_holding(&importer, r#"src="wrap.scxml""#))
    );
    assert!(
        witness.sentence.contains("CBOR codec"),
        "{}",
        witness.sentence
    );
    // The codec itself, at its entry.
    let wrap = codec("cbor", true);
    let witness = neither(condition_of(&wrap, "V"));
    assert_eq!(
        witness.location.line,
        Some(line_holding(&wrap, r#"sce:type="$V""#))
    );
}

#[test]
fn a_numeric_parameter_computed_on_meets_neither() {
    // The check once judges a numeric parameter's operations at each member;
    // the condition counts them all the same.
    let text = algorithm(
        r#"  <sce:type-param name="W" of="unsigned"/>"#,
        r#"    <sce:param name="x" type="$W"/>
    <sce:return type="$W"/>"#,
        r#"    <sce:return expr="x &amp; 1"/>"#,
    );
    let witness = neither(condition_of(&text, "W"));
    assert!(witness.sentence.contains("`&`"), "{}", witness.sentence);
}

#[test]
fn a_literal_of_a_parameters_type_is_a_constant_and_meets_neither() {
    // Equality is all the comparison does; the literal is a constant of the
    // data type, which neither condition admits.
    let text = algorithm(
        r#"  <sce:type-param name="W" of="unsigned"/>"#,
        r#"    <sce:param name="x" type="$W"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="x === 0"/>"#,
    );
    let witness = neither(condition_of(&text, "W"));
    assert!(
        witness.sentence.contains("a literal"),
        "{}",
        witness.sentence
    );
    assert_eq!(witness.location.line, Some(line_holding(&text, "x === 0")));
}

// ── Through an import ───────────────────────────────────────────────────────

/// A generic algorithm of `$T` of `key entry` that imports the record
/// `Entry` at `$T`, holds `x` in a local of it, and returns `returned`.
fn record_holder(returned: &str) -> String {
    algorithm(
        r#"  <sce:type-param name="T" of="key entry"/>
  <sce:import kind="event-schema" src="entry.scxml" as="Entry">
    <sce:type-arg name="E" type="$T"/>
  </sce:import>"#,
        r#"    <sce:param name="x" type="$T"/>
    <sce:return type="bool"/>"#,
        &format!(
            r#"    <sce:var name="r" type="record:Entry">
      <sce:set name="element" expr="x"/>
    </sce:var>
    <sce:return expr="{returned}"/>"#
        ),
    )
}

#[test]
fn a_field_an_import_gives_the_parameter_is_a_value_of_it() {
    let dir = tempdir().expect("tempdir");
    write_record_and_codec(dir.path(), "entry", "cbor");
    // The field of the record, compared with a value of $T.
    let compared = record_holder("r.element === x");
    assert_eq!(
        conditions_of(&compared, dir.path()).get("T"),
        Some(&Condition::MovedAndCompared)
    );
    // The same field compared with a literal, a constant of $T.
    let constant = record_holder("r.element === 0");
    let witness = neither(
        conditions_of(&constant, dir.path())
            .remove("T")
            .expect("the parameter T has a condition"),
    );
    assert!(
        witness.sentence.contains("a literal"),
        "{}",
        witness.sentence
    );
}

/// A generic algorithm `holder` of `$T` of `classes`, whose root holds
/// `imports` and whose body returns `returned`.
fn holder(classes: &str, imports: &str, returned: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="holder">
  <sce:type-param name="T" of="{classes}"/>
{imports}
  <sce:signature>
    <sce:param name="x" type="$T"/>
    <sce:param name="y" type="$T"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="{returned}"/>
  </sce:body>
</scxml>
"#
    )
}

#[test]
fn a_parameter_an_imported_generic_compares_meets_the_extension_through_the_import() {
    let dir = tempdir().expect("tempdir");
    // same: whether two values of a key are equal.
    std::fs::write(
        dir.path().join("same.scxml"),
        algorithm(
            r#"  <sce:type-param name="K" of="key"/>"#,
            r#"    <sce:param name="a" type="$K"/>
    <sce:param name="b" type="$K"/>
    <sce:return type="bool"/>"#,
            r#"    <sce:return expr="a === b"/>"#,
        ),
    )
    .expect("write the imported generic");
    // The holder only moves its values into the call; the call compares them.
    let text = holder(
        "key",
        r#"  <sce:import kind="algorithm" src="same.scxml" as="same">
    <sce:type-arg name="K" type="$T"/>
  </sce:import>"#,
        "same(x, y)",
    );
    let found = conditions_of(&text, dir.path());
    assert_eq!(found.get("T"), Some(&Condition::MovedAndCompared));
}

#[test]
fn an_operation_reached_through_an_import_names_the_import() {
    let dir = tempdir().expect("tempdir");
    write_record_and_codec(dir.path(), "entry cbor", "cbor");
    // reader imports the codec at its own parameter, so a value of $T the
    // holder gives it is read as bytes there.
    std::fs::write(dir.path().join("reader.scxml"), importer_of("entry cbor"))
        .expect("write the imported generic");
    let text = holder(
        "entry cbor",
        r#"  <sce:import kind="algorithm" src="reader.scxml" as="reader">
    <sce:type-arg name="T" type="$T"/>
  </sce:import>"#,
        "true",
    );
    let witness = neither(
        conditions_of(&text, dir.path())
            .remove("T")
            .expect("the parameter T has a condition"),
    );
    assert!(
        witness.location.file.ends_with("reader.scxml"),
        "{}",
        witness.location.file
    );
    assert!(
        witness.sentence.contains("CBOR codec"),
        "{}",
        witness.sentence
    );
    assert_eq!(witness.through.len(), 1);
    assert_eq!(witness.through[0].file, "probe.scxml");
    assert_eq!(
        witness.through[0].line,
        Some(line_holding(&text, r#"src="reader.scxml""#))
    );
}
