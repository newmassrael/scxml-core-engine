// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust codec reads each `<sce:tlv-chain>` by one routine of the runtime,
//! instantiated at the chain's rule (docs/adr/0136).
//!
//! The codec declares the rule as a marker type of its own, whose constants and
//! functions say what the chain is (how an entry is read with its inputs, where
//! the chain ends, what it carries, which kinds the gates ask for). The eager
//! decode hands `read_chain_into` the list it fills and the inputs its first
//! entry is read with, and prints no loop of its own; a view hands `walk_chain`
//! its walk, its hook and its keep, or walks the chain through its hook
//! (`ChainHook::walk`) by its walk, the rule of the chain's site, whose rule is
//! data where every part of it is a range of a carrier its entry answers
//! (docs/adr/0173; docs/adr/0225, D7), and its keep, which
//! `a_chain_is_scanned_by_one_routine_over_its_rule_as_data.rs` holds. No part of a rule reaches a routine as a function
//! pointer, so a bare-metal image's call graph has the callee of every call.
//! What the routines do, frame by frame, is held by their unit tests in
//! `backends/rust/forge-runtime/src/chain.rs` and by the round trips the
//! conformance crate runs over the goldens.
//!
//! Where the function a parent reads a codec's body through is kept out of line
//! is the set's to say (docs/adr/0137), and is held by
//! `a_body_read_is_out_of_line_where_its_set_reads_it_twice.rs`.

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

/// The Rust the codec `name` generates under `options`, every file joined.
fn rust_with(name: &str, options: &ForgeCompileOptions) -> String {
    let path = resource_dir().join(format!("{name}.scxml"));
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    rust_of_source(name, &source, options)
}

/// The Rust the codec `name` written as `source` generates under `options`, its
/// imports read from the resources, every file joined.
fn rust_of_source(name: &str, source: &str, options: &ForgeCompileOptions) -> String {
    sce_build::compile_forge_with_imports(
        source,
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

/// The Rust the codec `name` generates with its views.
fn rust_of(name: &str) -> String {
    rust_with(
        name,
        &ForgeCompileOptions {
            views: true,
            ..ForgeCompileOptions::default()
        },
    )
}

/// A codec that embeds `codec_tlv_entry` and reads a chain of it after: the
/// embedded body is held as its view, and the chain reads by the walk of the
/// entry's module.
const EMBEDDED_AND_CHAINED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_tlv_entry_held">
  <sce:import src="codec_tlv_entry.scxml" kind="codec" as="codec_tlv_entry"/>
  <datamodel>
    <sce:field id="header_flags" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="first" type="codec_tlv_entry" sce:byte="1"/>
    <sce:tlv-chain id="rest" type="codec_tlv_entry" sce:byte="2" max-depth="8"/>
  </datamodel>
</scxml>"#;

/// How many times `code` imports the view of the codec `module` as `view`.
fn view_imports(code: &str, module: &str, view: &str) -> usize {
    let import = format!("use super::{module}::{view};");
    code.lines().filter(|line| line.trim() == import).count()
}

/// A view imports exactly the views its code names: a chain that reads by the
/// walk of its entry's module names that walk by its path and its entry's view
/// nowhere, so a codec whose only use of an imported codec is such a chain
/// imports no view of it, and one that embeds the codec imports its view once.
#[test]
fn a_view_imports_the_view_of_a_codec_it_embeds_and_not_of_one_it_only_chains() {
    let code = rust_of("codec_tlv_chain_basic");
    assert!(
        code.contains("pub type CodecTlvChainBasicExtensionsWalk = super::codec_tlv_entry::CodecTlvEntryWalk;"),
        "codec_tlv_chain_basic's chain does not read by its entry's walk:\n{code}"
    );
    assert_eq!(
        view_imports(&code, "codec_tlv_entry", "CodecTlvEntryView"),
        0,
        "codec_tlv_chain_basic imports the view of an entry it only chains:\n{code}"
    );

    let code = rust_of_source(
        "codec_tlv_entry_held",
        EMBEDDED_AND_CHAINED,
        &ForgeCompileOptions {
            views: true,
            ..ForgeCompileOptions::default()
        },
    );
    assert_eq!(
        view_imports(&code, "codec_tlv_entry", "CodecTlvEntryView"),
        1,
        "a codec that embeds codec_tlv_entry does not import its view once:\n{code}"
    );

    // The frame's message embeds its timestamp and chains its extensions.
    let code = rust_of("codec_zenoh_msg_put");
    assert_eq!(
        view_imports(&code, "codec_zenoh_timestamp", "CodecZenohTimestampView"),
        1,
        "codec_zenoh_msg_put does not import the view of the body it embeds:\n{code}"
    );
    assert_eq!(
        view_imports(&code, "codec_zenoh_ext_entry", "CodecZenohExtEntryView"),
        0,
        "codec_zenoh_msg_put imports the view of an entry it only chains:\n{code}"
    );
}

/// Whether `code` names `name` bare: a whole word, no field or path segment,
/// outside a comment and a use line.
fn names_bare(code: &str, name: &str) -> bool {
    let in_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    code.lines()
        .map(str::trim_start)
        .filter(|line| !line.starts_with("//") && !line.starts_with("use "))
        .any(|line| {
            let bytes = line.as_bytes();
            line.match_indices(name).any(|(at, _)| {
                let before = at.checked_sub(1).map(|i| bytes[i]);
                let after = bytes.get(at + name.len()).copied();
                !before.is_some_and(|b| in_word(b) || b == b'.' || b == b':')
                    && !after.is_some_and(in_word)
            })
        })
}

/// The names each `use` line of `code` brings in, by the line.
fn used_names(code: &str) -> Vec<(String, String)> {
    code.lines()
        .map(str::trim)
        .filter_map(|line| {
            line.strip_prefix("use ")?
                .strip_suffix(';')
                .map(|p| (line, p))
        })
        .flat_map(|(line, path)| {
            let names: Vec<String> = match path.split_once("::{") {
                Some((_, list)) => list
                    .trim_end_matches('}')
                    .split(',')
                    .map(|name| name.trim().to_string())
                    .filter(|name| !name.is_empty())
                    .collect(),
                None => path
                    .rsplit("::")
                    .next()
                    .map(str::to_string)
                    .into_iter()
                    .collect(),
            };
            names.into_iter().map(move |name| (line.to_string(), name))
        })
        .collect()
}

/// A unit imports only what its code names, whichever forms the build prints:
/// a view its table reads prints no read of its lists, so a unit of the build
/// that reads every codec by its table imports neither the runtime's list nor
/// the view of an entry its rows name by path (docs/adr/0180, D8), and a build
/// that prints every codec imports what its reads name. An unused import is
/// refused under `-D warnings`.
#[test]
fn a_unit_imports_only_what_its_code_names_in_either_form() {
    for name in [
        "codec_chain_admit",
        "codec_chain_depth_plain",
        "codec_declared_bounds",
        "codec_declared_bounds_to_end",
        "codec_repeat_basic",
        "codec_until_eof_basic",
        "codec_variant_tag_except_chain",
        "codec_zenoh_ext_envelope",
    ] {
        let document = resource_dir()
            .join(format!("{name}.scxml"))
            .display()
            .to_string();
        let sites = BodyReadSites::of_documents(&[document], &[], |_| true);
        let none_hot = sites
            .hot_codecs(core::iter::empty::<&str>())
            .unwrap_or_else(|e| panic!("a list that names no codec is a list: {e}"));
        for cold_codecs in [ColdCodecs::Tables, ColdCodecs::Printed] {
            let options = ForgeCompileOptions {
                views: true,
                inline_decode: InlineDecode::Codecs(none_hot.clone()),
                body_reads: sites.clone(),
                cold_codecs,
                ..ForgeCompileOptions::default()
            };
            let code = rust_with(name, &options);
            for (line, used) in used_names(&code) {
                assert!(
                    names_bare(&code, &used),
                    "{name} ({cold_codecs:?}) imports `{used}` by `{line}` and names it nowhere:\n{code}"
                );
            }
        }
    }
}

/// A chain that carries a value from one entry to the next reads by a walk of
/// its own, which reads each entry by its view, so its codec imports that view.
#[test]
fn a_chain_with_a_walk_of_its_own_imports_its_entrys_view() {
    let code = rust_of("codec_chain_prev_carrier");
    assert!(
        code.contains("pub struct CodecChainPrevCarrierEntriesWalk;"),
        "codec_chain_prev_carrier's chain has no walk of its own:\n{code}"
    );
    assert_eq!(
        view_imports(&code, "codec_chain_prev_entry", "CodecChainPrevEntryView"),
        1,
        "codec_chain_prev_carrier does not import the view its walk reads by:\n{code}"
    );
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

/// The eager decode of `code`: the one `read_into` that reads the frame, not
/// one that forwards to its `read`, and not a view's, which is shown a hook
/// and reads into the place its caller names (docs/adr/0227).
fn eager_read<'c>(name: &str, code: &'c str) -> &'c str {
    bodies(code, "read_into")
        .into_iter()
        .find(|body| !body.contains("*_out = Self::read(") && !body.contains("_hook"))
        .unwrap_or_else(|| panic!("{name} has an eager read_into"))
}

/// The view's read of `code` with a hook, the body that reads the frame: its
/// `read_into_with` where the view is read where its place stands, as one that
/// keeps an entry of a chain is, and its `read_with` where it is read as a value
/// (docs/adr/0227, amendments of 2026-12-13 and 2026-12-22). The other of the
/// two is held to be that read and nothing beside it, so a read that both
/// forwards and scans is refused here.
fn view_read<'c>(name: &str, code: &'c str) -> &'c str {
    let hooked = |fun: &str, signed: &str| {
        bodies(code, fun)
            .into_iter()
            .find(|body| body.contains(signed))
            .unwrap_or_else(|| panic!("{name} has a view {fun}"))
    };
    let value = hooked("read_with", "_hook: &mut H) -> Self {");
    let place = hooked("read_into_with", "_hook: &mut H) {");
    let (read, forward, opens, closes) = if value.contains("Self::read_into_with(") {
        (
            place,
            value,
            "let mut _out = Self::default(); Self::read_into_with(cursor, &mut _out",
            ", _hook); _out",
        )
    } else {
        (value, place, "*_out = Self::read_with(cursor", ", _hook);")
    };
    let forwarded = flat(forward);
    // What the forward hands on between the two is the view's inputs, which
    // hold no statement of their own.
    let inputs = forwarded
        .split_once("{ ")
        .and_then(|(_, said)| said.strip_prefix(opens))
        .and_then(|rest| rest.strip_suffix(closes));
    assert!(
        inputs.is_some_and(|inputs| !inputs.contains([';', '{'])),
        "{name}'s view has a read that is not its one body handed on:\n{forward}"
    );
    read
}

/// `body` with its whitespace read as one space, so a statement is found however
/// it is laid out.
fn flat(body: &str) -> String {
    body.split_whitespace().collect::<Vec<_>>().join(" ")
}

const RUNTIME: &str = "::sce_forge_runtime::codec::";

/// Codecs with one chain read in its own field: one to the end of its frame at
/// a depth, one closed by an entry flag that carries a value to the next entry
/// and hands it its parent's flag, the same chain gated, and a frame's chain of
/// extensions closed by an entry flag.
const ONE_CHAIN: [&str; 4] = [
    "codec_tlv_chain_basic",
    "codec_chain_prev_carrier",
    "codec_chain_prev_gated",
    "codec_zenoh_ext_envelope",
];

/// The eager decode of a chain is one call of the runtime's `read_chain_into`
/// inside its list's fill: no loop, no read of an entry, no `push_keeping` and
/// no guard of its own.
#[test]
fn an_eager_chain_is_read_by_one_call_of_the_runtime_and_no_loop_of_its_own() {
    for name in ONE_CHAIN {
        let code = rust_of(name);
        let body = eager_read(name, &code);
        let call = format!("{RUNTIME}read_chain_into::<");
        assert_eq!(
            body.matches(&call).count(),
            1,
            "{name} does not read its chain by one call of the runtime:\n{body}"
        );
        for printed in [
            "loop {",
            "for _ in 0..",
            "push_keeping",
            "_more",
            "let _entry",
            "if cursor.failed() { break; }",
            "CodecError::TooManyElements",
        ] {
            assert!(
                !body.contains(printed),
                "{name} prints the chain's loop (`{printed}`):\n{body}"
            );
        }
    }
}

/// What a chain is reaches the routine as its rule, a type the codec declares:
/// where the chain ends and its depth, the entry's read handed its inputs by
/// position, the flag that ends it and what it carries to the next entry,
/// rewritten by the test the loop made. The call hands the routine the rule by
/// name and the inputs the first entry starts with.
#[test]
fn a_chain_hands_the_routine_its_rule() {
    let code = rust_of("codec_chain_prev_carrier");
    let body = flat(eager_read("codec_chain_prev_carrier", &code));
    let call = format!(
        "{RUNTIME}read_chain_into::<CodecChainPrevCarrierEntriesChain, _, 2>(cursor, _vec, [0, head & 0x1], &mut [])"
    );
    assert!(
        body.contains(&call),
        "codec_chain_prev_carrier does not hand the routine its rule:\n{body}"
    );
    let all = flat(&code);
    for said in [
        "pub struct CodecChainPrevCarrierEntriesChain;".to_string(),
        format!(
            "impl {RUNTIME}ChainEnds for CodecChainPrevCarrierEntriesChain {{ \
             const END: {RUNTIME}ChainEnd = {RUNTIME}ChainEnd::Flag; \
             const DEPTH: Option<u32> = Some(4); }}"
        ),
        format!(
            "impl<'f> {RUNTIME}ChainRule<'f, CodecChainPrevEntry, 2> for CodecChainPrevCarrierEntriesChain {{ \
             type Kinds = {RUNTIME}NoKinds; \
             #[inline] \
             fn read(_r: &mut SceReader<'f>, _a: &[u8; 2]) -> CodecChainPrevEntry {{ \
             CodecChainPrevEntry::read(_r, _a[0], _a[1]) }} \
             fn follows(_e: &CodecChainPrevEntry) -> bool {{ _e.z() }} \
             fn carry(_e: &CodecChainPrevEntry, _a: &mut [u8; 2]) {{ \
             _a[0] = u8::from(u64::from(_e.ext_id()) == 4u64); }} }}"
        ),
    ] {
        assert!(
            all.contains(&said),
            "codec_chain_prev_carrier does not declare its chain's rule as `{said}`:\n{code}"
        );
    }
    // An entry at the holder's profile is read by one rule for every profile;
    // a chain that ends with its frame and carries nothing declares no flag and
    // no carry.
    let code = rust_of("codec_tlv_chain_basic");
    let body = flat(eager_read("codec_tlv_chain_basic", &code));
    let call = format!(
        "{RUNTIME}read_chain_into::<CodecTlvChainBasicExtensionsChain, _, 0>(cursor, _vec, [], &mut [])"
    );
    assert!(
        body.contains(&call),
        "codec_tlv_chain_basic does not hand the routine its rule:\n{body}"
    );
    let all = flat(&code);
    for said in [
        format!(
            "impl {RUNTIME}ChainEnds for CodecTlvChainBasicExtensionsChain {{ \
             const END: {RUNTIME}ChainEnd = {RUNTIME}ChainEnd::Frame; \
             const DEPTH: Option<u32> = Some(8); }}"
        ),
        format!(
            "impl<'f, S: CodecTlvChainBasicFrom<'f>> {RUNTIME}ChainRule<'f, CodecTlvEntryOwned<S>, 0> \
             for CodecTlvChainBasicExtensionsChain {{ \
             type Kinds = {RUNTIME}NoKinds; \
             #[inline] \
             fn read(_r: &mut SceReader<'f>, _a: &[u8; 0]) -> CodecTlvEntryOwned<S> {{ \
             CodecTlvEntryOwned::<S>::read(_r) }} }}"
        ),
    ] {
        assert!(
            all.contains(&said),
            "codec_tlv_chain_basic does not declare its chain's rule as `{said}`:\n{code}"
        );
    }
}

/// The call of the routine `routine` in `body`: from its name to the
/// parenthesis that closes its arguments.
fn call_of<'b>(body: &'b str, routine: &str) -> &'b str {
    let at = body
        .find(routine)
        .unwrap_or_else(|| panic!("`{routine}` is called:\n{body}"));
    let open = at
        + body[at..]
            .find('(')
            .unwrap_or_else(|| panic!("`{routine}` has arguments:\n{body}"));
    let mut depth = 0usize;
    for (offset, c) in body[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &body[at..=open + offset];
                }
            }
            _ => {}
        }
    }
    panic!("`{routine}`'s arguments close:\n{body}")
}

/// The routine a view's read scans its chain by: the walk of its hook
/// (`ChainHook::walk`) where the chain's rule is data (docs/adr/0173;
/// docs/adr/0225, D7), `walk_chain` where it is a type.
fn scan_routine(body: &str) -> &'static str {
    if body.contains("ChainHook::walk::<") {
        "ChainHook::walk::<"
    } else {
        "walk_chain::<"
    }
}

/// No part of a chain's rule reaches a routine as a function: the call hands
/// the routine no closure and no function, and the code holds no function
/// pointer, so every call the routine makes has its callee, which the stack
/// bound of a bare-metal image follows (docs/adr/0136). A rule read as data is
/// a `static` of numbers and names (docs/adr/0173).
#[test]
fn a_chain_hands_the_routine_no_function_as_data() {
    for name in ONE_CHAIN.into_iter().chain(["codec_chain_has_tagged"]) {
        let code = rust_of(name);
        let view = view_read(name, &code);
        for (form, body, routine) in [
            ("eager read", eager_read(name, &code), "read_chain_into::<"),
            ("view read", view, scan_routine(view)),
        ] {
            let call = call_of(body, routine);
            for printed in ["|", "fn(", "ChainEnd::"] {
                assert!(
                    !call.contains(printed),
                    "{name}'s {form} hands its chain's routine `{printed}`:\n{call}"
                );
            }
        }
        for pointer in ["fn(&", "&dyn ", "Box<dyn"] {
            assert!(
                !code.contains(pointer),
                "{name} holds a function or object pointer (`{pointer}`):\n{code}"
            );
        }
    }
}

/// The kinds of entry the gates after a chain ask for are noted by the routine
/// in one list the decode declares, and each gate's local is taken from it,
/// where the chain is read for a group of its arms as well (docs/adr/0065 §6
/// R6a).
#[test]
fn the_kinds_a_gate_asks_of_a_chain_are_the_list_the_routine_notes_them_in() {
    let code = rust_of("codec_chain_has_tagged");
    let body = flat(eager_read("codec_chain_has_tagged", &code));
    for said in [
        "let mut _found_entries = [false; 2];".to_string(),
        format!(
            "{RUNTIME}read_chain_into::<CodecChainHasTaggedEntriesChain, _, 0>(cursor, _vec, [], &mut _found_entries)"
        ),
        "_has_entries_7 = _found_entries[0];".to_string(),
        "_has_entries_9 = _found_entries[1];".to_string(),
    ] {
        assert!(
            body.contains(&said),
            "codec_chain_has_tagged does not note its kinds as `{said}`:\n{body}"
        );
    }
    assert!(
        !body.contains("push_keeping"),
        "codec_chain_has_tagged prints the chain's loop:\n{body}"
    );
    // The kinds are the rule's, each told by its place in the found list.
    let all = flat(&code);
    for said in [
        format!(
            "{RUNTIME}ChainRule<'f, CodecChainHasTaggedEntry, 0> for CodecChainHasTaggedEntriesChain {{ \
             type Kinds = Self;"
        ),
        format!(
            "impl {RUNTIME}EntryKinds<CodecChainHasTaggedEntry> for CodecChainHasTaggedEntriesChain {{ \
             const COUNT: usize = 2; \
             fn is(_e: &CodecChainHasTaggedEntry, kind: usize) -> bool {{ \
             match kind {{ \
             0 => u64::from(_e.entry_type) == 7u64, \
             1 => u64::from(_e.entry_type) == 9u64, \
             _ => false, }} }} }}"
        ),
    ] {
        assert!(
            all.contains(&said),
            "codec_chain_has_tagged does not declare its kinds as `{said}`:\n{code}"
        );
    }
}

/// A view scans a chain by one walk through its hook, with its walk, the rule
/// of the chain's site and the keep that holds the inputs its first entry is
/// read with (docs/adr/0225, D7), the site the hook is told being one the rule
/// holds (docs/adr/0171): no loop, no show of an entry and no count of its own.
#[test]
fn a_view_scans_a_chain_by_one_call_of_the_runtime_with_its_walk() {
    for name in ONE_CHAIN {
        let code = rust_of(name);
        let body = view_read(name, &code);
        let calls = body.matches(&format!("{RUNTIME}walk_chain::<")).count()
            + body
                .matches(&format!("{RUNTIME}ChainHook::walk::<"))
                .count();
        assert_eq!(
            calls, 1,
            "{name}'s view does not scan its chain by one call of the runtime:\n{body}"
        );
        for printed in [
            "loop {",
            "for _ in 0..",
            "show_entry(",
            "_count +=",
            "_more",
        ] {
            assert!(
                !body.contains(printed),
                "{name}'s view prints the chain's scan (`{printed}`):\n{body}"
            );
        }
        assert!(
            body.contains("ListView::new(_rest, _count, "),
            "{name}'s view does not hold the list the scan counted:\n{body}"
        );
    }
    let code = rust_of("codec_chain_prev_carrier");
    let body = flat(view_read("codec_chain_prev_carrier", &code));
    // The list is one entry or more, held as its first entry and the list
    // after it: the keep holds the inputs the first entry is read with, keeps
    // that entry and hands each entry to the judgement of the law, no judge of
    // the view's own, and the list is made of that entry and of where the keep
    // says it ended, so no entry is read again (docs/adr/0180, D6;
    // docs/adr/0225, D2 and D7).
    let said = format!(
        "let mut _keep: {RUNTIME}Kept<'_, super::codec_chain_prev_entry::CodecChainPrevEntryView, 2, _, _, _> = {RUNTIME}Kept::new([0, head & 0x1]).heading(&mut _first).judging(&mut _law); let _count = {RUNTIME}ChainHook::walk::<CodecChainPrevCarrierEntriesWalk, _, 2>(_hook, cursor, CODEC_CHAIN_PREV_CARRIER_ENTRIES_SITE_RULE, &mut _keep);"
    );
    assert!(
        body.contains(&said),
        "codec_chain_prev_carrier's view does not hand the scan `{said}`:\n{body}"
    );
    for noted in [
        "let _first_end = _keep.first_end();".to_string(),
        format!("{RUNTIME}NonEmptyListView::scanned(ListView::new(_rest, _count, [0, head & 0x1]), _first, _first_end)"),
    ] {
        assert!(
            body.contains(&noted),
            "codec_chain_prev_carrier's scan does not note `{noted}`:\n{body}"
        );
    }
    // The list's law is judged by the scan as it reads each entry, and the list
    // is held to it from that judgement: no read of the list again, by a walk
    // of its own, to check it (docs/adr/0065 §6 R8).
    let judging = format!(
        "let mut _law = {RUNTIME}Judging::<CodecChainPrevCarrierEntriesLaw, _>::new(((head & 0x1) != 0, (),));"
    );
    assert!(
        body.contains(&judging) && body.contains("_law.lawful(_l)") && !body.contains("Lawful::new("),
        "codec_chain_prev_carrier's view does not hold its list to its law by the scan's judgement:\n{body}"
    );
    // The scan reads where the chain ends off its scan table, as every chain
    // whose rule is a range of a carrier its entry answers, though the chain
    // carries a value from one entry to the next, and the site its entries are
    // shown at off the rule of its site, which names the place of that table
    // in the tables of its codec's chains (docs/adr/0225, D7, fifth
    // amendment): no rule of the chain is printed as a type for it.
    let said = format!(
        "const CODEC_CHAIN_PREV_CARRIER_ENTRIES_SITE_RULE: \
         {RUNTIME}ChainSiteRule<{RUNTIME}AdmitsEvery<CodecChainPrevCarrierChains>> = \
         {RUNTIME}ChainSiteRule::new(&CODEC_CHAIN_PREV_CARRIER_ENTRIES_SITE, \
         CodecChainPrevCarrierChains::SCAN_"
    );
    assert!(
        flat(&code).contains(&said) && !code.contains("ChainScanRule<"),
        "codec_chain_prev_carrier's scan does not read its end off its site's rule:\n{code}"
    );
}

/// A chain inside a read with a hook is read once, by the scan that shows each
/// entry to the hook (docs/adr/0180, D6): what the read derives of the chain
/// after it, a later gate (a field after a marker entry among them), the arm of
/// a group its kinds decide, the entry a bare membership places, the first
/// entry of a list of one or more and an entry the view keeps, is what that
/// scan noted. No constructor that walks the list again, and no read of the
/// chain without the hook, is printed in the view's read, and an entry the view
/// keeps is kept by the scan in the view's own field, with no copy after it
/// (docs/adr/0227, amendment of 2026-12-22).
#[test]
fn a_hooked_read_reads_each_chain_once_and_shows_every_entry_to_its_hook() {
    // What the hooked scan of codec_chain_admit is handed to keep the entries
    // its fields name and its chain's first entry, and of
    // codec_chain_prev_carrier to keep its first entry beside its law's judge
    // (docs/adr/0225, D2): the keep each fills is the scan's own.
    let admit_scan = format!(
        "{RUNTIME}Kept::new([]).keeping(&mut _slots_extensions).heading(&mut _first); \
         let _count = {RUNTIME}ChainHook::walk::<\
         super::codec_chain_admit_entry::CodecChainAdmitEntryWalk, _, 0>(\
         _hook, cursor, CODEC_CHAIN_ADMIT_EXTENSIONS_SITE_RULE, &mut _keep);"
    );
    // The slots the scan keeps those entries in are the view's own fields, each
    // made none before it (docs/adr/0227, amendment of 2026-12-22).
    let admit_entry =
        format!("{RUNTIME}Maybe<super::codec_chain_admit_entry::CodecChainAdmitEntryView>");
    let admit_slots = format!(
        "_out.ext_one = {RUNTIME}Maybe::none(); _out.ext_two = {RUNTIME}Maybe::none(); \
         let mut _slots_extensions: [&mut {admit_entry}; 2] = \
         [&mut _out.ext_one, &mut _out.ext_two];"
    );
    let prev_first =
        format!("{RUNTIME}Kept::new([0, head & 0x1]).heading(&mut _first).judging(&mut _law);");
    // Each codec, the chain the gates after it ask of, and what its read
    // builds of the scan's notes.
    let cases: [(&str, Option<&str>, &[&str]); 6] = [
        (
            "codec_chain_has_marker",
            Some("extensions"),
            &["place_noted::<", "&_notes_extensions)"],
        ),
        (
            "codec_chain_has_envelope",
            Some("extensions"),
            &["Chain::from_scan(", "&_notes_extensions)"],
        ),
        (
            "codec_chain_has_tagged",
            Some("entries"),
            &["Chain::from_scan(", "&_notes_entries)"],
        ),
        ("codec_chain_has_input", Some("entries"), &[]),
        (
            "codec_chain_admit",
            None,
            &[
                admit_scan.as_str(),
                admit_slots.as_str(),
                "NonEmptyListView::scanned(",
                "_first, _first_end)",
                "_out.kind = kind;",
                "_out.extensions = extensions;",
                "_out.trailer = trailer;",
            ],
        ),
        (
            "codec_chain_prev_carrier",
            None,
            &[
                prev_first.as_str(),
                "NonEmptyListView::scanned(",
                "_first, _first_end)",
            ],
        ),
    ];
    for (name, gated, built) in cases {
        let code = rust_of(name);
        let body = flat(view_read(name, &code));
        let scans = body.matches(&format!("{RUNTIME}walk_chain::<")).count()
            + body
                .matches(&format!("{RUNTIME}ChainHook::walk::<"))
                .count();
        assert_eq!(
            scans, 1,
            "{name}'s view does not read its chain by one scan:\n{body}"
        );
        assert!(
            body.contains("_hook"),
            "{name}'s view does not show its chain to its hook:\n{body}"
        );
        for walked in [
            "Chain::new(",
            "Placed::new(",
            "place_first(",
            "place_first::<",
            "place_first_in",
            "first_of_kind",
            "NonEmptyListView::from_scan(",
            "each_in(",
            "none_in(",
            ".iter()",
            "read_chain_into",
            "decode_chain_in",
        ] {
            assert!(
                !body.contains(walked),
                "{name}'s hooked read reads its chain again (`{walked}`):\n{body}"
            );
        }
        if let Some(chain) = gated {
            let noted = format!("= _notes_{chain}.has(0);");
            assert!(
                body.contains(&format!("let mut _notes_{chain} = {RUNTIME}ChainNotes::<"))
                    && body.contains(&noted),
                "{name}'s gates after the chain do not read what its scan noted:\n{body}"
            );
        }
        for said in built {
            assert!(
                body.contains(said),
                "{name}'s read does not build `{said}` of its scan:\n{body}"
            );
        }
        // A kept field is named where it is made none and where the scan
        // borrows it, and by no statement after the scan.
        if name == "codec_chain_admit" {
            for kept in ["_out.ext_one", "_out.ext_two"] {
                assert_eq!(
                    body.matches(kept).count(),
                    2,
                    "{name}'s read fills `{kept}` other than by its scan:\n{body}"
                );
            }
        }
    }
}
