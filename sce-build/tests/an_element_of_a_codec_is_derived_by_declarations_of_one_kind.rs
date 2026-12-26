// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0058 §1: an element of a codec is derived by declarations of one
//! kind. A document in which declarations of two kinds name one element (a
//! variant's tag and a dispatch, a dispatch and a gate, a length and a count,
//! a length that is a carrier whole and a gate on a flag of it) is
//! `codec/constraint-on-derived-element` for every language, placed at the row
//! of the element and naming both declarations; the same document with an
//! element of its own for the second declaration is generated.
//!
//! Nor does a flag of a carrier that a declaration derives whole state a number
//! of its own with `value=` (docs/adr/0100 §1.1): no value presents it.

use sce_build::forge::error::{ForgeError, Located, ValidationError};
use sce_build::generator::Language;
use std::path::PathBuf;

/// A directory of the codecs the documents of a test import, removed when it
/// is dropped.
struct Documents(PathBuf);

impl Documents {
    fn new(tag: &str) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sce_derived_by_one_kind_{tag}_{}_{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("mkdir");
        for (name, text) in [
            ("one", leaf("one")),
            ("two", leaf("two")),
            ("by_kind", BY_KIND.to_string()),
        ] {
            std::fs::write(dir.join(format!("{name}.scxml")), text).expect("write import");
        }
        Self(dir)
    }

    /// What generating the codec `codec`, written as `text`, on `lang` answers.
    fn compile(&self, text: &str, lang: Language) -> Result<(), Located<ForgeError>> {
        // Go qualifies every import by its module, so a Go compile names one.
        let options = sce_build::ForgeCompileOptions {
            go_module_prefix: Some("example.com/generated".to_string()),
            ..Default::default()
        };
        sce_build::compile_forge_with_imports(
            text,
            sce_build::DocumentLabel::symmetric("codec"),
            lang,
            &self.0,
            &options,
        )
        .map(|_| ())
    }
}

impl Drop for Documents {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn leaf(name: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <datamodel><sce:field id="v" sce:type="uint8" sce:byte="0" sce:bit-size="8"/></datamodel>
</scxml>"#
    )
}

/// A variant whose tag its caller supplies, an arm for each value of one bit.
const BY_KIND: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="by_kind">
  <sce:import src="one.scxml" kind="codec" as="one"/>
  <sce:import src="two.scxml" kind="codec" as="two"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x0" type="one" default="true"/>
      <sce:arm value="0x1" type="two"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

/// The codec of `body`, which imports `one`, and `by_kind` dispatched on
/// `head.pick` where `dispatched`.
fn codec(dispatched: bool, body: &str) -> String {
    let by_kind = if dispatched {
        r#"
  <sce:import src="by_kind.scxml" kind="codec" as="by_kind">
    <sce:variant-dispatch flag="head.pick"/>
  </sce:import>"#
    } else {
        ""
    };
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec">
  <sce:import src="one.scxml" kind="codec" as="one"/>{by_kind}
  <datamodel>
    {body}
  </datamodel>
</scxml>"#
    )
}

/// Holds that every language refuses `twice` for the element `element`, which
/// `declaration` states and `derived_by` derives, at the row that holds `row`,
/// and that `once`, where the second declaration has an element of its own, is
/// generated.
fn is_refused_twice_and_written_once(
    tag: &str,
    [twice, once]: [&str; 2],
    [element, declaration, derived_by, row]: [&str; 4],
) {
    let docs = Documents::new(tag);
    let line = twice
        .lines()
        .position(|text| text.contains(row))
        .map(|at| at + 1)
        .unwrap_or_else(|| panic!("{tag}: no row of the document holds {row}"));
    for &lang in Language::ALL {
        let Err(located) = docs.compile(twice, lang) else {
            panic!("{tag}: {lang:?} generated a codec one element of which has two sources");
        };
        assert_eq!(
            located.location.line.map(|at| at as usize),
            Some(line),
            "{tag}: {lang:?} places the refusal at the row of {element}"
        );
        match located.error {
            ForgeError::Validation(boxed) => {
                assert_eq!(
                    boxed.to_string(),
                    format!(
                        "codec 'codec': {declaration} states {element}, and {derived_by} derives \
                         it; an element one declaration derives is stated by no other, so remove \
                         one of the two"
                    ),
                    "{tag}: {lang:?}"
                );
                assert!(
                    matches!(
                        *boxed,
                        ValidationError::CodecConstraintOnDerivedElement { .. }
                    ),
                    "{tag}: {lang:?}: {boxed:?}"
                );
            }
            other => panic!("{tag}: {lang:?} refuses it for another reason: {other:?}"),
        }
    }
    if let Err(located) = docs.compile(once, Language::Rust) {
        panic!(
            "{tag}: each element has one source, and Rust refuses the codec: {:?}",
            located.error
        );
    }
}

/// A codec whose variant takes its arm from the flag `tag` of its header, and
/// whose arm 0x1 holds the body `head.pick` dispatches.
fn tagged_by_a_flag(tag: &str) -> String {
    codec(
        true,
        &format!(
            r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="pick" bit="0" width="2"/>
      <sce:flag name="kind" bit="2" width="2"/>
    </sce:flags>
    <sce:variant tag="{tag}">
      <sce:arm value="0x0" type="one" default="true"/>
      <sce:arm value="0x1" type="by_kind"/>
      <sce:default type="one"/>
    </sce:variant>"#
        ),
    )
}

/// The flag that is the variant's own tag, written by the arm the codec holds,
/// is not also written by the arm that arm's body holds.
///
/// Turns red where `validate_codec_elements_derived_once` is not asked before a
/// backend is, or `classify_with` derives such a flag from the tag alone.
#[test]
fn the_flag_a_variant_is_tagged_by_dispatches_no_body() {
    is_refused_twice_and_written_once(
        "own_tag",
        [
            &tagged_by_a_flag("head.pick"),
            &tagged_by_a_flag("head.kind"),
        ],
        [
            "the flag 'head.pick'",
            "the dispatch of '<arm 0x1>' (<sce:variant-dispatch>)",
            "the tag of the codec's variant",
            r#"<sce:flag name="pick""#,
        ],
    );
}

/// A codec that embeds the body `head.pick` dispatches, and whose variant has
/// the tag `tag`, the attributes that say it.
fn tagged_by_a_header(tag: &str) -> String {
    codec(
        true,
        &format!(
            r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="6"/>
      <sce:flag name="pick" bit="6"/>
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:embed id="held" type="by_kind" sce:byte="1"/>
    <sce:variant {tag}>
      <sce:arm value="0x1" type="one" default="true"/>
      <sce:default type="one"/>
    </sce:variant>"#
        ),
    )
}

/// A flag the variant's tag covers is the tag's, and an embedded body takes its
/// arm from one the tag leaves out.
///
/// Turns red where the roles take an embed's dispatch for bits of the tag, as
/// they take the dispatch of a body an arm holds.
#[test]
fn a_flag_the_tag_covers_dispatches_no_embedded_body() {
    is_refused_twice_and_written_once(
        "covered",
        [
            &tagged_by_a_header(r#"tag="head" tag-except="head.Z""#),
            &tagged_by_a_header(r#"tag="head" tag-except="head.Z head.pick""#),
        ],
        [
            "the flag 'head.pick'",
            "the dispatch of 'held' (<sce:variant-dispatch>)",
            "the tag of the codec's variant",
            r#"<sce:flag name="pick""#,
        ],
    );
}

/// A tag that is the whole header covers every flag of it, as one that leaves
/// flags out covers the rest.
///
/// Turns red where `classify_with` derives the header of such a tag and none of
/// its flags.
#[test]
fn a_flag_of_a_whole_tag_dispatches_no_embedded_body() {
    is_refused_twice_and_written_once(
        "whole_tag",
        [
            &tagged_by_a_header(r#"tag="head""#),
            &tagged_by_a_header(r#"tag="head" tag-except="head.pick""#),
        ],
        [
            "the flag 'head.pick'",
            "the dispatch of 'held' (<sce:variant-dispatch>)",
            "the tag of the codec's variant",
            r#"<sce:flag name="pick""#,
        ],
    );
}

/// A codec of a byte string whose length is the flag `head.len`, and whose
/// variant has the tag `tag`, the attributes that say it.
fn measured_in_a_header(tag: &str) -> String {
    codec(
        false,
        &format!(
            r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="4"/>
      <sce:flag name="len" bit="4" width="4"/>
    </sce:flags>
    <sce:field id="data" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="head.len" sce:max-size="8"/>
    <sce:variant {tag}>
      <sce:arm value="0x1" type="one" default="true"/>
      <sce:default type="one"/>
    </sce:variant>"#
        ),
    )
}

/// The length of a byte string goes into no flag of a whole tag: the arm says
/// every bit of it.
///
/// Turns red with the test above.
#[test]
fn a_flag_of_a_whole_tag_is_no_length() {
    is_refused_twice_and_written_once(
        "length_in_the_tag",
        [
            &measured_in_a_header(r#"tag="head""#),
            &measured_in_a_header(r#"tag="head" tag-except="head.len""#),
        ],
        [
            "the flag 'head.len'",
            "the tag of the codec's variant",
            "the length of 'data' (sce:length-field)",
            r#"<sce:flag name="len""#,
        ],
    );
}

/// A codec that embeds the body `head.pick` dispatches, after a field gated on
/// the flag `gate`.
fn gated_beside_a_dispatch(gate: &str) -> String {
    codec(
        true,
        &format!(
            r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="pick" bit="0"/>
      <sce:flag name="has_more" bit="1"/>
    </sce:flags>
    <sce:field id="more" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="{gate}"/>
    <sce:embed id="held" type="by_kind" sce:byte="2"/>"#
        ),
    )
}

/// A flag that says whether a field is there does not also say which arm a
/// body holds: a value may hold the one and not the other.
///
/// Turns red where `classify_with` folds a gate and a dispatch of one flag into
/// one derivation.
#[test]
fn a_flag_a_field_is_gated_on_dispatches_no_body() {
    is_refused_twice_and_written_once(
        "gated",
        [
            &gated_beside_a_dispatch("head.pick"),
            &gated_beside_a_dispatch("head.has_more"),
        ],
        [
            "the flag 'head.pick'",
            "the dispatch of 'held' (<sce:variant-dispatch>)",
            "the presence of 'more' (sce:present-if)",
            r#"<sce:flag name="pick""#,
        ],
    );
}

/// A codec of a byte string whose length is `length`, and a field gated on the
/// flag `head.has_more`.
fn gated_beside_a_length(length: &str) -> String {
    codec(
        false,
        &format!(
            r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="len" bit="0" width="7"/>
      <sce:flag name="has_more" bit="7"/>
    </sce:flags>
    <sce:field id="data" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="{length}" sce:max-size="8"/>
    <sce:field id="more" sce:type="uint8" sce:byte="2" sce:bit-size="8"
               sce:present-if="head.has_more"/>"#
        ),
    )
}

/// A length that is a whole carrier says every bit of it, so no flag of it says
/// also whether a field is there. A length in a flag of its own leaves the
/// other flags to what they say.
///
/// Turns red where `CodecRoles::ambiguous` asks what derives a flag and not
/// what derives its carrier whole.
#[test]
fn a_flag_of_a_carrier_that_is_a_length_gates_no_field() {
    is_refused_twice_and_written_once(
        "whole_length",
        [
            &gated_beside_a_length("head"),
            &gated_beside_a_length("head.len"),
        ],
        [
            "the flag 'head.has_more'",
            "the presence of 'more' (sce:present-if)",
            "the length of 'data' (sce:length-field)",
            r#"<sce:flag name="has_more""#,
        ],
    );
}

/// A codec of a byte string whose length is `n` and a list whose count is
/// `count`.
fn counted_by(count: &str) -> String {
    codec(
        false,
        &format!(
            r#"<sce:field id="n" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="m" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:field id="data" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="n" sce:max-size="8"/>
    <sce:repeat id="items" type="one" sce:byte="3" count="{count}" max-count="4"/>"#
        ),
    )
}

/// A codec whose header holds the flags `low` and `high`, and `content`, whose
/// measure the header or a flag of it is.
fn measured(content: &str) -> String {
    codec(
        false,
        &format!(
            r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="low" bit="0" width="4"/>
      <sce:flag name="high" bit="4" width="4" value="0x3"/>
    </sce:flags>
    {content}"#
        ),
    )
}

/// A carrier that is a length, a count or the encoded length of a body whole is
/// written from what it measures, so a number that `value=` states of a flag of
/// it is in no frame. Every language refuses it, at the flag, naming what
/// measures the carrier. Where the measure is another flag of the header, the
/// value presents the header, and `value=` is what it starts from.
///
/// Turns red where `covered_flags` of `codec_roles.rs` asks the tag alone, or
/// `validate_codec_covered_flags_state_no_value` of the parser is not called.
#[test]
fn a_flag_of_a_carrier_that_is_a_measure_states_no_value() {
    let bytes = |length: &str| {
        measured(&format!(
            r#"<sce:field id="data" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="{length}" sce:max-size="8"/>"#
        ))
    };
    let whole = [
        (bytes("head"), "the length of 'data' (sce:length-field)"),
        (
            measured(
                r#"<sce:repeat id="items" type="one" sce:byte="1" count="head" max-count="4"/>"#,
            ),
            "the count of 'items' (count=)",
        ),
        (
            measured(r#"<sce:embed id="held" type="one" sce:byte="1" sce:length-from="head"/>"#),
            "the encoded length of 'held' (sce:length-from)",
        ),
    ];
    let docs = Documents::new("stated");
    for (text, by) in &whole {
        let row = text
            .lines()
            .position(|line| line.contains(r#"name="high""#))
            .expect("the document has the flag");
        for &lang in Language::ALL {
            let Err(located) = docs.compile(text, lang) else {
                panic!("{lang:?} generated a codec whose flag states a number no frame holds");
            };
            assert_eq!(
                located.location.line.map(|at| at as usize),
                Some(row + 1),
                "{lang:?} places the refusal at the flag"
            );
            let refused = located.error.to_string();
            let rule = format!(
                "'head.high' lies inside 'head', which is {by}: the encode writes every bit of \
                 it, and no value presents one"
            );
            assert!(refused.contains(&rule), "{lang:?}: {refused}");
            assert!(
                matches!(
                    located.error,
                    ForgeError::Validation(ref boxed) if matches!(
                        **boxed,
                        ValidationError::AttributeRuleViolated { .. }
                    )
                ),
                "{lang:?}: {refused}"
            );
        }
    }
    docs.compile(&bytes("head.low"), Language::Rust)
        .expect("the value presents a header one flag of which is a length");
}

/// A number is the length of a byte string or the count of a list. Two lists of
/// one count are one kind, and are held to agree instead
/// (`codec_repeat_unconditional_count`).
///
/// Turns red where `CodecRoles::ambiguous` answers the flags alone, or
/// `Derivation::same_kind` takes a length and a count for one kind.
#[test]
fn a_number_is_no_length_and_count_at_once() {
    is_refused_twice_and_written_once(
        "number",
        [&counted_by("n"), &counted_by("m")],
        [
            "the field 'n'",
            "the count of 'items' (count=)",
            "the length of 'data' (sce:length-field)",
            r#"<sce:field id="n""#,
        ],
    );
}
