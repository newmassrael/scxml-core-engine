// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust view shows each entry of every chain it reads to a hook, in its one
//! read (docs/adr/0130).
//!
//! Every view reads with `read_with(cursor, .., hook)`, `read` being that read
//! with `()`, and hands the hook to every body it reads: an arm, an embedded
//! body, a list's entry. A printed view no read of which reaches a chain shows
//! its hook nothing, so the two are one body the other way round: `read` reads
//! it, with `()`, and `read_with` is `read` whatever the hook (docs/adr/0195). A `<sce:tlv-chain>` scan shows the hook each entry
//! right after it is read, as the walk decoded it and at the site its rule
//! holds, named by the chain's codec and field (docs/adr/0171), and the
//! frame's reader keeps what the hook refuses. The hook a view's read takes is
//! bounded by the codec's hook trait, `{Codec}Hook<'f>`, which asks for a
//! `ChainHook` of each entry type the read reaches. What a hook sees, frame by
//! frame, is held by `forge_source_round_trip`'s `records` module.

use std::path::PathBuf;

use sce_build::forge::body_reads::ColdCodecs;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

fn resource_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .join("tests/forge/resources")
}

/// The Rust the codec `name` generates, with its views, every file joined.
fn rust_of(name: &str) -> String {
    rust_with(name, ColdCodecs::default())
}

/// [`rust_of`] with every codec no hot body reads printed, as `cold` says:
/// `ColdCodecs::Printed` prints each view, none of which is then read by its
/// table (docs/adr/0180, D1).
fn rust_with(name: &str, cold: ColdCodecs) -> String {
    let path = resource_dir().join(format!("{name}.scxml"));
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    sce_build::compile_forge_with_imports(
        &source,
        DocumentLabel::symmetric(name),
        Language::Rust,
        &resource_dir(),
        &ForgeCompileOptions {
            views: true,
            cold_codecs: cold,
            ..ForgeCompileOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("{name} generates for Rust: {e}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n")
}

/// The bodies of every method `name` the code declares, from its signature to
/// its closing brace.
fn bodies<'c>(code: &'c str, name: &str) -> Vec<&'c str> {
    let head = format!("    pub fn {name}");
    code.match_indices(&head)
        .filter(|(at, _)| {
            let after = &code[at + head.len()..];
            after.starts_with('(') || after.starts_with('<')
        })
        .map(|(at, _)| {
            let body = &code[at..];
            let end = body
                .find("\n    }\n")
                .unwrap_or_else(|| panic!("`{name}` closes"));
            &body[..end]
        })
        .collect()
}

/// A view's `read` is its `read_with` with the hook that admits every entry,
/// so the two are one read.
#[test]
fn a_views_read_is_its_hooked_read_with_unit() {
    for name in [
        "codec_zenoh_oam",
        "codec_tlv_chain_basic",
        "codec_zenoh_network_envelope",
    ] {
        let code = rust_of(name);
        let hooked = bodies(&code, "read_with");
        assert!(!hooked.is_empty(), "{name} has no read_with");
        let view_reads: Vec<&str> = bodies(&code, "read")
            .into_iter()
            .filter(|b| b.contains("Self::read_with("))
            .collect();
        assert!(
            !view_reads.is_empty(),
            "{name}'s view read does not forward to read_with"
        );
        for body in view_reads {
            assert!(
                body.contains(", &mut ())"),
                "{name}'s read hands read_with another hook than ():\n{body}"
            );
        }
    }
}

/// Every body a view reads is read with the view's hook: every read of a
/// view in a `read_with` is its `read_with`, called or handed over, so a chain
/// nested in an arm, an embedded body, a body a length bounds or a list's entry
/// is shown to the same hook.
#[test]
fn a_view_hands_its_hook_to_every_body_it_reads() {
    for name in [
        "codec_zenoh_oam",
        "codec_zenoh_network_envelope",
        "codec_zenoh_push",
        "codec_zenoh_decl_ext_keyexpr",
        "codec_present_if_length_from",
    ] {
        let code = rust_of(name);
        // A view no read of which reaches a chain reads its body in `read`, or
        // in `read_into` where it holds a body it reads where it stands, with
        // `()` as its hook (docs/adr/0195; docs/adr/0227, amendment of
        // 2026-12-13), and hands that on alike.
        let unhooked = ["read", "read_into"]
            .into_iter()
            .flat_map(|fun| bodies(&code, fun))
            .filter(|b| b.contains("let _hook = &mut ();"));
        let hooked = ["read_with", "read_into_with"]
            .into_iter()
            .flat_map(|fun| bodies(&code, fun));
        for body in hooked.chain(unhooked) {
            for (at, read) in body.match_indices("View::read") {
                let rest = &body[at + read.len()..];
                assert!(
                    rest.starts_with("_with") || rest.starts_with("_into_with"),
                    "{name} reads a body without its hook:\n{body}"
                );
            }
        }
    }
    // The envelope holds the OAM as an arm, and the keyexpr extension a body a
    // length bounds: each is read where it stands, with the hook.
    let envelope = rust_of("codec_zenoh_network_envelope");
    assert!(
        envelope.contains("CodecZenohOamView::read_into_with(cursor, _b, _hook)"),
        "the envelope's arm reads its body without the hook"
    );
    let bounded = rust_of("codec_zenoh_decl_ext_keyexpr");
    assert!(
        bounded.contains(
            "|_inner| CodecZenohDeclExtKeyexprInnerView::read_into_with(_inner, &mut _out.inner, \
             _hook)"
        ),
        "the body a length bounds is read without the hook:\n{bounded}"
    );
}

/// A chain's scan shows each entry to the hook right after it is read, named by
/// the codec that declares the chain and the chain's field. The scan is the
/// walk of the view's hook (`ChainHook::walk`), the runtime's `walk_chain_with`
/// where the hook names none of its own (docs/adr/0173), handed the rule of the
/// chain's site and the keep that holds the inputs; the site is a value the
/// rule of the site holds beside the place of the chain's rule as data in the
/// tables of its codec's chains, no part of it (docs/adr/0171, docs/adr/0225,
/// D7 and its fifth amendment). That it
/// shows each entry right after its read, before the next is read, as the walk
/// decoded it and at the rule's site, is held by its unit tests
/// (`chain::tests::a_scan_shows_each_entry_to_its_hook_as_it_is_read`,
/// `chain::tests::a_hook_keeps_each_entry_as_the_walk_decoded_it_with_its_bytes_at_the_rules_site`).
#[test]
fn a_chain_scan_shows_each_entry_to_the_hook_by_its_site() {
    let code = rust_of("codec_zenoh_oam");
    let flat = code.split_whitespace().collect::<Vec<_>>().join(" ");
    let scanned = "::sce_forge_runtime::codec::Kept::new([]); \
                   let _count = ::sce_forge_runtime::codec::ChainHook::walk::<\
                   super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk, _, 0>(_hook, cursor, \
                   CODEC_ZENOH_OAM_EXTENSIONS_SITE_RULE, &mut _keep);";
    assert!(
        flat.contains(scanned),
        "the OAM chain is not scanned with the view's hook and its inputs alone:\n{code}"
    );
    let site_rule = "const CODEC_ZENOH_OAM_EXTENSIONS_SITE_RULE: \
                     ::sce_forge_runtime::codec::ChainSiteRule<\
                     ::sce_forge_runtime::codec::AdmitsEvery<CodecZenohOamChains>> = \
                     ::sce_forge_runtime::codec::ChainSiteRule::new(&CODEC_ZENOH_OAM_EXTENSIONS_SITE, \
                     CodecZenohOamChains::SCAN_";
    assert!(
        flat.contains(site_rule)
            && flat.contains(", ::sce_forge_runtime::codec::AdmitsEvery::new());"),
        "the OAM chain's site states no rule of its own:\n{code}"
    );
    let rule = "impl ::sce_forge_runtime::codec::ChainTables for CodecZenohOamChains { \
                const SCANS: &'static [::sce_forge_runtime::codec::ChainScanTable] = &[ \
                ::sce_forge_runtime::codec::ChainScanTable::new( \
                ::sce_forge_runtime::codec::ChainTable::new(";
    assert!(
        flat.contains(rule),
        "the OAM chain's rule holds more than how the chain ends:\n{code}"
    );
    assert!(
        !flat.contains("ChainScanRule<"),
        "the OAM chain's scan reads a rule as a type:\n{code}"
    );
    // The walk with a hook hands the entry the hook it is given, the scan's
    // while the scan reads it; it names no hook of the view's own.
    let hooked: Vec<(usize, &str)> = code
        .match_indices("fn read_into_with(_r: &mut SceReader<'f>")
        .collect();
    assert!(
        !hooked.is_empty(),
        "the OAM view has no walk with a hook:\n{code}"
    );
    for walk in hooked {
        let body = &code[walk.0..];
        let body = &body[..body.find("\n    }\n").expect("the walk's read closes")];
        assert!(
            !body.contains("_hook") && body.contains(", _h)"),
            "a walk reads its entry with another hook than the one it is handed:\n{body}"
        );
    }
    // A walk of the list reads each entry with `()`, so it shows no entry again.
    let plain: Vec<(usize, &str)> = code
        .match_indices("fn read<'b>(_r: &mut SceReader<'b>")
        .collect();
    assert!(!plain.is_empty(), "the OAM view has no walk:\n{code}");
    for walk in plain {
        let body = &code[walk.0..];
        let body = &body[..body.find("\n    }\n").expect("the walk's read closes")];
        assert!(
            body.contains(", &mut ())") && !body.contains("_h)"),
            "a walk of a list reads its entry with another hook than ():\n{body}"
        );
    }
    // The walk with a hook is one for every hook the entry's hook trait is: the
    // OAM's own walk, which a list of OAM entries reads by, in the OAM's module,
    // and the walk of the chain's entry in the entry's own module.
    assert!(
        flat.contains(
            "impl<'f, H: CodecZenohOamHook<'f>> \
             ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecZenohOamWalk {"
        ),
        "the OAM's walk with a hook is not bounded by the OAM's hook trait:\n{code}"
    );
    let entry = rust_of("codec_zenoh_ext_entry");
    let entry_flat = entry.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        entry_flat.contains(
            "impl<'f, H: CodecZenohExtEntryHook<'f>> \
             ::sce_forge_runtime::codec::ListWalkWith<'f, H, 0> for CodecZenohExtEntryWalk {"
        ),
        "the entry's walk with a hook is not bounded by the entry's hook trait:\n{entry}"
    );
}

/// The line of `code` that starts with `head`.
fn line_of<'c>(code: &'c str, head: &str) -> &'c str {
    code.lines()
        .find(|l| l.starts_with(head))
        .unwrap_or_else(|| panic!("no line starts with `{head}`:\n{code}"))
}

/// The bounds of the hook trait of `codec`, as its declaration lists them, and
/// that its one impl, for every type, asks for the same.
///
/// The trait's items are how it answers the view's table for the entries the
/// table shows (`show_table_entry`, docs/adr/0180, D4) and for the bodies of
/// the known identities of the entries the table admitted (`read_table_body`,
/// docs/adr/0225, D7, amendment of 2026-12-20), each hidden and with a body of
/// its own, so the trait asks a hook for its bounds alone and the impl for
/// every type that is them is one. What a chain admits is judged by the set
/// its reader carries, so the trait answers nothing of it (docs/adr/0229, D2).
fn hook_bounds<'c>(code: &'c str, codec: &str) -> Vec<&'c str> {
    let head = format!("pub trait {codec}Hook<'f>");
    let declared = line_of(code, &head);
    let bounds = declared[head.len()..]
        .strip_suffix(" {")
        .unwrap_or_else(|| panic!("{codec}Hook is not declared with a body:\n{declared}"));
    let items: Vec<&str> = code
        .lines()
        .skip_while(|l| *l != declared)
        .skip(1)
        .take_while(|l| *l != "}")
        .collect();
    // An item's head is indented once; a line that closes one there with `;`
    // is an item a hook would have to give.
    let heads: Vec<&str> = items
        .iter()
        .filter_map(|l| l.strip_prefix("    "))
        .filter(|l| !l.starts_with(' ') && !l.starts_with("///"))
        .collect();
    assert!(
        heads.iter().all(|l| !l.ends_with(';')),
        "{codec}Hook asks a hook for an item of its own:\n{}",
        items.join("\n")
    );
    let named: Vec<&str> = heads
        .iter()
        .filter_map(|l| l.strip_prefix("fn "))
        .map(|l| &l[..l.find('(').unwrap_or(l.len())])
        .collect();
    assert_eq!(
        named,
        ["show_table_entry", "read_table_body"],
        "{codec}Hook declares other items than its table's answers:\n{}",
        items.join("\n")
    );
    assert_eq!(
        heads.iter().filter(|l| **l == "#[doc(hidden)]").count(),
        2,
        "{codec}Hook does not hide its table's answers:\n{}",
        items.join("\n")
    );
    let impl_head = format!("impl<'f, H: ?Sized> {codec}Hook<'f> for H");
    let implemented = line_of(code, &impl_head);
    match bounds.strip_prefix(": ") {
        Some(bounds) => {
            assert_eq!(
                implemented,
                format!("{impl_head} where H: {bounds} {{}}"),
                "{codec}Hook is not implemented for every type that is its bounds"
            );
            bounds.split(" + ").collect()
        }
        None => {
            assert_eq!(bounds, "", "{codec}Hook is malformed:\n{declared}");
            assert_eq!(implemented, format!("{impl_head} {{}}"));
            Vec::new()
        }
    }
}

/// A codec's hook trait asks for a `ChainHook` of the entry of each chain of
/// its own, as the walk decodes it, and for the hook trait of each codec its
/// read hands the hook to, each once (docs/adr/0171). The view's read and
/// decode with a hook are bounded by it, so a hook of an entry type the read
/// does not reach is no hook of the read, and `()` is one of every read.
#[test]
fn a_codecs_hook_trait_asks_for_each_chain_its_read_reaches() {
    let code = rust_of("codec_zenoh_oam");
    let oam = hook_bounds(&code, "CodecZenohOam");
    let chain = oam
        .iter()
        .position(|b| {
            b.starts_with(
                "::sce_forge_runtime::codec::ChainHook<'f, \
                 super::codec_zenoh_ext_entry::CodecZenohExtEntryView",
            )
        })
        .unwrap_or_else(|| panic!("the OAM hook asks for no hook of its chain's entry: {oam:?}"));
    assert_eq!(
        chain, 0,
        "the OAM chain's own entry is not asked for first: {oam:?}"
    );
    for child in [
        "super::codec_zenoh_ext_entry::CodecZenohExtEntryHook<'f>",
        "super::codec_zenoh_ext_unit::CodecZenohExtUnitHook<'f>",
        "super::codec_zenoh_ext_zint::CodecZenohExtZintHook<'f>",
        "super::codec_zenoh_ext_zbuf::CodecZenohExtZbufHook<'f>",
    ] {
        assert_eq!(
            oam.iter().filter(|b| **b == child).count(),
            1,
            "the OAM hook does not ask for {child} once: {oam:?}"
        );
    }
    // The unit arm is the default too, and is asked for once.
    assert_eq!(
        oam.len(),
        5,
        "the OAM hook asks for more than it reads: {oam:?}"
    );
    // A codec that reads no chain and no other codec asks for nothing; its
    // trait is printed in its own module.
    let unit = rust_of("codec_zenoh_ext_unit");
    assert!(hook_bounds(&unit, "CodecZenohExtUnit").is_empty());
    // The view's read and decode with a hook ask for the trait.
    for read in [
        "pub fn read_with<H: CodecZenohOamHook<'a>>(cursor: &mut SceReader<'a>",
        "pub fn decode_with<H: CodecZenohOamHook<'a>>(cursor: &mut SceCursor<'a>",
    ] {
        assert!(
            code.contains(read),
            "the OAM view's read does not ask for its hook trait: {read}"
        );
    }

    // A codec that holds the OAM as an arm, and no chain of its own, asks for
    // the OAM's hook trait, through which the OAM's chain is asked for, and
    // for each other arm's, once though the OAM is its default arm too.
    let code = rust_of("codec_zenoh_network_envelope");
    let envelope = hook_bounds(&code, "CodecZenohNetworkEnvelope");
    assert_eq!(
        envelope,
        [
            "super::codec_zenoh_interest::CodecZenohInterestHook<'f>",
            "super::codec_zenoh_response_final::CodecZenohResponseFinalHook<'f>",
            "super::codec_zenoh_response::CodecZenohResponseHook<'f>",
            "super::codec_zenoh_request::CodecZenohRequestHook<'f>",
            "super::codec_zenoh_push::CodecZenohPushHook<'f>",
            "super::codec_zenoh_declare::CodecZenohDeclareHook<'f>",
            "super::codec_zenoh_oam::CodecZenohOamHook<'f>",
        ],
        "the envelope's hook trait is not its arms' hook traits"
    );
}

/// A printed view no read of which reaches a chain shows its hook nothing, so
/// its body is one function, `read`, which reads each body it holds with `()`,
/// and its `read_with`, the name every view reads with a hook, is that read
/// whatever the hook (docs/adr/0195): the entry of a chain, read with the
/// consumer's hook by the chain's scan and with `()` by every walk of the list,
/// is one body. A view whose read reaches a chain, its own or one a body it
/// holds reaches, reads its body with its hook, and its `read` is that read
/// with `()`. A view that holds a body reads it in its read into place, its
/// one body (docs/adr/0227, amendment of 2026-12-13).
#[test]
fn a_view_whose_read_reaches_no_chain_reads_one_body_whatever_its_hook() {
    // The entry of the OAM's chain: a variant whose arms hold no chain. It holds
    // a body, an arm, so its one body is its read into place (docs/adr/0227,
    // amendment of 2026-12-13), with `()` for its hook.
    let entry = rust_with("codec_zenoh_ext_entry", ColdCodecs::Printed);
    let unhooked: Vec<&str> = ["read", "read_into"]
        .into_iter()
        .flat_map(|fun| bodies(&entry, fun))
        .filter(|b| b.contains("let _hook = &mut ();"))
        .collect();
    assert_eq!(
        unhooked.len(),
        1,
        "the entry's view does not read its body in one read with `()`:\n{entry}"
    );
    assert!(
        unhooked[0].contains("View::read_into_with(cursor, _b") && unhooked[0].contains(", _hook)"),
        "the entry's read does not read its arms with the `()` it holds:\n{}",
        unhooked[0]
    );
    let hooked = bodies(&entry, "read_with");
    assert!(
        !hooked.is_empty(),
        "the entry's view has no read_with:\n{entry}"
    );
    for body in hooked {
        let lines: Vec<&str> = body.lines().skip(1).map(str::trim).collect();
        assert_eq!(
            lines,
            ["Self::read(cursor)"],
            "the entry's read with a hook is not its read:\n{body}"
        );
    }

    // The OAM reads a chain of its own, and the envelope one through the OAM,
    // its arm: each reads its body with a hook, in `read_into_with` since each
    // holds a body, an arm (docs/adr/0227, amendment of 2026-12-13), and its
    // `read` hands its read with a hook `()`.
    for (name, reads) in [
        ("codec_zenoh_oam", "ChainHook::walk::<"),
        (
            "codec_zenoh_network_envelope",
            "CodecZenohOamView::read_into_with(cursor, _b, _hook)",
        ),
    ] {
        let code = rust_with(name, ColdCodecs::Printed);
        assert!(
            bodies(&code, "read")
                .iter()
                .any(|b| b.contains("Self::read_with(cursor, &mut ())")),
            "{name}, whose read reaches a chain, has no read that hands its read with a \
             hook `()`:\n{code}"
        );
        assert!(
            bodies(&code, "read_into_with")
                .iter()
                .any(|b| b.contains("_hook: &mut H) {") && b.contains(reads)),
            "{name} does not read its body in its read into place with a hook \
             (`{reads}`):\n{code}"
        );
    }
}
