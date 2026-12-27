// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A view scans each `<sce:tlv-chain>` whose rule is a bit range of a carrier its
//! entry answers through the walk of its hook (`ChainHook::walk`), by one
//! routine of the runtime, `walk_chain_with`, where the hook names no walker of
//! its own, handed the rule of the chain's site (docs/adr/0225, D7): a constant
//! that holds the site its entries are shown at and the places, in the tables
//! of the chains of its codec or its set, of the chain's scan table, which says
//! how it ends, its depth, the bits of the entry's carrier that end it and the
//! carrier's place among the entry's fields (docs/adr/0173 decision 4), of what
//! the chain admits and of the runs of places its view keeps and notes the
//! entries by (D7, fifth amendment). The routine is generic over the walk, the hook and the admission
//! alone, so every chain of one entry read with one hook is one instance of it,
//! whatever its codec, and so is every chain that carries a value from one entry
//! to the next. A chain whose rule is no such range keeps its rule as a type,
//! read by `walk_chain`, and the rule says why. What the routines do, frame by frame,
//! is held by their unit tests in `backends/rust/forge-runtime/src/chain.rs`.

use crate::common;

use std::path::PathBuf;

use common::chain_site::number as site_number;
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

/// Every chain of one entry is walked through the view's hook at the entry's
/// one walk, each handed the rule of its own site, by value, and a keep of
/// nothing, which holds the inputs its first entry is read with: no chain's
/// scan is an instance at a rule of its own, and no rule is printed as a type
/// for it (docs/adr/0225, D7). The rule is a constant of the site and the place
/// of the chain's scan in the tables of its codec's chains, a codec generated
/// alone printing its own (D7, fifth amendment).
///
/// Turns red where `tlv_chain_decode_stmt` of `rust_view.rs` hands the walk
/// anything but the hook, the reader, the site's rule and the keep, or
/// `chain_site_rule_item` points the rule at another site or table.
#[test]
fn the_chains_of_one_entry_are_scanned_by_one_instance_of_the_routine() {
    let walk = "super::codec_zenoh_ext_entry::CodecZenohExtEntryWalk";
    for name in EXTENSIONS {
        let code = rust_of(name);
        let upper = name.to_uppercase();
        let tables = format!("{}Chains", camel(name));
        let call = format!(
            "{RUNTIME}Kept::new([]); let _count = \
             {RUNTIME}ChainHook::walk::<{walk}, _, 0>(_hook, cursor, \
             {upper}_EXTENSIONS_SITE_RULE, &mut _keep);"
        );
        assert!(
            code.contains(&call),
            "{name} does not walk its chain through its hook at the entry's walk:\n{code}"
        );
        let rule = format!(
            "const {upper}_EXTENSIONS_SITE_RULE: \
             {RUNTIME}ChainSiteRule<{RUNTIME}AdmitsEvery<{tables}>> = \
             {RUNTIME}ChainSiteRule::new({upper}_EXTENSIONS_SITE, {tables}::SCAN_"
        );
        assert!(
            code.contains(&rule) && code.contains(&format!(", {RUNTIME}AdmitsEvery::new());")),
            "{name} does not state the rule of its chain's site:\n{code}"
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
        // which the rule of the site holds by value: the number of the chain
        // among those of its set (docs/adr/0225, D7, sixteenth amendment).
        let site = format!(
            "pub const {upper}_EXTENSIONS_SITE: {RUNTIME}ChainSite = \
             {RUNTIME}ChainSite::new(0x{:08x});",
            site_number(name, "extensions")
        );
        assert!(
            code.contains(&site),
            "{name} does not name its chain's site as a public constant:\n{code}"
        );
        let table = format!(
            "impl {RUNTIME}ChainTables for {tables} {{ \
             const SCANS: &'static [{RUNTIME}ChainScanTable] = &[ \
             {RUNTIME}ChainScanTable::new( \
             {RUNTIME}ChainTable::new( {RUNTIME}ChainEnd::Flag, "
        );
        assert!(
            code.contains(&table),
            "{name} does not hold its chain's end in its scan table:\n{code}"
        );
        // The flag `Z` is bit 7 of the header, the entry's carrier at its first
        // place, and the chain carries nothing.
        let ranges = format!("{RUNTIME}Span::range(7, 1), &[], 0, ), 0, ), ];");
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
            "{RUNTIME}ChainHook::walk::<super::codec_tlv_entry::CodecTlvEntryWalk, _, 0>(_hook, \
             cursor, CODEC_TLV_CHAIN_BASIC_EXTENSIONS_SITE_RULE, &mut _keep)"
        ),
        format!(
            "{RUNTIME}ChainSiteRule::new(CODEC_TLV_CHAIN_BASIC_EXTENSIONS_SITE, \
             CodecTlvChainBasicChains::SCAN_"
        ),
        format!(
            "{RUNTIME}ChainTable::new( {RUNTIME}ChainEnd::Frame, Some(8), \
             {RUNTIME}Span::range(0, 0), &[], 0, ), 0, ), ];"
        ),
    ] {
        assert!(
            code.contains(&said),
            "codec_tlv_chain_basic does not scan its chain by its table as `{said}`:\n{code}"
        );
    }
}

/// A chain that carries a test of the entry before it to the next entry and
/// states no admission is scanned by its table and walked through its hook as
/// every other chain is, the inputs it carries in its keep, so it prints no
/// typed rule (docs/adr/0225, D7).
///
/// Turns red where `chain_scan_plan` of `rust_view.rs` keeps a typed rule for
/// a chain because it carries a value from one entry to the next.
#[test]
fn a_chain_that_carries_a_test_is_walked_through_its_hook_by_its_table() {
    for name in ["codec_chain_prev_carrier", "codec_chain_prev_gated"] {
        let code = rust_of(name);
        let upper = name.to_uppercase();
        assert!(
            code.contains(&format!(
                "{RUNTIME}ChainHook::walk::<{}EntriesWalk, _, 2>(_hook, cursor, \
                 {upper}_ENTRIES_SITE_RULE, &mut _keep)",
                camel(name)
            )) && !code.contains(&format!("{RUNTIME}walk_chain::<")),
            "{name}'s chain is not walked through its hook by its table:\n{code}"
        );
        assert!(
            !code.contains("reads this rule as a type"),
            "{name}'s chain keeps a typed rule:\n{code}"
        );
    }
    // The keep holds what the first entry is read with: 0 for the flag the
    // chain carries, and the parent's tag for every entry.
    let code = rust_of("codec_chain_prev_carrier");
    for said in [
        format!("{RUNTIME}Kept::new([0, head & 0x1])"),
        format!("{RUNTIME}Span::range(7, 1), &[], 2, ), 0, ), ];"),
    ] {
        assert!(
            code.contains(&said),
            "codec_chain_prev_carrier does not scan its chain as `{said}`:\n{code}"
        );
    }
}

/// The upper camel case of the snake case name `name`, as a view names the
/// walk of its list.
fn camel(name: &str) -> String {
    name.split('_')
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + letters.as_str())
                .unwrap_or_default()
        })
        .collect()
}

/// A chain that carries a test of the entry before it and states which entries
/// it admits is scanned by its table, judged by its admission, and handed each
/// entry the flag it carries by the walk of its own list, so it prints no typed
/// rule (docs/adr/0173 decisions 4 and 5).
#[test]
fn a_chain_that_carries_a_test_and_states_its_admission_is_scanned_by_its_table() {
    let code = rust_of("codec_admission_query");
    assert!(
        code.contains(&format!("{RUNTIME}ChainHook::walk::<"))
            && !code.contains(&format!("{RUNTIME}walk_chain::<")),
        "codec_admission_query's chain is not scanned by its table:\n{code}"
    );
    assert!(
        code.contains(&format!(
            "{RUNTIME}AdmitsReading::new(CodecAdmissionQueryChains::ADMIT_"
        )),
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
