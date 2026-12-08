// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A text codec reads a text into a value of its type by a grammar the build
//! holds to read every text one way (docs/adr/0163, D1 to D4).
//!
//! The two codecs of `tests/fixtures/static_datamodel` are planned for Rust, the
//! lane whose runtime walks a plan, and refused by name on every other lane
//! (docs/adr/0185, D8); the places their encode refuses a value are the values
//! their grammar prints no text of (D4). Each check of D2 and D3 a document can
//! break is then broken by one probe and refused by its own code. A rule that
//! reaches itself (`grammar/recursive-rule`) is read only at a place of its own
//! type, which no type holds while imports form no cycle, so no document reaches
//! that check past its binding.

use std::path::{Path, PathBuf};

use sce_build::forge::codec_totality::RefusalKind;
use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::forge::error::ForgeError;
use sce_build::generator::Language;
use sce_build::{codec_totality_file, compile_forge_file, ForgeCompileOptions};
use tempfile::tempdir;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel")
}

/// The wire code of the first record `error` reports.
fn code_of(error: &ForgeError) -> String {
    serde_json::to_value(error.to_diagnostics()[0].code)
        .expect("a code serialises")
        .as_str()
        .expect("a code is a string")
        .to_string()
}

/// The text of the one unit `compile_forge_file` writes for `path` on Rust.
fn rust_unit(path: &Path) -> String {
    let output = compile_forge_file(path, Language::Rust, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|refused| panic!("{}: {:?}", path.display(), refused.error));
    output
        .files
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_version_text_codec_is_printed_as_the_plan_of_its_grammar_on_rust() {
    let unit = rust_unit(&fixtures().join("codec_semver_text.scxml"));
    assert!(
        unit.contains("pub const PLAN: ::sce_forge_runtime::grammar::text::Plan<"),
        "{unit}"
    );
    // The identifier of a pre-release is the case its next token begins, and
    // the two lists open on their prefixes.
    assert!(
        unit.contains("::sce_forge_runtime::grammar::text::Node::Choice {"),
        "{unit}"
    );
    assert!(
        unit.contains("::sce_forge_runtime::grammar::text::Node::List("),
        "{unit}"
    );
    assert!(unit.contains("member: \"major\""), "{unit}");
    assert!(unit.contains("member: \"pre\""), "{unit}");
    assert!(
        unit.contains("is_unicode_version(UNICODE_VERSION)"),
        "{unit}"
    );
}

#[test]
fn a_sort_key_codec_reads_its_direction_as_an_option() {
    let unit = rust_unit(&fixtures().join("codec_sort_text.scxml"));
    assert!(
        unit.contains("::sce_forge_runtime::grammar::text::Node::Optional {"),
        "{unit}"
    );
    assert!(unit.contains("member: \"field\""), "{unit}");
}

/// The reader's module in the runtime a codec's unit calls.
const TEXT: &str = "::sce_forge_runtime::grammar::text";

/// docs/adr/0208: the unit of a text codec prints the one binder of its type
/// and `read`, the entry point a host and a statechart's lift call, over the
/// plan: the value read is the record the codec's import declares, in the
/// storage its caller chooses; the workspace is the runtime's, at the plan's
/// depth; a read starts from the record's blank value; and each site of the
/// plan is an arm that writes where its steps lead, a numeric identifier's
/// number through the case of the union the last element of the list holds.
/// Turns red if the unit prints no entry point or binder, names another type,
/// or writes a site anywhere but its place.
#[test]
fn a_text_codec_prints_the_binder_of_its_type_and_the_read_a_host_calls() {
    let unit = rust_unit(&fixtures().join("codec_semver_text.scxml"));
    for needle in [
        "pub type Value<SceStorage> = super::semver_version::SemverVersionPayload::<SceStorage>;"
            .to_string(),
        format!("pub type Workspace<const TABLES: usize> = {TEXT}::Workspace<TABLES, "),
        "pub const fn workspace_bytes(len: usize) -> usize {".to_string(),
        "pub fn read<'w, SceStorage: ::sce_forge_runtime::portable::ListStorage, const TABLES: usize>("
            .to_string(),
        format!(
            "impl<SceStorage: ::sce_forge_runtime::portable::ListStorage> {TEXT}::Bind for \
             Binder<'_, SceStorage> {{"
        ),
        format!("self.0.major = {TEXT}::decimal(lexeme)?;"),
        format!("self.0.patch = {TEXT}::decimal(lexeme)?;"),
        "self.0.pre.as_mut_slice().last_mut()".to_string(),
        "super::union_semver_identifier::UnionSemverIdentifier::Numeric(v) => v".to_string(),
        format!("{TEXT}::text(lexeme, false)?"),
        "super::semver_version::SemverVersionPayload { major: 0, minor: 0, patch: 0, pre: \
         ::sce_forge_runtime::portable::BoundedList::new(), build: ::sce_forge_runtime::portable::BoundedList::new() }"
            .to_string(),
        format!("{TEXT}::read_in(&PLAN, text, workspace, &mut Binder(&mut value))?;"),
    ] {
        assert!(unit.contains(&needle), "expected `{needle}` in:\n{unit}");
    }
}

/// docs/adr/0208: the binder is printed from the grammar, so a host that calls
/// `read` names no site: the same record read by a grammar that writes its two
/// numbers in the other order writes each site into the other field. A record
/// that holds no text, byte string or list is read into its own type, with no
/// storage to choose. Turns red if an arm is spelled from anything but the
/// plan, or the entry point names a storage the type does not hold.
///
/// Every `uint32` is printed as a numeral the token reads, so the encode of
/// either codec refuses no value and the codec states nothing of it
/// (docs/adr/0065).
#[test]
fn the_binder_moves_with_the_grammar_it_is_printed_from() {
    let fields: &[(&str, &str)] = &[("major", "uint32"), ("minor", "uint32")];
    let unit_of = |first: &str, second: &str| {
        let grammar = format!(
            r#"  <sce:token name="number" regexp="0|[1-9][0-9]*" value="decimal"/>
  <sce:rule name="pair" type="record:Pair">
    <sce:field name="{first}" token="number"/>
    <sce:literal>.</sce:literal>
    <sce:field name="{second}" token="number"/>
  </sce:rule>"#
        );
        probe_stating(fields, &grammar, false)
            .unwrap_or_else(|(code, text)| panic!("{code}: {text}"))
    };
    let decimal = |site: u32, field: &str| {
        format!("            {site} => {{ self.0.{field} = {TEXT}::decimal(lexeme)?; }}")
    };
    for (first, second) in [("major", "minor"), ("minor", "major")] {
        let unit = unit_of(first, second);
        for needle in [
            decimal(0, first),
            decimal(1, second),
            "pub type Value = super::pair::PairPayload;".to_string(),
            "pub fn read<'w, const TABLES: usize>(".to_string(),
            "struct Binder<'v>(&'v mut Value);".to_string(),
        ] {
            assert!(
                unit.contains(&needle),
                "{first} then {second}: expected `{needle}` in:\n{unit}"
            );
        }
    }
}

/// The options a build of `language` is given: Go's module path, which a
/// document that imports another is held to before any import is read
/// (`generate/invalid-config`), and nothing for any other lane.
fn lane_options(language: Language) -> ForgeCompileOptions {
    let mut options = ForgeCompileOptions::default();
    if language == Language::Go {
        options.go_module_prefix = Some("github.com/acme/project/generated".to_string());
    }
    options
}

/// A lane that holds no reader refuses the codec by name once the build it was
/// asked for is one the lane takes, so each lane is given the options its
/// builds are (`lane_options`). Turns red if a lane generates the codec, or
/// refuses it by another code or without naming it.
#[test]
fn every_other_lane_refuses_a_text_codec_by_name() {
    let path = fixtures().join("codec_semver_text.scxml");
    for &language in Language::ALL {
        if language == Language::Rust {
            continue;
        }
        let lane = language.canonical_name();
        let refused = match compile_forge_file(&path, language, &[], &lane_options(language)) {
            Ok(_) => panic!("{lane} generated a text codec it holds no reader of"),
            Err(refused) => refused.error,
        };
        assert_eq!(
            code_of(&refused),
            "codegen/text-codec-not-served",
            "{lane}: {refused}"
        );
        assert!(
            refused
                .to_string()
                .contains("codec 'codec_semver_text' (sce:encoding=\"grammar\")"),
            "{lane}: {refused}"
        );
    }
}

/// The places the encode of the codec at `name` refuses a value, by element.
fn refused_elements(name: &str) -> Vec<String> {
    let path = fixtures().join(name);
    let (model, totality) = codec_totality_file(&path, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|refused| panic!("{name}: {:?}", refused.error))
        .expect("a codec");
    assert!(
        model.encode_may_fail,
        "{name} states that its encode can refuse"
    );
    let mut elements: Vec<String> = totality
        .refusals()
        .iter()
        .map(|refusal| {
            assert_eq!(
                refusal.kind,
                RefusalKind::NotInLanguage,
                "{name}: {refusal}"
            );
            refusal.element.clone()
        })
        .collect();
    elements.sort();
    elements
}

#[test]
fn the_encode_refuses_a_value_whose_text_the_grammar_does_not_read() {
    // An alphanumeric identifier with no letter or hyphen (the empty text among
    // them), and a build identifier that is empty; every number of uint64 is a
    // text `number` reads.
    assert_eq!(
        refused_elements("codec_semver_text.scxml"),
        vec!["build".to_string(), "pre.alphanumeric.text".to_string()]
    );
    // A field that is no name in small letters; both directions have a text.
    assert_eq!(
        refused_elements("codec_sort_text.scxml"),
        vec!["field".to_string()]
    );
}

/// A codec `probe` of the record `pair`, of the fields `fields`, whose grammar
/// is `grammar`, compiled for Rust: its unit, or the refusal's code and text.
/// The codec states that its encode can refuse a value, as a codec whose
/// grammar prints no text of some value of its type does (docs/adr/0065).
fn probe(fields: &[(&str, &str)], grammar: &str) -> Result<String, (String, String)> {
    probe_stating(fields, grammar, true)
}

/// [`probe`], the codec stating that its encode can refuse a value only where
/// `encode_may_fail`: a codec whose grammar prints a text of every value of
/// its type states nothing, and is refused if it does
/// (`codec/encode-may-fail-without-refusal`).
fn probe_stating(
    fields: &[(&str, &str)],
    grammar: &str,
    encode_may_fail: bool,
) -> Result<String, (String, String)> {
    let stated = if encode_may_fail {
        " sce:encode-may-fail=\"true\""
    } else {
        ""
    };
    let dir = tempdir().expect("a temporary directory");
    let data: String = fields
        .iter()
        .map(|(id, ty)| {
            format!(
                "    <data id=\"{id}\" sce:type=\"{}\" sce:direction=\"in\"/>\n",
                ty.replace('<', "&lt;").replace('>', "&gt;")
            )
        })
        .collect();
    std::fs::write(
        dir.path().join("pair.scxml"),
        format!(
            r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="pair" sce:event-name="pair">
  <datamodel>
{data}  </datamodel>
</scxml>
"#
        ),
    )
    .expect("write the record");
    let path = dir.path().join("probe.scxml");
    std::fs::write(
        &path,
        format!(
            r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="codec" name="probe" sce:encoding="grammar"
       sce:type="record:Pair"{stated}>
  <sce:import kind="event-schema" src="pair.scxml" as="Pair"/>
{grammar}
</scxml>
"#
        ),
    )
    .expect("write the codec");
    match compile_forge_file(&path, Language::Rust, &[], &ForgeCompileOptions::default()) {
        Ok(output) => Ok(output
            .files
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n")),
        Err(refused) => Err((code_of(&refused.error), refused.error.to_string())),
    }
}

/// Assert `probe` refuses `grammar` over `fields` by `code`, at the
/// `element` named `name`.
fn assert_refused(fields: &[(&str, &str)], grammar: &str, code: &str, element: &str, name: &str) {
    match probe(fields, grammar) {
        Ok(unit) => panic!("{code}: the probe was planned:\n{unit}"),
        Err((found, text)) => {
            assert_eq!(found, code, "{text}");
            assert!(
                text.contains(&format!("the {element} `{name}` ")),
                "{code}: {text}"
            );
        }
    }
}

const ONE_TEXT: &[(&str, &str)] = &[("a", "string[8]")];

#[test]
fn a_token_that_reads_the_empty_text_is_refused() {
    assert_refused(
        ONE_TEXT,
        r#"  <sce:token name="letters" regexp="[a-z]*" value="text"/>
  <sce:rule name="pair" type="record:Pair">
    <sce:field name="a" token="letters"/>
  </sce:rule>"#,
        "grammar/empty-token",
        "token",
        "letters",
    );
}

#[test]
fn a_token_no_part_reads_is_refused() {
    assert_refused(
        ONE_TEXT,
        r#"  <sce:token name="letters" regexp="[a-z]+" value="text"/>
  <sce:token name="digits" regexp="[0-9]+" value="decimal"/>
  <sce:rule name="pair" type="record:Pair">
    <sce:field name="a" token="letters"/>
  </sce:rule>"#,
        "grammar/unbound-token",
        "token",
        "digits",
    );
}

#[test]
fn a_decimal_token_that_reads_a_letter_is_refused() {
    assert_refused(
        &[("a", "uint32")],
        r#"  <sce:token name="number" regexp="[0-9a-f]+" value="decimal"/>
  <sce:rule name="pair" type="record:Pair">
    <sce:field name="a" token="number"/>
  </sce:rule>"#,
        "grammar/conversion-mismatch",
        "token",
        "number",
    );
}

#[test]
fn a_field_bound_twice_is_refused() {
    assert_refused(
        ONE_TEXT,
        r#"  <sce:token name="letters" regexp="[a-z]+" value="text"/>
  <sce:rule name="pair" type="record:Pair">
    <sce:field name="a" token="letters"/>
    <sce:literal>,</sce:literal>
    <sce:field name="a" token="letters"/>
  </sce:rule>"#,
        "grammar/binding-mismatch",
        "rule",
        "pair",
    );
}

#[test]
fn an_option_that_begins_with_what_follows_it_is_refused() {
    assert_refused(
        &[("a", "optional<string[8]>"), ("b", "string[8]")],
        r#"  <sce:token name="letters" regexp="[a-z]+" value="text"/>
  <sce:rule name="pair" type="record:Pair">
    <sce:option field="a">
      <sce:value token="letters"/>
    </sce:option>
    <sce:field name="b" token="letters"/>
  </sce:rule>"#,
        "grammar/not-ll1",
        "option",
        "a",
    );
}

#[test]
fn two_terminals_that_read_one_text_at_one_point_are_refused() {
    assert_refused(
        &[("a", "optional<string[8]>"), ("b", "string[8]")],
        r#"  <sce:token name="letters" regexp="[a-z]+" value="text"/>
  <sce:token name="digits" regexp="[0-9]+" value="text"/>
  <sce:rule name="pair" type="record:Pair">
    <sce:option field="a">
      <sce:prefix>x</sce:prefix>
      <sce:value token="digits"/>
    </sce:option>
    <sce:field name="b" token="letters"/>
  </sce:rule>"#,
        "grammar/terminals-overlap",
        "token",
        "letters",
    );
}

#[test]
fn a_lexeme_the_next_one_would_extend_is_refused() {
    assert_refused(
        &[("a", "string[8]"), ("b", "string[8]")],
        r#"  <sce:token name="letters" regexp="[a-z]+" value="text"/>
  <sce:token name="names" regexp="[a-z][a-z0-9]*" value="text"/>
  <sce:rule name="pair" type="record:Pair">
    <sce:field name="a" token="letters"/>
    <sce:field name="b" token="names"/>
  </sce:rule>"#,
        "grammar/tokens-merge",
        "token",
        "letters",
    );
}

#[test]
fn a_value_held_in_small_letters_of_a_token_of_capitals_is_refused() {
    assert_refused(
        ONE_TEXT,
        r#"  <sce:token name="capitals" regexp="[A-Z]+" value="text" case="ascii-lower"/>
  <sce:rule name="pair" type="record:Pair">
    <sce:field name="a" token="capitals"/>
  </sce:rule>"#,
        "grammar/read-value-not-printable",
        "token",
        "capitals",
    );
}

#[test]
fn a_part_read_by_a_token_and_a_rule_at_once_is_refused_by_the_parser() {
    match probe(
        ONE_TEXT,
        r#"  <sce:token name="letters" regexp="[a-z]+" value="text"/>
  <sce:rule name="pair" type="record:Pair">
    <sce:field name="a" token="letters" rule="pair"/>
  </sce:rule>"#,
    ) {
        Ok(unit) => panic!("the probe was planned:\n{unit}"),
        Err((code, text)) => assert_eq!(code, "validation/attribute-rule-violated", "{text}"),
    }
}
