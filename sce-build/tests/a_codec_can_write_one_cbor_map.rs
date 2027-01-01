//! `sce:encoding="cbor"` — a codec that writes one CBOR map (RFC 8949)
//! whose entries are keyed by small unsigned integers (SCE_FORGE.md §4.6).
//!
//! The first consumer is the SCE Mesh envelope (SCE_MESH.md §13), whose C++
//! codec is written by hand today: an integer-keyed map with six required
//! keys and optional ones, read in any order with unknown keys skipped. This
//! file holds the declaration — what the parser reads, what it refuses, and
//! that the page shows a CBOR codec and reads it back.

use sce_build::forge::model::{CborEntry, CodecEncoding, CodecModel, ForgeDocument, SceType};
use sce_build::forge::parser::parse_forge;
use sce_build::forge::value_type::{Bound, ValueType};
use sce_build::forge::{pseudo, unpseudo};
use sce_build::generator::Language;
use sce_build::{compile_forge_with_imports, DocumentLabel, ForgeCompileOptions};

/// A CBOR codec in codec format 2 whose `<datamodel>` holds `entries` verbatim.
fn document(root_attrs: &str, entries: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encoding="cbor" sce:codec-format="2"{root_attrs} name="probe_cbor" version="1.0">
  <datamodel>
    <data id="raw" sce:type="bytes" sce:direction="in"/>
{entries}
  </datamodel>
</scxml>
"#
    )
}

/// The shape of the Mesh envelope's head: required keys, an optional one,
/// an exact-length byte string and a bounded text. An entry of a bare type is
/// required and one of `optional<T>` may be absent (docs/adr/0055, section 8).
const ENVELOPE_HEAD: &str = r#"    <data id="id" sce:type="bytes" sce:key="0" sce:length="16" sce:direction="out"/>
    <data id="source" sce:type="string" sce:key="1" sce:max-size="256" sce:direction="out"/>
    <data id="pattern" sce:type="uint8" sce:key="3" sce:direction="out"/>
    <data id="deadline" sce:type="optional&lt;uint64&gt;" sce:key="12" sce:direction="out"/>
    <data id="urgent" sce:type="optional&lt;bool&gt;" sce:key="7" sce:direction="out"/>"#;

fn label() -> DocumentLabel<'static> {
    DocumentLabel {
        identifier: "probe_cbor",
        diagnostic_label: "probe_cbor",
    }
}

fn codec(text: &str) -> CodecModel {
    match parse_forge(text, label()) {
        Ok(Some(ForgeDocument::Codec(m))) => m,
        other => panic!("expected a codec, got {other:?}"),
    }
}

fn refusal(text: &str) -> String {
    match parse_forge(text, label()) {
        Err(e) => e.to_string(),
        Ok(other) => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn every_entry_is_read_with_its_key_and_its_bounds() {
    let m = codec(&document("", ENVELOPE_HEAD));
    assert_eq!(m.encoding, CodecEncoding::Cbor);
    assert!(
        m.fields.is_empty() && m.variant.is_none() && m.input_length.is_none(),
        "no positional member is filled for a CBOR codec: {m:?}"
    );
    let entry = |id: &str| -> &CborEntry {
        m.cbor_entries
            .iter()
            .find(|e| e.id == id)
            .unwrap_or_else(|| panic!("no entry '{id}' in {:?}", m.cbor_entries))
    };
    assert_eq!(m.cbor_entries.len(), 5, "the input frame is not an entry");
    assert_eq!(
        (
            entry("id").key,
            entry("id").is_required(),
            entry("id").length
        ),
        (0, true, Some(16))
    );
    // An exact length is the bound of its byte string (docs/adr/0101, section
    // 1.2), and `sce:max-size` the bracket of a text (section 1.3).
    assert_eq!(
        entry("id").sce_type,
        ValueType::Bytes { max: Bound::of(16) }
    );
    assert_eq!(
        entry("source").sce_type,
        ValueType::Text {
            max: Bound::of(256)
        }
    );
    assert_eq!(
        (
            entry("deadline").sce_type.clone(),
            entry("deadline").is_required()
        ),
        (
            ValueType::Optional {
                elem: Box::new(ValueType::Scalar(SceType::Uint64))
            },
            false
        )
    );
    assert_eq!(
        entry("urgent").sce_type,
        ValueType::Optional {
            elem: Box::new(ValueType::Scalar(SceType::Bool))
        }
    );
    assert_eq!(entry("pattern").sce_type, ValueType::Scalar(SceType::Uint8));
}

#[test]
fn the_page_shows_a_cbor_codec_and_reads_it_back() {
    let doc = ForgeDocument::Codec(codec(&document("", ENVELOPE_HEAD)));
    let page = pseudo::render(&doc).expect("a CBOR codec renders");
    assert!(page.contains("encoding cbor"), "{page}");
    assert!(page.contains("entry id: bytes key 0 length 16"), "{page}");
    assert!(page.contains("entry source: string[256] key 1"), "{page}");
    assert!(
        page.contains("entry deadline: optional<uint64> key 12"),
        "{page}"
    );
    let back = unpseudo::parse(&page).expect("the page reads back");
    assert_eq!(
        unpseudo::ir_for_comparison(&back).expect("serializes"),
        unpseudo::ir_for_comparison(&doc).expect("serializes"),
        "the round trip changed the codec:\n{page}"
    );
}

#[test]
fn a_position_on_an_entry_is_refused_rather_than_ignored() {
    let why = refusal(&document(
        "",
        r#"    <data id="n" sce:type="uint8" sce:key="0" sce:byte="0" sce:direction="out"/>"#,
    ));
    assert!(why.contains("sce:byte"), "{why}");

    let why = refusal(&document(
        r#" sce:default-endian="little""#,
        r#"    <data id="n" sce:type="uint8" sce:key="0" sce:direction="out"/>"#,
    ));
    assert!(why.contains("sce:default-endian"), "{why}");

    let why = refusal(&document(
        "",
        r#"    <sce:field id="n" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#,
    ));
    assert!(why.contains("field"), "{why}");
}

/// A key is a number of 0 to 255: one past the largest its head holds in one byte is one, and is
/// counted at the two bytes it is written in. Red if a key past 23 is refused again, or if the most
/// a codec encodes to counts every key at one byte.
#[test]
fn a_key_is_a_number_to_255_and_names_one_entry() {
    use sce_build::forge::cbor_codec::max_encoded_bytes;
    use sce_build::forge::model::Measured;
    use sce_build::forge::value_type::TypeScope;

    for (key, bytes) in [(23, 4), (24, 5), (255, 5)] {
        let m = codec(&document(
            "",
            &format!(r#"    <data id="n" sce:type="uint8" sce:key="{key}" sce:direction="out"/>"#),
        ));
        assert_eq!(m.cbor_entries[0].key, key);
        assert_eq!(
            max_encoded_bytes(&m, Measured::Bound, &TypeScope::default()),
            Ok(bytes),
            "the map's head, the key {key} and two bytes of a number"
        );
    }

    let why = refusal(&document(
        "",
        r#"    <data id="n" sce:type="uint8" sce:key="256" sce:direction="out"/>"#,
    ));
    assert!(why.contains("256"), "{why}");

    let why = refusal(&document(
        "",
        r#"    <data id="a" sce:type="uint8" sce:key="2" sce:direction="out"/>
    <data id="b" sce:type="uint8" sce:key="2" sce:direction="out"/>"#,
    ));
    assert!(why.contains("sce:key") && why.contains('2'), "{why}");

    let why = refusal(&document(
        "",
        r#"    <data id="n" sce:type="uint8" sce:direction="out"/>"#,
    ));
    assert!(why.contains("sce:key"), "{why}");
}

#[test]
fn a_bound_is_held_to_the_kind_it_bounds() {
    let why = refusal(&document(
        "",
        r#"    <data id="s" sce:type="string" sce:key="0" sce:length="4" sce:direction="out"/>"#,
    ));
    assert!(why.contains("sce:length"), "{why}");

    let why = refusal(&document(
        "",
        r#"    <data id="n" sce:type="uint8" sce:key="0" sce:max-size="4" sce:direction="out"/>"#,
    ));
    assert!(why.contains("sce:max-size"), "{why}");

    let why = refusal(&document(
        "",
        r#"    <data id="b" sce:type="bytes" sce:key="0" sce:length="4" sce:max-size="8" sce:direction="out"/>"#,
    ));
    assert!(why.contains("sce:max-size"), "{why}");
}

/// The decode reads each entry into a local of a name of its own, so an entry called
/// `cursor`, `c`, `count` or `i` hides no name the function reads: Rust, Kotlin and C++ bind it
/// under `held_`, which no name of theirs begins with. What the Rust module reads is held by
/// `backends/rust/forge-conformance/tests/forge_cbor_names.rs`. Red if an entry is bound under
/// its own name again: Rust would count the map's entries by the entry `count`.
#[test]
fn an_entry_hides_no_local_of_the_decode_that_reads_it() {
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cbor_codec");
    let name = "codec_cbor_generator_names";
    let text = std::fs::read_to_string(fixtures.join(format!("{name}.scxml"))).expect("read");
    // The end of the statement above the first binding, the text on each side of a bound name, and
    // how the binding of `cursor`, the first one, opens.
    for (lang, first, before, after, opens) in [
        (
            Language::Rust,
            "(&mut c)?;\n        ",
            "let mut held_",
            ": ",
            "let mut held_cursor: ",
        ),
        (
            Language::Kotlin,
            "return _refused }\n            ",
            "var held_",
            ": ",
            "var held_cursor: ",
        ),
        (
            Language::Cpp,
            "return count.error();\n        ",
            "> held_",
            ";\n",
            "std::optional<",
        ),
    ] {
        let output = compile_forge_with_imports(
            &text,
            DocumentLabel::symmetric(name),
            lang,
            &fixtures,
            &ForgeCompileOptions::default(),
        )
        .unwrap_or_else(|e| panic!("{lang:?}: {}", e.error));
        let code: String = output.files.into_iter().map(|(_, code)| code).collect();
        for entry in ["cursor", "c", "count", "i", "value"] {
            assert_eq!(
                code.matches(&format!("{before}{entry}{after}")).count(),
                1,
                "{lang:?}: {entry}\n{code}"
            );
        }
        let opening = format!("{first}{opens}");
        assert!(code.contains(&opening), "{lang:?}: {opening}\n{code}");
    }
}
