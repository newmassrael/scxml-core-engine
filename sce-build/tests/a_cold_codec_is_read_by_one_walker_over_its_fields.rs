// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A codec a build reads once per event, outside the hot closure of the roots
//! it names, is read by the runtime's one walker over the table of its fields
//! where every field is of a kind a row states (docs/adr/0155): its read is one
//! call of `read_table`, its write, where its encode refuses no value, one
//! call of `write_table`, and what it declares is what it declares with no
//! codec named. No hot body calls the walker, and a build that names no hot root
//! prints no table, so no golden moves.

use std::path::PathBuf;

use sce_build::forge::body_reads::{BodyReadSites, ColdCodecs, InlineDecode};
use sce_build::forge::shared_tables::{
    ArmBody, ColdCodec, NotATable, NotWrittenByTable, RowsAdapter, SharedTables, UnstatedField,
    VariantShape,
};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

fn resource_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .join("tests/forge/resources")
}

/// What the set of `documents`, each in the resources, reads of each codec's
/// body, every codec generated with its view or none.
fn sites_of(documents: &[&str], views: bool) -> BodyReadSites {
    let documents: Vec<String> = documents
        .iter()
        .map(|document| resource_dir().join(document).display().to_string())
        .collect();
    BodyReadSites::of_documents(&documents, &[], |_| views)
}

/// What the codec `name` generates for Rust under `options`.
fn output_with(name: &str, options: &ForgeCompileOptions) -> sce_build::generator::GeneratedOutput {
    let path = resource_dir().join(format!("{name}.scxml"));
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    sce_build::compile_forge_with_imports(
        &source,
        DocumentLabel::symmetric(name),
        Language::Rust,
        &resource_dir(),
        options,
    )
    .unwrap_or_else(|e| panic!("{name} generates for Rust: {e}"))
}

/// The Rust the codec `name` generates under `options`, every file joined.
fn rust_with(name: &str, options: &ForgeCompileOptions) -> String {
    output_with(name, options)
        .files
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The lines of `code` that declare a public item or member.
fn declarations(code: &str) -> Vec<&str> {
    code.lines()
        .map(str::trim)
        .filter(|line| line.starts_with("pub ") || line.starts_with("pub("))
        .collect()
}

/// The calls of the runtime's walkers, none of which a hot body makes.
const WALKERS: [&str; 4] = [
    "read_table(",
    "write_table(",
    "write_table_arm(",
    "read_chain_table(",
];

/// Every codec of the request's set.
const SET: [&str; 11] = [
    "codec_zenoh_request",
    "codec_zenoh_msg_put",
    "codec_zenoh_msg_del",
    "codec_zenoh_query",
    "codec_zenoh_wireexpr",
    "codec_zenoh_timestamp",
    "codec_zenoh_encoding",
    "codec_zenoh_ext_entry",
    "codec_zenoh_ext_unit",
    "codec_zenoh_ext_zint",
    "codec_zenoh_ext_zbuf",
];

/// With the put named hot, its closure is printed as before and calls no
/// walker; the cold codecs whose fields are rows read by one call of the
/// walker, and the request, which dispatches a variant, is printed as it is.
/// Every codec declares what it declares with the same codec named and its cold
/// codecs printed, so the tables alone are measured, and neither that build nor
/// one that names no codec calls a walker.
#[test]
fn no_hot_body_calls_the_walker_and_a_cold_codec_of_rows_is_one_call_of_it() {
    for views in [false, true] {
        let sites = sites_of(&["codec_zenoh_request.scxml"], views);
        let hot = sites
            .hot_codecs(["codec_zenoh_msg_put"])
            .unwrap_or_else(|e| panic!("codec_zenoh_msg_put is a codec of the set: {e}"));
        let named = ForgeCompileOptions {
            views,
            inline_decode: InlineDecode::Codecs(hot.clone()),
            body_reads: sites.clone(),
            ..ForgeCompileOptions::default()
        };
        let printed = ForgeCompileOptions {
            cold_codecs: ColdCodecs::Printed,
            ..named.clone()
        };
        let none = ForgeCompileOptions {
            views,
            body_reads: sites.clone(),
            ..ForgeCompileOptions::default()
        };
        for name in SET {
            assert!(sites.holds(name), "{name} is no codec of the set");
            let code = rust_with(name, &named);
            let plain = rust_with(name, &printed);
            let unnamed = rust_with(name, &none);
            for walker in WALKERS {
                assert!(
                    !plain.contains(walker),
                    "{name} calls `{walker}` with its cold codecs printed (views: {views}):\n{plain}"
                );
                assert!(
                    !unnamed.contains(walker),
                    "{name} calls `{walker}` with no codec named (views: {views}):\n{unnamed}"
                );
                if hot.is_hot(name) {
                    assert!(
                        !code.contains(walker),
                        "the hot {name} calls `{walker}` (views: {views}):\n{code}"
                    );
                }
            }
            assert_eq!(
                declarations(&code),
                declarations(&plain),
                "{name} declares otherwise by its table than printed (views: {views})"
            );
        }
        for (name, call) in [
            (
                "codec_zenoh_wireexpr",
                "::sce_forge_runtime::codec::read_table(cursor, &CODEC_ZENOH_WIREEXPR_FIELDS, \
                 &[u64::from(n)], _out);",
            ),
            (
                "codec_zenoh_msg_del",
                "::sce_forge_runtime::codec::read_table(cursor, &CODEC_ZENOH_MSG_DEL_FIELDS, \
                 &[], _out);",
            ),
            (
                "codec_zenoh_query",
                "::sce_forge_runtime::codec::read_table(cursor, &CODEC_ZENOH_QUERY_FIELDS, \
                 &[], _out);",
            ),
        ] {
            let code = rust_with(name, &named);
            assert!(
                code.contains(call),
                "the cold {name} is not read by one call of the walker (views: {views}):\n{code}"
            );
            assert_eq!(
                code.matches("read_table(").count(),
                1,
                "the cold {name} calls the walker other than once (views: {views}):\n{code}"
            );
        }
        // docs/adr/0155 section 3: a cold table codec whose encode refuses no
        // value is written by one call of the runtime's writer over the same
        // table, made with the numbers its encode derives; the key expression's
        // input, which its value says by holding its suffix, is handed the
        // writer as the value says it (docs/adr/0173 decision 2).
        for (name, call, derives) in [
            (
                "codec_zenoh_msg_del",
                "::sce_forge_runtime::codec::write_table(w, &CODEC_ZENOH_MSG_DEL_FIELDS, &[], \
                 &CodecZenohMsgDelRows(src, over))",
                &[
                    "Derive { into: Bits::range(Source::Row(0), 5, 1), from: Derived::Present(1) },",
                    "Derive { into: Bits::range(Source::Row(0), 7, 1), from: Derived::Present(2) },",
                ][..],
            ),
            (
                "codec_zenoh_query",
                "::sce_forge_runtime::codec::write_table(w, &CODEC_ZENOH_QUERY_FIELDS, &[], \
                 &CodecZenohQueryRows(src))",
                &[
                    "Derive { into: Bits::range(Source::Row(0), 5, 1), from: Derived::Present(1) },",
                    "Derive { into: Bits::range(Source::Row(0), 6, 1), from: Derived::Present(3) },",
                    "Derive { into: Bits::range(Source::Row(0), 7, 1), from: Derived::Present(4) },",
                    "Derive { into: Bits::whole(Source::Row(2)), from: Derived::Count(3) },",
                ][..],
            ),
            (
                "codec_zenoh_wireexpr",
                "::sce_forge_runtime::codec::write_table(w, &CODEC_ZENOH_WIREEXPR_FIELDS, \
                 &[u64::from(Self::input_n(src))], &CodecZenohWireexprRows(src))",
                &["Derive { into: Bits::whole(Source::Row(1)), from: Derived::Count(2) },"][..],
            ),
        ] {
            let code = rust_with(name, &named);
            assert!(
                code.contains(call),
                "the cold {name} is not written by one call of the writer (views: {views}):\n{code}"
            );
            assert_eq!(
                code.matches("write_table(").count(),
                1,
                "the cold {name} calls the writer other than once (views: {views}):\n{code}"
            );
            assert!(
                code.contains("FieldTable::with_derived(ROWS, DERIVED)"),
                "the table of the cold {name} is made with no derive (views: {views}):\n{code}"
            );
            for derive in derives {
                assert!(
                    code.contains(derive),
                    "the table of the cold {name} has no `{derive}` (views: {views}):\n{code}"
                );
            }
        }
        // The delete's `X` flag is a parent's to set (the end flag of a chain
        // of deletes): the adapter sets it over the header the value says, in a
        // bit no derive writes, as the printed write does.
        let delete = rust_with("codec_zenoh_msg_del", &named);
        for printed in [
            "struct CodecZenohMsgDelRows<'s, S: ?Sized>(&'s S, &'s CodecZenohMsgDelOverrides);",
            "let mut _n: u64 = u64::from(self.0.header());",
            "if let Some(_o) = self.1.header_x {",
            "_n = (_n & !0x40) | (u64::from(_o) << 6);",
        ] {
            assert!(
                delete.contains(printed),
                "the delete's adapter has no `{printed}` (views: {views}):\n{delete}"
            );
        }
        // The adapter is printed by the codec template from the arms the
        // generator lowers, as the table and the stores are: a presence for
        // each flag a gated field is announced by, the bytes of the counted
        // field, and the write of the chain by its printed statement.
        let query = rust_with("codec_zenoh_query", &named);
        for printed in [
            "struct CodecZenohQueryRows<'s, S: ?Sized>(&'s S);",
            "::sce_forge_runtime::codec::TableSource<E> for CodecZenohQueryRows<'_, S> {",
            "fn present(&self, row: usize) -> bool {",
            "fn byte_count(&self, row: usize) -> usize {",
            "fn write_bytes(&self, row: usize, sink: &mut dyn \
             ::sce_forge_runtime::codec::SceSink<Error = E>) -> Result<(), E> {",
            "let w = &mut ::sce_forge_runtime::codec::DynSink(sink);",
        ] {
            assert!(
                query.contains(printed),
                "the query's adapter has no `{printed}` (views: {views}):\n{query}"
            );
        }
        let wireexpr = rust_with("codec_zenoh_wireexpr", &named);
        // The template prints the rows, the gates and the stores of the
        // table from the context the generator hands it (docs/adr/0155).
        for printed in [
            "static CODEC_ZENOH_WIREEXPR_FIELDS: ::sce_forge_runtime::codec::FieldTable = {",
            "Row { read: Read::Zint { bits: 64 }, gate: Gate::Always },",
            "Row { read: Read::Zint { bits: 64 }, gate: \
             Gate::Set(Bits::range(Source::Input(0), 0, 1)) },",
            "Row { read: Read::Text { len: Bits::whole(Source::Row(1)), plus: 0, max: 65535 }, gate: \
             Gate::Set(Bits::range(Source::Input(0), 0, 1)) },",
            "::sce_forge_runtime::codec::TableOut<'f> for CodecZenohWireexprIn<S> {",
            "self.id = value;",
            "self.suffix_len = Some(value);",
            "self.suffix = None;",
            "Some(value) => value.store::<S, CodecZenohWireexprSuffixField>(),",
            "None => Err(CodecError::LengthOutOfRange),",
        ] {
            assert!(
                wireexpr.contains(printed),
                "the table of codec_zenoh_wireexpr has no `{printed}` (views: {views}):\n{wireexpr}"
            );
        }
        // A text past its type's bound and one its storage refuses leave the
        // field in the one state: absent, as it is gated, with the refusal
        // the store's answer and no early return past the reset.
        assert!(
            !wireexpr.contains(".ok_or(CodecError::LengthOutOfRange)?"),
            "a refusal of the bound of codec_zenoh_wireexpr's suffix returns before the field is \
             reset (views: {views}):\n{wireexpr}"
        );
        assert_eq!(
            rust_with("codec_zenoh_request", &named),
            rust_with("codec_zenoh_request", &printed),
            "codec_zenoh_request dispatches a variant and is printed otherwise than with its \
             cold codecs printed (views: {views})"
        );
    }
}

/// The generation of each cold codec of the set answers the table it prints or
/// why it prints none (docs/adr/0155 section 2), and a hot codec answers
/// nothing: with the put named hot, the delete, the query and the key
/// expression are tables, and the request, whose variant's tag is peeked from
/// its body's first byte, is not (docs/adr/0173 decision 1).
#[test]
fn every_cold_codec_says_its_table_or_why_it_has_none() {
    let sites = sites_of(&["codec_zenoh_request.scxml"], false);
    let hot = sites
        .hot_codecs(["codec_zenoh_msg_put"])
        .unwrap_or_else(|e| panic!("codec_zenoh_msg_put is a codec of the set: {e}"));
    let named = ForgeCompileOptions {
        inline_decode: InlineDecode::Codecs(hot.clone()),
        body_reads: sites.clone(),
        ..ForgeCompileOptions::default()
    };
    let mut said = std::collections::BTreeMap::new();
    for name in SET {
        let cold = output_with(name, &named).cold_codecs;
        if hot.is_hot(name) {
            assert!(cold.is_empty(), "the hot {name} says {cold:?}");
            continue;
        }
        let [one] = cold.as_slice() else {
            panic!("the cold {name} says other than one thing of its table: {cold:?}");
        };
        said.insert(name, one.clone());
        // With its cold codecs printed, the build says nothing of a table.
        let printed = ForgeCompileOptions {
            cold_codecs: ColdCodecs::Printed,
            ..named.clone()
        };
        assert!(
            output_with(name, &printed).cold_codecs.is_empty(),
            "the cold {name} says something of a table with its cold codecs printed"
        );
    }
    // The delete, the query and the key expression are written by the one
    // writer over their tables, the key expression handed the input its value
    // says (docs/adr/0173 decision 2).
    for (name, written) in [
        ("codec_zenoh_msg_del", true),
        ("codec_zenoh_query", true),
        ("codec_zenoh_wireexpr", true),
    ] {
        assert!(
            matches!(
                said.get(name),
                Some(ColdCodec::Table(table))
                    if table.codec == name && table.not_written.is_none() == written
            ),
            "{name} is no table, or is written otherwise: {said:?}"
        );
    }
    assert_eq!(
        said.get("codec_zenoh_request"),
        Some(&ColdCodec::Printed {
            codec: "codec_zenoh_request".to_string(),
            why: NotATable::Variant(VariantShape::TagNotEarlierRow),
        }),
        "{said:?}"
    );
    assert_eq!(
        said.len(),
        4,
        "the cold codecs of the set are other than the four: {said:?}"
    );
}

/// A document of a codec whose field `seq` is gated by a disjunction of two
/// flags (`a || b`), one of which gates another field: no gate group holds
/// it, so the codec is a table whose row of `seq` the disjunction opens. A
/// value can set a flag of the disjunction and hold `seq` absent, which its
/// encode refuses, so the codec declares that its encode may fail.
const DISJUNCTION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big"
       name="codec_cold_disjunction">
  <datamodel>
    <sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="wants_a" bit="0"/>
      <sce:flag name="wants_b" bit="1"/>
    </sce:flags>
    <sce:field id="extra" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="flags.wants_a"/>
    <sce:field id="seq" sce:type="uint16" sce:byte="2" sce:bit-size="16"
               sce:present-if="flags.wants_a || flags.wants_b"/>
  </datamodel>
</scxml>
"#;

/// A document of a codec whose list states no bound, sized by the number read
/// before it: the read of the list names that number only as the end of the
/// range it reads its entries over, and no bound check names it.
const UNBOUNDED_LIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_unbounded_list">
  <sce:import src="codec_cold_root.scxml" kind="codec" as="codec_cold_root"/>
  <datamodel>
    <sce:field id="count" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
    <sce:repeat id="items" type="codec_cold_root" sce:byte="1" count="count"/>
  </datamodel>
</scxml>
"#;

/// A hot root of the set the disjunction is generated in, which reads no
/// other codec, so the disjunction is cold.
const ROOT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_root">
  <datamodel>
    <sce:field id="value" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
  </datamodel>
</scxml>
"#;

/// What the codec `name`, whose document is `text`, generates for Rust in a
/// set of two whose one hot root is [`ROOT`], which reads no other codec, so
/// the codec is cold.
fn cold_output(name: &str, text: &str) -> sce_build::generator::GeneratedOutput {
    let dir = std::env::temp_dir().join(format!("sce_{name}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory for the set");
    let file = format!("{name}.scxml");
    let names = ["codec_cold_root.scxml", file.as_str()];
    for (file, body) in names.iter().zip([ROOT, text]) {
        std::fs::write(dir.join(file), body).expect("a document of the set");
    }
    let documents: Vec<String> = names
        .iter()
        .map(|file| dir.join(file).display().to_string())
        .collect();
    let sites = BodyReadSites::of_documents(&documents, &[], |_| false);
    let hot = sites
        .hot_codecs(["codec_cold_root"])
        .unwrap_or_else(|e| panic!("codec_cold_root is a codec of the set: {e}"));
    assert!(!hot.is_hot(name), "the root reads {name}");
    let named = ForgeCompileOptions {
        inline_decode: InlineDecode::Codecs(hot),
        body_reads: sites,
        ..ForgeCompileOptions::default()
    };
    let output = sce_build::compile_forge_with_imports(
        text,
        DocumentLabel::symmetric(name),
        Language::Rust,
        &dir,
        &named,
    );
    let _ = std::fs::remove_dir_all(&dir);
    output.unwrap_or_else(|e| panic!("{name} generates for Rust: {e}"))
}

/// Every file of `output`, joined.
fn joined(output: sce_build::generator::GeneratedOutput) -> String {
    output
        .files
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n")
}

/// A cold codec with a row a disjunction gates is read by its table, the row
/// opened where any clause of the gate is, and keeps its write printed for
/// that reason, said by name (docs/adr/0155 section 2): the flags of a
/// disjunction do not say alone whether its field is present, and the writer
/// opens a row by them.
#[test]
fn a_cold_codec_gated_by_a_disjunction_keeps_its_write_printed_and_says_why() {
    let output = cold_output("codec_cold_disjunction", DISJUNCTION);
    assert!(
        matches!(
            output.cold_codecs.as_slice(),
            [ColdCodec::Table(table)]
                if table.codec == "codec_cold_disjunction"
                    && table.not_written == Some(NotWrittenByTable::Disjunction)
        ),
        "the cold codec_cold_disjunction says other than a table whose write a \
         disjunction keeps printed: {:?}",
        output.cold_codecs
    );
    let code = joined(output);
    for printed in [
        "::sce_forge_runtime::codec::read_table(cursor, &CODEC_COLD_DISJUNCTION_FIELDS, \
         &[], _out);",
        "gate: Gate::Any(&[Gate::Set(Bits::range(Source::Row(0), 0, 1)), \
         Gate::Set(Bits::range(Source::Row(0), 1, 1))]) },",
    ] {
        assert!(
            code.contains(printed),
            "the table of codec_cold_disjunction has no `{printed}`:\n{code}"
        );
    }
    assert!(
        !code.contains("write_table(") && code.contains("FieldTable::new(ROWS)"),
        "codec_cold_disjunction is written by the walker over a row a disjunction gates:\n{code}"
    );
}

/// A list that states no bound is read by its table's body row handed the
/// number that sizes it, which its read binds by the name its statement reads
/// it by (docs/adr/0155 section 2): the statement names that number only as
/// the end of a range, and a row handed nothing leaves the name unbound.
#[test]
fn a_list_that_states_no_bound_is_handed_the_number_that_sizes_it() {
    let output = cold_output("codec_cold_unbounded_list", UNBOUNDED_LIST);
    assert!(
        matches!(
            output.cold_codecs.as_slice(),
            [ColdCodec::Table(table)] if table.codec == "codec_cold_unbounded_list"
        ),
        "the cold codec_cold_unbounded_list says other than a table: {:?}",
        output.cold_codecs
    );
    let code = joined(output);
    for printed in [
        "Row { read: Read::Body { inputs: &[Bits::whole(Source::Row(0))] }, gate: Gate::Always },",
        "let count: u64 = inputs.first().copied().unwrap_or(0);",
        "for _ in 0..count {",
    ] {
        assert!(
            code.contains(printed),
            "the table of codec_cold_unbounded_list has no `{printed}`:\n{code}"
        );
    }
}

/// A view of a type of its own is built once as a value from the locals its
/// fields are read into, with no default of it made first (docs/adr/0137),
/// and the walker stores into a value it is handed: a cold codec whose view is
/// its own type keeps that view printed and says why (docs/adr/0155 section
/// 2), its value alone answering the table's stores. A codec whose view is its
/// value says nothing of a view, and neither does a build with no views.
#[test]
fn a_cold_view_of_its_own_type_is_printed_and_says_why() {
    for views in [false, true] {
        let sites = sites_of(&["codec_zenoh_request.scxml"], views);
        let hot = sites
            .hot_codecs(["codec_zenoh_msg_put"])
            .unwrap_or_else(|e| panic!("codec_zenoh_msg_put is a codec of the set: {e}"));
        let named = ForgeCompileOptions {
            views,
            inline_decode: InlineDecode::Codecs(hot),
            body_reads: sites,
            ..ForgeCompileOptions::default()
        };
        for (name, struct_name, own_view) in [
            ("codec_zenoh_msg_del", "CodecZenohMsgDel", true),
            ("codec_zenoh_query", "CodecZenohQuery", true),
            ("codec_zenoh_wireexpr", "CodecZenohWireexpr", false),
        ] {
            let output = output_with(name, &named);
            let printed_view = (views && own_view).then_some(NotATable::OwnView);
            assert!(
                matches!(
                    output.cold_codecs.as_slice(),
                    [ColdCodec::Table(table)] if table.codec == name && table.view == printed_view
                ),
                "{name} says other than {printed_view:?} of its view (views: {views}): {:?}",
                output.cold_codecs
            );
            let code = output
                .files
                .into_iter()
                .map(|(_, code)| code)
                .collect::<Vec<_>>()
                .join("\n");
            assert_eq!(
                code.contains(&format!("pub struct {struct_name}View")),
                views && own_view,
                "{name} has a view of its own otherwise than expected (views: {views}):\n{code}"
            );
            let stores: Vec<&str> = code
                .lines()
                .filter(|line| line.contains("::sce_forge_runtime::codec::TableOut<'f> for "))
                .collect();
            assert!(
                matches!(stores.as_slice(), [one] if one.ends_with(&format!(" for {struct_name}In<S> {{"))),
                "the stores of {name} are other than its value's alone (views: {views}): {stores:?}"
            );
        }
    }
}

/// A cold codec of one ZInt, an arm of [`VARIANT`].
const ARM_NUMBER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_arm_number">
  <datamodel>
    <sce:field id="value" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
  </datamodel>
</scxml>
"#;

/// A cold codec of a byte and a ZInt, an arm of [`VARIANT`].
const ARM_PAIR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_arm_pair">
  <datamodel>
    <sce:field id="first" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="second" sce:type="uint16" sce:byte="1" sce:bit-size="vle"/>
  </datamodel>
</scxml>
"#;

/// A cold codec of a signed number, which no row states, and a ZInt, an arm
/// of [`VARIANT_SIGNED`].
const ARM_SIGNED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_arm_signed">
  <datamodel>
    <sce:field id="delta" sce:type="int16" sce:byte="0" sce:bit-size="16"/>
    <sce:field id="count" sce:type="uint64" sce:byte="2" sce:bit-size="vle"/>
  </datamodel>
</scxml>
"#;

/// A cold codec whose header's low nibble is the tag of a variant of two
/// arms and a default, each of which is a table of the set.
const VARIANT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_variant">
  <sce:import src="codec_cold_arm_number.scxml" kind="codec" as="codec_cold_arm_number"/>
  <sce:import src="codec_cold_arm_pair.scxml" kind="codec" as="codec_cold_arm_pair"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="4"/>
    </sce:flags>
    <sce:field id="id" sce:type="uint16" sce:byte="1" sce:bit-size="vle"/>
    <sce:variant tag="header.kind">
      <sce:arm value="0x02" type="codec_cold_arm_pair"/>
      <sce:arm value="0x01" type="codec_cold_arm_number" default="true"/>
      <sce:default type="codec_cold_arm_number"/>
    </sce:variant>
  </datamodel>
</scxml>
"#;

/// [`VARIANT`] with an arm whose body no table states.
const VARIANT_SIGNED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_variant_signed">
  <sce:import src="codec_cold_arm_number.scxml" kind="codec" as="codec_cold_arm_number"/>
  <sce:import src="codec_cold_arm_signed.scxml" kind="codec" as="codec_cold_arm_signed"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="4"/>
    </sce:flags>
    <sce:field id="id" sce:type="uint16" sce:byte="1" sce:bit-size="vle"/>
    <sce:variant tag="header.kind">
      <sce:arm value="0x01" type="codec_cold_arm_number" default="true"/>
      <sce:arm value="0x02" type="codec_cold_arm_signed"/>
      <sce:default type="codec_cold_arm_number"/>
    </sce:variant>
  </datamodel>
</scxml>
"#;

/// The documents of the set of cold variants, by name, beside [`ROOT`].
const VARIANT_SET: [(&str, &str); 6] = [
    ("codec_cold_root", ROOT),
    ("codec_cold_arm_number", ARM_NUMBER),
    ("codec_cold_arm_pair", ARM_PAIR),
    ("codec_cold_arm_signed", ARM_SIGNED),
    ("codec_cold_variant", VARIANT),
    ("codec_cold_variant_signed", VARIANT_SIGNED),
];

/// What each codec of [`VARIANT_SET`] generates for Rust with its root named
/// hot, by name, the set's tables read where `stated`: what it says of its
/// table and its code.
fn variant_set(stated: bool) -> std::collections::BTreeMap<String, (Vec<ColdCodec>, String)> {
    let dir =
        std::env::temp_dir().join(format!("sce_cold_variants_{}_{stated}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory for the set");
    for (name, text) in VARIANT_SET {
        std::fs::write(dir.join(format!("{name}.scxml")), text).expect("a document of the set");
    }
    let documents: Vec<String> = VARIANT_SET
        .iter()
        .map(|(name, _)| dir.join(format!("{name}.scxml")).display().to_string())
        .collect();
    let sites = BodyReadSites::of_documents(&documents, &[], |_| false);
    let hot = sites
        .hot_codecs(["codec_cold_root"])
        .unwrap_or_else(|e| panic!("codec_cold_root is a codec of the set: {e}"));
    let mut named = ForgeCompileOptions {
        inline_decode: InlineDecode::Codecs(hot),
        body_reads: sites,
        ..ForgeCompileOptions::default()
    };
    if stated {
        named.shared_tables = SharedTables::of_documents(&documents, &named);
    }
    let outputs = VARIANT_SET
        .iter()
        .map(|(name, text)| {
            let output = sce_build::compile_forge_with_imports(
                text,
                DocumentLabel::symmetric(name),
                Language::Rust,
                &dir,
                &named,
            )
            .map(|output| (output.cold_codecs.clone(), joined(output)));
            (name.to_string(), output)
        })
        .collect::<Vec<_>>();
    let _ = std::fs::remove_dir_all(&dir);
    outputs
        .into_iter()
        .map(|(name, output)| {
            let output = output.unwrap_or_else(|e| panic!("{name} generates for Rust: {e}"));
            (name, output)
        })
        .collect()
}

/// The cold codecs of a set with variants say which variants are tables and
/// why the others are not (docs/adr/0173 decision 1): a variant whose arms'
/// bodies are tables of the set is a table whose variant is a row, naming the
/// tables of its arms, which the set lends it, and written by the entry of the
/// arm the value holds; a variant one of whose arms holds a body no table
/// states is printed, naming the arm and the body's own reason; and with the
/// set's tables unread, no arm's table is stated.
#[test]
fn a_cold_variant_whose_arms_are_tables_is_a_table_and_says_why_another_is_not() {
    let set = variant_set(true);
    assert!(
        set["codec_cold_root"].0.is_empty(),
        "the hot root says {:?}",
        set["codec_cold_root"].0
    );
    assert!(
        matches!(
            set["codec_cold_variant"].0.as_slice(),
            [ColdCodec::Table(table)]
                if table.not_written.is_none()
                    && table.arms
                        == ["codec_cold_arm_number", "codec_cold_arm_pair", "codec_cold_arm_number"]
        ),
        "codec_cold_variant is no table written by its arms' entries: {:?}",
        set["codec_cold_variant"].0
    );
    let signed = NotATable::Field {
        field: "delta".to_string(),
        form: UnstatedField::NotUnsigned,
    };
    assert_eq!(
        set["codec_cold_arm_signed"].0.as_slice(),
        [ColdCodec::Printed {
            codec: "codec_cold_arm_signed".to_string(),
            why: signed.clone(),
        }]
    );
    assert_eq!(
        set["codec_cold_variant_signed"].0.as_slice(),
        [ColdCodec::Printed {
            codec: "codec_cold_variant_signed".to_string(),
            why: NotATable::Arm {
                arm: "codec_cold_arm_signed".to_string(),
                reason: ArmBody::Printed(Box::new(signed)),
            },
        }]
    );
    assert!(
        matches!(
            set["codec_cold_arm_number"].0.as_slice(),
            [ColdCodec::Table(table)]
                if table.adapter
                    == Some(RowsAdapter {
                        module: "codec_cold_arm_number".to_string(),
                        name: "CodecColdArmNumberRows".to_string(),
                        overrides: None,
                    })
        ),
        "an arm's codec written by its table names no adapter: {:?}",
        set["codec_cold_arm_number"].0
    );
    // The variant's row, its arms ascending, and the entry of each arm.
    let variant = set["codec_cold_variant"].1.as_str();
    for printed in [
        "::sce_forge_runtime::codec::read_table(cursor, &CODEC_COLD_VARIANT_FIELDS, &[], _out);",
        "static CODEC_COLD_VARIANT_VARIANT: ::sce_forge_runtime::codec::VariantTable = \
         ::sce_forge_runtime::codec::VariantTable::new(&[::sce_forge_runtime::codec::VariantArm { \
         tag: 1, table: &super::codec_cold_arm_number::CODEC_COLD_ARM_NUMBER_FIELDS, inputs: &[] }, \
         ::sce_forge_runtime::codec::VariantArm { tag: 2, table: \
         &super::codec_cold_arm_pair::CODEC_COLD_ARM_PAIR_FIELDS, inputs: &[] }], \
         ::sce_forge_runtime::codec::VariantDefault::Table { table: \
         &super::codec_cold_arm_number::CODEC_COLD_ARM_NUMBER_FIELDS, inputs: &[] });",
        "Row { read: Read::Variant { tag: Bits::range(Source::Row(0), 0, 4), table: \
         &CODEC_COLD_VARIANT_VARIANT }, gate: Gate::Always },",
        "Derive { into: Bits::range(Source::Row(0), 0, 4), from: Derived::Tag(2) },",
        "fn arm(&mut self, row: usize, arm: usize, tag: u64)",
        "::sce_forge_runtime::codec::write_table_arm(w, &CODEC_COLD_VARIANT_FIELDS, &[], \
         &CodecColdVariantRows(src), ::sce_forge_runtime::codec::ArmAt { index: 1, tag: 2 }, \
         &super::codec_cold_arm_pair::CodecColdArmPairRows(body))",
    ] {
        assert!(
            variant.contains(printed),
            "codec_cold_variant has no `{printed}`:\n{variant}"
        );
    }
    assert!(
        !variant.contains("fn write_envelope"),
        "codec_cold_variant prints its envelope's write:\n{variant}"
    );
    // The tables and the adapters the arms name are seen by the set's modules.
    let number = set["codec_cold_arm_number"].1.as_str();
    for printed in [
        "pub(super) static CODEC_COLD_ARM_NUMBER_FIELDS: ::sce_forge_runtime::codec::FieldTable",
        "pub(super) struct CodecColdArmNumberRows<'s, S: ?Sized>(pub(super) &'s S);",
    ] {
        assert!(
            number.contains(printed),
            "codec_cold_arm_number has no `{printed}`:\n{number}"
        );
    }
    // With the set's tables unread, the first arm's table is not stated.
    let unread = variant_set(false);
    assert_eq!(
        unread["codec_cold_variant"].0.as_slice(),
        [ColdCodec::Printed {
            codec: "codec_cold_variant".to_string(),
            why: NotATable::Arm {
                arm: "codec_cold_arm_pair".to_string(),
                reason: ArmBody::Unstated,
            },
        }]
    );
    assert!(
        !unread["codec_cold_variant"].1.contains("read_table("),
        "codec_cold_variant is read by a table its arms' tables are not stated for"
    );
}

/// The bodies of the transport's init and open, the interest's body and the
/// bodies of the declarations, read once per session or declaration, are
/// tables read and written by the walker (docs/adr/0173 decision 2): the
/// inputs their values say are handed the writer as each value says them, the
/// init's `zid` is counted by its nibble plus one, the fields its input `S`
/// decides are held as one group a member at a time, and the interest's flag
/// `N` is the input its key expression says. None of them can refuse a value,
/// so each encode returns the sink's error alone.
#[test]
fn the_session_and_declaration_bodies_are_tables_read_and_written_by_the_walker() {
    const BODIES: [&str; 8] = [
        "codec_zenoh_init_body",
        "codec_zenoh_open_body",
        "codec_zenoh_interest_body",
        "codec_zenoh_decl_kexpr",
        "codec_zenoh_decl_subscriber",
        "codec_zenoh_decl_token",
        "codec_zenoh_decl_queryable",
        "codec_zenoh_undecl_subscriber",
    ];
    let documents: Vec<String> = BODIES
        .iter()
        .chain(["codec_zenoh_undecl_kexpr"].iter())
        .map(|name| format!("{name}.scxml"))
        .collect();
    let documents: Vec<&str> = documents.iter().map(String::as_str).collect();
    let sites = sites_of(&documents, false);
    let hot = sites
        .hot_codecs(["codec_zenoh_undecl_kexpr"])
        .unwrap_or_else(|e| panic!("codec_zenoh_undecl_kexpr is a codec of the set: {e}"));
    let named = ForgeCompileOptions {
        inline_decode: InlineDecode::Codecs(hot),
        body_reads: sites,
        ..ForgeCompileOptions::default()
    };
    let mut codes = std::collections::BTreeMap::new();
    for name in BODIES {
        let output = output_with(name, &named);
        let said = output.cold_codecs.clone();
        let code = joined(output);
        assert!(
            code.contains("-> Result<(), K::Error> {")
                && !code.contains("Result<(), CodecError> where CodecError: From<K::Error>"),
            "the encode of {name} can refuse a value:\n{code}"
        );
        assert!(
            matches!(
                said.as_slice(),
                [ColdCodec::Table(table)] if table.codec == name && table.not_written.is_none()
            ),
            "{name} is no table the walker writes: {said:?}"
        );
        assert!(
            code.matches("read_table(").count() == 1 && code.matches("write_table(").count() == 1,
            "{name} is not read and written by one call of the walker each:\n{code}"
        );
        codes.insert(name, code);
    }
    for (name, printed) in [
        // The count of `zid` is its nibble plus one, and the write derives
        // the nibble from it.
        (
            "codec_zenoh_init_body",
            "Row { read: Read::Bytes { len: Bits::range(Source::Row(1), 4, 4), plus: 1, \
             max: u64::MAX }, gate: Gate::Always },",
        ),
        (
            "codec_zenoh_init_body",
            "Derive { into: Bits::range(Source::Row(1), 4, 4), from: Derived::Count(2) },",
        ),
        // The inputs the value says are handed the writer.
        (
            "codec_zenoh_init_body",
            "::sce_forge_runtime::codec::write_table(w, &CODEC_ZENOH_INIT_BODY_FIELDS, \
             &[u64::from(Self::input_s(src)), u64::from(Self::input_a(src))], \
             &CodecZenohInitBodyRows(src))",
        ),
        // The fields `S` decides are stored in their group a member at a
        // time, and the group is absent where `S` is clear.
        ("codec_zenoh_init_body", "match &mut self.s {"),
        ("codec_zenoh_init_body", "self.s = None;"),
        (
            "codec_zenoh_init_body",
            "self.0.s().map_or(0, |_g| u64::from(_g.batch_size))",
        ),
        // The interest's `N` is the input its key expression says, where it
        // holds one.
        (
            "codec_zenoh_interest_body",
            "fn said(&self, row: usize) -> Option<u64> {",
        ),
        ("codec_zenoh_interest_body", "from: Derived::Said("),
        ("codec_zenoh_decl_kexpr", "&[u64::from(Self::input_n(src))]"),
    ] {
        assert!(
            codes[name].contains(printed),
            "{name} has no `{printed}`:\n{}",
            codes[name]
        );
    }
}
