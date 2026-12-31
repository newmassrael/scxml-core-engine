// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0225, D4, amendment of 2026-12-20: the arms of a dispatching codec
//! that are one shape are read by one body of the set's module of shared
//! bodies, whatever the build makes of them: a view that reaches no chain as
//! one that does, a view that keeps an entry of its chain, an arm on the
//! build's hot path, whose forms held in place stay its own, and an arm the
//! build lists as a table whose forms no table states, which every build
//! prints.
//!
//! Two sets are generated as a build generates one ([`common::shared_set`]).
//! The tree's declaration set (`codec_zenoh_declare` and every document it
//! reads), whose undeclarations of a subscriber, a queryable and a token read
//! one identifier and one optional extension body alike, and whose
//! declarations of a subscriber and a token read one identifier and one wire
//! expression alike; none of them reaches a chain. And a dispatcher of four
//! undeclarations the test writes, each an identifier and a chain of the
//! tree's extension entry its caller's `Z` gates, which keeps the entry of the
//! key expression, three of one shape and the key expression's of a narrower
//! identifier. Each set is compiled with `rustc`, and the dispatcher's frames
//! are read through each arm so its hook is shown the entry at that arm's own
//! site.

use crate::common;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::shared_set::{
    compile_alone, flat, generated, generated_with, rustc_present, GeneratedSet,
};
use sce_build::forge::body_reads::{BodyReadSites, ColdCodecs, InlineDecode};
use sce_build::ForgeCompileOptions;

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

/// The tree's declaration set: the envelope, its dispatcher of nine arms and
/// every document they read.
const DECLARATION_SET: [&str; 18] = [
    "codec_zenoh_declare",
    "codec_zenoh_ext_entry",
    "codec_zenoh_ext_unit",
    "codec_zenoh_ext_zint",
    "codec_zenoh_ext_zbuf",
    "codec_zenoh_declaration",
    "codec_zenoh_decl_kexpr",
    "codec_zenoh_wireexpr",
    "codec_zenoh_undecl_kexpr",
    "codec_zenoh_decl_subscriber",
    "codec_zenoh_undecl_subscriber",
    "codec_zenoh_decl_ext_keyexpr",
    "codec_zenoh_decl_ext_keyexpr_inner",
    "codec_zenoh_decl_queryable",
    "codec_zenoh_undecl_queryable",
    "codec_zenoh_decl_token",
    "codec_zenoh_undecl_token",
    "codec_zenoh_decl_final",
];

/// The undeclarations of the dispatcher the test writes, by name and the width
/// of their identifier: the first three of one shape, the last of another.
const UNDECLARATIONS: [(&str, u32); 4] = [
    ("codec_arm_undecl_subscriber", 32),
    ("codec_arm_undecl_queryable", 32),
    ("codec_arm_undecl_token", 32),
    ("codec_arm_undecl_kexpr", 16),
];

/// The dispatcher of the undeclarations.
const DISPATCHER: &str = "codec_arm_declaration";

/// The arms of one shape of the dispatcher.
const SHAPED_ARMS: [&str; 3] = [
    "codec_arm_undecl_subscriber",
    "codec_arm_undecl_queryable",
    "codec_arm_undecl_token",
];

/// An undeclaration named `name`: an identifier of `bits` bits and a chain
/// of the tree's extension entry, present where its caller's `Z` is set,
/// that admits the key expression's entry (identity 0xF of a buffer, its
/// mandatory mark set) and keeps it.
fn undeclaration(name: &str, bits: u32) -> (String, String) {
    (
        name.to_string(),
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <sce:import src="codec_zenoh_ext_entry.scxml" kind="codec" as="codec_zenoh_ext_entry"/>
  <sce:flag-inputs>
    <sce:flag-input name="Z" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="id" sce:type="uint{bits}" sce:byte="0" sce:bit-size="vle"/>
    <sce:tlv-chain id="extensions" type="codec_zenoh_ext_entry" sce:byte="1"
                   sce:present-if="Z" max-depth="4"
                   terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header" entry-id-except="header.Z"
                   unknown-mandatory="refuse" mandatory-flag="header.M">
      <sce:known id="0x4f" mandatory="true" keep="keyexpr"/>
    </sce:tlv-chain>
  </datamodel>
</scxml>"#
        ),
    )
}

/// The dispatcher: a header of an identity and the flag `Z` each arm is
/// handed, and a variant of the undeclarations on the identity.
fn dispatcher() -> (String, String) {
    let imports: String = UNDECLARATIONS
        .iter()
        .map(|(name, _)| {
            format!(
                r#"  <sce:import src="{name}.scxml" kind="codec" as="{name}">
    <sce:flag-bind input="Z" source="header.Z"/>
  </sce:import>
"#
            )
        })
        .collect();
    (
        DISPATCHER.to_string(),
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{DISPATCHER}">
{imports}  <sce:import src="codec_zenoh_decl_final.scxml" kind="codec" as="codec_zenoh_decl_final"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5"/>
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:variant tag="header.mid">
      <sce:arm value="0x01" type="codec_arm_undecl_kexpr"/>
      <sce:arm value="0x03" type="codec_arm_undecl_subscriber"/>
      <sce:arm value="0x05" type="codec_arm_undecl_queryable"/>
      <sce:arm value="0x07" type="codec_arm_undecl_token"/>
      <sce:arm value="0x1a" type="codec_zenoh_decl_final" default="true"/>
      <sce:default type="codec_zenoh_decl_final"/>
    </sce:variant>
  </datamodel>
</scxml>"#
        ),
    )
}

/// The dispatcher's set: the tree's extension entry and what it reads, the
/// closing body, the undeclarations and the dispatcher.
fn dispatcher_set() -> Vec<(String, String)> {
    [
        "codec_zenoh_ext_entry",
        "codec_zenoh_ext_unit",
        "codec_zenoh_ext_zint",
        "codec_zenoh_ext_zbuf",
        "codec_zenoh_decl_final",
    ]
    .iter()
    .copied()
    .map(fixture)
    .chain(
        UNDECLARATIONS
            .iter()
            .map(|(name, bits)| undeclaration(name, *bits)),
    )
    .chain(std::iter::once(dispatcher()))
    .collect()
}

/// A build of a set: its name and the options it makes of the set's sites.
type Build = (&'static str, fn(BodyReadSites) -> ForgeCompileOptions);

/// The builds of the dispatcher's set: one that names no hot root; one whose
/// hot root is the dispatcher, so every arm is hot; and, naming none hot, one
/// that makes its cold codecs tables, which no undeclaration can be (its
/// caller hands it a flag), one that keeps them printed, and one that makes
/// each the smaller of its forms.
fn builds() -> [Build; 5] {
    fn listed(sites: BodyReadSites, hot: &[&str], cold_codecs: ColdCodecs) -> ForgeCompileOptions {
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
    }
    [
        ("no hot root", |sites| ForgeCompileOptions {
            views: true,
            body_reads: sites,
            ..ForgeCompileOptions::default()
        }),
        ("the dispatcher hot", |sites| {
            listed(sites, &[DISPATCHER], ColdCodecs::Tables)
        }),
        ("none hot, tables", |sites| {
            listed(sites, &[], ColdCodecs::Tables)
        }),
        ("none hot, printed", |sites| {
            listed(sites, &[], ColdCodecs::Printed)
        }),
        ("none hot, the smaller form", |sites| {
            listed(sites, &[], ColdCodecs::Smaller)
        }),
    ]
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

/// The types the module of shared bodies `module` declares.
fn declared_types(module: &str) -> Vec<String> {
    module
        .split("pub(super) struct ")
        .skip(1)
        .map(|after| {
            after
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect()
        })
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

/// The tree's declaration set: the undeclarations of a subscriber, a queryable
/// and a token read by one body, the declarations of a subscriber and a token
/// by another, each a type of the module of shared bodies whose read is handed
/// no site and no hook, since none of them reaches a chain. The declaration of
/// a queryable, whose fields are others, and the two of a key expression,
/// whose identifier is narrower, read by their own.
///
/// Turns red where `generator.rs` gives a view a shape only where its read
/// reaches a chain (`view_shape` under `codec_self_view_reaches_chain`), or
/// where `shared_view.rs.jinja2` or `codec.rs.jinja2` print the read of a
/// view that reaches no chain otherwise than one body each calls, or where the
/// body answers a field it could store where the view holds it.
#[test]
fn the_arms_of_the_declaration_of_one_shape_are_read_by_one_body() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let documents: Vec<(String, String)> = DECLARATION_SET.iter().copied().map(fixture).collect();
    let set = generated_with(dir.path(), &documents, |sites| ForgeCompileOptions {
        views: true,
        body_reads: sites,
        ..ForgeCompileOptions::default()
    });
    let declared = declared_types(&set.shared);
    assert_eq!(
        declared.len(),
        2,
        "the module of shared bodies holds two reads:\n{}",
        set.shared
    );
    let undeclared = one_body_of(
        &set,
        &[
            "codec_zenoh_undecl_subscriber",
            "codec_zenoh_undecl_queryable",
            "codec_zenoh_undecl_token",
        ],
        "no hot root",
    );
    let declared_by = one_body_of(
        &set,
        &["codec_zenoh_decl_subscriber", "codec_zenoh_decl_token"],
        "no hot root",
    );
    assert_ne!(undeclared, declared_by, "two shapes read by one body");
    for body in [&undeclared, &declared_by] {
        assert!(
            declared.contains(body),
            "{body} is not in the module:\n{}",
            set.shared
        );
    }
    let module = flat(set.shared_without_names());
    assert!(
        module.contains("pub(super) fn read_into(cursor: &mut SceReader<")
            && !module.contains("_hook: &mut H")
            && !module.contains("codec_zenoh_undecl")
            && !module.contains("CodecZenohUndecl")
            && !module.contains("codec_zenoh_decl_subscriber")
            && !module.contains("CodecZenohDeclToken"),
        "the reads of the module take a hook or name a codec that calls them:\n{module}"
    );
    for name in [
        "codec_zenoh_undecl_subscriber",
        "codec_zenoh_undecl_queryable",
        "codec_zenoh_undecl_token",
    ] {
        let code = flat(set.code(name));
        assert!(
            code.contains(&format!(
                "super::shared_bodies::{undeclared}::read_into(cursor, z, &mut _out.id, \
                 &mut _out.ext_keyexpr)"
            )),
            "{name} does not read by the body of its shape:\n{code}"
        );
    }
    // Each field stands in the view, whose place the view hands the body
    // (docs/adr/0225, D4, amendment of 2026-12-28): the identifier is stored
    // there and the wire expression read there, so the body answers nothing.
    for body in [&undeclared, &declared_by] {
        assert!(
            module.contains(&format!("pub(super) struct {body};")),
            "the read {body} holds fields of its own:\n{module}"
        );
    }
    assert!(
        !module.contains("-> Self") && module.contains("*_place_id = id;"),
        "a read of the module answers a value, or does not store the identifier in its \
         place:\n{module}"
    );
    for name in ["codec_zenoh_decl_subscriber", "codec_zenoh_decl_token"] {
        let code = flat(set.code(name));
        assert!(
            code.contains(&format!(
                "super::shared_bodies::{declared_by}::read_into(cursor, n, &mut _out.id, \
                 &mut _out.wireexpr)"
            )),
            "{name} does not hand the body of its shape the place of its fields:\n{code}"
        );
    }
    for name in [
        "codec_zenoh_decl_queryable",
        "codec_zenoh_decl_kexpr",
        "codec_zenoh_undecl_kexpr",
    ] {
        let code = flat(set.code(name));
        assert!(
            shaped_views(&code).is_empty(),
            "{name}, of a shape of its own, reads by a shared body:\n{code}"
        );
    }
}

/// The tree's declaration set compiles, every warning denied, with its arms
/// read by the bodies of their shapes.
///
/// Turns red where `shared_view.rs.jinja2` keeps a read out of line, prints a
/// read that reaches no chain with a name it does not carry, or where `codec.rs.jinja2` hands the one
/// body a place of another type than the one it stores.
#[test]
fn the_declaration_set_compiles_with_its_arms_read_by_one_body() {
    if !rustc_present() {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch folder");
    let documents: Vec<(String, String)> = DECLARATION_SET.iter().copied().map(fixture).collect();
    let set = generated_with(dir.path(), &documents, |sites| ForgeCompileOptions {
        views: true,
        body_reads: sites,
        ..ForgeCompileOptions::default()
    });
    assert!(!set.shared.is_empty(), "the set shares a read");
    assert!(
        !set.shared.contains("#[inline(never)]"),
        "a read of the set's views is out of line by the generator's word:\n{}",
        set.shared
    );
    if let Err(refusal) = compile_alone(&dir.path().join("build"), &set, &DECLARATION_SET) {
        panic!("the declaration set does not compile:\n{refusal}");
    }
}

/// A codec that holds three bodies where it stands, each where a flag of its
/// header says: a token's declaration of the tree, one of a shape the set reads
/// by one body, a queryable's, of a shape of its own, and a run of text
/// ([`runs`]).
const HOLDER: &str = "codec_arm_holder";

/// Two codecs of one shape, each its own view: a run of text and its length,
/// with no list, no body and no variant of a codec.
const RUNS: [&str; 2] = ["codec_arm_run_of_ours", "codec_arm_run_of_theirs"];

/// The documents of [`RUNS`].
fn runs() -> impl Iterator<Item = (String, String)> {
    RUNS.into_iter().map(|name| {
        (
            name.to_string(),
            format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <datamodel>
    <sce:field id="run_len" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
    <sce:field id="run" sce:type="string" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="run_len" sce:max-size="64"/>
  </datamodel>
</scxml>"#
            ),
        )
    })
}

/// The document of [`HOLDER`].
fn holder() -> (String, String) {
    (
        HOLDER.to_string(),
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{HOLDER}">
  <sce:import src="codec_zenoh_decl_token.scxml" kind="codec" as="codec_zenoh_decl_token">
    <sce:flag-bind input="N" source="header.N"/>
  </sce:import>
  <sce:import src="codec_zenoh_decl_queryable.scxml" kind="codec" as="codec_zenoh_decl_queryable">
    <sce:flag-bind input="N" source="header.M"/>
    <sce:flag-bind input="Z" source="header.Z"/>
  </sce:import>
  <sce:import src="codec_arm_run_of_ours.scxml" kind="codec" as="codec_arm_run_of_ours"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="T" bit="0"/>
      <sce:flag name="Q" bit="1"/>
      <sce:flag name="R" bit="2"/>
      <sce:flag name="N" bit="5"/>
      <sce:flag name="M" bit="6"/>
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:embed id="token" type="codec_zenoh_decl_token" sce:byte="1" sce:present-if="header.T"/>
    <sce:embed id="queryable" type="codec_zenoh_decl_queryable" sce:byte="2"
               sce:present-if="header.Q"/>
    <sce:embed id="run" type="codec_arm_run_of_ours" sce:byte="3" sce:present-if="header.R"/>
  </datamodel>
</scxml>"#
        ),
    )
}

/// A place that holds a body that embeds one is read into where it stands by
/// what the body's codec is, whatever its set shares: each arm of the tree's declaration embeds
/// a body, so none is made of a value read, in a set that reads the arms of a
/// shape by one body, which the view hands the place of the embedded one
/// (docs/adr/0225, D4, amendment of 2026-12-28), as where each document is
/// generated alone. So are a gated body of such a shape, one of a shape of its
/// own, and one of a codec that is its own view, though its set holds another
/// of its shape: no one body reads the two (docs/adr/0227, amendment of
/// 2026-12-27).
///
/// Turns red where `CodecModel::view_is_read_by_value` answers `true` for a
/// codec that embeds a body, whose default is then made in a value its place
/// does not hold.
#[test]
fn a_body_that_embeds_one_is_read_where_it_stands_whatever_its_set_shares() {
    let documents: Vec<(String, String)> = DECLARATION_SET
        .iter()
        .copied()
        .map(fixture)
        .chain(runs())
        .chain(std::iter::once(holder()))
        .collect();
    let arms = [
        "DeclSubscriber",
        "DeclToken",
        "UndeclSubscriber",
        "UndeclQueryable",
        "UndeclToken",
        "DeclKexpr",
        "UndeclKexpr",
        "DeclQueryable",
    ];
    for as_a_set in [true, false] {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let set = generated(dir.path(), &documents, as_a_set);
        let parent = flat(set.code("codec_zenoh_declaration"));
        for name in arms {
            let whole = format!(
                "=> _out.body = CodecZenohDeclarationViewVariant::CodecZenoh{name}(\
                 CodecZenoh{name}View::read_with(cursor,"
            );
            let first = format!(
                "_out.body = CodecZenohDeclarationViewVariant::CodecZenoh{name}(\
                 CodecZenoh{name}View::default());"
            );
            assert_eq!(
                (parent.contains(&whole), parent.contains(&first)),
                (false, true),
                "the arm of CodecZenoh{name}, which embeds a body, is not read where it \
                 stands (as a set: {as_a_set}):\n{parent}"
            );
        }
        let held = flat(set.code(HOLDER));
        assert_eq!(
            (
                held.contains("_out.token.set(CodecZenohDeclTokenView::read_with(cursor,"),
                held.contains("_out.token.get_or_insert_with(CodecZenohDeclTokenView::default)"),
            ),
            (false, true),
            "the gated body of a shape that embeds a body is not read where it stands \
             (as a set: {as_a_set}):\n{held}"
        );
        assert!(
            held.contains(
                "_out.queryable.get_or_insert_with(CodecZenohDeclQueryableView::default)"
            ),
            "the gated body of a shape of its own is not read where it stands \
             (as a set: {as_a_set}):\n{held}"
        );
        assert_eq!(
            (
                held.contains("_out.run.get_or_insert_with(CodecArmRunOfOursView::default)"),
                held.contains("_out.run.set(CodecArmRunOfOursView::read_with(cursor,"),
            ),
            (true, false),
            "the gated body that is its own view is not read where it stands \
             (as a set: {as_a_set}):\n{held}"
        );
        if as_a_set && rustc_present() {
            let names: Vec<&str> = documents.iter().map(|(name, _)| name.as_str()).collect();
            if let Err(refusal) = compile_alone(&dir.path().join("build"), &set, &names) {
                panic!("the set does not compile:\n{refusal}");
            }
        }
    }
}

/// The call of the extension entry's one walk, which a body that scans a chain
/// of it by the rule of its site makes.
const SCANS_BY_THE_ONE_WALK: &str =
    "ChainHook::walk::<super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk,";

/// Whether `code`, an arm's module flattened, holds the loop of its chain in
/// place: a read of it scans by the walk the chain's entry holds in place. The
/// walk held in place that a hot arm's module writes of its own view is that of
/// a list of arms, which no set here has, and is no loop of the arm's chain.
fn holds_its_chains_loop(code: &str) -> bool {
    code.contains("CodecZenohExtEntryHeldWalk")
}

/// In every build, the three undeclarations of one shape read by one body of
/// the module of shared bodies, each handing it the rule of its own chain's
/// site and the keep of its walk; the body walks the chain, each arm keeps the
/// key expression's entry in its own place by that keep, so the body holds none
/// and names no field of an arm's, and no arm walks the chain in the body of
/// its entry points. In the build whose hot root
/// is the dispatcher, each arm still holds its own form held in place, which
/// walks by the entry's one walk and holds no loop: naming a codec hot holds
/// none of its chains' (docs/adr/0225, D7, eleventh amendment). The key
/// expression's undeclaration, of a narrower identifier, reads by its own.
///
/// Turns red where `rust_view_shared` of `generator.rs` refuses a hot body, or
/// a codec the build lists as a table whose forms no table states (`own.table`
/// in place of the form it is read by), where it holds the loop of a chain
/// at a hot site, or where `SetViewReads::hands_the_keep_of` answers for no
/// chain, so the body makes the keep of an arm's own entry, and where the one
/// body forbids the compiler to hold it in an arm's read (`#[inline(never)]`).
#[test]
fn the_arms_of_one_shape_share_one_body_in_every_build() {
    for (build, options) in builds() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let set = generated_with(dir.path(), &dispatcher_set(), options);
        let declared = declared_types(&set.shared);
        assert_eq!(
            declared.len(),
            1,
            "the module of shared bodies holds one read ({build}):\n{}",
            set.shared
        );
        let body = one_body_of(&set, &SHAPED_ARMS, build);
        assert_eq!(
            declared[0], body,
            "the arms read by a body the module does not hold ({build})"
        );
        let module = flat(&set.shared);
        assert!(
            module.contains("#[inline] ") && !module.contains("#[inline(never)]"),
            "sharing the source of a read must leave the compiler to decide whether a view's \
             read calls it ({build}):\n{module}"
        );
        assert!(
            module.contains(
                "ChainHook::walk::<super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, _,"
            ) && module.contains("_rule_extensions: ::sce_forge_runtime::codec::ChainSiteRule<A0>")
                && module.contains("_keep_extensions: &mut ::sce_forge_runtime::codec::Kept<")
                && !module.contains("keyexpr")
                && !module.contains("HeldWalk"),
            "the module's read does not walk the chain by the rule and the keep it is handed, \
             by the entry's entry points ({build}):\n{module}"
        );
        for name in SHAPED_ARMS {
            let code = flat(set.code(name));
            let site = format!("{}_EXTENSIONS_SITE_RULE", name.to_ascii_uppercase());
            assert!(
                code.contains(&format!(
                    "super::shared_bodies::{body}::read_into_with(cursor, z, {site}, \
                     &mut _keep_extensions, &mut _out.id, &mut _out.extensions, _hook)"
                )),
                "{name} does not read by the body of its shape with the rule of its own site \
                 and its own keep ({build}):\n{code}"
            );
            assert!(
                code.contains("[&mut _out.keyexpr]"),
                "{name} does not keep the key expression's entry in its own place \
                 ({build}):\n{code}"
            );
            assert_eq!(
                code.matches(SCANS_BY_THE_ONE_WALK).count(),
                usize::from(build == "the dispatcher hot"),
                "{name} scans its chain itself otherwise than in the form held in place of a \
                 hot body ({build}):\n{code}"
            );
            assert!(
                !holds_its_chains_loop(&code),
                "{name} holds the loop of its chain ({build}):\n{code}"
            );
        }
        // Each arm keeps an entry in its own place, so the dispatcher reads it
        // there and never as a value (docs/adr/0227, amendment of 2026-12-22).
        let parent = flat(set.code(DISPATCHER));
        for arm in [
            "UndeclSubscriber",
            "UndeclQueryable",
            "UndeclToken",
            "UndeclKexpr",
        ] {
            assert!(
                parent.contains(&format!("CodecArm{arm}View::read_into_with(cursor, _b,"))
                    && !parent.contains(&format!("CodecArm{arm}View::read_with(cursor,")),
                "the arm of CodecArm{arm}, which keeps an entry, is not read where it stands \
                 ({build}):\n{parent}"
            );
        }
        let narrow = flat(set.code("codec_arm_undecl_kexpr"));
        assert!(
            shaped_views(&narrow).is_empty() && narrow.contains("ChainHook::walk::<"),
            "codec_arm_undecl_kexpr, of another shape, does not read by its own body \
             ({build}):\n{narrow}"
        );
    }
}

/// A build of the dispatcher's set that names the chain of the first arm of the
/// shape for its last entry to be read in place: what it is called, its hot
/// roots, what it makes of its cold codecs, and how many of the shape's arms the
/// name reaches, the named one first.
type NamingBuild = (&'static str, &'static [&'static str], ColdCodecs, usize);

/// The builds that name it: ones whose arms are printed alike, all off the hot
/// path and printed or all on it, whose one body the name reaches; and ones that
/// print the named arm otherwise than the other two, as the one it keeps printed
/// beside two its lists make tables, which no table states, and as the one hot
/// arm, whose body is its own.
const NAMING: [NamingBuild; 4] = [
    ("no codec hot, printed", &[], ColdCodecs::Printed, 3),
    ("the dispatcher hot", &[DISPATCHER], ColdCodecs::Tables, 3),
    ("no codec hot, tables", &[], ColdCodecs::Tables, 1),
    ("the arm hot", &[SHAPED_ARMS[0]], ColdCodecs::Tables, 1),
];

/// The name of one arm's chain reaches the chains of the arms read by one body
/// with it, which admit the same (docs/adr/0225, D7, fifteenth amendment): the
/// three hand that body one rule, by which it reads the last entry in place, so
/// it is one read still. Where the build prints the named arm otherwise than the
/// other two, it reads by a body of its own and the name reaches it alone. No
/// read holds the loop of a chain: each calls the walk its set shares for every
/// frame the site does not read. The dispatcher, whose chain is none, says
/// nothing of it, and the walk of the entry has a read in place of its own where
/// the entry is hot. The set compiles in each build.
///
/// Turns red where `rust_reads_last_in_place` of `generator.rs` answers for a
/// view by its own name alone, so the arms of one body hand it rules of two
/// types and it is read twice, or for one the build prints in another form,
/// which is then read in place with no word of it, or where the read in place is
/// printed at a site by a walk held there.
#[test]
fn the_name_of_a_chain_reaches_the_arms_read_by_one_body_with_its_own() {
    let documents = dispatcher_set();
    let names: Vec<&str> = documents.iter().map(|(name, _)| name.as_str()).collect();
    let named = SHAPED_ARMS[0];
    for (build, roots, cold_codecs, reached) in NAMING {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let set = generated_with(dir.path(), &documents, |sites| {
            let lists = sites
                .hot_codecs(roots)
                .and_then(|lists| sites.inline_chains(lists, [format!("{named}.extensions")]))
                .unwrap_or_else(|e| {
                    panic!("{roots:?} and the chain of {named} are the set's: {e}")
                });
            ForgeCompileOptions {
                views: true,
                inline_decode: InlineDecode::Codecs(lists),
                cold_codecs,
                body_reads: sites,
                ..ForgeCompileOptions::default()
            }
        });
        for (at, name) in SHAPED_ARMS.into_iter().enumerate() {
            let code = flat(set.code(name));
            for said in [
                "::sce_forge_runtime::codec::SoleLast<",
                "::sce_forge_runtime::codec::SoleLast::new()",
                "read in place (`--inline-chain`)",
            ] {
                assert_eq!(
                    code.contains(said),
                    at < reached,
                    "{name} and `{said}` ({build}):\n{code}"
                );
            }
            assert!(
                !holds_its_chains_loop(&code),
                "{name} holds the loop of its chain ({build}):\n{code}"
            );
        }
        // The arms the name reaches read by one body, and those it does not by
        // another: the named one alone by its own, which is no body of the set.
        let (with_the_name, others) = SHAPED_ARMS.split_at(reached);
        let shared: Vec<String> = [with_the_name, others]
            .into_iter()
            .filter(|arms| arms.len() >= 2)
            .map(|arms| one_body_of(&set, arms, build))
            .collect();
        assert_eq!(
            declared_types(&set.shared),
            shared,
            "the module of shared bodies holds other than the reads of the shape ({build}):\n{}",
            set.shared
        );
        let module = flat(&set.shared);
        assert!(
            module.contains(SCANS_BY_THE_ONE_WALK)
                && module
                    .contains("_rule_extensions: ::sce_forge_runtime::codec::ChainSiteRule<A0>")
                && !module.contains("SoleLast"),
            "the read of the shape does not walk the chain by the rule it is handed \
             ({build}):\n{module}"
        );
        if reached == 1 {
            let code = flat(set.code(named));
            assert!(
                shaped_views(&code).is_empty() && code.contains(SCANS_BY_THE_ONE_WALK),
                "{named} does not read its chain by a body of its own ({build}):\n{code}"
            );
        }
        let parent = flat(set.code(DISPATCHER));
        assert!(
            !parent.contains("SoleLast") && !parent.contains("ChainHook::walk::<"),
            "the dispatcher reads an arm's chain ({build}):\n{parent}"
        );
        assert_eq!(
            set.code("codec_zenoh_ext_entry")
                .contains("fn read_into_in_place("),
            !roots.is_empty(),
            "the walk of the entry reads it in place otherwise than the entry is hot ({build})"
        );
        if !rustc_present() {
            continue;
        }
        if let Err(refusal) = compile_alone(&dir.path().join("build"), &set, &names) {
            panic!("the set does not compile ({build}):\n{refusal}");
        }
    }
}

/// The dispatcher's set compiles in the build that names it hot and in the one
/// that makes its cold codecs tables, and a frame of each undeclaration, read
/// through the dispatcher, reads its identifier, keeps the key expression's
/// entry and shows it to the hook at that undeclaration's own site, the three
/// of one shape by their one body.
///
/// Turns red where the one body is handed the rule of another arm's site, where
/// `codec.rs.jinja2` builds an arm's view of fields the body does not answer,
/// or where the body keeps no entry of the chain.
#[test]
fn each_arm_of_a_shape_shows_its_entry_at_its_own_site() {
    if !rustc_present() {
        return;
    }
    for (build, options) in builds() {
        if build != "the dispatcher hot" && build != "none hot, tables" {
            continue;
        }
        let dir = tempfile::tempdir().expect("a scratch folder");
        let set = generated_with(dir.path(), &dispatcher_set(), options);
        let mut program = String::new();
        for (name, code) in set.modules() {
            writeln!(
                program,
                "#[allow(dead_code, unused_imports)]\nmod {name} {{\n{code}\n}}"
            )
            .expect("write a module");
        }
        // The header of each arm's identity with `Z` set, the identifier 5,
        // and one entry, the key expression's (identity 0xF of a buffer, its
        // mandatory mark set, its `Z` clear), of one byte.
        program.push_str(
            r#"
use ::sce_forge_runtime::codec::{ChainHook, ChainSite, EntryRefused, SceCursor};
use codec_arm_declaration::{CodecArmDeclarationView, CodecArmDeclarationViewVariant as Arm};

struct Sites(Vec<&'static str>);

impl<'f> ChainHook<'f, codec_zenoh_ext_entry::CodecZenohExtEntryView<'f>> for Sites {
    fn entry(
        &mut self,
        site: ChainSite,
        _entry: &codec_zenoh_ext_entry::CodecZenohExtEntryView<'f>,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        let (codec, _) = shared_bodies::chain_site_name(site).expect("a chain of the set");
        self.0.push(codec);
        Ok(())
    }
}

fn main() {
    for mid in [0x01u8, 0x03, 0x05, 0x07] {
        let frame = [0x80 | mid, 0x05, 0x5F, 0x01, 0xAA];
        let mut sites = Sites(Vec::new());
        let mut view = CodecArmDeclarationView::new();
        let verdict = CodecArmDeclarationView::decode_with(&mut SceCursor::new(&frame), &mut view, &mut sites);
        let read = match &view.body {
            Arm::CodecArmUndeclKexpr(v) => (u64::from(v.id), v.keyexpr.as_option().is_some()),
            Arm::CodecArmUndeclSubscriber(v) => (u64::from(v.id), v.keyexpr.as_option().is_some()),
            Arm::CodecArmUndeclQueryable(v) => (u64::from(v.id), v.keyexpr.as_option().is_some()),
            Arm::CodecArmUndeclToken(v) => (u64::from(v.id), v.keyexpr.as_option().is_some()),
            _ => (0, false),
        };
        println!("{mid} {verdict:?} {read:?} {}", sites.0.join(","));
    }
}
"#,
        );
        let compiled_in = dir.path().join("build");
        std::fs::create_dir_all(&compiled_in).expect("a build folder");
        std::fs::write(compiled_in.join("main.rs"), program).expect("write the program");
        let compiled = Command::new("rustc")
            .args(["--edition", "2021", "main.rs", "-o", "probe"])
            .args(common::rust_runtime::rustc_flags(
                &compiled_in.join("runtime"),
            ))
            .current_dir(&compiled_in)
            .output()
            .expect("run rustc");
        assert!(
            compiled.status.success(),
            "the set does not compile ({build}):\n{}",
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
        assert_eq!(
            String::from_utf8_lossy(&ran.stdout)
                .lines()
                .collect::<Vec<_>>(),
            [
                "1 Ok(()) (5, true) codec_arm_undecl_kexpr",
                "3 Ok(()) (5, true) codec_arm_undecl_subscriber",
                "5 Ok(()) (5, true) codec_arm_undecl_queryable",
                "7 Ok(()) (5, true) codec_arm_undecl_token",
            ],
            "{build}"
        );
    }
}
