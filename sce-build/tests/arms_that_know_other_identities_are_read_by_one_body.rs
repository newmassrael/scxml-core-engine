// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0225, D4, amendment of 2026-12-26: the arms of a dispatching codec
//! that are one shape are read by one body of the set's module of shared
//! bodies whatever identities each knows, whatever each keeps of its chain and
//! whatever sets of admission its document states: what a chain knows is in the
//! rule its view hands the body, what a view keeps is kept by the keep it hands
//! beside it, and an admission set is a value of the arm's module no read
//! names.
//!
//! The set the test writes is a declaration of nine arms. Each arm's document
//! states two admission sets, and each arm's chain, which its header's `Z`
//! gates, states what it admits. Four undeclarations hold an identifier and the
//! chain: three know the identity whose body names a resource, which must be
//! understood, and keep that body as its codec's view, and the fourth, of a
//! resource itself, knows none and imports no codec of a body. Four
//! declarations hold an identifier, a wire expression and the chain: three know
//! no identity and one knows one, and three say in their header the side the
//! expression was declared on, where that of a resource holds no flag for it
//! and reads each expression as the arm its codec holds by default. The views
//! of a shape agree in the order, the type and the gate of their fields, and
//! the place the expression is read into and the side it is read by are handed
//! to the one read (docs/adr/0225, D4, amendment of 2026-12-28). The final
//! declaration, which holds the chain alone, is of a shape of its own.
//!
//! The declaration is an arm of a message a build may leave out by a feature,
//! and no other document of the set names the codec of the kept body, so that
//! codec is compiled under the feature alone, while the entry of the chains and
//! the wire expression are read by an arm every build compiles. The set is
//! generated as a build generates one ([`common::shared_set`]), compiled with
//! `rustc` with the feature and without it, and each arm's frames are read, so
//! each is judged by its own identities and keeps its own body.
//!
//! A build that names the chain of one undeclaration for its last entry to be
//! read in place (`--inline-chain`, docs/adr/0225, D7, fifteenth amendment)
//! names it for the three that admit the same, which hand their one body the
//! same rule, and not for the fourth, which knows no identity; and every arm
//! reads every frame as in the build that names none.

use crate::common;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::shared_set::{compile_alone_with, flat, generated_with, rustc_present, GeneratedSet};
use sce_build::forge::body_reads::{BodyReadSites, ColdCodecs, InlineDecode};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The tree's fixtures.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// A document of the tree's fixtures, by its codec's name and its text.
fn fixture(name: &str) -> (String, String) {
    let text = std::fs::read_to_string(resources().join(format!("{name}.scxml")))
        .unwrap_or_else(|e| panic!("{name} is a fixture of the tree: {e}"));
    (name.to_string(), text)
}

/// The entry codec of every chain of the set: `ext_id` at bits 0 to 3 of its
/// header, the mark `M` at bit 4, the encoding `enc` at bits 5 and 6 and the
/// flag `Z` that says another entry follows at bit 7, then the arm the encoding
/// names.
const ENTRY: &str = "codec_walks_entry";

/// The codec of the body the undeclarations keep: a length, a byte and a
/// number.
const KEPT_BODY: &str = "codec_walks_origin";

/// The build feature the message's arm of the declaration is compiled under.
const FEATURE: &str = "declares";

/// The dispatcher of the nine arms.
const DECLARE: &str = "codec_arm_declare";

/// The message whose arm the declaration is, under [`FEATURE`].
const MESSAGE: &str = "codec_arm_message";

/// The arm of the message every build compiles.
const INTEREST: &str = "codec_arm_interest";

/// The wire expression of the declarations and of [`INTEREST`], whose caller
/// hands it its tag, and the two arms it is one of.
const EXPRESSION: [&str; 3] = [
    "codec_arm_wireexpr",
    "codec_arm_wireexpr_local",
    "codec_arm_wireexpr_nonlocal",
];

/// An arm of the declaration: its codec's name and the identity the dispatcher
/// selects it by.
type Arm = (&'static str, u8);

/// The undeclarations, all of one shape: of a resource, which knows no
/// identity, and of a subscriber, a queryable and a token, which know the
/// identity 0xF of a run, that must be understood, and keep its body.
const UNDECLARATIONS: [Arm; 4] = [
    ("codec_arm_undecl_resource", 0x01),
    ("codec_arm_undecl_subscriber", 0x03),
    ("codec_arm_undecl_queryable", 0x05),
    ("codec_arm_undecl_token", 0x07),
];

/// The declarations, all of one shape: of a resource, whose header holds no flag
/// for the side of its wire expression, and of a subscriber, a queryable and a
/// token, whose headers hold it in `M`, the queryable's chain knowing an
/// identity.
const DECLARATIONS: [Arm; 4] = [
    ("codec_arm_decl_resource", 0x00),
    ("codec_arm_decl_subscriber", 0x02),
    ("codec_arm_decl_queryable", 0x04),
    ("codec_arm_decl_token", 0x06),
];

/// The final declaration, an arm of a shape of its own.
const FINAL: Arm = ("codec_arm_decl_final", 0x1A);

/// The nine arms.
fn arms() -> impl Iterator<Item = Arm> {
    [FINAL]
        .into_iter()
        .chain(UNDECLARATIONS)
        .chain(DECLARATIONS)
}

/// The names of the arms `arms`.
fn names(arms: &[Arm]) -> Vec<&'static str> {
    arms.iter().map(|(name, _)| *name).collect()
}

/// A codec named `name`: `before` what its document states before its fields,
/// and `fields` its fields.
fn codec(name: &str, before: &[String], fields: &[String]) -> (String, String) {
    (
        name.to_string(),
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
{before}
  <datamodel>
{fields}
  </datamodel>
</scxml>"#,
            before = before.join("\n"),
            fields = fields.join("\n"),
        ),
    )
}

/// The import of the codec named `name` under its name, `bound` what it binds.
fn import(name: &str, bound: &str) -> String {
    format!(r#"  <sce:import src="{name}.scxml" kind="codec" as="{name}">{bound}</sce:import>"#)
}

/// The import of the wire expression by a codec whose header holds its input in
/// `N` and, where `says_the_side`, its tag in `M`; one that does not binds the
/// tag to nothing, so the expression is read as the arm it holds by default.
fn import_of_the_expression(says_the_side: bool) -> String {
    let side = if says_the_side {
        r#"<sce:variant-dispatch flag="header.M"/>"#
    } else {
        ""
    };
    import(
        EXPRESSION[0],
        &format!(r#"{side}<sce:flag-bind input="N" source="header.N"/>"#),
    )
}

/// The two sets of admission every arm's document states: one that judges as
/// the document does, and one that refuses the reserved value and a body's
/// unread bytes besides.
fn admission_sets() -> String {
    r#"  <sce:admission-set name="plain" unknown-mandatory="refuse"/>
  <sce:admission-set name="strict" unknown-mandatory="refuse" reserved="refuse"
                     unread-body="refuse"/>"#
        .to_string()
}

/// The header of an arm the dispatcher selects by `mid`, with the flags `flags`
/// besides `Z`, which says a chain follows.
fn header(mid: u8, flags: &str) -> String {
    format!(
        r#"    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="{mid:#04x}"/>{flags}
      <sce:flag name="Z" bit="7"/>
    </sce:flags>"#
    )
}

/// The flags of a header beside a wire expression: its input and, where
/// `says_the_side`, its tag.
fn expression_flags(says_the_side: bool) -> String {
    let side = if says_the_side {
        "\n      <sce:flag name=\"M\" bit=\"6\"/>"
    } else {
        ""
    };
    format!("\n      <sce:flag name=\"N\" bit=\"5\"/>{side}")
}

/// The identifier of an arm.
fn identifier() -> String {
    r#"    <sce:field id="id" sce:type="uint64" sce:byte="1" sce:bit-size="vle"/>"#.to_string()
}

/// The wire expression at the byte `at`.
fn expression(at: u32) -> String {
    format!(
        r#"    <sce:embed id="keyexpr" type="{}" sce:byte="{at}"/>"#,
        EXPRESSION[0]
    )
}

/// The chain of an arm at the byte `at`, present where its header's `Z` is set,
/// which refuses an unknown entry that must be understood and knows `known`.
fn chain(at: u32, known: &str) -> String {
    format!(
        r#"    <sce:tlv-chain id="extensions" type="{ENTRY}" sce:byte="{at}"
                   sce:present-if="header.Z" max-depth="4"
                   terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header" entry-id-except="header.Z"
                   unknown-mandatory="refuse" mandatory-flag="header.M"
                   reserved-flag="header.enc" reserved-value="0b11">{known}</sce:tlv-chain>"#
    )
}

/// The document of an undeclaration: one that knows the identity of the kept
/// body, by whose codec it reads it, where `keeps`.
fn undeclaration((name, mid): Arm, keeps: bool) -> (String, String) {
    let mut before = vec![import(ENTRY, "")];
    let mut known = String::new();
    if keeps {
        before.push(import(KEPT_BODY, ""));
        known = format!(
            r#"<sce:known id="0x4F" mandatory="true" keep="resource" body="{KEPT_BODY}"/>"#
        );
    }
    before.push(admission_sets());
    codec(
        name,
        &before,
        &[header(mid, ""), identifier(), chain(2, &known)],
    )
}

/// The document of a declaration whose header holds the side of its wire
/// expression where `says_the_side`, and whose chain knows `known`.
fn declaration((name, mid): Arm, says_the_side: bool, known: &str) -> (String, String) {
    codec(
        name,
        &[
            import_of_the_expression(says_the_side),
            import(ENTRY, ""),
            admission_sets(),
        ],
        &[
            header(mid, &expression_flags(says_the_side)),
            identifier(),
            expression(2),
            chain(3, known),
        ],
    )
}

/// The documents of the nine arms.
fn arm_documents() -> [(String, String); 9] {
    let [undecl_resource, undecl_subscriber, undecl_queryable, undecl_token] = UNDECLARATIONS;
    let [decl_resource, decl_subscriber, decl_queryable, decl_token] = DECLARATIONS;
    [
        codec(
            FINAL.0,
            &[import(ENTRY, ""), admission_sets()],
            &[header(FINAL.1, ""), chain(1, "")],
        ),
        undeclaration(undecl_resource, false),
        undeclaration(undecl_subscriber, true),
        undeclaration(undecl_queryable, true),
        undeclaration(undecl_token, true),
        declaration(decl_resource, false, ""),
        declaration(decl_subscriber, true, ""),
        declaration(
            decl_queryable,
            true,
            r#"<sce:known id="0x21" mandatory="false"/>"#,
        ),
        declaration(decl_token, true, ""),
    ]
}

/// A variant on the identity of the next byte, which each arm's own header
/// states, of the arms `arms`, each as its document writes it, and the
/// catch-all `default`.
fn variant_on_the_next_byte(arms: &str, default: &str) -> String {
    format!(
        r#"    <sce:variant tag="peek.mid">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="mid" bit="0" width="5"/>
      </sce:peek-byte>
{arms}      <sce:default type="{default}"/>
    </sce:variant>"#
    )
}

/// The dispatcher: a header of its own and the arm the next byte's identity
/// names, the final one where it names none.
fn declare() -> (String, String) {
    let last = FINAL.0;
    let imports: Vec<String> = arms().map(|(name, _)| import(name, "")).collect();
    let selected: String = arms()
        .map(|(name, mid)| {
            let default = if name == last {
                r#" default="true""#
            } else {
                ""
            };
            format!("      <sce:arm value=\"{mid:#04x}\" type=\"{name}\"{default}/>\n")
        })
        .collect();
    codec(
        DECLARE,
        &imports,
        &[
            r#"    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="0x1e"/>
    </sce:flags>"#
                .to_string(),
            variant_on_the_next_byte(&selected, last),
        ],
    )
}

/// The message: [`INTEREST`], which every build compiles, or the declaration,
/// compiled under [`FEATURE`].
fn message() -> (String, String) {
    codec(
        MESSAGE,
        &[import(INTEREST, ""), import(DECLARE, "")],
        &[variant_on_the_next_byte(
            &format!(
                "      <sce:arm value=\"0x19\" type=\"{INTEREST}\" default=\"true\"/>\n      \
                 <sce:arm value=\"0x1e\" type=\"{DECLARE}\" feature=\"{FEATURE}\"/>\n"
            ),
            INTEREST,
        )],
    )
}

/// The arm of the message every build compiles: a chain of the entries the
/// declarations' chains hold, and, where `reads_the_expression`, a wire
/// expression before it, so every build compiles that codec too.
fn interest(reads_the_expression: bool) -> (String, String) {
    let chain = |at: u32| {
        format!(
            r#"    <sce:tlv-chain id="extensions" type="{ENTRY}" sce:byte="{at}"
                   sce:present-if="header.Z" max-depth="4"
                   terminate-on="entry-flag" entry-flag-name="Z"/>"#
        )
    };
    if reads_the_expression {
        codec(
            INTEREST,
            &[import_of_the_expression(true), import(ENTRY, "")],
            &[
                header(0x19, &expression_flags(true)),
                expression(1),
                chain(2),
            ],
        )
    } else {
        codec(
            INTEREST,
            &[import(ENTRY, "")],
            &[header(0x19, ""), chain(1)],
        )
    }
}

/// The wire expression: an arm of two its caller's tag selects, each an
/// identifier and, where its caller's `N` is set, a suffix.
fn expression_documents() -> [(String, String); 3] {
    let [name, local, nonlocal] = EXPRESSION;
    let input = || {
        r#"  <sce:flag-inputs>
    <sce:flag-input name="N" width="1"/>
  </sce:flag-inputs>"#
            .to_string()
    };
    let bound = r#"<sce:flag-bind input="N" source="N"/>"#;
    let arm = |name: &str| {
        codec(
            name,
            &[input()],
            &[
                r#"    <sce:field id="id" sce:type="uint16" sce:byte="0" sce:bit-size="vle"/>
    <sce:field id="suffix_len" sce:type="uint64" sce:byte="1" sce:bit-size="vle"
               sce:present-if="N"/>
    <sce:field id="suffix" sce:type="string" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="suffix_len" sce:max-size="64" sce:present-if="N"/>"#
                    .to_string(),
            ],
        )
    };
    [
        codec(
            name,
            &[input(), import(local, bound), import(nonlocal, bound)],
            &[format!(
                r#"    <sce:variant>
      <sce:arm value="0x00" type="{nonlocal}"/>
      <sce:arm value="0x01" type="{local}" default="true"/>
    </sce:variant>"#
            )],
        ),
        arm(local),
        arm(nonlocal),
    ]
}

/// The entry codec and the arms of its body, documents of the tree.
const ENTRY_DOCUMENTS: [&str; 4] = [
    ENTRY,
    "codec_walks_unit",
    "codec_walks_count",
    "codec_walks_run",
];

/// The documents of the set, each by its codec's name and its text; the wire
/// expression is read by an arm every build compiles where
/// `every_build_reads_the_expression`, and by the declarations alone where not.
fn documents(every_build_reads_the_expression: bool) -> Vec<(String, String)> {
    ENTRY_DOCUMENTS
        .into_iter()
        .chain([KEPT_BODY])
        .map(fixture)
        .chain(expression_documents())
        .chain(arm_documents())
        .chain([
            declare(),
            interest(every_build_reads_the_expression),
            message(),
        ])
        .collect()
}

/// The modules a build without [`FEATURE`] compiles of the set [`documents`]
/// answers for `every_build_reads_the_expression`: all but the declaration, its
/// arms and what they alone read.
fn compiled_without_the_feature(every_build_reads_the_expression: bool) -> Vec<&'static str> {
    let mut modules = vec![MESSAGE, INTEREST];
    modules.extend(ENTRY_DOCUMENTS);
    if every_build_reads_the_expression {
        modules.extend(EXPRESSION);
    }
    modules
}

/// The set generated as one set, each view of it printed, as a build that names
/// no hot root generates it.
fn generated(dir: &Path, documents: &[(String, String)]) -> GeneratedSet {
    generated_with(dir, documents, |sites| ForgeCompileOptions {
        views: true,
        body_reads: sites,
        ..ForgeCompileOptions::default()
    })
}

/// The types of the module of shared bodies `code` names
/// (`super::shared_bodies::ShapedView<DIGEST>`), each once, in its order.
fn shaped_views(code: &str) -> Vec<String> {
    let mut types: Vec<String> = Vec::new();
    for after in code.split("super::shared_bodies::ShapedView").skip(1) {
        let digest: String = after
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        let name = format!("ShapedView{digest}");
        if !types.contains(&name) {
            types.push(name);
        }
    }
    types
}

/// The reads of views the module of shared bodies `module` declares, each a
/// type.
fn shaped_views_of_the_module(module: &str) -> Vec<String> {
    module
        .split("pub(super) struct ")
        .skip(1)
        .map(|after| {
            after
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect::<String>()
        })
        .filter(|name| name.starts_with("ShapedView"))
        .collect()
}

/// The one type of the module of shared bodies each of `names` reads by, the
/// same for all of them.
fn one_body_of(set: &GeneratedSet, names: &[&str], build: &str) -> String {
    let bodies: Vec<Vec<String>> = names
        .iter()
        .map(|name| shaped_views(&flat(set.code(name))))
        .collect();
    assert!(
        bodies
            .iter()
            .all(|named| named.len() == 1 && *named == bodies[0]),
        "{names:?} do not read by one body ({build}): {bodies:?}"
    );
    bodies[0][0].clone()
}

/// The text of the read `name` of the module of shared bodies `module`,
/// flattened: from its declaration to the next one's.
fn read_of(module: &str, name: &str) -> String {
    let module = flat(module);
    let declared = "pub(super) struct ";
    let at = module
        .find(&format!("{declared}{name}"))
        .unwrap_or_else(|| panic!("the module holds no {name}:\n{module}"))
        + declared.len();
    let after = &module[at..];
    after[..after.find(declared).unwrap_or(after.len())].to_string()
}

/// A build of the set that names its hot and its cold codecs: what it is
/// called, its hot roots and what it makes of its cold codecs.
type Build = (&'static str, &'static [&'static str], ColdCodecs);

/// The builds that name their codecs and print every arm: one whose hot root is
/// the declaration, so every arm is hot, and one that names none hot and keeps
/// them printed.
const PRINTED: [Build; 2] = [
    ("the declaration hot", &[DECLARE], ColdCodecs::Printed),
    ("none hot, printed", &[], ColdCodecs::Printed),
];

/// In every build that prints the arms, the four undeclarations read by one
/// body of the module of shared bodies and the four declarations by another,
/// and the final one, of another shape, by its own. The undeclarations hand
/// their body the keep of their chain's walk, made over the place of what each
/// keeps, since three keep a body the fourth does not know, so the body holds
/// no field of it and names no codec of it; none of the declarations keeps an
/// entry, so their body makes the keep itself. The declarations hand theirs the
/// place their wire expression stands at, and what says its side: the bit of the
/// header three name, and for the one of a resource, whose header has none, the
/// arm the expression holds by default. The input they all take from one bit is
/// read by the body's text. Each view of either shape hands its body the place
/// of every other field too, so no body answers a value, and the declaration
/// reads each of the eight arms where its view holds it and makes none of a value
/// moved there; the final arm, which no body of the set reads and which holds no
/// body, is made of its value read.
///
/// Turns red where `as_its_read_is_told` of `shared_view_reads.rs` leaves an
/// admission set, a known identity or the import of a body's codec in the key
/// of a shape, where `SetViewReads::count` asks a chain that hands its
/// identities for an admission another chain states or for no body, where
/// `SetViewReads::hands_the_keep_of` answers by each arm's own chain and not by
/// the shape's, where `generator.rs` prints the keep of a chain no arm keeps
/// an entry of as a parameter, or where `CodecModel::view_is_read_by_value`
/// answers that an arm that embeds a body is read by value. And where
/// `as_its_read_is_told` leaves in the key the flag or the dispatch the side of
/// a wire expression comes from, where
/// `given_inputs` gives no constant for a tag bound to nothing, where
/// `SetViewReads::hands_the_inputs_of` hands an input the declarations all take
/// alike, where the body answers a field by value, or where
/// `rust_read_by_value` does not ask whether an arm's set reads it by one body.
#[test]
fn arms_that_know_other_identities_are_read_by_one_body() {
    let documents = documents(true);
    let dir = tempfile::tempdir().expect("a scratch folder");
    let mut sets = vec![("no hot root", generated(dir.path(), &documents))];
    for (build, hot, cold_codecs) in PRINTED {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let set = generated_with(dir.path(), &documents, |sites: BodyReadSites| {
            let lists = sites
                .hot_codecs(hot.iter().copied())
                .unwrap_or_else(|e| panic!("the hot roots {hot:?} are codecs of the set: {e}"));
            ForgeCompileOptions {
                views: true,
                inline_decode: InlineDecode::Codecs(lists),
                cold_codecs,
                body_reads: sites,
                ..ForgeCompileOptions::default()
            }
        });
        sets.push((build, set));
    }
    for (build, set) in &sets {
        let undeclared = one_body_of(set, &names(&UNDECLARATIONS), build);
        let declared = one_body_of(set, &names(&DECLARATIONS), build);
        let mut held = shaped_views_of_the_module(&set.shared);
        held.sort();
        let mut named = vec![undeclared.clone(), declared.clone()];
        named.sort();
        assert_eq!(
            held, named,
            "the module of shared bodies holds other than the reads of the two shapes \
             ({build}):\n{}",
            set.shared
        );
        let code = flat(set.code(FINAL.0));
        assert!(
            shaped_views(&code).is_empty(),
            "{}, of a shape of its own, reads by a shared body ({build}):\n{code}",
            FINAL.0
        );
        let undeclared_read = read_of(set.shared_without_names(), &undeclared);
        for said in [
            "A0: ::sce_forge_runtime::codec::Admits",
            "_rule_extensions: ::sce_forge_runtime::codec::ChainSiteRule<A0>",
            "_keep_extensions: &mut ::sce_forge_runtime::codec::Kept<",
            "where A0::Bodies: ::sce_forge_runtime::codec::ChainBodiesShown<'a, H>",
            "(_hook, cursor, _rule_extensions, _keep_extensions)",
        ] {
            assert!(
                undeclared_read.contains(said),
                "the undeclarations' read does not say `{said}` ({build}):\n{undeclared_read}"
            );
        }
        for own in ["resource", "origin", "Origin", "Kept::new("] {
            assert!(
                !undeclared_read.contains(own),
                "the undeclarations' read names what one of them keeps, `{own}` \
                 ({build}):\n{undeclared_read}"
            );
        }
        let declared_read = read_of(set.shared_without_names(), &declared);
        assert!(
            !declared_read.contains("_keep_extensions") && declared_read.contains("Kept::new("),
            "the declarations' read, whose chains keep nothing, is handed a keep \
             ({build}):\n{declared_read}"
        );
        for said in [
            "_place_header: &mut u8, _place_id: &mut u64, \
             _input0_keyexpr: ::sce_forge_runtime::codec::HandedInput, \
             _place_keyexpr: &mut CodecArmWireexprView<'a>, _place_extensions: &mut ",
            "CodecArmWireexprView::read_into_with(cursor, _place_keyexpr, (header >> 5) & 0x1, \
             _input0_keyexpr.of(u32::from(header)), _hook);",
        ] {
            assert!(
                declared_read.contains(said),
                "the declarations' read does not say `{said}` ({build}):\n{declared_read}"
            );
        }
        assert!(
            !declared_read.contains("_input1_"),
            "the declarations' read is handed an input they all take alike \
             ({build}):\n{declared_read}"
        );
        for (shape, read) in [(&undeclared, &undeclared_read), (&declared, &declared_read)] {
            assert!(
                read.starts_with(&format!("{shape};"))
                    && !read.contains("-> Self")
                    && ["header", "id", "extensions"]
                        .iter()
                        .all(|field| read.contains(&format!("*_place_{field} = {field}"))),
                "the read {shape} answers a field it could store where its view holds it \
                 ({build}):\n{read}"
            );
        }
        for (name, _) in DECLARATIONS {
            let code = flat(set.code(name));
            let rule = format!("{}_EXTENSIONS_SITE_RULE", name.to_ascii_uppercase());
            let side = if name == DECLARATIONS[0].0 {
                "constant(0x1)"
            } else {
                "flag(6, 1)"
            };
            assert!(
                code.contains(&format!(
                    "super::shared_bodies::{declared}::read_into_with(cursor, {rule}, \
                     &mut _out.header, &mut _out.id, \
                     ::sce_forge_runtime::codec::HandedInput::{side}, &mut _out.keyexpr, \
                     &mut _out.extensions, _hook)"
                )),
                "{name} does not hand the body of its shape its own rule, the side of its \
                 expression and the place of each field ({build}):\n{code}"
            );
        }
        for (name, _) in UNDECLARATIONS {
            let code = flat(set.code(name));
            let rule = format!("{}_EXTENSIONS_SITE_RULE", name.to_ascii_uppercase());
            assert!(
                code.contains(&format!(
                    "super::shared_bodies::{undeclared}::read_into_with(cursor, {rule}, \
                     &mut _keep_extensions, &mut _out.header, &mut _out.id, \
                     &mut _out.extensions, _hook)"
                )),
                "{name} does not hand the body of its shape its own rule, its keep and the \
                 place of each field ({build}):\n{code}"
            );
            assert_eq!(
                code.contains("CodecWalksOrigin(&mut _out.resource)"),
                name != UNDECLARATIONS[0].0,
                "{name} keeps otherwise than its document says ({build}):\n{code}"
            );
        }
        // An arm of a shape is read where the declaration's view holds it, for
        // its body stores each field there (docs/adr/0225, D4, amendment of
        // 2026-12-28): made of a value, the declaration's frame would hold the
        // arm twice. The final arm is of a shape of its own and keeps nothing,
        // so it is made of its value read (docs/adr/0227, amendment of
        // 2026-12-18).
        let parent = flat(set.code(DECLARE));
        for (name, _) in arms() {
            let stands = name != FINAL.0;
            let view = format!("{}View", pascal(name));
            assert_eq!(
                (
                    parent.contains(&format!("({view}::read_with(cursor, _hook)),")),
                    parent.contains(&format!("({view}::default());")),
                ),
                (!stands, stands),
                "the arm of {name} is not made as its read answers it ({build}):\n{parent}"
            );
        }
    }
}

/// A build that reads the arms by their tables and keeps the declaration
/// printed reads no arm by the one body of its shape, whatever the set shares
/// in another build, so the arm that keeps nothing and embeds nothing is made of
/// its value read, which the walker of its table answers.
///
/// Turns red where `rust_read_by_value` asks an arm's set alone and not
/// whether the build reads the arm by its table.
#[test]
fn an_arm_its_build_reads_by_a_table_is_made_of_its_value_read() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = generated_with(dir.path(), &documents(true), |sites: BodyReadSites| {
        let lists = sites
            .build_lists([] as [&str; 0], [DECLARE])
            .expect("the declaration is a codec of the set");
        ForgeCompileOptions {
            views: true,
            inline_decode: InlineDecode::Codecs(lists),
            cold_codecs: ColdCodecs::Tables,
            body_reads: sites,
            ..ForgeCompileOptions::default()
        }
    });
    let [(resource, _), ..] = UNDECLARATIONS;
    let arm = flat(set.code(resource));
    assert!(
        shaped_views(&arm).is_empty() && arm.contains("::sce_forge_runtime::table::read_hooked("),
        "{resource} is not read by its table:\n{arm}"
    );
    let parent = flat(set.code(DECLARE));
    let view = format!("{}View", pascal(resource));
    assert_eq!(
        (
            parent.contains(&format!("({view}::read_with(cursor, _hook)),")),
            parent.contains(&format!("({view}::default());")),
        ),
        (true, false),
        "the arm of {resource} is not made of the value its table answers:\n{parent}"
    );
}

/// The type a codec named `name` is generated as.
fn pascal(name: &str) -> String {
    name.split('_')
        .map(|word| {
            let (first, rest) = word.split_at(1);
            first.to_ascii_uppercase() + rest
        })
        .collect()
}

/// The reads each lane shares among the arms of the set, counted: Rust prints
/// one for each of the two shapes, in its module of shared bodies, and no other
/// backend prints a body two codecs of a set read by, so each of its arms reads
/// by its own (docs/adr/0225).
///
/// Turns red where the arms of a shape lose their one read in Rust, whatever
/// keeps them apart, and where a backend comes to share one, whose count is
/// then stated here.
#[test]
fn each_lane_shares_the_reads_it_prints_a_module_of() {
    let documents = documents(true);
    for &language in Language::ALL {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let (shared, expected) = match language {
            Language::Rust => (
                shaped_views_of_the_module(&generated(dir.path(), &documents).shared).len(),
                2,
            ),
            Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::C11
            | Language::Swift => (handed_up(dir.path(), &documents, language), 0),
        };
        assert_eq!(shared, expected, "{language:?}");
    }
}

/// How many bodies the generation of `documents` for `language` hands up for
/// the set to share, each document generated from the folder `dir`.
fn handed_up(dir: &Path, documents: &[(String, String)], language: Language) -> usize {
    for (name, text) in documents {
        std::fs::write(dir.join(format!("{name}.scxml")), text)
            .unwrap_or_else(|e| panic!("write {name}: {e}"));
    }
    let mut options = ForgeCompileOptions {
        // The Go module the package of each document is of.
        go_module_prefix: (language == Language::Go).then(|| "example.com/sce-arms".to_string()),
        ..ForgeCompileOptions::default()
    };
    if language == Language::C11 {
        // The one field of the set the protocol bounds past what a value that
        // holds it could store (docs/adr/0077 §7).
        options.codec_capacities = [(
            "codec_walks_run".to_string(),
            [("value".to_string(), 8)].into(),
        )]
        .into();
    }
    documents
        .iter()
        .map(|(name, text)| {
            sce_build::compile_forge_with_imports(
                text,
                DocumentLabel::symmetric(name),
                language,
                dir,
                &options,
            )
            .unwrap_or_else(|e| panic!("{name} generates for {language:?}: {e:?}"))
            .shared
            .len()
        })
        .sum()
}

/// The set compiles, every warning denied, with the feature and without it:
/// the module of shared bodies, which every build compiles, names no codec a
/// build without the feature leaves out but under the feature, so what an
/// undeclaration keeps is in no read of the module.
///
/// Turns red where `shared_view.rs.jinja2` prints a field, a type or a bound of
/// the body an arm keeps, or where `codec.rs.jinja2` hands the one body a keep
/// of another type than the arm's rule states.
#[test]
fn the_set_compiles_with_the_feature_of_its_kept_body_and_without_it() {
    if !rustc_present() {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch folder");
    let documents = documents(true);
    let set = generated(dir.path(), &documents);
    let every: Vec<&str> = documents.iter().map(|(name, _)| name.as_str()).collect();
    let without = compiled_without_the_feature(true);
    for (build, modules, features) in [
        ("with", &every, &[FEATURE][..]),
        ("without", &without, &[][..]),
    ] {
        if let Err(refusal) = compile_alone_with(&dir.path().join(build), &set, modules, features) {
            panic!("the set does not compile {build} the feature:\n{refusal}");
        }
    }
}

/// A codec every arm of a shape reads by, compiled in some builds alone, keeps
/// the shape's read out of the module of shared bodies, which every build
/// compiles: where no arm every build compiles reads the wire expression, the
/// four declarations read by their own bodies, while the undeclarations, which
/// read by the entry alone, share theirs; and the set compiles without the
/// feature.
///
/// Turns red where `SetViewReads::count` groups a codec whatever the builds the
/// codecs its read names are compiled in, whose module of shared bodies then
/// names a module the build does not have.
#[test]
fn a_shape_whose_read_names_a_gated_codec_shares_none() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = generated(dir.path(), &documents(false));
    let undeclared = one_body_of(&set, &names(&UNDECLARATIONS), "no hot root");
    assert_eq!(
        shaped_views_of_the_module(&set.shared),
        [undeclared],
        "the module of shared bodies holds other than the undeclarations' read:\n{}",
        set.shared
    );
    for (name, _) in DECLARATIONS {
        let code = flat(set.code(name));
        assert!(
            shaped_views(&code).is_empty(),
            "{name} reads by a body that names a codec some builds leave out:\n{code}"
        );
    }
    if !rustc_present() {
        return;
    }
    if let Err(refusal) = compile_alone_with(
        &dir.path().join("build"),
        &set,
        &compiled_without_the_feature(false),
        &[],
    ) {
        panic!("the set does not compile without the feature:\n{refusal}");
    }
}

/// The lines the program `main` prints, compiled in the folder `compiled_in`
/// beside every module of `set`, with [`FEATURE`].
fn run_with(compiled_in: &Path, set: &GeneratedSet, main: &str) -> Vec<String> {
    let mut program = String::new();
    for (name, code) in set.modules() {
        writeln!(
            program,
            "#[allow(dead_code, unused_imports)]\nmod {name} {{\n{code}\n}}"
        )
        .expect("write a module");
    }
    program.push_str(main);
    std::fs::create_dir_all(compiled_in).expect("a build folder");
    std::fs::write(compiled_in.join("main.rs"), program).expect("write the program");
    let compiled = Command::new("rustc")
        .args(["--edition", "2021", "main.rs", "-o", "probe"])
        .args(["--cfg", &format!("feature=\"{FEATURE}\"")])
        .args(common::rust_runtime::rustc_flags(
            &compiled_in.join("runtime"),
        ))
        .current_dir(compiled_in)
        .output()
        .expect("run rustc");
    assert!(
        compiled.status.success(),
        "the set does not compile:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = Command::new(compiled_in.join("probe"))
        .output()
        .expect("run the probe");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8_lossy(&ran.stdout)
        .lines()
        .map(str::to_string)
        .collect()
}

/// The undeclaration whose chain a build names below.
const NAMED: &str = "codec_arm_undecl_token";

/// The set generated as the build `build` generates it, the chain of
/// [`NAMED`] named for its last entry to be read in place where `named`.
fn naming(
    dir: &Path,
    documents: &[(String, String)],
    (_, hot, cold_codecs): Build,
    named: bool,
) -> GeneratedSet {
    generated_with(dir, documents, |sites: BodyReadSites| {
        let chains = named.then(|| format!("{NAMED}.extensions"));
        let lists = sites
            .hot_codecs(hot.iter().copied())
            .and_then(|lists| sites.inline_chains(lists, chains))
            .unwrap_or_else(|e| panic!("{hot:?} and the chain of {NAMED} are the set's: {e}"));
        ForgeCompileOptions {
            views: true,
            inline_decode: InlineDecode::Codecs(lists),
            cold_codecs,
            body_reads: sites,
            ..ForgeCompileOptions::default()
        }
    })
}

/// The name of one undeclaration's chain reaches the chains of the three that
/// know the identity whose body they keep, each handing the one body a rule that
/// reads the last entry in place; the undeclaration of a resource, which knows
/// none, hands the same body the rule it hands with no name, so the four still
/// read by one body, and the declarations are what they were. The set compiles,
/// with the feature and without it.
///
/// Turns red where `rust_named_mates` of `generator.rs` answers a view of
/// another shape, where `rust_reads_last_in_place` leaves out what a chain
/// admits, so the rule of the resource's names an identity it does not know and
/// does not compile, or where `rust_view_shared` parts the views of a shape by
/// the name.
#[test]
fn the_name_of_a_chain_reaches_the_arms_that_admit_the_same() {
    let documents = documents(true);
    for build in PRINTED {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let set = naming(dir.path(), &documents, build, true);
        let undeclared = one_body_of(&set, &names(&UNDECLARATIONS), build.0);
        let declared = one_body_of(&set, &names(&DECLARATIONS), build.0);
        let mut held = shaped_views_of_the_module(&set.shared);
        held.sort();
        let mut shapes = vec![undeclared.clone(), declared];
        shapes.sort();
        assert_eq!(held, shapes, "the reads of the two shapes ({})", build.0);
        assert!(
            !set.shared.contains("SoleLast"),
            "the undeclarations' read names the rule of one of them ({}):\n{}",
            build.0,
            set.shared
        );
        for (name, _) in arms() {
            let code = flat(set.code(name));
            let reached = UNDECLARATIONS[1..].iter().any(|(arm, _)| *arm == name);
            for said in [
                "::sce_forge_runtime::codec::SoleLast<",
                "::sce_forge_runtime::codec::SoleLast::new()",
            ] {
                assert_eq!(
                    code.contains(said),
                    reached,
                    "{name} and `{said}` ({}):\n{code}",
                    build.0
                );
            }
        }
        if !rustc_present() {
            continue;
        }
        let every: Vec<&str> = documents.iter().map(|(name, _)| name.as_str()).collect();
        let without = compiled_without_the_feature(true);
        for (built, modules, features) in [
            ("with", &every, &[FEATURE][..]),
            ("without", &without, &[][..]),
        ] {
            if let Err(refusal) =
                compile_alone_with(&dir.path().join(built), &set, modules, features)
            {
                panic!(
                    "the set does not compile {built} the feature ({}):\n{refusal}",
                    build.0
                );
            }
        }
    }
}

/// What reads each arm of the set every way: a chain of each head byte before
/// each tail of an entry, read by the hook's own walk and by the document's own
/// set as a type (`ByDocument`), each the verdict, the view, the refused entry
/// and what the hook was shown.
const READS_EVERY_WAY: &str = r#"
use ::sce_forge_runtime::codec::{
    BodyHook, ByDocument, ChainHook, ChainSite, EntryRefused, SceCursor,
};
use codec_arm_declare::CodecArmDeclareView;

/// What the hook is shown, in order: each entry and each body, as text.
struct Shown(Vec<String>);

impl<'f> ChainHook<'f, codec_walks_entry::CodecWalksEntryView<'f>> for Shown {
    fn entry(
        &mut self,
        site: ChainSite,
        entry: &codec_walks_entry::CodecWalksEntryView<'f>,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.0.push(format!("entry {site:?} {entry:?} {bytes:02x?}"));
        Ok(())
    }
}

impl<'f, B: ?Sized> BodyHook<'f, B> for Shown {
    const SHOWS: bool = true;

    fn body(
        &mut self,
        site: ChainSite,
        id: u64,
        _body: &B,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.0.push(format!("body {site:?} {id:#x} {bytes:02x?}"));
        Ok(())
    }
}

/// What `frame` reads as by the hook's own walk, and by the document's set.
fn both(frame: &[u8]) -> [String; 2] {
    let by_cursor = {
        let (mut view, mut shown) = (CodecArmDeclareView::new(), Shown(Vec::new()));
        let mut cursor = SceCursor::new(frame);
        let read = CodecArmDeclareView::decode_with(&mut cursor, &mut view, &mut shown);
        format!("{read:?} {view:?} {:?} {:?}", cursor.refused(), shown.0)
    };
    let by_document = {
        let (mut view, mut shown) = (CodecArmDeclareView::new(), Shown(Vec::new()));
        let mut cursor = SceCursor::new(frame);
        let read = cursor.read_frame_by(ByDocument, &mut shown, |reader, hook| {
            CodecArmDeclareView::read_into_with(reader, &mut view, hook)
        });
        format!("{read:?} {view:?} {:?} {:?}", cursor.refused(), shown.0)
    };
    [by_cursor, by_document]
}

fn main() {
    // After an entry's head: nothing; a body of the kept codec, whole, short,
    // of a byte it does not read, and of a number of ten bytes; what follows a
    // number, a run and no body at all, the head of another entry among it.
    let long = [0x0Bu8, 0x07, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01];
    let after: [&[u8]; 8] = [
        &[],
        &[0x00],
        &[0x02, 0x07, 0x09],
        &[0x01, 0x07],
        &[0x03, 0x07, 0x09, 0x00],
        &long,
        &[0x02, 0x07, 0x09, 0x5F, 0x02, 0x07, 0x09],
        &[0x5F, 0x02, 0x07, 0x09],
    ];
    let (mut frames, mut differ, mut whole, mut refused) = (0u32, 0u32, 0u32, 0u32);
    let mut every = 0xCBF2_9CE4_8422_2325u64;
    for mid in [0x01u8, 0x03, 0x05, 0x07, 0x00, 0x02, 0x04, 0x06] {
        for head in 0..=255u8 {
            for tail in after {
                let mut frame = vec![0x1E, 0x80 | mid, 0x05];
                if mid % 2 == 0 {
                    // The identifier of the wire expression.
                    frame.push(0x0B);
                }
                let start = frame.len();
                frame.push(head);
                frame.extend_from_slice(tail);
                // The frame whole, and cut at each byte of the kept body's
                // entry.
                let cuts = if head & 0x7F == 0x5F { start } else { frame.len() };
                for end in cuts..=frame.len() {
                    let [by_cursor, by_document] = both(&frame[..end]);
                    frames += 1;
                    differ += u32::from(by_cursor != by_document);
                    whole += u32::from(by_document.starts_with("Ok"));
                    refused += u32::from(by_document.starts_with("Err(ChainEntryRefused)"));
                    for byte in by_document.bytes() {
                        every = (every ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3);
                    }
                }
            }
        }
    }
    println!(
        "frames {frames} differ {differ} whole {} refused {}",
        whole > 0,
        refused > 0
    );
    println!("said {every:016x}");
}
"#;

/// The entry a site reads in place is read as the walk reads it: over a chain of
/// every head byte before the bodies an arm keeps, judges and refuses, cut at
/// every byte, each arm reads by the document's own set what it reads by the
/// hook's own walk, whether its build names a chain or none, on the hot path and
/// off it; and what is read is the same in all four.
///
/// Turns red where `SoleLast::begins` takes an entry that is another or not the
/// last, where the read of it in place judges, keeps or shows it otherwise, or
/// answers what is left of a frame it refuses, or where the read held in place
/// of a hot entry differs from its entry point.
#[test]
fn every_arm_reads_every_frame_alike_whether_its_build_names_a_chain_or_none() {
    if !rustc_present() {
        return;
    }
    let documents = documents(true);
    let mut said = Vec::new();
    for build in PRINTED {
        for named in [true, false] {
            let dir = tempfile::tempdir().expect("a scratch folder");
            let set = naming(dir.path(), &documents, build, named);
            let printed = run_with(&dir.path().join("build"), &set, READS_EVERY_WAY);
            assert_eq!(printed.len(), 2, "{} named {named}: {printed:?}", build.0);
            said.push((build.0, named, printed));
        }
    }
    // Eight arms, each head byte before each of the eight tails, and for the two
    // heads of the kept body's entry each cut of it besides.
    let cut: usize = [0usize, 1, 3, 2, 4, 12, 7, 4]
        .iter()
        .map(|tail| tail + 1)
        .sum();
    let frames = 8 * (256 * 8 + 2 * cut);
    for (build, named, printed) in &said {
        assert_eq!(
            printed[0],
            format!("frames {frames} differ 0 whole true refused true"),
            "{build} named {named}"
        );
        assert_eq!(
            printed[1], said[0].2[1],
            "{build} named {named} reads otherwise than {} named {}",
            said[0].0, said[0].1
        );
    }
}

/// What reads each arm of the set: the frames below, by the arm's document and,
/// the last, by the set of its document that refuses a body's unread bytes.
const READS_EACH_ARM: &str = r#"
use ::sce_forge_runtime::codec::{BodyHook, ChainHook, ChainSite, EntryRefused, SceCursor};
use codec_arm_declare::{CodecArmDeclareView, CodecArmDeclareViewVariant as Arm};

/// The codec whose chain each entry was shown at, in order, by the name the
/// set's one function answers for its site.
struct Sites(Vec<&'static str>);

impl<'f> ChainHook<'f, codec_walks_entry::CodecWalksEntryView<'f>> for Sites {
    fn entry(
        &mut self,
        site: ChainSite,
        _entry: &codec_walks_entry::CodecWalksEntryView<'f>,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        let (codec, _) = shared_bodies::chain_site_name(site).expect("a chain of the set");
        self.0.push(codec);
        Ok(())
    }
}

impl<'f, B: ?Sized> BodyHook<'f, B> for Sites {
    const SHOWS: bool = false;
}

/// The identifier the arm the declaration `frame` holds, the number of the body
/// it keeps and where its entries were shown; or why the frame is refused.
fn read(frame: &[u8]) -> String {
    let mut sites = Sites(Vec::new());
    let mut view = CodecArmDeclareView::new();
    if let Err(why) =
        CodecArmDeclareView::decode_with(&mut SceCursor::new(frame), &mut view, &mut sites)
    {
        return format!("{why:?}");
    }
    let (id, kept) = match &view.body {
        Arm::CodecArmDeclResource(v) => (v.id, None),
        Arm::CodecArmUndeclResource(v) => (v.id, None),
        Arm::CodecArmUndeclSubscriber(v) => (v.id, v.resource.as_option().map(|body| body.sn)),
        Arm::CodecArmUndeclQueryable(v) => (v.id, v.resource.as_option().map(|body| body.sn)),
        Arm::CodecArmUndeclToken(v) => (v.id, v.resource.as_option().map(|body| body.sn)),
        Arm::CodecArmDeclSubscriber(v) => (v.id, None),
        Arm::CodecArmDeclQueryable(v) => (v.id, None),
        Arm::CodecArmDeclToken(v) => (v.id, None),
        _ => (u64::MAX, None),
    };
    format!("{id} {kept:?} {}", sites.0.join(","))
}

fn main() {
    // The number 3, of the identity 1, which need not be understood; the body
    // of 0xF, which must be, its length 2, its byte 7 and its number 9; and
    // the first before the second, its flag that another follows set.
    let entries: [&[u8]; 3] = [
        &[0x21, 0x03],
        &[0x5F, 0x02, 0x07, 0x09],
        &[0xA1, 0x03, 0x5F, 0x02, 0x07, 0x09],
    ];
    for mid in [0x01u8, 0x03, 0x05, 0x07, 0x00, 0x02, 0x04, 0x06] {
        let mut said = Vec::new();
        for chain in entries {
            let mut frame = vec![0x1E, 0x80 | mid, 0x05];
            if mid % 2 == 0 {
                // The identifier of the wire expression.
                frame.push(0x0B);
            }
            frame.extend_from_slice(chain);
            said.push(read(&frame));
        }
        println!("{mid}: {}", said.join(" | "));
    }
    // The body of 0xF whose length is 3, its last byte read by no codec.
    let unread = [0x87u8, 0x05, 0x5F, 0x03, 0x07, 0x09, 0x00];
    let by = |mut cursor: SceCursor<'_>| {
        codec_arm_undecl_token::CodecArmUndeclTokenView::decode(&mut cursor)
            .map(|view| view.resource.as_option().map(|body| body.sn))
    };
    println!("document {:?}", by(SceCursor::new(&unread)));
    println!(
        "strict {:?}",
        by(SceCursor::new(&unread).admitting(&codec_arm_undecl_token::ADMISSION_STRICT))
    );
}
"#;

/// Each arm is judged by the identities it knows and keeps what its document
/// keeps, though the arms of a shape are read by one body: an entry that need
/// not be understood is shown, at that arm's own site, by the one arm that knows
/// it, and read past unshown by every other; the entry of 0xF is refused by the
/// arms that do not know it and its body kept by those that do, alone or after
/// another; and a set of an arm's document judges the arm's read.
///
/// Turns red where the one body reads by the rule of another arm's site, where
/// it makes a keep of its own beside the one it is handed, or where an arm
/// hands it the keep of another place.
#[test]
fn each_arm_is_judged_by_its_own_identities_and_keeps_its_own_body() {
    if !rustc_present() {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = generated(dir.path(), &documents(true));
    let printed = run_with(&dir.path().join("build"), &set, READS_EACH_ARM);
    let refused = "ChainEntryRefused";
    // What each arm reads of the entry it need not understand, which its hook is
    // shown where it knows it, and of the entry of 0xF, alone and after that one.
    let keeps = |(name, mid): Arm| format!("{mid}: 5 None  | 5 Some(9) {name} | 5 Some(9) {name}");
    let refuses =
        |(_, mid): Arm, shown: &str| format!("{mid}: 5 None {shown} | {refused} | {refused}");
    let [undecl_resource, undecl_subscriber, undecl_queryable, undecl_token] = UNDECLARATIONS;
    let [decl_resource, decl_subscriber, decl_queryable, decl_token] = DECLARATIONS;
    assert_eq!(
        printed,
        [
            refuses(undecl_resource, ""),
            keeps(undecl_subscriber),
            keeps(undecl_queryable),
            keeps(undecl_token),
            refuses(decl_resource, ""),
            refuses(decl_subscriber, ""),
            refuses(decl_queryable, decl_queryable.0),
            refuses(decl_token, ""),
            "document Ok(Some(9))".to_string(),
            format!("strict Err({refused})"),
        ]
    );
}

/// What reads the wire expression of each declaration: the side it was read by,
/// its identifier and whether it holds a suffix, for each value of the header's
/// bits 5 and 6.
const READS_EACH_SIDE: &str = r#"
use ::sce_forge_runtime::codec::SceCursor;
use codec_arm_declare::{CodecArmDeclareView, CodecArmDeclareViewVariant as Arm};
use codec_arm_wireexpr::{CodecArmWireexprView, CodecArmWireexprViewVariant as Side};

fn side(expression: &CodecArmWireexprView<'_>) -> String {
    match &expression.body {
        Side::CodecArmWireexprLocal(v) => format!("local {} {}", v.id, v.suffix.is_some()),
        Side::CodecArmWireexprNonlocal(v) => format!("other {} {}", v.id, v.suffix.is_some()),
    }
}

fn main() {
    for mid in [0x00u8, 0x02, 0x04, 0x06] {
        let mut said = Vec::new();
        for flags in [0x00u8, 0x20, 0x40, 0x60] {
            // The identifier 5, then the expression: its identifier 11 and,
            // where N says so, a suffix of one byte.
            let mut frame = vec![0x1E, flags | mid, 0x05, 0x0B];
            if flags & 0x20 != 0 {
                frame.extend_from_slice(&[0x01, b'a']);
            }
            // The place holds what a frame of the other side left there.
            let mut view = CodecArmDeclareView::new();
            let held = [0x1E, 0x20 | (flags ^ 0x40) | mid, 0x05, 0x0C, 0x01, b'b'];
            CodecArmDeclareView::decode_into(&mut SceCursor::new(&held), &mut view)
                .expect("a frame of the other side");
            let read = CodecArmDeclareView::decode_into(&mut SceCursor::new(&frame), &mut view);
            said.push(match (read, &view.body) {
                (Err(why), _) => format!("{why:?}"),
                (Ok(()), Arm::CodecArmDeclResource(v)) => side(&v.keyexpr),
                (Ok(()), Arm::CodecArmDeclSubscriber(v)) => side(&v.keyexpr),
                (Ok(()), Arm::CodecArmDeclQueryable(v)) => side(&v.keyexpr),
                (Ok(()), Arm::CodecArmDeclToken(v)) => side(&v.keyexpr),
                (Ok(()), _) => "another arm".to_string(),
            });
        }
        println!("{mid}: {}", said.join(" | "));
    }
}
"#;

/// Each declaration's wire expression is read by the side its own header says:
/// the bit `M` of the three whose documents name it, and, whatever that bit
/// holds, the arm the expression holds by default of the one of a resource,
/// whose document has no such flag; and by the input each names alike, into a
/// place that held the other side.
///
/// Turns red where a view hands the body the input of another, where
/// `HandedInput::constant` keeps a bit of the field, or where the body reads
/// the expression into a place of its own.
#[test]
fn each_declaration_reads_its_expression_by_the_side_its_own_header_says() {
    if !rustc_present() {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = generated(dir.path(), &documents(true));
    let printed = run_with(&dir.path().join("build"), &set, READS_EACH_SIDE);
    let by_the_header = "other 11 false | other 11 true | local 11 false | local 11 true";
    let by_default = "local 11 false | local 11 true | local 11 false | local 11 true";
    assert_eq!(
        printed,
        [
            format!("0: {by_default}"),
            format!("2: {by_the_header}"),
            format!("4: {by_the_header}"),
            format!("6: {by_the_header}"),
        ]
    );
}
