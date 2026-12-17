// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A view scans each `<sce:tlv-chain>` whose rule is a bit range of a carrier its
//! entry answers by one routine of the runtime, `walk_chain_with`, handed the
//! chain's rule as data: a `static` scan table that says how it ends, its depth,
//! the bits of the entry's carrier that end it and the carrier's place among the
//! entry's fields (docs/adr/0173 decision 4), and beside it what the chain admits
//! and the site its entries are shown at (docs/adr/0225, D3).
//! The routine is generic over the walk and the hook alone, so every chain of
//! one entry read with one hook is one instance of it, whatever its codec. A
//! chain whose rule is no such range keeps its rule as a type, read by
//! `walk_chain`, and the rule says why. What the routines do, frame by frame,
//! is held by their unit tests in `backends/rust/forge-runtime/src/chain.rs`.

use std::path::PathBuf;

use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

fn resource_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .join("tests/forge/resources")
}

/// The Rust the codec `name` generates with its views, every file joined, its
/// whitespace read as one space so a statement is found however it is laid out.
fn rust_of(name: &str) -> String {
    let path = resource_dir().join(format!("{name}.scxml"));
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    let code = sce_build::compile_forge_with_imports(
        &source,
        DocumentLabel::symmetric(name),
        Language::Rust,
        &resource_dir(),
        &ForgeCompileOptions {
            views: true,
            ..ForgeCompileOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("{name} generates for Rust: {e}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n");
    code.split_whitespace().collect::<Vec<_>>().join(" ")
}

const RUNTIME: &str = "::sce_forge_runtime::codec::";

/// Frames whose chain of extensions is of one entry, each closed by the flag
/// `Z` of the entry's header.
const EXTENSIONS: [&str; 5] = [
    "codec_zenoh_msg_put",
    "codec_zenoh_msg_del",
    "codec_zenoh_oam",
    "codec_zenoh_err",
    "codec_zenoh_reply",
];

/// Every chain of one entry is scanned by the one routine at the entry's one
/// walk and the view's hook, each handed its own scan table: no chain's scan is
/// an instance at a rule of its own, and no rule is printed as a type for it.
#[test]
fn the_chains_of_one_entry_are_scanned_by_one_instance_of_the_routine() {
    let walk = "super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk";
    for name in EXTENSIONS {
        let code = rust_of(name);
        let upper = name.to_uppercase();
        let call = format!(
            "{RUNTIME}walk_chain_with::<{walk}, _, _, 0>(cursor, &{upper}_EXTENSIONS_SCAN, \
             {RUNTIME}AdmitsEvery, &{upper}_EXTENSIONS_SITE, _hook, \
             {RUNTIME}ChainScan {{ args: [] }}, {RUNTIME}Kept::nothing(), None)"
        );
        assert!(
            code.contains(&call),
            "{name} does not scan its chain by the one routine at the entry's walk:\n{code}"
        );
        for typed in [
            format!("{RUNTIME}walk_chain::<"),
            "ChainScanRule<".to_string(),
        ] {
            assert!(
                !code.contains(&typed),
                "{name} scans its chain by a rule of its own (`{typed}`):\n{code}"
            );
        }
        // docs/adr/0199, D6: the site is a public constant of the module,
        // which the scan is handed beside its table (docs/adr/0225).
        let site = format!(
            "pub const {upper}_EXTENSIONS_SITE: {RUNTIME}ChainSite = \
             {RUNTIME}ChainSite {{ codec: \"{name}\", field: \"extensions\" }};"
        );
        assert!(
            code.contains(&site),
            "{name} does not name its chain's site as a public constant:\n{code}"
        );
        let table = format!(
            "static {upper}_EXTENSIONS_SCAN: {RUNTIME}ChainScanTable = \
             {RUNTIME}ChainScanTable::new( \
             {RUNTIME}ChainTable::new( {RUNTIME}ChainEnd::Flag, "
        );
        assert!(
            code.contains(&table),
            "{name} does not hold its chain's end in its scan table:\n{code}"
        );
        // The flag `Z` is bit 7 of the header, the entry's carrier at its first
        // place, and the chain carries nothing.
        let ranges = format!("{RUNTIME}Span::range(7, 1), &[], 0, ), 0, );");
        assert!(
            code.contains(&ranges),
            "{name}'s scan table does not read its flag off the entry's header:\n{code}"
        );
    }
}

/// A chain that ends with its frame reads no carrier: its scan table says the
/// end and the depth, and a range of no bit.
#[test]
fn a_chain_that_ends_with_its_frame_is_scanned_by_its_table() {
    let code = rust_of("codec_tlv_chain_basic");
    for said in [
        format!(
            "{RUNTIME}walk_chain_with::<super::codec_tlv_entry::CodecTlvEntryWalk, _, _, 0>(cursor, \
             &CODEC_TLV_CHAIN_BASIC_EXTENSIONS_SCAN, {RUNTIME}AdmitsEvery, \
             &CODEC_TLV_CHAIN_BASIC_EXTENSIONS_SITE, _hook,"
        ),
        format!(
            "{RUNTIME}ChainTable::new( {RUNTIME}ChainEnd::Frame, Some(8), \
             {RUNTIME}Span::range(0, 0), &[], 0, ), 0, );"
        ),
    ] {
        assert!(
            code.contains(&said),
            "codec_tlv_chain_basic does not scan its chain by its table as `{said}`:\n{code}"
        );
    }
}

/// A chain that carries a test of the entry before it to the next entry keeps
/// its rule as a type, scanned by `walk_chain`, and the rule says why.
#[test]
fn a_chain_whose_rule_is_no_range_of_a_carrier_keeps_its_typed_rule_and_says_why() {
    for name in ["codec_chain_prev_carrier", "codec_chain_prev_gated"] {
        let code = rust_of(name);
        assert!(
            code.contains(&format!("{RUNTIME}walk_chain::<"))
                && !code.contains("walk_chain_with::<"),
            "{name}'s chain is not scanned by its rule as a type:\n{code}"
        );
        let why = "// The scan of `entries` reads this rule as a type and not as data: \
                   the chain carries a test of an entry's identifier to the next entry, \
                   which is no bit range of a carrier // (docs/adr/0173).";
        assert!(
            code.contains(why),
            "{name}'s typed rule does not say why its scan is no table:\n{code}"
        );
    }
}

/// A chain that carries a test of the entry before it and states which entries
/// it admits is scanned by its table, judged by its admission, and handed each
/// entry the flag it carries by the walk of its own list, so it prints no typed
/// rule (docs/adr/0173 decisions 4 and 5).
#[test]
fn a_chain_that_carries_a_test_and_states_its_admission_is_scanned_by_its_table() {
    let code = rust_of("codec_admission_query");
    assert!(
        code.contains(&format!("{RUNTIME}walk_chain_with::<"))
            && !code.contains(&format!("{RUNTIME}walk_chain::<")),
        "codec_admission_query's chain is not scanned by its table:\n{code}"
    );
    assert!(
        code.contains("CODEC_ADMISSION_QUERY_EXTS_ADMIT"),
        "codec_admission_query's scan states no admission:\n{code}"
    );
    assert!(
        !code.contains("reads this rule as a type"),
        "codec_admission_query's chain keeps a typed rule:\n{code}"
    );
}

/// An entry answers the number each of its unsigned flags carriers holds, by
/// its place among its fields, for every chain of it; an entry with no such
/// carrier answers none.
#[test]
fn an_entry_answers_its_carriers_to_every_chain_of_it() {
    let code = rust_of("codec_zenoh_ext_entry");
    for said in [
        format!("{RUNTIME}EntryCarriers for CodecZenohExtEntryView"),
        "fn carrier(&self, field: u8) -> u64 { match field { 0 => u64::from(self.header), _ => 0, } }"
            .to_string(),
    ] {
        assert!(
            code.contains(&said),
            "codec_zenoh_ext_entry does not answer its carrier as `{said}`:\n{code}"
        );
    }
    let code = rust_of("codec_tlv_entry");
    for said in [
        format!("{RUNTIME}EntryCarriers for CodecTlvEntryView"),
        "fn carrier(&self, _field: u8) -> u64 { 0 }".to_string(),
    ] {
        assert!(
            code.contains(&said),
            "codec_tlv_entry does not answer that it holds no carrier as `{said}`:\n{code}"
        );
    }
}
