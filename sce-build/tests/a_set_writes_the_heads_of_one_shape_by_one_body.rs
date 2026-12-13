// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0225, D5: the codecs of a generated set whose writes before their
//! variants' bodies, their heads, are one shape write them by one body, which
//! the first of them by name prints and each of them calls with its own fields;
//! a head of another shape, and every head of a document generated alone, is
//! written by its codec's own `write_envelope`.
//!
//! The set is written to a scratch folder: the entry codec of the tree's
//! fixtures (`codec_chain_admit_entry`), a wire expression of one ZInt, two
//! arm bodies, and three envelopes of a header, a ZInt identifier, the wire
//! expression and a chain of the entry the header's `Z` gates, before a
//! variant read off the next byte. Two of the envelopes differ in their name,
//! the default of the header's identity, the name of their identifier and the
//! arms of their variant; the third's identifier is wider. Its sites are
//! counted as a build counts them ([`BodyReadSites::of_documents`]), and each
//! document is generated with its view and the set's count. The set is then
//! compiled with `rustc`, and each envelope's frame is read and written again,
//! so the one body is shown to write each codec's bytes as its own did.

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

/// The wire expression each envelope holds: one ZInt.
const WIRE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_hw_wire">
  <datamodel>
    <sce:field id="id" sce:type="uint16" sce:byte="0" sce:bit-size="vle"/>
  </datamodel>
</scxml>"#;

/// An arm body named `name` whose header's identity, the byte its envelope's
/// variant reads, defaults to `mid`, then a byte string after its length in
/// one byte.
fn arm_codec(name: &str, mid: u8) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="{mid:#04x}"/>
    </sce:flags>
    <sce:field id="payload_len" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="payload_len" sce:max-size="16"/>
  </datamodel>
</scxml>"#
    )
}

/// The arm bodies of the set: by name, and the identity each is read by.
const ARMS: [(&str, u8); 2] = [("codec_hw_put", 0x01), ("codec_hw_reply", 0x04)];

/// The envelopes of the set: by name, the default of their header's identity,
/// the name and type of their identifier, and the arm their variant holds.
const ENVELOPES: [(&str, u8, &str, &str, usize); 3] = [
    ("codec_hw_request", 0x1C, "rid", "uint32", 0),
    ("codec_hw_response", 0x1B, "request_id", "uint32", 1),
    ("codec_hw_wide", 0x1C, "rid", "uint64", 0),
];

/// An envelope named `name` of a header whose identity defaults to `mid`, the
/// ZInt identifier `id` of type `ty`, the wire expression, a chain of the
/// entry codec the header's `Z` gates, and a variant read off the next byte
/// whose one arm, and default, is the arm body `arm`.
fn envelope(name: &str, mid: u8, id: &str, ty: &str, arm: usize) -> String {
    let (arm, tag) = ARMS[arm];
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <sce:import src="codec_hw_wire.scxml" kind="codec" as="codec_hw_wire"/>
  <sce:import src="{ENTRY}.scxml" kind="codec" as="{ENTRY}"/>
  <sce:import src="{arm}.scxml" kind="codec" as="{arm}"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="{mid:#04x}"/>
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:field id="{id}" sce:type="{ty}" sce:byte="1" sce:bit-size="vle"/>
    <sce:embed id="keyexpr" type="codec_hw_wire" sce:byte="2"/>
    <sce:tlv-chain id="extensions" type="{ENTRY}" sce:byte="3"
                   sce:present-if="header.Z"
                   terminate-on="entry-flag" entry-flag-name="Z"/>
    <sce:variant tag="peek.mid">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="mid" bit="0" width="5"/>
      </sce:peek-byte>
      <sce:arm value="{tag:#04x}" type="{arm}" default="true"/>
      <sce:default type="{arm}"/>
    </sce:variant>
  </datamodel>
</scxml>"#
    )
}

/// The documents of the set, each by its codec's name and its text.
fn documents() -> Vec<(String, String)> {
    let entry = std::fs::read_to_string(resources().join(format!("{ENTRY}.scxml")))
        .expect("the entry codec is a fixture of the tree");
    [
        (ENTRY.to_string(), entry),
        ("codec_hw_wire".to_string(), WIRE.to_string()),
    ]
    .into_iter()
    .chain(
        ARMS.iter()
            .map(|(name, mid)| (name.to_string(), arm_codec(name, *mid))),
    )
    .chain(
        ENVELOPES
            .iter()
            .map(|(name, mid, id, ty, arm)| (name.to_string(), envelope(name, *mid, id, ty, *arm))),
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

/// The names of the heads `code` prints for the codecs written alike with it.
fn shaped_bodies(code: &str) -> Vec<String> {
    code.split("pub(super) fn write_shaped_")
        .skip(1)
        .filter_map(|after| after.split(['<', '(']).next())
        .map(|digest| format!("write_shaped_{digest}"))
        .collect()
}

/// The two envelopes of one shape write their heads by one body, which the
/// first prints and each calls with its own fields, the second's identifier
/// by its own name; the envelope of another shape writes its head by its own
/// `write_envelope`.
///
/// Turns red where `head_shape_key` of `shared_head_writes.rs` keeps the name
/// of a field read only as a value, the variant or an arm's import in the key,
/// or leaves the identifier's width out; where `SetHeadWrites::count` groups
/// a codec alone; where `rust_head_shape` of `generator.rs` chooses a first
/// codec by another order; or where `write_shaped` of `rust_source.rs`
/// prints the body in a codec that calls it, or names a parameter by its field.
#[test]
fn the_heads_of_one_shape_are_written_by_one_body() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &documents(), true);
    let first = flat(&codes, "codec_hw_request");
    let bodies = shaped_bodies(&first);
    assert_eq!(
        bodies.len(),
        1,
        "the first envelope of the shape prints one head:\n{first}"
    );
    let body = &bodies[0];
    assert!(
        first.contains(&format!("Self::{body}(src.header(), src.rid(),"))
            && !first.contains("fn write_envelope<"),
        "codec_hw_request does not write its head by the body it prints:\n{first}"
    );
    let second = flat(&codes, "codec_hw_response");
    assert!(
        second.contains(&format!(
            "super::codec_hw_request::CodecHwRequestWire::{body}(src.header(), src.request_id(),"
        )),
        "codec_hw_response does not write its head by the body of its shape:\n{second}"
    );
    assert!(
        shaped_bodies(&second).is_empty() && !second.contains("fn write_envelope<"),
        "codec_hw_response prints a head of its own:\n{second}"
    );
    let wide = flat(&codes, "codec_hw_wide");
    assert!(
        !wide.contains("write_shaped_") && wide.contains("fn write_envelope<"),
        "codec_hw_wide, of another shape, does not write its head by its own body:\n{wide}"
    );
}

/// A document generated alone, a set of one, writes its head by its own body.
///
/// Turns red where `rust_head_shape` of `generator.rs` shares a body its set
/// did not count.
#[test]
fn a_head_generated_alone_is_written_by_its_own_body() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &documents(), false);
    for (name, _, _, _, _) in ENVELOPES {
        let code = flat(&codes, name);
        assert!(
            !code.contains("write_shaped_") && code.contains("fn write_envelope<"),
            "{name}, generated alone, does not write its head by its own body:\n{code}"
        );
    }
}

/// The set compiles, and each envelope, its head written by the one body or by
/// its own, writes again the frame it read: its header, its identifier, the
/// wire expression, each entry of its chain and the body of its arm.
///
/// Turns red where `write_shaped` of `rust_source.rs` prints the body where a
/// sibling module cannot call it, hands it another codec's fields, or writes
/// a field the head reads by another place.
#[test]
fn each_envelope_writes_again_the_frame_it_read() {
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
    // Each frame: the header with `Z` set, the identifier 5, the wire
    // expression 7, an entry of 0x1 with its `Z` set and one of 0x2 that ends
    // the chain, then the arm's body: its header, and a byte string of one byte.
    program.push_str(
        r#"
use ::sce_forge_runtime::codec::{SceCursor, VecSink};

macro_rules! again {
    ($module:ident, $view:ident, $wire:ident, $frame:expr) => {{
        let frame: &[u8] = $frame;
        let view = $module::$view::decode(&mut SceCursor::new(frame)).expect("the frame reads");
        let mut out = Vec::new();
        let written = $module::$wire::encode_form(&view, &mut VecSink::new(&mut out));
        println!("{} {:?} {}", stringify!($module), written.is_ok(), out == frame);
    }};
}

fn main() {
    again!(
        codec_hw_request,
        CodecHwRequestView,
        CodecHwRequestWire,
        &[0x9C, 0x05, 0x07, 0x81, 0xAA, 0x02, 0xBB, 0x01, 0x01, 0x33]
    );
    again!(
        codec_hw_response,
        CodecHwResponseView,
        CodecHwResponseWire,
        &[0x9B, 0x05, 0x07, 0x81, 0xAA, 0x02, 0xBB, 0x04, 0x01, 0x44]
    );
    again!(
        codec_hw_wide,
        CodecHwWideView,
        CodecHwWideWire,
        &[0x9C, 0x05, 0x07, 0x81, 0xAA, 0x02, 0xBB, 0x01, 0x01, 0x33]
    );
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
            "codec_hw_request true true",
            "codec_hw_response true true",
            "codec_hw_wide true true",
        ]
    );
}
