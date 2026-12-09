// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A union crosses a statechart's call of an algorithm (docs/adr/0092, section
//! 6.1 item 7, and "Decided while landing step 5"), held to
//! `sce-build/tests/fixtures/union/statechart_shape_crossing.scxml`, which hands
//! its `union:Shape` variable to `algorithm_shape_grown.scxml` and
//! `algorithm_shape_extent.scxml` and takes the grown shape back:
//!
//! * Kotlin, Rust, Go, C++, Swift, Python and C11, the lanes that lower an algorithm over a union
//!   (`ALGORITHM_UNION_BACKENDS`), map the machine's own sum into the type the
//!   union's unit declares in the call's adapter, case by case, each case's
//!   record copied as a record argument is, and map what the algorithm returns
//!   back the same way; the machine imports the union's unit and each case's
//!   record unit (Go only where the adapter names them: for what it hands
//!   over, since what it takes back is read through its methods).
//! * A union is handed over by the name of a variable of the same union; one
//!   that may be absent is refused by name.
//! * A lane not listed there refuses the statechart by the union's name; none
//!   is today, and the refusal holds a lane added before its crossing.
//!
//! What the generated machine does at run time is not run here; the Swift
//! package's tree holds this statechart and runs it
//! (`AUnionCrossesAStatechartCallTests.swift`).

use std::path::{Path, PathBuf};

use sce_build::forge::codegen_matrix::ALGORITHM_UNION_BACKENDS;
use sce_build::generator::Language;
use sce_build::{compile_scxml_lang_typed, find_template_dir_for};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/union")
}

/// The files `language` generates for the statechart at `path`, or the
/// refusal, as its debug text.
fn generated(path: &Path, language: Language) -> Result<Vec<(String, String)>, String> {
    compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &find_template_dir_for(language),
        language,
    )
    .map(|output| output.files)
    .map_err(|e| format!("{e:?}"))
}

/// The machine `language` generates for the fixture, the one file whose name
/// `machine` matches.
fn machine(language: Language, machine: &dyn Fn(&str) -> bool) -> String {
    let files = generated(
        &fixtures().join("statechart_shape_crossing.scxml"),
        language,
    )
    .unwrap_or_else(|e| panic!("{language:?} hands a union to an algorithm: {e}"));
    let names: Vec<String> = files.iter().map(|(name, _)| name.clone()).collect();
    files
        .into_iter()
        .find(|(name, _)| machine(name))
        .map(|(_, code)| code)
        .unwrap_or_else(|| panic!("no machine among {names:?}"))
}

/// `code` holds each of `lines`.
fn holds(code: &str, lines: &[&str]) {
    for line in lines {
        assert!(code.contains(line), "expected `{line}` in:\n{code}");
    }
}

const MACHINE_UNION: &str = "StatechartShapeCrossingUnionShapeMinimalUnion";

/// Pinned by `KotlinTarget::state_adapter`, `AdapterSpec::union_crossing` and
/// `kotlin_union_crossing` (`sce-build/src/forge/static_lowering.rs`): a `when`
/// over the machine's sealed interface builds the unit's case of each, the
/// record from the case's `value`, and a `when` over the unit's builds the
/// machine's back.
#[test]
fn kotlin_maps_the_machines_union_into_the_units_and_back() {
    let code = machine(Language::Kotlin, &|name| name.ends_with("Sm.kt"));
    let unit = "UnionShapeMinimal";
    holds(
        &code,
        &[
            "import com.sce.generated.union_shape_minimal.*",
            "import com.sce.generated.shape_radius_minimal.*",
            "import com.sce.generated.shape_rect_minimal.*",
            // The union handed over.
            &format!("private fun call_Extent__v(p0: {MACHINE_UNION}): UShort {{"),
            "when (val sceCase = p0) { ",
            &format!("{MACHINE_UNION}.DOT -> {unit}.Dot"),
            &format!(
                "is {MACHINE_UNION}.CIRCLE -> {unit}.Circle(ShapeRadiusMinimalPayload(radius = \
                 sceCase.value.radius))"
            ),
            &format!(
                "is {MACHINE_UNION}.RECT -> {unit}.Rect(ShapeRectMinimalPayload(width = \
                 sceCase.value.width, height = sceCase.value.height))"
            ),
            // The union taken back.
            &format!("): {MACHINE_UNION} {{"),
            "when (val sceCase = r) { ",
            &format!("{unit}.Dot -> {MACHINE_UNION}.DOT"),
            &format!(
                "is {unit}.Circle -> {MACHINE_UNION}.CIRCLE(StatechartShapeCrossingRadiusRecord(\
                 radius = sceCase.value.radius))"
            ),
            // Each call made through its adapter, by the variable's name.
            "vShape = call_Grown__v(vShape, ",
            "vExtent = call_Extent__v(vShape)",
        ],
    );
}

/// Pinned by `RustTarget::state_adapter`, `AdapterSpec::union_crossing` and
/// `rust_union_crossing` (`sce-build/src/forge/static_lowering.rs`): the
/// machine's enum is lent and matched case by case into the unit's, and what the
/// algorithm returns matched by reference back into the machine's.
#[test]
fn rust_maps_the_machines_union_into_the_units_and_back() {
    let code = machine(Language::Rust, &|name| {
        name == "statechart_shape_crossing_sm.rs"
    });
    let unit = "union_shape_minimal::UnionShapeMinimal";
    holds(
        &code,
        &[
            "use super::union_shape_minimal;",
            "use super::shape_radius_minimal;",
            "use super::shape_rect_minimal;",
            // The union handed over.
            &format!("fn call_Extent__v(p0: &{MACHINE_UNION}) -> u16 {{"),
            "match p0 { ",
            &format!("{MACHINE_UNION}::Dot => {unit}::Dot"),
            &format!(
                "{MACHINE_UNION}::Circle(sce_case) => {unit}::Circle(\
                 shape_radius_minimal::ShapeRadiusMinimalPayload {{ radius: sce_case.radius }})"
            ),
            &format!(
                "{MACHINE_UNION}::Rect(sce_case) => {unit}::Rect(\
                 shape_rect_minimal::ShapeRectMinimalPayload {{ width: sce_case.width, height: \
                 sce_case.height }})"
            ),
            // The union taken back.
            &format!(") -> {MACHINE_UNION} {{"),
            "match &r { ",
            &format!("{unit}::Dot => {MACHINE_UNION}::Dot"),
            &format!(
                "{unit}::Circle(sce_case) => {MACHINE_UNION}::Circle(\
                 StatechartShapeCrossingRadiusRecord {{ radius: sce_case.radius }})"
            ),
            // Each call made through its adapter, the variable lent.
            "call_Grown__v(&self.v_shape, ",
            "call_Extent__v(&self.v_shape)",
        ],
    );
}

/// Pinned by `CppTarget::state_adapter`, `AdapterSpec::union_crossing` and
/// `cpp_union_crossing` (`sce-build/src/forge/static_lowering.rs`): the
/// machine's struct is lent and visited case by case into the unit's, a call
/// operator per alternative, the record from the alternative's `value`, and
/// what the algorithm returns visited back into the machine's.
#[test]
fn cpp_maps_the_machines_union_into_the_units_and_back() {
    let code = machine(Language::Cpp, &|name| {
        name == "statechart_shape_crossing_sm.h"
    });
    let unit = "SCE::Generated::UnionShapeMinimal::UnionShapeMinimal";
    holds(
        &code,
        &[
            "#include \"union_shape_minimal.h\"",
            "#include \"shape_radius_minimal.h\"",
            "#include \"shape_rect_minimal.h\"",
            // The union handed over.
            &format!("call_Extent__v(const {MACHINE_UNION} &p0) {{"),
            &format!("[&]() -> {unit} {{ struct sceArms {{ "),
            &format!(
                "{unit} operator()(const {MACHINE_UNION}::Dot &) const {{ return \
                 {unit}{{{unit}::Dot{{}}}}; }} "
            ),
            &format!(
                "{unit} operator()(const {MACHINE_UNION}::Circle &sceCase) const {{ return \
                 {unit}{{{unit}::Circle{{SCE::Generated::ShapeRadiusMinimal::\
                 ShapeRadiusMinimalPayload{{/*radius=*/sceCase.value.radius}}}}}}; }} "
            ),
            "return ::std::visit(sceArms{}, (p0).cases); }()",
            // The union taken back.
            &format!("inline {MACHINE_UNION} call_Grown__v("),
            &format!(
                "{MACHINE_UNION} operator()(const {unit}::Circle &sceCase) const {{ return \
                 {MACHINE_UNION}{{{MACHINE_UNION}::Circle{{StatechartShapeCrossingRadiusRecord{{\
                 /*radius=*/sceCase.value.radius}}}}}}; }} "
            ),
            "return ::std::visit(sceArms{}, (r).cases); }()",
        ],
    );
}

/// Pinned by `SwiftTarget::state_adapter` and `swift_union_crossing`
/// (`sce-build/src/forge/static_lowering.rs`): a closure called where it is
/// written, whose `switch` over the machine's enum builds the unit's case of
/// each, the record from the case's bound payload, and a `switch` over the
/// unit's builds the machine's back, every case an arm of its own.
#[test]
fn swift_maps_the_machines_union_into_the_units_and_back() {
    let code = machine(Language::Swift, &|name| {
        name == "statechart_shape_crossing_sm.swift"
    });
    let unit = "UnionShapeMinimal";
    holds(
        &code,
        &[
            // The union handed over.
            &format!("call_Extent__v(_ p0: {MACHINE_UNION}) -> UInt16 {{"),
            &format!(
                "case {MACHINE_UNION}.rect(let sceCase): return {unit}.rect(ShapeRectMinimalPayload(\
                 width: sceCase.width, height: sceCase.height))"
            ),
            &format!("case {MACHINE_UNION}.dot: return {unit}.dot"),
            &format!(
                "case {MACHINE_UNION}.circle(let sceCase): return {unit}.circle(\
                 ShapeRadiusMinimalPayload(radius: sceCase.radius))"
            ),
            // The union taken back.
            &format!("call_Grown__v(_ p0: {MACHINE_UNION}, _ p1: UInt16) -> {MACHINE_UNION} {{"),
            &format!(
                "case {unit}.circle(let sceCase): return {MACHINE_UNION}.circle(\
                 StatechartShapeCrossingRadiusRecord(radius: sceCase.radius))"
            ),
            &format!("case {unit}.dot: return {MACHINE_UNION}.dot"),
        ],
    );
}

/// Pinned by `CTarget::state_adapter`, `AdapterSpec::union_crossing` and
/// `c11_union_crossing` (`sce-build/src/forge/static_lowering.rs`): a function
/// beside the adapter maps the machine's struct into the unit's by the declared
/// name of the case each answers, a pointer to the record bound to `sce_case`
/// and copied as a record argument is, and another maps what the algorithm
/// returns back; a value in no case ends the process. Each writes the union
/// where its place stands, handed a pointer to the leaving value, and the
/// machine's case is started by its constructor and its record written into
/// it field by field, and the algorithm is lent the union it is handed by its
/// address; the adapter writes the union it answers where the machine holds it
/// and answers its address, which the machine reads it through (docs/adr/0175,
/// D11).
#[test]
fn c11_maps_the_machines_union_into_the_units_and_back() {
    let code = machine(Language::C11, &|name| {
        name == "statechart_shape_crossing_sm.c"
    });
    let machine_union = "statechart_shape_crossing_union_union_shape_minimal_t";
    let unit = "union_shape_minimal_t";
    holds(
        &code,
        &[
            // The union handed over.
            &format!(
                "static inline void call_Extent__v_union_in0({unit} *made, \
                 const {machine_union} *value) {{\n"
            ),
            "    const char *const variant = \
             statechart_shape_crossing_union_union_shape_minimal_variant(value);\n    if (variant \
             == NULL) {\n        SCE_UNREACHED();\n    }\n",
            // The unit's case started where the call's storage holds it and
            // its record written into its member there, as the machine's own
            // case is (docs/adr/0175, D11).
            "    if (sce_text_compare(variant, \"dot\") == 0) {\n        \
             union_shape_minimal_case_dot(&((*made)));\n        return;\n    }\n",
            "    if (sce_text_compare(variant, \"circle\") == 0) {\n        \
             const statechart_shape_crossing_record_radius_t *const sce_case = \
             &value->as.circle;\n        \
             union_shape_minimal_case_circle(&((*made))); \
             memset(&(((*made)).as.circle), 0, sizeof(((*made)).as.circle)); \
             (((*made)).as.circle).radius = (*sce_case).radius;\n        return;\n    }\n",
            // Made in the call's storage the machine holds (docs/adr/0175,
            // D11), never in the adapter's frame ...
            "call_Extent__v_storage_t *s) {\n    call_Extent__v_union_in0(&s->l0, p0);\n",
            // ... from the union the machine lends by its address, never
            // copied into the adapter's frame.
            &format!("call_Extent__v(const {machine_union} *p0, "),
            "call_Extent__v(&(sm->policy.v_shape), ",
            // ... and lent to the algorithm by its address.
            "(&s->l0);\n",
            // The union taken back.
            &format!(
                "static inline void call_Grown__v_union_out({machine_union} *made, \
                 const {unit} *value) {{\n"
            ),
            "        const ShapeRadiusMinimalPayload_t *const sce_case = &value->as.circle;\n        \
             statechart_shape_crossing_union_union_shape_minimal_case_circle(&((*made))); \
             memset(&(((*made)).as.circle), 0, sizeof(((*made)).as.circle)); \
             (((*made)).as.circle).radius = (*sce_case).radius;\n        return;\n",
            // ... written where the machine holds the adapter's answer, whose
            // address the adapter answers (docs/adr/0175, D11).
            &format!("static inline const {machine_union} *call_Grown__v("),
            &format!("{machine_union} *out"),
            // ... from the unit's union the algorithm wrote into the call's
            // storage.
            "    call_Grown__v_union_out(&((*out)), &(s->r));\n    return out;\n}",
            "(*call_Grown__v(",
        ],
    );
    assert!(!code.contains("__typeof__(value.as."), "{code}");
    assert!(!code.contains("sce_made;"), "{code}");
    // No case of the unit is handed back by value.
    assert!(
        !code.contains("(*made) = union_shape_minimal_case_"),
        "{code}"
    );
    assert!(!code.contains("p0_crossed"), "{code}");
    // The storage of each call, which the machine's header declares: the
    // unit's union lent, and the one the algorithm writes back.
    let header = machine(Language::C11, &|name| {
        name == "statechart_shape_crossing_sm.h"
    });
    holds(
        &header,
        &[
            &format!("    {unit} l0;\n}} statechart_shape_crossing_call_Extent__v_storage_t;"),
            &format!("    {unit} r;\n}} statechart_shape_crossing_call_Grown__v_storage_t;"),
        ],
    );
}

/// The module path a Go machine imports the generated packages under.
const GO_PREFIX: &str = "example.com/generated";

/// The Go machine of the fixture, generated through `sce-codegen generate`,
/// the entry that takes the module path a Go statechart that calls an
/// algorithm needs (`--go-module-prefix`).
fn go_machine() -> String {
    let out = tempfile::tempdir().expect("a directory");
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf();
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(&repo_root)
        .args(["generate", "-l", "go", "--go-module-prefix", GO_PREFIX])
        .arg(fixtures().join("statechart_shape_crossing.scxml"))
        .arg("-o")
        .arg(out.path())
        .output()
        .expect("spawn sce-codegen");
    assert!(
        run.status.success(),
        "Go hands a union to an algorithm:\n{}\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    std::fs::read_to_string(out.path().join("statechart_shape_crossing_sm.go"))
        .expect("the Go machine")
}

/// Pinned by `GoTarget::state_adapter`, `AdapterSpec::union_crossing` and
/// `go_union_crossing` (`sce-build/src/forge/static_lowering.rs`): a `switch`
/// over the declared name of the machine's tag builds the unit's case of each
/// by its constructor, the record from the machine's proven read of the case,
/// and a `switch` over the declared name of the unit's tag builds the
/// machine's back; a value in no case panics.
#[test]
fn go_maps_the_machines_union_into_the_units_and_back() {
    let code = go_machine();
    let unit = "sce_union_shape_minimal.UnionShapeMinimal";
    holds(
        &code,
        &[
            &format!("\tsce_union_shape_minimal \"{GO_PREFIX}/union_shape_minimal\"\n"),
            &format!("\tsce_shape_radius_minimal \"{GO_PREFIX}/shape_radius_minimal\"\n"),
            &format!("\tsce_shape_rect_minimal \"{GO_PREFIX}/shape_rect_minimal\"\n"),
            // The union handed over.
            &format!(
                "func sceAdapt_StatechartShapeCrossing_Extent__v(p0 {MACHINE_UNION}) uint16 {{"
            ),
            &format!("\tvar a0 {unit}\n\tswitch p0.Kind().String() {{\n"),
            &format!("\tcase \"dot\":\n\t\ta0 = {unit}Dot()\n"),
            &format!(
                "\tcase \"circle\":\n\t\tsceCase := p0.ProvenCircle()\n\t\ta0 = {unit}Circle(\
                 sce_shape_radius_minimal.ShapeRadiusMinimalPayload{{Radius: sceCase.radius}})\n"
            ),
            &format!(
                "\tcase \"rect\":\n\t\tsceCase := p0.ProvenRect()\n\t\ta0 = {unit}Rect(\
                 sce_shape_rect_minimal.ShapeRectMinimalPayload{{Width: sceCase.width, Height: \
                 sceCase.height}})\n"
            ),
            "\tdefault:\n\t\tpanic(\"a value of union_shape_minimal is in no case of its tag\")\n",
            "\treturn sce_algorithm_shape_extent.AlgorithmShapeExtent(a0)\n",
            // The union taken back.
            &format!(") {MACHINE_UNION} {{"),
            &format!("\tvar out {MACHINE_UNION}\n\tswitch r.Kind().DeclaredName().Proven() {{\n"),
            &format!("\tcase \"dot\":\n\t\tout = {MACHINE_UNION}Dot()\n"),
            &format!(
                "\tcase \"circle\":\n\t\tsceCase := r.ProvenCircle()\n\t\tout = \
                 {MACHINE_UNION}Circle(StatechartShapeCrossingRadiusRecord{{radius: \
                 sceCase.Radius}})\n"
            ),
            // Each call made through its adapter, by the variable's name.
            "sceAdapt_StatechartShapeCrossing_Grown__v(p.vShape, ",
            "sceAdapt_StatechartShapeCrossing_Extent__v(p.vShape)",
        ],
    );
}

/// The fixture with `edit` applied to its text, written beside the documents it
/// imports; what `language` makes of it.
fn edited(
    edit: &dyn Fn(&str) -> String,
    language: Language,
) -> Result<Vec<(String, String)>, String> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for fixture in [
        "shape_kind.scxml",
        "shape_radius_minimal.scxml",
        "shape_rect_minimal.scxml",
        "union_shape_minimal.scxml",
        "algorithm_shape_extent.scxml",
        "algorithm_shape_grown.scxml",
    ] {
        std::fs::copy(fixtures().join(fixture), dir.path().join(fixture)).expect("copy a fixture");
    }
    let text = std::fs::read_to_string(fixtures().join("statechart_shape_crossing.scxml"))
        .expect("the fixture");
    let path = dir.path().join("statechart_shape_crossing.scxml");
    std::fs::write(&path, edit(&text)).expect("write the statechart");
    generated(&path, language)
}

/// A union that may be absent is no union the algorithm takes: its present
/// value is put into a union variable first, which the refusal says.
#[test]
fn a_union_that_may_be_absent_is_refused_as_an_argument_by_name() {
    let refusal = edited(
        &|text| {
            text.replace(
                "    <data id=\"extent\"",
                "    <data id=\"kept\" sce:type=\"optional&lt;union:Shape&gt;\" expr=\"null\"/>\n    \
                 <data id=\"extent\"",
            )
            .replace("expr=\"Extent(shape)\"", "expr=\"Extent(kept)\"")
        },
        Language::Kotlin,
    )
    .expect_err("an optional union is no argument of a union slot");
    assert!(
        refusal.contains("`kept` may be absent, and the algorithm takes a union of `Shape`"),
        "{refusal}"
    );
}

/// Pinned by `PythonTarget::state_adapter`, `AdapterSpec::union_crossing` and
/// `python_union_crossing` (`sce-build/src/forge/static_lowering.rs`): a `dict`
/// of one builder per case, indexed by the declared name of the machine's tag,
/// builds the unit's case of each by its class, the record from the leaving
/// case's `value`, and one indexed by the declared name of the unit's tag
/// builds the machine's back. A `dict` is read by its key, so each builder is
/// held on its own: the entries stand in the union document's order of its
/// cases (`UnionSlot::cases`), which no reading of the map depends on.
#[test]
fn python_maps_the_machines_union_into_the_units_and_back() {
    let code = machine(Language::Python, &|name| {
        name == "statechart_shape_crossing_sm.py"
    });
    let unit = "sce_union_shape_minimal.UnionShapeMinimal";
    holds(
        &code,
        &[
            "from . import union_shape_minimal as sce_union_shape_minimal\n",
            "from . import shape_radius_minimal as sce_shape_radius_minimal\n",
            "from . import shape_rect_minimal as sce_shape_rect_minimal\n",
            // The union handed over.
            "def _call_Extent__v(p0):\n",
            &format!("\"dot\": lambda sce_case: {unit}Dot()"),
            &format!(
                "\"circle\": lambda sce_case: {unit}Circle(\
                 sce_shape_radius_minimal.ShapeRadiusMinimalPayload(radius=sce_case.value.radius))"
            ),
            &format!(
                "\"rect\": lambda sce_case: {unit}Rect(\
                 sce_shape_rect_minimal.ShapeRectMinimalPayload(width=sce_case.value.width, \
                 height=sce_case.value.height))"
            ),
            "}[sce_case.kind.sce_name](sce_case))(p0)",
            // The union taken back.
            "    return (lambda sce_case: {",
            &format!("\"dot\": lambda sce_case: {MACHINE_UNION}Dot()"),
            &format!(
                "\"circle\": lambda sce_case: {MACHINE_UNION}Circle(\
                 StatechartShapeCrossingRadiusRecord(radius=sce_case.value.radius))"
            ),
            &format!(
                "\"rect\": lambda sce_case: {MACHINE_UNION}Rect(\
                 StatechartShapeCrossingRectRecord(width=sce_case.value.width, \
                 height=sce_case.value.height))"
            ),
            "}[sce_case.kind.declared_name()](sce_case))(r)",
            // Each call made through its adapter, by the variable's name.
            "_call_Grown__v(self.v_shape, ",
            "_call_Extent__v(self.v_shape)",
        ],
    );
}

/// Every lane either lowers an algorithm over a union, listed in
/// `ALGORITHM_UNION_BACKENDS` and generating the statechart that hands one a
/// union, or refuses that statechart by the union's name, rather than write a
/// call no unit answers. Every generated lane lowers the crossing today, so the
/// refusing side holds a backend added to `Language::ALL` before its crossing
/// lands. Go is generated through the entry that takes its module path
/// ([`go_machine`]), which a Go statechart that calls an algorithm needs.
#[test]
fn a_lane_that_lowers_no_union_crossing_refuses_the_statechart() {
    let path = fixtures().join("statechart_shape_crossing.scxml");
    for language in Language::ALL.iter().copied() {
        if ALGORITHM_UNION_BACKENDS.contains(&language) {
            if matches!(language, Language::Go) {
                go_machine();
            } else if let Err(refusal) = generated(&path, language) {
                panic!("{language:?} lowers a union crossing and refused one: {refusal}");
            }
            continue;
        }
        let Err(refusal) = generated(&path, language) else {
            panic!("{language:?} generated a statechart that hands an algorithm a union");
        };
        assert!(refusal.contains("union:Shape"), "{language:?}: {refusal}");
    }
}
