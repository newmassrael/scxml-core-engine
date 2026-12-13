// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0225, D4: the views of a generated set whose codecs hold one field
//! list, one set of imports and one way of reading each are read by one body,
//! which the first of them by name prints and each of them calls, handed the
//! site of each of its chains; a view of another shape, and every view of a
//! document generated alone, reads by its own body.
//!
//! The set is written to a scratch folder: the entry codec of the tree's
//! fixtures (`codec_chain_admit_entry`) and four codecs of a header, a ZInt
//! identifier and a chain of that entry the header's `Z` gates, three of which
//! differ only in their name and the default of the header's identity, and one
//! whose identifier is narrower. Its sites are counted as a build counts them
//! ([`BodyReadSites::of_documents`]), and each document is generated with its
//! view and the set's count. The set is then compiled with `rustc` and read,
//! so each view's hook is shown its own codec's site by the one body.

mod common;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::body_reads::BodyReadSites;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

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

/// The Rust of each document of `set`, by its codec's name, each generated
/// with its view, the set written to `dir` and its sites counted as one set
/// where `as_a_set`, and as a document generated alone where not.
fn generated(dir: &Path, set: &[(String, String)], as_a_set: bool) -> Vec<(String, String)> {
    let paths: Vec<String> = set
        .iter()
        .map(|(name, text)| {
            let path = dir.join(format!("{name}.scxml"));
            std::fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
            path.display().to_string()
        })
        .collect();
    let body_reads = if as_a_set {
        BodyReadSites::of_documents(&paths, &[], |_| true)
    } else {
        BodyReadSites::default()
    };
    let options = ForgeCompileOptions {
        views: true,
        body_reads,
        ..ForgeCompileOptions::default()
    };
    set.iter()
        .map(|(name, text)| {
            let output = sce_build::compile_forge_with_imports(
                text,
                DocumentLabel::symmetric(name),
                Language::Rust,
                dir,
                &options,
            )
            .unwrap_or_else(|e| panic!("{name} generates for Rust: {e:?}"));
            let code: String = output
                .files
                .iter()
                .filter(|(file, _)| file.ends_with(".rs"))
                .map(|(_, code)| code.as_str())
                .collect();
            (name.clone(), code)
        })
        .collect()
}

/// The code of the document named `name` of `codes`, its whitespace read as
/// one space.
fn flat(codes: &[(String, String)], name: &str) -> String {
    codes
        .iter()
        .find(|(document, _)| document == name)
        .unwrap_or_else(|| panic!("the set holds {name}"))
        .1
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The names of the bodies `code` prints for the views read alike with it.
fn shaped_bodies(code: &str) -> Vec<String> {
    code.split("pub(super) fn read_shaped_")
        .skip(1)
        .filter_map(|after| after.split(['<', '(']).next())
        .map(|digest| format!("read_shaped_{digest}"))
        .collect()
}

/// The three views of one shape are read by one body, which the first of them
/// prints and each calls with its own chain's site; the view of another shape
/// reads by its own body, and scans its chain itself.
///
/// Turns red where `shape_key` of `shared_view_reads.rs` keeps a codec's name
/// or a flag's default in the key or leaves the identifier's width out, where
/// `SetViewReads::count` groups a codec alone, where `rust_view_shape` of
/// `generator.rs` chooses a first view by another order, or where
/// `codec.rs.jinja2` prints the body in a view that calls it or hands the body
/// another view's site.
#[test]
fn the_views_of_one_shape_are_read_by_one_body() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &documents(), true);
    let first = flat(&codes, "codec_decl_a");
    let bodies = shaped_bodies(&first);
    assert_eq!(
        bodies.len(),
        1,
        "the first view of the shape prints one body:\n{first}"
    );
    let body = &bodies[0];
    assert!(
        first.contains(&format!(
            "Self::{body}(cursor, CODEC_DECL_A_EXTENSIONS_SITE, _hook)"
        )),
        "codec_decl_a does not read by its body with its own site:\n{first}"
    );
    for (name, site) in [
        ("codec_decl_b", "CODEC_DECL_B_EXTENSIONS_SITE"),
        ("codec_decl_c", "CODEC_DECL_C_EXTENSIONS_SITE"),
    ] {
        let code = flat(&codes, name);
        assert!(
            code.contains(&format!(
                "super::codec_decl_a::CodecDeclAView::{body}(cursor, {site}, _hook)"
            )),
            "{name} does not read by the body of its shape with its own site:\n{code}"
        );
        assert!(
            shaped_bodies(&code).is_empty() && !code.contains("walk_chain_with"),
            "{name} prints a body of its own:\n{code}"
        );
    }
    let narrow = flat(&codes, "codec_decl_narrow");
    assert!(
        !narrow.contains("read_shaped_") && narrow.contains("walk_chain_with"),
        "codec_decl_narrow, of another shape, does not read by its own body:\n{narrow}"
    );
}

/// A document generated alone, a set of one, reads by its own body.
///
/// Turns red where `rust_view_shape` of `generator.rs` shares a body its set
/// did not count.
#[test]
fn a_view_generated_alone_reads_by_its_own_body() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &documents(), false);
    for (name, _, _) in CODECS {
        let code = flat(&codes, name);
        assert!(
            !code.contains("read_shaped_") && code.contains("walk_chain_with"),
            "{name}, generated alone, does not read by its own body:\n{code}"
        );
    }
}

/// The set compiles, and each view of the shape, read by the one body, reads
/// the frame as a view read by its own would: its identifier, and each entry of
/// its chain shown to its hook at its own codec's site, which names the codec
/// a refusal of the hook is told of.
///
/// Turns red where `codec.rs.jinja2` prints the body where a sibling module
/// cannot call it, gives a view another's fields, or where
/// `tlv_chain_decode_stmt` shows an entry at a site other than the one the
/// body is handed.
#[test]
fn each_view_of_a_shape_shows_its_entries_at_its_own_site() {
    let present = Command::new("rustc")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !present {
        assert!(
            std::env::var_os("SCE_REQUIRE_ALL_COMPILERS").is_none(),
            "rustc is required (SCE_REQUIRE_ALL_COMPILERS is set) and is absent"
        );
        eprintln!("not run: rustc is not installed here");
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &documents(), true);
    let mut program = String::new();
    for (name, code) in &codes {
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
        self.0.push(site.codec);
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
