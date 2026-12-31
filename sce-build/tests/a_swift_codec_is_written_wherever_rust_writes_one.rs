// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Swift writes every codec of the repository that Rust, the reference, writes.
//!
//! The codec matrix says Swift ships a codec whole (`codegen_matrix::template_ships`), so the
//! conformance harness schedules every codec fixture on Swift and refuses one Swift does not write
//! as a defect. What Swift's codec still refuses by name (`forge::generator::swift_codec`) is a
//! shape no codec of the repository holds, as the C++ printer's refusals are
//! (`a_cpp_codec_is_printed_from_its_plan_or_refused_by_name.rs`). This walks every codec document
//! of the repository, generates it for Rust and for Swift, and holds each one Rust writes to being
//! written on Swift, but those [`REFUSED`] names: a codec only an MCU-class backend writes, which
//! Swift refuses as every backend that is not one does. A change that makes Swift refuse a codec
//! Rust writes, or write one it refused, is seen here.

use std::path::{Path, PathBuf};

use sce_build::compile_forge_file;
use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

/// The directories of the repository that hold codec documents, from `sce-build`: the resources,
/// the Rust conformance fixtures, the conformance contexts, the standard library, the test fixtures
/// and the kind examples.
const CODEC_ROOTS: &[&str] = &[
    "../tests/forge/resources",
    "../backends/rust/forge-conformance/fixtures",
    "../tests/forge/conformance",
    "../stdlib",
    "tests/fixtures",
    "kind-examples",
];

/// The codecs of the repository Rust writes and Swift does not, by path from `sce-build`, each
/// with what its refusal names as its `Debug` form prints it (a quote inside the detail escaped),
/// in order: a chain that writes each identity it keeps from a field of its own of the codec's
/// parts (`tail="list|none"`, docs/adr/0180, amendment of 2026-12-18), which Rust alone prints
/// and every other backend refuses by its tail, while its list twin Swift prints too; the CBOR
/// map of every constructor of the language, which
/// Rust, the reference, prints and Swift does not yet (docs/adr/0101, Landing order steps 4a and
/// 4g), the maps of one record a record signed by name is held to (docs/adr/0109, D9), whose
/// record entry Swift does not print yet either, and the two CBOR messages of a test
/// profile; the map of decimals, which only the lanes that
/// hold one serve (docs/adr/0162, D12); a chain whose parts place its entries by
/// identity, which Rust alone prints (docs/adr/0199, D7; docs/adr/0229, D5), while every other
/// chain that states which entries it admits Swift prints too (docs/adr/0229); a field aligned to
/// a DMA burst, which only an
/// MCU-class backend writes (`codegen/mcu-class-kind-on-non-mcu-language`); and a variant whose
/// tag leaves flags out, the dispatch at an arm that imports one, the chain that imports one and
/// the codecs that hold such a chain, which the other codec backends print and Swift refuses by
/// name until its step of the landing order (docs/adr/0100, "Landing order" step 11); and the text codecs a grammar reads, which only
/// the lanes that print a grammar's reader serve (`codegen/text-codec-not-served`,
/// docs/adr/0185, D8); a codec that narrows the values a frame holds (docs/adr/0100 §6),
/// which Swift refuses by name until its step of the landing order; and a text to the end of its
/// frame, with the codec that embeds one (docs/adr/0099, amendment of 2026-12-17), which Swift
/// refuses by name until it reads the text as a text; and a variant that refuses
/// tags by rule and a list that ends before a byte its element names no arm for
/// (docs/adr/0100 §2, §5), which Rust alone prints and Swift refuses by name
/// until its step of the landing order. Of Rust's own conformance
/// fixtures, two hold what Rust alone prints and
/// every other backend refuses by name: a gated arm whose fields name a build feature
/// (docs/adr/0201), and an arm a build without its feature crosses (docs/adr/0072, amendment of
/// 2026-12-15), which Swift does not print yet. One codec of the resources
/// bounds a text by a limit the build that compiles the tree fixes, a constant Rust alone reads
/// (docs/adr/0222).
const REFUSED: &[(&str, &str)] = &[
    (
        "../backends/rust/forge-conformance/fixtures/codec_chain_kept.scxml",
        "the <sce:tlv-chain id='exts' tail=\\\"list\\\">, which writes each identity the \
         chain keeps from a field of its own of the codec's parts, has no Swift lowering yet",
    ),
    (
        "../backends/rust/forge-conformance/fixtures/codec_chain_kept_query.scxml",
        "the <sce:tlv-chain id='exts' tail=\\\"none\\\">, which writes each identity the \
         chain keeps from a field of its own of the codec's parts, has no Swift lowering yet",
    ),
    (
        "../backends/rust/forge-conformance/fixtures/codec_chain_kept_unlisted.scxml",
        "the <sce:tlv-chain id='exts' tail=\\\"none\\\">, which writes each identity the \
         chain keeps from a field of its own of the codec's parts, has no Swift lowering yet",
    ),
    (
        "../backends/rust/forge-conformance/fixtures/codec_crossed_request.scxml",
        "the arm of 'codec_crossed_query' is crossed by a build without its feature \
         (unbuilt=\\\"cross\\\"), which has no Swift lowering yet",
    ),
    (
        "../backends/rust/forge-conformance/fixtures/codec_feature_gated_zbuf.scxml",
        "the field 'encoding' names the build feature 'gated-arm', and the gated arm it is in, \
         which a build without the feature leaves out, has no Swift lowering yet",
    ),
    (
        "../stdlib/scim/scim_count_text.scxml",
        "CodegenTextCodecNotServed",
    ),
    (
        "../stdlib/scim/scim_filter_text.scxml",
        "CodegenTextCodecNotServed",
    ),
    (
        "../stdlib/scim/scim_names_text.scxml",
        "CodegenTextCodecNotServed",
    ),
    (
        "../stdlib/scim/scim_path_text.scxml",
        "CodegenTextCodecNotServed",
    ),
    (
        "../tests/forge/conformance/codec_cbor_composed/codec_cbor_composed.scxml",
        "CBOR entry 'small' holds `int8`, a type of the language whose int8 the printer does not \
         lower in a CBOR codec yet",
    ),
    (
        "../tests/forge/conformance/codec_cbor_composed/codec_cbor_payload_leaves.scxml",
        "CBOR entry 'leaves' holds `record:Leaves`, a type of the language whose record the \
         printer does not lower in a CBOR codec yet",
    ),
    (
        "../tests/forge/conformance/codec_cbor_composed/codec_cbor_payload_note.scxml",
        "CBOR entry 'note' holds `record:Note`, a type of the language whose record the printer \
         does not lower in a CBOR codec yet",
    ),
    (
        "../tests/forge/conformance/codec_cbor_decimal/codec_cbor_decimal.scxml",
        "the entry 'amount': `decimal(9, 2)`: a decimal is a type of the language, and the \
         swift backend does not serve one",
    ),
    (
        "../tests/forge/resources/codec_chain_placed.scxml",
        "the <sce:tlv-chain id='extensions' place=\\\"by-identity\\\">, which places the chain's \
         entries in the codec's parts by identity, has no Swift lowering yet",
    ),
    (
        "../tests/forge/resources/codec_dma_aligned_basic.scxml",
        "CodegenMcuClassKindOnNonMcuLanguage",
    ),
    (
        "../tests/forge/resources/codec_repeat_until_unmatched.scxml",
        r#"the <sce:repeat id='messages' until=\"unmatched\">, which ends before a byte its element names"#,
    ),
    (
        "../tests/forge/resources/codec_repeat_until_unmatched_message.scxml",
        r#"the <sce:refuse mask=\"0x1f\" value=\"0x1f\"> of its variant"#,
    ),
    (
        "../tests/forge/resources/codec_repeat_until_unmatched_tail.scxml",
        r#"the <sce:repeat id='messages' until=\"unmatched\">, which ends before a byte its element names"#,
    ),
    (
        "../tests/forge/resources/codec_text_tail.scxml",
        "the field 'name' is a text to the end of its frame",
    ),
    (
        "../tests/forge/resources/codec_text_tail_parent.scxml",
        "the codec `codec_text_tail` it imports is one the Swift backend refuses",
    ),
    (
        "../tests/forge/resources/codec_value_constraints.scxml",
        "the field 'header' narrows the values a frame holds in it",
    ),
    (
        "../tests/forge/resources/codec_variant_dispatch_at_arm.scxml",
        "the arm value=0x2, whose import 'codec_variant_tag_except_by_enc' carries a \
         <sce:variant-dispatch>, has no Swift lowering yet",
    ),
    (
        "../tests/forge/resources/codec_variant_refuse.scxml",
        "the arm value=0x3, whose import 'codec_variant_refuse_by_enc' carries a \
         <sce:variant-dispatch>, has no Swift lowering yet",
    ),
    (
        "../tests/forge/resources/codec_variant_refuse_by_enc.scxml",
        r#"the <sce:refuse mask=\"0x3\" value=\"0x3\"> of its variant"#,
    ),
    (
        "../tests/forge/resources/codec_variant_refuse_peeked.scxml",
        r#"the <sce:refuse mask=\"0x2\" value=\"0x2\"> of its variant"#,
    ),
    (
        "../tests/forge/resources/codec_variant_tag_except.scxml",
        r#"a <sce:variant tag=\"header\" tag-except=\"header.Z\"> has no Swift lowering yet"#,
    ),
    (
        "../tests/forge/resources/codec_variant_tag_except_chain.scxml",
        "the codec `codec_variant_tag_except_plain` it imports is one the Swift backend refuses",
    ),
    (
        "../tests/forge/resources/codec_variant_tag_except_plain.scxml",
        r#"a <sce:variant tag=\"header\" tag-except=\"header.Z\"> has no Swift lowering yet"#,
    ),
    (
        "../tests/forge/resources/codec_zenoh_encoding_build_limit.scxml",
        "is bounded by the build limit 'schema_max'",
    ),
    (
        "tests/fixtures/cbor_codec/codec_cbor_sealed.scxml",
        "CBOR entry 'entry' holds `record:Sealed`, a type of the language whose record the \
         printer does not lower in a CBOR codec yet",
    ),
    (
        "tests/fixtures/formal_properties/lift_release_text.scxml",
        "CodegenTextCodecNotServed",
    ),
    (
        "tests/fixtures/static_datamodel/codec_semver_text.scxml",
        "CodegenTextCodecNotServed",
    ),
    (
        "tests/fixtures/static_datamodel/codec_sort_text.scxml",
        "CodegenTextCodecNotServed",
    ),
    (
        "tests/fixtures/test_profile/cbor_message/cbor_message_batch.scxml",
        "CBOR entry 'counts' holds `list<uint8>[1..4]`, a type of the language whose list the \
         printer does not lower in a CBOR codec yet",
    ),
    (
        "tests/fixtures/test_profile/cbor_message/cbor_message_note.scxml",
        "CBOR entry 'offset' holds `int32`, a type of the language whose int32 the printer does \
         not lower in a CBOR codec yet",
    ),
    (
        "tests/fixtures/test_profile/codec_message/codec_message_attr.scxml",
        r#"a <sce:variant tag=\"header\" tag-except=\"header.Z\"> has no Swift lowering yet"#,
    ),
    (
        "tests/fixtures/test_profile/codec_message/codec_message_bundle.scxml",
        "the codec `item` it imports is one the Swift backend refuses",
    ),
    (
        "tests/fixtures/test_profile/codec_message/codec_message_choice.scxml",
        "the arm value=0x1, whose import 'coded' carries a <sce:variant-dispatch>, has no Swift \
         lowering yet",
    ),
    (
        "tests/fixtures/test_profile/codec_message/codec_message_item.scxml",
        "the codec `attr` it imports is one the Swift backend refuses",
    ),
];

/// The fewest codecs the walk compares: a walk that stopped reading a root would compare fewer
/// and pass on less.
const MIN_COMPARED: usize = 150;

/// Every document under `dir` that declares itself a codec, by path, in order.
fn codec_documents_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            codec_documents_under(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "scxml")
            && std::fs::read_to_string(&path).is_ok_and(|text| text.contains("sce:kind=\"codec\""))
        {
            out.push(path);
        }
    }
}

#[test]
fn swift_writes_every_codec_of_the_repository_that_rust_writes() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = Vec::new();
    for root in CODEC_ROOTS {
        codec_documents_under(&manifest.join(root), &mut paths);
    }
    paths.sort();
    let options = ForgeCompileOptions::default();
    let mut compared = 0usize;
    // Each codec Rust writes and Swift refuses, with the refusal as its diagnostic prints.
    let mut refused: Vec<(String, String)> = Vec::new();
    for path in &paths {
        // A document Rust does not write (one that holds what no backend accepts, or that needs
        // a deployment to be written) is not a codec Swift owes.
        if compile_forge_file(path, Language::Rust, &[], &options).is_err() {
            continue;
        }
        compared += 1;
        if let Err(refusal) = compile_forge_file(path, Language::Swift, &[], &options) {
            let shown = path
                .strip_prefix(manifest)
                .unwrap_or(path)
                .display()
                .to_string();
            refused.push((shown, format!("{refusal:?}")));
        }
    }
    eprintln!(
        "{} codec document(s) read, {compared} written by Rust, {} refused by Swift:",
        paths.len(),
        refused.len()
    );
    for (shown, refusal) in &refused {
        eprintln!("  {shown}: {refusal}");
    }
    assert!(
        compared >= MIN_COMPARED,
        "{compared} codecs compared, fewer than {MIN_COMPARED}: a root was not read"
    );
    let refused_paths: Vec<&str> = refused.iter().map(|(shown, _)| shown.as_str()).collect();
    let expected_paths: Vec<&str> = REFUSED.iter().map(|(shown, _)| *shown).collect();
    assert_eq!(
        refused_paths, expected_paths,
        "Swift refuses exactly the codecs Rust writes that REFUSED names; a change that refuses \
         another, or writes one of them, names it there"
    );
    for ((shown, refusal), (_, names)) in refused.iter().zip(REFUSED) {
        assert!(
            refusal.contains(names),
            "{shown} is refused by `{names}`: {refusal}"
        );
    }
}
