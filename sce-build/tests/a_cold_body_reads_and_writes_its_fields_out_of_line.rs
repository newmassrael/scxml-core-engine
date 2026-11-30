// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A body a build reads once per event, outside the hot closure of the roots it
//! names, that is printed reads each byte, ZInt and byte string through one
//! function of the runtime out of line, and writes each through one
//! (`sce_forge_runtime::cold`, docs/adr/0173 decision 3): a cold codec that is no
//! table, a cold table's write kept printed, and the same codecs printed with
//! no table. The hot closure keeps the field forms ADR 0140 holds in place, and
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
    BodyReadSites::of_documents(&[document], &[], |_| views)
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
/// them, and so do the cold request, which dispatches a variant and is no
/// table, and the printed write of the key expression's table, with views and
/// without.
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
        // The key expression is read by its table and its write, which can
        // refuse a value, stays printed: that write is out of line, its text
        // by one write of its UTF-8 bytes.
        let wireexpr = rust_with("codec_zenoh_wireexpr", &tables);
        for cold in [
            "::sce_forge_runtime::cold::put_vle(w, src.id(), 64)?;",
            "::sce_forge_runtime::cold::put_slice(w, _v.into_inner().as_bytes())?;",
        ] {
            assert!(
                wireexpr.contains(cold),
                "the printed write of codec_zenoh_wireexpr has no `{cold}` \
                 (views: {views}):\n{wireexpr}"
            );
        }
        // Printed with no table, the key expression takes its text out of line
        // and the query writes its parameters, a run of slices, one slice at a
        // time by the cold write.
        let wireexpr = rust_with("codec_zenoh_wireexpr", &printed);
        assert!(
            wireexpr.contains("let raw = ::sce_forge_runtime::cold::take_slice(cursor, _n);")
                && !wireexpr.contains("cursor.take_slice("),
            "the printed codec_zenoh_wireexpr takes its text in place (views: {views}):\n{wireexpr}"
        );
        let query = rust_with("codec_zenoh_query", &printed);
        for cold in [
            "Some(::sce_forge_runtime::cold::take_slice(cursor, _n))",
            "for _s in ::sce_forge_runtime::codec::ByteRun::slices(_v.inner()) {",
            "::sce_forge_runtime::cold::put_slice(w, _s)?;",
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
