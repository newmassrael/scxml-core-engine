// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust codec with a variant presents the fields beside its arm in a trait of
//! their own, `{Codec}EnvelopeSource`, and has an entry for each arm, which
//! writes a value whose arm the sender knows by that arm's codec alone
//! (docs/adr/0171, decisions 1 and 2).
//!
//! An entry is the codec's encode with the arm fixed: where the writes before
//! the body are printed apart (docs/adr/0126) it calls them and writes the arm's
//! body; where the head reads the arm (its tag, an input an arm says) it is the
//! whole encode, each read of the arm printed as the arm's value; where the codec
//! lowers its source to its parts it lowers the envelope and the arm's body and
//! calls the one parts writer. `write_source` and `encode_source` are as they
//! were. What the entries write, byte for byte against `encode_source`, is held
//! by `backends/rust/forge-conformance/tests/forge_arm_entry_round_trip.rs`.

use std::path::PathBuf;

use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

fn resource_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .join("tests/forge/resources")
}

/// The Rust the codec `name` written as `source` generates with its views, its
/// imports read from the resources, every file joined.
fn rust_of_source(name: &str, source: &str) -> String {
    sce_build::compile_forge_with_imports(
        source,
        DocumentLabel::symmetric(name),
        Language::Rust,
        &resource_dir(),
        &ForgeCompileOptions {
            views: true,
            ..ForgeCompileOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("{name} generates for Rust: {e}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n")
}

/// The Rust the resource codec `name` generates with its views.
fn rust_of(name: &str) -> String {
    let path = resource_dir().join(format!("{name}.scxml"));
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    rust_of_source(name, &source)
}

/// The function `name` of `code`, from its `pub fn` to its closing brace.
fn function<'c>(code: &'c str, name: &str) -> &'c str {
    let head = format!("    pub fn {name}<");
    let at = code
        .find(&head)
        .unwrap_or_else(|| panic!("`{name}` is printed:\n{code}"));
    let rest = &code[at..];
    let end = rest
        .find("\n    }\n")
        .unwrap_or_else(|| panic!("`{name}` closes:\n{rest}"));
    &rest[..end + 6]
}

/// The item of `code` whose first line is `head`, to the brace that closes it
/// at the start of a line.
fn item<'c>(code: &'c str, head: &str) -> &'c str {
    let at = code
        .find(head)
        .unwrap_or_else(|| panic!("`{head}` is printed:\n{code}"));
    let rest = &code[at..];
    let end = rest
        .find("\n}\n")
        .unwrap_or_else(|| panic!("`{head}` closes:\n{rest}"));
    &rest[..end + 3]
}

/// The line before the head of the function `name` of `code`, trimmed.
fn line_before(code: &str, name: &str) -> String {
    let head = format!("    pub fn {name}<");
    let lines: Vec<&str> = code.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.starts_with(&head))
        .unwrap_or_else(|| panic!("`{name}` is printed:\n{code}"));
    lines[at - 1].trim().to_string()
}

/// An entry's statements name no codec but its arm's: no other arm is reached
/// from it, and no arm is read off the source.
fn reaches_its_arm_alone(entry: &str, alias: &str, aliases: &[&str]) {
    assert!(
        !entry.contains("src.body()") && !entry.contains("::body(src)"),
        "an entry reads the arm off the source:\n{entry}"
    );
    assert!(
        !entry.contains("match "),
        "an entry chooses among the arms:\n{entry}"
    );
    for other in aliases.iter().filter(|other| **other != alias) {
        assert!(
            !entry.contains(&format!("super::{other}::")),
            "the entry of `{alias}` names the codec of the arm `{other}`:\n{entry}"
        );
    }
}

/// The trait of a codec's source keeps the arm alone, and every accessor beside
/// it is the envelope's, which the source trait requires. Each form implements
/// both, the accessors in the envelope's impl; the parts of the envelope are the
/// parts' fields beside the arm, in their types. A codec with no variant is as
/// it was.
///
/// Turns red where `trait_definition`, `reference_impl`, `impl_for`,
/// `parts_definition` or `parts_impl` of `rust_source.rs` keeps the fields in
/// the source trait.
#[test]
fn a_codec_with_a_variant_presents_its_fields_beside_the_arm_in_a_trait_of_their_own() {
    let code = rust_of("codec_zenoh_request");
    let envelope = item(&code, "pub trait CodecZenohRequestEnvelopeSource {");
    for accessor in [
        "fn header(&self) -> u8;",
        "fn rid(&self) -> u64;",
        "fn keyexpr(&self) -> &impl super::codec_zenoh_wireexpr::CodecZenohWireexprSource;",
        "fn extensions(&self) -> Option<",
    ] {
        assert!(
            envelope.contains(accessor),
            "the envelope does not present `{accessor}`:\n{envelope}"
        );
    }
    assert!(
        !envelope.contains("fn body("),
        "the envelope presents the arm:\n{envelope}"
    );
    let source = item(
        &code,
        "pub trait CodecZenohRequestSource: CodecZenohRequestEnvelopeSource {",
    );
    assert!(
        source.contains("fn body(&self) -> CodecZenohRequestVariantSource<'_, "),
        "the source trait does not present the arm:\n{source}"
    );
    assert!(
        !source.contains("fn header(") && !source.contains("fn rid("),
        "the source trait presents a field beside the arm:\n{source}"
    );
    // The reference, the parts, the owned form and the view each implement both.
    for (generics, form) in [
        ("<T: CodecZenohRequestEnvelopeSource + ?Sized>", "&T"),
        ("<'a>", "CodecZenohRequestParts<'a>"),
        ("<S: CodecZenohRequestStorage>", "CodecZenohRequestOwned<S>"),
        ("<'a>", "CodecZenohRequestView<'a>"),
    ] {
        let fields = item(
            &code,
            &format!("impl{generics} CodecZenohRequestEnvelopeSource for {form} {{"),
        );
        assert!(
            fields.contains("fn rid(&self) -> u64") && !fields.contains("fn body("),
            "the envelope's impl for `{form}` is not the fields:\n{fields}"
        );
    }
    for (generics, form) in [
        ("<T: CodecZenohRequestSource + ?Sized>", "&T"),
        ("<'a>", "CodecZenohRequestParts<'a>"),
        ("<S: CodecZenohRequestStorage>", "CodecZenohRequestOwned<S>"),
        ("<'a>", "CodecZenohRequestView<'a>"),
    ] {
        let arm = item(
            &code,
            &format!("impl{generics} CodecZenohRequestSource for {form} {{"),
        );
        assert!(
            arm.contains("fn body(&self)") && !arm.contains("fn rid("),
            "the source's impl for `{form}` is not the arm alone:\n{arm}"
        );
    }
    let parts = item(&code, "pub struct CodecZenohRequestEnvelopeParts<'a> {");
    for member in [
        "pub header: u8,",
        "pub rid: u64,",
        "pub keyexpr: &'a super::codec_zenoh_wireexpr::CodecZenohWireexprParts<'a>,",
        "pub extensions: Option<",
    ] {
        assert!(
            parts.contains(member),
            "the parts of the envelope do not hold `{member}`:\n{parts}"
        );
    }
    assert!(
        !parts.contains("pub body:"),
        "the parts of the envelope hold the arm:\n{parts}"
    );
    assert!(
        code.contains(
            "impl<'a> CodecZenohRequestEnvelopeSource for CodecZenohRequestEnvelopeParts<'a> {"
        ),
        "the parts of the envelope are no source of it:\n{code}"
    );

    // The parts of an envelope whose fields borrow nothing carry no lifetime,
    // though the parts of the whole value borrow the arm's body.
    let code = rust_of("codec_zenoh_ext_entry");
    assert!(
        code.contains("pub struct CodecZenohExtEntryEnvelopeParts {")
            && code.contains(
                "impl CodecZenohExtEntryEnvelopeSource for CodecZenohExtEntryEnvelopeParts {"
            ),
        "codec_zenoh_ext_entry's envelope parts carry a lifetime they do not use:\n{code}"
    );

    // A codec with no variant has one trait, as it had.
    let code = rust_of("codec_zenoh_wireexpr");
    assert!(
        code.contains("pub trait CodecZenohWireexprSource {") && !code.contains("EnvelopeSource"),
        "a codec with no variant presents an envelope:\n{code}"
    );
}

/// Each arm's entries take the envelope as `src` and the arm's body as `body`,
/// any source of the arm's codec; the default arm's takes the tag it holds. A
/// codec a parent sets a flag of has the entry's `_in` form, and the writer and
/// the count are hidden as `write_source` and `count_source` are.
///
/// Turns red where `arm_entry` of `rust_source.rs` prints another signature.
#[test]
fn each_arm_has_an_entry_that_takes_the_envelope_and_the_arms_body() {
    let code = rust_of("codec_zenoh_request");
    for (alias, source) in [
        ("codec_zenoh_msg_put", "CodecZenohMsgPutSource"),
        ("codec_zenoh_msg_del", "CodecZenohMsgDelSource"),
        ("codec_zenoh_query", "CodecZenohQuerySource"),
    ] {
        let generics = format!(
            "<S: CodecZenohRequestEnvelopeSource + ?Sized, B: super::{alias}::{source} + ?Sized, K: SceSink>"
        );
        for head in [
            format!(
                "    pub fn encode_{alias}{generics}(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {{"
            ),
            format!(
                "    pub fn write_{alias}{generics}(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {{"
            ),
            format!(
                "    pub fn write_{alias}_in{generics}(src: &S, body: &B, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {{"
            ),
            format!(
                "    pub fn count_{alias}<S: CodecZenohRequestEnvelopeSource + ?Sized, B: super::{alias}::{source} + ?Sized>(src: &S, body: &B) -> usize {{"
            ),
        ] {
            assert!(
                code.contains(&head),
                "the entry `{head}` is not printed:\n{code}"
            );
        }
        for hidden in [
            format!("write_{alias}"),
            format!("write_{alias}_in"),
            format!("count_{alias}"),
        ] {
            assert_eq!(
                line_before(&code, &hidden),
                "#[doc(hidden)]",
                "`{hidden}` is not hidden"
            );
        }
        assert_eq!(
            function(&code, &format!("encode_{alias}"))
                .lines()
                .nth(1)
                .map(str::trim),
            Some(format!("Self::write_{alias}(src, body, w)").as_str()),
            "`encode_{alias}` is not its writer behind the encode's guard"
        );
    }
    assert!(
        code.contains(
            "    pub fn encode_default<S: CodecZenohRequestEnvelopeSource + ?Sized, B: super::codec_zenoh_query::CodecZenohQuerySource + ?Sized, K: SceSink>(src: &S, tag: CodecZenohRequestUnknownTag, body: &B, w: &mut K) -> Result<(), K::Error> {"
        ),
        "the default arm's entry does not take its tag:\n{code}"
    );
    assert!(
        code.contains(
            "    pub fn count_default<S: CodecZenohRequestEnvelopeSource + ?Sized, B: super::codec_zenoh_query::CodecZenohQuerySource + ?Sized>(src: &S, tag: CodecZenohRequestUnknownTag, body: &B) -> usize {"
        ),
        "the default arm's count does not take its tag:\n{code}"
    );
    // A codec no parent sets a flag of has no `_in` form.
    let code = rust_of("codec_zenoh_push");
    assert!(
        code.contains(
            "    pub fn write_codec_zenoh_push_body<S: CodecZenohPushEnvelopeSource + ?Sized, B: super::codec_zenoh_push_body::CodecZenohPushBodySource + ?Sized, K: SceSink>(src: &S, body: &B, w: &mut K) -> Result<(), K::Error> {"
        ) && !code.contains("write_codec_zenoh_push_body_in"),
        "codec_zenoh_push's entry is not its writer:\n{code}"
    );
}

const REQUEST_ARMS: [&str; 3] = [
    "codec_zenoh_msg_put",
    "codec_zenoh_msg_del",
    "codec_zenoh_query",
];

/// The request's head reads no arm (docs/adr/0126): each entry calls the one
/// `write_envelope` with the fields read off `src` and writes its arm's body
/// by the arm's codec. `write_source_in` is the text it was.
///
/// Turns red where the `Some(call)` branch of `arm_entry`, or the fixed arm
/// of `write_variant`, of `rust_source.rs` changes.
#[test]
fn an_entry_calls_the_one_head_and_writes_its_arm_by_its_codec_alone() {
    let code = rust_of("codec_zenoh_request");
    assert_eq!(
        code.matches("fn write_envelope<").count(),
        1,
        "the head is printed more than once:\n{code}"
    );
    for (alias, wire) in [
        ("codec_zenoh_msg_put", "CodecZenohMsgPutWire"),
        ("codec_zenoh_msg_del", "CodecZenohMsgDelWire"),
        ("codec_zenoh_query", "CodecZenohQueryWire"),
    ] {
        let entry = function(&code, &format!("write_{alias}_in"));
        for statement in [
            "Self::write_envelope(src.header(), src.rid(), src.keyexpr(), src.extensions(), w, over)?;"
                .to_string(),
            format!("super::{alias}::{wire}::write_source(body, w)?;"),
            "Ok(())".to_string(),
        ] {
            assert!(
                entry.contains(&statement),
                "the entry of `{alias}` does not write `{statement}`:\n{entry}"
            );
        }
        reaches_its_arm_alone(entry, alias, &REQUEST_ARMS);
    }
    // The default arm's entry writes the head and the query: its tag is the
    // query's own header's, which the request's head does not write.
    let entry = function(&code, "write_default_in");
    assert!(
        entry.contains("let _ = tag;")
            && entry
                .contains("super::codec_zenoh_query::CodecZenohQueryWire::write_source(body, w)?;"),
        "the default arm's entry does not write the query:\n{entry}"
    );
    assert!(
        code.contains(REQUEST_WRITE_SOURCE_IN),
        "the request's `write_source_in` changed:\n{code}"
    );
}

const DECLARATION_ARMS: [&str; 9] = [
    "codec_zenoh_decl_kexpr",
    "codec_zenoh_undecl_kexpr",
    "codec_zenoh_decl_subscriber",
    "codec_zenoh_undecl_subscriber",
    "codec_zenoh_decl_queryable",
    "codec_zenoh_undecl_queryable",
    "codec_zenoh_decl_token",
    "codec_zenoh_undecl_token",
    "codec_zenoh_decl_final",
];

/// A declaration's header holds its arm's tag and the inputs some arms say
/// (ADR 0126, "Consequences"), so an entry is the whole encode with the arm
/// fixed: the tag is the arm's value, an input the arm says is read off the
/// entry's body, and one it does not say leaves the header's bit as the value
/// presents it. The default arm's tag is the one it is handed.
///
/// Turns red where `derive_variant_tag`, `measure_arms` or `unmeasured` of
/// `rust_source.rs` reads the arm off the source in an entry.
#[test]
fn an_entry_writes_its_arms_tag_and_the_inputs_its_arm_says() {
    let code = rust_of("codec_zenoh_declaration");
    for (alias, tag, says, said_not) in [
        (
            "codec_zenoh_decl_kexpr",
            "0",
            &["::CodecZenohDeclKexprWire::input_n(body)"][..],
            &["input_z("][..],
        ),
        (
            "codec_zenoh_undecl_subscriber",
            "3",
            &["::CodecZenohUndeclSubscriberWire::input_z(body)"][..],
            &["input_n("][..],
        ),
        (
            "codec_zenoh_decl_queryable",
            "4",
            &[
                "::CodecZenohDeclQueryableWire::input_n(body)",
                "::CodecZenohDeclQueryableWire::input_z(body)",
            ][..],
            &[][..],
        ),
        (
            "codec_zenoh_decl_final",
            "26",
            &[][..],
            &["input_n(", "input_z("][..],
        ),
    ] {
        let entry = function(&code, &format!("write_{alias}_in"));
        assert!(
            entry.contains(&format!("let _d_header_mid: u8 = {tag};")),
            "the entry of `{alias}` does not write its tag {tag}:\n{entry}"
        );
        for read in says {
            assert!(
                entry.contains(read),
                "the entry of `{alias}` does not read `{read}` off its body:\n{entry}"
            );
        }
        for read in said_not {
            assert!(
                !entry.contains(read),
                "the entry of `{alias}` reads `{read}`, which its arm does not say:\n{entry}"
            );
        }
        reaches_its_arm_alone(entry, alias, &DECLARATION_ARMS);
    }
    let entry = function(&code, "write_default_in");
    assert!(
        entry.contains("let _d_header_mid: u8 = tag.get();") && !entry.contains("let _ = tag;"),
        "the default arm's entry does not write the tag it is handed:\n{entry}"
    );
    reaches_its_arm_alone(entry, "codec_zenoh_decl_final", &DECLARATION_ARMS);
    // The encode of a value that holds its arm as a run-time choice still reads
    // it off the source.
    let write = function(&code, "write_source_in");
    assert!(
        write.contains("let _d_header_mid: u8 = src.body().tag();")
            && write.contains("match src.body() {"),
        "the declaration's `write_source_in` no longer reads the arm:\n{write}"
    );

    // The push's header holds its tag too, and nothing an arm says.
    let code = rust_of("codec_zenoh_push");
    let entry = function(&code, "write_codec_zenoh_push_body");
    for statement in [
        "let _d_header_mid: u8 = 29;",
        "let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;",
        "super::codec_zenoh_push_body::CodecZenohPushBodyWire::write_source(body, w)?;",
    ] {
        assert!(
            entry.contains(statement),
            "the push's entry does not write `{statement}`:\n{entry}"
        );
    }
    reaches_its_arm_alone(entry, "codec_zenoh_push_body", &[]);
    assert!(
        function(&code, "write_default").contains("let _d_header_mid: u8 = tag.get();"),
        "the push's default entry does not write its tag:\n{code}"
    );
    assert!(
        code.contains(PUSH_WRITE_SOURCE) && code.contains(PUSH_ENCODE_SOURCE),
        "the push's `write_source` or `encode_source` changed:\n{code}"
    );
}

/// A chain's entry writes its wire from its parts (docs/adr/0058, amendment of
/// 2026-11-25): an arm's entry lowers the envelope and the arm's body into
/// them and calls the one parts writer, so the wire stays one function.
///
/// Turns red where the `lowers_to_parts` branch of `arm_entry` of
/// `rust_source.rs` writes another way.
#[test]
fn an_entry_of_a_codec_written_from_its_parts_lowers_its_arm_into_them() {
    let code = rust_of("codec_zenoh_ext_entry");
    assert_eq!(
        code.matches("fn write_parts_in<").count(),
        1,
        "codec_zenoh_ext_entry has more than one parts writer:\n{code}"
    );
    let arms = [
        "codec_zenoh_ext_unit",
        "codec_zenoh_ext_zint",
        "codec_zenoh_ext_zbuf",
    ];
    for (alias, variant, parts) in [
        (
            "codec_zenoh_ext_unit",
            "CodecZenohExtUnit",
            "CodecZenohExtUnitParts",
        ),
        (
            "codec_zenoh_ext_zint",
            "CodecZenohExtZint",
            "CodecZenohExtZintParts",
        ),
        (
            "codec_zenoh_ext_zbuf",
            "CodecZenohExtZbuf",
            "CodecZenohExtZbufParts",
        ),
    ] {
        let entry = function(&code, &format!("write_{alias}_in"));
        let lowered = format!(
            "Self::write_parts_in(&CodecZenohExtEntryParts {{ header: src.header(), body: CodecZenohExtEntryPartsBody::{variant}(&super::{alias}::{parts}::of(body)) }}, w, over)"
        );
        assert!(
            entry.contains(&lowered),
            "the entry of `{alias}` does not lower its arm into the parts:\n{entry}"
        );
        reaches_its_arm_alone(entry, alias, &arms);
    }
    let entry = function(&code, "write_default_in");
    assert!(
        entry.contains(
            "body: CodecZenohExtEntryPartsBody::Default { tag, body: &super::codec_zenoh_ext_unit::CodecZenohExtUnitParts::of(body) } }, w, over)"
        ),
        "the default arm's entry does not lower its tag and body:\n{entry}"
    );
}

/// A variant read off a peeked byte, whose second arm a build feature holds
/// (docs/adr/0072), and which writes nothing before the body.
const GATED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_gated_entry">
  <sce:import src="codec_default_marker_arm_a.scxml" kind="codec" as="codec_default_marker_arm_a"/>
  <sce:import src="codec_default_marker_arm_b.scxml" kind="codec" as="codec_default_marker_arm_b"/>
  <datamodel>
    <sce:variant tag="peek.kind">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="kind" bit="0" width="2"/>
      </sce:peek-byte>
      <sce:arm value="0x01" type="codec_default_marker_arm_a" default="true"/>
      <sce:arm value="0x02" type="codec_default_marker_arm_b" feature="gated-arm"/>
      <sce:default type="codec_default_marker_arm_a"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

/// The entries of an arm under a build feature are under it, and the others
/// are in every build. A codec whose envelope holds no field presents an empty
/// one, and an entry that reads nothing of `src`, or of the tag it is handed,
/// still takes it.
///
/// Turns red where `arm_entry` of `rust_source.rs` drops `arm.cfg_line` or
/// the marks of the parameters it does not read.
#[test]
fn the_entries_of_an_arm_under_a_feature_are_under_it() {
    let code = rust_of_source("codec_gated_entry", GATED);
    for verb in ["encode_", "write_", "count_"] {
        assert_eq!(
            line_before(&code, &format!("{verb}codec_default_marker_arm_b")),
            "#[cfg(feature = \"gated-arm\")]",
            "`{verb}codec_default_marker_arm_b` is not under its feature"
        );
        for every in ["codec_default_marker_arm_a", "default"] {
            assert!(
                !line_before(&code, &format!("{verb}{every}")).starts_with("#[cfg"),
                "`{verb}{every}`, which every build holds, is under a cfg"
            );
        }
    }
    let entry = function(&code, "write_codec_default_marker_arm_b");
    assert!(
        entry.contains("let _ = src;")
            && entry.contains(
                "super::codec_default_marker_arm_b::CodecDefaultMarkerArmBWire::write_source(body, w)?;"
            ),
        "the gated arm's entry does not write its body alone:\n{entry}"
    );
    let entry = function(&code, "write_default");
    assert!(
        entry.contains("let _ = src;") && entry.contains("let _ = tag;"),
        "the default arm's entry does not take what it does not read:\n{entry}"
    );
    assert!(
        code.contains("pub trait CodecGatedEntryEnvelopeSource {\n}")
            && code.contains("pub struct CodecGatedEntryEnvelopeParts {\n}"),
        "an envelope of no field is not empty:\n{code}"
    );
}

/// A variant whose first arm's codec is imported as `source`: its entries would
/// be `encode_source`, `write_source` and `count_source`, which the codec's wire
/// already has.
const ARM_NAMED_SOURCE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_arm_named_source">
  <sce:import src="codec_variant_session_open.scxml" kind="codec" as="source"/>
  <sce:import src="codec_variant_session_close.scxml" kind="codec" as="codec_variant_session_close"/>
  <datamodel>
    <data id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="msg_id">
      <sce:arm value="0x01" type="source"/>
      <sce:arm value="0x02" type="codec_variant_session_close" default="true"/>
      <sce:default type="codec_variant_session_close"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

/// An arm whose entry would take the name of a function the codec's wire
/// already has is refused by the Rust printer, naming the codec, the arm's
/// import alias and the function, so that its author renames the alias: one
/// impl cannot hold two functions of one name.
///
/// Turns red where `arm_entries` of `rust_source.rs` stops holding each
/// entry's name to the functions `inherent_functions` finds on the wire.
#[test]
fn an_arm_whose_entry_takes_a_name_the_wire_has_is_refused() {
    let refused = match sce_build::compile_forge_with_imports(
        ARM_NAMED_SOURCE,
        DocumentLabel::symmetric("codec_arm_named_source"),
        Language::Rust,
        &resource_dir(),
        &ForgeCompileOptions {
            views: true,
            ..ForgeCompileOptions::default()
        },
    ) {
        Ok(_) => panic!("an arm imported as `source` is not refused"),
        Err(e) => e.to_string(),
    };
    for said in [
        "codec 'codec_arm_named_source'",
        "the entry `encode_source` of the arm imported as `source`",
        "`CodecArmNamedSourceWire::encode_source`",
        "rename the import alias of the arm",
    ] {
        assert!(
            refused.contains(said),
            "the refusal does not say `{said}`:\n{refused}"
        );
    }
}

/// The request's `write_source_in` as it was before the entries were printed.
const REQUEST_WRITE_SOURCE_IN: &str = r#"    pub fn write_source_in<S: CodecZenohRequestSource + ?Sized, K: SceSink>(src: &S, w: &mut K, over: &CodecZenohRequestOverrides) -> Result<(), K::Error> {
        Self::write_envelope(src.header(), src.rid(), src.keyexpr(), src.extensions(), w, over)?;
        match src.body() {
            CodecZenohRequestVariantSource::CodecZenohMsgPut(_b) => super::codec_zenoh_msg_put::CodecZenohMsgPutWire::write_source(_b, w)?,
            CodecZenohRequestVariantSource::CodecZenohMsgDel(_b) => super::codec_zenoh_msg_del::CodecZenohMsgDelWire::write_source(_b, w)?,
            CodecZenohRequestVariantSource::CodecZenohQuery(_b) => super::codec_zenoh_query::CodecZenohQueryWire::write_source(_b, w)?,
            CodecZenohRequestVariantSource::Default { body: _b, .. } => super::codec_zenoh_query::CodecZenohQueryWire::write_source(_b, w)?,
        }
        Ok(())
    }"#;

/// The push's `write_source` and `encode_source` as they were before the
/// entries were printed.
const PUSH_WRITE_SOURCE: &str = r#"    pub fn write_source<S: CodecZenohPushSource + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        let _d_header_mid: u8 = src.body().tag();
        let _c_header: u8 = (src.header() & !0x1F) | _d_header_mid;
        w.write_u8(_c_header)?;
        match src.body() {
            CodecZenohPushVariantSource::CodecZenohPushBody(_b) => super::codec_zenoh_push_body::CodecZenohPushBodyWire::write_source(_b, w)?,
            CodecZenohPushVariantSource::Default { body: _b, .. } => super::codec_zenoh_push_body::CodecZenohPushBodyWire::write_source(_b, w)?,
        }
        Ok(())
    }"#;

const PUSH_ENCODE_SOURCE: &str = r#"    pub fn encode_source<S: CodecZenohPushSource + ?Sized, K: SceSink>(src: &S, w: &mut K) -> Result<(), K::Error> {
        Self::write_source(src, w)
    }"#;
