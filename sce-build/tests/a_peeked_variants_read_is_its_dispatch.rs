// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A codec whose frame is the body of one arm and nothing else (one variant
//! dispatching on a peeked byte, with no field of its own and no input) is read
//! as its dispatch as well as by its decode (docs/adr/0202): each backend
//! generates a visitor of one method per arm and a dispatch that decodes the
//! body of the arm the tag names and hands it to that arm's method, so no
//! value of every arm is made. An arm under a build feature (docs/adr/0072) is
//! a method of the build that has it, and where the build leaves it out its
//! tag is handed to `unbuilt`. What the Rust dispatch does with frames is held
//! by `forge_source_round_trip`'s `dispatch` module and by
//! `forge_feature_gated_arm`, and what it answers by an admission its caller
//! names by `a_set_prints_an_admission_its_chains_state_alike_once`.

use std::path::PathBuf;

use sce_build::forge::codegen_matrix::emitting;
use sce_build::forge::model::ForgeKind;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The module the Go codecs are generated into.
const GO_MODULE: &str = "example.com/sce-dispatch";

fn resource_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .join("tests/forge/resources")
}

/// What the conformance run's storing forms hold
/// (`tests/forge/conformance/deploy.yaml`, docs/adr/0077 §7). C11 holds every
/// list in an array of its capacity, so a list the protocol bounds by nothing
/// generates there only where the deployment gives it one, as the conformance
/// build and the goldens give it.
fn conformance_capacities() -> sce_build::forge::model::CodecCapacities {
    let path = resource_dir()
        .parent()
        .expect("the resources sit under tests/forge")
        .join("conformance/deploy.yaml");
    sce_build::mesh::deploy::parse_deploy(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .codec_capacities()
}

/// Every file `language` generates for `document`, named `name`, joined:
/// Go into [`GO_MODULE`], and C11 with [`conformance_capacities`].
fn generate(document: &str, name: &str, language: Language, views: bool) -> String {
    let mut options = ForgeCompileOptions {
        views,
        ..ForgeCompileOptions::default()
    };
    if matches!(language, Language::Go) {
        options.go_module_prefix = Some(GO_MODULE.to_string());
    }
    if matches!(language, Language::C11) {
        options.codec_capacities = conformance_capacities();
    }
    sce_build::compile_forge_with_imports(
        document,
        DocumentLabel::symmetric(name),
        language,
        &resource_dir(),
        &options,
    )
    .unwrap_or_else(|e| panic!("{name} generates for {language:?}: {e}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n")
}

/// What `language` generates for the resource codec `name`.
fn generate_resource(name: &str, language: Language, views: bool) -> String {
    let path = resource_dir().join(format!("{name}.scxml"));
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    generate(&source, name, language, views)
}

/// A peeked tag over two arms, the second under the feature `gated-arm`. The
/// first is the Default-trait arm, which every build holds.
const GATED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="gated_dispatch">
  <sce:import src="codec_peek_arm_a.scxml" kind="codec" as="codec_peek_arm_a"/>
  <sce:import src="codec_peek_arm_b.scxml" kind="codec" as="codec_peek_arm_b"/>
  <datamodel>
    <sce:variant tag="peek.kind">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="kind" bit="0" width="1"/>
      </sce:peek-byte>
      <sce:arm value="0x00" type="codec_peek_arm_a" default="true"/>
      <sce:arm value="0x01" type="codec_peek_arm_b" feature="gated-arm"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

/// Whether `code` has a line that reads `line`, trimmed.
fn has_line(code: &str, line: &str) -> bool {
    code.lines().any(|l| l.trim() == line)
}

/// Assert that `code` has a line that reads each of `lines`, trimmed.
fn assert_lines(code: &str, lines: &[&str], what: &str) {
    for line in lines {
        assert!(has_line(code, line), "{what} has no line `{line}`:\n{code}");
    }
}

/// The line before the first that reads `line`, trimmed.
fn line_before<'c>(code: &'c str, line: &str) -> &'c str {
    let lines: Vec<&str> = code.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.trim() == line)
        .unwrap_or_else(|| panic!("no line `{line}`:\n{code}"));
    lines[at - 1].trim()
}

/// The arms of the network envelope, by the name each is imported as.
const ENVELOPE_ARMS: [&str; 7] = [
    "codec_zenoh_interest",
    "codec_zenoh_response_final",
    "codec_zenoh_response",
    "codec_zenoh_request",
    "codec_zenoh_push",
    "codec_zenoh_declare",
    "codec_zenoh_oam",
];

/// `codec_zenoh_push` as `CodecZenohPush`.
fn pascal(alias: &str) -> String {
    alias
        .split('_')
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or(String::new(), |first| {
                first.to_ascii_uppercase().to_string() + chars.as_str()
            })
        })
        .collect()
}

/// The Rust view of the network envelope is read by its dispatch: one method
/// per arm, each handed that arm's view as `read_frame` read it with the hook,
/// and the catch-all handed the tag in the type of the tags no arm names. No
/// line of the dispatch makes the envelope's own view, the value of every arm.
#[test]
fn the_rust_view_of_the_network_envelope_is_read_by_its_dispatch() {
    let code = generate_resource("codec_zenoh_network_envelope", Language::Rust, true);
    assert_lines(
        &code,
        &[
            "pub trait CodecZenohNetworkEnvelopeVisitor<'f, H = ()> {",
            "type Out;",
            "fn other(&mut self, tag: CodecZenohNetworkEnvelopeUnknownTag, view: CodecZenohOamView<'f>, hook: &mut H) -> Self::Out;",
            "pub fn dispatch<'f, V: CodecZenohNetworkEnvelopeVisitor<'f>>(cursor: &mut SceCursor<'f>, visitor: &mut V) -> Result<V::Out, CodecError> {",
            "Self::dispatch_with(cursor, &mut (), visitor)",
            "pub fn dispatch_with<'f, H: CodecZenohNetworkEnvelopeHook<'f>, V: CodecZenohNetworkEnvelopeVisitor<'f, H>>(cursor: &mut SceCursor<'f>, hook: &mut H, visitor: &mut V) -> Result<V::Out, CodecError> {",
            "let _peek = cursor.peek_u8()?;",
            "match _peek & 0x1F {",
            "let view = cursor.read_frame(|reader| CodecZenohOamView::read_with(reader, hook))?;",
            "Ok(visitor.other(CodecZenohNetworkEnvelopeUnknownTag(other), view, hook))",
        ],
        "the envelope's Rust view",
    );
    for arm in ENVELOPE_ARMS {
        let view = format!("{}View", pascal(arm));
        let read =
            format!("let view = cursor.read_frame(|reader| {view}::read_with(reader, hook))?;");
        assert!(
            has_line(&code, &read),
            "the dispatch does not read the arm {arm}:\n{code}"
        );
        let handed = format!("Ok(visitor.visit_{arm}(view, hook))");
        assert!(
            has_line(&code, &handed),
            "the dispatch does not hand over the arm {arm}:\n{code}"
        );
        let method = format!("fn visit_{arm}(&mut self, view: {view}");
        assert!(
            code.lines().any(|l| l.trim().starts_with(&method)),
            "the visitor has no method of the arm {arm}:\n{code}"
        );
    }
    let start = code
        .find("pub trait CodecZenohNetworkEnvelopeVisitor")
        .expect("the visitor is declared");
    let end = start
        + code[start..]
            .find("Ok(visitor.other(")
            .expect("the dispatch hands over the catch-all");
    assert!(
        !code[start..end].contains("CodecZenohNetworkEnvelopeViewVariant"),
        "the dispatch makes the value of every arm:\n{}",
        &code[start..end]
    );
    // No arm is left out of any build, so the visitor is asked for no answer
    // to a tag of one.
    assert!(
        !code.contains("fn unbuilt("),
        "an ungated visitor has `unbuilt`:\n{code}"
    );
}

/// The dispatch by an admission its caller names is one call of the dispatch
/// with a hook, handed the hook as a `JudgedBy` of the admission, and prints no
/// arm again: each arm's view is read once in the module's dispatch, the
/// catch-all's once more than the arm it is read as (docs/adr/0202, amendment
/// of 2026-12-25).
///
/// Turns red where the template prints the arms of `dispatch_by` beside those
/// of `dispatch_with`, or hands its visitor the caller's hook itself.
#[test]
fn the_rust_dispatch_by_an_admission_is_one_call_of_the_dispatch_with_a_hook() {
    let code = generate_resource("codec_zenoh_network_envelope", Language::Rust, true);
    assert_lines(
        &code,
        &[
            "pub fn dispatch_by<'f, 'h, S: ::sce_forge_runtime::codec::Admission, H: ?Sized + CodecZenohNetworkEnvelopeHook<'f>, V: CodecZenohNetworkEnvelopeVisitor<'f, ::sce_forge_runtime::codec::JudgedBy<'h, S, H>>>(admission: S, cursor: &mut SceCursor<'f>, hook: &'h mut H, visitor: &mut V) -> Result<V::Out, CodecError> {",
            "cursor.judged_by(admission, hook, |cursor, hook| Self::dispatch_with(cursor, hook, visitor))",
        ],
        "the envelope's Rust view",
    );
    let reads = code
        .lines()
        .filter(|l| l.trim().starts_with("let view = cursor.read_frame("))
        .count();
    assert_eq!(
        reads,
        ENVELOPE_ARMS.len() + 1,
        "the dispatch reads an arm other than once:\n{code}"
    );
    // A codec read by its decode alone has neither.
    let code = generate_resource("codec_variant_dispatch", Language::Rust, true);
    assert!(
        !code.contains("fn dispatch_by"),
        "codec_variant_dispatch has a dispatch by an admission:\n{code}"
    );
}

/// The dispatch is a read of views: a Rust codec generated without them has
/// none, and a codec that holds a field of its own beside its arm, or whose
/// arm is chosen by no peeked byte, is read by its decode alone.
#[test]
fn only_a_peeked_variant_with_no_field_of_its_own_is_read_by_its_dispatch() {
    let code = generate_resource("codec_zenoh_network_envelope", Language::Rust, false);
    assert!(
        !code.contains("Visitor<'f"),
        "a codec without views has a dispatch:\n{code}"
    );
    for name in [
        "codec_zenoh_oam",
        "codec_zenoh_request",
        "codec_variant_dispatch",
    ] {
        for language in emitting(ForgeKind::Codec) {
            let code = generate_resource(name, language, true);
            assert!(
                !code.contains("Visitor"),
                "{name} has a dispatch on {language:?}:\n{code}"
            );
        }
    }
    let code = generate_resource("codec_variant_peek_basic", Language::Rust, true);
    assert!(has_line(
        &code,
        "pub trait CodecVariantPeekBasicVisitor<'f, H = ()> {"
    ));
    // Without a catch-all, a tag outside the arms is refused as the decode
    // refuses it, and no method is handed it.
    assert!(has_line(
        &code,
        "_ => Err(CodecError::UndeclaredEnumValue),"
    ));
    assert!(
        !code.contains("fn other(&mut self"),
        "a visitor without a catch-all has `other`"
    );
}

/// An arm under a feature is a method of the build that has it, and its tag is
/// handed to `unbuilt` in a build without it, which refuses it with
/// `VariantArmNotBuilt` unless the visitor answers for it.
#[test]
fn a_gated_arms_tag_is_handed_to_unbuilt_by_the_rust_dispatch_of_a_build_without_it() {
    let code = generate(GATED, "gated_dispatch", Language::Rust, true);
    let cfg = "#[cfg(feature = \"gated-arm\")]";
    let cfg_off = "#[cfg(not(feature = \"gated-arm\"))]";
    assert_eq!(
        line_before(
            &code,
            "fn visit_codec_peek_arm_b(&mut self, view: CodecPeekArmBView, hook: &mut H) -> Self::Out;"
        ),
        cfg
    );
    assert!(!line_before(
        &code,
        "fn visit_codec_peek_arm_a(&mut self, view: CodecPeekArmAView, hook: &mut H) -> Self::Out;"
    )
    .starts_with("#[cfg"));
    assert_lines(
        &code,
        &[
            "fn unbuilt(&mut self, head: u8) -> Result<Self::Out, CodecError> {",
            "Err(CodecError::VariantArmNotBuilt)",
        ],
        "the gated Rust dispatch",
    );
    assert_eq!(
        line_before(&code, "1u8 => visitor.unbuilt(_peek),"),
        cfg_off
    );
}

/// Go hands each arm's body to a method of a generic visitor and returns what
/// it answers, the catch-all its tag as the decode stores it.
#[test]
fn the_go_network_envelope_is_read_by_its_dispatch() {
    let code = generate_resource("codec_zenoh_network_envelope", Language::Go, false);
    assert_lines(
        &code,
        &[
            "type CodecZenohNetworkEnvelopeVisitor[R any] interface {",
            "Other(tag uint8, body *codec_zenoh_oam.CodecZenohOam) R",
            "func DispatchCodecZenohNetworkEnvelope[R any](cursor *codec.SceCursor, visitor CodecZenohNetworkEnvelopeVisitor[R]) (R, error) {",
            "return visitor.Other(uint8((_peek >> 0) & 0x1F), body), nil",
        ],
        "the Go envelope",
    );
    for arm in ENVELOPE_ARMS {
        let ty = pascal(arm);
        assert_lines(
            &code,
            &[
                &format!("Visit{ty}(body *{arm}.{ty}) R"),
                &format!("body, err := {arm}.Decode{ty}(cursor)"),
                &format!("return visitor.Visit{ty}(body), nil"),
            ],
            "the Go envelope",
        );
    }
}

/// Kotlin's dispatch answers `Decoded`: the refusal of an arm's decode as it
/// is, and what the visitor answers otherwise.
#[test]
fn the_kotlin_network_envelope_is_read_by_its_dispatch() {
    let code = generate_resource("codec_zenoh_network_envelope", Language::Kotlin, false);
    assert_lines(
        &code,
        &[
            "interface CodecZenohNetworkEnvelopeVisitor<R> {",
            "fun <R> dispatch(cursor: SceCursor, visitor: CodecZenohNetworkEnvelopeVisitor<R>): Decoded<R> {",
            "fun other(tag: CodecZenohNetworkEnvelopeUnknownTag, body: com.sce.generated.codec_zenoh_oam.CodecZenohOam): R",
        ],
        "the Kotlin envelope",
    );
    for arm in ENVELOPE_ARMS {
        let ty = pascal(arm);
        assert_lines(
            &code,
            &[
                &format!("fun visit{ty}(body: com.sce.generated.{arm}.{ty}): R"),
                &format!("Decoded.Ok(visitor.visit{ty}(_arm))"),
            ],
            "the Kotlin envelope",
        );
    }
}

/// Python's dispatch returns what the visitor's method returns, and an arm's
/// refusal raises as its decode raises it.
#[test]
fn the_python_network_envelope_is_read_by_its_dispatch() {
    let code = generate_resource("codec_zenoh_network_envelope", Language::Python, false);
    assert_lines(
        &code,
        &[
            "class CodecZenohNetworkEnvelopeVisitor(Protocol):",
            "def dispatch(cursor: SceCursor, visitor: CodecZenohNetworkEnvelopeVisitor) -> object:",
            "def other(self, tag: int, body: CodecZenohOam) -> object:",
        ],
        "the Python envelope",
    );
    for arm in ENVELOPE_ARMS {
        let ty = pascal(arm);
        assert_lines(
            &code,
            &[
                &format!("def visit_{arm}(self, body: {ty}) -> object:"),
                &format!("return visitor.visit_{arm}({ty}.decode(cursor))"),
            ],
            "the Python envelope",
        );
    }
}

/// C++ dispatches through a template over the visitor and answers `Decoded`
/// of what it answers; an arm a build leaves out is handed to `unbuilt` under
/// the `#else` of the arm's macro.
#[test]
fn the_cpp_dispatch_hands_each_arm_and_an_unbuilt_one_to_the_visitor() {
    let code = generate_resource("codec_zenoh_network_envelope", Language::Cpp, false);
    assert_lines(
        &code,
        &[
            "template <class Visitor>",
            "static ::SCE::Forge::Decoded<typename Visitor::Out> dispatch(::SCE::Forge::SceCursor& cursor, Visitor& visitor) {",
        ],
        "the C++ envelope",
    );
    for arm in ENVELOPE_ARMS {
        let handed = format!("return visitor.visit_{arm}(std::move(*_arm));");
        assert!(
            has_line(&code, &handed),
            "the C++ dispatch does not hand over {arm}:\n{code}"
        );
    }
    assert!(
        code.lines()
            .any(|l| l.trim().starts_with("return visitor.other(")),
        "the C++ dispatch does not hand over the catch-all:\n{code}"
    );
    let gated = generate(GATED, "gated_dispatch", Language::Cpp, false);
    assert!(
        has_line(&gated, "return visitor.unbuilt(_peek);"),
        "{gated}"
    );
    assert_eq!(
        line_before(&gated, "return visitor.unbuilt(_peek);"),
        "case 1:"
    );
    assert!(!has_line(&code, "return visitor.unbuilt(_peek);"), "{code}");
}

/// C dispatches through a table of functions a consumer fills, with a context
/// it is handed; an arm a build leaves out is a member of the build that has
/// it, and `unbuilt` is a member only of a codec with such an arm.
#[test]
fn the_c_dispatch_hands_each_arm_to_its_function_of_the_visitor() {
    let code = generate_resource("codec_zenoh_network_envelope", Language::C11, false);
    assert_lines(
        &code,
        &[
            "} codec_zenoh_network_envelope_visitor_t;",
            "static inline sce_forge_codec_status_t codec_zenoh_network_envelope_dispatch(sce_forge_cursor_t *cursor, const codec_zenoh_network_envelope_visitor_t *visitor, void *ctx) {",
        ],
        "the C envelope",
    );
    for arm in ENVELOPE_ARMS {
        let member = format!("sce_forge_codec_status_t (*visit_{arm})(void *ctx, const ");
        assert!(
            code.lines().any(|l| l.trim().starts_with(&member)),
            "the C visitor has no function of {arm}:\n{code}"
        );
        let handed = format!("return visitor->visit_{arm}(ctx, &_arm);");
        assert!(
            has_line(&code, &handed),
            "the C dispatch does not hand over {arm}:\n{code}"
        );
    }
    assert!(
        !code.contains("(*unbuilt)"),
        "an ungated C visitor has `unbuilt`:\n{code}"
    );
    let gated = generate(GATED, "gated_dispatch", Language::C11, false);
    let member = gated
        .lines()
        .find(|l| {
            l.trim()
                .starts_with("sce_forge_codec_status_t (*visit_codec_peek_arm_b)(")
        })
        .unwrap_or_else(|| panic!("no function of the gated arm:\n{gated}"))
        .trim();
    assert_eq!(line_before(&gated, member), "#if SCE_FEATURE_GATED_ARM");
    assert_lines(
        &gated,
        &[
            "sce_forge_codec_status_t (*unbuilt)(void *ctx, uint8_t head);",
            "if (visitor->unbuilt == NULL) return SCE_FORGE_CODEC_VARIANT_ARM_NOT_BUILT;",
            "return visitor->unbuilt(ctx, _peek);",
        ],
        "the gated C dispatch",
    );
}

/// Swift's visitor is a protocol with an associated answer; its `unbuilt` is
/// a requirement only of a codec with an arm a build can leave out, with a
/// default that refuses the frame as the decode does.
#[test]
fn the_swift_dispatch_hands_each_arm_to_a_method_of_the_visitor() {
    let code = generate_resource("codec_zenoh_network_envelope", Language::Swift, false);
    assert_lines(
        &code,
        &[
            "public protocol CodecZenohNetworkEnvelopeVisitor {",
            "associatedtype Out",
            "mutating func other(tag: CodecZenohNetworkEnvelopeUnknownTag, body: CodecZenohOam) -> Out",
            "public static func dispatch<V: CodecZenohNetworkEnvelopeVisitor>(_ cursor: inout SceCursor, _ visitor: inout V) throws(CodecError) -> V.Out {",
            "return visitor.other(tag: CodecZenohNetworkEnvelopeUnknownTag(admitted: UInt8(truncatingIfNeeded: body_tag)), body: try CodecZenohOam.decode(&cursor))",
        ],
        "the Swift envelope",
    );
    for arm in ENVELOPE_ARMS {
        let ty = pascal(arm);
        assert_lines(
            &code,
            &[
                &format!("mutating func visit{ty}(_ body: {ty}) -> Out"),
                &format!("return visitor.visit{ty}(try {ty}.decode(&cursor))"),
            ],
            "the Swift envelope",
        );
    }
    assert!(
        !code.contains("func unbuilt("),
        "an ungated Swift visitor has `unbuilt`:\n{code}"
    );
    let gated = generate(GATED, "gated_dispatch", Language::Swift, false);
    // The arm's method follows its doc line, under the condition that leaves it
    // out.
    let lines: Vec<&str> = gated.lines().map(str::trim).collect();
    let method = lines
        .iter()
        .position(|l| *l == "mutating func visitCodecPeekArmB(_ body: CodecPeekArmB) -> Out")
        .unwrap_or_else(|| panic!("no method of the gated arm:\n{gated}"));
    assert_eq!(lines[method - 2], "#if !SCE_FEATURE_GATED_ARM_OFF");
    assert_eq!(lines[method + 1], "#endif");
    assert_lines(
        &gated,
        &[
            "mutating func unbuilt(head: UInt8) throws(CodecError) -> Out",
            "public mutating func unbuilt(head: UInt8) throws(CodecError) -> Out {",
            "throw CodecError.variantArmNotBuilt",
            "return try visitor.unbuilt(head: try reader.peekInteger(UInt8.self, at: 0, .big))",
        ],
        "the gated Swift dispatch",
    );
}
