// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0180, amendment of 2026-12-13: a codec's parts hold a least value,
//! `{Codec}Parts::VACANT`, a constant the build decides, which a writer fills a
//! place no read reads with; a codec whose parts hold a member the build can
//! state no constant of has none.
//!
//! The set is written to a scratch folder: the extension entry of the tree's
//! fixtures with its three bodies; the entry of the tree's `tag-except`
//! fixtures' default arm (`codec_variant_tag_except_by_enc`) with its bodies;
//! a body of a chain of one entry or more (`vac_chain_body`), whose parts hold
//! no least value; and an entry (`vac_entry`) whose one known arm holds that
//! body and whose default arm holds the pair of a tag and a body whose arm the
//! bits of the tag name, so its least value is the default arm's.

mod common;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The tree's fixtures.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The fixtures of the tree the set holds, by name.
const FIXTURES: [&str; 9] = [
    "codec_zenoh_ext_unit",
    "codec_zenoh_ext_zint",
    "codec_zenoh_ext_zbuf",
    "codec_zenoh_ext_entry",
    "codec_variant_tag_except_unit",
    "codec_variant_tag_except_qos",
    "codec_variant_tag_except_timestamp",
    "codec_variant_tag_except_by_enc",
    "codec_chain_admit_entry",
];

/// A body that is a chain of one entry or more: a list whose fewest is one,
/// which no constant of its parts holds.
const CHAIN_BODY: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="vac_chain_body">
  <sce:import src="codec_chain_admit_entry.scxml" kind="codec" as="codec_chain_admit_entry"/>
  <datamodel>
    <sce:tlv-chain id="entries" type="codec_chain_admit_entry" sce:byte="0"
                   terminate-on="entry-flag" entry-flag-name="Z"/>
  </datamodel>
</scxml>"#;

/// An entry whose known arm 0x43 holds [`CHAIN_BODY`] and whose default arm
/// holds a tag with its body, whose arm the bits `enc` of the tag name.
const ENTRY: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="vac_entry">
  <sce:import src="vac_chain_body.scxml" kind="codec" as="vac_chain_body"/>
  <sce:import src="codec_variant_tag_except_by_enc.scxml" kind="codec" as="codec_variant_tag_except_by_enc">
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
      <sce:arm value="0x43" type="vac_chain_body" default="true"/>
      <sce:default type="codec_variant_tag_except_by_enc"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

/// The documents of the set, each by its codec's name and its text.
fn documents() -> Vec<(String, String)> {
    FIXTURES
        .iter()
        .map(|name| {
            let text = std::fs::read_to_string(resources().join(format!("{name}.scxml")))
                .unwrap_or_else(|e| panic!("{name} is a fixture of the tree: {e}"));
            (name.to_string(), text)
        })
        .chain([
            ("vac_chain_body".to_string(), CHAIN_BODY.to_string()),
            ("vac_entry".to_string(), ENTRY.to_string()),
        ])
        .collect()
}

/// The Rust of each document of `set`, by its codec's name, the set written to
/// `dir`.
fn generated(dir: &Path, set: &[(String, String)]) -> Vec<(String, String)> {
    for (name, text) in set {
        std::fs::write(dir.join(format!("{name}.scxml")), text)
            .unwrap_or_else(|e| panic!("write {name}: {e}"));
    }
    let options = ForgeCompileOptions::default();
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

/// The least value of the extension entry holds the arm a value made by
/// default holds, its body's own least value; that of the entry whose known
/// arm's body has none holds the default arm, with the least tag whose bits
/// name the arm its body's least value holds; and a body of a chain of one
/// entry or more has none, nor has a codec that holds it in place.
///
/// Turns red where `vacant_arm` of `rust_source.rs` passes over the arm a
/// value made by default holds, chooses a tag whose bits do not name the body's
/// arm, or where `vacant_of` admits a list whose fewest is above none.
#[test]
fn a_codecs_parts_hold_the_least_value_the_build_decides() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &documents());
    let entry = flat(&codes, "codec_zenoh_ext_entry");
    assert!(
        entry.contains(
            "pub const VACANT: Self = Self { header: 0, body: \
             CodecZenohExtEntryPartsBody::CodecZenohExtUnit(\
             <super::codec_zenoh_ext_unit::CodecZenohExtUnitParts>::VACANT), };"
        ),
        "the extension entry's least value is not its unit arm's:\n{entry}"
    );
    let defaulted = flat(&codes, "vac_entry");
    assert!(
        defaulted.contains(
            "pub const VACANT: Self = Self { header: 0, body: VacEntryPartsBody::Default(\
             VacEntryDefaultArm { tag: match VacEntryUnknownTag::new(0) { Some(_t) => _t, \
             None => panic!(\"a tag no arm names\") }, body: \
             <super::codec_variant_tag_except_by_enc::CodecVariantTagExceptByEncParts<'a>>::VACANT }), };"
        ),
        "the entry's least value is not its default arm's, of the tag 0:\n{defaulted}"
    );
    let chain = flat(&codes, "vac_chain_body");
    assert!(
        !chain.contains("pub const VACANT"),
        "a body of a chain of one entry or more holds a least value:\n{chain}"
    );
}

/// The set compiles, and each least value is the value its checked
/// constructors build: the default arm's pair equals the one
/// `VacEntryDefaultArm::new` admits, and each encodes the bytes that value
/// encodes.
///
/// Turns red where `vacant_definition` of `rust_source.rs` prints a constant
/// the compiler refuses, or a tag `VacEntryUnknownTag::new` refuses, or where
/// `Bounded::empty` of the runtime is not a constant.
#[test]
fn a_least_value_is_the_value_its_checked_constructors_build() {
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
    let codes = generated(dir.path(), &documents());
    let mut program = String::new();
    for (name, code) in &codes {
        writeln!(
            program,
            "#[allow(dead_code, unused_imports)]\nmod {name} {{\n{code}\n}}"
        )
        .expect("write a module");
    }
    program.push_str(
        r#"
use ::sce_forge_runtime::codec::VecSink;
use codec_variant_tag_except_by_enc::{CodecVariantTagExceptByEncParts, CodecVariantTagExceptByEncPartsBody};
use codec_variant_tag_except_unit::CodecVariantTagExceptUnitParts;
use codec_zenoh_ext_entry::{CodecZenohExtEntryParts, CodecZenohExtEntryPartsBody};
use codec_zenoh_ext_unit::CodecZenohExtUnitParts;
use vac_entry::{VacEntryDefaultArm, VacEntryParts, VacEntryPartsBody, VacEntryUnknownTag};

/// Slots of a staged list, filled by the constant with no call.
const SLOTS: [CodecZenohExtEntryParts<'static>; 3] = [CodecZenohExtEntryParts::VACANT; 3];

fn main() {
    let checked = VacEntryParts {
        header: 0,
        body: VacEntryPartsBody::Default(
            VacEntryDefaultArm::new(
                VacEntryUnknownTag::new(0).expect("0 is a tag no arm names"),
                CodecVariantTagExceptByEncParts {
                    body: CodecVariantTagExceptByEncPartsBody::CodecVariantTagExceptUnit(
                        CodecVariantTagExceptUnitParts {},
                    ),
                },
            )
            .expect("the bits of 0 name the unit arm"),
        ),
    };
    let mut vacant_bytes = Vec::new();
    let Ok(()) = VacEntryParts::VACANT.encode(&mut VecSink::new(&mut vacant_bytes));
    let mut checked_bytes = Vec::new();
    let Ok(()) = checked.encode(&mut VecSink::new(&mut checked_bytes));
    println!(
        "entry {} {:?} {:?}",
        format!("{:?}", VacEntryParts::VACANT) == format!("{:?}", checked),
        vacant_bytes,
        checked_bytes
    );
    let unit = CodecZenohExtEntryParts {
        header: 0,
        body: CodecZenohExtEntryPartsBody::CodecZenohExtUnit(CodecZenohExtUnitParts {}),
    };
    let mut slot_bytes = Vec::new();
    let Ok(()) = SLOTS[2].encode(&mut VecSink::new(&mut slot_bytes));
    let mut unit_bytes = Vec::new();
    let Ok(()) = unit.encode(&mut VecSink::new(&mut unit_bytes));
    println!(
        "extension {} {:?} {:?}",
        format!("{:?}", SLOTS[2]) == format!("{:?}", unit),
        slot_bytes,
        unit_bytes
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
        ["entry true [0] [0]", "extension true [0] [0]"]
    );
}
