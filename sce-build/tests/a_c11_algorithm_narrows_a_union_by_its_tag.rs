// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A C11 union's unit and a C11 algorithm over it (docs/adr/0092, section 7,
//! the C11 row, and Landing order step 5), held to the documents under
//! `sce-build/tests/fixtures/union/` that the Rust, Kotlin, Go and C++ lanes
//! are held to (`a_cpp_algorithm_narrows_a_union_by_its_tag.rs`):
//!
//! * `union_shape_minimal.scxml` generates a struct of its tag and a C `union`
//!   of one member per case that holds a record, in the tag enum's order, each
//!   the payload struct of its case's event schema; the declared name of the
//!   case a value is in; and a constructor per case, which starts a value
//!   where it stands, zeroed and tagged, and hands none back (docs/adr/0175,
//!   D11).
//! * `algorithm_shape_extent.scxml` takes that struct, lent by a const pointer
//!   (docs/adr/0175, D11), and reads each case's fields through it where a test
//!   of the tag proves the case: the tag as its member, a case's field as that
//!   case's member of `as`. Its three tests each return,
//!   so no case is left after them (section 6.1 item 4): C11 closes the body
//!   with `abort`.
//! * `algorithm_shape_grown.scxml` returns a union, written through the
//!   pointer its caller hands it after the arguments: the one it was given, by
//!   name, or a union local it builds as the case its tag names, started by
//!   the constructor of the case where that pointer names and its record
//!   written into the case's member there field by field (docs/adr/0175, D11).
//!
//! What the generated units do when they run is not run here, as on the other
//! lanes: no committed tree and no CMake target holds these documents.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/union")
}

/// The one C11 header the fixture `name` generates, as `(file, text)`.
fn unit(name: &str) -> (String, String) {
    let path = fixtures().join(name);
    let output =
        sce_build::compile_forge_file(&path, Language::C11, &[], &ForgeCompileOptions::default())
            .unwrap_or_else(|e| panic!("{name} does not generate on C11: {}", e.error));
    let mut files: Vec<(String, String)> = output
        .files
        .into_iter()
        .filter(|(file, _)| file.ends_with(".h"))
        .collect();
    assert_eq!(files.len(), 1, "{name}: one C11 header, got {files:?}");
    files.remove(0)
}

/// Whether `text` holds `needle`, with `text` in the failure.
fn holds(text: &str, needle: &str) {
    assert!(text.contains(needle), "the unit holds `{needle}`:\n{text}");
}

const SHAPE: &str = "union_shape_minimal_t";

/// Pinned by `render_union_c11` (`sce-build/crates/emit/src/forge/generator.rs`) and
/// `tools/codegen/templates/forge/c/union.h.jinja2`, over the spellings a C11
/// machine's union is named by (`composed_lowering/c11.rs`).
#[test]
fn a_c11_unit_holds_a_union_as_a_struct_of_its_tag_and_its_cases() {
    let (file, text) = unit("union_shape_minimal.scxml");
    assert_eq!(file, "union_shape_minimal.h");
    for needle in [
        "#include \"sce/portability.h\"\n#include \"sce/text.h\"\n",
        "#include \"shape_kind.h\"\n",
        "#include \"shape_radius_minimal.h\"\n",
        "#include \"shape_rect_minimal.h\"\n",
        "#define UNION_SHAPE_MINIMAL_REVISION UINT32_C(1)\n",
        "#define UNION_SHAPE_MINIMAL_SCHEMA_ID \"urn:sce:schema:union_shape_minimal:1\"\n",
        "typedef struct {\n    ShapeKind_t tag;\n    union {\n        \
         ShapeRadiusMinimalPayload_t circle;\n        ShapeRectMinimalPayload_t rect;\n    } \
         as;\n} union_shape_minimal_t;\n",
        "static inline const char *union_shape_minimal_variant(const union_shape_minimal_t \
         *value) {\n    if (value->tag == SHAPE_KIND_DOT) {\n        return \"dot\";\n    }\n",
        "static inline void union_shape_minimal_case_dot(union_shape_minimal_t *value) {\n    \
         memset(value, 0, sizeof(*value));\n    value->tag = SHAPE_KIND_DOT;\n}\n",
        "static inline void union_shape_minimal_case_circle(union_shape_minimal_t *value) {\n    \
         memset(value, 0, sizeof(*value));\n    value->tag = SHAPE_KIND_CIRCLE;\n}\n",
    ] {
        holds(&text, needle);
    }
    // An empty case holds no member.
    assert!(!text.contains(" dot;"), "{text}");
    // docs/adr/0175, D11: no constructor hands a value of the union back.
    assert!(
        !text.contains("static inline union_shape_minimal_t union_shape_minimal_case_"),
        "{text}"
    );
}

/// Pinned by `c11_unit_union_read` (`sce-build/src/forge/composed_lowering/c11.rs`),
/// its arm in `lower_union_reads` (`sce-build/src/forge/expr.rs`) and the C11
/// arm of `unreached_end` (`sce-build/crates/emit/src/forge/generator.rs`).
#[test]
fn a_c11_algorithm_reads_each_case_of_its_union_where_its_tag_is_tested() {
    let (file, text) = unit("algorithm_shape_extent.scxml");
    assert_eq!(file, "algorithm_shape_extent.h");
    holds(&text, "#include \"union_shape_minimal.h\"\n");
    // docs/adr/0175, D11: the union is lent, never copied into the frame.
    holds(&text, &format!("const {SHAPE} *shape"));
    assert!(!text.contains(&format!("({SHAPE} shape")), "{text}");
    // The tag is read as its member, through the pointer.
    holds(&text, "(*shape).tag == SHAPE_KIND_DOT");
    holds(&text, "(*shape).as.circle.radius");
    holds(&text, "(*shape).as.rect.width");
    holds(&text, "(*shape).as.rect.height");
    // Every case returned before the end of the body, which no path reaches.
    holds(
        &text,
        "SCE_UNREACHED(); /* algorithm_shape_extent: its tests returned on every variant before \
         the end of its body */\n}",
    );
}

/// A value of an enum is narrowed by its tests as a union's tag is (docs/adr/0092,
/// section 6.1 item 4, and its amendment of 2026-12-14): the header includes
/// `sce/portability.h` for the `SCE_UNREACHED` that closes the body, as no
/// union's unit does it here. Pinned by `algorithm_end::check_algorithm`, the
/// C11 arm of `unreached_end` and `ends_unreached` in the context of the
/// algorithm's template (`sce-build/crates/emit/src/forge/generator.rs`,
/// `tools/codegen/templates/forge/c/algorithm.h.jinja2`).
#[test]
fn a_c11_algorithm_whose_tests_name_every_variant_of_an_enum_ends_unreached() {
    let (file, text) = unit("algorithm_kind_corners.scxml");
    assert_eq!(file, "algorithm_kind_corners.h");
    holds(&text, "#include \"sce/portability.h\"");
    holds(&text, "SHAPE_KIND_DOT");
    holds(&text, "SHAPE_KIND_RECT");
    holds(
        &text,
        "SCE_UNREACHED(); /* algorithm_kind_corners: its tests returned on every variant before \
         the end of its body */\n}",
    );
}

/// Pinned by the C11 arms of `algorithm_union_case` and of the union local's
/// lowering (`lower_algorithm_stmt`, `sce-build/crates/emit/src/forge/generator.rs`), and
/// by `c11_returned_in_place`.
#[test]
fn a_c11_algorithm_returns_a_union_it_was_given_or_built() {
    let (_, text) = unit("algorithm_shape_grown.scxml");
    holds(&text, "#include \"shape_radius_minimal.h\"\n");
    // docs/adr/0175, D11: lent the union, and handed the place to write the
    // one it returns in after it, a `restrict` pointer: no argument overlaps
    // the place, which the header says.
    holds(
        &text,
        &format!("const {SHAPE} *shape, uint16_t radius, {SHAPE} *SCE_RESTRICT sce_out_)"),
    );
    holds(
        &text,
        "/* docs/adr/0175, D11: no argument overlaps the place `sce_out_` points to.\n",
    );
    holds(&text, "(*shape).tag != SHAPE_KIND_DOT");
    holds(
        &text,
        "if (sce_out_ != NULL) {\n            (*sce_out_) = (*shape);\n        }\n        return;",
    );
    // docs/adr/0175, D11: the union local it returns is started where its
    // caller's place stands and its record written into the case's member
    // there, field by field, and returned by nothing more than a return.
    holds(
        &text,
        "    { union_shape_minimal_case_circle(&((*sce_out_))); \
         memset(&(((*sce_out_)).as.circle), 0, sizeof(((*sce_out_)).as.circle)); \
         (((*sce_out_)).as.circle).radius = ",
    );
    assert!(
        !text.contains("= union_shape_minimal_case_circle(")
            && !text.contains("(ShapeRadiusMinimalPayload_t){"),
        "no case and no record of the union handed through the frame:\n{text}"
    );
    holds(&text, ".radius = radius; }\n    return;\n}");
    assert!(
        !text.contains(&format!("{SHAPE} grown")) && !text.contains("(*sce_out_) = grown;"),
        "no union local in the frame:\n{text}"
    );
    holds(
        &text,
        &format!("typedef {SHAPE} algorithm_shape_grown_value_t;"),
    );
    // Its last statement returns, so the body needs nothing after it.
    assert!(!text.contains("SCE_UNREACHED();"), "{text}");
}

/// A list of unions (docs/adr/0099, "Still open" item 2) is a view of the
/// union's typedef, declared beside the algorithm as a list of records' view is:
/// an element a union local copies is read inside the checked conditional, whose
/// value beside a recorded `out-of-range` is the struct's own zero, never
/// committed (section 2.2); a loop copies each element out of the view, and the
/// list the body builds is the caller's destination of the typedef.
#[test]
fn a_c11_algorithm_reads_walks_and_builds_a_list_of_unions() {
    let (_, at) = unit("algorithm_shape_at.scxml");
    holds(&at, "const union_shape_minimal_t *data;");
    holds(&at, "union_shape_minimal_view_t shapes");
    holds(
        &at,
        &format!(
            "const {SHAPE} picked = sce_forge_checked_index_from_u(&sce_failure_, at, \
             shapes.len) ? shapes.data[at] : (__typeof__(shapes.data[at])){{0}};"
        ),
    );
    let (_, widest) = unit("algorithm_shapes_widest.scxml");
    holds(&widest, &format!("{SHAPE} shape = shapes.data[__shape_i];"));
    let (_, kept) = unit("algorithm_shapes_kept.scxml");
    holds(&kept, &format!("{SHAPE} items[8];"));
}
