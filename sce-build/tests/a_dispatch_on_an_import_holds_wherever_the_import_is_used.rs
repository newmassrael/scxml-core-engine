// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0100 §1.2: a `<sce:variant-dispatch>` on an import holds wherever
//! the import is used, an embed, an arm and the `<sce:default>` arm, judged by
//! one validator with the codes the embed has always had. A dispatched flag
//! outside the variant's tag is derived from the arm the body holds; one inside
//! it takes its bits from the tag, and a value of them the body names no arm
//! for is `codec/variant-dispatch-arm-tag-unmatched`; the body it hands them to
//! takes its tag from its caller, and one that reads its own is refused. A backend that does not
//! print a dispatch at an arm refuses it by name; the others print it.

use sce_build::forge::codec_roles::{CodecRoles, Derivation, ElementId};
use sce_build::forge::codec_totality::RefusalKind;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::generator::Language;
use std::path::{Path, PathBuf};

/// A directory of documents for one test, removed when it is dropped.
struct Documents(PathBuf);

impl Documents {
    fn new(tag: &str) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sce_dispatch_at_every_use_{tag}_{}_{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("mkdir");
        for name in [
            "unit",
            "zint",
            "zbuf",
            "reserved",
            "qos",
            "timestamp",
            "node_id",
        ] {
            std::fs::write(dir.join(format!("{name}.scxml")), leaf(name)).expect("write leaf");
        }
        Self(dir)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(format!("{name}.scxml"));
        std::fs::write(&path, text).expect("write document");
        path
    }

    fn dir(&self) -> &Path {
        &self.0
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
       sce:kind="codec" sce:default-endian="little" name="{name}">
  <datamodel><sce:field id="v" sce:type="uint8" sce:byte="0" sce:bit-size="8"/></datamodel>
</scxml>"#
    )
}

/// A variant whose tag its caller supplies, an arm for each encoding unit,
/// zint and zbuf, and `{extra}` spliced among its arms.
fn body_by_enc(extra: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="ext_body_by_enc">
  <sce:import src="unit.scxml" kind="codec" as="unit"/>
  <sce:import src="zint.scxml" kind="codec" as="zint"/>
  <sce:import src="zbuf.scxml" kind="codec" as="zbuf"/>
  <sce:import src="reserved.scxml" kind="codec" as="reserved"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x0" type="unit" default="true"/>
      <sce:arm value="0x1" type="zint"/>
      <sce:arm value="0x2" type="zbuf"/>
      {extra}
    </sce:variant>
  </datamodel>
</scxml>"#
    )
}

/// The extension entry of docs/adr/0100 §1.5 without its refusals: a tag on
/// the whole header with `Z` left out, the unknown identities read by their
/// encoding through `header.enc`, inside the tag, and `{arms}` spliced in.
fn entry(arms: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="push_ext_entry">
  <sce:import src="qos.scxml" kind="codec" as="qos"/>
  <sce:import src="timestamp.scxml" kind="codec" as="timestamp"/>
  <sce:import src="node_id.scxml" kind="codec" as="node_id"/>
  <sce:import src="ext_body_by_enc.scxml" kind="codec" as="unknown_body">
    <sce:variant-dispatch flag="header.enc"/>
  </sce:import>
  <sce:import src="ext_body_by_enc.scxml" kind="codec" as="known_body">
    <sce:variant-dispatch flag="header.enc"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="ext_id" bit="0" width="4"/>
      <sce:flag name="M" bit="4"/>
      <sce:flag name="enc" bit="5" width="2"/>
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:variant tag="header" tag-except="header.Z">
      <sce:arm value="0x21" type="qos" default="true"/>
      <sce:arm value="0x42" type="timestamp"/>
      <sce:arm value="0x33" type="node_id"/>
      {arms}
      <sce:default type="unknown_body"/>
    </sce:variant>
  </datamodel>
</scxml>"#
    )
}

/// A variant on a field of its own, `kind`, whose arm `0x2` and default arm
/// are variants whose tag their caller supplies, dispatched on flags of
/// `hdr`, outside the tag: `{flags}` and the two dispatches spliced in.
fn dispatch_at_arm(flags: &str, at_arm: &str, at_default: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="dispatch_at_arm">
  <sce:import src="unit.scxml" kind="codec" as="unit"/>
  <sce:import src="ext_body_by_enc.scxml" kind="codec" as="body">{at_arm}</sce:import>
  <sce:import src="ext_body_by_enc.scxml" kind="codec" as="fallback">{at_default}</sce:import>
  <datamodel>
    <sce:flags id="hdr" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      {flags}
    </sce:flags>
    <sce:field id="kind" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:variant tag="kind">
      <sce:arm value="0x1" type="unit" default="true"/>
      <sce:arm value="0x2" type="body"/>
      <sce:default type="fallback"/>
    </sce:variant>
  </datamodel>
</scxml>"#
    )
}

const HDR: &str = r#"<sce:flag name="enc" bit="0" width="2"/>
      <sce:flag name="alt" bit="2" width="2"/>"#;
const AT_ARM: &str = r#"<sce:variant-dispatch flag="hdr.enc"/>"#;
const AT_DEFAULT: &str = r#"<sce:variant-dispatch flag="hdr.alt"/>"#;

fn compile(docs: &Documents, name: &str, text: &str, lang: Language) -> Result<(), ForgeError> {
    // Go qualifies every import by its module, so a Go compile names one.
    let options = sce_build::ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    sce_build::compile_forge_with_imports(
        text,
        sce_build::DocumentLabel::symmetric(name),
        lang,
        docs.dir(),
        &options,
    )
    .map(|_| ())
    .map_err(|located| located.error)
}

fn validation(result: Result<(), ForgeError>) -> ValidationError {
    match result {
        Err(ForgeError::Validation(boxed)) => *boxed,
        other => panic!("expected a validation refusal, got {other:?}"),
    }
}

fn refused_by_name(result: Result<(), ForgeError>) -> String {
    match result {
        Err(ForgeError::Generate(boxed)) => match *boxed {
            GenerateError::UnsupportedFeature { detail, .. } => detail,
            other => panic!("expected generate/unsupported-feature, got {other:?}"),
        },
        other => panic!("expected generate/unsupported-feature, got {other:?}"),
    }
}

/// What the backend of `lang` writes for the document `text` named `name`,
/// every file in one text.
fn generated(docs: &Documents, name: &str, text: &str, lang: Language) -> String {
    sce_build::compile_forge_with_imports(
        text,
        sce_build::DocumentLabel::symmetric(name),
        lang,
        docs.dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|located| panic!("{name} generates {lang:?}: {:?}", located.error))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n")
}

fn roles(path: &Path) -> CodecRoles {
    sce_build::codec_roles_file(path, &[], &sce_build::ForgeCompileOptions::default())
        .expect("the codec reads")
        .expect("the document is a codec")
}

fn derived(roles: &CodecRoles, field: &str, flag: &str) -> Vec<Derivation> {
    let id = ElementId::Flag {
        field: field.to_string(),
        flag: flag.to_string(),
    };
    roles
        .derived()
        .find(|(element, _)| **element == id)
        .map(|(_, by)| by.to_vec())
        .unwrap_or_default()
}

#[test]
fn a_dispatch_outside_the_tag_is_derived_from_the_arm_and_the_default() {
    let docs = Documents::new("outside");
    docs.write("ext_body_by_enc", &body_by_enc(""));
    let path = docs.write("dispatch_at_arm", &dispatch_at_arm(HDR, AT_ARM, AT_DEFAULT));
    let roles = roles(&path);
    assert_eq!(
        derived(&roles, "hdr", "enc"),
        vec![Derivation::ParentTag {
            embeds: vec!["<arm 0x2>".to_string()]
        }]
    );
    assert_eq!(
        derived(&roles, "hdr", "alt"),
        vec![Derivation::ParentTag {
            embeds: vec!["<default>".to_string()]
        }]
    );
    assert!(roles.ambiguous().is_empty(), "{:?}", roles.ambiguous());
}

/// A codec whose header flag `K` the arm of its body fills, and which another
/// part of the document reads too: `{root}` on its root, `{import}` beside the
/// dispatch and `{field}`, a byte or nothing, before the body.
fn read_beside_a_dispatch(root: &str, body: &str, import: &str, field: &str) -> String {
    let at = if field.is_empty() { 1 } else { 2 };
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="read_beside_a_dispatch"{root}>
  <sce:import src="{body}.scxml" kind="codec" as="body">
    <sce:variant-dispatch flag="hdr.K"/>{import}
  </sce:import>
  <datamodel>
    <sce:flags id="hdr" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="K" bit="0"/>
      <sce:flag name="W" bit="1"/>
    </sce:flags>
    {field}
    <sce:embed id="held" type="body" sce:byte="{at}"/>
  </datamodel>
</scxml>"#
    )
}

/// docs/adr/0065 §2: the analysis of where an encode refuses reads the flag a
/// body's arm fills as the encode does. A gate that reads the flag beside
/// another, and an input of the body bound to it, are held to the arm, so the
/// encode refuses a value that says otherwise, the document declares it, and
/// one that does not is refused.
#[test]
fn what_reads_a_dispatched_flag_is_held_to_the_arm_that_fills_it() {
    let docs = Documents::new("held");
    let arms = r#"<sce:variant>
      <sce:arm value="0x0" type="unit" default="true"/>
      <sce:arm value="0x1" type="zint"/>
    </sce:variant>"#;
    let body = |name: &str, inputs: &str, field: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="{name}">
  <sce:import src="unit.scxml" kind="codec" as="unit"/>
  <sce:import src="zint.scxml" kind="codec" as="zint"/>
  {inputs}
  <datamodel>{field}{arms}</datamodel>
</scxml>"#
        )
    };
    docs.write("two_arms", &body("two_arms", "", ""));
    docs.write(
        "says_t",
        &body(
            "says_t",
            r#"<sce:flag-inputs><sce:flag-input name="T" width="1"/></sce:flag-inputs>"#,
            r#"<sce:field id="extra" sce:type="uint8" sce:byte="0" sce:bit-size="8"
                 sce:present-if="T"/>"#,
        ),
    );
    let gate = r#"<sce:field id="opt" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="hdr.K || hdr.W"/>"#;
    let bind = r#"<sce:flag-bind input="T" source="hdr.K"/>"#;
    for (held, import, field, element) in
        [("two_arms", "", gate, "opt"), ("says_t", bind, "", "held")]
    {
        let declared = r#" sce:encode-may-fail="true""#;
        let text = read_beside_a_dispatch(declared, held, import, field);
        let path = docs.write("read_beside_a_dispatch", &text);
        let (_, totality) =
            sce_build::codec_totality_file(&path, &[], &sce_build::ForgeCompileOptions::default())
                .unwrap_or_else(|e| panic!("{held} reads: {e:?}"))
                .expect("the document is a codec");
        assert!(
            totality.refuses(RefusalKind::PresentIfMismatch, element),
            "{held}: {:?}",
            totality.refusals()
        );
        let code = generated(&docs, "read_beside_a_dispatch", &text, Language::Rust);
        assert!(code.contains("PresentIfMismatch"), "{held}: {code}");

        let text = read_beside_a_dispatch("", held, import, field);
        let undeclared = compile(&docs, "read_beside_a_dispatch", &text, Language::Rust)
            .expect_err("a refusal the document does not declare");
        let diagnostic = &undeclared.to_diagnostics()[0];
        assert_eq!(
            diagnostic.code,
            DiagnosticCode::CodecUndeclaredEncodeRefusal,
            "{held}: {}",
            diagnostic.message
        );
    }
}

#[test]
fn a_backend_that_does_not_print_a_dispatch_at_an_arm_refuses_it_by_name() {
    let docs = Documents::new("by_name");
    docs.write("ext_body_by_enc", &body_by_enc(""));
    let text = dispatch_at_arm(HDR, AT_ARM, AT_DEFAULT);
    let detail = refused_by_name(compile(&docs, "dispatch_at_arm", &text, Language::Swift));
    assert!(
        detail.contains("the arm value=0x2, whose import 'body' carries a <sce:variant-dispatch>"),
        "Swift: {detail}"
    );
    // Go prints it, from the codec's plan.
    if let Err(refused) = compile(&docs, "dispatch_at_arm", &text, Language::Go) {
        panic!("Go prints a dispatch at an arm: {refused:?}");
    }
    // A body whose tag its caller supplies, at an arm with no dispatch: the
    // body's default="true" arm is the one its decode is handed.
    let text = dispatch_at_arm(HDR, "", "");
    let detail = refused_by_name(compile(&docs, "dispatch_at_arm", &text, Language::Swift));
    assert!(
        detail.contains(
            "the arm value=0x2, whose body 'body' is a variant whose tag its caller supplies"
        ),
        "{detail}"
    );
}

/// The Python text of the tree's fixture `name`, every file of it.
fn python(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/resources")
        .join(format!("{name}.scxml"));
    let output = sce_build::compile_forge_file(
        &path,
        Language::Python,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| panic!("Python prints {name}: {:?}", refused.error));
    output
        .files
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn python_prints_a_dispatch_at_an_arm_and_at_the_default_arm() {
    let text = python("codec_variant_dispatch_at_arm");
    // The decode hands the body at the arm 0x2 and at the default arm the
    // bits of header.enc it read.
    assert_eq!(
        text.matches("_arm = CodecVariantTagExceptByEnc.decode(cursor, ((f_header >> 4) & 0x3))")
            .count(),
        2,
        "{text}"
    );
    // The encode fills enc from the arm the body holds where the value holds
    // the arm 0x2 or the default arm, refuses a tag the flag has no bits for
    // before it folds it in, and leaves the value's bits where it holds the arm
    // 0x1.
    assert!(
        text.contains("_p_header_enc |= sce_codec_variant_tag_except_by_enc.tag(_v_body)\n"),
        "{text}"
    );
    assert!(
        text.contains("_p_header_enc |= sce_codec_variant_tag_except_by_enc.tag(_v_body.body)\n"),
        "{text}"
    );
    assert!(
        text.contains(
            "if isinstance(_v_body, sce_codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc) \
             or isinstance(_v_body, CodecVariantDispatchAtArmDefault):\n        \
             if _p_header_enc > 0x3:\n            \
             raise LengthOutOfRange(\"header.enc\")\n"
        ),
        "{text}"
    );
    // The flag lies outside the tag, so the default arm holds no checked pair.
    assert!(!text.contains("DefaultPair"), "{text}");
}

/// The C++ backend prints a dispatch at an arm and at the default arm outside
/// the tag: the decode hands each body the bits of its flag, or the tag of the
/// body's `default="true"` arm where the import declares no dispatch, as an
/// embed's is handed; the encode fills each flag from the arm the body holds,
/// only where the value holds the arm that dispatches it.
#[test]
fn the_cpp_backend_hands_a_body_at_an_arm_its_bits_and_derives_them_from_its_arm() {
    let docs = Documents::new("cpp_outside");
    docs.write("ext_body_by_enc", &body_by_enc(""));
    let code = generated(
        &docs,
        "dispatch_at_arm",
        &dispatch_at_arm(HDR, AT_ARM, AT_DEFAULT),
        Language::Cpp,
    );
    let decode = "::SCE::Generated::ExtBodyByEnc::ExtBodyByEnc::decode(cursor, ";
    for bits in [
        "static_cast<std::uint8_t>((hdr >> 0) & 0x3)",
        "static_cast<std::uint8_t>((hdr >> 2) & 0x3)",
    ] {
        assert!(
            code.contains(&format!("{decode}{bits});")),
            "{bits}:\n{code}"
        );
    }
    for said in [
        "        bool _p_hdr_enc_said = false;\n",
        "        bool _p_hdr_alt_said = false;\n",
        "        if (_p_hdr_enc_said) {\n",
        "        if (_p_hdr_alt_said) {\n",
    ] {
        assert!(code.contains(said), "{said}:\n{code}");
    }
    // No dispatch: the tag of the body's default="true" arm, 0x0.
    let code = generated(
        &docs,
        "dispatch_at_arm",
        &dispatch_at_arm(HDR, "", ""),
        Language::Cpp,
    );
    assert!(
        code.contains(&format!("{decode}static_cast<std::uint8_t>(0x0));")),
        "{code}"
    );
}

#[test]
fn every_use_is_judged_with_the_codes_of_an_embed() {
    let docs = Documents::new("codes");
    docs.write("ext_body_by_enc", &body_by_enc(""));
    let at = |flags: &str, at_arm: &str, at_default: &str| {
        validation(compile(
            &docs,
            "dispatch_at_arm",
            &dispatch_at_arm(flags, at_arm, at_default),
            Language::Rust,
        ))
    };

    match at(HDR, r#"<sce:variant-dispatch flag="hdr.X"/>"#, AT_DEFAULT) {
        ValidationError::CodecVariantDispatchFlagNotResolved {
            embedded_alias,
            candidates,
            ..
        } => {
            assert_eq!(embedded_alias, "body");
            assert_eq!(
                candidates,
                vec!["hdr.enc".to_string(), "hdr.alt".to_string()]
            );
        }
        other => panic!("expected codec/variant-dispatch-flag-not-resolved, got {other:?}"),
    }

    let valued = r#"<sce:flag name="enc" bit="0" width="2" value="1"/>
      <sce:flag name="alt" bit="2" width="2"/>"#;
    match at(valued, AT_ARM, AT_DEFAULT) {
        ValidationError::CodecVariantDispatchFlagHasStaticValue { flag, .. } => {
            assert_eq!(flag, "enc");
        }
        other => panic!("expected codec/variant-dispatch-flag-has-static-value, got {other:?}"),
    }

    let narrow = r#"<sce:flag name="enc" bit="0" width="2"/>
      <sce:flag name="alt" bit="2" width="1"/>"#;
    match at(narrow, AT_ARM, AT_DEFAULT) {
        ValidationError::CodecVariantDispatchBitWidthMismatch {
            embedded_alias,
            flag_width,
            arm_count,
            ..
        } => {
            assert_eq!(embedded_alias, "fallback");
            assert_eq!((flag_width, arm_count), (1, 3));
        }
        other => panic!("expected codec/variant-dispatch-bit-width-mismatch, got {other:?}"),
    }
}

#[test]
fn a_caller_tag_body_with_neither_dispatch_nor_default_arm_is_refused_at_an_arm() {
    let docs = Documents::new("no_default");
    docs.write(
        "ext_body_by_enc",
        &body_by_enc("").replace(r#" default="true""#, ""),
    );
    match validation(compile(
        &docs,
        "dispatch_at_arm",
        &dispatch_at_arm(HDR, "", AT_DEFAULT),
        Language::Rust,
    )) {
        ValidationError::CodecVariantDispatchArmsNotDistinguishableWithoutDefault {
            parent_codec,
            embedded_alias,
            embedded_codec,
        } => {
            assert_eq!(parent_codec, "dispatch_at_arm");
            assert_eq!(embedded_alias, "body");
            assert_eq!(embedded_codec, "ext_body_by_enc");
        }
        other => panic!(
            "expected codec/variant-dispatch-arms-not-distinguishable-without-default, got \
             {other:?}"
        ),
    }
}

/// A body whose tag its caller supplies, at an arm and at the default arm with
/// no dispatch, is handed the tag of its `default="true"` arm, as an embed of
/// it is.
#[test]
fn a_caller_tag_body_at_an_arm_with_no_dispatch_is_handed_its_default_arm_s_tag() {
    let docs = Documents::new("no_dispatch");
    docs.write("ext_body_by_enc", &body_by_enc(""));
    let code = generated(
        &docs,
        "dispatch_at_arm",
        &dispatch_at_arm(HDR, "", ""),
        Language::Rust,
    );
    assert!(code.contains(", 0x0u8)"), "{code}");
}

#[test]
fn a_dispatch_inside_the_tag_at_the_default_names_every_encoding_it_is_handed() {
    let docs = Documents::new("inside_default");
    docs.write("ext_body_by_enc", &body_by_enc(""));
    match validation(compile(&docs, "push_ext_entry", &entry(""), Language::Rust)) {
        ValidationError::CodecVariantDispatchArmTagUnmatched {
            arm_value,
            embedded_alias,
            embedded_codec,
            flag,
            value,
            named,
            ..
        } => {
            assert_eq!(arm_value, None, "the default arm");
            assert_eq!(embedded_alias, "unknown_body");
            assert_eq!(embedded_codec, "ext_body_by_enc");
            assert_eq!(flag, "enc");
            assert_eq!(value, 3, "the reserved encoding reaches the default arm");
            assert_eq!(named, vec![0, 1, 2]);
        }
        other => panic!("expected codec/variant-dispatch-arm-tag-unmatched, got {other:?}"),
    }

    // A body with an arm for the fourth encoding is matched: the dispatch is
    // the tag's, and the roles derive enc from the tag alone.
    docs.write(
        "ext_body_by_enc",
        &body_by_enc(r#"<sce:arm value="0x3" type="reserved"/>"#),
    );
    let path = docs.write("push_ext_entry", &entry(""));
    let roles = roles(&path);
    assert_eq!(
        derived(&roles, "header", "enc"),
        vec![Derivation::VariantTag {
            default_arm_presents: true
        }],
        "a dispatch inside the tag is not a second derivation"
    );
    assert!(roles.ambiguous().is_empty(), "{:?}", roles.ambiguous());
    // A backend that does not print identity dispatch refuses the tag that
    // leaves flags out by name; the C++ backend prints it.
    let detail = refused_by_name(compile(
        &docs,
        "push_ext_entry",
        &entry(""),
        Language::Swift,
    ));
    assert!(
        detail.contains(r#"a <sce:variant tag="header" tag-except="header.Z">"#),
        "{detail}"
    );
    generated(&docs, "push_ext_entry", &entry(""), Language::Cpp);

    // A body with a catch-all takes the value no arm names: the validators
    // pass it, and the backend's refusal by name is what is left.
    docs.write(
        "ext_body_by_enc",
        &body_by_enc(r#"<sce:default type="reserved"/>"#),
    );
    let detail = refused_by_name(compile(
        &docs,
        "push_ext_entry",
        &entry(""),
        Language::Swift,
    ));
    assert!(detail.contains("tag-except"), "{detail}");
    generated(&docs, "push_ext_entry", &entry(""), Language::Cpp);
}

#[test]
fn a_dispatch_inside_the_tag_at_a_known_arm_names_an_arm_of_its_body() {
    let docs = Documents::new("inside_arm");
    docs.write(
        "ext_body_by_enc",
        &body_by_enc(r#"<sce:arm value="0x3" type="reserved"/>"#),
    );
    // 0x62: identity 2, encoding 3, no Z: the known arm hands its body 3.
    let arm = r#"<sce:arm value="0x62" type="known_body"/>"#;
    let path = docs.write("push_ext_entry", &entry(arm));
    assert_eq!(
        derived(&roles(&path), "header", "enc"),
        vec![Derivation::VariantTag {
            default_arm_presents: true
        }]
    );

    let docs = Documents::new("inside_arm_unmatched");
    docs.write("ext_body_by_enc", &body_by_enc(""));
    match validation(compile(
        &docs,
        "push_ext_entry",
        &entry(arm),
        Language::Rust,
    )) {
        ValidationError::CodecVariantDispatchArmTagUnmatched {
            arm_value,
            embedded_alias,
            value,
            ..
        } => {
            assert_eq!(arm_value, Some(0x62));
            assert_eq!(embedded_alias, "known_body");
            assert_eq!(value, 3);
        }
        other => panic!("expected codec/variant-dispatch-arm-tag-unmatched, got {other:?}"),
    }
}

/// The body of [`body_by_enc`] with a catch-all, whose variant reads `tag`, a
/// tag of its own, from `own`, the element before it.
fn body_by_own_tag(own: &str, tag: &str) -> String {
    let body = body_by_enc(r#"<sce:default type="reserved"/>"#);
    let tagged = body.replace(
        "<sce:variant>",
        &format!(r#"{own}<sce:variant tag="{tag}">"#),
    );
    assert_ne!(tagged, body, "the body's variant is written here");
    tagged
}

/// A tag that is a whole field of the body, and one that is a flag of a field.
const OWN_TAGS: [(&str, &str); 2] = [
    (
        r#"<sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#,
        "kind",
    ),
    (
        r#"<sce:flags id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="enc" bit="0" width="2"/>
    </sce:flags>"#,
        "kind.enc",
    ),
];

/// A flag inside the tag picks the arm of a body whose tag its caller supplies.
/// One that reads a tag of its own is refused there on every lane: at a known
/// arm, which holds the one arm of its body the bits name, the body's tag would
/// be read as that arm's first byte, and at the default arm the frame would
/// hold two tags that can disagree. The refusal names the import, the flag, the
/// use and the body's tag, a field, a flag of one or a byte it peeks.
///
/// Turns red where `validate_cross_codec_variant_dispatch` lets such a body
/// through at a known arm or at the default arm, or reads it after a body with a
/// catch-all is passed, and where a lane answers before it.
#[test]
fn a_dispatch_inside_the_tag_is_of_a_body_whose_tag_its_caller_supplies() {
    let refused = |docs: &Documents, text: &str, at: &str, own_tag: &str| {
        for &lang in Language::ALL {
            match validation(compile(docs, "push_ext_entry", text, lang)) {
                ValidationError::AttributeRuleViolated {
                    element,
                    attr,
                    value,
                    rule,
                } => {
                    assert_eq!(
                        (attr.as_str(), value.as_str()),
                        ("flag", "header.enc"),
                        "{lang:?}"
                    );
                    assert!(
                        element.starts_with("<sce:variant-dispatch> of the import '"),
                        "{lang:?}: {element}"
                    );
                    assert!(
                        rule.contains(
                            "a flag outside the tag 'header' of the codec 'push_ext_entry'"
                        ) && rule.contains(&format!("at {at} that tag"))
                            && rule.ends_with(&format!("reads a tag of its own, '{own_tag}'")),
                        "{lang:?}: {rule}"
                    );
                }
                other => panic!("{lang:?}: expected the dispatch refused, got {other:?}"),
            }
        }
    };
    let known = entry(r#"<sce:arm value="0x62" type="known_body"/>"#);
    let docs = Documents::new("own_tag_inside");
    for (own, tag) in OWN_TAGS {
        docs.write("ext_body_by_enc", &body_by_own_tag(own, tag));
        refused(&docs, &known, "<arm 0x62>", tag);
        refused(&docs, &entry(""), "<default>", tag);
    }

    // The byte a body peeks is its own tag too.
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources");
    let peeked = "codec_variant_default_marker";
    for name in [
        peeked,
        "codec_default_marker_arm_a",
        "codec_default_marker_arm_b",
    ] {
        let text = std::fs::read_to_string(resources.join(format!("{name}.scxml")))
            .unwrap_or_else(|e| panic!("read {name}: {e}"));
        docs.write(name, &text);
    }
    let text = known.replace("ext_body_by_enc", peeked);
    refused(&docs, &text, "<arm 0x62>", "peek.kind");
}

/// A body that reads a tag of its own is dispatched on a flag outside the tag
/// as one whose caller supplies it, and is held inside the tag with no dispatch.
///
/// Turns red where `validate_cross_codec_variant_dispatch` refuses a body that
/// reads its own tag at a use whose flag the tag does not cover.
#[test]
fn a_body_that_reads_its_own_tag_is_dispatched_outside_the_tag_alone() {
    let docs = Documents::new("own_tag_outside");
    let undispatched = entry("").replace(r#"<sce:variant-dispatch flag="header.enc"/>"#, "");
    for (own, tag) in OWN_TAGS {
        docs.write("ext_body_by_enc", &body_by_own_tag(own, tag));
        for (name, text) in [
            ("dispatch_at_arm", &dispatch_at_arm(HDR, AT_ARM, AT_DEFAULT)),
            ("push_ext_entry", &undispatched),
        ] {
            for &lang in Language::ALL {
                match lang {
                    Language::Swift => {
                        refused_by_name(compile(&docs, name, text, lang));
                    }
                    Language::Rust
                    | Language::Cpp
                    | Language::C11
                    | Language::Go
                    | Language::Kotlin
                    | Language::Python => compile(&docs, name, text, lang)
                        .unwrap_or_else(|e| panic!("{name} by '{tag}' on {lang:?}: {e:?}")),
                }
            }
        }
    }
}

/// An arm of a body whose tag its caller supplies lies inside the flag that
/// caller dispatches it on: no frame reaches an arm past it, whose tag the
/// encode would write as the low bits of another's. The arm is refused at an
/// embed, an arm and the default arm, outside the tag and inside it, on every
/// lane, whatever else the body names.
///
/// Turns red where `validate_cross_codec_variant_dispatch` holds the refusals
/// of such a body to the flag and not its arms, or holds them at some of its
/// uses, and where a lane answers before it.
#[test]
fn an_arm_of_a_body_lies_inside_the_flag_its_caller_dispatches_it_on() {
    let docs = Documents::new("arm_past_the_flag");
    docs.write(
        "ext_body_by_enc",
        &body_by_enc(r#"<sce:arm value="0x05" type="reserved"/>"#),
    );
    docs.write(
        "two_arms",
        &body_by_enc("")
            .replace("ext_body_by_enc", "two_arms")
            .replace(r#"<sce:arm value="0x1" type="zint"/>"#, ""),
    );
    let alone = |at_arm: &str, at_default: &str| dispatch_at_arm(HDR, at_arm, at_default);
    let known = entry(r#"<sce:arm value="0x62" type="known_body"/>"#).replace(
        r#"<sce:default type="unknown_body"/>"#,
        r#"<sce:default type="qos"/>"#,
    );
    let uses: [(&str, String, &str, &str); 5] = [
        (
            "read_beside_a_dispatch",
            read_beside_a_dispatch("", "two_arms", "", ""),
            "0x2",
            "1 bits of the flag 'hdr.K'",
        ),
        (
            "dispatch_at_arm",
            alone(AT_ARM, ""),
            "0x05",
            "2 bits of the flag 'hdr.enc'",
        ),
        (
            "dispatch_at_arm",
            alone("", AT_DEFAULT),
            "0x05",
            "2 bits of the flag 'hdr.alt'",
        ),
        (
            "push_ext_entry",
            known,
            "0x05",
            "2 bits of the flag 'header.enc'",
        ),
        (
            "push_ext_entry",
            entry(""),
            "0x05",
            "2 bits of the flag 'header.enc'",
        ),
    ];
    for (name, text, arm, flag) in &uses {
        for &lang in Language::ALL {
            match validation(compile(&docs, name, text, lang)) {
                ValidationError::AttributeRuleViolated {
                    element,
                    attr,
                    value,
                    rule,
                } => {
                    assert_eq!((attr.as_str(), value.as_str()), ("value", *arm), "{lang:?}");
                    assert!(
                        element.starts_with(&format!("<sce:arm value=\"{arm}\"> of '")),
                        "{lang:?}: {element}"
                    );
                    assert!(
                        rule.contains(&format!("a value inside the {flag} the codec '{name}'")),
                        "{lang:?}: {rule}"
                    );
                }
                other => panic!("{name} on {lang:?}: expected the arm refused, got {other:?}"),
            }
        }
    }

    // A body that reads its own tag loses none of an arm's bits: the flag
    // beside it holds the low ones, and the frame holds the tag.
    let (own, tag) = OWN_TAGS[0];
    docs.write(
        "ext_body_by_enc",
        &body_by_own_tag(own, tag).replace(
            "<sce:default",
            r#"<sce:arm value="0x05" type="reserved"/><sce:default"#,
        ),
    );
    let text = alone(AT_ARM, AT_DEFAULT);
    compile(&docs, "dispatch_at_arm", &text, Language::Rust)
        .unwrap_or_else(|e| panic!("an arm the body's own tag names: {e:?}"));
}

/// The Kotlin file the document `name` of the tree's resources generates, the
/// one that declares its data class.
fn kotlin_resource(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/resources")
        .join(format!("{name}.scxml"));
    let output = sce_build::compile_forge_file(
        &path,
        Language::Kotlin,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| panic!("{name} generates on Kotlin: {:?}", refused.error));
    output
        .files
        .into_iter()
        .find(|(file, _)| file.ends_with(".kt"))
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{name} generates no Kotlin file"))
}

/// Whether `text`, the Kotlin file of `name`, holds each of `needles`.
fn holds(name: &str, text: &str, needles: &[&str]) {
    for needle in needles {
        assert!(
            text.contains(needle),
            "{name}: the file holds `{needle}`:\n{text}"
        );
    }
}

/// Kotlin prints a dispatch outside the tag at an arm and at the default arm:
/// the decode hands each body the flag's bits it read, and the encode fills the
/// flag from the arm the body holds, read as an embedded body's is, where the
/// value holds a dispatching arm, and leaves it the value's where it holds
/// another. A document of the same shape generates.
///
/// Turns red where `arm_caller_tag_arg_decode` hands a Kotlin arm no tag, where
/// `kotlin_source::encode_source` reads no `arm_dispatches` for a flag a
/// `ParentTag` derives, or folds it where the value holds an arm that does
/// not dispatch it, or where `prints_identity_dispatch` refuses Kotlin.
#[test]
fn kotlin_prints_a_dispatch_outside_the_tag_at_an_arm_and_the_default() {
    let name = "codec_variant_dispatch_at_arm";
    let text = kotlin_resource(name);
    holds(
        name,
        &text,
        &[
            "CodecVariantTagExceptByEnc.decode(cursor, (((header.toInt() shr 4) and 0x3).toUByte()))",
            "var _p_header_enc: ULong = 0x0uL\n",
            "when (val _b = _r_body) {\n",
            "is CodecVariantDispatchAtArmVariant.CodecVariantTagExceptByEnc -> _p_header_enc = \
             _p_header_enc or when (val _v = _b.body.body) {\n",
            "is CodecVariantDispatchAtArmVariant.Default -> _p_header_enc = _p_header_enc or \
             when (val _v = _b.body.body) {\n",
            "is CodecVariantTagExceptByEncVariant.CodecVariantTagExceptQos -> 0x1uL\n",
            "is CodecVariantTagExceptByEncVariant.Default -> _v.tag.wide\n",
            "else -> {}\n",
            "if (_r_body is CodecVariantDispatchAtArmVariant.CodecVariantTagExceptByEnc || \
             _r_body is CodecVariantDispatchAtArmVariant.Default) {\n                \
             if (_p_header_enc > 0x3uL) {\n                    \
             return CodecError.LengthOutOfRange\n                }\n",
        ],
    );
    assert_eq!(
        text.matches("(((header.toInt() shr 4) and 0x3).toUByte())")
            .count(),
        2,
        "the arm and the default arm are each handed the bits:\n{text}"
    );
    // The default arm holds its tag beside its body: the flag is no bit of
    // the tag, so nothing holds the two to each other.
    assert!(
        !text.contains("class Default private constructor"),
        "{name}: a dispatch outside the tag holds no pair:\n{text}"
    );

    let docs = Documents::new("kotlin_outside");
    docs.write("ext_body_by_enc", &body_by_enc(""));
    let text = dispatch_at_arm(HDR, AT_ARM, AT_DEFAULT);
    if let Err(error) = compile(&docs, "dispatch_at_arm", &text, Language::Kotlin) {
        panic!("Kotlin prints a dispatch at an arm: {error:?}");
    }
}

/// Kotlin prints a dispatch inside the tag: the default arm holds its tag and
/// its body as one pair, made only by a factory that holds the body's arm to
/// the one the tag's bits name, and the decode makes it there; a known arm
/// whose tag names an arm of its body holds that one arm, read and written by
/// its codec.
///
/// Turns red where `kotlin_source::default_pair_declaration` is not printed
/// or tests other bits than the dispatched flag's, or masks the tag the body's
/// catch-all holds, where the template's decode makes the catch-all by its
/// constructor, or where the printer or the template reads a known arm's own
/// import in place of `Arm::held`.
#[test]
fn kotlin_prints_a_dispatch_inside_the_tag_as_a_pair_and_one_inner_arm() {
    let name = "codec_variant_tag_except";
    let text = kotlin_resource(name);
    holds(
        name,
        &text,
        &[
            "class Default private constructor(val tag: CodecVariantTagExceptUnknownTag, \
             val body: com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource) \
             : CodecVariantTagExceptVariant() {\n",
            "fun of(tag: CodecVariantTagExceptUnknownTag, body: \
             com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncSource): \
             Default? {\n",
            "val named = (tag.wide shr 5) and 0x3uL\n",
            "val held = when (val _v = body.body) {\n",
            "is com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEncVariant.Default \
             -> _v.tag.wide\n",
            "return if (held == named) Default(tag, body) else null\n",
            "CodecVariantTagExceptVariant.Default.of(tag = \
             CodecVariantTagExceptUnknownTag.of((header.toInt() and 0x7F).toUByte())",
            "com.sce.generated.codec_variant_tag_except_by_enc.CodecVariantTagExceptByEnc.decode(cursor, \
             (((header.toInt() shr 5) and 0x3).toUByte()))",
            "import com.sce.generated.codec_variant_tag_except_unit.*\n",
            "data class CodecVariantTagExceptByEnc(val body: \
             com.sce.generated.codec_variant_tag_except_unit.CodecVariantTagExceptUnitSource) \
             : CodecVariantTagExceptVariant()\n",
            "com.sce.generated.codec_variant_tag_except_unit.CodecVariantTagExceptUnit.decode(cursor)",
            "is CodecVariantTagExceptVariant.CodecVariantTagExceptByEnc -> \
             CodecVariantTagExceptUnit.encodeSource(_b.body, w)",
        ],
    );
    assert!(
        !text.contains("data class Default("),
        "{name}: the catch-all is the pair, not a data class:\n{text}"
    );
}

/// The C11 header the resource `name` of the tree's fixtures generates.
fn c11_resource_header(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/resources")
        .join(format!("{name}.scxml"));
    sce_build::compile_forge_file(
        &path,
        Language::C11,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| panic!("{name} generates on C11: {:?}", refused.error))
    .files
    .into_iter()
    .find(|(file, _)| *file == format!("{name}.h"))
    .map(|(_, text)| text)
    .unwrap_or_else(|| panic!("{name} generates `{name}.h` on C11"))
}

/// C11 prints a dispatch outside the tag at an arm and at the default arm as
/// an embed's: the decode hands each body the flag's bits, and the encode
/// fills the flag from the arm the body holds, only where the value holds a
/// dispatching arm, so the arm 0x1 keeps the value's own bits.
///
/// Turns red where `render_codec` stops handing an arm's caller-tag body its
/// tag on C11 (`arm_caller_tag_arg_decode`), or where
/// `c11_source::arm_dispatch_tag` stops reading the arm's body or setting
/// what guards the flag's fold.
#[test]
fn c11_prints_a_dispatch_outside_the_tag_at_an_arm_and_the_default() {
    let name = "codec_variant_dispatch_at_arm";
    let text = c11_resource_header(name);
    holds(
        name,
        &text,
        &[
            "codec_variant_tag_except_by_enc_decode(cursor, \
             &out->body.arm.codec_variant_tag_except_by_enc, (uint8_t)((out->header >> 4) & 0x3));",
            "codec_variant_tag_except_by_enc_decode(cursor, &out->body.arm.default_body, \
             (uint8_t)((out->header >> 4) & 0x3));",
            "    bool _a_header_enc = false;\n",
            "const codec_variant_tag_except_by_enc_body_ref_t _v = \
             _e_body.arm.codec_variant_tag_except_by_enc.table->body(\
             _e_body.arm.codec_variant_tag_except_by_enc.ctx);",
            "const codec_variant_tag_except_by_enc_body_ref_t _v = \
             _e_body.arm.default_body.table->body(_e_body.arm.default_body.ctx);",
            "_a_header_enc = true;",
            "    if (_a_header_enc) {\n",
        ],
    );
}

/// C11 prints a dispatch inside the tag: the default arm's tag and body are
/// made together by one function that refuses a body whose arm the tag's
/// encoding does not name, and the value's check holds the value's own pair to
/// it; the known arm 0x04, whose encoding is 0, holds the one inner arm its
/// tag names, the unit body, and is decoded and written as it.
///
/// Turns red where `c11_source::default_arm_maker` drops the comparison of
/// the body's arm with the tag's bits or masks the tag the body's catch-all
/// holds, where `check_value` stops calling it,
/// or where `Arms::of` names an arm's codec by its own import and not the
/// one it holds (`Arm::held`).
#[test]
fn c11_prints_a_dispatch_inside_the_tag_as_a_checked_pair_and_an_inner_arm() {
    let name = "codec_variant_tag_except";
    let text = c11_resource_header(name);
    holds(
        name,
        &text,
        &[
            "static inline sce_forge_codec_status_t codec_variant_tag_except_default_arm_make(\
             codec_variant_tag_except_body_ref_t *out, uint8_t tag, \
             codec_variant_tag_except_by_enc_source_ref_t body) {",
            "            _said |= (uint64_t)_v.default_tag;\n",
            "    if (_said != (((uint64_t)tag >> 5) & 0x3ull)) {\n        \
             return SCE_FORGE_CODEC_INCONSISTENT_SOURCE;",
            "SCE_FORGE_TRY_WRITE(codec_variant_tag_except_default_arm_make(&_pair, \
             self->body.default_tag, _held));",
            "codec_variant_tag_except_unit_t codec_variant_tag_except_by_enc;",
            "codec_variant_tag_except_unit_decode(cursor, \
             &out->body.arm.codec_variant_tag_except_by_enc);",
            "codec_variant_tag_except_unit_source_ref_t codec_variant_tag_except_by_enc;",
            "codec_variant_tag_except_by_enc_decode(cursor, &out->body.arm.default_body, \
             (uint8_t)((out->header >> 5) & 0x3));",
            "switch ((uint8_t)(out->header & 0x7F)) {",
        ],
    );
    // The tag's bits are the tag's: no flag inside it is filled from a body.
    assert!(!text.contains("bool _a_header_enc"), "{text}");
}

/// A codec named by a path relative to the working directory holds the known
/// arm's inner codec at the file its body imports: the held import is read
/// against the codec's own directory as every import is, so the relative
/// directory is not joined to itself (`tests/forge/resources/tests/...`).
/// The path is from the crate, the directory cargo runs a test in.
///
/// Turns red where `known_arm_imports` names the held import by the path
/// it resolved (`path`) in place of that path read from `base_dir`.
#[test]
fn a_known_arm_s_inner_codec_is_held_where_the_codec_is_named_by_a_relative_path() {
    let name = "codec_variant_tag_except";
    let relative = PathBuf::from(format!("../tests/forge/resources/{name}.scxml"));
    assert!(
        relative.is_relative() && relative.exists(),
        "{relative:?} from the crate"
    );
    for language in [Language::Kotlin, Language::C11] {
        let output = sce_build::compile_forge_file(
            &relative,
            language,
            &[],
            &sce_build::ForgeCompileOptions::default(),
        )
        .unwrap_or_else(|refused| {
            panic!(
                "{name} generates on {language:?} by a relative path: {:?}",
                refused.error
            )
        });
        assert!(
            !output.files.is_empty(),
            "{name} on {language:?} writes a file"
        );
    }
    let header = c11_resource_header(name);
    let by_relative = sce_build::compile_forge_file(
        &relative,
        Language::C11,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("the C11 header by a relative path")
    .files
    .into_iter()
    .find(|(file, _)| *file == format!("{name}.h"))
    .map(|(_, text)| text);
    assert_eq!(
        by_relative.as_deref(),
        Some(header.as_str()),
        "the header is the same whichever way the codec is named"
    );
}
