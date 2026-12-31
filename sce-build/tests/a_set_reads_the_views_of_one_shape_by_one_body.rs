// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0225, D4 and D6: the views of a generated set whose codecs hold one
//! field list, one set of imports and one way of reading each are read by one
//! body, a type of the set's module of shared bodies that names no codec of
//! them, which each of them calls, handed the site of each of its chains; a
//! view of another shape, and every view of a document generated alone, reads
//! by its own body.
//!
//! The set is written to a scratch folder: the entry codec of the tree's
//! fixtures (`codec_chain_admit_entry`) and four codecs of a header, a ZInt
//! identifier and a chain of that entry the header's `Z` gates, three of which
//! differ only in their name and the default of the header's identity, and one
//! whose identifier is narrower. Its sites are counted as a build counts them
//! (`body_reads::of_documents`), and each document is generated with its
//! view and the set's count ([`common::shared_set`]). The set is then compiled
//! with `rustc` and read, so each view's hook is shown its own codec's site by
//! the one body, and each view of the shape is compiled beside the shared
//! module alone, as a build that gates the others under features of their own
//! compiles it.

use crate::common;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::shared_set::{
    compile_alone, flat, function_names, generated, rustc_present, GeneratedSet,
};

/// The tree's fixtures, where the entry codec is.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The entry codec every chain of the set reads its entries by: `ext_id` at
/// bits 0 to 3 of its header, the mark `M` at bit 4 and the flag `Z` that
/// says another entry follows at bit 7, then one byte of value.
const ENTRY: &str = "codec_chain_admit_entry";

/// The codecs of the set, by name, the default of their header's identity and
/// the width of their identifier: the first three of one shape, the last of
/// another.
const CODECS: [(&str, u8, u32); 4] = [
    ("codec_decl_a", 0x02, 64),
    ("codec_decl_b", 0x04, 64),
    ("codec_decl_c", 0x06, 64),
    ("codec_decl_narrow", 0x02, 32),
];

/// A codec named `name` of a header whose identity defaults to `mid`, a ZInt
/// identifier of `bits` bits and a chain of the entry codec the header's `Z`
/// gates.
fn decl_codec(name: &str, mid: u8, bits: u32) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <sce:import src="{ENTRY}.scxml" kind="codec" as="{ENTRY}"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="{mid:#04x}"/>
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:field id="id" sce:type="uint{bits}" sce:byte="1" sce:bit-size="vle"/>
    <sce:tlv-chain id="extensions" type="{ENTRY}" sce:byte="2"
                   sce:present-if="header.Z"
                   terminate-on="entry-flag" entry-flag-name="Z"/>
  </datamodel>
</scxml>"#
    )
}

/// The documents of the set, each by its codec's name and its text.
fn documents() -> Vec<(String, String)> {
    let entry = std::fs::read_to_string(resources().join(format!("{ENTRY}.scxml")))
        .expect("the entry codec is a fixture of the tree");
    std::iter::once((ENTRY.to_string(), entry))
        .chain(
            CODECS
                .iter()
                .map(|(name, mid, bits)| (name.to_string(), decl_codec(name, *mid, *bits))),
        )
        .collect()
}

/// A codec named `name` of a header whose identity defaults to `mid` and two
/// bytes the header's `E` gates, which a value holds together in a type of the
/// codec's own (docs/adr/0065 §6 R4b).
fn paired_codec(name: &str, mid: u8) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="{mid:#04x}"/>
      <sce:flag name="E" bit="7"/>
    </sce:flags>
    <sce:field id="low" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="header.E"/>
    <sce:field id="high" sce:type="uint8" sce:byte="2" sce:bit-size="8"
               sce:present-if="header.E"/>
  </datamodel>
</scxml>"#
    )
}

/// The type of the module of shared bodies each view of `set` that reads by
/// one read calls (`ShapedView<DIGEST>`), each once, in the order of the set.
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

/// The three views of one shape are read by one body, a type of the set's
/// module of shared bodies that each calls with the rule of its own chain's
/// site and that names none of them; the view of another shape reads by its
/// own body, and scans its chain itself, by the one rule of the set its chain
/// states too (docs/adr/0225, D3 and D7).
///
/// Turns red where `shape_key` of `shared_view_reads.rs` keeps a codec's name
/// or a flag's default in the key or leaves the identifier's width out, where
/// `SetViewReads::count` groups a codec alone, where `rust_shared_view` of
/// `generator.rs` prints the body under a name another view of the shape does
/// not print it under or in a view's own module, or where `codec.rs.jinja2`
/// hands the body the rule of another view's site, and where it forbids the
/// compiler to hold the body in a view's read (`#[inline(never)]`).
#[test]
fn the_views_of_one_shape_are_read_by_one_body() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = generated(dir.path(), &documents(), true);
    let declared = declared_types(&set.shared);
    assert_eq!(
        declared.len(),
        1,
        "the module of shared bodies holds one read:\n{}",
        set.shared
    );
    let body = &declared[0];
    let digest = body.strip_prefix("ShapedView").expect("a shaped view");
    assert!(
        digest.len() == 16
            && digest
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase()),
        "the read is named by the digest of its text in upper case: {body}"
    );
    let module = flat(set.shared_without_names());
    assert!(
        module.contains("ChainHook::walk::<")
            && module.contains("_rule_extensions: ::sce_forge_runtime::codec::ChainSiteRule<"),
        "the module's read does not walk the chain by the rule it is handed:\n{module}"
    );
    assert!(
        !module.contains("codec_decl") && !module.contains("CodecDecl"),
        "the module's read names a codec that calls it:\n{module}"
    );
    assert!(
        module.contains("#[inline] ") && !module.contains("#[inline(never)]"),
        "sharing the source of a read must leave the compiler to decide whether a view's read \
         calls it:\n{module}"
    );
    for (name, site) in [
        ("codec_decl_a", "CODEC_DECL_A_EXTENSIONS_SITE"),
        ("codec_decl_b", "CODEC_DECL_B_EXTENSIONS_SITE"),
        ("codec_decl_c", "CODEC_DECL_C_EXTENSIONS_SITE"),
    ] {
        let code = flat(set.code(name));
        assert!(
            code.contains(&format!(
                "super::shared_bodies::{body}::read_into_with(cursor, {site}_RULE, \
                 &mut _out.header, &mut _out.id, &mut _out.extensions, _hook)"
            )) && code.contains(&format!("::ChainSiteRule::new({site}, ")),
            "{name} does not read by the body of its shape with the rule of its own site:\n{code}"
        );
        assert_eq!(
            shaped_views(&code),
            std::slice::from_ref(body),
            "{name} names one read of the module:\n{code}"
        );
        assert!(
            !code.contains("ChainHook::walk::<") && !code.contains("struct ShapedView"),
            "{name} prints a body of its own:\n{code}"
        );
    }
    let narrow = flat(set.code("codec_decl_narrow"));
    assert!(
        !narrow.contains("ShapedView")
            && narrow.contains("ChainHook::walk::<")
            && narrow.contains(
                "ChainSiteRule::new(CODEC_DECL_NARROW_EXTENSIONS_SITE, \
                 super::shared_bodies::SetChains::SCAN_",
            ),
        "codec_decl_narrow, of another shape, does not read by its own body:\n{narrow}"
    );
}

/// A document generated alone, a set of one, reads by its own body.
///
/// Turns red where `rust_view_shared` of `generator.rs` shares a body its set
/// did not count.
#[test]
fn a_view_generated_alone_reads_by_its_own_body() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = generated(dir.path(), &documents(), false);
    assert!(
        set.shared.is_empty(),
        "documents generated alone share a body:\n{}",
        set.shared
    );
    for (name, _, _) in CODECS {
        let code = flat(set.code(name));
        assert!(
            !code.contains("shared_bodies") && code.contains("ChainHook::walk::<"),
            "{name}, generated alone, does not read by its own body:\n{code}"
        );
    }
}

/// Every function the set and its module of shared bodies declare is named in
/// snake case, so a crate that denies warnings (`non_snake_case`) compiles it.
///
/// Turns red where `view_type_name` or `head_function_name` of
/// `shared_bodies.rs` writes the digest of a function's name in upper case,
/// or where a template names a function by a digest in upper case.
#[test]
fn every_function_of_the_set_is_named_in_snake_case() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = generated(dir.path(), &documents(), true);
    assert!(!set.shared.is_empty(), "the set shares a read");
    for (module, code) in set.modules() {
        let names = function_names(code);
        assert!(!names.is_empty(), "{module} declares a function");
        for name in names {
            assert!(
                !name.chars().any(|c| c.is_ascii_uppercase()),
                "{module} declares the function `{name}`, whose name is not snake case"
            );
        }
    }
}

/// Two codecs whose fields and imports are alike, each of whose values holds the
/// fields one gate decides in a type of its codec's own, read each by its own
/// body: a read that makes a value of one codec's type is no read of another's,
/// and the module of shared bodies names no type of a codec that is not its
/// entry or a body it embeds.
///
/// Turns red where `SetViewReads::count` groups a codec that `SetCodec::grouped`
/// says holds such a type, or `rust_value_is_grouped` of `generator.rs` answers
/// that none does: the one read then makes a type its module does not know, and
/// the set does not compile.
#[test]
fn a_view_whose_value_holds_a_type_of_its_codec_reads_by_its_own_body() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let pair = ["codec_paired_a", "codec_paired_b"];
    let documents: Vec<(String, String)> = pair
        .iter()
        .zip([0x02, 0x04])
        .map(|(name, mid)| (name.to_string(), paired_codec(name, mid)))
        .collect();
    let set = generated(dir.path(), &documents, true);
    if rustc_present() {
        if let Err(refusal) = compile_alone(&dir.path().join("pair"), &set, &pair) {
            panic!("the two codecs do not compile as one set:\n{refusal}");
        }
    }
    for name in pair {
        assert_eq!(
            shaped_views(set.code(name)),
            Vec::<String>::new(),
            "{name} reads by its own body"
        );
    }
}

/// Each view of the shape compiles, every warning denied, beside the module
/// of shared bodies and the entry codec it reads alone: a crate that compiles
/// one of them and gates the others under features it does not enable
/// compiles the read it calls (docs/adr/0225, D6).
///
/// Turns red where the one read is printed in the module of a view of the
/// shape, or where its signature names a type or a trait of a view's module,
/// as `rust_shared_view` of `generator.rs` would print it with the view's
/// own hook trait in place of `view_shape.generics`.
#[test]
fn each_view_of_a_shape_compiles_beside_the_shared_bodies_alone() {
    if !rustc_present() {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = generated(dir.path(), &documents(), true);
    assert!(!set.shared.is_empty(), "the set shares a read");
    for name in ["codec_decl_a", "codec_decl_b", "codec_decl_c"] {
        if let Err(refusal) = compile_alone(&dir.path().join(name), &set, &[ENTRY, name]) {
            panic!("{name} does not compile beside the shared bodies alone:\n{refusal}");
        }
    }
}

/// The set compiles, and each view of the shape, read by the one body, reads
/// the frame as a view read by its own would: its identifier, and each entry of
/// its chain shown to its hook at its own codec's site, which names the codec
/// a refusal of the hook is told of.
///
/// Turns red where `shared_view.rs.jinja2` prints the body where a sibling
/// module cannot call it, gives a view another's fields, or where
/// `tlv_chain_decode_stmt` shows an entry at a site other than the one the
/// body is handed.
#[test]
fn each_view_of_a_shape_shows_its_entries_at_its_own_site() {
    if !rustc_present() {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set: GeneratedSet = generated(dir.path(), &documents(), true);
    let mut program = String::new();
    for (name, code) in set.modules() {
        writeln!(
            program,
            "#[allow(dead_code, unused_imports)]\nmod {name} {{\n{code}\n}}"
        )
        .expect("write a module");
    }
    // The header with `Z` set, the identifier 5, an entry of 0x1 with its `Z`
    // set and one of 0x2 that ends the chain.
    program.push_str(
        r#"
use ::sce_forge_runtime::codec::{ChainHook, ChainSite, EntryRefused, SceCursor};

struct Sites(Vec<&'static str>);

impl<'f> ChainHook<'f, codec_chain_admit_entry::CodecChainAdmitEntryView> for Sites {
    fn entry(
        &mut self,
        site: ChainSite,
        _entry: &codec_chain_admit_entry::CodecChainAdmitEntryView,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        // The names a site stands for are answered by the set's one function.
        let (codec, field) = shared_bodies::chain_site_name(site).expect("a chain of the set");
        assert_eq!(field, "extensions");
        self.0.push(codec);
        Ok(())
    }
}

macro_rules! read {
    ($module:ident, $view:ident, $frame:expr) => {{
        let mut sites = Sites(Vec::new());
        let mut view = $module::$view::new();
        let verdict = $module::$view::decode_with(&mut SceCursor::new($frame), &mut view, &mut sites);
        println!(
            "{} {:?} {} {}",
            stringify!($module),
            verdict.map(|_| view.id),
            sites.0.len(),
            sites.0.join(",")
        );
    }};
}

fn main() {
    let frame = [0x82u8, 0x05, 0x81, 0xAA, 0x02, 0xBB];
    read!(codec_decl_a, CodecDeclAView, &frame);
    read!(codec_decl_b, CodecDeclBView, &frame);
    read!(codec_decl_c, CodecDeclCView, &frame);
    read!(codec_decl_narrow, CodecDeclNarrowView, &frame);
}
"#,
    );
    let build = dir.path().join("build");
    std::fs::create_dir_all(&build).expect("a build folder");
    std::fs::write(build.join("main.rs"), program).expect("write the program");
    let compiled = Command::new("rustc")
        .args(["--edition", "2021", "main.rs", "-o", "probe"])
        .args(common::rust_runtime::rustc_flags(&build.join("runtime")))
        .current_dir(&build)
        .output()
        .expect("run rustc");
    assert!(
        compiled.status.success(),
        "the set does not compile:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = Command::new(build.join("probe"))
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
            "codec_decl_a Ok(5) 2 codec_decl_a,codec_decl_a",
            "codec_decl_b Ok(5) 2 codec_decl_b,codec_decl_b",
            "codec_decl_c Ok(5) 2 codec_decl_c,codec_decl_c",
            "codec_decl_narrow Ok(5) 2 codec_decl_narrow,codec_decl_narrow",
        ]
    );
}
