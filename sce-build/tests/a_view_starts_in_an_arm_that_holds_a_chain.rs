// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0065 §6 R4 and R7, docs/adr/0180, D6: a chain closed by an entry
//! flag holds one entry or more wherever it is present, and a view of it over no
//! bytes holds none, so such a view has no default. The view of a codec that
//! holds the chain in an arm of a gate group with another field asks for none:
//! its read makes the arm of the chain it read, and where the view's own default
//! starts in the arm that holds the chain, the view holds it by its first entry,
//! which has a default.
//!
//! The three documents are the places a flag can put such a chain: beside a
//! field, both present while the flag is set; where the flag is set and another
//! field where it is clear; and where the flag is clear, which is where a value
//! starts. Each is generated with its view, compiled with rustc and read.

use crate::common;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::shared_set::{flat, generated, rustc_present, GeneratedSet};

/// The tree's fixtures, where the entry codec is.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The entry codec of the chains: a header whose flag `Z` at bit 7 says another
/// entry follows, then one byte of value.
const ENTRY: &str = "codec_chain_admit_entry";

/// The codecs of the set: the name of each, the gate of its chain and the gate
/// of the field after it.
const CODECS: [(&str, &str, &str); 3] = [
    ("codec_beside", "header.E", "header.E"),
    ("codec_where_set", "header.E", "!header.E"),
    ("codec_where_clear", "!header.E", "header.E"),
];

/// The codec named `name` of a header whose flag `E` is at bit 7, a chain of the
/// entry codec present where `chain` says, and a byte where `trailer` says.
fn document(name: &str, chain: &str, trailer: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <sce:import src="{ENTRY}.scxml" kind="codec" as="{ENTRY}"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="5"/>
      <sce:flag name="E" bit="7"/>
    </sce:flags>
    <sce:tlv-chain id="extensions" type="{ENTRY}" sce:byte="1" max-depth="4"
                   sce:present-if="{chain}"
                   terminate-on="entry-flag" entry-flag-name="Z"/>
    <sce:field id="trailer" sce:type="uint8" sce:byte="2" sce:bit-size="8"
               sce:present-if="{trailer}"/>
  </datamodel>
</scxml>"#
    )
}

/// The set, generated in `dir`.
fn set_in(dir: &Path) -> GeneratedSet {
    let entry = std::fs::read_to_string(resources().join(format!("{ENTRY}.scxml")))
        .expect("the entry codec is a fixture of the tree");
    let documents: Vec<(String, String)> = std::iter::once((ENTRY.to_string(), entry))
        .chain(
            CODECS
                .iter()
                .map(|(name, chain, trailer)| (name.to_string(), document(name, chain, trailer))),
        )
        .collect();
    generated(dir, &documents, true)
}

/// A view holds the chain by its first entry where its default starts in the arm
/// that holds the chain, and as the list over its bytes in every other arm,
/// which costs it no entry; and no read of a view asks for the chain's default.
///
/// Turns red where `held_by_its_first_entry` of `codec_totality.rs` answers a
/// gated list by its gate alone, where `GateGroup::default_arms` names another
/// arm than the one the group's default is printed at, or where the element of
/// an arm a view reads is taken by `unwrap_or_default` again.
#[test]
fn a_view_holds_the_chain_by_its_first_entry_where_it_starts_with_it() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = set_in(dir.path());
    for (name, chain, _) in CODECS {
        let code = flat(set.code(name));
        let starts_with_it = chain.starts_with('!');
        assert_eq!(
            code.contains("Bounded<::sce_forge_runtime::codec::NonEmptyListView<"),
            starts_with_it,
            "{name} holds its chain by its first entry"
        );
        assert_eq!(
            code.contains("Bounded<ListView<"),
            !starts_with_it,
            "{name} holds its chain as the list over its bytes"
        );
        let view = code
            .split(" fn read_with")
            .nth(1)
            .unwrap_or_else(|| panic!("{name} has a view read"));
        let arm = view
            .split("Option::unwrap_or_default(")
            .nth(1)
            .unwrap_or_else(|| panic!("{name} makes its arm of what it read:\n{view}"));
        assert!(
            arm.contains("extensions.map(|_m0| "),
            "{name} makes its arm of the chain it read:\n{arm}"
        );
        assert!(
            !view.contains("extensions.unwrap_or_default()"),
            "{name} asks for a default of its chain:\n{view}"
        );
    }
}

/// The set compiles, with every constant its reads and defaults reach judged,
/// and each view reads a frame of each arm, writes it back, and is built into
/// the value the eager form holds; a view that no frame filled is the arm its
/// codec's value starts in; and a frame that ends inside the chain is refused.
///
/// Turns red where the first test does, by the runtime's own refusal of a list
/// view over no bytes that holds an entry, which the build reaches.
#[test]
fn each_view_reads_and_starts_in_every_arm_that_can_hold_the_chain() {
    if !rustc_present() {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = set_in(dir.path());
    let mut program = String::new();
    for (name, code) in set.modules() {
        writeln!(
            program,
            "#[allow(dead_code, unused_imports)]\nmod {name} {{\n{code}\n}}"
        )
        .expect("write a module");
    }
    program.push_str(
        r#"
use ::sce_forge_runtime::codec::{SceCursor, VecSink};

macro_rules! read {
    ($module:ident, $codec:ident, $view:ident, $wire:ident, $frames:expr) => {{
        use $module::{$codec, $view, $wire};
        let mut lines = Vec::new();
        for frame in $frames {
            let frame: &[u8] = frame;
            lines.push(match $view::decode(&mut SceCursor::new(frame)) {
                Err(refused) => format!("{refused:?}"),
                Ok(view) => {
                    let mut bytes = Vec::new();
                    assert!($wire::encode_form(&view, &mut VecSink::new(&mut bytes)).is_ok());
                    assert_eq!(bytes, frame, "the view writes the frame it read");
                    let mut built = $codec::default();
                    view.into_builder(&mut built).expect("the view fits its builder");
                    let mut bytes = Vec::new();
                    assert!($wire::encode_form(&built, &mut VecSink::new(&mut bytes)).is_ok());
                    assert_eq!(bytes, frame, "the builder writes the frame the view read");
                    "read".to_string()
                }
            });
        }
        let started = |bytes: Vec<u8>| format!("{bytes:02x?}");
        let mut view = Vec::new();
        assert!($wire::encode_form(&$view::new(), &mut VecSink::new(&mut view)).is_ok());
        let mut value = Vec::new();
        assert!($wire::encode_form(&$codec::default(), &mut VecSink::new(&mut value)).is_ok());
        assert_eq!(view, value, "a view starts as its codec's value does");
        println!("{} {} {}", stringify!($module), lines.join(" "), started(view));
    }};
}

fn main() {
    // Two entries, the first with its Z set, and what the flag says is beside
    // them or in their place; then a frame that ends where an entry is owed.
    let both: [&[u8]; 3] = [&[0x81, 0x81, 0xAA, 0x02, 0xBB, 0x07], &[0x01], &[0x81, 0x81, 0xAA]];
    read!(codec_beside, CodecBeside, CodecBesideView, CodecBesideWire, both);
    let set: [&[u8]; 3] = [&[0x81, 0x81, 0xAA, 0x02, 0xBB], &[0x01, 0x07], &[0x81]];
    read!(codec_where_set, CodecWhereSet, CodecWhereSetView, CodecWhereSetWire, set);
    let clear: [&[u8]; 3] = [&[0x01, 0x81, 0xAA, 0x02, 0xBB], &[0x81, 0x07], &[0x01]];
    read!(codec_where_clear, CodecWhereClear, CodecWhereClearView, CodecWhereClearWire, clear);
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
            "codec_beside read read NeedMoreBytes [00]",
            "codec_where_set read read NeedMoreBytes [00, 00]",
            "codec_where_clear read read NeedMoreBytes [00, 00, 00]",
        ]
    );
}
