// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a codec document is held to beside the codecs it imports is asked once,
//! before its backend is chosen (`forge::generator::validate_codec`), so one
//! document has one verdict.
//!
//! The rules used to be asked by the renderer six backends share, which Swift
//! does not enter: it wrote a codec whose arm's body says another tag than the
//! arm, lays its first byte out unlike the byte the variant peeks, marks no arm
//! as the one a value starts with, or leaves an input of a codec it holds
//! unbound. Each document below breaks one of those rules, and every backend of
//! `Language::ALL` gives the same refusal at the same row.

use std::path::Path;

use sce_build::forge::diagnostic::{DiagnosticCode, SingleDiagnostic};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// A codec document named `name`, `before` standing before its datamodel and
/// `body` in it.
fn codec(name: &str, before: &str, body: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="{name}">
  {before}
  <datamodel>
    {body}
  </datamodel>
</scxml>"#
    )
}

/// The body of an arm chosen by the two low bits of its first byte, which the
/// document lays out as `kind`.
fn message(name: &str, kind: &str) -> String {
    codec(
        name,
        "",
        &format!(
            r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" {kind}/>
    </sce:flags>
    <sce:field id="v" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>"#
        ),
    )
}

/// The codecs the documents import.
fn imported() -> Vec<(&'static str, String)> {
    vec![
        ("one", message("one", r#"bit="0" width="2" value="0x1""#)),
        ("two", message("two", r#"bit="0" width="2" value="0x2""#)),
        (
            "moved",
            message("moved", r#"bit="1" width="2" value="0x1""#),
        ),
        ("unsaid", message("unsaid", r#"bit="0" width="2""#)),
        (
            "handed",
            codec(
                "handed",
                r#"<sce:flag-inputs><sce:flag-input name="tall" width="1"/></sce:flag-inputs>"#,
                r#"<sce:field id="v" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#,
            ),
        ),
    ]
}

/// A variant on the byte its bodies begin with, whose arm of the tag 1 is
/// `first` and whose arm of the tag 2 is `two`, marked as `marked` says.
fn peeked(first: &str, marked: &str) -> String {
    codec(
        "peeked",
        &format!(
            r#"<sce:import src="{first}.scxml" kind="codec" as="{first}"/>
  <sce:import src="two.scxml" kind="codec" as="two"/>"#
        ),
        &format!(
            r#"<sce:variant tag="peek.kind">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="kind" bit="0" width="2"/>
      </sce:peek-byte>
      <sce:arm value="0x1" type="{first}"/>
      <sce:arm value="0x2" type="two"{marked}/>
      <sce:default type="two"/>
    </sce:variant>"#
        ),
    )
}

/// A codec that holds `handed`, whose input `binds` are to bind, after the
/// carrier of the flags they name.
fn holding(binds: &str) -> String {
    let import = format!(
        r#"<sce:import src="handed.scxml" kind="codec" as="handed">{binds}
  </sce:import>"#
    );
    let [head, body] = HOLDING;
    codec("holding", &import, &format!("{head}\n    {body}"))
}

const HOLDING: [&str; 2] = [
    r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="tall" bit="0"/>
      <sce:flag name="wide" bit="1" width="2"/>
    </sce:flags>"#,
    r#"<sce:embed id="body" type="handed" sce:byte="1"/>"#,
];

const BOUND: &str = r#"
    <sce:flag-bind input="tall" source="head.tall"/>"#;

/// `text` compiled for `language` beside the codecs of [`imported`].
fn compile(text: &str, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let dir = tempfile::tempdir().expect("a scratch folder");
    for (name, text) in imported() {
        std::fs::write(dir.path().join(format!("{name}.scxml")), text).expect("write an import");
    }
    compile_in(dir.path(), text, language)
}

/// `text` compiled for `language`, its imports read from `base`.
fn compile_in(
    base: &Path,
    text: &str,
    language: Language,
) -> Result<GeneratedOutput, Located<ForgeError>> {
    // Go qualifies every import by its module, so a Go compile names one.
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    sce_build::compile_forge_with_imports(
        text,
        DocumentLabel::symmetric("codec"),
        language,
        base,
        &options,
    )
}

/// The code and the row `language` refuses `text` with.
fn refusal(
    what: &str,
    language: Language,
    answer: Result<GeneratedOutput, Located<ForgeError>>,
) -> (DiagnosticCode, Option<u32>) {
    match answer {
        Ok(_) => panic!("{language:?} generated a codec that breaks a rule: {what}"),
        Err(refused) => (refused.diagnostic_payload().code, refused.location.line),
    }
}

/// Holds that every backend refuses `text` with `code`, at the row that holds
/// `row` where the rule places it at one.
fn is_refused(text: &str, code: DiagnosticCode, row: Option<&str>) {
    let line = row.map(|row| {
        let at = text
            .lines()
            .position(|line| line.contains(row))
            .unwrap_or_else(|| panic!("no row holds {row}:\n{text}"));
        u32::try_from(at + 1).expect("a row of a short document")
    });
    for &language in Language::ALL {
        assert_eq!(
            refusal(text, language, compile(text, language)),
            (code, line),
            "{language:?}:\n{text}"
        );
    }
}

/// The documents that break no rule are generated on every backend, so each
/// refusal below is of the one thing its document changes.
#[test]
fn a_document_that_keeps_the_rules_is_generated() {
    let peek = peeked("one", r#" default="true""#);
    for text in [peek, holding(BOUND)] {
        for &language in Language::ALL {
            if let Err(refused) = compile(&text, language) {
                panic!("{language:?}: {}\n{text}", refused.error);
            }
        }
    }
}

/// Turns red where a variant on a peeked byte is not held to its bodies' first
/// byte, or to one arm marked as the one a value starts with, on a backend.
#[test]
fn a_peeked_variant_is_held_to_its_bodies_on_every_backend() {
    let marked = r#" default="true""#;
    is_refused(
        &peeked("moved", marked),
        DiagnosticCode::CodecPeekByteFlagLayoutMismatch,
        None,
    );
    is_refused(
        &peeked("unsaid", marked),
        DiagnosticCode::CodecVariantArmInnerMidUndeclared,
        None,
    );
    is_refused(
        &peeked("two", marked).replacen(
            r#"  <sce:import src="two.scxml" kind="codec" as="two"/>
"#,
            "",
            1,
        ),
        DiagnosticCode::CodecVariantArmMidMismatch,
        None,
    );
    is_refused(
        &peeked("one", ""),
        DiagnosticCode::CodecVariantNoDefaultArm,
        None,
    );
}

/// Turns red where the inputs of a codec a document holds are not held to its
/// binds on a backend.
#[test]
fn the_input_of_a_held_codec_is_bound_on_every_backend() {
    is_refused(
        &holding(""),
        DiagnosticCode::CodecFlagInputUnbound,
        Some("<sce:import"),
    );
    let with = |bind: &str| holding(&format!("{BOUND}\n    {bind}"));
    let other = r#"<sce:flag-bind input="other" source="head.tall"/>"#;
    is_refused(
        &with(other),
        DiagnosticCode::CodecFlagBindInputNotDeclared,
        Some(other),
    );
    let again = r#"<sce:flag-bind input="tall" source="head.wide"/>"#;
    is_refused(
        &with(again),
        DiagnosticCode::CodecFlagBindDuplicateInput,
        Some(again),
    );
    is_refused(
        &holding(again),
        DiagnosticCode::CodecFlagBindWidthMismatch,
        Some(again),
    );
    let absent = r#"<sce:flag-bind input="tall" source="head.none"/>"#;
    is_refused(
        &holding(absent),
        DiagnosticCode::CodecFlagBindSourceNotResolved,
        Some(absent),
    );
    let [head, body] = HOLDING;
    let ordered = holding(BOUND);
    let late = ordered.replacen(
        &format!("{head}\n    {body}"),
        &format!(
            "{}\n    {}",
            body.replace(r#"sce:byte="1""#, r#"sce:byte="0""#),
            head.replace(r#"sce:byte="0""#, r#"sce:byte="1""#)
        ),
        1,
    );
    assert_ne!(
        late, ordered,
        "the carrier stands after the body it is handed to"
    );
    is_refused(
        &late,
        DiagnosticCode::CodecFlagBindCarrierAfterEmbed,
        Some(r#"<sce:flags id="head""#),
    );
}

/// Turns red where an input is asked of an import the document names nowhere:
/// no decode of the codec reads it, so it is handed nothing.
#[test]
fn an_import_the_document_does_not_name_is_held_to_no_bind() {
    let unread = codec(
        "unread",
        r#"<sce:import src="handed.scxml" kind="codec" as="handed"/>"#,
        r#"<sce:field id="v" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#,
    );
    for &language in Language::ALL {
        if let Err(refused) = compile(&unread, language) {
            panic!("{language:?}: {}", refused.error);
        }
    }
}

/// Turns red where a road that reads one document and no other file leaves the
/// rules to the backend: the compile of a text alone and the one that reads a
/// deployment.
#[test]
fn a_document_read_alone_is_held_to_its_rules_on_every_backend() {
    let unmarked = peeked("one", "");
    let label = DocumentLabel::symmetric("codec");
    for &language in Language::ALL {
        for (road, answer) in [
            (
                "alone",
                sce_build::compile_forge_from_string(&unmarked, label, language),
            ),
            (
                "deployed",
                sce_build::compile_forge_with_deploy(&unmarked, label, language, None, None),
            ),
        ] {
            assert_eq!(
                refusal(road, language, answer).0,
                DiagnosticCode::CodecVariantNoDefaultArm,
                "{language:?}, {road}"
            );
        }
    }
}

/// Turns red where a codec whose fields name a build feature is judged in the
/// build with the feature alone. There the list is followed by `tall`, of any
/// first byte; without it, by `next`, whose byte begins a message.
#[test]
fn a_codec_is_judged_in_the_build_without_its_feature() {
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources");
    let text = codec(
        "listing",
        r#"<sce:import src="codec_repeat_until_unmatched_message.scxml" kind="codec" as="message"/>
  <sce:flag-inputs><sce:flag-input name="wide" width="1"/></sce:flag-inputs>"#,
        r#"<sce:field id="sn" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="narrow" sce:type="uint8" sce:byte="1" sce:bit-size="8" sce:present-if="!wide"/>
    <sce:repeat id="messages" type="message" sce:byte="2" until="unmatched" max-count="3"/>
    <sce:field id="tall" sce:type="uint16" sce:byte="3" sce:bit-size="16"
               sce:present-if="wide" feature="wide-value"/>
    <sce:field id="next" sce:type="uint8" sce:byte="5" sce:bit-size="8" sce:fixed="0x1d"/>"#,
    );
    for &language in Language::ALL {
        assert_eq!(
            refusal(&text, language, compile_in(&resources, &text, language)).0,
            DiagnosticCode::CodecRepeatUntilUnmatchedAmbiguous,
            "{language:?}"
        );
    }
}
