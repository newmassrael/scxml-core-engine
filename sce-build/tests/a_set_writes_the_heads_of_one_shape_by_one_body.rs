// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0225, D5 and D6: the codecs of a generated set whose writes before
//! their variants' bodies, their heads, are one shape write them by one body,
//! a function of the set's module of shared bodies that names no codec of
//! them, which each of them calls with its own fields; a head of another
//! shape, and every head of a document generated alone, is written by its
//! codec's own `write_envelope`.
//!
//! The set is written to a scratch folder: the entry codec of the tree's
//! fixtures (`codec_chain_admit_entry`), a wire expression of one ZInt, two
//! arm bodies, and three envelopes of a header, a ZInt identifier, the wire
//! expression and a chain of the entry the header's `Z` gates, before a
//! variant read off the next byte. Two of the envelopes differ in their name,
//! the default of the header's identity, the name of their identifier and the
//! arms of their variant; the third's identifier is wider. Its sites are
//! counted as a build counts them ([`BodyReadSites::of_documents`]), and each
//! document is generated with its view and the set's count
//! ([`common::shared_set`]). The set is then compiled with `rustc`, and each
//! envelope's frame is read and written again, so the one body is shown to
//! write each codec's bytes as its own did; and each envelope of the shape is
//! compiled beside the shared module alone, as a build that gates the other
//! under a feature of its own compiles it.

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

/// The functions the module of shared bodies `module` declares.
fn declared_functions(module: &str) -> Vec<String> {
    module
        .split("pub(super) fn ")
        .skip(1)
        .map(|after| {
            after
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect()
        })
        .collect()
}

/// The two envelopes of one shape write their heads by one body, a function
/// of the set's module of shared bodies named in snake case, which each calls
/// with its own fields, the second's identifier by its own name, and which
/// names neither; the envelope of another shape writes its head by its own
/// `write_envelope`.
///
/// Turns red where `head_shape_key` of `shared_head_writes.rs` keeps the name
/// of a field read only as a value, the variant or an arm's import in the key,
/// or leaves the identifier's width out; where `SetHeadWrites::count` groups
/// a codec alone; or where `write_shaped` of `rust_source.rs` prints the body
/// in a codec's module, names it by a digest in upper case, or names a
/// parameter by its field.
#[test]
fn the_heads_of_one_shape_are_written_by_one_body() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = generated(dir.path(), &documents(), true);
    let bodies = declared_functions(&set.shared);
    assert_eq!(
        bodies.len(),
        1,
        "the module of shared bodies holds one head:\n{}",
        set.shared
    );
    let body = &bodies[0];
    let digest = body.strip_prefix("write_shaped_").expect("a shaped head");
    assert!(
        digest.len() == 16
            && digest
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()),
        "the head is named by the digest of its text in lower case: {body}"
    );
    let module = flat(set.shared_without_names());
    assert!(
        !module.contains("codec_hw_request")
            && !module.contains("codec_hw_response")
            && !module.contains("CodecHwRe")
            && !module.contains("Self"),
        "the module's head names a codec that calls it:\n{module}"
    );
    for (name, id) in [
        ("codec_hw_request", "rid"),
        ("codec_hw_response", "request_id"),
    ] {
        let code = flat(set.code(name));
        assert!(
            code.contains(&format!(
                "super::shared_bodies::{body}(src.header(), src.{id}(),"
            )),
            "{name} does not write its head by the body of its shape:\n{code}"
        );
        assert!(
            !code.contains("fn write_shaped_") && !code.contains("fn write_envelope<"),
            "{name} prints a head of its own:\n{code}"
        );
    }
    let wide = flat(set.code("codec_hw_wide"));
    assert!(
        !wide.contains("write_shaped_") && wide.contains("fn write_envelope<"),
        "codec_hw_wide, of another shape, does not write its head by its own body:\n{wide}"
    );
}

/// A document generated alone, a set of one, writes its head by its own body.
///
/// Turns red where `rust_head_shared` of `generator.rs` shares a body its set
/// did not count.
#[test]
fn a_head_generated_alone_is_written_by_its_own_body() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = generated(dir.path(), &documents(), false);
    assert!(
        set.shared.is_empty(),
        "documents generated alone share a body:\n{}",
        set.shared
    );
    for (name, _, _, _, _) in ENVELOPES {
        let code = flat(set.code(name));
        assert!(
            !code.contains("write_shaped_") && code.contains("fn write_envelope<"),
            "{name}, generated alone, does not write its head by its own body:\n{code}"
        );
    }
}

/// Every function the set and its module of shared bodies declare is named in
/// snake case, so a crate that denies warnings (`non_snake_case`) compiles it.
///
/// Turns red where `head_function_name` of `shared_bodies.rs` writes the
/// digest in upper case, as the head's name was first written.
#[test]
fn every_function_of_the_set_is_named_in_snake_case() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = generated(dir.path(), &documents(), true);
    assert!(!set.shared.is_empty(), "the set shares a head");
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

/// Each envelope of the shape compiles, every warning denied, beside the
/// module of shared bodies and the codecs it imports alone: a crate that
/// compiles `codec_hw_response` and gates `codec_hw_request` under a feature
/// it does not enable compiles the head it writes by (docs/adr/0225, D6).
///
/// Turns red where `write_shaped` of `rust_source.rs` prints the head in the
/// module of an envelope of the shape, or calls it by that module's path.
#[test]
fn each_envelope_of_a_shape_compiles_beside_the_shared_bodies_alone() {
    if !rustc_present() {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = generated(dir.path(), &documents(), true);
    assert!(!set.shared.is_empty(), "the set shares a head");
    for (name, _, _, _, arm) in ENVELOPES.iter().take(2) {
        let modules = [ENTRY, "codec_hw_wire", ARMS[*arm].0, *name];
        if let Err(refusal) = compile_alone(&dir.path().join(name), &set, &modules) {
            panic!("{name} does not compile beside the shared bodies alone:\n{refusal}");
        }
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
