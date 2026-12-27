// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A C11 algorithm holds no record, union or optional record of its own in its
//! frame for its caller (docs/adr/0175, D11): it is lent each by a const
//! pointer, writes a record, a union or an optional record it returns, and any
//! value of one that may fail, through the place its caller hands it after the
//! arguments, and answers whether it wrote it where it may fail, its failure
//! recorded in the caller's record after the place. A narrow value of one that
//! may fail is also taken by `<symbol>_take`, declared after the function,
//! which an expression of a caller that may fail calls. What the calls do when
//! they run on a small stack is
//! `c11_integration_a_wide_record_crosses_an_algorithm_on_a_small_stack`
//! (`backends/c/tests/`), over documents of the same shape.

use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

/// The record every algorithm here takes: a text of 262141 bytes and a count.
const WIDE_PAGE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="wide_page" sce:event-name="page.wide">
  <datamodel>
    <data id="text" sce:type="string[262141]" sce:direction="in"/>
    <data id="count" sce:type="uint32" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An algorithm named `name` over `wide_page.scxml`, importing `imports` (each
/// `(the document, its alias)`), whose signature is `signature` and whose body
/// is `body`.
fn algorithm(name: &str, imports: &[(&str, &str)], signature: &str, body: &str) -> String {
    let imports: String = imports
        .iter()
        .map(|(src, alias)| {
            format!("  <sce:import kind=\"algorithm\" src=\"{src}.scxml\" as=\"{alias}\"/>\n")
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="{name}" version="1.0">
  <sce:import kind="event-schema" src="wide_page.scxml" as="Page"/>
{imports}  <sce:signature>
{signature}
  </sce:signature>
  <sce:body>
{body}
  </sce:body>
</scxml>
"#
    )
}

/// The documents every test generates from: the record, and the algorithms that
/// take and give it back, by the name each is written to.
fn documents() -> Vec<(&'static str, String)> {
    vec![
        ("wide_page", WIDE_PAGE.to_string()),
        (
            "page_kept",
            algorithm(
                "page_kept",
                &[],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="record:Page"/>"#,
                r#"    <sce:return expr="page"/>"#,
            ),
        ),
        (
            "page_relayed",
            algorithm(
                "page_relayed",
                &[("page_kept", "kept")],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="record:Page" may-fail="true"/>"#,
                r#"    <sce:require cond="page.count &lt; 100"/>
    <sce:return expr="kept(page)"/>"#,
            ),
        ),
        (
            "page_counted",
            algorithm(
                "page_counted",
                &[],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:param name="stamp" type="uint32"/>
    <sce:return type="uint32" may-fail="true"/>"#,
                r#"    <sce:return expr="page.count + stamp"/>"#,
            ),
        ),
        (
            "page_touched",
            algorithm(
                "page_touched",
                &[("page_relayed", "relayed"), ("page_kept", "kept")],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="uint32" may-fail="true"/>"#,
                r#"    <sce:call target="relayed" args="page"/>
    <sce:var name="copy" type="record:Page" init="kept(page)"/>
    <sce:return expr="copy.count"/>"#,
            ),
        ),
        (
            "page_picked",
            algorithm(
                "page_picked",
                &[],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="optional&lt;record:Page&gt;"/>"#,
                r#"    <sce:var name="found" type="optional&lt;record:Page&gt;" init="null"/>
    <sce:if cond="page.count &gt; 0">
      <sce:assign target="found" expr="page"/>
    </sce:if>
    <sce:return expr="found"/>"#,
            ),
        ),
        (
            "page_first_count",
            algorithm(
                "page_first_count",
                &[("page_picked", "picked")],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="uint32"/>"#,
                r#"    <sce:var name="first" type="optional&lt;record:Page&gt;" init="picked(page)"/>
    <sce:if cond="first !== null">
      <sce:return expr="first.value.count"/>
    </sce:if>
    <sce:return expr="0"/>"#,
            ),
        ),
        (
            "page_present",
            algorithm(
                "page_present",
                &[],
                r#"    <sce:param name="page" type="optional&lt;record:Page&gt;"/>
    <sce:return type="bool"/>"#,
                r#"    <sce:return expr="page !== null"/>"#,
            ),
        ),
        (
            "page_either",
            algorithm(
                "page_either",
                &[("page_present", "present")],
                r#"    <sce:param name="first" type="optional&lt;record:Page&gt;"/>
    <sce:param name="second" type="optional&lt;record:Page&gt;"/>
    <sce:param name="pick" type="bool"/>
    <sce:return type="bool"/>"#,
                r#"    <sce:return expr="present(pick ? first : second)"/>"#,
            ),
        ),
        (
            "page_checked",
            algorithm(
                "page_checked",
                &[],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="record:Page" may-fail="true"/>"#,
                r#"    <sce:require cond="page.count &lt; 100"/>
    <sce:return expr="page"/>"#,
            ),
        ),
        (
            "page_guessed",
            algorithm(
                "page_guessed",
                &[],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:param name="first" type="optional&lt;record:Page&gt;"/>
    <sce:param name="second" type="optional&lt;record:Page&gt;"/>
    <sce:return type="optional&lt;record:Page&gt;" may-fail="true"/>"#,
                r#"    <sce:return expr="page.count + 1 &gt; 3 ? first : second"/>"#,
            ),
        ),
        (
            "page_tested",
            algorithm(
                "page_tested",
                &[("page_picked", "picked")],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="uint8"/>"#,
                r#"    <sce:if cond="picked(page) !== null">
      <sce:return expr="1"/>
    </sce:if>
    <sce:return expr="0"/>"#,
            ),
        ),
        (
            "page_again",
            algorithm(
                "page_again",
                &[],
                r#"    <sce:param name="page" type="optional&lt;record:Page&gt;"/>
    <sce:return type="optional&lt;record:Page&gt;"/>"#,
                r#"    <sce:return expr="page"/>"#,
            ),
        ),
        (
            "page_dropped",
            algorithm(
                "page_dropped",
                &[("page_picked", "picked")],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="uint32"/>"#,
                r#"    <sce:call target="picked" args="page"/>
    <sce:return expr="page.count"/>"#,
            ),
        ),
        (
            "page_forwarded",
            algorithm(
                "page_forwarded",
                &[("page_picked", "picked")],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="optional&lt;record:Page&gt;"/>"#,
                r#"    <sce:return expr="picked(page)"/>"#,
            ),
        ),
        (
            "page_forward_dropped",
            algorithm(
                "page_forward_dropped",
                &[("page_forwarded", "forwarded")],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="uint32"/>"#,
                r#"    <sce:call target="forwarded" args="page"/>
    <sce:return expr="page.count"/>"#,
            ),
        ),
        (
            "page_repicked",
            algorithm(
                "page_repicked",
                &[("page_again", "again")],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="uint32"/>"#,
                r#"    <sce:var name="held" type="optional&lt;record:Page&gt;" init="null"/>
    <sce:assign target="held" expr="page"/>
    <sce:assign target="held" expr="again(held)"/>
    <sce:if cond="held !== null">
      <sce:return expr="held.value.count"/>
    </sce:if>
    <sce:return expr="0"/>"#,
            ),
        ),
        (
            "page_picked_apart",
            algorithm(
                "page_picked_apart",
                &[("page_again", "again")],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="uint32"/>"#,
                r#"    <sce:var name="first" type="optional&lt;record:Page&gt;" init="null"/>
    <sce:var name="held" type="optional&lt;record:Page&gt;" init="null"/>
    <sce:assign target="first" expr="page"/>
    <sce:assign target="held" expr="again(first)"/>
    <sce:if cond="held !== null">
      <sce:return expr="held.value.count"/>
    </sce:if>
    <sce:return expr="0"/>"#,
            ),
        ),
        (
            "page_stamped",
            algorithm(
                "page_stamped",
                &[],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:param name="stamp" type="uint32"/>
    <sce:return type="record:Page"/>"#,
                r#"    <sce:var name="made" type="record:Page">
      <sce:set name="text" expr="page.text"/>
      <sce:set name="count" expr="stamp"/>
    </sce:var>
    <sce:return expr="made"/>"#,
            ),
        ),
        (
            "page_restamped",
            algorithm(
                "page_restamped",
                &[("page_stamped", "stamped")],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:param name="stamp" type="uint32"/>
    <sce:return type="record:Page"/>"#,
                r#"    <sce:return expr="stamped(page, stamp + 1)"/>"#,
            ),
        ),
        (
            "page_restamped_checked",
            algorithm(
                "page_restamped_checked",
                &[("page_stamped", "stamped")],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:param name="stamp" type="uint32"/>
    <sce:return type="record:Page" may-fail="true"/>"#,
                r#"    <sce:return expr="stamped(page, stamp + 1)"/>"#,
            ),
        ),
        (
            "page_held_whole",
            algorithm(
                "page_held_whole",
                &[],
                r#"    <sce:param name="page" type="record:Page"/>
    <sce:return type="uint32"/>"#,
                r#"    <sce:var name="held" type="optional&lt;record:Page&gt;" init="page"/>
    <sce:if cond="held !== null">
      <sce:return expr="held.value.count"/>
    </sce:if>
    <sce:return expr="0"/>"#,
            ),
        ),
    ]
}

/// What `language` makes of the document `name`, written beside the others in
/// a directory of their own: the header's text, or the refusal.
fn generated(name: &str, language: Language) -> Result<String, String> {
    generated_over(WIDE_PAGE, name, language)
}

/// [`generated`] over the record `page` declares.
fn generated_over(page: &str, name: &str, language: Language) -> Result<String, String> {
    let dir = tempfile::tempdir().expect("a directory");
    for (stem, text) in documents() {
        let text = if stem == "wide_page" {
            page.to_string()
        } else {
            text
        };
        std::fs::write(dir.path().join(format!("{stem}.scxml")), text).expect("write a document");
    }
    let path = dir.path().join(format!("{name}.scxml"));
    // Go names an imported algorithm's package under the module that hosts the
    // generated packages, which a Go build is handed.
    let options = ForgeCompileOptions {
        go_module_prefix: (language == Language::Go).then(|| "example.com/probe".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(&path, language, &[], &options)
        .map(|output| {
            output
                .files
                .into_iter()
                .filter(|(file, _)| {
                    language != Language::C11 || file.strip_suffix(".h") == Some(name)
                })
                .map(|(_, text)| text)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .map_err(|e| e.error.to_string())
}

/// The C11 header of `name`, which generates.
fn c11(name: &str) -> String {
    generated(name, Language::C11)
        .unwrap_or_else(|why| panic!("{name} does not generate on C11: {why}"))
}

/// Whether `text` holds `needle`, with `text` in the failure.
fn holds(text: &str, needle: &str) {
    assert!(text.contains(needle), "the unit holds `{needle}`:\n{text}");
}

/// A record taken and returned: lent by a const pointer, and written through the
/// place after it, by a function that answers nothing. Pinned by `c11_lends`,
/// `c11_lent_param` and the C11 arm of `ReturnChannel::value`
/// (`sce-build/crates/emit/src/forge/generator.rs`).
#[test]
fn a_c11_algorithm_is_lent_a_record_and_writes_the_one_it_returns_through_its_callers_place() {
    let text = c11("page_kept");
    holds(
        &text,
        "static inline void page_kept(const WidePagePayload_t *page, \
         WidePagePayload_t *SCE_RESTRICT sce_out_) {",
    );
    // docs/adr/0175, D11: the place is `restrict`, the record lent is not, and
    // the header states the rule the place carries, before the function: no
    // argument overlaps the place it writes. Pinned by `c_declaration`, the
    // declaration of `C11_OUT` in `render_algorithm` and the
    // `c11_out_declared` arm of
    // `tools/codegen/templates/forge/c/algorithm.h.jinja2`.
    holds(
        &text,
        "/* docs/adr/0175, D11: no argument overlaps the place `sce_out_` points to.\n \
         * The function writes that place part by part while it still reads its\n \
         * arguments, so `sce_out_` is restrict (SCE_RESTRICT, sce/portability.h). */\n\
         static inline void page_kept(",
    );
    assert!(
        !text.contains("SCE_RESTRICT page"),
        "a record lent is no restrict pointer:\n{text}"
    );
    // The macro, not the keyword: C++ has no `restrict`, and a C++ unit
    // includes this header too (`c11_cxx_consumption.rs`).
    holds(
        &text,
        "#include \"sce/portability.h\"  /* SCE_RESTRICT, the place the function writes, \
         docs/adr/0175 D11 */\n",
    );
    assert!(
        !text.contains(" restrict sce_out_") && !text.contains("*restrict "),
        "the C keyword written where a C++ unit reads it:\n{text}"
    );
    holds(
        &text,
        "    if (sce_out_ != NULL) {\n        (*sce_out_) = (*page);\n    }\n    return;\n}",
    );
    // The name a caller that keeps none of the value declares its place by.
    holds(&text, "typedef WidePagePayload_t page_kept_value_t;");
    assert!(
        !text.contains("WidePagePayload_t page)"),
        "no record in the frame:\n{text}"
    );
    assert!(
        !text.contains("page_kept_result_t"),
        "no result struct:\n{text}"
    );
}

/// A record returned by one that may fail, by a call of another: the callee is
/// handed the pointer the caller was lent and the place the caller was handed,
/// and the function answers whether it wrote the record, its failure recorded in
/// the caller's record after the place. Pinned by `expr::transpile_c11_written_call`
/// and `ReturnChannel::c11_written`.
#[test]
fn a_c11_algorithm_that_may_fail_hands_its_place_on_to_the_algorithm_it_returns_the_call_of() {
    let text = c11("page_relayed");
    holds(
        &text,
        "static inline bool page_relayed(const WidePagePayload_t *page, \
         WidePagePayload_t *SCE_RESTRICT sce_out_, \
         sce_forge_algorithm_failure_t *sce_caller_failure_) {",
    );
    holds(&text, "page_kept(page, sce_out_);\n");
    holds(&text, "return true;");
    holds(&text, "sce_forge_algorithm_fail(sce_caller_failure_, ");
    assert!(
        !text.contains("page_relayed_take("),
        "a record has no take:\n{text}"
    );
    // Every other lane returns the value the call answers (SCE_FORGE.md
    // §4.12, the record's return).
    let rust = generated("page_relayed", Language::Rust)
        .unwrap_or_else(|why| panic!("Rust returns the call's record: {why}"));
    holds(&rust, "page_kept(");
}

/// A record returned as the whole call of an algorithm is judged as any call
/// is: an argument that can overflow, in an algorithm that declares no
/// `may-fail`, is refused on every lane, as it is in a record local's init.
/// Pinned by the record return of `int_ranges::Analysis::statement`
/// (`sce-build/src/forge/int_ranges.rs`), which reads a record returned by
/// name as no value and the call as one.
#[test]
fn a_record_returned_as_a_call_has_its_arguments_judged() {
    for language in [Language::C11, Language::Rust] {
        let why = generated("page_restamped", language)
            .expect_err("the argument can overflow and the algorithm declares no may-fail");
        assert!(
            why.contains("`stamp + 1` can overflow (uint32)") && why.contains("may-fail"),
            "{language:?}: the refusal names the argument: {why}"
        );
    }
}

/// A record returned as the call of another by one that may fail, whose
/// argument can fail: C11 computes the argument into a local of the type the
/// callee declares its parameter in and reads its failure before the call
/// writes the caller's place, so a body that answers `false` leaves the place
/// as its caller handed it (SCE_FORGE.md §3.4.1); the call reads the local, and
/// what is left of it that can fail is the callee's own failure. Pinned by
/// `expr::transpile_c11_returned_call` and `c11_returned_call`
/// (`sce-build/crates/emit/src/forge/generator.rs`); what the call does when it runs is
/// `c11_integration_a_wide_record_crosses_an_algorithm_on_a_small_stack`. Every
/// other lane returns the value the call answers and writes no place of its
/// caller: C++ and Go hold the value in a local and read the failure before
/// they return it (`ReturnChannel::value`), Rust passes the failure of the
/// argument on before the call is made. C++ holds the record of each of the
/// two algorithms on one stack, so it is asked over a record of 65536 bytes,
/// and refuses the one of 262141 that C11 writes where its caller holds it
/// (docs/adr/0086, section 16.12).
#[test]
fn a_c11_return_reads_the_failure_of_an_argument_before_the_call_writes_its_callers_place() {
    let text = c11("page_restamped_checked");
    let held = "uint32_t sce_arg_1 = sce_forge_checked_add_u32(&sce_failure_, stamp, ";
    let call = "page_stamped(page, sce_arg_1, sce_out_);\n";
    holds(&text, held);
    holds(&text, call);
    let held_at = text.find(held).expect("the argument is held");
    let read_at = text[held_at..]
        .find("if (sce_failure_.failed) {")
        .map(|at| held_at + at)
        .expect("the failure is read after the argument is computed");
    let call_at = text.find(call).expect("the call is made");
    assert!(
        read_at < call_at,
        "the failure of the argument is read before the call writes the place:\n{text}"
    );
    assert!(
        !text.contains("page_stamped(page, sce_forge_checked_add_u32("),
        "the call computes no argument that can fail:\n{text}"
    );
    let refused = generated("page_restamped_checked", Language::Cpp)
        .expect_err("two algorithms' records of 262141 bytes pass C++'s stack");
    holds(&refused, "past the stack budget of 524288 bytes");
    let narrower = WIDE_PAGE.replace("string[262141]", "string[65536]");
    let cpp = generated_over(&narrower, "page_restamped_checked", Language::Cpp)
        .unwrap_or_else(|why| panic!("C++ returns the call's record: {why}"));
    assert_in_order(
        &cpp,
        &[
            "sce_value_ = ",
            "if (sce_failure_.failed()) return ",
            "::success(sce_value_);",
        ],
    );
    let go = generated("page_restamped_checked", Language::Go)
        .unwrap_or_else(|why| panic!("Go returns the call's record: {why}"));
    assert_in_order(
        &go,
        &[
            "var sceReturned ",
            "if sceFailure.Failed() {",
            "return sceReturned, nil",
        ],
    );
    let rust = generated("page_restamped_checked", Language::Rust)
        .unwrap_or_else(|why| panic!("Rust returns the call's record: {why}"));
    holds(&rust, "page_stamped(");
    holds(&rust, "return Ok(");
}

/// Whether `text` holds each of `needles`, each after the one before it, with
/// `text` in the failure.
fn assert_in_order(text: &str, needles: &[&str]) {
    let mut from = 0;
    for needle in needles {
        let at = text[from..]
            .find(needle)
            .unwrap_or_else(|| panic!("the unit holds `{needle}` after byte {from}:\n{text}"));
        from += at + needle.len();
    }
}

/// A number returned by one that may fail: written through the place, and taken by
/// the `_take` declared after the function, which hands the arguments on and
/// answers the number, or a zero where the call failed, never what the
/// algorithm wrote into the place before its failure, which the caller's
/// expression may read before its statement returns the failure. Pinned by
/// `c11_algorithm_take`.
#[test]
fn a_c11_algorithm_that_may_fail_writes_a_number_through_its_place_and_declares_its_take() {
    let text = c11("page_counted");
    holds(
        &text,
        "static inline bool page_counted(const WidePagePayload_t *page, uint32_t stamp, \
         uint32_t *SCE_RESTRICT sce_out_, \
         sce_forge_algorithm_failure_t *sce_caller_failure_) {",
    );
    holds(&text, "(*page).count");
    // The number is computed into a local and its failure read before the
    // place takes it, so a call that fails leaves the place as it was handed.
    holds(&text, "    {\n        uint32_t sce_value_ = ");
    holds(
        &text,
        "\n        if (sce_failure_.failed) { sce_forge_algorithm_fail(sce_caller_failure_, \
         sce_failure_.error); return false; }\n        \
         (*sce_out_) = sce_value_;\n        return true;\n    }\n}",
    );
    assert!(
        !text.contains("(*sce_out_) = (*page)"),
        "no number is computed where the caller's place stands:\n{text}"
    );
    holds(
        &text,
        "static inline uint32_t page_counted_take(sce_forge_algorithm_failure_t *sce_failure_, \
         const WidePagePayload_t *page, uint32_t stamp) {\n    \
         uint32_t sce_value_ = (uint32_t)0;\n    \
         if (!page_counted(page, stamp, &sce_value_, sce_failure_)) {\n        \
         return (uint32_t)0;\n    }\n    \
         return sce_value_;\n}",
    );
}

/// A record returned by name by one that may fail: a name records no failure,
/// so the place takes it as the last statement and the body answers that it
/// wrote it, with no failure read after the place was written, where its
/// caller hands one. Pinned by the wide arm of `ReturnChannel::value`.
#[test]
fn a_c11_algorithm_that_may_fail_writes_a_record_by_name_as_its_last_statement() {
    let text = c11("page_checked");
    holds(
        &text,
        "static inline bool page_checked(const WidePagePayload_t *page, \
         WidePagePayload_t *SCE_RESTRICT sce_out_, \
         sce_forge_algorithm_failure_t *sce_caller_failure_) {",
    );
    holds(
        &text,
        "    if (sce_out_ != NULL) {\n        (*sce_out_) = (*page);\n    }\n    return true;\n}",
    );
}

/// A wide value returned whole by an expression that can fail has no place to
/// be computed in before its failure is read: the caller's place would hold
/// part of it after the call failed. C11 refuses it by name. Pinned by the
/// refusal in the return of `lower_algorithm_stmt`.
#[test]
fn a_c11_algorithm_is_refused_a_wide_return_whose_expression_can_fail() {
    let why = generated("page_guessed", Language::C11).expect_err("C11 refuses the return");
    assert!(
        why.contains("returned whole by an expression that can fail"),
        "the refusal names the return: {why}"
    );
}

/// A caller writes the record a callee returns into the local it declares, and a
/// call made for its failure alone hands the callee no place, so no frame holds
/// a record the caller keeps none of. Pinned by `c11_written_call` and
/// `c11_called_for_nothing`.
#[test]
fn a_c11_caller_names_the_place_each_record_a_call_returns_is_written_in() {
    let text = c11("page_touched");
    holds(&text, "WidePagePayload_t copy = {0};\n");
    holds(&text, "page_kept(page, &copy);\n");
    holds(
        &text,
        "    (void)page_relayed(page, NULL, &sce_failure_);\n",
    );
    assert!(
        !text.contains("sce_discarded_") && !text.contains("page_relayed_value_t"),
        "no place of the record a call is made for nothing but its failure:\n{text}"
    );
}

/// An optional record returned: written through the place, which a caller's
/// local is, and a local of it the algorithm returns built in that place.
#[test]
fn a_c11_caller_names_the_place_an_optional_record_a_call_returns_is_written_in() {
    let picked = c11("page_picked");
    holds(
        &picked,
        "static inline void page_picked(const WidePagePayload_t *page, \
         sce_optional_record_WidePagePayload_t *SCE_RESTRICT sce_out_) {",
    );
    // docs/adr/0175, D11: the local it returns is built where its caller's
    // place stands from its declaration on, so no frame holds it, and its
    // return writes nothing more (`c11_returned_in_place`). Its absent value
    // and the present one are written there part by part, never a value the
    // optional's constructor hands back (`c11_written`).
    holds(
        &picked,
        "    { memset(&((*sce_out_)), 0, sizeof((*sce_out_))); }\n",
    );
    holds(
        &picked,
        "{ memset(&((*sce_out_)), 0, sizeof((*sce_out_))); ((*sce_out_)).value = (*page); \
         ((*sce_out_)).present = true; }",
    );
    assert!(
        !picked.contains("= sce_optional_record_WidePagePayload_none()")
            && !picked.contains("= sce_optional_record_WidePagePayload_some("),
        "no optional record handed back by its constructor:\n{picked}"
    );
    holds(&picked, "#include \"sce/mem.h\"");
    holds(&picked, "    return;\n}");
    assert!(
        !picked.contains("WidePagePayload_t found") && !picked.contains("= found;"),
        "no optional record in the frame:\n{picked}"
    );
    let text = c11("page_first_count");
    holds(
        &text,
        "sce_optional_record_WidePagePayload_t first = {0};\n",
    );
    holds(&text, "page_picked(page, &first);\n");
    // Every other lane takes the value the call answers into the local.
    let rust = generated("page_first_count", Language::Rust)
        .unwrap_or_else(|why| panic!("Rust takes the call's optional record: {why}"));
    holds(&rust, "page_picked(");
}

/// An optional record local starts absent or takes whole the optional record a
/// call answers; a record put into it by name is written where the algorithm
/// runs, never at its declaration, on every lane. Pinned by the `<sce:var>`
/// arm of `narrowing::AlgorithmWalk::statement`
/// (`sce-build/src/forge/narrowing.rs`).
#[test]
fn an_optional_record_local_takes_no_record_by_name_where_it_is_declared() {
    for language in [Language::C11, Language::Rust] {
        let why = generated("page_held_whole", language)
            .expect_err("an optional record local starts absent or takes a call");
        assert!(
            why.contains("the initial value `page`") && why.contains("which starts absent"),
            "{language:?}: the refusal names the initial value: {why}"
        );
    }
}

/// A call whose optional record is written where a place stands cannot stand
/// inside an expression, which names no place: C11 refuses it there by name,
/// where a lane that returns the value generates it. Pinned by the refusal in
/// `expr::lower_c11_algorithm_call`.
#[test]
fn a_c11_call_of_an_algorithm_that_writes_a_wide_value_is_refused_inside_an_expression() {
    let why = generated("page_tested", Language::C11).expect_err("C11 refuses the call");
    assert!(
        why.contains("a call of `picked`") && why.contains("inside an expression"),
        "the refusal names the call: {why}"
    );
    generated("page_tested", Language::Rust)
        .unwrap_or_else(|why| panic!("Rust takes the call where it stands: {why}"));
}

/// A call made for nothing but its failure hands no place, so an algorithm that
/// builds the value it returns where its caller's place stands, a local of its
/// own (`page_picked`) or the call it returns whole of one that does
/// (`page_forwarded`), would have nowhere to build it: C11 refuses the call by
/// name (`codegen/c11-unkept-value-has-no-place`), where a lane that returns
/// the value takes it. Pinned by the refusal in the call statement of
/// `lower_algorithm_stmt` and by `static_imports::c11_builds_in_place`.
#[test]
fn a_c11_call_made_for_nothing_is_refused_an_algorithm_that_builds_its_value_in_place() {
    for (caller, callee, symbol) in [
        ("page_dropped", "picked", "page_picked("),
        ("page_forward_dropped", "forwarded", "page_forwarded("),
    ] {
        let why =
            generated(caller, Language::C11).expect_err("C11 refuses the call made for nothing");
        assert!(
            why.contains(&format!(
                "`{callee}` builds the optional<record:Page> it returns"
            )) && why.contains("a call made for nothing but its failure hands no place"),
            "{caller}: the refusal names the call and the value: {why}"
        );
        // A record argument of an `<sce:call>` is handed by its name, as an
        // argument of the expression form's call is (`Position::RecordArgument`,
        // `sce-build/src/forge/expr.rs`).
        let rust = generated(caller, Language::Rust)
            .unwrap_or_else(|why| panic!("{caller}: Rust takes the call: {why}"));
        holds(&rust, symbol);
    }
    // One that hands its place on to an algorithm that builds nothing in it is
    // still called for nothing, handed no place.
    let touched = c11("page_touched");
    holds(&touched, "(void)page_relayed(page, NULL, &sce_failure_);");
}

/// An assignment of an optional record a call returns, whose argument lent by
/// its address reads the variable assigned, would have the call write what it
/// reads: C11 refuses it by name
/// (`codegen/c11-wide-assignment-aliases-argument`), where a lane that hands
/// the value takes it; an argument that reads another variable is written as
/// before. Pinned by the refusal in the assignment of `lower_algorithm_stmt`
/// and by `expr::c11_lent_argument_reading`.
#[test]
fn a_c11_assignment_is_refused_a_call_whose_lent_argument_reads_the_place_assigned() {
    let why = generated("page_repicked", Language::C11).expect_err("C11 refuses the assignment");
    assert!(
        why.contains("the call of `again` writes the value it returns where `held` stands")
            && why.contains("its argument `held` reads `held`"),
        "the refusal names the place, the call and the argument: {why}"
    );
    generated("page_repicked", Language::Rust)
        .unwrap_or_else(|why| panic!("Rust takes the assignment: {why}"));
    let apart = c11("page_picked_apart");
    holds(&apart, "page_again(");
    holds(&apart, ", &held);\n");
}

/// An optional record no place holds, a conditional over two, has no address
/// a C11 algorithm could be lent it by: C11 refuses it by name, where a lane
/// that hands the value generates it. Pinned by `expr::lend_c11_argument`.
#[test]
fn a_c11_call_is_refused_an_optional_record_no_place_holds() {
    let why = generated("page_either", Language::C11).expect_err("C11 refuses the argument");
    assert!(
        why.contains("present") && why.contains("no place holds"),
        "the refusal names the call and the value: {why}"
    );
}

/// An optional record the caller is lent itself is handed on as the pointer it
/// was lent by, never as the address of what the pointer names. Pinned by the
/// lent arm of `expr::lend_c11_argument`.
#[test]
fn a_c11_caller_hands_on_the_pointer_it_was_lent() {
    let text = c11("page_present");
    holds(
        &text,
        "static inline bool page_present(const sce_optional_record_WidePagePayload_t *page) {",
    );
    // It writes through no `sce_out_`, so its header states no rule of one.
    assert!(
        !text.contains("no argument overlaps the place"),
        "no rule of a place the function does not write:\n{text}"
    );
    let relayed = c11("page_relayed");
    assert!(
        !relayed.contains("&(*page)"),
        "the lent pointer is handed as it is:\n{relayed}"
    );
}

/// A statechart's call of an algorithm, through the adapter the machine
/// declares for it: a record the machine holds is made in the algorithm's type
/// in the call's storage the machine holds and lent by its address, and a
/// record an algorithm that may fail returns is written into that storage too,
/// never a local of the adapter, its failure into the statement's record the
/// machine hands the adapter last. The adapter writes the machine's record
/// where the machine holds its answer and answers the address, which the
/// machine reads it through, never a record returned by value; held to
/// `sce-build/tests/fixtures/static_datamodel/static_state_algorithm.scxml`.
/// Pinned by `CTarget::state_adapter`, `CTarget::adapter_answer`,
/// `CTarget::hand_call_storage` and `CTarget::scratch`
/// (`sce-build/src/forge/static_lowering.rs`).
#[test]
fn a_c11_machine_lends_an_algorithm_the_record_it_makes_and_names_the_place_it_writes() {
    let text = state_algorithm_c11();
    let total = "static_state_algorithm_record_total_t";
    let storage = "static_state_algorithm_call_Bump__v_storage_t";
    // The record lent and the record written back are members of the call's
    // storage, in the algorithm's type.
    holds(
        &text,
        &format!("    SchemaTotalPayload_t l0;\n    SchemaTotalPayload_t r;\n}} {storage};"),
    );
    holds(
        &text,
        &format!("static inline const {total} *call_Bump__v("),
    );
    holds(
        &text,
        &format!("{storage} *s, {total} *out, sce_forge_algorithm_failure_t *failure) {{\n"),
    );
    // The machine lends the adapter its own record by its address, which the
    // adapter reads through and never copies into its frame.
    holds(&text, &format!("call_Bump__v(const {total} *p0, "));
    holds(&text, "(s->l0).count = (*p0).count");
    holds(
        &text,
        "    memset(&(s->l0), 0, sizeof(s->l0)); (s->l0).count = ",
    );
    holds(
        &text,
        "(&s->l0, p1, &s->r, failure)) {\n        memset(out, 0, sizeof(*out));\n        \
         return out;\n    }\n",
    );
    holds(&text, "s->r.count");
    holds(&text, "    return out;\n}");
    // The machine hands the call's storage, the place it holds the answer in
    // and the statement's failure record, and reads the record through the
    // address answered.
    holds(&text, "(*call_Bump__v(");
    holds(
        &text,
        "&sm->scratch.call.call_Bump__v, &sm->scratch.answered.call_Bump__v, &sce_failure_))",
    );
    holds(&text, &format!("        {total} call_Bump__v;\n"));
    holds(&text, "    } answered;\n");
    for gone in [
        "call_Bump__v_take(",
        "call_Bump__v_result_t",
        "sce_f.error",
        "p0_lent",
        "    SchemaTotalPayload_t r;\n    if",
    ] {
        assert!(
            !text.contains(gone),
            "no adapter answers a result by value: `{gone}`\n{text}"
        );
    }
}

/// What C11 writes for `static_state_algorithm.scxml`
/// (`sce-build/tests/fixtures/static_datamodel/`): its sources and headers, one
/// text.
fn state_algorithm_c11() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/static_datamodel/static_state_algorithm.scxml");
    let files = sce_build::compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &sce_build::find_template_dir_for(Language::C11),
        Language::C11,
    )
    .unwrap_or_else(|e| panic!("the machine generates on C11: {e:?}"))
    .files;
    files
        .iter()
        .filter(|(name, _)| name.ends_with(".c") || name.ends_with(".h"))
        .map(|(_, code)| code.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// An adapter that answers a narrow value still lends the algorithm the record
/// it makes from the machine's where the machine holds the call's storage, not
/// in a local of its own: `AmountOf`, asked of the payload in a guard, makes
/// the algorithm's entry in `s->l0` and hands its address, and the machine
/// hands the guard's call the storage. The adapter is `call_AmountOf__p`, its
/// argument the payload (`p` of `STATE_CODES`, `sce-build/src/forge/type_ctx.rs`),
/// not a variable of the machine (`v`). Pinned by the record arm of
/// `CTarget::state_adapter`, `CTarget::adapter_storage` and the storage
/// `CTarget::hand_call_storage` hands (`sce-build/src/forge/static_lowering.rs`,
/// docs/adr/0175, D11).
#[test]
fn a_c11_adapter_lends_a_record_from_the_calls_storage_where_it_answers_a_number() {
    let text = state_algorithm_c11();
    let storage = "static_state_algorithm_call_AmountOf__p_storage_t";
    holds(
        &text,
        &format!("    SchemaEntryPayload_t l0;\n}} {storage};"),
    );
    holds(
        &text,
        &format!("{storage} *s) {{\n    memset(&(s->l0), 0, sizeof(s->l0));"),
    );
    holds(&text, "(&s->l0);\n    return r;\n}");
    holds(&text, "&sm->scratch.call.call_AmountOf__p)");
    assert!(
        !text.contains("SchemaEntryPayload_t p0_lent"),
        "no adapter makes the algorithm's record in its own frame:\n{text}"
    );
}
