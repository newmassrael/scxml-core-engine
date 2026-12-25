// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust unit reads some of its numbers as a `u64`, or as the type of the
//! carrier it writes them into: a carrier a chain is scanned by, the identifier
//! of a chain's entry, the tag a body holds, the number of an enum a line's text
//! is looked up by. It converts such a number where the type its document gives
//! it is narrower, and prints it as it stands where the two are one type: a
//! conversion of a type to itself is what `clippy::useless_conversion` refuses,
//! and a consumer lints a generated unit with its own crate. The generator prints
//! every such conversion through `rust_widened` of
//! `sce-build/src/forge/generator.rs`, which asks the type; here each place is
//! generated at carriers of 8, 16, 32 and 64 bits.

use std::path::PathBuf;

use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The unsigned carriers a document may declare, by their bits.
const WIDTHS: [u32; 4] = [8, 16, 32, 64];

/// The Rust the document `name` generates with its views, where `documents` are
/// the files beside it, itself among them: each of its files, joined, its
/// whitespace read as one space so a statement is found however it is laid out.
fn rust_of(name: &str, documents: &[(&str, String)]) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "sce_rust_widens_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("make the fixture directory");
    for (stem, text) in documents {
        std::fs::write(dir.join(format!("{stem}.scxml")), text).expect("write a fixture");
    }
    let source = &documents
        .iter()
        .find(|(stem, _)| *stem == name)
        .expect("the document is among its files")
        .1;
    let generated = sce_build::compile_forge_with_imports(
        source,
        DocumentLabel::symmetric(name),
        Language::Rust,
        &dir,
        &ForgeCompileOptions {
            views: true,
            ..ForgeCompileOptions::default()
        },
    );
    let _ = std::fs::remove_dir_all(&dir);
    let code = generated
        .unwrap_or_else(|e| panic!("{name} generates for Rust: {e}\n{source}"))
        .files
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n");
    code.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `value` of the unsigned type of `from` bits as the unit holds it in the
/// unsigned type of `to` bits: as it stands where the two are one type.
fn widened(value: &str, from: u32, to: u32) -> String {
    if from == to {
        value.to_string()
    } else {
        format!("u{to}::from({value})")
    }
}

/// Assert that `code`, what `what` generates, holds `wanted`.
fn assert_prints(code: &str, wanted: &str, what: &str) {
    assert!(
        code.contains(wanted),
        "{what} does not print `{wanted}`:\n{code}"
    );
}

/// A codec document `name` of the elements `body`, after its imports `imports`.
fn codec(name: &str, imports: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  {imports}
  <datamodel>
    {body}
  </datamodel>
</scxml>"#
    )
}

/// A chain's entry whose kind is a plain field of `bits` bits, or a flag of
/// four bits or of all but eight of its carrier of `bits` bits, and whose
/// carrier says that another entry follows.
fn entry(bits: u32) -> String {
    let bytes = bits / 8;
    let upper = if bits > 8 {
        format!(r#"<sce:flag name="upper" bit="8" width="{}"/>"#, bits - 8)
    } else {
        String::new()
    };
    codec(
        "w_entry",
        "",
        &format!(
            r#"<sce:flags id="head" sce:type="uint{bits}" sce:byte="0" sce:bit-size="{bits}">
      <sce:flag name="kind" bit="0" width="4"/>
      <sce:flag name="more" bit="7"/>
      {upper}
    </sce:flags>
    <sce:field id="number" sce:type="uint{bits}" sce:byte="{bytes}" sce:bit-size="{bits}"/>"#
        ),
    )
}

/// A chain of [`entry`] identified by what `identified` states, and a field
/// that is there where an entry of the kind 4 is.
fn chain(identified: &str) -> String {
    codec(
        "w_chain",
        r#"<sce:import src="w_entry.scxml" kind="codec" as="w_entry"/>"#,
        &format!(
            r#"<sce:tlv-chain id="entries" type="w_entry" sce:byte="0" max-depth="3"
                   terminate-on="entry-flag" entry-flag-name="more" {identified}/>
    <sce:field id="tail" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="entries.has(4)"/>"#
        ),
    )
}

/// An entry answers the number its carrier holds to the scan of every chain of
/// it.
///
/// Turns red where `entry_carriers_context` of `rust_view.rs` prints a
/// conversion without asking the carrier's type.
#[test]
fn an_entry_answers_its_carrier_to_a_scan_as_a_u64() {
    for bits in WIDTHS {
        let code = rust_of("w_entry", &[("w_entry", entry(bits))]);
        assert_prints(
            &code,
            &format!(
                "match field {{ 0 => {}, _ => 0, }}",
                widened("self.head", bits, 64)
            ),
            &format!("an entry of a carrier of {bits} bits"),
        );
    }
}

/// The kind of an entry is read as a `u64` whatever it is read from: a field,
/// a carrier less the flags the chain leaves out, and a flag, whose getter
/// answers the narrowest integer that holds it, where a decode reads the entry
/// it has built, and the field or the carrier the entry's form presents, where
/// an encode does.
///
/// Turns red where `chain_entry_identifier` of `generator.rs` or
/// `entry_identifier` of `rust_source.rs` converts what it reads without asking
/// its type.
#[test]
fn an_entrys_kind_is_read_as_a_u64() {
    for bits in WIDTHS {
        let read = |identified: &str| {
            rust_of(
                "w_chain",
                &[("w_entry", entry(bits)), ("w_chain", chain(identified))],
            )
        };
        let form = |field: &str| {
            widened(
                &format!("super::w_entry::WEntryForm::{field}(entry)"),
                bits,
                64,
            )
        };

        let whole = read(r#"entry-id="number""#);
        let what = format!("a chain of entries whose kind is a field of {bits} bits");
        let decoded = format!("0 => {} == 4u64", widened("_e.number", bits, 64));
        assert_prints(&whole, &decoded, &what);
        assert_prints(&whole, &format!("{} == 4u64", form("number")), &what);

        let every = u64::MAX >> (64 - bits);
        let kept = every & !(1 << 7);
        let less = read(r#"entry-id="head" entry-id-except="head.more""#);
        let what = format!("a chain of entries whose kind is most of {bits} bits");
        let decoded = format!("({} & {kept}u64) == 4u64", widened("_e.head", bits, 64));
        assert_prints(&less, &decoded, &what);
        let encoded = format!("({} & 0x{kept:X}) == 4u64", form("head"));
        assert_prints(&less, &encoded, &what);

        // A flag of four bits is a byte to the reader of its carrier.
        let flag = read(r#"entry-id="head.kind""#);
        let what = format!("a chain of entries whose kind is four of {bits} bits");
        assert_prints(&flag, "0 => u64::from(_e.kind()) == 4u64", &what);
        let encoded = format!("({} & 0xF) == 4u64", form("head"));
        assert_prints(&flag, &encoded, &what);

        // One of 24 bits is a `u32`, and one of 56 a `u64`.
        if bits > 8 {
            let upper = read(r#"entry-id="head.upper""#);
            let held = (bits - 8).next_power_of_two();
            assert_prints(
                &upper,
                &format!("0 => {} == 4u64", widened("_e.upper()", held, 64)),
                &format!(
                    "a chain of entries whose kind is {} of {bits} bits",
                    bits - 8
                ),
            );
        }
    }
}

/// A flag of all 64 bits of its carrier is the carrier: no conversion, and no
/// mask of every bit (`clippy::identity_op`).
///
/// Turns red where `entry_identifier` of `rust_source.rs` masks a flag that
/// leaves out no bit.
#[test]
fn a_kind_that_is_a_flag_of_every_bit_is_its_carrier() {
    let entry = codec(
        "w_entry",
        "",
        r#"<sce:flags id="head" sce:type="uint64" sce:byte="0" sce:bit-size="64">
      <sce:flag name="kind" bit="0" width="64"/>
    </sce:flags>
    <sce:flags id="ctl" sce:type="uint8" sce:byte="8" sce:bit-size="8">
      <sce:flag name="more" bit="0"/>
    </sce:flags>
    <sce:field id="body" sce:type="uint8" sce:byte="9" sce:bit-size="8"/>"#,
    );
    let code = rust_of(
        "w_chain",
        &[
            ("w_entry", entry),
            ("w_chain", chain(r#"entry-id="head.kind""#)),
        ],
    );
    for said in [
        "0 => _e.kind() == 4u64",
        "super::w_entry::WEntryForm::head(entry) == 4u64",
    ] {
        assert_prints(
            &code,
            said,
            "a chain of entries whose kind is a whole carrier",
        );
    }
}

/// The tag a catch-all body holds, a byte, fills a flag of its parent's carrier
/// in the carrier's type.
///
/// Turns red where `derive_parent_tag` of `rust_source.rs` converts the tag
/// without asking the carrier's type.
#[test]
fn a_parents_carrier_takes_the_tag_of_its_body_in_its_type() {
    let leaf = |name: &str| {
        codec(
            name,
            "",
            r#"<sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#,
        )
    };
    let child = codec(
        "w_child",
        r#"<sce:import src="w_near.scxml" kind="codec" as="w_near"/>
  <sce:import src="w_far.scxml" kind="codec" as="w_far"/>"#,
        r#"<sce:variant>
      <sce:arm value="0x00" type="w_near"/>
      <sce:arm value="0x01" type="w_far" default="true"/>
      <sce:default type="w_near"/>
    </sce:variant>"#,
    );
    for bits in WIDTHS {
        let parent = codec(
            "w_parent",
            r#"<sce:import src="w_child.scxml" kind="codec" as="w_child">
    <sce:variant-dispatch flag="head.pick"/>
  </sce:import>"#,
            &format!(
                r#"<sce:flags id="head" sce:type="uint{bits}" sce:byte="0" sce:bit-size="{bits}">
      <sce:flag name="low" bit="0" width="3"/>
      <sce:flag name="pick" bit="5" width="2"/>
    </sce:flags>
    <sce:embed id="body" type="w_child" sce:byte="{}"/>"#,
                bits / 8
            ),
        );
        let code = rust_of(
            "w_parent",
            &[
                ("w_near", leaf("w_near")),
                ("w_far", leaf("w_far")),
                ("w_child", child.clone()),
                ("w_parent", parent),
            ],
        );
        assert_prints(
            &code,
            &format!(
                "WChildVariantForm::Default {{ tag, .. }} => {} & 0x3",
                widened("tag.get()", 8, bits)
            ),
            &format!("a parent whose carrier has {bits} bits"),
        );
    }
}

/// A flag of every bit of its carrier takes the tag as it stands: no mask of
/// every bit (`clippy::identity_op`).
///
/// Turns red where `derive_parent_tag` of `rust_source.rs` masks the tag by the
/// bits of a flag that leaves out none of its carrier's.
#[test]
fn a_flag_that_is_its_carrier_takes_the_tag_of_its_body_unmasked() {
    let leaf = codec(
        "w_near",
        "",
        r#"<sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#,
    );
    let child = codec(
        "w_child",
        r#"<sce:import src="w_near.scxml" kind="codec" as="w_near"/>"#,
        r#"<sce:variant>
      <sce:arm value="0x00" type="w_near" default="true"/>
      <sce:default type="w_near"/>
    </sce:variant>"#,
    );
    let parent = codec(
        "w_parent",
        r#"<sce:import src="w_child.scxml" kind="codec" as="w_child">
    <sce:variant-dispatch flag="head.pick"/>
  </sce:import>"#,
        r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="pick" bit="0" width="8"/>
    </sce:flags>
    <sce:embed id="body" type="w_child" sce:byte="1"/>"#,
    );
    let code = rust_of(
        "w_parent",
        &[("w_near", leaf), ("w_child", child), ("w_parent", parent)],
    );
    assert_prints(
        &code,
        "WChildVariantForm::Default { tag, .. } => tag.get() }",
        "a parent whose flag is its carrier",
    );
}

/// The number of an enum's value is what the table of its texts is read by, a
/// `u64`.
///
/// Turns red where `enum_number` of `rust_source/content_line.rs` converts the
/// number without asking the enum's underlying type.
#[test]
fn a_line_looks_the_text_of_an_enum_up_by_a_u64() {
    for bits in WIDTHS {
        let status = format!(
            r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="w_status" sce:underlying-type="uint{bits}">
  <datamodel>
    <data id="variants">
      <sce:variant name="open" value="1" sce:text="OPEN"/>
      <sce:variant name="closed" value="2" sce:text="CLOSED"/>
    </data>
  </datamodel>
</scxml>"#
        );
        let line = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="codec" sce:encode-may-fail="true"
       sce:encoding="content-line" sce:codec-format="2" sce:component="VEVENT" name="w_line">
  <sce:import src="w_status.scxml" kind="enum" as="status"/>
  <datamodel>
    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="state" sce:type="enum:status" sce:property="STATUS"/>
    <data id="who" sce:type="optional&lt;string&gt;" sce:property="ATTENDEE" sce:repeated="true" sce:max-count="3" sce:max-size="24"/>
    <data id="whoState" sce:type="enum:status" sce:property="ATTENDEE" sce:param="PARTSTAT"/>
  </datamodel>
</scxml>"#;
        let code = rust_of(
            "w_line",
            &[("w_status", status), ("w_line", line.to_string())],
        );
        let what = format!("a line of an enum of {bits} bits");
        let number = |value: &str| widened(&format!("{value}.to_underlying()"), bits, 64);
        assert_prints(
            &code,
            &format!("out.enum_value(TEXTS_STATUS, {})?;", number("v")),
            &what,
        );
        assert!(
            code.contains("out.enum_param(\"PARTSTAT\", TEXTS_STATUS, ")
                && code.contains(".to_underlying()")
                && (bits < 64) == code.contains("u64::from("),
            "{what} does not write its parameter by the number of the enum:\n{code}"
        );
    }
}
