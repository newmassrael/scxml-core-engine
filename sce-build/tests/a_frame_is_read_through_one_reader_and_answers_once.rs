// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust codec reads a frame through one reader and answers once
//! (docs/adr/0128).
//!
//! Every read of a generated decode is total and records a refusal in the
//! frame's reader (`SceReader`), so no statement of a decode body propagates an
//! error or returns one: the one verdict is the reader's, said by
//! `decode_into` once the frame is read (`SceCursor::read_frame`). A nested
//! body is read through the same reader, so a frame has one verdict however
//! deep it nests.
//!
//! A frame is read into place without a whole default written first where the
//! form allows it: a view that holds no body is a value of a few words built
//! once from what its reads return; the eager form installs an arm, or makes an
//! optional list present, only where its destination does not hold it already.
//! A view a caller reads into a place it names is read where that place stands
//! (docs/adr/0227): each body it holds is read in place by one call, an arm the
//! place does not hold, or a gated body it holds none of, first made holding
//! the body's default, as the eager form installs it. A view that holds a body
//! is read by that read into place alone, and its value read is the read into
//! a place made of its default (docs/adr/0227, amendment of 2026-12-13). A body
//! whose view is read by its value read is stored where it stands by that
//! read, an arm made of it once and a gated body made present holding it, so
//! no default of it is made first (docs/adr/0227, amendment of 2026-12-18).
//!
//! What the decode does, frame by frame, is held by the round trips the
//! conformance crate runs over the committed goldens.

use std::path::PathBuf;

use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// Codecs of each shape a decode body takes: a fixed frame, a variant with a
/// default arm, a list, a gated chain, a gated list of a variant's envelope.
const CODECS: [&str; 6] = [
    "codec_simple_frame",
    "codec_zenoh_ext_entry",
    "codec_tlv_chain_basic",
    "codec_chain_depth_gated",
    "codec_zenoh_push",
    "codec_variant_peek_basic",
];

fn resource_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .join("tests/forge/resources")
}

/// The Rust the codec `name` generates, with its views, every file joined.
fn rust_of(name: &str) -> String {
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
            // `read` is not `read_into`.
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

/// The one verdict: `decode_into` reads the frame through a reader and answers
/// what the reader says, and no body it reads through answers on its own.
#[test]
fn a_decode_answers_its_frames_verdict_once() {
    for name in CODECS {
        let code = rust_of(name);
        let wrappers = bodies(&code, "decode_into");
        assert!(!wrappers.is_empty(), "{name} has no decode_into");
        for wrapper in wrappers {
            let statements: Vec<&str> = wrapper
                .lines()
                .skip(1)
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            assert_eq!(
                statements.len(),
                1,
                "{name}'s decode_into is more than the frame's read:\n{wrapper}"
            );
            assert!(
                statements[0].starts_with("cursor.read_frame(|cursor| "),
                "{name}'s decode_into does not read through one reader:\n{wrapper}"
            );
        }
        let reads: Vec<&str> = ["read", "read_into"]
            .into_iter()
            .flat_map(|fun| bodies(&code, fun))
            .collect();
        assert!(!reads.is_empty(), "{name} has no read");
        for body in reads {
            for answer in [")?", "]?"] {
                assert!(
                    !body.contains(answer),
                    "{name} answers a verdict inside its read (`{answer}`):\n{body}"
                );
            }
            // A list's fill answers its capacity to the list it fills, which the
            // reader then holds; no other refusal is returned.
            for (at, _) in body.match_indices("return Err(") {
                assert!(
                    body[at..].starts_with("return Err(CodecError::CapacityExceeded)"),
                    "{name} returns a refusal the reader should hold:\n{body}"
                );
            }
        }
    }
}

/// No optional list or body is made present with a whole default written over
/// what the destination holds, and an arm, of a view or of the eager form, is
/// installed holding its body's default only where the destination holds
/// another arm (docs/adr/0227, amendment of 2026-12-13). A view's value read
/// makes no arm of a default body but the one the reader's verdict discards.
#[test]
fn a_frame_is_read_into_place_without_a_default_written_first() {
    for name in CODECS {
        let code = rust_of(name);
        let reads: Vec<&str> = ["read", "read_into", "read_into_with"]
            .into_iter()
            .flat_map(|fun| bodies(&code, fun))
            .collect();
        for body in reads {
            assert!(
                !body.contains(".insert("),
                "{name} makes a field present by writing a whole value over it:\n{body}"
            );
            let lines: Vec<&str> = body.lines().map(str::trim).collect();
            for (at, line) in lines.iter().enumerate() {
                let installs_default = line.contains("::default()")
                    && (line.starts_with("_out.body = ") || line.contains("ViewVariant::"));
                if !installs_default {
                    continue;
                }
                if line.starts_with("_out.body = ") {
                    let before = at.checked_sub(1).map(|b| lines[b]).unwrap_or_default();
                    assert!(
                        before.starts_with("if !matches!(_out.body, ") || before == "} else {",
                        "{name} installs an arm whatever the destination holds:\n{body}"
                    );
                } else {
                    assert!(
                        line.ends_with("ViewVariant::default()"),
                        "{name}'s view makes an arm of a default body outside an \
                         install:\n{body}"
                    );
                }
            }
        }
        // A view, and an eager value of a fixed shape, is built as a value: its
        // read fills no destination field by field. The eager form that builds
        // its lists in place reads into `_out` (`read_into`), and its `read` is
        // that read into a value of its own.
        for body in bodies(&code, "read") {
            if body.contains("Self::read_into(") {
                continue;
            }
            assert!(
                !body.contains("_out."),
                "{name} fills a destination it should build once:\n{body}"
            );
        }
    }
}

/// The view's read into the place its caller names (docs/adr/0227): the
/// `read_into` or `read_into_with` of a view that reads the frame itself,
/// not one that forwards to the other, and not an eager read, which is shown
/// no hook. The first such read of `code` that holds `holds`.
fn view_read_into<'c>(name: &str, code: &'c str, holds: &str) -> &'c str {
    ["read_into", "read_into_with"]
        .into_iter()
        .flat_map(|fun| bodies(code, fun))
        .filter(|body| body.contains("_hook"))
        .filter(|body| {
            ![
                "Self::read_into(cursor",
                "Self::read_into_with(cursor",
                "Self::read_with(cursor",
            ]
            .iter()
            .any(|forward| body.contains(forward))
        })
        .find(|body| body.contains(holds))
        .unwrap_or_else(|| {
            panic!("{name} has no view read into place that holds `{holds}`:\n{code}")
        })
}

/// A view's `decode_with` and `decode_into` read the frame into the place the
/// caller names, and no view is read as a value and stored whole there
/// (docs/adr/0227): safe Rust promises no value a function returns is built
/// where its caller stores it, and the consumer measured both copies.
#[test]
fn a_views_decode_into_a_place_reads_where_the_place_stands() {
    let code = rust_of("codec_zenoh_push");
    let decode_with = bodies(&code, "decode_with");
    assert!(
        !decode_with.is_empty(),
        "codec_zenoh_push has no view decode_with"
    );
    for wrapper in decode_with {
        let statements: Vec<&str> = wrapper
            .lines()
            .skip(1)
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        assert_eq!(
            statements.len(),
            1,
            "decode_with is more than its frame's read:\n{wrapper}"
        );
        assert!(
            statements[0]
                .starts_with("cursor.read_frame(|cursor| Self::read_into_with(cursor, _out"),
            "decode_with does not read into the place its caller names:\n{wrapper}"
        );
    }
    for wrapper in bodies(&code, "decode_into") {
        assert!(
            !wrapper.contains("*_out = "),
            "decode_into stores a view read elsewhere:\n{wrapper}"
        );
    }
}

/// Each arm of a view's variant, and its default arm, is read where `_out.body`
/// stands, by one call of its body's read into place (docs/adr/0227, amendment
/// of 2026-12-13): where the place holds another arm, the arm is first made
/// holding its body's default, as the eager form installs it, so no value read
/// of the body is reached from the read into place. The view is not built
/// elsewhere and copied over.
#[test]
fn a_views_arm_is_read_where_its_place_holds_it() {
    let code = rust_of("codec_zenoh_push");
    let body = view_read_into("codec_zenoh_push", &code, "CodecZenohPushViewVariant::");
    let lines: Vec<&str> = body.lines().map(str::trim).collect();
    assert_eq!(
        body.matches("CodecZenohPushBodyView::read_into_with(cursor, _b")
            .count(),
        2,
        "codec_zenoh_push does not read the body of its arm and of its default arm \
         each by one call in place:\n{body}"
    );
    assert!(
        !body.contains("CodecZenohPushBodyView::read_with("),
        "codec_zenoh_push's read into place reaches its body's value read:\n{body}"
    );
    let installs: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with("_out.body = "))
        .map(|(at, _)| at)
        .collect();
    assert_eq!(
        installs.len(),
        2,
        "codec_zenoh_push does not install the arm and the default arm its place does \
         not hold:\n{body}"
    );
    for at in installs {
        assert!(
            lines[at - 1].starts_with("if !matches!(_out.body, CodecZenohPushViewVariant::")
                || lines[at - 1] == "} else {",
            "codec_zenoh_push installs an arm whatever its place holds:\n{body}"
        );
        assert!(
            lines[at..lines.len().min(at + 4)]
                .iter()
                .any(|line| line.contains("CodecZenohPushBodyView::default()")),
            "codec_zenoh_push installs an arm of another body than its default:\n{body}"
        );
    }
    // The tag of the default arm is written where the place holds that arm, and
    // its body is then read where the place holds it.
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    for said in [
        "if let CodecZenohPushViewVariant::Default { tag: _t, .. } = &mut _out.body { \
         *_t = CodecZenohPushUnknownTag(other); } else {",
        "if let CodecZenohPushViewVariant::Default { body: _b, .. } = &mut _out.body { \
         CodecZenohPushBodyView::read_into_with(cursor, _b, _hook); }",
    ] {
        assert!(
            flat.contains(said),
            "codec_zenoh_push does not read its default arm where it stands (`{said}`):\n{body}"
        );
    }
    for copied in ["let body = match", "*_out = "] {
        assert!(
            !body.contains(copied),
            "codec_zenoh_push's read into place builds its view elsewhere (`{copied}`):\n{body}"
        );
    }
}

/// An embedded body is read where it stands in the view's place, by one call
/// (docs/adr/0227, amendments of 2026-12-13 and 2026-12-18): an ungated one by
/// its read into place, through a length or not; a gated one whose view is
/// read where it stands in place where the place holds a body, and made
/// present holding the body's default where it holds none; and a gated one
/// whose view is read by its value read made present holding that read, with
/// no default of it made first.
#[test]
fn a_views_embedded_body_is_read_where_its_place_holds_it() {
    // The nested body holds a list and no body, so its view is read by its
    // value read.
    let code = rust_of("codec_nested_parent");
    let body = view_read_into("codec_nested_parent", &code, "_out.required_body");
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    for read in [
        "CodecNestedBodyView::read_into_with(cursor, &mut _out.required_body, _hook);",
        "_out.optional_body.set(CodecNestedBodyView::read_with(cursor, _hook));",
        "_out.optional_body = Default::default();",
    ] {
        assert!(
            flat.contains(read),
            "codec_nested_parent does not read its embedded body where it stands \
             (`{read}`):\n{body}"
        );
    }
    for stored in [
        "_out.required_body = ",
        "let required_body",
        "get_or_insert_with(",
        "CodecNestedBodyView::default",
        "as_option_mut()",
    ] {
        assert!(
            !body.contains(stored),
            "codec_nested_parent makes a default of a body its value read makes, or \
             stores one it read elsewhere (`{stored}`):\n{body}"
        );
    }

    // The keyexpr extension holds a body a length bounds, so its view is read
    // where it stands, and the undeclaration that holds it gated reads it in
    // place, made present holding its default where the place holds none.
    let code = rust_of("codec_zenoh_undecl_subscriber");
    let body = view_read_into("codec_zenoh_undecl_subscriber", &code, "_out.ext_keyexpr");
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    for read in [
        "CodecZenohDeclExtKeyexprView::read_into_with(cursor, \
         _out.ext_keyexpr.get_or_insert_with(CodecZenohDeclExtKeyexprView::default), _hook);",
        "_out.ext_keyexpr = Default::default();",
    ] {
        assert!(
            flat.contains(read),
            "codec_zenoh_undecl_subscriber does not read its gated body where it stands \
             (`{read}`):\n{body}"
        );
    }
    assert!(
        !body.contains("CodecZenohDeclExtKeyexprView::read_with("),
        "codec_zenoh_undecl_subscriber reaches the value read of a body read in place:\n{body}"
    );

    let code = rust_of("codec_zenoh_decl_ext_keyexpr");
    assert!(
        code.contains(
            "cursor.within(total_length, |_inner| \
             CodecZenohDeclExtKeyexprInnerView::read_into_with(_inner, &mut _out.inner, _hook));"
        ),
        "the view does not read its bounded body where it stands:\n{code}"
    );
}

/// An arm whose body's view is read by its value read is made of that read
/// once, where `_out.body` stands, whatever arm the place held: no default of
/// the body is made first and the place is not tested for the arm
/// (docs/adr/0227, amendment of 2026-12-18). The bodies of
/// `codec_variant_dispatch` are codecs that are their own views, laid out by
/// position, so each is read as a value; the default arm holds the tag beside
/// the body.
#[test]
fn a_views_arm_whose_body_is_read_by_value_is_made_of_that_read_once() {
    let code = rust_of("codec_variant_dispatch");
    let body = view_read_into(
        "codec_variant_dispatch",
        &code,
        "CodecVariantDispatchViewVariant::",
    );
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    for made in [
        "=> _out.body = CodecVariantDispatchViewVariant::CodecVariantSessionOpen(\
         CodecVariantSessionOpenView::read_with(cursor, _hook)),",
        "=> _out.body = CodecVariantDispatchViewVariant::CodecVariantSessionClose(\
         CodecVariantSessionCloseView::read_with(cursor, _hook)),",
        "other => _out.body = CodecVariantDispatchViewVariant::Default { \
         tag: CodecVariantDispatchUnknownTag(other), \
         body: CodecVariantSessionCloseView::read_with(cursor, _hook), },",
    ] {
        assert!(
            flat.contains(made),
            "codec_variant_dispatch does not make its arm of its body's value read once \
             (`{made}`):\n{body}"
        );
    }
    for installed in [
        "::default()",
        "matches!(_out.body",
        "if let CodecVariantDispatchViewVariant::",
        "::read_into_with(",
    ] {
        assert!(
            !body.contains(installed),
            "codec_variant_dispatch installs or tests an arm its body's value read makes \
             (`{installed}`):\n{body}"
        );
    }
}

/// The inherent methods of the view of the codec whose type is `ty`: every
/// `impl` block of `{ty}View` that implements no trait, joined.
fn view_impls(code: &str, ty: &str) -> String {
    let view = format!("{ty}View");
    let mut blocks = Vec::new();
    for (at, _) in code.match_indices("\nimpl") {
        let rest = &code[at + 1..];
        let head = rest.lines().next().unwrap_or_default();
        let names_view = head
            .split_whitespace()
            .any(|word| word == view || word.starts_with(&format!("{view}<")));
        if !names_view || head.contains(" for ") {
            continue;
        }
        let end = rest.find("\n}\n").unwrap_or(rest.len());
        blocks.push(&rest[..end]);
    }
    assert!(
        !blocks.is_empty(),
        "the code declares no impl of {view}:\n{code}"
    );
    blocks.join("\n")
}

/// Whether `body` reads the frame, and is no call of another of the view's
/// reads.
fn reads_the_frame(body: &str) -> bool {
    ![
        "Self::read(cursor",
        "Self::read_with(cursor",
        "Self::read_into(cursor",
        "Self::read_into_with(cursor",
    ]
    .iter()
    .any(|forward| body.contains(forward))
}

/// The statements of `body` after its signature.
fn statements_of(body: &str) -> Vec<&str> {
    body.lines()
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect()
}

/// Codecs whose view holds a body it reads where it stands, each with the
/// codec's type: a variant with a default arm, a variant whose arms are codecs
/// that are their own views, and two embedded bodies beside a list.
const HOLDS_A_BODY: [(&str, &str); 3] = [
    ("codec_zenoh_push", "CodecZenohPush"),
    ("codec_zenoh_ext_entry", "CodecZenohExtEntry"),
    ("codec_nested_parent", "CodecNestedParent"),
];

/// A view is read by one body (docs/adr/0227, amendment of 2026-12-13). A view
/// that holds a body it reads where it stands is read by its read into place,
/// and its value read is that read into a place made of the view's default; a
/// view that holds none, a value of a few words, is read by its value read,
/// and its read into place stores that value whole. A second body would be
/// linked beside the first in every image that reads the view both ways, which
/// a read into place that reaches a body's value read on an arm change does.
#[test]
fn a_view_is_read_by_one_body() {
    for (name, ty) in HOLDS_A_BODY {
        let code = rust_of(name);
        let view = view_impls(&code, ty);
        let reads: Vec<(&str, &str)> = ["read", "read_with", "read_into", "read_into_with"]
            .into_iter()
            .flat_map(|fun| bodies(&view, fun).into_iter().map(move |body| (fun, body)))
            .collect();
        let read_bodies: Vec<&(&str, &str)> = reads
            .iter()
            .filter(|(_, body)| reads_the_frame(body))
            .collect();
        assert_eq!(
            read_bodies.len(),
            1,
            "{name}'s view is read by other than one body: {:?}",
            read_bodies.iter().map(|(fun, _)| *fun).collect::<Vec<_>>()
        );
        let (one, _) = read_bodies[0];
        assert!(
            *one == "read_into" || *one == "read_into_with",
            "{name}'s view holds a body and its one body is its `{one}`, not its read into \
             place"
        );
        // The value read is the read into place of the view's default.
        let value = if *one == "read_into_with" {
            "read_with"
        } else {
            "read"
        };
        let (_, value_body) = reads
            .iter()
            .find(|(fun, body)| *fun == value && !body.contains("&mut ())"))
            .unwrap_or_else(|| panic!("{name}'s view has no `{value}`:\n{view}"));
        let said = statements_of(value_body);
        assert_eq!(
            said.len(),
            3,
            "{name}'s `{value}` is more than its read into a default:\n{value_body}"
        );
        assert_eq!(said[0], "let mut _out = Self::default();", "{value_body}");
        assert!(
            said[1].starts_with(&format!("Self::{one}(cursor, &mut _out")),
            "{name}'s `{value}` does not read into its default by `{one}`:\n{value_body}"
        );
        assert_eq!(said[2], "_out", "{value_body}");
    }

    // A view that holds no body, its chain a list of a few words: its value
    // read is its one body, and its read into place stores that value whole,
    // held in place.
    let code = rust_of("codec_tlv_chain_basic");
    let view = view_impls(&code, "CodecTlvChainBasic");
    let with = bodies(&view, "read_with");
    let read_bodies: Vec<&&str> = with.iter().filter(|body| reads_the_frame(body)).collect();
    assert_eq!(
        read_bodies.len(),
        1,
        "codec_tlv_chain_basic's view value read is not its one body:\n{view}"
    );
    for fun in ["read", "read_into"] {
        assert!(
            bodies(&view, fun).iter().all(|body| !reads_the_frame(body)),
            "codec_tlv_chain_basic's view reads its frame in `{fun}` too:\n{view}"
        );
    }
    let stores = bodies(&view, "read_into_with");
    assert_eq!(
        stores
            .iter()
            .map(|body| statements_of(body))
            .collect::<Vec<_>>(),
        [["*_out = Self::read_with(cursor, _hook);"]],
        "codec_tlv_chain_basic's view read into place is not its value read stored \
         whole:\n{view}"
    );
    let at = view
        .find("    pub fn read_into_with")
        .expect("the view reads into its place");
    assert_eq!(
        view[..at].lines().last().map(str::trim),
        Some("#[inline(always)]"),
        "codec_tlv_chain_basic's view read into place, a store of its value read, is \
         not held in place:\n{view}"
    );
}

/// Codecs whose decode has a branch no frame takes, a contradiction of its own
/// gates, which are read off the same frame, and what each records there: a
/// chain whose memberships are gates, read in place and read again; a gated
/// list or body read where the arm its gates installed holds it; two lists of
/// one count paired by value; a variant whose arms cover its tag's domain.
const CONTRADICTIONS: [(&str, &[&str]); 7] = [
    (
        "codec_chain_has_envelope",
        &["cursor.fail(CodecError::PresentIfMismatch)"],
    ),
    (
        "codec_chain_has_marker",
        &["cursor.fail(CodecError::PresentIfMismatch)"],
    ),
    (
        "codec_chain_has_tagged",
        &["cursor.fail(CodecError::PresentIfMismatch); break;"],
    ),
    (
        "codec_repeat_unconditional_count",
        &["cursor.fail(CodecError::PresentIfMismatch);"],
    ),
    (
        "codec_zenoh_value_zbuf",
        &["cursor.fail(CodecError::PresentIfMismatch);"],
    ),
    (
        "codec_repeat_flag_aligned_group",
        &[
            "cursor.require(weights, CodecError::PresentIfMismatch)",
            ".and_then(|_s| cursor.require(::sce_forge_runtime::codec::Aligned::new(links, _s), \
             CodecError::InconsistentSource))",
        ],
    ),
    (
        "codec_variant_peek_basic",
        &["_ => cursor.fail(CodecError::UndeclaredEnumValue),"],
    ),
];

/// A branch of a decode its own gates leave no frame to take records the
/// contradiction in the frame's reader, as every other refusal is recorded
/// (docs/adr/0128): no read propagates it with `?` or returns it, and none
/// panics on it, so a bare-metal image carries no panic path for a frame that
/// cannot arrive. Each codec's reads hold what it records there, read with
/// their whitespace as one space.
#[test]
fn a_contradiction_of_the_gates_is_recorded_in_the_reader() {
    for (name, records) in CONTRADICTIONS {
        let code = rust_of(name);
        let reads: Vec<&str> = ["read", "read_into"]
            .into_iter()
            .flat_map(|fun| bodies(&code, fun))
            .collect();
        assert!(!reads.is_empty(), "{name} has no read");
        for body in &reads {
            for answer in [")?", "]?"] {
                assert!(
                    !body.contains(answer),
                    "{name} answers a verdict inside its read (`{answer}`):\n{body}"
                );
            }
            for (at, _) in body.match_indices("return Err(") {
                assert!(
                    body[at..].starts_with("return Err(CodecError::CapacityExceeded)"),
                    "{name} returns a refusal the reader should hold:\n{body}"
                );
            }
            for panic in ["unreachable!(", "panic!(", ".expect(", ".unwrap()"] {
                assert!(
                    !body.contains(panic),
                    "{name} panics on a frame its gates contradict (`{panic}`):\n{body}"
                );
            }
        }
        // Read with its whitespace as one space, so a record is found however
        // the statement around it is laid out.
        let flat: Vec<String> = reads
            .iter()
            .map(|body| body.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        for record in records {
            assert!(
                flat.iter().any(|body| body.contains(record)),
                "{name} does not record its contradiction as `{record}`:\n{}",
                reads.join("\n")
            );
        }
    }
    // A view of a variant is read by its read into place, so where the tag is
    // outside the arms it records the refusal and `_out` is not to be read
    // (docs/adr/0227, amendment of 2026-12-13). The view's body is its
    // `read_into_with`, or its `read_into` where no read of the view reaches a
    // chain (docs/adr/0195).
    let code = rust_of("codec_variant_peek_basic");
    let recorded = ["read", "read_into", "read_with", "read_into_with"]
        .into_iter()
        .flat_map(|fun| bodies(&code, fun))
        .filter(|body| body.contains("cursor.fail(CodecError::UndeclaredEnumValue)"))
        .count();
    assert!(
        recorded >= 2,
        "codec_variant_peek_basic records an undeclared tag in fewer than its eager \
         and its view read:\n{code}"
    );
}

/// Codecs whose reads make a list, or what is refined of one, by a
/// construction that can refuse, and the constructions each makes: a list
/// always there, one that may be absent, one of one entry or more held to a
/// law, one held to a law after a gate, a chain placed at the entry a gate
/// asks for, a chain refined to the kinds it holds, and two lists of one count.
const LISTS_MADE: [(&str, &[&str]); 8] = [
    ("codec_tlv_chain_basic", &["Bounded::new("]),
    ("codec_repeat_basic", &["Bounded::new("]),
    ("codec_zenoh_msg_put", &["Bounded::new("]),
    (
        "codec_chain_prev_carrier",
        &[
            "NonEmptyListView::scanned(",
            "Bounded::new(",
            "_law.lawful(",
        ],
    ),
    ("codec_chain_prev_gated", &["Bounded::new(", "_law.lawful("]),
    ("codec_chain_has_marker", &["place_noted::<"]),
    ("codec_chain_has_envelope", &["Chain::from_scan("]),
    ("codec_repeat_flag_aligned_group", &["Aligned::new("]),
];

/// Every construction that makes a list, or refines one, in a read; a bound is
/// put on a byte string and on a text as well ([`lists_made`]).
const LIST_CONSTRUCTIONS: [&str; 8] = [
    "Bounded::new(",
    "NonEmptyListView::scanned(",
    "_law.lawful(",
    "place_noted::<",
    "place_first::<",
    "Chain::from_scan(",
    "Chain::new(",
    "Aligned::new(",
];

/// What a bound is put on that is no list: a byte string and a text, each an
/// address and a length of its own (docs/adr/0128, amendment of 2026-12-26,
/// "What stays settled").
const BOUNDED_NO_LIST: [&str; 2] = [
    "Bounded::new(::sce_forge_runtime::codec::FrameBytes::new(",
    "Bounded::new(::sce_forge_runtime::codec::FrameText::new(",
];

/// Each place in `text` where `construction` makes a list, as the text from it
/// on.
fn lists_made<'t>(text: &'t str, construction: &'t str) -> impl Iterator<Item = &'t str> {
    text.match_indices(construction)
        .map(move |(at, _)| &text[at..])
        .filter(|made| BOUNDED_NO_LIST.iter().all(|other| !made.starts_with(other)))
}

/// Where the call that opens at the first `(` of `text` ends, past its `)`.
fn call_end(text: &str) -> usize {
    let mut depth = 0usize;
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return at + 1;
                }
            }
            _ => {}
        }
    }
    panic!("a call does not close:\n{text}")
}

/// A list a read makes is in no `Result` on its way to its field
/// (docs/adr/0128, amendment of 2026-12-26). A `Result` of a list and a
/// `CodecError` is told apart by the address of the list's bytes and writes the
/// error's one byte over their length, so a compiler that takes the value
/// apart stores the length of every list in pieces. Each construction answers an
/// `Option`, handed to the reader that records its refusal
/// (`SceReader::require`), and no read makes a `Result` of what it answers or
/// settles one.
///
/// Turns red where a construction of a list is given `.ok_or(..)` or
/// `.map_err(..)`, or is settled (`cursor.settle(..)`).
#[test]
fn a_list_a_read_makes_is_held_in_no_result() {
    for (name, makes) in LISTS_MADE {
        let code = rust_of(name);
        let reads: Vec<String> = ["read", "read_into", "read_with", "read_into_with"]
            .into_iter()
            .flat_map(|fun| bodies(&code, fun))
            .map(|body| body.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        for construction in makes {
            assert!(
                reads
                    .iter()
                    .any(|body| body.match_indices("cursor.require(").any(|(at, _)| {
                        let call = &body[at..];
                        lists_made(&call[..call_end(call)], construction)
                            .next()
                            .is_some()
                    })),
                "{name} hands its reader no `{construction}`:\n{}",
                reads.join("\n")
            );
        }
        for body in &reads {
            for (at, _) in body.match_indices("cursor.settle(") {
                let call = &body[at..];
                let call = &call[..call_end(call)];
                for construction in LIST_CONSTRUCTIONS {
                    assert!(
                        lists_made(call, construction).next().is_none(),
                        "{name} settles a `Result` of a list: {call}"
                    );
                }
            }
            for construction in LIST_CONSTRUCTIONS {
                for made in lists_made(body, construction) {
                    let after = &made[call_end(made)..];
                    for result in [".ok_or(", ".map_err("] {
                        assert!(
                            !after.starts_with(result),
                            "{name} makes a `Result` of what `{construction}` answers:\n{body}"
                        );
                    }
                }
            }
        }
    }
}

/// A walk reads each entry with the view's total read, inlined, and tests no
/// refusal of its own: the list's walk names no `Result`. A walk of the list
/// reads with `()` and answers the entry; the walk with a hook reads with the
/// hook it is handed (docs/adr/0136, docs/adr/0171), which the scan of a chain
/// hands it, into the one place the scan names, and answers nothing
/// (docs/adr/0227, amendment of 2026-12-26).
///
/// Turns red where `walk_item` prints a walk with a hook that answers an entry
/// as a value.
#[test]
fn a_walk_reads_its_entries_with_the_total_read() {
    let code = rust_of("codec_tlv_chain_basic");
    for read in [
        "fn read<'b>(_r: &mut SceReader<'b>, ",
        "fn read_into_with(_r: &mut SceReader<'f>, _out: &mut Self::Entry<'f>, ",
    ] {
        assert!(
            code.contains(read),
            "the walk does not read through the reader (`{read}`):\n{code}"
        );
    }
    for answer in [
        "-> Result<Self::Entry<'b>, CodecError>",
        "-> Result<Self::Entry<'f>, CodecError>",
        "-> Self::Entry<'f>",
    ] {
        assert!(
            !code.contains(answer),
            "the walk answers a refusal per entry, or the walk with a hook an entry:\n{code}"
        );
    }
}

/// Codecs whose views scan a repeat: one to a count and one to the end of its
/// frame.
const SCANNED: [&str; 2] = ["codec_repeat_basic", "codec_until_eof_basic"];

/// Codecs whose views scan a chain: a chain, the chain of a frame's extensions
/// closed by an entry flag, and a chain whose entries gate the fields that
/// follow it.
const CHAINS_SCANNED: [&str; 3] = [
    "codec_tlv_chain_basic",
    "codec_zenoh_ext_envelope",
    "codec_chain_has_tagged",
];

/// A view's scan counts an entry only where it read it whole. An entry whose
/// read recorded a refusal is the zeros a total read returns, and the walk of
/// the list stops at it, so a count that held it would be one the walk never
/// reaches: the gates a decode derives from the list's entries after the
/// refusal would walk a list that disagrees with its count (docs/adr/0061 §3).
/// A repeat's scan counts by that rule in its own lines; a chain's is the
/// runtime's `walk_chain` (docs/adr/0136), or the walk of its hook over its
/// rule as data (`ChainHook::walk`, docs/adr/0173; docs/adr/0225, D7), the
/// runtime's `walk_chain_with` where the hook names none, which count by the
/// same rule
/// (`chain::tests::a_scan_counts_an_entry_only_where_its_read_was_whole`,
/// `chain::tests::a_scan_by_a_table_counts_an_entry_only_where_its_read_was_whole`),
/// and prints no count of its own: the count it answers is the list's
/// (docs/adr/0180, D6).
#[test]
fn a_scan_counts_the_entries_it_read_whole() {
    for name in SCANNED.into_iter().chain(CHAINS_SCANNED) {
        let code = rust_of(name);
        assert!(
            code.contains("ListView::new(_rest, _count, "),
            "{name}'s view scans no list:\n{code}"
        );
        let counts: Vec<&str> = code
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("_count +="))
            .collect();
        if CHAINS_SCANNED.contains(&name) {
            assert!(
                counts.is_empty()
                    && (code.contains("let _count = ::sce_forge_runtime::codec::walk_chain::<")
                        || code.contains(
                            "let _count = ::sce_forge_runtime::codec::ChainHook::walk::<",
                        )),
                "{name}'s chain is not scanned by the runtime's count:\n{code}"
            );
            continue;
        }
        assert!(!counts.is_empty(), "{name}'s scan counts no entry:\n{code}");
        for count in counts {
            assert_eq!(
                count, "_count += u32::from(!cursor.failed());",
                "{name}'s scan counts an entry whose read was refused:\n{code}"
            );
        }
    }
}

/// A body a length bounds is read from those bytes, through the frame's
/// reader, by the read every other site of it makes: a view's body where it
/// stands, with the view's chain hook (docs/adr/0130; docs/adr/0227, amendment
/// of 2026-12-13), the eager body into its destination. The read is a closure
/// over the reader of those bytes that adds what the site hands the body, never
/// one that only passes the reader on, which Clippy refuses
/// (`redundant_closure`).
#[test]
fn a_body_a_length_bounds_is_read_with_what_its_site_hands_it() {
    let code = rust_of("codec_zenoh_decl_ext_keyexpr");
    assert!(
        code.contains(
            "cursor.within(total_length, |_inner| \
             CodecZenohDeclExtKeyexprInnerView::read_into_with(_inner, &mut _out.inner, _hook));"
        ),
        "the view does not read its bounded body with its hook:\n{code}"
    );
    assert!(
        code.contains(
            "cursor.within(total_length, |_inner| \
             CodecZenohDeclExtKeyexprInnerOwned::<S>::read_into(_inner, &mut _out.inner));"
        ),
        "the eager decode does not read its bounded body into its destination:\n{code}"
    );
    for line in code.lines().filter(|line| line.contains("|_inner| ")) {
        let (_, body) = line
            .split_once("|_inner| ")
            .expect("the line holds the closure");
        let forwards = body
            .strip_suffix(");")
            .and_then(|call| call.strip_suffix("(_inner)"))
            .is_some_and(|path| !path.contains('('));
        assert!(
            !forwards,
            "a closure only passes its reader on: {}",
            line.trim()
        );
    }
}

/// Codecs whose decode reads a length a sibling carries: one carried as itself
/// plus one (`sce:length-arith="-1"`) and read streaming, one carried as
/// itself minus one (`"+1"`) and sliced at a fixed offset, one whose `+1` is
/// applied to the flag of a carrier, and a 32-bit length sliced at a fixed
/// offset.
const LENGTHS: [&str; 4] = [
    "codec_declared_bounds",
    "codec_scout_zid_body",
    "codec_zenoh_hello",
    "codec_length_ref_uint32_le",
];

/// A length the check refuses is still read on through the reader
/// (docs/adr/0128), so what the decode makes of it is total over every value
/// the carrier holds: the offset is applied checked, and a slice at a fixed
/// offset is the frame past the offset, then that many bytes of it, with no sum
/// of the two. Arithmetic that a refused length can carry past its type would
/// panic in a build that checks it, on a frame that is only to be refused.
#[test]
fn a_length_is_offset_and_sliced_with_no_arithmetic_that_can_overflow() {
    for name in LENGTHS {
        let code = rust_of(name);
        let reads: Vec<&str> = ["read", "read_into"]
            .into_iter()
            .flat_map(|fun| bodies(&code, fun))
            .collect();
        assert!(!reads.is_empty(), "{name} has no read");
        for body in reads {
            let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
            for unchecked in [
                "(_len as usize) - ",
                "(_len as usize) + ",
                "try_from(_len - ",
                "as usize - ",
                "as usize + ",
            ] {
                assert!(
                    !flat.contains(unchecked),
                    "{name} offsets a length unchecked (`{unchecked}`):\n{body}"
                );
            }
            for (at, _) in flat.match_indices("raw.get(") {
                let range = &flat[at + "raw.get(".len()..];
                let start = range.trim_start_matches(|c: char| c.is_ascii_digit());
                assert!(
                    start.starts_with("..)"),
                    "{name} slices by a sum of an offset and a length:\n{body}"
                );
            }
        }
    }
    let bounds = rust_of("codec_declared_bounds");
    assert!(
        bounds.contains("checked_sub(1).ok_or(CodecError::LengthOutOfRange)"),
        "the tag's length is not taken one below what it carries, checked:\n{bounds}"
    );
    let zid = rust_of("codec_scout_zid_body");
    assert!(
        zid.contains("raw.get(1..).zip((zid_len_m1 as usize).checked_add(1))"),
        "the zid is not sliced past its offset by a length one above what it carries:\n{zid}"
    );
}
