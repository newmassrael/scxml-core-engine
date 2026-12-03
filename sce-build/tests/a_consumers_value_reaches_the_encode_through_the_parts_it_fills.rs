// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust positional codec writes values that have a table, its own forms, and
//! nothing else (docs/adr/0180, D5): the trait its printed body reads them
//! through, `{Codec}Form`, is sealed by the runtime's `__private::Form`, so no
//! type of a consumer's implements it, and a consumer's type reaches the encode
//! through `{Codec}Source` by filling the parts (`{Codec}Parts::of`), the one
//! function a source bounds. A codec read by its table writes its parts by a
//! table of their own, a byte string a run of slices and a number the encode
//! derives a row of no place, and has no printed writer.

use std::path::PathBuf;

use sce_build::forge::body_reads::{BodyReadSites, InlineDecode};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

fn resource_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .join("tests/forge/resources")
}

/// The Rust the resource codec `name` generates under `options`, every file
/// joined.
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

/// The type name of the codec `name`: its words, each capitalised.
fn type_name(name: &str) -> String {
    name.split('_')
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
                .unwrap_or_default()
        })
        .collect()
}

/// Each item of `code` whose first line is `head`, to the brace that closes
/// it at the start of a line.
fn items<'c>(code: &'c str, head: &str) -> Vec<&'c str> {
    code.match_indices(head)
        .map(|(at, _)| {
            let rest = &code[at..];
            let end = rest
                .find("\n}\n")
                .unwrap_or_else(|| panic!("`{head}` closes:\n{rest}"));
            &rest[..end + 3]
        })
        .collect()
}

/// Whether `line` bounds a type by a source trait: a name ending in `Source`,
/// by its path or not, after the `:` or the `+` of a bound.
fn bounds_a_source(line: &str) -> bool {
    line.match_indices("Source").any(|(at, word)| {
        let after = line[at + word.len()..].chars().next();
        if after.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            return false;
        }
        let start = line[..at]
            .char_indices()
            .rev()
            .find(|(_, c)| !(c.is_alphanumeric() || *c == '_' || *c == ':'))
            .map_or(0, |(i, c)| i + c.len_utf8());
        matches!(
            line[..start].trim_end().chars().next_back(),
            Some(':' | '+')
        )
    })
}

/// The positional codecs the rules are read on: flat, a group a gate decides,
/// a byte string, a body in place, a list, an input its caller hands, a
/// variant dispatched by its tag and one with an envelope beside its arm.
const POSITIONAL: [&str; 7] = [
    "codec_present_if_length_ref",
    "codec_zenoh_query",
    "codec_embed_basic",
    "codec_repeat_basic",
    "codec_zenoh_wireexpr",
    "codec_variant_dispatch",
    "codec_zenoh_request",
];

/// Every form trait is hidden and sealed, by the runtime's `__private::Form`
/// or by the envelope's form trait, which is; and no function or impl is
/// bounded by a source but `{Codec}Parts::of` (and the envelope parts' `of`),
/// with views and without.
///
/// Turns red where `form_definition` of `rust_source.rs` drops the
/// supertrait or the `#[doc(hidden)]`, or where a writer, an entry, `measure`
/// or an input's reader is generic over `{Codec}Source` again.
#[test]
fn every_form_trait_is_sealed_and_no_function_but_the_parts_of_is_bounded_by_a_source() {
    for views in [false, true] {
        let options = ForgeCompileOptions {
            views,
            ..ForgeCompileOptions::default()
        };
        for name in POSITIONAL {
            let code = rust_with(name, &options);
            let lines: Vec<&str> = code.lines().collect();
            let mut forms = 0;
            for (at, line) in lines.iter().enumerate() {
                let Some(rest) = line.strip_prefix("pub trait ") else {
                    continue;
                };
                let trait_name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !trait_name.ends_with("Form") {
                    continue;
                }
                forms += 1;
                assert_eq!(
                    at.checked_sub(1).map(|before| lines[before].trim()),
                    Some("#[doc(hidden)]"),
                    "`{trait_name}` of {name} is not hidden (views: {views}):\n{code}"
                );
                let supertrait = rest[trait_name.len()..].trim();
                let envelope = trait_name
                    .strip_suffix("Form")
                    .map(|codec| format!(": {codec}EnvelopeForm {{"));
                assert!(
                    supertrait == ": ::sce_forge_runtime::__private::Form {"
                        || envelope.as_deref() == Some(supertrait),
                    "`{trait_name}` of {name} is not sealed, its supertrait `{supertrait}` \
                     (views: {views}):\n{code}"
                );
            }
            assert!(
                forms > 0,
                "{name} declares no form trait (views: {views}):\n{code}"
            );
            let of = format!("    pub fn of<S: {}Source + ?Sized>(", type_name(name));
            assert!(
                code.contains(&of),
                "{name} has no `{of}` (views: {views}):\n{code}"
            );
            for line in &lines {
                let trimmed = line.trim();
                if trimmed.starts_with("//") || trimmed.starts_with("pub trait ") {
                    continue;
                }
                assert!(
                    !bounds_a_source(trimmed) || trimmed.starts_with("pub fn of<S: "),
                    "{name} bounds a type by a source outside the parts' `of` \
                     (views: {views}): `{trimmed}`"
                );
            }
        }
    }
}

/// A codec read by its table writes its parts by a table of their own, which
/// states them as the parts' places: a byte string as a run of slices
/// (`Form::Run`) at the field's place, the length the encode derives from it
/// a row of no place, the form `TableForm::Parts`; its forms' write is the
/// table's, and no printed writer is printed for it.
///
/// Turns red where `lower_parts` of `rust_table.rs` states the byte string
/// as one slice or gives the derived length a place, where `form_writes` of
/// `rust_source.rs` writes the parts by the printed body on the table route,
/// or where `codec.rs.jinja2` prints `write_printed` for a table.
#[test]
fn a_codec_read_by_its_table_writes_its_parts_by_a_table_of_their_own() {
    let document = resource_dir()
        .join("codec_zenoh_request.scxml")
        .display()
        .to_string();
    let sites = BodyReadSites::of_documents(&[document], &[], |_| true);
    let hot = sites
        .hot_codecs(["codec_zenoh_timestamp"])
        .unwrap_or_else(|e| panic!("codec_zenoh_timestamp is a codec of the set: {e}"));
    let tables = ForgeCompileOptions {
        views: true,
        inline_decode: InlineDecode::Codecs(hot),
        body_reads: sites,
        ..ForgeCompileOptions::default()
    };
    let code = rust_with("codec_zenoh_ext_zbuf", &tables);
    assert!(
        code.contains("::sce_forge_runtime::table::read_in_place(cursor, "),
        "the cold codec_zenoh_ext_zbuf is not read by its table:\n{code}"
    );
    for printed in ["pub fn write_printed<", "pub fn write_printed_in<"] {
        assert!(
            !code.contains(printed),
            "codec_zenoh_ext_zbuf, read by its table, has a printed writer `{printed}`:\n{code}"
        );
    }
    let table = items(
        &code,
        "unsafe impl<'a> ::sce_forge_runtime::table::TableType for CodecZenohExtZbufParts<'a> {",
    );
    assert!(
        table.len() == 1
            && table[0].contains("form: ::sce_forge_runtime::table::TableForm::Parts,"),
        "the parts of codec_zenoh_ext_zbuf have no table of their own:\n{code}"
    );
    let layout = items(&code, "impl<'a> CodecZenohExtZbufParts<'a> {")
        .into_iter()
        .find(|item| item.contains("const LAYOUT_ROWS"))
        .unwrap_or_else(|| panic!("the parts of codec_zenoh_ext_zbuf state no rows:\n{code}"));
    for row in [
        "::sce_forge_runtime::table::CodecRow::new(0, ",
        "::sce_forge_runtime::table::CodecRow::new(::core::mem::offset_of!(Self, value), \
         ::sce_forge_runtime::table::Form::Run { count: ",
    ] {
        assert!(
            layout.contains(row),
            "the parts' table of codec_zenoh_ext_zbuf has no row `{row}`:\n{layout}"
        );
    }
    let writes = items(
        &code,
        "impl<'a> CodecZenohExtZbufForm for CodecZenohExtZbufParts<'a> {",
    );
    assert!(
        writes.len() == 1
            && (writes[0].contains("::sce_forge_runtime::table::write_total(self, w)")
                || writes[0].contains("::sce_forge_runtime::table::write(self, w)")),
        "the parts of codec_zenoh_ext_zbuf are not written by their table:\n{code}"
    );
}

/// A codec whose encode can refuse, read and written by its table, records
/// each refusal its table's write makes as the encode's: a gate the encode
/// cannot derive (`flags.has_seq || flags.wants_trailer`), which the table's
/// row holds the field to. Its generation holds the totality analysis to what
/// it emits (docs/adr/0065 §2) and panics where the two disagree, so a table
/// route that records none fails here.
///
/// Turns red where `text` of `rust_source.rs` records no refusal of
/// `table_refusals` on the table route, or where `row_refusals` of
/// `rust_table.rs` finds no row for the gate.
#[test]
fn a_table_codec_whose_encode_refuses_records_each_refusal_its_table_makes() {
    let document = resource_dir()
        .join("codec_present_if_checked.scxml")
        .display()
        .to_string();
    let sites = BodyReadSites::of_documents(&[document], &[], |_| true);
    let none_hot = sites
        .hot_codecs(core::iter::empty::<&str>())
        .unwrap_or_else(|e| panic!("a list that names no codec is a list: {e}"));
    let tables = ForgeCompileOptions {
        views: true,
        inline_decode: InlineDecode::Codecs(none_hot),
        body_reads: sites,
        ..ForgeCompileOptions::default()
    };
    let code = rust_with("codec_present_if_checked", &tables);
    assert!(
        code.contains("::sce_forge_runtime::table::read_in_place(cursor, "),
        "codec_present_if_checked, every codec of its set cold, is not read by its table:\n{code}"
    );
    assert!(
        (code.contains("::sce_forge_runtime::table::write(self, w)")
            || code.contains("::sce_forge_runtime::table::write_setting(self, w, "))
            && !code.contains("pub fn write_printed<"),
        "codec_present_if_checked is not written by its table alone:\n{code}"
    );
}

/// The codecs whose form traits once declared a method no writer of their
/// unit called: a flat codec, a list and its entry, chains and their
/// entries, a body and its holder, the arms of a variant and the entry that
/// lowers them, and an entry each caller hands a flag.
const UNITS: [&str; 20] = [
    "codec_chain_flag_entry",
    "codec_chain_prev_carrier",
    "codec_chain_prev_entry",
    "codec_chain_prev_gated",
    "codec_repeat_basic",
    "codec_repeat_elem",
    "codec_repeat_flag_carrier",
    "codec_tlv_chain_basic",
    "codec_tlv_entry",
    "codec_until_eof_basic",
    "codec_repeat_unconditional_count",
    "codec_zenoh_locator",
    "codec_nested_body",
    "codec_nested_parent",
    "codec_zenoh_ext_unit",
    "codec_zenoh_ext_zint",
    "codec_zenoh_ext_zbuf",
    "codec_zenoh_ext_entry",
    "codec_chain_has_slice",
    "codec_chain_has_envelope",
];

/// The file of the codec `name` alone, generated under `options`: the unit
/// a build compiles its form trait in.
fn unit_with(name: &str, options: &ForgeCompileOptions) -> String {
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
    .find(|(file, _)| file.contains(name))
    .unwrap_or_else(|| panic!("{name} generates a file of its own"))
    .1
}

/// The methods each form trait of `code` declares, by the trait's name: the
/// items of `pub trait {Codec}Form` and `pub trait {Codec}EnvelopeForm`.
fn form_methods(code: &str) -> Vec<(String, String)> {
    items(code, "pub trait ")
        .into_iter()
        .filter_map(|item| {
            let name: String = item["pub trait ".len()..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            name.ends_with("Form").then_some((name, item))
        })
        .flat_map(|(name, item)| {
            item.lines()
                .filter_map(|line| line.strip_prefix("    fn "))
                .map(|rest| {
                    rest.chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect::<String>()
                })
                .map(|method| (name.clone(), method))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Every method a form trait declares is called by a printed body of the
/// codec's own unit, with views and without: a method only a parent's unit
/// called is dead code in every unit that holds the codec and not the
/// parent, which a build that denies warnings refuses. A parent counts a body
/// it holds by the body's `write_form` into a sink that counts, and a codec
/// has `lowered` where its own write reads its forms into its parts.
///
/// Turns red where `form_write_items` of `rust_source.rs` declares a count
/// of the form again, or `lowered` for a codec whose own write does not
/// lower (`lowers_to_parts`), as for every codec a parent may lower.
#[test]
fn every_method_a_form_trait_declares_is_called_in_its_unit() {
    for views in [false, true] {
        let options = ForgeCompileOptions {
            views,
            ..ForgeCompileOptions::default()
        };
        for name in UNITS {
            let code = unit_with(name, &options);
            // A reference forwards each method to the value it names, which
            // is no call of the method's own.
            let calls = code.replace("(**self).", "");
            let methods = form_methods(&code);
            assert!(
                !methods.is_empty(),
                "{name} declares no form trait (views: {views}):\n{code}"
            );
            for (form, method) in methods {
                assert!(
                    calls.contains(&format!(".{method}("))
                        || calls.contains(&format!("::{method}(")),
                    "{form}::{method} of {name} is called by nothing in its unit (views: {views}):\n{code}"
                );
            }
        }
        // A codec a parent may lower lowers its own writes, so the `lowered`
        // a parent calls is one its unit calls too.
        for name in ["codec_zenoh_ext_zint", "codec_repeat_elem"] {
            let code = unit_with(name, &options);
            assert!(
                code.contains("src.lowered(|_p| Self::write_parts(_p, w))"),
                "{name}, whose parts are made from any form, does not write from them (views: {views}):\n{code}"
            );
        }
    }
}

/// A parent counts a body it holds that can refuse by a function of its own,
/// declared in a block of the write and generic over the body's form, and
/// passes the refusal on: run in place in the write over the caller's sink
/// `K`, the count's `CodecError: From<Infallible>` is answered by the
/// write's own bound `CodecError: From<K::Error>`, which Rust cannot unify
/// with the counting sink's error.
///
/// Turns red where `measure_encoded` of `rust_source.rs` counts a body that
/// can refuse in place again.
#[test]
fn a_parent_counts_a_body_that_can_refuse_by_a_function_of_its_own() {
    let code = rust_with(
        "codec_encoded_length_checked",
        &ForgeCompileOptions::default(),
    );
    let flat = code.split_whitespace().collect::<Vec<_>>().join(" ");
    let form = "super::codec_length_shared::CodecLengthSharedForm";
    assert!(
        flat.contains(&format!(
            "{{ fn count<B: {form} + ?Sized>(v: &B) -> Result<usize, CodecError> {{ \
             let mut _c = ::sce_forge_runtime::codec::CountSink::new(); \
             {form}::write_form(v, &mut _c)?; Ok(_c.len()) }} count(_v)? }}"
        )),
        "codec_encoded_length_checked does not count its body by a function of its own:\n{code}"
    );
    assert!(
        !flat.contains(&format!("{form}::write_form(_v, &mut _c)")),
        "codec_encoded_length_checked counts its body in place:\n{code}"
    );
}
