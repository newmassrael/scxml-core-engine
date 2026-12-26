// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The function a parent reads a codec's body through is out of line where the
//! generated set reads the body from two sites or more, and carries no attribute
//! where the set reads it from one, which leaves it to the compiler
//! (docs/adr/0137). The sites are counted once, from the set's import graph
//! (`BodyReadSites::count`), and the eager read and the view's are two functions,
//! each read from its own sites; `inline_decode` asks every body read inlined
//! (docs/adr/0136), or names the codecs on a build's hot path, each checked to be
//! a codec of the set by its stem or an import alias (docs/adr/0139).
//!
//! Hotness is a property of a site (docs/adr/0140): the body of a codec named
//! is hot, and so is every read a hot body makes, transitively. Every body is
//! printed in its entry points, which the cold sites call, which keep the rule
//! of those sites alone and which read what the body holds by their entry
//! points; a hot body is printed a second time from the same text, in forms
//! held in place (`read_into_inline`, `read_inline`, `read_with_inline`,
//! `read_into_with_inline`), which every hot site calls and which read what it
//! holds, its ZInts among them, held in place. No entry point calls a form held
//! in place, a frame's decodes among them, and the walk of a list reads by the
//! entry point whatever body holds the list.
//!
//! A decode is a thin call: a view's decode answers the view its read builds,
//! with no default of it made first, and an eager codec built as a value does
//! the same; the verdict and the move of the cursor are one function of the
//! runtime for every codec, which the runtime's tests hold.

use std::path::{Path, PathBuf};

use sce_build::forge::body_reads::{
    BodyReadSites, BodyReads, BuildCodecList, ColdCodecs, InlineDecode,
};
use sce_build::forge::error::{ForgeError, GenerateError};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

fn resource_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .join("tests/forge/resources")
}

/// What the set of `documents`, each in the resources, and every codec they
/// import reads of each codec's body, every codec generated with its view or
/// none.
fn sites_of(documents: &[&str], views: bool) -> BodyReadSites {
    let documents: Vec<String> = documents
        .iter()
        .map(|document| resource_dir().join(document).display().to_string())
        .collect();
    sce_build::forge::body_reads::of_documents(&documents, &[], |_| views)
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

/// The path every field form out of line is called by, which a body outside the
/// hot closure reads and writes its fields through (docs/adr/0173 decision 3).
const COLD: &str = "::sce_forge_runtime::cold::";

/// `code` with each field form out of line put back as the form an entry point
/// holds with no codec named (docs/adr/0140): the take of one byte, the ZInt
/// reads, the take of a byte string, and the writes of a byte, a ZInt and a
/// run, a byte string's or a text's (docs/adr/0180, amendment of 2026-12-17).
/// A form it does not know is left as it is, and refused.
fn in_place(code: &str) -> String {
    const RUN: &str = "::sce_forge_runtime::cold::put_run(w, ";
    let mut out: Vec<String> = Vec::new();
    for line in code.lines() {
        let trimmed = line.trim_start();
        let indent = &line[..line.len() - trimmed.len()];
        // A byte string or a text written by the cold write of a run is
        // written by its run's own write (docs/adr/0204).
        if let Some(run) = trimmed
            .strip_prefix(RUN)
            .and_then(|rest| rest.strip_suffix(".inner())?;"))
        {
            out.push(format!("{indent}{run}.write_to(w)?;"));
            continue;
        }
        out.push(vle_write_in_place(line));
    }
    let mut text = out.join("\n");
    for (cold, held) in [
        (
            "[::sce_forge_runtime::cold::read_u8(cursor)]",
            "cursor.take_array::<1>()",
        ),
        (
            "::sce_forge_runtime::cold::read_vle_u16(cursor)",
            "cursor.read_vle_u16()",
        ),
        (
            "::sce_forge_runtime::cold::read_vle_u32(cursor)",
            "cursor.read_vle_u32()",
        ),
        (
            "::sce_forge_runtime::cold::read_vle_u64(cursor)",
            "cursor.read_vle_u64()",
        ),
        (
            "::sce_forge_runtime::cold::take_slice(cursor, ",
            "cursor.take_slice(",
        ),
        ("::sce_forge_runtime::cold::put_u8(w, ", "w.write_u8("),
    ] {
        text = text.replace(cold, held);
    }
    assert!(
        !text.contains(COLD),
        "a field form out of line is none this test knows:\n{text}"
    );
    text
}

/// `line` with the cold write of a ZInt it holds put back as the sink's write of
/// the field's width: `cold::put_vle(w, VALUE, BITS)?;`, a narrower value
/// widened by `u64::from`, is `w.write_vle_uBITS(VALUE)?;`.
fn vle_write_in_place(line: &str) -> String {
    const PUT: &str = "::sce_forge_runtime::cold::put_vle(w, ";
    let Some(at) = line.find(PUT) else {
        return line.to_string();
    };
    let rest = &line[at + PUT.len()..];
    let end = rest
        .find(")?;")
        .unwrap_or_else(|| panic!("a cold ZInt write ends otherwise than `)?;`: {line}"));
    let (value, bits) = rest[..end]
        .rsplit_once(", ")
        .unwrap_or_else(|| panic!("a cold ZInt write names no width: {line}"));
    let value = value
        .strip_prefix("u64::from(")
        .and_then(|widened| widened.strip_suffix(')'))
        .unwrap_or(value);
    format!(
        "{}w.write_vle_u{bits}({value}){}",
        &line[..at],
        &rest[end + 1..]
    )
}

/// Each method `name` the code declares: the line before its signature,
/// trimmed, and its body.
fn methods<'c>(code: &'c str, name: &str) -> Vec<(&'c str, &'c str)> {
    let head = format!("    pub fn {name}");
    code.match_indices(&head)
        .filter(|(at, _)| {
            let after = &code[at + head.len()..];
            after.starts_with('(') || after.starts_with('<')
        })
        .map(|(at, _)| {
            let before = code[..at].lines().last().unwrap_or_default().trim();
            let body = &code[at..];
            let end = body.find("\n    }\n").unwrap_or(body.len());
            (before, &body[..end])
        })
        .collect()
}

/// Each `read`, `read_into`, `read_with` and `read_into_with` the code
/// declares.
fn reads(code: &str) -> Vec<(&str, &str)> {
    ["read", "read_into", "read_with", "read_into_with"]
        .into_iter()
        .flat_map(|name| methods(code, name))
        .collect()
}

/// Whether `body` reads the frame and is no call of another of the codec's
/// reads: the eager read that fills its destination, the eager read of a codec
/// built as a value, and the view's hooked read, whether an entry point or a
/// form held in place.
fn reads_the_body(body: &str) -> bool {
    ![
        "*_out = Self::read(",
        "Self::read_into(cursor, &mut _out",
        "Self::read_into(cursor, _out",
        "Self::read_with(cursor",
        "Self::read_into_with(cursor",
        "        Self::read(cursor",
        "Self::read_into_inline(cursor",
        "Self::read_inline(cursor",
        "Self::read_with_inline(cursor",
        "Self::read_into_with_inline(cursor",
    ]
    .iter()
    .any(|forward| body.contains(forward))
}

/// Whether `body` is a view's read: the one that reads with a hook, or, where
/// no read of a printed view reaches a chain, its read with `()`, which its
/// read with a hook forwards to (docs/adr/0195), as a value or into the place
/// its caller names (docs/adr/0227).
fn is_view_read(body: &str) -> bool {
    body.contains("_hook: &mut H) -> Self {")
        || body.contains("_hook: &mut H) {")
        || body.contains("let _hook = &mut ();")
}

/// Whether `body` is a view's read into the place its caller names
/// (docs/adr/0227): a view's read whose signature takes `_out`.
fn is_view_read_into(body: &str) -> bool {
    is_view_read(body)
        && body
            .lines()
            .next()
            .is_some_and(|signature| signature.contains("_out: &mut Self"))
}

/// The line before the eager body read of `code`, and its body.
fn eager_body_read<'c>(name: &str, code: &'c str) -> (&'c str, &'c str) {
    reads(code)
        .into_iter()
        .find(|(_, body)| reads_the_body(body) && !is_view_read(body))
        .unwrap_or_else(|| panic!("{name} has an eager body read:\n{code}"))
}

/// The line before the view's one body read of `code`, and its body: its
/// read into the place its caller names where the view holds a body it reads
/// where it stands, and its value read where it holds none (docs/adr/0227,
/// amendment of 2026-12-13). A view is read by one body, so a second is
/// refused.
fn view_body_read<'c>(name: &str, code: &'c str) -> (&'c str, &'c str) {
    let found: Vec<(&str, &str)> = reads(code)
        .into_iter()
        .filter(|(_, body)| reads_the_body(body) && is_view_read(body))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "{name}'s view is read by other than one body:\n{code}"
    );
    found[0]
}

/// Each form held in place the code declares (docs/adr/0140).
fn held_reads(code: &str) -> Vec<(&str, &str)> {
    [
        "read_inline",
        "read_into_inline",
        "read_with_inline",
        "read_into_with_inline",
    ]
    .into_iter()
    .flat_map(|name| methods(code, name))
    .collect()
}

/// The line before the eager body read held in place of the hot codec `name`
/// whose code is `code`, and its body.
fn held_eager_body_read<'c>(name: &str, code: &'c str) -> (&'c str, &'c str) {
    held_reads(code)
        .into_iter()
        .find(|(_, body)| reads_the_body(body) && !is_view_read(body))
        .unwrap_or_else(|| panic!("{name} has an eager body read held in place:\n{code}"))
}

/// The line before the view's one body read held in place of the hot codec
/// `name`, and its body: as at its entry points ([`view_body_read`]), its read
/// into the place its caller names where the view holds a body, and its value
/// read where it holds none (docs/adr/0227, D4 as amended 2026-12-26). A second
/// is refused: it would stand in every hot site beside the first.
fn held_view_body_read<'c>(name: &str, code: &'c str) -> (&'c str, &'c str) {
    let found: Vec<(&str, &str)> = held_reads(code)
        .into_iter()
        .filter(|(_, body)| reads_the_body(body) && is_view_read(body))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "{name}'s view is read held in place by other than one body:\n{code}"
    );
    found[0]
}

/// The lines of `body` that call a form held in place: a read whose name ends
/// `_inline`, a body's or a ZInt's.
fn held_calls(body: &str) -> Vec<&str> {
    body.lines()
        .map(str::trim)
        .filter(|line| line.contains("_inline("))
        .collect()
}

/// The lines of `code` that call a body read of another codec: a path, not
/// `Self`, before `::read`, `::read_into`, `::read_with` or
/// `::read_into_with`, the entry point or the form held in place (`_inline`).
fn child_reads(code: &str) -> Vec<&str> {
    code.lines()
        .map(str::trim)
        .filter(|line| {
            line.match_indices("::read").any(|(at, head)| {
                let rest = &line[at + head.len()..];
                let rest = rest.strip_prefix("_into").unwrap_or(rest);
                let rest = rest.strip_prefix("_with").unwrap_or(rest);
                let rest = rest.strip_prefix("_inline").unwrap_or(rest);
                rest.starts_with('(') && !line[..at].ends_with("Self")
            })
        })
        .collect()
}

/// The options that generate a codec of the set of `sites` with the codecs
/// `names` named hot.
fn hot_options(sites: &BodyReadSites, names: &[&str], views: bool) -> ForgeCompileOptions {
    let hot = sites
        .hot_codecs(names)
        .unwrap_or_else(|e| panic!("{names:?} are codecs of the set: {e}"));
    ForgeCompileOptions {
        views,
        inline_decode: InlineDecode::Codecs(hot),
        body_reads: sites.clone(),
        ..ForgeCompileOptions::default()
    }
}

/// [`hot_options`] with each codec's view and the chains `chains` named for
/// their last entry to be read in place (docs/adr/0225, D7, fifteenth
/// amendment).
fn hot_options_reading_last(
    sites: &BodyReadSites,
    names: &[&str],
    chains: &[&str],
) -> ForgeCompileOptions {
    let hot = sites
        .hot_codecs(names)
        .and_then(|lists| sites.inline_chains(lists, chains))
        .unwrap_or_else(|e| panic!("{chains:?} are chains of one identity of {names:?}: {e}"));
    ForgeCompileOptions {
        inline_decode: InlineDecode::Codecs(hot),
        ..hot_options(sites, names, true)
    }
}

/// `options` with every codec outside the hot closure printed, as the build the
/// tables are measured against prints them (`ColdCodecs::Printed`,
/// docs/adr/0180, D1): the form whose fields are read and written out of line
/// (docs/adr/0173 decision 3) and whose body reads keep the rule of their sites
/// (docs/adr/0137). The default build makes each of those codecs a table where
/// its forms allow, whose reads and writes are one call of the runtime's
/// interpreter each, held in place wherever it is called (docs/adr/0180, D8).
fn printed_cold(options: &ForgeCompileOptions) -> ForgeCompileOptions {
    ForgeCompileOptions {
        cold_codecs: ColdCodecs::Printed,
        ..options.clone()
    }
}

/// The name of the function the trimmed `line` declares `pub`, or none where it
/// declares no function.
fn function_name(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("pub")?;
    let rest = match rest.strip_prefix('(') {
        Some(scoped) => scoped.split_once(')')?.1,
        None => rest,
    };
    let rest = rest.trim_start();
    let rest = rest.strip_prefix("const ").unwrap_or(rest);
    let rest = rest.strip_prefix("unsafe ").unwrap_or(rest);
    let name = rest.strip_prefix("fn ")?;
    let end = name
        .find(|c: char| c != '_' && !c.is_ascii_alphanumeric())
        .unwrap_or(name.len());
    Some(&name[..end])
}

/// The statements of `body` after its signature.
fn statements(body: &str) -> Vec<&str> {
    body.lines()
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect()
}

/// Each arm and default arm of a variant, and each embedded body, is one site;
/// a list's entry is one site of the eager decode and two of a view, its scan
/// and its walk; a codec that is its own view is read by the views of the set
/// through its eager read. A document reached twice is counted once.
#[test]
fn a_set_counts_each_site_that_reads_a_body() {
    let sites = sites_of(&["codec_zenoh_oam.scxml"], false);
    // An arm and the default arm, of the frame and of each of its extensions.
    assert_eq!(
        sites.of("codec_zenoh_ext_unit"),
        BodyReads { eager: 4, view: 0 }
    );
    assert_eq!(
        sites.of("codec_zenoh_ext_zint"),
        BodyReads { eager: 2, view: 0 }
    );
    // The entry of the frame's chain, read by the chain's rule.
    assert_eq!(
        sites.of("codec_zenoh_ext_entry"),
        BodyReads { eager: 1, view: 0 }
    );
    // No codec of the set reads the frame itself.
    assert_eq!(sites.of("codec_zenoh_oam"), BodyReads::default());

    let viewed = sites_of(&["codec_zenoh_oam.scxml"], true);
    assert_eq!(
        viewed.of("codec_zenoh_ext_entry"),
        BodyReads { eager: 1, view: 2 }
    );
    assert_eq!(
        viewed.of("codec_zenoh_ext_unit"),
        BodyReads { eager: 8, view: 0 }
    );

    assert_eq!(
        sites_of(
            &[
                "codec_zenoh_oam.scxml",
                "codec_zenoh_ext_entry.scxml",
                "codec_zenoh_oam.scxml",
            ],
            false
        ),
        sites
    );

    // A body one arm of one envelope dispatches to is read from one site.
    assert_eq!(
        sites_of(&["codec_transport_envelope.scxml"], false).of("codec_zenoh_init_body"),
        BodyReads { eager: 1, view: 0 }
    );
}

/// A body the set reads from one site carries no attribute, which leaves it to
/// the compiler; so does every body of a document generated alone, a set of one.
#[test]
fn a_body_read_from_one_site_carries_no_attribute() {
    for options in [
        ForgeCompileOptions {
            body_reads: sites_of(&["codec_transport_envelope.scxml"], false),
            ..ForgeCompileOptions::default()
        },
        ForgeCompileOptions::default(),
    ] {
        let code = rust_with("codec_zenoh_init_body", &options);
        let (before, body) = eager_body_read("codec_zenoh_init_body", &code);
        assert!(
            !before.starts_with("#[inline"),
            "codec_zenoh_init_body's one-site read carries `{before}`:\n{body}"
        );
    }
}

/// A body the set reads from two sites or more is one function, out of line.
#[test]
fn a_body_read_from_two_sites_is_out_of_line() {
    let options = ForgeCompileOptions {
        body_reads: sites_of(&["codec_zenoh_oam.scxml"], false),
        ..ForgeCompileOptions::default()
    };
    for name in ["codec_zenoh_ext_unit", "codec_zenoh_ext_zint"] {
        let code = rust_with(name, &options);
        let (before, body) = eager_body_read(name, &code);
        assert_eq!(
            before, "#[inline(never)]",
            "{name}'s shared read is not kept out of line:\n{body}"
        );
    }
}

/// The eager read and the view's are two functions, each kept out of line by
/// its own sites: a chain's entry is read once by the eager chain and twice by a
/// view, which scans the chain and walks it.
#[test]
fn the_eager_read_and_the_views_are_judged_by_their_own_sites() {
    let options = ForgeCompileOptions {
        views: true,
        body_reads: sites_of(&["codec_zenoh_oam.scxml"], true),
        ..ForgeCompileOptions::default()
    };
    let code = rust_with("codec_zenoh_ext_entry", &options);
    let (before, body) = eager_body_read("codec_zenoh_ext_entry", &code);
    assert!(
        !before.starts_with("#[inline"),
        "codec_zenoh_ext_entry's eager read of one site carries `{before}`:\n{body}"
    );
    // The view holds a body, an arm of its variant, so its one body is its read
    // into the place its caller names, placed by the sites of the view's read
    // (docs/adr/0227, amendment of 2026-12-13).
    let (before, body) = view_body_read("codec_zenoh_ext_entry", &code);
    assert_eq!(
        before, "#[inline(never)]",
        "codec_zenoh_ext_entry's view, scanned and walked, is not out of line:\n{body}"
    );
    assert!(
        is_view_read_into(body),
        "codec_zenoh_ext_entry's view holds a body and is not read by its read into \
         place:\n{body}"
    );
}

/// `inline_decode` marks every body read `#[inline(always)]`, whatever its set
/// reads of it, and a read that only calls another is never kept out of line.
#[test]
fn inline_decode_inlines_every_body_read_whatever_its_sites() {
    for (name, set) in [
        ("codec_zenoh_init_body", "codec_transport_envelope.scxml"),
        ("codec_zenoh_ext_unit", "codec_zenoh_oam.scxml"),
        ("codec_zenoh_ext_entry", "codec_zenoh_oam.scxml"),
    ] {
        let options = ForgeCompileOptions {
            views: true,
            inline_decode: InlineDecode::Every,
            body_reads: sites_of(&[set], true),
            ..ForgeCompileOptions::default()
        };
        let code = rust_with(name, &options);
        let all = reads(&code);
        let body_reads: Vec<&(&str, &str)> = all
            .iter()
            .filter(|(_, body)| reads_the_body(body))
            .collect();
        assert!(!body_reads.is_empty(), "{name} has no body read:\n{code}");
        for (before, body) in body_reads {
            assert_eq!(
                *before, "#[inline(always)]",
                "{name}'s body read is not inlined under inline_decode:\n{body}"
            );
        }
        for (before, body) in all.iter().filter(|(_, body)| !reads_the_body(body)) {
            assert_ne!(
                *before, "#[inline(never)]",
                "{name} keeps a read that only forwards out of line:\n{body}"
            );
        }
    }
}

/// A hot body is printed in the forms held in place, `#[inline(always)]`, the
/// eager read and the view's, and in its entry points, which keep ADR 0137's
/// rule over the cold sites alone: the sites of hot bodies call the forms held
/// in place and are not counted. An entry point is the body itself, read by the
/// entry points of what it holds, and calls no form held in place
/// (docs/adr/0140).
#[test]
fn a_hot_body_is_held_in_place_and_its_entry_points_keep_the_rule_of_its_cold_sites() {
    let sites = sites_of(&["codec_zenoh_oam.scxml"], true);
    // The entry is read from one site of the eager decode and two of the view,
    // the arm codec from eight, all eager: it is its own view.
    assert_eq!(
        sites.of("codec_zenoh_ext_entry"),
        BodyReads { eager: 1, view: 2 }
    );
    assert_eq!(
        sites.of("codec_zenoh_ext_unit"),
        BodyReads { eager: 8, view: 0 }
    );
    let options = hot_options(
        &sites,
        &["codec_zenoh_ext_entry", "codec_zenoh_ext_unit"],
        true,
    );

    // The frame reads the entry and is cold: every site of the entry is cold.
    let code = rust_with("codec_zenoh_ext_entry", &options);
    let (before, body) = held_eager_body_read("codec_zenoh_ext_entry", &code);
    assert_eq!(
        before, "#[inline(always)]",
        "codec_zenoh_ext_entry is hot and its eager body is not held in place:\n{body}"
    );
    let (before, body) = held_view_body_read("codec_zenoh_ext_entry", &code);
    assert_eq!(
        before, "#[inline(always)]",
        "codec_zenoh_ext_entry is hot and its view's body is not held in place:\n{body}"
    );
    let (before, body) = eager_body_read("codec_zenoh_ext_entry", &code);
    assert!(
        !before.starts_with("#[inline"),
        "codec_zenoh_ext_entry's eager entry point, called from one cold site, carries \
         `{before}`:\n{body}"
    );
    assert!(
        held_calls(body).is_empty(),
        "codec_zenoh_ext_entry's eager entry point calls a form held in place:\n{body}"
    );
    let (before, body) = view_body_read("codec_zenoh_ext_entry", &code);
    assert_eq!(
        before, "#[inline(never)]",
        "codec_zenoh_ext_entry's view entry point, called from two cold sites, is not out \
         of line:\n{body}"
    );
    assert!(
        held_calls(body).is_empty(),
        "codec_zenoh_ext_entry's view entry point calls a form held in place:\n{body}"
    );
    // That entry point is the read into the place its caller names, the one
    // body of a view that holds a body (docs/adr/0227, amendment of
    // 2026-12-13).
    assert!(
        is_view_read_into(body),
        "codec_zenoh_ext_entry's view entry point is not its read into place:\n{body}"
    );

    // The arm codec is read from four sites of the cold frame and four of the
    // hot entry: its entry point is out of line for the four cold ones.
    let code = rust_with("codec_zenoh_ext_unit", &options);
    let (before, body) = held_eager_body_read("codec_zenoh_ext_unit", &code);
    assert_eq!(
        before, "#[inline(always)]",
        "codec_zenoh_ext_unit is hot and its body is not held in place:\n{body}"
    );
    let (before, body) = eager_body_read("codec_zenoh_ext_unit", &code);
    assert_eq!(
        before, "#[inline(never)]",
        "codec_zenoh_ext_unit's entry point, called from four cold sites, is not out of \
         line:\n{body}"
    );
    assert!(
        held_calls(body).is_empty(),
        "codec_zenoh_ext_unit's entry point calls a form held in place:\n{body}"
    );
}

/// A codec the build does not name and no hot body reads is a table where its
/// forms allow (docs/adr/0180, D1), whose read is one call of the interpreter
/// held in place wherever it is called (D8); printed, as a build keeps it off
/// its hot path, it keeps the rule of its sites and prints what it prints with
/// no codec named but for its fields, which it reads and writes out of line
/// (docs/adr/0173 decision 3): a hot codec makes the codecs it reads hot, never
/// the codecs that read it (docs/adr/0137, docs/adr/0140).
#[test]
fn a_codec_no_hot_body_reads_keeps_the_rule_of_its_sites() {
    let sites = sites_of(&["codec_zenoh_oam.scxml"], true);
    let options = hot_options(&sites, &["codec_zenoh_ext_unit"], true);
    let printed = printed_cold(&options);
    let cold = ForgeCompileOptions {
        views: true,
        body_reads: sites,
        ..ForgeCompileOptions::default()
    };

    // Printed, the entry keeps the rule of its sites.
    let code = rust_with("codec_zenoh_ext_entry", &printed);
    let (before, body) = eager_body_read("codec_zenoh_ext_entry", &code);
    assert!(
        !before.starts_with("#[inline"),
        "codec_zenoh_ext_entry is not hot and its eager read of one site carries \
         `{before}`:\n{body}"
    );
    let (before, body) = view_body_read("codec_zenoh_ext_entry", &code);
    assert_eq!(
        before, "#[inline(never)]",
        "codec_zenoh_ext_entry is not hot and its view, read from two sites, is not \
         out of line:\n{body}"
    );
    assert!(
        code.contains("let raw = [::sce_forge_runtime::cold::read_u8(cursor)];")
            && code.contains("::sce_forge_runtime::cold::put_u8(w, _c_header)?;"),
        "codec_zenoh_ext_entry, which no hot body reads, does not read and write its header \
         out of line:\n{code}"
    );
    let plain = rust_with("codec_zenoh_ext_entry", &cold);
    assert!(
        !plain.contains(COLD),
        "codec_zenoh_ext_entry with no codec named reads a field out of line:\n{plain}"
    );
    assert_eq!(
        in_place(&code),
        in_place(&plain),
        "codec_zenoh_ext_entry, which no hot body reads, prints otherwise than with no \
         codec named, its fields aside"
    );

    // A table, the entry's eager read is one call of the interpreter, held in
    // place whatever its sites (docs/adr/0180, D8); a view the build still
    // prints keeps the rule of its sites.
    let code = rust_with("codec_zenoh_ext_entry", &options);
    let (before, body) = eager_body_read("codec_zenoh_ext_entry", &code);
    assert_eq!(
        (before, body.contains("::read_into_by_form(cursor, _out)")),
        ("#[inline(always)]", true),
        "codec_zenoh_ext_entry is a table and its eager read is not one call of the \
         interpreter held in place:\n{body}"
    );
    let (before, body) = view_body_read("codec_zenoh_ext_entry", &code);
    let held = if body.contains("::sce_forge_runtime::table::read") {
        "#[inline(always)]"
    } else {
        "#[inline(never)]"
    };
    assert_eq!(
        before, held,
        "codec_zenoh_ext_entry's view, read from two sites, keeps neither its table's rule \
         nor its sites':\n{body}"
    );

    // The ZInt extension is cold and read by the runtime's one interpreter over
    // the table of its value's layout (docs/adr/0180, D3); its read is one call
    // of the interpreter's entry point, held in place wherever it is called,
    // whatever its sites (docs/adr/0180, D8).
    let code = rust_with("codec_zenoh_ext_zint", &options);
    let (before, body) = eager_body_read("codec_zenoh_ext_zint", &code);
    assert!(
        body.contains("::sce_forge_runtime::table::read_in_place(cursor, _out);"),
        "codec_zenoh_ext_zint is cold and not read by its table:\n{body}"
    );
    assert_eq!(
        before, "#[inline(always)]",
        "codec_zenoh_ext_zint is read by its table and its read, one call of the \
         interpreter, is not held in place:\n{body}"
    );
}

/// A codec read from a hot body and from a cold one is printed in both forms
/// from its one body, and each parent calls its own: the hot parent's form held
/// in place calls the child's form held in place, through an embedded body and
/// a chain's rule alike, and every entry point, the hot parent's and the cold
/// parent's, calls the child's entry point, so no cold read holds a line of the
/// hot child's body (docs/adr/0140).
#[test]
fn a_child_of_a_hot_and_a_cold_parent_prints_both_forms_and_each_parent_calls_its_own() {
    let sites = sites_of(&["codec_zenoh_request.scxml"], false);
    let options = hot_options(&sites, &["codec_zenoh_msg_put"], false);

    // The timestamp is embedded by the hot put and the cold delete: its body is
    // printed twice, its ZInts held in place in the form held in place and
    // called in the entry point.
    let code = rust_with("codec_zenoh_timestamp", &options);
    for form in ["read_inline", "read_into_inline"] {
        assert!(
            !methods(&code, form).is_empty(),
            "codec_zenoh_timestamp is read by a hot body and has no `{form}`:\n{code}"
        );
    }
    let (_, held) = held_eager_body_read("codec_zenoh_timestamp", &code);
    let (_, entry) = eager_body_read("codec_zenoh_timestamp", &code);
    assert!(
        held.contains("cursor.read_vle_u64_inline()") && !held.contains("cursor.read_vle_u64()"),
        "codec_zenoh_timestamp's form held in place does not read its ZInt held in \
         place:\n{held}"
    );
    assert!(
        entry.contains("cursor.read_vle_u64()") && held_calls(entry).is_empty(),
        "codec_zenoh_timestamp's entry point is not its body read by the calls:\n{entry}"
    );
    assert_eq!(
        code.matches("read_vle_u64").count(),
        held.matches("read_vle_u64").count() + entry.matches("read_vle_u64").count(),
        "codec_zenoh_timestamp prints its body other than once in each form:\n{code}"
    );

    // The hot put: its form held in place reads the timestamp and its chain by
    // their forms held in place, the chain by the rule held in place; its entry
    // point reads both by their entry points, the chain by the chain's rule.
    let put = rust_with("codec_zenoh_msg_put", &options);
    let (_, held) = held_eager_body_read("codec_zenoh_msg_put", &put);
    let held_reads = child_reads(held);
    assert!(
        held_reads.iter().any(|line| line.contains("timestamp")),
        "codec_zenoh_msg_put's form held in place reads no timestamp: {held_reads:#?}"
    );
    for line in &held_reads {
        assert!(
            line.contains("_inline("),
            "the form held in place of codec_zenoh_msg_put calls an entry point: {line}"
        );
    }
    assert!(
        held.contains("read_chain_into::<CodecZenohMsgPutExtensionsHeldChain, "),
        "the form held in place of codec_zenoh_msg_put does not read its chain by the rule \
         held in place:\n{held}"
    );
    let (_, entry) = eager_body_read("codec_zenoh_msg_put", &put);
    let entry_reads = child_reads(entry);
    assert!(
        entry_reads.iter().any(|line| line.contains("timestamp")),
        "codec_zenoh_msg_put's entry point reads no timestamp: {entry_reads:#?}"
    );
    assert!(
        held_calls(entry).is_empty()
            && entry.contains("read_chain_into::<CodecZenohMsgPutExtensionsChain, "),
        "the entry point of the hot codec_zenoh_msg_put calls a form held in place, or does \
         not read its chain by the chain's rule:\n{entry}"
    );
    let rule = chain_rule_read(&put, "CodecZenohMsgPutExtensionsChain");
    assert!(
        rule.contains("::read(_r") && !rule.contains("_inline"),
        "the chain's rule of codec_zenoh_msg_put does not read an entry by its entry \
         point:\n{rule}"
    );
    let rule = chain_rule_read(&put, "CodecZenohMsgPutExtensionsHeldChain");
    assert!(
        rule.contains("::read_inline(_r"),
        "the rule held in place of codec_zenoh_msg_put does not read an entry by its form \
         held in place:\n{rule}"
    );
    assert!(
        put.contains("\nstruct CodecZenohMsgPutExtensionsHeldChain;"),
        "the rule held in place of codec_zenoh_msg_put is not private to its module:\n{put}"
    );

    // The cold delete, printed, reads the timestamp and its chain's entries by
    // their entry points; a table, it reads by the interpreter alone
    // (docs/adr/0180, D1). Neither holds or calls a form held in place.
    let del = rust_with("codec_zenoh_msg_del", &printed_cold(&options));
    let del_reads = child_reads(&del);
    assert!(
        del_reads.iter().any(|line| line.contains("timestamp"))
            && del_reads.iter().any(|line| line.contains("(_r")),
        "codec_zenoh_msg_del reads no timestamp or no chain entry: {del_reads:#?}"
    );
    let table = rust_with("codec_zenoh_msg_del", &options);
    assert!(
        child_reads(&table).contains(&"::sce_forge_runtime::table::read(cursor)"),
        "the cold codec_zenoh_msg_del is not read by its table:\n{table}"
    );
    for (form, del) in [("printed", &del), ("a table", &table)] {
        assert!(
            !del.contains("_inline"),
            "the cold codec_zenoh_msg_del ({form}) calls or holds a form held in place:\n{del}"
        );
    }
}

/// The body of the `ChainRule` impl of the chain rule `rule` the code declares.
fn chain_rule_read<'c>(code: &'c str, rule: &str) -> &'c str {
    let head = format!("> for {rule} {{");
    let at = code
        .match_indices(&head)
        .map(|(at, _)| at)
        .find(|at| {
            code[..*at]
                .lines()
                .last()
                .is_some_and(|line| line.contains("::ChainRule<'f, "))
        })
        .unwrap_or_else(|| panic!("no chain rule {rule} is declared:\n{code}"));
    let body = &code[at..];
    &body[..body.find("\n}\n").unwrap_or(body.len())]
}

/// The hot closure is transitive: the body of each codec a hot body reads is
/// hot, through every level of the set, and no codec that reads a hot one is
/// made hot by it. A site of a hot body is no site of an entry point
/// (docs/adr/0140).
#[test]
fn the_hot_closure_is_transitive_and_a_hot_site_calls_no_entry_point() {
    let sites = sites_of(&["codec_zenoh_request.scxml"], false);
    let hot = sites
        .hot_codecs(["codec_zenoh_msg_put"])
        .unwrap_or_else(|e| panic!("codec_zenoh_msg_put is a codec of the set: {e}"));
    assert!(hot.named("codec_zenoh_msg_put"));
    // The put reads the timestamp, the encoding and the chain's entry, and the
    // entry reads its arms: two levels below the codec named.
    for codec in [
        "codec_zenoh_msg_put",
        "codec_zenoh_timestamp",
        "codec_zenoh_encoding",
        "codec_zenoh_ext_entry",
        "codec_zenoh_ext_unit",
        "codec_zenoh_ext_zint",
        "codec_zenoh_ext_zbuf",
    ] {
        assert!(hot.is_hot(codec), "{codec} is not in the hot closure");
    }
    for codec in [
        "codec_zenoh_request",
        "codec_zenoh_msg_del",
        "codec_zenoh_query",
        "codec_zenoh_wireexpr",
    ] {
        assert!(!hot.is_hot(codec), "{codec} reads no hot body and is hot");
    }
    // The entry's arm and default arm read the unit body, and the entry is
    // hot; no cold body reads the unit body.
    assert_eq!(
        hot.sites_of("codec_zenoh_ext_unit"),
        BodyReads { eager: 2, view: 0 }
    );
    assert_eq!(
        hot.sites_of("codec_zenoh_ext_unit"),
        sites.of("codec_zenoh_ext_unit")
    );

    // Two levels below the codec named, the entry's form held in place reads
    // its arms by their forms held in place, and its entry point by their entry
    // points.
    let options = hot_options(&sites, &["codec_zenoh_msg_put"], false);
    let entry = rust_with("codec_zenoh_ext_entry", &options);
    let (_, held) = held_eager_body_read("codec_zenoh_ext_entry", &entry);
    let arms = child_reads(held);
    assert!(
        !arms.is_empty()
            && arms
                .iter()
                .all(|line| line.contains("::read_into_inline(cursor, _b")),
        "the hot codec_zenoh_ext_entry does not read each arm held in place: {arms:#?}"
    );
    let (_, body) = eager_body_read("codec_zenoh_ext_entry", &entry);
    let arms = child_reads(body);
    assert!(
        !arms.is_empty()
            && arms
                .iter()
                .all(|line| line.contains("::read_into(cursor, _b")),
        "the entry point of codec_zenoh_ext_entry does not read each arm by its entry \
         point: {arms:#?}"
    );
    // The unit body is read from its two hot sites alone, so its entry point,
    // out of line with no codec named, carries no attribute.
    let unit = rust_with("codec_zenoh_ext_unit", &options);
    let (before, body) = eager_body_read("codec_zenoh_ext_unit", &unit);
    assert!(
        !before.starts_with("#[inline"),
        "codec_zenoh_ext_unit is called from no cold site and its entry point carries \
         `{before}`:\n{body}"
    );
    let cold = ForgeCompileOptions {
        body_reads: sites,
        ..ForgeCompileOptions::default()
    };
    let unit = rust_with("codec_zenoh_ext_unit", &cold);
    let (before, body) = eager_body_read("codec_zenoh_ext_unit", &unit);
    assert_eq!(
        before, "#[inline(never)]",
        "codec_zenoh_ext_unit, read from two sites with no codec named, is not out of \
         line:\n{body}"
    );
}

/// A hot body's form held in place reads its ZInts by the frame reader's reads
/// held in place, and its entry point by the reader's one read out of line
/// (docs/adr/0140); a body outside the hot closure, printed, reads each by the
/// runtime's read out of line (docs/adr/0173 decision 3), and is otherwise a
/// table, which reads none itself (docs/adr/0180, D1).
#[test]
fn a_hot_body_reads_its_zints_held_in_place() {
    let sites = sites_of(&["codec_zenoh_oam.scxml"], false);
    let hot = hot_options(&sites, &["codec_zenoh_ext_zint"], false);
    let cold = ForgeCompileOptions {
        body_reads: sites,
        ..ForgeCompileOptions::default()
    };

    let code = rust_with("codec_zenoh_ext_zint", &hot);
    let (_, held) = held_eager_body_read("codec_zenoh_ext_zint", &code);
    assert!(
        held.contains("cursor.read_vle_u64_inline()") && !held.contains("cursor.read_vle_u64()"),
        "the hot codec_zenoh_ext_zint does not read its ZInt held in place:\n{held}"
    );
    // Its entry point, the read every cold site calls, reads it by the call.
    let (_, entry) = eager_body_read("codec_zenoh_ext_zint", &code);
    assert!(
        entry.contains("cursor.read_vle_u64()") && held_calls(entry).is_empty(),
        "the entry point of the hot codec_zenoh_ext_zint holds its ZInt read in place:\n{entry}"
    );

    let code = rust_with("codec_zenoh_ext_zint", &cold);
    assert!(
        code.contains("cursor.read_vle_u64()") && !code.contains("_inline"),
        "codec_zenoh_ext_zint with no codec named does not call the reader's one ZInt \
         read:\n{code}"
    );
    // The frame, not hot and printed, reads its own ZInt by the runtime's read
    // out of line, and writes it by the runtime's write.
    let table = rust_with("codec_zenoh_oam", &hot);
    let code = rust_with("codec_zenoh_oam", &printed_cold(&hot));
    assert!(
        code.contains("let id = ::sce_forge_runtime::cold::read_vle_u16(cursor);")
            && !code.contains("cursor.read_vle_u16")
            && !code.contains("read_vle_u16_inline"),
        "the cold codec_zenoh_oam does not call the runtime's ZInt read:\n{code}"
    );
    assert!(
        code.contains("::sce_forge_runtime::cold::put_vle(w, u64::from(src.id()), 16)?;")
            && !code.contains("w.write_vle_u16("),
        "the cold codec_zenoh_oam does not call the runtime's ZInt write:\n{code}"
    );
    // A table, it is read by the interpreter, and holds no read in place.
    assert!(
        table.contains("::sce_forge_runtime::table::read") && !table.contains("_inline"),
        "the cold codec_zenoh_oam is not read by its table, or holds a read in place:\n{table}"
    );
}

/// A body a length says the size of is read held in place where a hot body
/// reads it, the eager read and the view's alike, and the view the length
/// hands its bytes is read by its form held in place with the parent's chain
/// hook (docs/adr/0130, docs/adr/0140); the entry points of the same hot body
/// read it by its entry points. A view is read with a hook at every site, so it
/// has no hookless form held in place: the one `read_inline` of the body is its
/// eager read's.
#[test]
fn a_body_within_a_length_is_read_held_in_place_at_a_hot_site() {
    let sites = sites_of(&["codec_zenoh_decl_ext_keyexpr.scxml"], true);
    let options = hot_options(&sites, &["codec_zenoh_decl_ext_keyexpr"], true);
    let code = rust_with("codec_zenoh_decl_ext_keyexpr", &options);
    let within = |body: &str| -> Vec<String> {
        body.lines()
            .map(str::trim)
            .filter(|line| line.contains("cursor.within("))
            .map(str::to_string)
            .collect()
    };
    let (_, held_eager) = held_eager_body_read("codec_zenoh_decl_ext_keyexpr", &code);
    let (_, held_view) = held_view_body_read("codec_zenoh_decl_ext_keyexpr", &code);
    let held: Vec<String> = within(held_eager)
        .into_iter()
        .chain(within(held_view))
        .collect();
    assert_eq!(
        held.len(),
        2,
        "the forms held in place of codec_zenoh_decl_ext_keyexpr read its inner body within \
         a length once eager and once as a view: {held:#?}"
    );
    for line in &held {
        assert!(
            line.contains("_inline"),
            "a form held in place of codec_zenoh_decl_ext_keyexpr reads its inner body by an \
             entry point: {line}"
        );
    }
    assert!(
        held.iter().any(|line| line
            == "cursor.within(total_length, |_inner| \
                CodecZenohDeclExtKeyexprInnerView::read_into_with_inline(_inner, \
                &mut _out.inner, _hook));"),
        "the hot view of codec_zenoh_decl_ext_keyexpr reads its inner body otherwise than \
         where it stands, with the view's hook: {held:#?}"
    );
    let (_, entry_eager) = eager_body_read("codec_zenoh_decl_ext_keyexpr", &code);
    let (_, entry_view) = view_body_read("codec_zenoh_decl_ext_keyexpr", &code);
    let entry: Vec<String> = within(entry_eager)
        .into_iter()
        .chain(within(entry_view))
        .collect();
    assert!(
        entry.len() == 2 && entry.iter().all(|line| !line.contains("_inline")),
        "the entry points of codec_zenoh_decl_ext_keyexpr read its inner body otherwise than \
         by its entry points, once eager and once as a view: {entry:#?}"
    );
    let inner = rust_with("codec_zenoh_decl_ext_keyexpr_inner", &options);
    assert_eq!(
        methods(&inner, "read_inline").len(),
        1,
        "codec_zenoh_decl_ext_keyexpr_inner is read by a hot body and has not one \
         `read_inline`, its eager read's:\n{inner}"
    );
    for form in ["read_with_inline", "read_into_with_inline"] {
        assert!(
            !methods(&inner, form).is_empty(),
            "codec_zenoh_decl_ext_keyexpr_inner's view is read by a hot body and has no \
             `{form}`:\n{inner}"
        );
    }
}

/// The view of a codec on the build's hot path is read into the place its caller
/// names by a form held in place too, `read_into_with_inline` (docs/adr/0227, D4
/// as amended 2026-12-26): each body the view holds is read by its own form held
/// in place where it stands, an embedded body and the arms of a variant alike,
/// and each ZInt held in place, so a hot read into a place calls no entry point.
/// The value form held in place reads by it into the view's default, so the body
/// is printed once in each form; a view that holds no body stores the value its
/// form held in place builds, and a codec that is its own view reads by its eager
/// read held in place.
///
/// The entry points are what they are in a build that names no codec, the frame's
/// decodes among them, and none calls a form held in place: a build that reads a
/// codec from no hot site of its own links none of its forms held in place.
///
/// Turns red where the template or `embed_streaming_decode_stmt` reads a body of
/// the form held in place by an entry point, where `read_with_inline` prints the
/// body again, or where a frame's decode calls the form held in place.
#[test]
fn a_hot_view_is_read_into_its_place_by_a_form_held_there() {
    const ROOT: &str = "codec_zenoh_request";
    let sites = sites_of(&["codec_zenoh_request.scxml"], true);
    let options = hot_options(&sites, &[ROOT], true);
    let none = ForgeCompileOptions {
        views: true,
        body_reads: sites,
        ..ForgeCompileOptions::default()
    };
    let one = |name: &str, code: &str, form: &str| -> String {
        let found = methods(code, form);
        assert_eq!(found.len(), 1, "{name} has not one `{form}`:\n{code}");
        found[0].1.to_string()
    };

    // The request holds a key expression, embedded, and the arms of a variant;
    // the put holds two gated bodies, a timestamp and an encoding.
    for (name, view, bodies) in [
        (
            ROOT,
            "CodecZenohRequestView",
            &[
                "CodecZenohWireexprView::",
                "CodecZenohMsgPutView::",
                "CodecZenohMsgDelView::",
                "CodecZenohQueryView::",
            ][..],
        ),
        (
            "codec_zenoh_msg_put",
            "CodecZenohMsgPutView",
            &["CodecZenohTimestampView::", "CodecZenohEncodingView::"][..],
        ),
    ] {
        let code = rust_with(name, &options);
        let (before, held) = held_view_body_read(name, &code);
        assert!(
            before == "#[inline(always)]" && is_view_read_into(held),
            "{name}'s one body held in place is no read into a place held there: {before}\n{held}"
        );
        let reads = child_reads(held);
        for body in bodies {
            assert!(
                reads.iter().any(|line| line.contains(body)),
                "{name}'s read into its place held there does not read {body}: {reads:#?}"
            );
        }
        assert!(
            reads.iter().all(|line| line.contains("_inline(")),
            "{name}'s read into its place held there reads a body by an entry point: {reads:#?}"
        );
        assert!(
            held.contains("cursor.read_vle_u64_inline()")
                && !held.contains("cursor.read_vle_u64()")
                && !held.contains("cursor.read_vle_u16()"),
            "{name}'s read into its place held there calls the reader's one ZInt read:\n{held}"
        );
        assert_eq!(
            statements(&one(name, &code, "read_with_inline")),
            [
                "let mut _out = Self::default();",
                "Self::read_into_with_inline(cursor, &mut _out, _hook);",
                "_out",
            ],
            "{view}'s value read held in place is not its read into its default"
        );

        // The entry points, and the reads of a frame, as they stand where no
        // codec is named.
        let plain = rust_with(name, &none);
        assert!(
            !plain.contains("_inline"),
            "{name} with no codec named holds a form held in place:\n{plain}"
        );
        for entry in [
            "read",
            "read_with",
            "read_into",
            "read_into_with",
            "decode",
            "decode_into",
            "decode_with",
        ] {
            let of = |code: &str| -> Vec<String> {
                let view = &code[code
                    .find(&format!("pub struct {view}"))
                    .unwrap_or_else(|| panic!("{name} declares {view}:\n{code}"))..];
                methods(view, entry)
                    .into_iter()
                    .map(|(_, body)| body.to_string())
                    .collect()
            };
            let hot = of(&code);
            assert!(
                hot.len() == 1 && held_calls(&hot[0]).is_empty(),
                "{view}'s `{entry}` is not one entry point that calls no form held in place:\n{hot:#?}"
            );
            assert_eq!(
                hot,
                of(&plain),
                "{view}'s `{entry}` reads otherwise where the codec is hot"
            );
        }
    }

    // A view that holds no body is built by its form held in place and stored
    // whole; a codec that is its own view is read by its eager read held in
    // place.
    let query = rust_with("codec_zenoh_query", &options);
    assert_eq!(
        statements(&one("codec_zenoh_query", &query, "read_into_with_inline")),
        ["*_out = Self::read_with_inline(cursor, _hook);"],
        "codec_zenoh_query's view is not stored whole in its place"
    );
    let number = rust_with("codec_zenoh_ext_zint", &options);
    assert_eq!(
        statements(&one(
            "codec_zenoh_ext_zint",
            &number,
            "read_into_with_inline"
        )),
        ["Self::read_into_inline(cursor, _out);"],
        "codec_zenoh_ext_zint, its own view, is not read by its eager read held in place"
    );
}

/// A codec outside the hot closure prints what it prints with no codec named,
/// with its view and without, but for its fields, which it reads and writes out
/// of line (docs/adr/0173 decision 3): the forms held in place are printed for
/// hot bodies alone, a cold scan of a hot entry's chain reads by the list's one
/// walk, and no golden of a build that names none moves (docs/adr/0140). A cold
/// codec read through the table of its value's layout declares the types and
/// the fields it declares with no codec named (docs/adr/0180, D2), but for the
/// name of the trait its forms are written through: the source itself where it
/// is printed, a sealed trait where its table writes it (docs/adr/0171,
/// amendment of 2026-12-17). Every function it declares is one it declares
/// there but `of`, which fills the parts its table reads; the functions it
/// lacks are the printed writers, `write_*` and `count_*`, since its table
/// writes each of its forms (docs/adr/0180, D5).
#[test]
fn a_codec_outside_the_hot_closure_prints_what_it_printed() {
    // Whether `line` gives `{Codec}Form`: the source's hidden other name, or
    // the sealed trait of a table's forms.
    let names_the_form = |line: &str| {
        (line.starts_with("pub use self::") && line.ends_with("Form;"))
            || line
                .strip_prefix("pub trait ")
                .and_then(|rest| rest.split_once(": "))
                .is_some_and(|(name, _)| name.ends_with("Form"))
    };
    // Each line that declares a `pub` item or field that is no function.
    let declarations = |code: &str| -> Vec<String> {
        code.lines()
            .map(str::trim)
            .filter(|line| line.starts_with("pub ") || line.starts_with("pub("))
            .filter(|line| function_name(line).is_none() && !names_the_form(line))
            .map(str::to_string)
            .collect()
    };
    // The name of each `pub` function declared.
    let functions = |code: &str| -> std::collections::BTreeSet<String> {
        code.lines()
            .filter_map(|line| function_name(line.trim()))
            .map(str::to_string)
            .collect()
    };
    for views in [false, true] {
        let sites = sites_of(&["codec_zenoh_request.scxml"], views);
        let hot = hot_options(&sites, &["codec_zenoh_msg_put"], views);
        let cold = ForgeCompileOptions {
            views,
            body_reads: sites,
            ..ForgeCompileOptions::default()
        };
        for name in [
            "codec_zenoh_request",
            "codec_zenoh_msg_del",
            "codec_zenoh_query",
            "codec_zenoh_wireexpr",
        ] {
            let (code, plain) = (rust_with(name, &hot), rust_with(name, &cold));
            if code.contains("::sce_forge_runtime::table::read") {
                assert_eq!(
                    declarations(&code),
                    declarations(&plain),
                    "{name}, a table outside the hot closure, declares otherwise than with no \
                     codec named (views: {views})"
                );
                let (table, printed) = (functions(&code), functions(&plain));
                let added: Vec<&String> = table.difference(&printed).collect();
                assert_eq!(
                    added,
                    ["of"],
                    "{name}, a table outside the hot closure, declares functions it does not \
                     declare printed but the one that fills its parts (views: {views})"
                );
                let lacked: Vec<&String> = printed
                    .difference(&table)
                    .filter(|f| !f.starts_with("write_") && !f.starts_with("count_"))
                    .collect();
                assert!(
                    lacked.is_empty(),
                    "{name}, a table outside the hot closure, lacks functions other than the \
                     printed writers (views: {views}): {lacked:?}"
                );
            } else {
                assert!(
                    code.contains(COLD) && !plain.contains(COLD),
                    "{name}, outside the hot closure, reads its fields otherwise than out of \
                     line, or does with no codec named (views: {views}):\n{code}"
                );
                assert_eq!(
                    in_place(&code),
                    in_place(&plain),
                    "{name}, outside the hot closure, prints otherwise than with no codec named, \
                     its fields aside (views: {views})"
                );
            }
        }
    }
}

/// The bodies of the `ListWalk` impl of the walk `walk` the code declares, its
/// entry read with no flag input, and of the `ListWalkWith` impl after it.
fn walk_impl<'c>(code: &'c str, walk: &str) -> &'c str {
    walk_impl_of(code, "ListWalk<0> for ", walk)
}

/// The bodies of the `ListWalk` impl of the walk `walk` the code declares, its
/// head `inputs`, the trait with the count of its entry's flag inputs, then
/// `for `, and of the `ListWalkWith` impl printed right after it: the walk of
/// a list, which reads each entry with `()`, and the walk with a hook, which
/// reads it with the hook it is handed (docs/adr/0171).
fn walk_impl_of<'c>(code: &'c str, inputs: &str, walk: &str) -> &'c str {
    let head = format!("::{inputs}{walk} {{");
    let at = code
        .find(&head)
        .unwrap_or_else(|| panic!("no walk {walk} is declared:\n{code}"));
    let body = &code[at..];
    let end = body
        .match_indices("\n}\n")
        .nth(1)
        .map_or(body.len(), |(end, _)| end);
    let both = &body[..end];
    assert!(
        both.contains("ListWalkWith<'f, H, ") && both.contains(", &mut ())"),
        "the walk {walk} is not a walk of a list followed by its walk with a hook:\n{both}"
    );
    both
}

/// A list names its entry's one walk at every site, a hot view's as a cold
/// view's, and the walk reads each entry by its entry point whatever the body
/// that holds the list: a walk is a read a consumer makes after the frame is
/// read. The walk of a hot entry reads by the entry's form held in place the one
/// entry a site reads in place where its build names the chain
/// (`read_into_in_place`), and a hot entry's module writes a walk held in place
/// beside it, which no list names. Every scan of a chain by the rule of its site
/// reads by the list's one walk, a hot body's form held in place as its entry
/// point, so the runtime's walk is one instance for them all (docs/adr/0140;
/// docs/adr/0225, D7, eleventh and fifteenth amendments).
///
/// Turns red where `generator.rs` hands `scan_walk` a held loop for a chain
/// the rule of its site walks, where `BodyReadSites::hot_sites` counts its scan
/// a hot site of the entry, or where `walk_item` prints a hot entry's read in
/// place by its entry point, or the read of an entry off the hot path by a form
/// that is not printed.
#[test]
fn a_list_names_its_entrys_one_walk_which_reads_by_the_entry_point_at_every_site() {
    let sites = sites_of(&["codec_zenoh_request.scxml"], true);
    let options = hot_options(&sites, &["codec_zenoh_msg_put"], true);
    let walk = "super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk";

    // The put's eager read of its chain is a hot site of the entry; its view's
    // scan and the walk of its list are none.
    let hot = sites
        .hot_codecs(["codec_zenoh_msg_put"])
        .unwrap_or_else(|e| panic!("codec_zenoh_msg_put is a codec of the set: {e}"));
    assert_eq!(
        hot.sites_of("codec_zenoh_ext_entry"),
        BodyReads { eager: 1, view: 0 },
        "the hot put's sites of codec_zenoh_ext_entry are not its chain's eager read alone"
    );

    // The entry is hot: its one walk reads it by its entry point, and by its
    // form held in place the one entry a site reads in place. The walk held in
    // place reads it by that form at every entry, carries by the one walk's
    // `advance` and is no type of the public face.
    let entry = rust_with("codec_zenoh_ext_entry", &options);
    assert!(
        !entry.contains("InlineWalk") && !entry.contains("ColdScanWalk"),
        "codec_zenoh_ext_entry writes a walk of a site:\n{entry}"
    );
    let in_place = "CodecZenohExtEntryView::read_into_with_inline(_r, _out, _h);";
    let read = walk_impl(&entry, "CodecZenohExtEntryWalk");
    assert!(
        read.contains("CodecZenohExtEntryView::read_into_with(_r, _out, _h)")
            && read.contains("fn read_into_in_place(")
            && read.contains(in_place)
            && read.matches("_inline(").count() == 1,
        "the walk of the hot codec_zenoh_ext_entry does not read it by its entry point, and by \
         its form held in place where a site reads it in place:\n{read}"
    );
    assert!(
        entry.contains("pub(super) struct CodecZenohExtEntryHeldWalk;"),
        "the hot codec_zenoh_ext_entry writes no walk held in place, or makes it public:\n{entry}"
    );
    let read = walk_impl(&entry, "CodecZenohExtEntryHeldWalk");
    assert!(
        read.contains(in_place)
            && read.contains("<CodecZenohExtEntryWalk as ")
            && read.contains("::advance(_e, _s)"),
        "the walk held in place of codec_zenoh_ext_entry does not read it held in place by \
         the one walk's advance:\n{read}"
    );

    // The hot put and the cold delete name the one walk in their lists' type.
    let field = format!(
        "pub extensions: ::sce_forge_runtime::codec::Maybe<Bounded<ListView<'a, {walk}, 0>, {{ usize::MAX }}, 1>>,"
    );
    // The delete is a table where the build makes tables (docs/adr/0180, D1),
    // and names the same list printed.
    let put = rust_with("codec_zenoh_msg_put", &options);
    let table = rust_with("codec_zenoh_msg_del", &options);
    let del = rust_with("codec_zenoh_msg_del", &printed_cold(&options));
    for (name, code) in [
        ("codec_zenoh_msg_put", &put),
        ("codec_zenoh_msg_del", &table),
        ("codec_zenoh_msg_del printed", &del),
    ] {
        assert!(
            code.contains(&field),
            "{name}'s view does not name the entry's one walk in its list:\n{code}"
        );
    }
    // The put's form held in place and its entry point both scan by the one
    // walk. The delete printed scans by the one walk, holding no form held in
    // place, and as a table by the interpreter. The chain carries nothing, so
    // each printed scan reads its rule as data (docs/adr/0173).
    let (_, held) = held_view_body_read("codec_zenoh_msg_put", &put);
    let (_, body) = view_body_read("codec_zenoh_msg_put", &put);
    assert!(
        held.contains(&format!("ChainHook::walk::<{walk}, "))
            && body.contains(&format!("ChainHook::walk::<{walk}, "))
            && held_calls(body).is_empty()
            && !put.contains("CodecZenohExtEntryHeldWalk"),
        "the form held in place and the view entry point of codec_zenoh_msg_put do not both \
         scan its chain by the one walk:\n{put}"
    );
    assert!(
        del.contains(&format!("ChainHook::walk::<{walk}, ")) && !del.contains("_inline"),
        "the cold codec_zenoh_msg_del scans its chain by a read held in place:\n{del}"
    );
    assert!(
        table.contains("::sce_forge_runtime::table::read") && !table.contains("_inline"),
        "the cold codec_zenoh_msg_del is not read by its table, or holds a read in place:\n{table}"
    );

    // With no codec named, the one walk reads by the entry point, the entry a
    // site reads in place too, and no walk held in place is written.
    let none = ForgeCompileOptions {
        views: true,
        body_reads: sites,
        ..ForgeCompileOptions::default()
    };
    let entry = rust_with("codec_zenoh_ext_entry", &none);
    let read = walk_impl(&entry, "CodecZenohExtEntryWalk");
    assert!(
        read.contains("CodecZenohExtEntryView::read_into_with(_r, _out, _h)")
            && !read.contains("read_into_in_place")
            && !entry.contains("HeldWalk"),
        "codec_zenoh_ext_entry with no codec named reads otherwise than by its entry point:\n{entry}"
    );
}

/// The name of a chain changes the rule of its site and nothing of the sites
/// that read its entry: the form held in place and the entry point of the hot
/// codec that holds it scan by the one walk of the entry as with no name, the
/// scan is no hot site of the entry with a name or without, and what the rule
/// says is that the site reads the last entry in place (docs/adr/0225, D7,
/// fifteenth amendment).
///
/// Turns red where `BodyReadSites::hot_sites` counts the scan of a named chain
/// a hot site, whose entry's entry point then loses a caller it still has, or
/// where `generator.rs` scans a named chain by a walk held in place, a second
/// copy of the loop.
#[test]
fn a_name_leaves_a_chains_scan_the_call_of_the_one_walk() {
    const CODEC: &str = "codec_walks_one_h";
    const CHAIN: &str = "codec_walks_one_h.extensions";
    const ENTRY: &str = "codec_walks_entry";
    let sites = sites_of(&["codec_walks_one_h.scxml"], true);
    let walk = "ChainHook::walk::<super::codec_walks_entry::CodecWalksEntryWalk, ";
    let mut entry_points = Vec::new();
    for (chains, named) in [(&[][..], false), (&[CHAIN][..], true)] {
        let options = hot_options_reading_last(&sites, &[CODEC], chains);
        let InlineDecode::Codecs(lists) = &options.inline_decode else {
            unreachable!("the options name the codecs of a set");
        };
        assert_eq!(
            lists.sites_of(ENTRY).view,
            0,
            "the scan of the chain is a hot site of its entry (named {named})"
        );
        entry_points.push(options.inline_decode.forms(ENTRY, &sites).entry);
        let code = rust_with(CODEC, &options);
        assert_eq!(
            code.contains("::SoleLast::new("),
            named,
            "the rule of the site says otherwise than the build names the chain:\n{code}"
        );
        let (_, held) = held_view_body_read(CODEC, &code);
        let (_, body) = view_body_read(CODEC, &code);
        assert!(
            held.contains(walk) && body.contains(walk) && !code.contains("CodecWalksEntryHeldWalk"),
            "a read of {CODEC} does not scan its chain by the one walk (named {named}):\n{code}"
        );
    }
    assert_eq!(
        entry_points[0], entry_points[1],
        "the name of a chain changes the sites that place its entry's entry points"
    );
}

/// A chain that carries a value from one entry to the next has a walk of its
/// own, by which every site scans it, the form held in place of the hot body
/// that holds it among them: the walk reads each entry by its entry point
/// (docs/adr/0140), and by the entry's form held in place the one entry a site
/// reads in place, and no walk held in place of the chain is written
/// (docs/adr/0225, D7, eleventh and fifteenth amendments). The chain's rule held
/// in place, which its eager read is scanned by, carries and ends by the chain's
/// rule.
///
/// Turns red where `generator.rs` hands the walk of a list of its own whether
/// another codec than its entry is hot, or scans a chain the rule of its site
/// walks by a walk held in place.
#[test]
fn a_chain_with_a_walk_of_its_own_is_scanned_by_it_at_every_site() {
    let sites = sites_of(&["codec_chain_prev_carrier.scxml"], true);
    let options = hot_options(&sites, &["codec_chain_prev_carrier"], true);
    let code = rust_with("codec_chain_prev_carrier", &options);
    let own = "CodecChainPrevCarrierEntriesWalk";
    let inputs = "ListWalk<2> for ";

    let read = walk_impl_of(&code, inputs, own);
    assert!(
        read.contains("CodecChainPrevEntryView::read_into_with(_r, _out, _a[0], _a[1], _h)")
            && read.contains(
                "CodecChainPrevEntryView::read_into_with_inline(_r, _out, _a[0], _a[1], _h);"
            )
            && read.matches("_inline(").count() == 1,
        "the walk of codec_chain_prev_carrier's chain does not read by the entry point, and by \
         the form held in place where a site reads an entry in place:\n{read}"
    );
    let (_, held) = held_view_body_read("codec_chain_prev_carrier", &code);
    let (_, body) = view_body_read("codec_chain_prev_carrier", &code);
    // The walk held in place the module still writes is of a list of carriers,
    // which a hot codec writes as an entry's.
    assert!(
        held.contains(&format!("ChainHook::walk::<{own}, "))
            && body.contains(&format!("ChainHook::walk::<{own}, "))
            && held_calls(body).is_empty()
            && !code.contains("CodecChainPrevCarrierEntriesHeldWalk"),
        "a read of codec_chain_prev_carrier does not scan its chain by the list's walk:\n{code}"
    );
    let rule = chain_rule_read(&code, "CodecChainPrevCarrierEntriesHeldChain");
    for said in [
        "::read_inline(_r, _a[0], _a[1])",
        "<CodecChainPrevCarrierEntriesChain as ",
        "::follows(_e)",
        "::carry(_e, _a)",
    ] {
        assert!(
            rule.contains(said),
            "the rule held in place of codec_chain_prev_carrier does not say `{said}`:\n{rule}"
        );
    }

    // With no codec named, no walk, read or rule held in place is written.
    let none = ForgeCompileOptions {
        views: true,
        body_reads: sites,
        ..ForgeCompileOptions::default()
    };
    let code = rust_with("codec_chain_prev_carrier", &none);
    assert!(
        !code.contains("HeldWalk")
            && !code.contains("HeldChain")
            && !code.contains("read_into_in_place")
            && !code.contains("_inline"),
        "codec_chain_prev_carrier with no codec named writes a read held in place:\n{code}"
    );
}

/// A chain whose scan reads its rule as a type of its own is scanned where it is
/// read: by a walk held in place at a hot site, which reads each entry by its
/// form held in place, and by the entry's one walk at the entry point
/// (docs/adr/0140, docs/adr/0173 decision 4). The end flag of this one is of a
/// carrier its entry does not answer: a table names a carrier by its place among
/// the entry's fields, in a byte, and this one's is past the last such place. No
/// rule of its site walks it, so no name asks for its last entry to be read in
/// place (docs/adr/0225, D7).
///
/// Turns red where `generator.rs` hands `scan_walk` no held loop for such a
/// chain, or holds one at the entry point, or where `BodyReadSites::hot_sites`
/// counts its scan no hot site of its entry.
#[test]
fn a_chain_scanned_by_a_rule_of_its_own_type_is_scanned_held_in_place_at_a_hot_site() {
    const ENTRY: &str = "codec_gated_end_entry";
    const CODEC: &str = "codec_gated_end";
    let document = |name: &str, body: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">{body}
</scxml>"#
        )
    };
    let places = usize::from(u8::MAX) + 1;
    let named: String = (0..places)
        .map(|at| {
            format!(
                r#"
    <sce:field id="at_{at}" sce:type="uint8" sce:byte="{at}" sce:bit-size="8"/>"#
            )
        })
        .collect();
    let entry = document(
        ENTRY,
        &format!(
            r#"
  <datamodel>{named}
    <sce:flags id="tail" sce:type="uint8" sce:byte="{places}" sce:bit-size="8">
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
  </datamodel>"#
        ),
    );
    let parent = document(
        CODEC,
        &format!(
            r#"
  <sce:import src="{ENTRY}.scxml" kind="codec" as="{ENTRY}"/>
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="entries" type="{ENTRY}" sce:byte="1" max-depth="4"
                   terminate-on="entry-flag" entry-flag-name="Z"/>
  </datamodel>"#
        ),
    );
    let dir = tempfile::tempdir().expect("a scratch folder");
    for (name, text) in [(ENTRY, &entry), (CODEC, &parent)] {
        std::fs::write(dir.path().join(format!("{name}.scxml")), text)
            .unwrap_or_else(|e| panic!("write {name}: {e}"));
    }
    let path = dir.path().join(format!("{CODEC}.scxml"));
    let sites =
        sce_build::forge::body_reads::of_documents(&[path.display().to_string()], &[], |_| true);
    let options = hot_options(&sites, &[CODEC], true);
    let InlineDecode::Codecs(lists) = &options.inline_decode else {
        unreachable!("the options name the codecs of a set");
    };
    // The entry is its own view, so the scan of the chain reads it by its eager
    // read, beside the site of the chain's own eager read.
    assert_eq!(
        lists.sites_of(ENTRY),
        BodyReads { eager: 2, view: 0 },
        "the scan of the chain is no hot site of its entry"
    );
    let code = sce_build::compile_forge_with_imports(
        &parent,
        DocumentLabel::symmetric(CODEC),
        Language::Rust,
        dir.path(),
        &options,
    )
    .unwrap_or_else(|e| panic!("{CODEC} generates for Rust: {e}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<String>();
    let module = "super::codec_gated_end_entry::CodecGatedEndEntry";
    let (_, held) = held_view_body_read(CODEC, &code);
    let (_, body) = view_body_read(CODEC, &code);
    assert!(
        held.contains(&format!("::walk_chain::<{module}HeldWalk, "))
            && body.contains(&format!("::walk_chain::<{module}Walk, "))
            && !body.contains("HeldWalk"),
        "{CODEC} does not scan its chain by the walk of each site:\n{code}"
    );
    let refusal = sites
        .hot_codecs([CODEC])
        .and_then(|lists| sites.inline_chains(lists, ["codec_gated_end.entries"]))
        .expect_err("a chain no rule of its site walks is named");
    assert!(
        refusal
            .to_string()
            .contains("scans the chain by a rule of its own type"),
        "{refusal}"
    );
}

/// A codec is named by its document's stem or by an alias an import of the set
/// gives it, both the one codec; a name that is a stem of one codec and an
/// alias of another names two and is refused (docs/adr/0140).
#[test]
fn a_codec_is_named_by_its_stem_or_an_import_alias_and_a_name_of_two_is_refused() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let frame = aliased_set(tmp.path());
    let sites =
        sce_build::forge::body_reads::of_documents(&[frame.display().to_string()], &[], |_| false);

    // The alias names the one codec it is given to.
    let by_alias = sites
        .hot_codecs(["codec_x_body"])
        .unwrap_or_else(|e| panic!("codec_x_body names a codec of the set: {e}"));
    assert!(
        by_alias.named("body") && !by_alias.named("other"),
        "codec_x_body does not name the codec body alone"
    );
    let by_stem = sites
        .hot_codecs(["other"])
        .unwrap_or_else(|e| panic!("other is a codec of the set: {e}"));
    assert!(by_stem.named("other") && !by_stem.named("body"));
    // A codec given by its stem and by an alias is one codec.
    let both = sites
        .hot_codecs(["other", "codec_x_body"])
        .unwrap_or_else(|e| panic!("both name codecs of the set: {e}"));
    assert!(both.named("other") && both.named("body"));

    let refusal = sites
        .hot_codecs(["codec_x_body", "body"])
        .expect_err("a name of two codecs is refused");
    let ForgeError::Generate(boxed) = &refusal else {
        panic!("the refusal is not a generation error: {refusal:?}");
    };
    let GenerateError::CodegenInlineDecodeCodecAmbiguous { name, codecs, list } = boxed.as_ref()
    else {
        panic!("the refusal is not codegen/inline-decode-codec-ambiguous: {refusal:?}");
    };
    assert_eq!(name, "body");
    assert_eq!(codecs, &["body".to_string(), "other".to_string()]);
    assert_eq!(*list, BuildCodecList::HotRoots);
}

/// A frame that embeds the codec `body` under the alias `codec_x_body` and the
/// codec `other` under the alias `body`, written into `dir` with the two
/// codecs, and its path.
fn aliased_set(dir: &Path) -> PathBuf {
    let codec = |name: &str, datamodel: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" \
             sce:kind=\"codec\" sce:default-endian=\"big\" name=\"{name}\">\n{datamodel}</scxml>\n"
        )
    };
    let write = |name: &str, text: String| {
        let path = dir.join(format!("{name}.scxml"));
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
        path
    };
    write(
        "body",
        codec(
            "body",
            "  <datamodel>\n    <sce:field id=\"value\" sce:type=\"uint64\" sce:byte=\"0\" sce:bit-size=\"vle\"/>\n  </datamodel>\n",
        ),
    );
    write(
        "other",
        codec(
            "other",
            "  <datamodel>\n    <data id=\"n\" sce:type=\"uint8\" sce:byte=\"0\" sce:bit-size=\"8\"/>\n  </datamodel>\n",
        ),
    );
    write(
        "frame",
        codec(
            "frame",
            "  <sce:import src=\"body.scxml\" kind=\"codec\" as=\"codec_x_body\"/>\n  \
             <sce:import src=\"other.scxml\" kind=\"codec\" as=\"body\"/>\n  <datamodel>\n    \
             <sce:field id=\"tag\" sce:type=\"uint8\" sce:byte=\"0\" sce:bit-size=\"8\"/>\n    \
             <sce:embed id=\"first\" type=\"codec_x_body\" sce:byte=\"1\"/>\n    \
             <sce:embed id=\"second\" type=\"body\" sce:byte=\"2\"/>\n  </datamodel>\n",
        ),
    )
}

/// A name that is no codec of the set is refused, naming the set's codecs, so a
/// name misspelt cannot leave a hot read out of line unnoticed; a codec of the
/// set that no site reads is one a build can name (docs/adr/0139).
#[test]
fn a_name_that_is_no_codec_of_the_set_is_refused() {
    let sites = sites_of(&["codec_zenoh_oam.scxml"], false);
    let refusal = sites
        .hot_codecs(["codec_zenoh_ext_unit", "codec_zenoh_ext_untit"])
        .expect_err("a name of no codec of the set is refused");
    let ForgeError::Generate(boxed) = &refusal else {
        panic!("the refusal is not a generation error: {refusal:?}");
    };
    let GenerateError::CodegenInlineDecodeCodecNotInSet { codec, set, list } = boxed.as_ref()
    else {
        panic!("the refusal is not codegen/inline-decode-codec-not-in-set: {refusal:?}");
    };
    assert_eq!(codec, "codec_zenoh_ext_untit");
    assert_eq!(*list, BuildCodecList::HotRoots);
    for held in [
        "codec_zenoh_oam",
        "codec_zenoh_ext_entry",
        "codec_zenoh_ext_unit",
    ] {
        assert!(
            set.iter().any(|name| name == held),
            "the refusal does not name {held} among the set's codecs: {set:?}"
        );
    }

    // The frame is a codec of the set although no site of it reads its body.
    assert_eq!(sites.of("codec_zenoh_oam"), BodyReads::default());
    assert!(sites.holds("codec_zenoh_oam"));
    assert!(sites.hot_codecs(["codec_zenoh_oam"]).is_ok());

    // A document generated alone is a set of one that was not counted: it
    // holds no codec a build could name, and the refusal says so.
    let refusal = BodyReadSites::default()
        .hot_codecs(["codec_zenoh_oam"])
        .expect_err("a set that was not counted holds no codec");
    assert!(
        refusal.to_string().ends_with("it holds no codec"),
        "the refusal does not say the set holds no codec: {refusal}"
    );
}

/// The codecs a build keeps printed off its hot path are a list of the set's
/// codecs checked as its hot roots are, and a refusal names the list
/// (docs/adr/0180, D1). A codec is a table where it is neither in the hot
/// closure nor kept printed, and a list of hot roots that names no codec makes
/// no read hot, so every codec not kept printed is a table.
#[test]
fn a_build_names_the_codecs_it_keeps_printed_and_every_other_cold_codec_is_a_table() {
    let sites = sites_of(&["codec_zenoh_oam.scxml"], false);

    let lists = sites
        .build_lists(["codec_zenoh_ext_entry"], ["codec_zenoh_oam"])
        .unwrap_or_else(|e| panic!("both lists name codecs of the set: {e}"));
    assert!(lists.is_hot("codec_zenoh_ext_entry") && !lists.is_table("codec_zenoh_ext_entry"));
    assert!(lists.printed("codec_zenoh_oam") && !lists.is_table("codec_zenoh_oam"));
    assert!(!lists.is_hot("codec_zenoh_oam"));

    // No hot root and no codec kept printed: every codec of the set is a table.
    let none = sites
        .build_lists(core::iter::empty::<&str>(), core::iter::empty::<&str>())
        .unwrap_or_else(|e| panic!("two empty lists are a declaration: {e}"));
    for codec in [
        "codec_zenoh_oam",
        "codec_zenoh_ext_entry",
        "codec_zenoh_ext_unit",
    ] {
        assert!(
            none.is_table(codec),
            "{codec} is not a table with no list naming it"
        );
    }
    let forms = InlineDecode::Codecs(none).forms("codec_zenoh_oam", &sites);
    assert!(forms.table && forms.cold_fields && !forms.hot);

    let refusal = sites
        .build_lists(["codec_zenoh_oam"], ["codec_zenoh_ext_untit"])
        .expect_err("a codec kept printed that is no codec of the set is refused");
    let ForgeError::Generate(boxed) = &refusal else {
        panic!("the refusal is not a generation error: {refusal:?}");
    };
    let GenerateError::CodegenInlineDecodeCodecNotInSet { codec, list, .. } = boxed.as_ref() else {
        panic!("the refusal is not codegen/inline-decode-codec-not-in-set: {refusal:?}");
    };
    assert_eq!(codec, "codec_zenoh_ext_untit");
    assert_eq!(*list, BuildCodecList::Printed);
    assert!(
        refusal
            .to_string()
            .starts_with("the build names the codec 'codec_zenoh_ext_untit' to be kept printed off its hot path (--printed)"),
        "the refusal does not name the list it was given in: {refusal}"
    );
}

/// A codec states its layout where the build generates the tables of its cold
/// codecs and does not keep it printed (docs/adr/0180, D3): a hot codec states
/// one, so a table that holds it reads it as a row, though its own reads are
/// printed; a codec kept printed states none; a cold codec is a table and
/// states one; and a build that prints its cold codecs (`ColdCodecs::Printed`)
/// states no layout and makes no table. Only a build that names its hot roots
/// and generates tables states its profiles.
#[test]
fn a_codec_states_its_layout_where_its_build_makes_tables_and_does_not_keep_it_printed() {
    let sites = sites_of(&["codec_zenoh_oam.scxml"], false);
    let lists = sites
        .build_lists(["codec_zenoh_ext_entry"], ["codec_zenoh_oam"])
        .unwrap_or_else(|e| panic!("both lists name codecs of the set: {e}"));
    let decode = InlineDecode::Codecs(lists);

    let hot = decode.forms("codec_zenoh_ext_entry", &sites);
    assert!(hot.hot && hot.layouts && !hot.table, "{hot:?}");
    let kept = decode.forms("codec_zenoh_oam", &sites);
    assert!(!kept.layouts && !kept.table, "{kept:?}");
    // No hot root and no codec kept printed: every codec of the set is a table
    // and states its layout.
    let none = sites
        .build_lists(core::iter::empty::<&str>(), core::iter::empty::<&str>())
        .unwrap_or_else(|e| panic!("two empty lists are a declaration: {e}"));
    let cold = InlineDecode::Codecs(none).forms("codec_zenoh_ext_unit", &sites);
    assert!(cold.layouts && cold.table && !cold.hot, "{cold:?}");
    let tables = cold.with_cold_codecs(ColdCodecs::Tables);
    assert!(tables.layouts && tables.table, "{tables:?}");
    let printed = cold.with_cold_codecs(ColdCodecs::Printed);
    assert!(!printed.layouts && !printed.table, "{printed:?}");

    assert!(decode.states_layouts(ColdCodecs::Tables));
    assert!(!decode.states_layouts(ColdCodecs::Printed));
    for unnamed in [InlineDecode::None, InlineDecode::Every] {
        assert!(!unnamed.states_layouts(ColdCodecs::Tables));
        let forms = unnamed.forms("codec_zenoh_ext_unit", &sites);
        assert!(!forms.layouts && !forms.table, "{forms:?}");
    }
}

/// A view's decode answers the view its read builds, as one read of the frame:
/// no default of the view is made first and copied over.
#[test]
fn a_views_decode_answers_the_view_its_read_builds() {
    let options = ForgeCompileOptions {
        views: true,
        ..ForgeCompileOptions::default()
    };
    for name in ["codec_zenoh_ext_entry", "codec_zenoh_oam"] {
        let code = rust_with(name, &options);
        let decode = methods(&code, "decode")
            .into_iter()
            .map(|(_, body)| body)
            .find(|body| body.starts_with("    pub fn decode(cursor: &mut SceCursor<"))
            .unwrap_or_else(|| panic!("{name} has a view decode:\n{code}"));
        assert_eq!(
            statements(decode),
            ["cursor.read_frame(Self::read)"],
            "{name}'s view decode is more than the read of its frame:\n{decode}"
        );
    }
}

/// An eager codec built as a value decodes as its view does, answering the
/// value its read builds; one that reads into its destination decodes into a
/// default of itself, which its lists are built in.
#[test]
fn an_eager_decode_of_a_value_answers_the_value_its_read_builds() {
    let code = rust_with("codec_simple_frame", &ForgeCompileOptions::default());
    let decode = methods(&code, "decode")
        .into_iter()
        .map(|(_, body)| body)
        .next()
        .unwrap_or_else(|| panic!("codec_simple_frame has a decode:\n{code}"));
    let said = statements(decode);
    assert_eq!(
        said.len(),
        1,
        "codec_simple_frame's decode is more than the read of its frame:\n{decode}"
    );
    assert!(
        said[0].starts_with("cursor.read_frame(Self::read")
            || said[0].starts_with("cursor.read_frame(|cursor| Self::read(cursor"),
        "codec_simple_frame's decode does not answer the value its read builds:\n{decode}"
    );

    let code = rust_with("codec_zenoh_ext_entry", &ForgeCompileOptions::default());
    let decode = methods(&code, "decode")
        .into_iter()
        .map(|(_, body)| body)
        .next()
        .unwrap_or_else(|| panic!("codec_zenoh_ext_entry has a decode:\n{code}"));
    assert!(
        decode.contains("let mut _out = Self::default();"),
        "codec_zenoh_ext_entry's decode does not read into a destination:\n{decode}"
    );
}
