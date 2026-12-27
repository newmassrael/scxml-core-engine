// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A body a build reads once per event, outside the hot closure of the roots it
//! names, that is printed reads each byte, ZInt and byte string through one
//! function of the runtime out of line, and writes each through one
//! (`sce_forge_runtime::cold`, docs/adr/0173 decision 3): a cold codec that is no
//! table, a cold table read and written by the runtime's one walker, and the
//! same codecs printed with no table. The hot closure keeps the field forms ADR 0140 holds in place, and
//! a build that names no hot root, or asks every read inlined, calls none of
//! the cold forms, so no golden moves.

use std::path::PathBuf;

use sce_build::forge::body_reads::{BodyReadSites, ColdCodecs, InlineDecode};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

fn resource_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .join("tests/forge/resources")
}

/// What the request's set reads of each codec's body, every codec generated
/// with its view or none.
fn request_sites(views: bool) -> BodyReadSites {
    let document = resource_dir()
        .join("codec_zenoh_request.scxml")
        .display()
        .to_string();
    sce_build::forge::body_reads::of_documents(&[document], &[], |_| views)
}

/// The Rust the codec `name` generates under `options`, every file joined.
fn rust_with(name: &str, options: &ForgeCompileOptions) -> String {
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
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n")
}

/// The path every field form out of line is called by.
const COLD: &str = "::sce_forge_runtime::cold::";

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

/// With the put named hot, no codec of its closure calls a cold form, and the
/// put keeps its fields in place; every cold codec printed with no table calls
/// them, and so does the cold request, which dispatches a variant and is no
/// table, with views and without. The key expression, which its caller hands
/// an input, is no table (docs/adr/0180, D1): a build that asks for tables
/// prints it cold as the build that keeps it printed does.
#[test]
fn a_cold_printed_body_calls_the_cold_forms_and_no_hot_body_does() {
    for views in [false, true] {
        let sites = request_sites(views);
        let hot = sites
            .hot_codecs(["codec_zenoh_msg_put"])
            .unwrap_or_else(|e| panic!("codec_zenoh_msg_put is a codec of the set: {e}"));
        let tables = ForgeCompileOptions {
            views,
            inline_decode: InlineDecode::Codecs(hot.clone()),
            body_reads: sites,
            ..ForgeCompileOptions::default()
        };
        let printed = ForgeCompileOptions {
            cold_codecs: ColdCodecs::Printed,
            ..tables.clone()
        };
        for name in SET {
            let code = rust_with(name, &tables);
            if hot.is_hot(name) {
                assert!(
                    !code.contains(COLD),
                    "the hot {name} calls a cold form (views: {views}):\n{code}"
                );
            }
            let code = rust_with(name, &printed);
            assert_eq!(
                code.contains(COLD),
                !hot.is_hot(name),
                "{name} calls a cold form otherwise than it is outside the hot closure, \
                 printed with no table (views: {views}):\n{code}"
            );
        }
        // The hot put keeps the forms held in place.
        let put = rust_with("codec_zenoh_msg_put", &tables);
        for held in [
            "let raw = cursor.take_array::<1>();",
            "cursor.read_vle_u64_inline()",
            "w.write_u8(_c_header)?;",
            "src.payload().write_to(w)?;",
        ] {
            assert!(
                put.contains(held),
                "the hot codec_zenoh_msg_put has no `{held}` (views: {views}):\n{put}"
            );
        }
        // The request, which dispatches a variant, is printed cold: its header
        // byte and its ZInt are read and written out of line, and no field form
        // is held in place.
        let request = rust_with("codec_zenoh_request", &tables);
        for cold in [
            "let raw = [::sce_forge_runtime::cold::read_u8(cursor)];",
            "let rid = ::sce_forge_runtime::cold::read_vle_u64(cursor);",
            "::sce_forge_runtime::cold::put_u8(w, _c_header)?;",
            "::sce_forge_runtime::cold::put_vle(w, _s_rid, 64)?;",
        ] {
            assert!(
                request.contains(cold),
                "the cold codec_zenoh_request has no `{cold}` (views: {views}):\n{request}"
            );
        }
        for held in [
            "cursor.take_array::<1>()",
            "cursor.read_vle_u64",
            "w.write_u8(",
            "w.write_vle_u64(",
        ] {
            assert!(
                !request.contains(held),
                "the cold codec_zenoh_request holds `{held}` in place (views: {views}):\n{request}"
            );
        }
        // The key expression is handed an input by its caller, which no table
        // reads, so it is no table: whatever the build asks of tables it says
        // why, is read and written by its printed body and takes its text out
        // of line.
        for (options, build) in [(&tables, "tables"), (&printed, "printed")] {
            let wireexpr = rust_with("codec_zenoh_wireexpr", options);
            assert!(
                wireexpr.contains(
                    "// its caller hands it flag inputs, which no table reads, so every build \
                     reads and writes it by its printed body."
                ),
                "codec_zenoh_wireexpr does not say why it is no table ({build}, views: \
                 {views}):\n{wireexpr}"
            );
            for table in [
                "::sce_forge_runtime::table::read",
                "::sce_forge_runtime::table::write(",
            ] {
                assert!(
                    !wireexpr.contains(table),
                    "codec_zenoh_wireexpr, no table, calls `{table}` ({build}, views: \
                     {views}):\n{wireexpr}"
                );
            }
            assert!(
                wireexpr.contains("let raw = ::sce_forge_runtime::cold::take_slice(cursor, _n);")
                    && !wireexpr.contains("cursor.take_slice("),
                "codec_zenoh_wireexpr takes its text in place ({build}, views: {views}):\n{wireexpr}"
            );
        }
        // Printed with no table, the query writes its parameters, a run of
        // slices, by the cold write of a run (docs/adr/0204).
        let query = rust_with("codec_zenoh_query", &printed);
        for cold in [
            "Some(::sce_forge_runtime::cold::take_slice(cursor, _n))",
            "::sce_forge_runtime::cold::put_run(w, _v.inner())?;",
            "::sce_forge_runtime::cold::put_vle(w, _d_parameters_len, 64)?;",
            "::sce_forge_runtime::cold::put_u8(w, _v)?;",
        ] {
            assert!(
                query.contains(cold),
                "the printed codec_zenoh_query has no `{cold}` (views: {views}):\n{query}"
            );
        }
        assert!(
            !query.contains("_v.write_to(w)?;"),
            "the printed codec_zenoh_query writes its parameters by the run's own write \
             (views: {views}):\n{query}"
        );
    }
}

/// A cold codec whose row a disjunction gates (`a || b`): a flags byte, a byte
/// the first flag gates, a ZInt either flag opens, and a text a byte counts.
const DISJUNCTION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big"
       name="codec_cold_out_of_line">
  <datamodel>
    <sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="wants_a" bit="0"/>
      <sce:flag name="wants_b" bit="1"/>
    </sce:flags>
    <sce:field id="extra" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="flags.wants_a"/>
    <sce:field id="seq" sce:type="uint64" sce:byte="2" sce:bit-size="vle"
               sce:present-if="flags.wants_a || flags.wants_b"/>
    <sce:field id="name_len" sce:type="uint8" sce:byte="3" sce:bit-size="8"/>
    <sce:field id="name" sce:type="string" sce:byte="4" sce:bit-size="length-ref"
               sce:length-field="name_len" sce:max-size="32"/>
  </datamodel>
</scxml>
"#;

/// A hot root of the set the disjunction is generated in, which reads no
/// other codec, so the disjunction is cold.
const ROOT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_out_of_line_root">
  <datamodel>
    <sce:field id="value" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
  </datamodel>
</scxml>
"#;

/// A cold codec is read and written by one form, the table of its value's
/// layout or its printed body, never a table's read beside a printed write
/// (docs/adr/0180, D1). Read by its table, every form of its value, its parts
/// among them, is written by the table and no printed writer is printed
/// (docs/adr/0180, D5); printed, its one write of its forms writes each byte,
/// ZInt and text through the cold forms, with views and without.
#[test]
fn a_cold_codec_is_read_and_written_by_one_form() {
    for views in [false, true] {
        let dir = std::env::temp_dir().join(format!(
            "sce_cold_out_of_line_{}_{views}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("a directory for the set");
        let names = ["codec_cold_out_of_line_root", "codec_cold_out_of_line"];
        for (name, text) in names.iter().zip([ROOT, DISJUNCTION]) {
            std::fs::write(dir.join(format!("{name}.scxml")), text).expect("a document of the set");
        }
        let documents: Vec<String> = names
            .iter()
            .map(|name| dir.join(format!("{name}.scxml")).display().to_string())
            .collect();
        let sites = sce_build::forge::body_reads::of_documents(&documents, &[], |_| views);
        let hot = sites
            .hot_codecs(["codec_cold_out_of_line_root"])
            .unwrap_or_else(|e| panic!("codec_cold_out_of_line_root is a codec of the set: {e}"));
        let tables = ForgeCompileOptions {
            views,
            inline_decode: InlineDecode::Codecs(hot),
            body_reads: sites,
            ..ForgeCompileOptions::default()
        };
        let output = sce_build::compile_forge_with_imports(
            DISJUNCTION,
            DocumentLabel::symmetric("codec_cold_out_of_line"),
            Language::Rust,
            &dir,
            &tables,
        );
        let _ = std::fs::remove_dir_all(&dir);
        let code = output
            .unwrap_or_else(|e| panic!("codec_cold_out_of_line generates for Rust: {e}"))
            .files
            .into_iter()
            .map(|(_, code)| code)
            .collect::<Vec<_>>()
            .join("\n");
        let printed = code.contains("is not a table of its value's layout");
        assert_eq!(
            code.contains("::sce_forge_runtime::table::read_in_place(cursor, "),
            !printed,
            "codec_cold_out_of_line is read by its table and says it is not one, or is \
             read by neither form (views: {views}):\n{code}"
        );
        // A flag the value presents is one a parent may set, so the table's
        // write is handed the flags set (`write_setting`), none by its own encode.
        assert_eq!(
            code.contains("::sce_forge_runtime::table::write(")
                || code.contains("::sce_forge_runtime::table::write_setting("),
            !printed,
            "codec_cold_out_of_line is read by one form and written by the other \
             (views: {views}):\n{code}"
        );
        assert_eq!(
            code.contains("pub fn write_printed<"),
            printed,
            "codec_cold_out_of_line has a printed writer otherwise than it is printed \
             (views: {views}):\n{code}"
        );
        for cold in [
            "::sce_forge_runtime::cold::put_u8(w, ",
            "::sce_forge_runtime::cold::put_vle(w, ",
            // The text, as the run of the texts it is gathered from
            // (docs/adr/0180, amendment of 2026-12-17).
            "::sce_forge_runtime::cold::put_run(w, ",
        ] {
            assert_eq!(
                code.contains(cold),
                printed,
                "the write of codec_cold_out_of_line calls `{cold}` otherwise than it is \
                 printed (views: {views}):\n{code}"
            );
        }
        for held in ["w.write_u8(", "w.write_vle_u64("] {
            assert!(
                !code.contains(held),
                "the printed write of codec_cold_out_of_line holds `{held}` in place \
                 (views: {views}):\n{code}"
            );
        }
    }
}

/// A build that names no hot root has said no read is cold, and one that asks
/// every read inlined names none either: neither calls a cold form, so the
/// goldens, generated with no codec named, do not move.
#[test]
fn a_set_with_no_hot_root_calls_no_cold_form() {
    for views in [false, true] {
        let sites = request_sites(views);
        let none = ForgeCompileOptions {
            views,
            body_reads: sites.clone(),
            ..ForgeCompileOptions::default()
        };
        let every = ForgeCompileOptions {
            inline_decode: InlineDecode::Every,
            ..none.clone()
        };
        for name in SET {
            for (options, build) in [(&none, "no codec named"), (&every, "every read inlined")] {
                let code = rust_with(name, options);
                assert!(
                    !code.contains(COLD),
                    "{name} calls a cold form with {build} (views: {views}):\n{code}"
                );
            }
        }
    }
}
