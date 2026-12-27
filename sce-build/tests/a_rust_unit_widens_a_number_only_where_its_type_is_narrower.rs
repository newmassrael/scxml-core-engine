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
//! `sce-build/crates/emit/src/forge/generator.rs`, which asks the type; here each place is
//! generated at carriers of 8, 16, 32 and 64 bits.
//!
//! The tag a body holds is of the body's own type, so the carrier that takes
//! its bits may be the narrower of the two: `rust_tag_bits` keeps the flag's
//! bits in the tag's type and casts what is left. The units of that shape are
//! compiled and run here as well.

use crate::common;

use std::path::PathBuf;
use std::process::Command;

use sce_build::generator::Language;
use sce_build::toolchain::require_or_skip;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The unsigned carriers a document may declare, by their bits.
const WIDTHS: [u32; 4] = [8, 16, 32, 64];

/// The Rust the document `name` generates, with its views where `views`, where
/// `documents` are the files beside it, itself among them: each of its files,
/// joined.
fn generated(name: &str, documents: &[(&str, String)], views: bool) -> String {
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
            views,
            ..ForgeCompileOptions::default()
        },
    );
    let _ = std::fs::remove_dir_all(&dir);
    generated
        .unwrap_or_else(|e| panic!("{name} generates for Rust: {e}\n{source}"))
        .files
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n")
}

/// [`generated`] with its views, its whitespace read as one space so a
/// statement is found however it is laid out.
fn rust_of(name: &str, documents: &[(&str, String)]) -> String {
    generated(name, documents, true)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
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

/// The documents of a body whose variant has a catch-all, `w_child`, and of its
/// arms: its tag is a field of its own of `tag` bits, or, where that is none, a
/// byte its caller hands it.
fn body_documents(tag: Option<u32>) -> Vec<(&'static str, String)> {
    let leaf = |name: &str| {
        codec(
            name,
            "",
            r#"<sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#,
        )
    };
    let (kind, tagged) = match tag {
        Some(bits) => (
            format!(
                r#"<sce:field id="kind" sce:type="uint{bits}" sce:byte="0" sce:bit-size="{bits}"/>"#
            ),
            r#" tag="kind""#,
        ),
        None => (String::new(), ""),
    };
    let child = codec(
        "w_child",
        r#"<sce:import src="w_near.scxml" kind="codec" as="w_near"/>
  <sce:import src="w_far.scxml" kind="codec" as="w_far"/>"#,
        &format!(
            r#"{kind}
    <sce:variant{tagged}>
      <sce:arm value="0x00" type="w_near"/>
      <sce:arm value="0x01" type="w_far" default="true"/>
      <sce:default type="w_near"/>
    </sce:variant>"#
        ),
    );
    vec![
        ("w_near", leaf("w_near")),
        ("w_far", leaf("w_far")),
        ("w_child", child),
    ]
}

/// The import of `w_child` that dispatches it on `head.pick`.
const DISPATCHED: &str = r#"<sce:import src="w_child.scxml" kind="codec" as="w_child">
    <sce:variant-dispatch flag="head.pick"/>
  </sce:import>"#;

/// A codec `name` of a carrier of `bits` bits, whose flag `pick` is `width`
/// bits from `bit`, that embeds `w_child` after it.
fn embedding(name: &str, bits: u32, bit: u32, width: u32) -> String {
    codec(
        name,
        DISPATCHED,
        &format!(
            r#"<sce:flags id="head" sce:type="uint{bits}" sce:byte="0" sce:bit-size="{bits}">
      <sce:flag name="pick" bit="{bit}" width="{width}"/>
    </sce:flags>
    <sce:embed id="body" type="w_child" sce:byte="{}"/>"#,
            bits / 8
        ),
    )
}

/// A codec `name` whose variant holds `w_child` at an arm and at the default
/// arm, its tag the flag `sel` of a carrier of `bits` bits and `pick`, two
/// bits outside that tag.
fn at_an_arm(name: &str, bits: u32) -> String {
    codec(
        name,
        &format!(
            r#"<sce:import src="w_near.scxml" kind="codec" as="w_near"/>
  {DISPATCHED}"#
        ),
        &format!(
            r#"<sce:flags id="head" sce:type="uint{bits}" sce:byte="0" sce:bit-size="{bits}">
      <sce:flag name="sel" bit="0" width="2"/>
      <sce:flag name="pick" bit="5" width="2"/>
    </sce:flags>
    <sce:variant tag="head.sel">
      <sce:arm value="0x0" type="w_near" default="true"/>
      <sce:arm value="0x1" type="w_child"/>
      <sce:default type="w_child"/>
    </sce:variant>"#
        ),
    )
}

/// A codec `name` whose variant's tag is a carrier of `bits` bits without its
/// flag `last`, and whose default arm holds `w_child`, dispatched on `pick`,
/// two bits inside that tag.
fn inside_the_tag(name: &str, bits: u32) -> String {
    codec(
        name,
        &format!(
            r#"<sce:import src="w_near.scxml" kind="codec" as="w_near"/>
  {DISPATCHED}"#
        ),
        &format!(
            r#"<sce:flags id="head" sce:type="uint{bits}" sce:byte="0" sce:bit-size="{bits}">
      <sce:flag name="id" bit="0" width="5"/>
      <sce:flag name="pick" bit="5" width="2"/>
      <sce:flag name="last" bit="7"/>
    </sce:flags>
    <sce:variant tag="head" tag-except="head.last">
      <sce:arm value="0x21" type="w_near" default="true"/>
      <sce:default type="w_child"/>
    </sce:variant>"#
        ),
    )
}

/// The Rust of the codec `w_parent` of the text `parent`, whose body's tag is
/// `tag` ([`body_documents`]).
fn rust_of_a_parent(tag: Option<u32>, parent: String) -> String {
    let mut documents = body_documents(tag);
    documents.push(("w_parent", parent));
    rust_of("w_parent", &documents)
}

/// Every type the tag of a body may have, with its bits: a byte its caller
/// hands it, and a field of its own.
fn tags() -> impl Iterator<Item = (Option<u32>, u32)> {
    std::iter::once((None, 8)).chain(WIDTHS.map(|bits| (Some(bits), bits)))
}

/// `tag`, a number of `held` bits, as a carrier of `bits` bits takes two of
/// them: masked in the tag's type, then of the carrier's.
fn two_bits_of(tag: &str, held: u32, bits: u32) -> String {
    use std::cmp::Ordering;
    match held.cmp(&bits) {
        Ordering::Less => format!("u{bits}::from({tag} & 0x3)"),
        Ordering::Equal => format!("{tag} & 0x3"),
        Ordering::Greater => format!("({tag} & 0x3) as u{bits}"),
    }
}

/// `read`, the tag of a body whose tag is `tag` ([`tags`]), a number of `held`
/// bits, as a carrier of `bits` bits takes it into a flag of two of its bits. Of
/// a tag the body reads itself it takes the low two. A byte its caller hands the
/// body it takes whole, and the encode refuses one past the flag
/// (docs/adr/0100 §1.2).
fn taken_of(tag: Option<u32>, read: &str, held: u32, bits: u32) -> String {
    match tag {
        Some(_) => two_bits_of(read, held, bits),
        None => widened(read, held, bits),
    }
}

/// `parent`, whose body's tag is `tag` and goes into a flag of two bits outside
/// its own tag, stating that its encode refuses a value where it does: a tag past
/// the flag, of a byte the body's caller hands it.
fn stating_its_refusal(tag: Option<u32>, parent: String) -> String {
    match tag {
        Some(_) => parent,
        None => parent.replace(
            r#"sce:kind="codec""#,
            r#"sce:kind="codec" sce:encode-may-fail="true""#,
        ),
    }
}

/// The tag a catch-all body holds, of its own type, fills a flag of its
/// parent's carrier in the carrier's type, narrower, equal or wider: the bits
/// the flag takes are kept in the tag's type, and a carrier the tag is wider
/// than takes them by a cast, since no conversion that loses nothing is there.
///
/// Turns red where `rust_tag_bits` of `generator.rs`, which `derive_parent_tag`
/// of `rust_source.rs` prints the tag through, converts it without asking which
/// type is the wider, or masks it in the carrier's, or where that one masks a
/// tag the encode refuses past the flag.
#[test]
fn a_parents_carrier_takes_the_bits_of_its_bodys_tag_in_its_type() {
    for (tag, held) in tags() {
        for bits in WIDTHS {
            let parent = stating_its_refusal(tag, embedding("w_parent", bits, 5, 2));
            let code = rust_of_a_parent(tag, parent);
            assert_prints(
                &code,
                &format!(
                    "WChildVariantForm::Default {{ tag, .. }} => {} }}",
                    taken_of(tag, "tag.get()", held, bits)
                ),
                &format!("a carrier of {bits} bits above a tag of {held}"),
            );
        }
    }
}

/// A flag of every bit of its carrier takes a tag no wider than the carrier as
/// it stands, with no mask of every bit (`clippy::identity_op`) and none the
/// tag's type has no value for, and of a wider tag the carrier's bits.
///
/// Turns red where `rust_tag_bits` of `generator.rs` masks a tag by a flag
/// that leaves out none of its bits, or masks none of a wider one.
#[test]
fn a_flag_that_is_its_carrier_takes_the_tag_of_its_body_whole() {
    for (tag, held) in tags() {
        for bits in WIDTHS {
            let code = rust_of_a_parent(tag, embedding("w_parent", bits, 0, bits));
            let taken = if held > bits {
                let every = u64::MAX >> (64 - bits);
                format!("(tag.get() & 0x{every:X}) as u{bits}")
            } else {
                widened("tag.get()", held, bits)
            };
            assert_prints(
                &code,
                &format!("WChildVariantForm::Default {{ tag, .. }} => {taken} }}"),
                &format!("a flag that is its carrier of {bits} bits above a tag of {held}"),
            );
        }
    }
}

/// The body of an arm fills a flag outside the variant's tag as an embedded one
/// does.
///
/// Turns red where `arm_dispatch_term` of `rust_source.rs` converts the tag of
/// the arm's body without asking which type is the wider.
#[test]
fn a_carrier_takes_the_bits_of_the_tag_of_an_arms_body_in_its_type() {
    for (tag, held) in tags() {
        for bits in WIDTHS {
            let parent = stating_its_refusal(tag, at_an_arm("w_parent", bits));
            let code = rust_of_a_parent(tag, parent);
            assert_prints(
                &code,
                &format!(
                    "WParentVariantForm::WChild(_b) => Some({})",
                    taken_of(tag, "super::w_child::WChildWire::tag_of(_b)", held, bits)
                ),
                &format!("a carrier of {bits} bits beside an arm's tag of {held}"),
            );
        }
    }
}

/// A default arm whose body is handed bits of the tag compares the tag of the
/// arm its body holds, a byte its caller hands it, whole with those bits, in
/// the type of the tag they are of.
///
/// Turns red where `default_pair_item` of `rust_source.rs` converts the body's
/// tag without asking whether its type is the narrower, or masks it.
#[test]
fn a_default_arms_pair_compares_its_bodys_whole_tag_in_the_type_of_its_own() {
    for bits in WIDTHS {
        let code = rust_of_a_parent(None, inside_the_tag("w_parent", bits));
        assert_prints(
            &code,
            &format!(
                "if {} == (tag.get() >> 5) & 0x3 {{",
                widened("super::w_child::WChildWire::tag_of(&body)", 8, bits),
            ),
            &format!("a tag of {bits} bits that hands its body two of them"),
        );
    }
}

/// Codecs whose body's tag has sixteen bits and their own carrier eight compile
/// as a consumer compiles them, and write of the body's tag what the flag
/// holds: its low bits, whatever the bits above them are. The body says the
/// flag, so a frame whose flag is another number is written with the body's; an
/// arm of another body leaves the flag as the value has it. A codec whose tag
/// has sixteen bits and hands two of them to a body as its tag, a byte, compiles
/// beside them: its default arm holds a body whose whole tag is those bits, and
/// none whose tag has them for its low bits and is another number.
///
/// Turns red where a site prints the conversion of a `u16` to a `u8` that
/// `rustc` has none of, where `rust_tag_bits` of `generator.rs` casts what it
/// did not mask, or where `default_pair_item` of `rust_source.rs` masks the
/// body's tag.
#[test]
fn a_rust_carrier_narrower_than_its_bodys_tag_holds_the_low_bits_of_it() {
    let Some(rustc) = require_or_skip("rustc", "compile and run the Rust codecs of a wide tag")
    else {
        return;
    };
    let mut documents = body_documents(Some(16));
    documents.push(("w_embed", embedding("w_embed", 8, 5, 2)));
    documents.push(("w_arm", at_an_arm("w_arm", 8)));
    // The body the pair holds takes its tag from its caller, so it is a document
    // of its own beside the one above.
    let handed = |text: String| text.replace("w_child", "w_handed");
    let (_, body) = body_documents(None).pop().expect("the body comes last");
    documents.push(("w_handed", handed(body)));
    documents.push(("w_pair", handed(inside_the_tag("w_pair", 16))));
    let mut program = String::new();
    for (name, _) in &documents {
        let code = generated(name, &documents, false);
        program += &format!("#[allow(dead_code, unused_imports)]\nmod {name} {{\n{code}\n}}\n");
    }
    program += r#"
use ::sce_forge_runtime::codec::{SceCursor, VecSink};

/// What the encode of the value a decode reads from `frame` writes.
macro_rules! rewritten {
    ($codec:path, $frame:expr) => {{
        let frame: &[u8] = &$frame;
        let value = <$codec>::decode(&mut SceCursor::new(frame)).expect("the frame decodes");
        let mut out = Vec::new();
        assert!(value.encode(&mut VecSink::new(&mut out)).is_ok(), "{frame:02x?} encodes");
        out
    }};
}

/// The body its caller hands the tag `tag`.
fn body(tag: u8) -> w_handed::WHanded {
    w_handed::WHanded::decode(&mut SceCursor::new(&[0x09]), tag).expect("a body")
}

fn main() {
    // The flag is the low two bits of the tag: of one no arm names, of the arm
    // 0x01, and of tags whose bits above them are all set.
    for frame in [
        [0x40, 0x01, 0x02, 0x09],
        [0x20, 0x00, 0x01, 0x09],
        [0x60, 0xFF, 0xFF, 0x09],
        [0x00, 0xFF, 0xFC, 0x09],
    ] {
        assert_eq!(rewritten!(w_embed::WEmbed, frame), frame);
    }
    // A flag that is not the one the body says is written as the body says it.
    assert_eq!(
        rewritten!(w_embed::WEmbed, [0x00, 0x01, 0x02, 0x09]),
        [0x40, 0x01, 0x02, 0x09]
    );

    // The arm 0x1 and the default arm hold the body, and the arm 0x0 another,
    // beside which the flag is the value's own.
    for frame in [[0x41, 0x01, 0x02, 0x09], [0x63, 0x01, 0x03, 0x09]] {
        assert_eq!(rewritten!(w_arm::WArm, frame), frame);
    }
    assert_eq!(rewritten!(w_arm::WArm, [0x60, 0x09]), [0x60, 0x09]);

    // The tag 0x1242 hands its body 2, and the flag beside the tag is the
    // value's own.
    let frame = [0x12, 0xC2, 0x09];
    assert_eq!(rewritten!(w_pair::WPair, frame), frame);
    let tag = w_pair::WPairUnknownTag::new(0x1242).expect("no arm names 0x1242");
    assert!(w_pair::WPairDefaultArm::new(tag, &body(2)).is_some());
    assert!(w_pair::WPairDefaultArm::new(tag, &body(3)).is_none());
    assert!(w_pair::WPairDefaultArm::new(tag, &body(6)).is_none());
}
"#;
    let dir = tempfile::tempdir().expect("a scratch folder");
    std::fs::write(dir.path().join("main.rs"), &program).expect("write the program");
    let run = |command: &mut Command, what: &str| {
        let out = command
            .current_dir(dir.path())
            .output()
            .unwrap_or_else(|e| panic!("run {what}: {e}"));
        assert!(
            out.status.success(),
            "{what} failed:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run(
        Command::new(rustc)
            .args(["--edition", "2021", "main.rs", "-o", "driver"])
            .args(common::rust_runtime::rustc_flags(
                &dir.path().join("runtime"),
            )),
        "rustc",
    );
    run(
        &mut Command::new(dir.path().join("driver")),
        "the Rust driver",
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
