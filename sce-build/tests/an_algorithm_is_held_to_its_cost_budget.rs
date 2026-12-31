// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a call of an algorithm costs is a term of the bounds its document
//! states, built by syntax-directed rules (docs/adr/0169, D2 item 5): a
//! sequence costs the sum of its statements, a branch its condition and the
//! larger of its arms, a walk of `x` `|x| * (1 + body)`, a loop its `max-iter`
//! passes and one test more, or fewer passes where its condition counts them,
//! and a call the callee's term read at the arguments. Its value at the build's limits is held to the budget the
//! signature declares, or to the default of a call, 2^24 ticks, and a body past
//! it is refused (`obligation/cost-over-budget`) on every backend and in the
//! Interpreter, the term and its value in the message.
//!
//! * `pairs`: a walk of `known` (4096 bytes) inside a walk of `known`, 117452806
//!   ticks, refused.
//! * `pairs_budgeted`: the same body, which declares 2^27 ticks: generated.
//! * `xor_framed`: a call of `xor_all` read at the frame it hands it.
//! * `pairs_relayed`: a call of `pairs_checked`, which calls `pairs_budgeted`,
//!   a document only `pairs_checked` imports: refused.

use std::path::{Path, PathBuf};

use sce_build::forge::budget::DeclaredBudget;
use sce_build::forge::cost_term::{
    check, check_generic, document_cost, AlgorithmCost, ImportCost, DEFAULT_CALL_BUDGET,
};
use sce_build::forge::diagnostic::{DiagnosticCode, Stage, ToDiagnostics};
use sce_build::forge::import_source::{imported_src, ImportFailure};
use sce_build::forge::iteration_bound::IterationBound;
use sce_build::forge::model::{AlgorithmModel, AlgorithmStmt, ForgeDocument, ParsedForge};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::static_js::lower_algorithm_document;
use sce_build::forge::type_param::{Arguments, BoundArgument};
use sce_build::forge::value_type::Bound;
use sce_build::generator::Language;
use sce_build::limits::Limits;
use sce_build::{DocumentLabel, ForgeCompileOptions};

const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "probe",
    diagnostic_label: "probe.scxml",
};

/// The term of `pairs` as a refusal prints it.
const PAIRS_TERM: &str = "7*|known|^2 + 3*|known| + 6";

/// Its value at the 4096 bytes `known` states.
const PAIRS_VALUE: u128 = 7 * 4096 * 4096 + 3 * 4096 + 6;

/// The fixture `name`, under `sce-build/tests/fixtures/cost_budget`.
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/cost_budget")
        .join(format!("{name}.scxml"))
}

fn parse(text: &str) -> ParsedForge {
    parse_forge_with_imports(text, LABEL)
        .unwrap_or_else(|e| panic!("the document parses: {e:?}\n{text}"))
        .expect("a forge document")
}

/// What a call of the algorithm `text` costs, its imports read beside the
/// fixtures.
fn cost_of(text: &str) -> AlgorithmCost {
    let parsed = parse(text);
    match document_cost(
        &parsed.document,
        &parsed.imports,
        &fixture("pairs").with_file_name(""),
    ) {
        Some(ImportCost::Algorithm(cost)) => cost,
        other => panic!("an algorithm has a cost: {other:?}"),
    }
}

/// An algorithm `probe` with `params` (each a `<sce:param>`), a `uint16`
/// return and `body`.
fn algorithm(params: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe" version="1.0">
  <sce:signature>
{params}
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:var name="s" type="uint16" init="0"/>
{body}
    <sce:return expr="s"/>
  </sce:body>
</scxml>
"#
    )
}

/// The ticks every probe spends outside `body`: its local, 2, and its return, 2.
const FRAME: u128 = 4;

const DATA: &str = r#"    <sce:param name="data" type="bytes[64]"/>"#;

/// The term of `probe` with `body`, and its value at the build.
fn term_of(params: &str, body: &str) -> (String, Option<u128>) {
    let cost = cost_of(&algorithm(params, body));
    (cost.term.to_string(), cost.term.at_build())
}

#[test]
fn a_sequence_costs_the_sum_of_its_statements() {
    // Two assignments of three nodes each, a tick each besides.
    let (term, value) = term_of(
        "",
        r#"    <sce:assign target="s" expr="s + 1"/>
    <sce:assign target="s" expr="s * 2"/>"#,
    );
    assert_eq!(term, (FRAME + 8).to_string());
    assert_eq!(value, Some(FRAME + 8));
}

#[test]
fn a_branch_costs_its_condition_and_its_larger_arm() {
    // 1 + `s > 3` (3) + the larger of 8 and 2.
    let (term, _) = term_of(
        "",
        r#"    <sce:if cond="s > 3">
      <sce:assign target="s" expr="s + 1"/>
      <sce:assign target="s" expr="s + 2"/>
      <sce:else>
        <sce:assign target="s" expr="0"/>
      </sce:else>
    </sce:if>"#,
    );
    assert_eq!(term, (FRAME + 12).to_string());
}

#[test]
fn a_walk_costs_its_length_times_one_round() {
    // 1 + `data` (1) + |data| * (1 + `s = s ^ b` (4)).
    let (term, value) = term_of(
        DATA,
        r#"    <sce:foreach item="b" in="data">
      <sce:assign target="s" expr="s ^ b"/>
    </sce:foreach>"#,
    );
    assert_eq!(term, format!("5*|data| + {}", FRAME + 2));
    assert_eq!(value, Some(5 * 64 + FRAME + 2));
}

#[test]
fn a_walk_inside_a_walk_costs_a_square() {
    // The inner walk, 5*|data| + 2, is the outer one's round with its tick.
    let (term, value) = term_of(
        DATA,
        r#"    <sce:foreach item="a" in="data">
      <sce:foreach item="b" in="data">
        <sce:assign target="s" expr="s ^ b"/>
      </sce:foreach>
    </sce:foreach>"#,
    );
    assert_eq!(term, format!("5*|data|^2 + 3*|data| + {}", FRAME + 2));
    assert_eq!(value, Some(5 * 64 * 64 + 3 * 64 + FRAME + 2));
}

#[test]
fn a_loop_costs_its_max_iter_passes_and_one_test_more() {
    // 1 + 11 tests of `s < 10` (3) + 10 passes of `s = s + 1` (4).
    let (term, _) = term_of(
        "",
        r#"    <sce:while cond="s &lt; 10" max-iter="10">
      <sce:assign target="s" expr="s + 1"/>
    </sce:while>"#,
    );
    assert_eq!(term, (FRAME + 1 + 11 * 3 + 10 * 4).to_string());
}

/// A loop whose condition counts its passes, a counter that starts at 0, rises
/// by one at the top of its body and stays below `len(data)`, makes at most
/// `|data|` passes, fewer than its `max-iter`; a conjunct that counts nothing
/// (`s` never rises) is passed over for one that does. Turns red if the
/// passes are read from `max-iter` again (`Analysis::counted`), or a
/// conjunct of `&&` or the bound `E > v` is not read (`conjuncts_of`,
/// `below`).
#[test]
fn a_loop_whose_condition_counts_its_passes_costs_those_passes() {
    // 1 + `i = 0` (2) + the loop's own 1 + its last test, `s < 1000` (3) and
    // `len(data) > i` (4) and the `&&` (1), and |data| passes of the test
    // (8) and `i = i + 1` (4).
    let (term, value) = term_of(
        DATA,
        r#"    <sce:var name="i" type="uint32" init="0"/>
    <sce:while cond="s &lt; 1000 &amp;&amp; len(data) &gt; i" max-iter="100">
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>"#,
    );
    assert_eq!(term, format!("12*|data| + {}", FRAME + 2 + 9));
    assert_eq!(value, Some(12 * 64 + FRAME + 2 + 9));
}

/// The triangular walk of every pair: a counter that starts one past the
/// counter of the loop around it makes `|data| - 1 - i` passes at the `i`th
/// pass of that loop, `C(|data|, 2) = |data|(|data|-1)/2` passes in all, where
/// the rule that multiplies the passes of the two loops counts `|data|^2`, as
/// it still does for an inner counter that starts at 0 each time. Turns red if
/// the inner passes are not summed over the outer loop's
/// (`Analysis::summed_passes`), or their sum is not the count of pairs
/// (`Term::pairs`).
#[test]
fn a_loop_that_starts_past_its_outer_counter_costs_the_pairs() {
    let nested = |start: &str| {
        format!(
            r#"    <sce:var name="i" type="uint32" init="0"/>
    <sce:while cond="i &lt; len(data)" max-iter="64">
      <sce:var name="j" type="uint32" init="{start}"/>
      <sce:while cond="j &lt; len(data)" max-iter="64">
        <sce:assign target="s" expr="s ^ 1"/>
        <sce:assign target="j" expr="j + 1"/>
      </sce:while>
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>"#
        )
    };
    // `i = 0` (2), the outer loop's own 5, a pass of it the test (4), `j`'s
    // start (4), the inner loop's own 5 and `i = i + 1` (4): 17; a pass of
    // the inner loop the test (4), `s ^ 1` (4) and `j = j + 1` (4): 12.
    let (term, value) = term_of(DATA, &nested("i + 1"));
    assert_eq!(term, format!("12*C(|data|,2) + 17*|data| + {}", FRAME + 7));
    assert_eq!(value, Some(12 * (64 * 63 / 2) + 17 * 64 + FRAME + 7));
    // Started at 0, `j`'s start costs 2 and the passes multiply.
    let (term, value) = term_of(DATA, &nested("0"));
    assert_eq!(term, format!("12*|data|^2 + 15*|data| + {}", FRAME + 7));
    assert_eq!(value, Some(12 * 64 * 64 + 15 * 64 + FRAME + 7));
}

/// A loop whose body writes what its bound reads, or raises its counter only
/// in a branch, counts nothing by its condition: it is held to its
/// `max-iter`, 40 and 100 passes, where the same loop with the write before
/// it, or the raise at its top, makes 16 and `|data|`. Turns red if a bound
/// the body writes is read as fixed (`Analysis::loop_bound`), or a counter
/// raised in a branch as one that rises each pass (`rises`).
#[test]
fn a_loop_whose_bound_moves_or_whose_counter_may_stand_is_held_to_its_max_iter() {
    // A body that may fail: an append past the list's 16 elements fails the
    // call. A body that appends to a list returns it (SCE_FORGE.md 4.12).
    let appending = |before: &str, inside: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe" version="1.0">
  <sce:signature>
    <sce:return type="list&lt;uint8&gt;[16]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;uint8&gt;[16]"/>
    <sce:var name="i" type="uint32" init="0"/>
{before}
    <sce:while cond="i &lt; len(out)" max-iter="40">
{inside}
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#
        )
    };
    let append = r#"      <sce:append target="out" expr="1"/>"#;
    // `out` (1), `i = 0` (2), the return of `out` (2) and of its sixteen
    // numbers, and the loop's own 5: 26. The append is its contract over one element (2) and its expression
    // (1).
    let moving = cost_of(&appending("", append));
    assert_eq!(moving.term.to_string(), (26 + 40 * (4 + 3 + 4)).to_string());
    let fixed = cost_of(&appending(append, ""));
    assert_eq!(fixed.term.to_string(), (26 + 3 + 16 * (4 + 4)).to_string());

    let raised = |raise: &str| {
        format!(
            r#"    <sce:var name="i" type="uint32" init="0"/>
    <sce:while cond="i &lt; len(data)" max-iter="100">
{raise}
    </sce:while>"#
        )
    };
    // `i = 0` (2) and the loop's own 5; a pass the test (4) and the branch,
    // its own tick, `s > 3` (3) and `i = i + 1` (4), or the raise alone.
    let (term, _) = term_of(
        DATA,
        &raised(
            r#"      <sce:if cond="s &gt; 3">
        <sce:assign target="i" expr="i + 1"/>
      </sce:if>"#,
        ),
    );
    assert_eq!(term, (FRAME + 7 + 100 * (4 + 8)).to_string());
    let (term, _) = term_of(
        DATA,
        &raised(r#"      <sce:assign target="i" expr="i + 1"/>"#),
    );
    assert_eq!(term, format!("8*|data| + {}", FRAME + 7));
}

/// An algorithm whose loop over `data` raises its counter only in a branch,
/// so it counts nothing by its condition and is held to its `max-iter`,
/// written `bound`.
fn held_to(bound: &str) -> String {
    algorithm(
        DATA,
        &format!(
            r#"    <sce:var name="i" type="uint32" init="0"/>
    <sce:while cond="i &lt; len(data)" max-iter="{bound}">
      <sce:if cond="s &gt; 3">
        <sce:assign target="i" expr="i + 1"/>
      </sce:if>
    </sce:while>"#
        ),
    )
}

/// The `max-iter` of the one loop of the algorithm `text`, read under the
/// limits in scope.
fn loop_bound_of(text: &str) -> IterationBound {
    let ForgeDocument::Algorithm(model) = parse(text).document else {
        panic!("an algorithm");
    };
    model
        .body
        .iter()
        .find_map(|stmt| match stmt {
            AlgorithmStmt::While { max_iter, .. } => Some(max_iter.clone()),
            _ => None,
        })
        .expect("the body holds a loop")
}

/// docs/adr/0169, the amendment of 2026-12-22: a loop's `max-iter` may be a
/// term of named limits and numbers, one pass past a limit
/// (`merge_values=512 + 1`), and the loop's passes and its cost move with the
/// number a build gives the limit: 513 passes and 12 ticks each as written,
/// 1025 at `merge_values=1024`. Turns red if the reader of `max-iter` reads
/// the limit's number as written rather than the build's
/// (`limit_term::Written::term`), or the cost reads the loop's passes as a
/// number rather than the term (`cost_term::passes`).
#[test]
fn a_loops_bound_of_a_term_of_limits_moves_with_the_limit() {
    let text = held_to("merge_values=512 + 1");
    // `i = 0` (2) and the loop's own 5; a pass the test (4) and the branch,
    // its own tick, `s > 3` (3) and `i = i + 1` (4).
    let expected_term = format!("12*merge_values + {}", FRAME + 7 + 12);
    for (limits, passes) in [
        (Limits::none(), 513),
        (Limits::parse(["merge_values=1024"]).expect("a limit"), 1025),
    ] {
        let _scope = sce_build::limits::scope(&limits);
        assert_eq!(
            loop_bound_of(&text).max(),
            passes,
            "at [{}]",
            limits.canonical()
        );
        let cost = cost_of(&text);
        assert_eq!(cost.term.to_string(), expected_term);
        assert_eq!(
            cost.term.at_build(),
            Some(FRAME + 7 + u128::from(passes) * 12),
            "at [{}]",
            limits.canonical()
        );
    }
}

/// What a term of named limits does not hold is refused at the loop's
/// `max-iter`, naming it: a subtraction, a division, an operation no document
/// writes, a limit with no number and a term of numbers alone, which is
/// written as its number. Turns red if `IterationBound::read` admits any of
/// them, or the refusal stops naming why.
#[test]
fn a_loops_bound_that_is_no_term_of_limits_is_refused_naming_why() {
    let _scope = sce_build::limits::scope(&Limits::none());
    for (bound, why) in [
        ("merge_values=512 - 1", "no subtraction"),
        ("merge_values=512 / 2", "no division"),
        ("min(merge_values=512, 64)", "`min(` is no operation"),
        ("merge_values + 1", "without its number"),
        // A product of numbers alone is an expression of no bound parameter,
        // refused where every bound written alone is (`bound-expr/no-parameter`),
        // naming the number it is written as.
        ("4 * 8", "\"32\""),
    ] {
        let refused = parse_forge_with_imports(&held_to(bound), LABEL)
            .err()
            .unwrap_or_else(|| panic!("`{bound}` is refused"));
        let message = format!("{refused:?}");
        assert!(
            message.contains("max-iter") && message.contains(why),
            "`{bound}`: the refusal names the attribute and {why:?}: {message}"
        );
    }
}

/// A call costs the callee's term with the length of its parameter read at
/// the argument: `xor_all`'s `5*|data| + 6` at a frame of 16, not at the 64
/// its parameter states.
#[test]
fn a_call_costs_the_callees_term_read_at_its_argument() {
    let text = std::fs::read_to_string(fixture("xor_framed")).expect("the fixture reads");
    let cost = cost_of(&text);
    // The return's tick, the argument's read, the call's tick and the callee.
    assert_eq!(cost.term.to_string(), "5*|frame| + 9");
    assert_eq!(cost.term.at_build(), Some(5 * 16 + 9));
    let callee = cost_of(&std::fs::read_to_string(fixture("xor_all")).expect("the fixture reads"));
    assert_eq!(callee.term.to_string(), "5*|data| + 6");
}

/// A text of `who`, the 4096 bytes long parameter of the probes below, beside a
/// number `n` and an optional text `maybe` of 64 bytes.
const TEXTS: &str = r#"    <sce:param name="who" type="string[4096]"/>
    <sce:param name="n" type="int64"/>
    <sce:param name="maybe" type="optional&lt;string[64]&gt;"/>"#;

/// The value at the build of a probe that tests `cond` over [`TEXTS`].
fn tested(cond: &str) -> u128 {
    let (term, value) = term_of(
        TEXTS,
        &format!(r#"    <sce:if cond="{cond}"><sce:assign target="s" expr="1"/></sce:if>"#),
    );
    value.unwrap_or_else(|| panic!("`{cond}` costs {term}, which has no value"))
}

/// A number joined to a text is joined as its decimal text, 20 bytes at most, on
/// either side of it: the join writes the two, and what it makes is as long as
/// the two are where it is joined on or compared. Red where a text joined to a
/// number costs a number's tick, or its length is lost: 4096 bytes are then
/// written, and written again, for a tick each.
#[test]
fn a_number_joined_to_a_text_costs_the_text_the_two_make() {
    let digits = format!("'{}'", "0".repeat(20));
    for joined in [
        "(who + n) === 'x'",
        "(n + who) === 'x'",
        "(who + n + who) === who",
        "(who + n) === who",
    ] {
        let as_a_text = joined.replace('n', &digits);
        assert_eq!(tested(joined), tested(&as_a_text), "{joined}");
    }
    assert!(
        tested("(who + n + who) === who") >= (4096 + 20) + (2 * 4096 + 20) + 4096,
        "the first join writes 4116 bytes, the second 8212, and the comparison walks 4096"
    );
    // A sum of two numbers is a number.
    assert_eq!(tested("n + 1 === 2"), tested("n + n === n"));
}

/// A decimal joined to a text is joined as its canonical text (docs/adr/0162, D9):
/// one read from a place as long as its type's longest, and one an operation makes
/// as long as the longest of any, `-0.` and 38 digits, since the type of what it
/// makes is not read. Red where either is as long as an integer, 20 bytes: a join
/// of `decimal(38, 38)` then writes 21 bytes no term counts.
#[test]
fn a_decimal_joined_to_a_text_costs_its_canonical_text() {
    let amounts = r#"    <sce:param name="who" type="string[4096]"/>
    <sce:param name="n" type="int64"/>
    <sce:param name="x" type="decimal(38, 38)"/>
    <sce:param name="y" type="decimal(9, 2)"/>
    <sce:param name="kept" type="optional&lt;decimal(9, 2)&gt;"/>
    <sce:param name="held" type="optional&lt;int64&gt;"/>"#;
    let joined = |number: &str| {
        let cond = format!("(who + {number}) === 'x'");
        let (term, value) = term_of(
            amounts,
            &format!(r#"    <sce:if cond="{cond}"><sce:assign target="s" expr="1"/></sce:if>"#),
        );
        value.unwrap_or_else(|| panic!("`{cond}` costs {term}, which has no value"))
    };
    // Each beside the same expression of integers, which adds 20 bytes.
    for (decimal, integer, bytes) in [
        ("x", "n", 41),
        ("y", "n", 11),
        ("(kept ?? y)", "(held ?? n)", 11),
        ("(-y)", "(-n)", 41),
        ("(y - n)", "(n - n)", 41),
        ("(y + n)", "(n + n)", 41),
        ("(n === 1 ? y : 0)", "(n === 1 ? n : 0)", 41),
        (
            "quantize(y, 1, Rounding.ties_to_even)",
            "wrappingAdd(n, -n)",
            41,
        ),
    ] {
        assert_eq!(
            joined(decimal) + 20,
            joined(integer) + bytes,
            "`{decimal}` beside `{integer}`"
        );
    }
}

/// The value of `maybe ?? d` is the text `maybe` holds or `d`, so it is as long
/// as the longer. Red where it is read as long as `d` alone.
#[test]
fn a_value_or_its_default_is_as_long_as_the_longer() {
    let longer = format!("(maybe ?? '{}') === who", "x".repeat(64));
    assert_eq!(tested("(maybe ?? '') === who"), tested(&longer));
}

/// What a function of the vocabulary answers is as long as the text it answers can be:
/// a normal form as its operand's times the form's growth, and a regular
/// expression as the text it is made of. Red where the answer of a call is a
/// number's.
#[test]
fn a_text_the_vocabulary_answers_is_as_long_as_its_bound() {
    for (answered, bytes) in [
        ("nfc(who)", 3 * 4096),
        ("nfkc(who)", 3 * 4096),
        ("regexp(who)", 4096),
    ] {
        let joined = tested(&format!("({answered} + who) === ''"));
        assert!(
            joined >= bytes + 4096,
            "{answered} is up to {bytes} bytes, and the join of it costs {joined}"
        );
    }
}

/// The texts and the byte strings the tests of the vocabulary's own work read:
/// a text `who` of 4096 bytes, two byte strings of 4096 and of 64, and a
/// regular expression `rule` of 64.
const READ_BY_THE_VOCABULARY: &str = r#"    <sce:param name="who" type="string[4096]"/>
    <sce:param name="frame" type="bytes[4096]"/>
    <sce:param name="tag" type="bytes[64]"/>
    <sce:param name="rule" type="regexp[64]"/>"#;

/// What the condition `cond` costs over [`READ_BY_THE_VOCABULARY`]: a probe that
/// tests it, less the probe's frame, the test's own tick and its one assignment.
fn condition(cond: &str) -> u128 {
    let (term, value) = term_of(
        READ_BY_THE_VOCABULARY,
        &format!(r#"    <sce:if cond="{cond}"><sce:assign target="s" expr="1"/></sce:if>"#),
    );
    value.unwrap_or_else(|| panic!("`{cond}` costs {term}, which has no value")) - (FRAME + 3)
}

/// How many binary digits `n` has: how many times a sort of `n` halves them.
fn binary_digits(n: u128) -> u128 {
    u128::from(u128::BITS - n.leading_zeros())
}

/// A function of the vocabulary that reads a text costs the reading of it, and not
/// the tick of its call alone. `eq` walks the shorter of its two operands, as
/// `===` of two texts does; a test by a literal takes a step of its table for each
/// byte (docs/adr/0149, D2, item 4); a normal form and the test of one decompose
/// the text, each byte into three or eleven at most, and put the marks in order by
/// a sort that halves them (docs/adr/0188, D1); `is_stabilized` reads each byte
/// once, and `regexp` the text it makes a regular expression of. Red where a call
/// of any one is a tick whatever it is handed, as each was.
#[test]
fn a_function_of_the_vocabulary_costs_the_text_it_reads() {
    let formed = |growth: u128| {
        let decomposed = growth * 4096;
        1 + 1 + decomposed * (1 + binary_digits(decomposed))
    };
    for (call, ticks) in [
        // Two operands, and the walk of the shorter.
        ("eq(frame, tag)", 2 + 1 + 64),
        ("matches(who, 'ab*')", 2 + 1 + 4096),
        ("search(who, 'ab*')", 2 + 1 + 4096),
        ("matches(who, regexp('ab*'))", 2 + 1 + 3 + 1 + 4096),
        ("is_nfc(who)", formed(3)),
        ("is_nfkc(who)", formed(11)),
        ("is_stabilized(who)", 1 + 1 + 4096),
        // The call, the comparison of what it answers, and the literal.
        ("nfc(who) === ''", formed(3) + 1 + 1),
        ("nfkc(who) === ''", formed(11) + 1 + 1),
        ("regexp(who) === ''", 1 + 1 + 4096 + 1 + 1),
    ] {
        assert_eq!(condition(call), ticks, "{call}");
    }
}

/// A length and a rounding are one tick, whatever they read.
#[test]
fn a_length_of_a_text_costs_one_tick() {
    assert_eq!(condition("len(who) === 0"), 1 + 1 + 1 + 1);
}

/// A test by a literal whose table would have more states than the build's
/// `regexp_states` runs Thompson's automaton, whose states are entered once at
/// most for each code point and once more where it starts (docs/adr/0149, D2 and
/// D7), so it costs its states for each byte and one more. Red where every literal
/// is read as a table's.
#[test]
fn a_test_by_a_simulated_literal_costs_its_states_a_byte() {
    let limits = Limits::parse(["regexp_states=4"]).expect("a limit");
    let _scope = sce_build::limits::scope(&limits);
    let regexp = "(a|b)*a(a|b){3}";
    let states = sce_build::forge::regexp_literal::compiled(regexp)
        .expect("an I-Regexp")
        .states() as u128;
    for test in ["matches", "search"] {
        assert_eq!(
            condition(&format!("{test}(who, '{regexp}')")),
            2 + 1 + states * (4096 + 1),
            "{test}"
        );
    }
}

/// A test by a value of `regexp[N]` builds the automaton of the value and then runs
/// it, whatever the value says (docs/adr/0149, D3): each of its bytes may end a
/// quantifier, which writes as many states as the build's `regexp_nfa_states`
/// admits, and its ranges are sorted, before the text takes that many states for each
/// of its bytes and once more. The term names the limit, so it moves with it. Red
/// where the test is a tick, or reads the text as a table does.
#[test]
fn a_test_by_a_regexp_a_run_supplies_costs_the_states_it_may_have() {
    for (limits, states) in [
        (Limits::none(), 1024),
        (
            Limits::parse(["regexp_nfa_states=64"]).expect("a limit"),
            64,
        ),
    ] {
        let _scope = sce_build::limits::scope(&limits);
        for test in ["matches", "search"] {
            assert_eq!(
                condition(&format!("{test}(who, rule)")),
                2 + (1 + 64 * (states + binary_digits(64))) + (1 + states * (4096 + 1)),
                "{test} at {states} states"
            );
        }
    }
    let (term, _) = term_of(
        READ_BY_THE_VOCABULARY,
        r#"    <sce:if cond="matches(who, rule)"><sce:assign target="s" expr="1"/></sce:if>"#,
    );
    assert!(term.contains("regexp_nfa_states"), "{term}");
}

/// What a callable of another kind answers is not read, so a sum of it with a
/// number may be the text the two make and has no length: its cost has no value,
/// and is no number's tick.
#[test]
fn a_sum_with_a_value_that_is_not_read_has_no_value() {
    let (term, value) = term_of(
        TEXTS,
        r#"    <sce:if cond="(Told(n) + n) === who"><sce:assign target="s" expr="1"/></sce:if>"#,
    );
    assert_eq!(value, None, "{term}");
    assert!(term.contains("|Told(n)|"), "{term}");
}

/// An algorithm `probe` that is lent `ranked`, a map of the type `map_type`,
/// to write, and the id and the amount it does `body` with; it imports the
/// comparison `id_after` as `After`, which an ordered type names, and the
/// standard enum a put names its outcome by as `PutOutcome`.
fn keyed(map_type: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe" version="1.0">
  <sce:import kind="algorithm" src="id_after.scxml" as="After"/>
  <sce:import kind="enum" src="sce:std/collection/put_outcome.scxml" as="PutOutcome"/>
  <sce:signature>
    <sce:param name="ranked" type="{map_type}" inout="true"/>
    <sce:param name="id" type="uint32"/>
    <sce:param name="amount" type="int32"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
{body}
    <sce:return expr="true"/>
  </sce:body>
</scxml>
"#
    )
}

/// The cells of a `sce:std/merge/mv_value.scxml`: six numbers and a text of the
/// limit `merge_text`, 96 bytes.
const VALUE: u128 = 6 + 96;

/// An algorithm `probe` that takes a value `row` and a text `note` and answers a
/// `returned` by `body`.
fn placing(returned: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe" version="1.0">
  <sce:import kind="event-schema" src="sce:std/merge/mv_value.scxml" as="Value"/>
  <sce:signature>
    <sce:param name="row" type="record:Value"/>
    <sce:param name="note" type="string[64]"/>
    <sce:return type="{returned}" may-fail="true"/>
  </sce:signature>
  <sce:body>
{body}
  </sce:body>
</scxml>
"#
    )
}

/// A statement that writes a value into another place costs each cell the value
/// holds at its bound, whichever statement it is (docs/adr/0223, D5, as amended
/// 2026-12-31): a return, a field of a record and an append. Red where any of them
/// costs what it costs for a number.
#[test]
fn a_value_written_into_another_place_costs_each_cell_it_holds() {
    let answered = r#"    <sce:return expr="true"/>"#;
    for (what, returned, body, ticks) in [
        (
            "a record returned",
            "record:Value",
            r#"    <sce:return expr="row"/>"#.to_string(),
            1 + 1 + VALUE,
        ),
        (
            "a text returned",
            "string[64]",
            r#"    <sce:return expr="note"/>"#.to_string(),
            1 + 1 + 64,
        ),
        // Six numbers and a text read, and the answer.
        (
            "the text of a record's field",
            "bool",
            format!(
                r#"    <sce:var name="made" type="record:Value">
      <sce:set name="id" expr="1"/>
      <sce:set name="field" expr="1"/>
      <sce:set name="value" expr="1"/>
      <sce:set name="text" expr="note"/>
      <sce:set name="wallTime" expr="1"/>
      <sce:set name="counter" expr="1"/>
      <sce:set name="nodeId" expr="1"/>
    </sce:var>
{answered}"#
            ),
            1 + 7 + 64 + 2,
        ),
        // The list, the append and the return of the list at its bound.
        (
            "a record appended",
            "list&lt;record:Value&gt;[4]",
            r#"    <sce:var name="out" type="list&lt;record:Value&gt;[4]"/>
    <sce:append target="out" expr="row"/>
    <sce:return expr="out"/>"#
                .to_string(),
            1 + (1 + VALUE + 1) + (1 + 1 + 4 * VALUE),
        ),
    ] {
        let cost = cost_of(&placing(returned, &body));
        assert_eq!(cost.term.at_build(), Some(ticks), "{what}: {}", cost.term);
    }
}

/// What an algorithm costs at the build that is lent `held`, a collection of the
/// type `collection`, to write, and handed a `key` and a `value` of the types
/// `key` and `value`, and runs `body`.
fn lent(collection: &str, key: &str, value: &str, body: &str) -> u128 {
    let cost = cost_of(&format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe" version="1.0">
  <sce:import kind="enum" src="sce:std/collection/put_outcome.scxml" as="PutOutcome"/>
  <sce:signature>
    <sce:param name="held" type="{collection}" inout="true"/>
    <sce:param name="key" type="{key}"/>
    <sce:param name="value" type="{value}"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:var name="stored" type="enum:PutOutcome" init="PutOutcome.inserted"/>
{body}
    <sce:return expr="true"/>
  </sce:body>
</scxml>
"#
    ));
    cost.term
        .at_build()
        .unwrap_or_else(|| panic!("the term {} has a value", cost.term))
}

/// A search of a map or a set reads the key it is given once and compares it whole
/// with the key of each of its four entries (docs/adr/0169, R4 as amended
/// 2026-12-31), and a put writes its key and its value besides, a set's key once
/// (docs/adr/0223, D5, as amended 2026-12-31): what a key of 8 bytes and a value of 64
/// cost over numbers. Red where a search costs a tick an entry whatever its key, or
/// a put writes a text for a number's tick.
#[test]
fn a_text_key_costs_its_bytes_in_a_search_and_a_put_writes_its_entry() {
    let searched = 4 * 8 + 8;
    for (what, body, ticks) in [
        (
            "a put",
            r#"    <sce:put target="held" key="key" expr="value" outcome="stored"/>"#,
            searched + 8 + 64,
        ),
        (
            "a remove",
            r#"    <sce:remove target="held" key="key"/>"#,
            searched,
        ),
        (
            "a test of a key",
            r#"    <sce:if cond="has(held, key)">
      <sce:clear target="held"/>
    </sce:if>"#,
            searched,
        ),
    ] {
        assert_eq!(
            lent(
                "map&lt;string[8], string[64]&gt;[4]",
                "string[8]",
                "string[64]",
                body
            ) - lent("map&lt;uint32, uint32&gt;[4]", "uint32", "uint32", body),
            ticks,
            "{what}"
        );
    }
    let read = r#"    <sce:if cond="(held[key] ?? 0) === value">
      <sce:clear target="held"/>
    </sce:if>"#;
    assert_eq!(
        lent(
            "map&lt;string[8], uint32&gt;[4]",
            "string[8]",
            "uint32",
            read
        ) - lent("map&lt;uint32, uint32&gt;[4]", "uint32", "uint32", read),
        searched,
        "a read of an entry"
    );
    let put = r#"    <sce:put target="held" key="key" outcome="stored"/>"#;
    assert_eq!(
        lent("set&lt;string[8]&gt;[4]", "string[8]", "uint32", put)
            - lent("set&lt;uint32&gt;[4]", "uint32", "uint32", put),
        searched + 8,
        "a put into a set"
    );
}

/// A record a call answers is received whole, as a list one answers is: beside the
/// callee, which writes it once, its store. Red where a record local a call fills
/// costs a tick.
#[test]
fn a_record_a_call_answers_costs_its_store() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("made.scxml"),
        placing("record:Value", r#"    <sce:return expr="row"/>"#)
            .replace(r#"name="probe""#, r#"name="made""#),
    )
    .expect("write the callee");
    let caller = placing(
        "bool",
        r#"    <sce:var name="got" type="record:Value" init="made(row, note)"/>
    <sce:return expr="got.id === row.id"/>"#,
    )
    .replace(
        "  <sce:signature>",
        "  <sce:import kind=\"algorithm\" src=\"made.scxml\" as=\"made\"/>\n  <sce:signature>",
    );
    let parsed = parse(&caller);
    let cost = match document_cost(&parsed.document, &parsed.imports, dir.path()) {
        Some(ImportCost::Algorithm(cost)) => cost,
        other => panic!("an algorithm has a cost: {other:?}"),
    };
    let callee = 1 + 1 + VALUE;
    // The store, the call and its two arguments, and the return of a comparison
    // of two fields.
    assert_eq!(
        cost.term.at_build(),
        Some((1 + VALUE) + (1 + 2 + callee) + (1 + 5)),
        "{}",
        cost.term
    );
}

/// A walk whose body writes the map it walks walks a copy of it, each entry's key
/// and value (docs/adr/0108, D6 item 3); one whose body writes another place walks
/// the map where it stands. Red where the copy is not counted.
#[test]
fn a_walk_whose_body_writes_what_it_walks_costs_a_copy_of_it() {
    let walked = |inside: &str| {
        let cost = cost_of(&keyed(
            PUT_ORDER,
            &format!(
                r#"    <sce:var name="last" type="int32" init="0"/>
    <sce:foreach item="held" key="at" in="ranked">
{inside}
    </sce:foreach>"#
            ),
        ));
        cost.term
            .at_build()
            .unwrap_or_else(|| panic!("the term {} has a value", cost.term))
    };
    // `last` (2), the walk's own tick, its source and its rounds, and the answer (2).
    let own = 2 + (1 + 1 + 64) + 2;
    assert_eq!(
        walked(r#"      <sce:assign target="last" expr="held"/>"#),
        own + 64 * 2
    );
    assert_eq!(
        walked(r#"      <sce:remove target="ranked" key="at"/>"#),
        own + 64 * 2 + 64 * (1 + 64 + 1),
        "the copy is 64 entries of a key and a value"
    );
}

/// The map of the order of the puts, and the one walked by `After`.
const PUT_ORDER: &str = "map&lt;uint32, int32&gt;[64]";
const ID_ORDER: &str = "map&lt;uint32, int32, order:After&gt;[64]";

/// The ticks the body `body` costs more over a map ordered by `After` than
/// over a map of the order of the puts, at the build.
fn ordered_over_put_order(body: &str) -> u128 {
    let at = |map_type: &str| {
        cost_of(&keyed(map_type, body))
            .term
            .at_build()
            .expect("every length is bounded")
    };
    at(ID_ORDER) - at(PUT_ORDER)
}

/// docs/adr/0207, D5 and docs/adr/0169, R4 as amended 2026-12-09: a put into
/// a map whose type names its order costs, beside its search, the move of the
/// order's positions (`KeyedOrder`, `1 + n`) and a call of the comparison
/// for each halving of the entries, seven at 64, each its tick and the
/// comparison's term; a remove the move alone, and a lookup and a clear
/// nothing more. Turns red if the cost analysis reads an ordered put or
/// remove as a put or remove of the put order, or counts a call of the
/// comparison for a remove.
#[test]
fn a_put_into_an_ordered_map_costs_its_moves_and_its_comparisons() {
    use sce_build::forge::intrinsic_registry::{operation_cost, placing_comparisons, Operation};
    let moves = {
        let cost = operation_cost(Operation::KeyedOrder);
        u128::from(cost.base + cost.per_unit * 64)
    };
    let comparison =
        cost_of(&std::fs::read_to_string(fixture("id_after")).expect("the fixture reads"))
            .term
            .at_build()
            .expect("a comparison of two ids has a constant cost");
    let calls = u128::from(placing_comparisons(64));
    assert_eq!(calls, 7);
    // An algorithm that does not declare may-fail names the outcome of a put
    // (docs/adr/0108, D6), which costs the same over either map.
    assert_eq!(
        ordered_over_put_order(
            r#"    <sce:var name="stored" type="enum:PutOutcome" init="PutOutcome.inserted"/>
    <sce:put target="ranked" key="id" expr="amount" outcome="stored"/>"#
        ),
        moves + calls * (1 + comparison),
        "a put: the move of the order and seven calls of the comparison"
    );
    assert_eq!(
        ordered_over_put_order(r#"    <sce:remove target="ranked" key="id"/>"#),
        moves,
        "a remove: the move of the order and no call of the comparison"
    );
    assert_eq!(
        ordered_over_put_order(
            r#"    <sce:if cond="has(ranked, id)">
      <sce:clear target="ranked"/>
    </sce:if>"#
        ),
        0,
        "a lookup and a clear read no order"
    );
}

/// The fixture `name`, generated for Rust.
fn generated(
    name: &str,
) -> Result<(), sce_build::forge::error::Located<sce_build::forge::error::ForgeError>> {
    sce_build::compile_forge_file(
        &fixture(name),
        Language::Rust,
        &[],
        &ForgeCompileOptions::default(),
    )
    .map(|_| ())
}

/// A body past the default budget of a call is refused, on every backend, with
/// the term, the bound it reads and its value in the message.
#[test]
fn a_body_past_the_default_budget_is_refused_with_its_term() {
    assert!(PAIRS_VALUE > u128::from(DEFAULT_CALL_BUDGET));
    for &language in Language::ALL {
        let refusal = match sce_build::compile_forge_file(
            &fixture("pairs"),
            language,
            &[],
            &ForgeCompileOptions {
                go_module_prefix: Some("example.com/probe".to_string()),
                ..ForgeCompileOptions::default()
            },
        ) {
            Ok(_) => panic!("pairs generated on {}", language.canonical_name()),
            Err(refusal) => refusal,
        };
        let record = refusal.error.to_diagnostics().remove(0);
        let why = refusal.error.to_string();
        assert!(
            matches!(record.code, DiagnosticCode::ObligationCostOverBudget),
            "{}: {:?}: {why}",
            language.canonical_name(),
            record.code
        );
        assert!(matches!(record.stage, Stage::Validation), "{why}");
        for held in [
            format!("`{PAIRS_TERM}`"),
            "`|known|` = 4096".to_string(),
            PAIRS_VALUE.to_string(),
            DEFAULT_CALL_BUDGET.to_string(),
        ] {
            assert!(why.contains(&held), "no `{held}` in: {why}");
        }
        // The value is one SCE computed, which the document does not hold.
        assert_eq!(record.actual, None, "{why}");
    }
}

/// What `pairs_relayed` costs: a call of `pairs_checked`, whose own call of
/// `pairs_budgeted` is read through the document `pairs_checked` imports, each
/// call its tick, its argument's read and its return's tick besides.
const RELAYED_TERM: &str = "7*|known|^2 + 3*|known| + 12";

/// A callee's cost holds what its own callees cost, read through the
/// documents it imports, which the caller does not import: `pairs_checked`,
/// within the 2^28 it declares, calls `pairs_budgeted`, and `pairs_relayed`,
/// which imports only `pairs_checked`, costs both calls and is refused past
/// the default budget of a call, on every backend and in the Interpreter. A
/// callee read as costing nothing would admit it.
#[test]
fn a_callee_that_calls_an_expensive_import_refuses_its_caller() {
    let read = |name: &str| std::fs::read_to_string(fixture(name)).expect("the fixture reads");
    let checked = cost_of(&read("pairs_checked"));
    assert_eq!(checked.budget, Some(1 << 28));
    assert_eq!(checked.term.to_string(), "7*|known|^2 + 3*|known| + 9");
    let within = checked.term.at_build().expect("a value at the build");
    assert_eq!(within, PAIRS_VALUE + 3);
    assert!(within <= 1 << 28, "{within} is within the 2^28 it declares");

    let relayed = cost_of(&read("pairs_relayed"));
    assert_eq!(relayed.budget, None);
    assert_eq!(relayed.term.to_string(), RELAYED_TERM);
    let value = relayed.term.at_build().expect("a value at the build");
    assert_eq!(value, PAIRS_VALUE + 6);
    assert!(value > u128::from(DEFAULT_CALL_BUDGET));

    for &language in Language::ALL {
        let refusal = match sce_build::compile_forge_file(
            &fixture("pairs_relayed"),
            language,
            &[],
            &ForgeCompileOptions {
                go_module_prefix: Some("example.com/probe".to_string()),
                ..ForgeCompileOptions::default()
            },
        ) {
            Ok(_) => panic!("pairs_relayed generated on {}", language.canonical_name()),
            Err(refusal) => refusal,
        };
        let record = refusal.error.to_diagnostics().remove(0);
        let why = refusal.error.to_string();
        assert!(
            matches!(record.code, DiagnosticCode::ObligationCostOverBudget),
            "{}: {:?}: {why}",
            language.canonical_name(),
            record.code
        );
        assert!(why.contains(&format!("`{RELAYED_TERM}`")), "{why}");
        assert!(why.contains(&format!("{value} in all")), "{why}");
        assert_eq!(record.actual, None, "{why}");
    }

    let path = fixture("pairs_relayed");
    let refusal = match lower_algorithm_document(path.to_str().expect("a utf-8 path")) {
        Ok(_) => panic!("the Interpreter lowered pairs_relayed"),
        Err(refusal) => refusal,
    };
    let record = refusal.error.to_diagnostics().remove(0);
    assert!(
        matches!(record.code, DiagnosticCode::ObligationCostOverBudget),
        "{:?}: {}",
        record.code,
        refusal.error
    );
}

/// The Interpreter refuses the body every backend refuses, for the same
/// reason.
#[test]
fn the_interpreter_holds_a_body_to_its_budget() {
    let path = fixture("pairs");
    let refusal = match lower_algorithm_document(path.to_str().expect("a utf-8 path")) {
        Ok(_) => panic!("the Interpreter lowered pairs"),
        Err(refusal) => refusal,
    };
    let record = refusal.error.to_diagnostics().remove(0);
    assert!(
        matches!(record.code, DiagnosticCode::ObligationCostOverBudget),
        "{:?}: {}",
        record.code,
        refusal.error
    );
}

/// A body that declares the budget its work needs is held to that budget, and
/// generates.
#[test]
fn a_declared_budget_admits_the_body_it_covers() {
    let text = std::fs::read_to_string(fixture("pairs_budgeted")).expect("the fixture reads");
    let cost = cost_of(&text);
    assert_eq!(cost.budget, Some(1 << 27));
    assert_eq!(cost.term.to_string(), PAIRS_TERM);
    if let Err(refusal) = generated("pairs_budgeted") {
        panic!("pairs_budgeted is refused: {}", refusal.error);
    }
    path_lowered("pairs_budgeted");
}

fn path_lowered(name: &str) {
    let path = fixture(name);
    lower_algorithm_document(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the Interpreter refused {name}: {}", e.error));
}

/// What a call of the standard algorithm `name`, a path under `stdlib/`, costs,
/// its imports read beside it.
fn standard_cost(name: &str) -> AlgorithmCost {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../stdlib")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name} reads: {e}"));
    let parsed = parse(&text);
    match document_cost(
        &parsed.document,
        &parsed.imports,
        path.parent()
            .expect("a standard document is in a directory"),
    ) {
        Some(ImportCost::Algorithm(cost)) => cost,
        other => panic!("{name}: an algorithm has a cost: {other:?}"),
    }
}

/// The stable cut of a causal route indexes `known` once, so no walk of it
/// stands inside another: a call of it is within the default budget of a call
/// at the bounds its parameters state, and it declares no budget of its own.
#[test]
fn the_stable_cut_is_within_the_default_budget_of_a_call() {
    let cost = standard_cost("mesh/causal_cut.scxml");
    assert_eq!(cost.budget, None, "the stable cut declares no budget");
    let value = cost
        .term
        .at_build()
        .unwrap_or_else(|| panic!("the term {} has no value at the build", cost.term));
    assert!(
        value <= u128::from(DEFAULT_CALL_BUDGET),
        "the term {} is {value} ticks, past the default budget of a call",
        cost.term
    );
}

/// The two walks of `sce:std/acl` at the bounds their parameters state.
/// `acl_granted` reads every entry and every group for each privilege of its
/// tree, a server's vocabulary of 32, which holds a call within the default
/// budget of a call, so it declares none: at a tree of 256 it would pass it.
/// `acl_membership`'s memberships and answer stay at the 256 groups
/// `acl_granted` takes, and it declares the budget its cost is, exactly.
#[test]
fn the_acl_walks_are_held_to_the_bounds_their_parameters_state() {
    let granted = standard_cost("acl/acl_granted.scxml");
    assert_eq!(granted.budget, None, "acl_granted declares no budget");
    assert_eq!(
        granted.term.at_build(),
        Some(15_216_967),
        "acl_granted costs {}",
        granted.term
    );
    let membership = standard_cost("acl/acl_membership.scxml");
    assert_eq!(
        membership.term.at_build(),
        Some(288_437_023),
        "acl_membership costs {}",
        membership.term
    );
    assert_eq!(membership.budget, Some(288_437_023));
}

/// The walk of `a_walk_costs_its_length_times_one_round` over a byte string
/// whose bound is the named limit `frame_max`, 64 where no build moves it.
fn framed_walk(budget: &str) -> String {
    algorithm(
        &format!(
            r#"    <sce:param name="data" type="bytes[frame_max=64]"/>
    <sce:budget ticks="{budget}"/>"#
        ),
        r#"    <sce:foreach item="b" in="data">
      <sce:assign target="s" expr="s ^ b"/>
    </sce:foreach>"#,
    )
}

/// The budget `text` declares, and the cost judge's verdict on it, read under
/// `limits`.
fn judged_under(
    text: &str,
    limits: &Limits,
) -> (
    DeclaredBudget,
    Result<(), sce_build::forge::error::ForgeError>,
) {
    let _scope = sce_build::limits::scope(limits);
    let parsed = parse(text);
    let ForgeDocument::Algorithm(m) = &parsed.document else {
        panic!("an algorithm: {text}");
    };
    let budget = m
        .signature
        .budget
        .clone()
        .expect("the signature declares a budget");
    (budget, check(m, &[]))
}

/// A budget written as a term of named limits is read at the build's limits, as
/// the bounds that name the limits are: the walk of a frame of `frame_max`
/// bytes, `5*|data| + 6`, is within `5 * frame_max=64 + 6` at 64 and at the 128
/// a build moves the limit to, where the same budget written as its number at
/// 64 refuses it.
#[test]
fn a_budget_written_as_a_term_of_a_named_limit_moves_with_the_limit() {
    let term = "5 * frame_max=64 + 6";
    let moved = Limits::parse(["frame_max=128"]).expect("a limit");
    for (limits, ticks) in [(Limits::none(), 5 * 64 + 6), (moved.clone(), 5 * 128 + 6)] {
        let (budget, verdict) = judged_under(&framed_walk(term), &limits);
        assert_eq!(budget.ticks, ticks);
        assert_eq!(budget.term.as_deref(), Some(term));
        if let Err(refused) = verdict {
            panic!("the walk is within {term} at {ticks}: {refused}");
        }
    }

    let (budget, verdict) = judged_under(&framed_walk(&(5 * 64 + 6).to_string()), &moved);
    assert_eq!(budget, DeclaredBudget::of(5 * 64 + 6));
    let refused = verdict.expect_err("a number of ticks does not move with the limit");
    let record = refused.to_diagnostics().remove(0);
    assert!(
        matches!(record.code, DiagnosticCode::ObligationCostOverBudget),
        "{:?}: {refused}",
        record.code
    );
    let why = refused.to_string();
    assert!(why.contains(&format!("{} in all", 5 * 128 + 6)), "{why}");
    assert_eq!(record.actual, None, "{why}");
}

/// A budget is a positive number of ticks: one that is not is refused where the
/// signature is read, never read as the default.
#[test]
fn a_budget_that_states_no_positive_number_is_refused() {
    for ticks in [
        "0",
        "-1",
        "many",
        "18446744073709551616",
        "8 * 64",
        "frame_max=64 + frame_max=32",
        "8 * frame_max",
    ] {
        let text = algorithm(&format!(r#"    <sce:budget ticks="{ticks}"/>"#), "");
        let refused = match parse_forge_with_imports(&text, LABEL) {
            Ok(_) => panic!("ticks=\"{ticks}\" is read"),
            Err(refused) => refused,
        };
        assert!(
            refused.error.to_string().contains("ticks"),
            "{ticks}: {}",
            refused.error
        );
    }
}

/// A generic `walk` of `data`, `$N` bytes, its body a walk of them, whose
/// term is `5*|data| + 6` as `a_walk_costs_its_length_times_one_round` counts
/// it; `<sce:budget ticks="{ticks}">` in its signature where `budget` names
/// one.
fn walk(budget: Option<&str>) -> String {
    let budget = budget
        .map(|ticks| format!("    <sce:budget ticks=\"{ticks}\"/>\n"))
        .unwrap_or_default();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="walk" version="1.0">
  <sce:bound-param name="N"/>
  <sce:signature>
    <sce:param name="data" type="bytes[$N]"/>
    <sce:return type="uint16"/>
{budget}  </sce:signature>
  <sce:body>
    <sce:var name="s" type="uint16" init="0"/>
    <sce:foreach item="b" in="data">
      <sce:assign target="s" expr="s ^ b"/>
    </sce:foreach>
    <sce:return expr="s"/>
  </sce:body>
</scxml>
"#
    )
}

/// The algorithm of the document `parsed`.
fn algorithm_of(parsed: &ParsedForge) -> &AlgorithmModel {
    match &parsed.document {
        ForgeDocument::Algorithm(model) => model,
        other => panic!("an algorithm, got {:?}", other.kind()),
    }
}

/// The instance of the generic `text`, written into `dir` as `file`, at
/// `N` = `n`, read as every reader of an imported document reads it.
fn instance_at(dir: &Path, file: &str, text: &str, n: u32) -> ParsedForge {
    std::fs::write(dir.join(file), text).expect("write the generic");
    let arguments = Arguments {
        bounds: vec![BoundArgument {
            name: "N".to_string(),
            bound: Bound::of(n),
            line: None,
        }],
        ..Arguments::default()
    };
    match imported_src(dir, file, &arguments) {
        Ok(read) => read.parsed.expect("an instance is a forge document"),
        Err(ImportFailure::Refused(refused)) => panic!("the instance is refused: {refused:?}"),
        Err(ImportFailure::Unread(error)) => panic!("the instance reads: {error}"),
    }
}

/// The code of the refusal of a call of `model` past its budget, which must
/// be refused.
fn refused_code(model: &AlgorithmModel) -> DiagnosticCode {
    check(model, &[])
        .expect_err("the call is past its budget")
        .to_diagnostics()
        .remove(0)
        .code
}

/// A generic's budget is a term of its bound parameters, and its cost is
/// compared with it once, coefficient by coefficient, where it is read: `walk`
/// costs `5*$N + 6`, within `8 * $N + 16` at every `N`, so its instance at
/// 4000000 bytes, 20000006 ticks, is within the 32000016 it writes there, where
/// the instance of the same generic without a budget is past the default of a
/// call, 2^24.
#[test]
fn a_generic_is_compared_once_with_a_budget_of_its_parameters() {
    let budgeted = walk(Some("8 * $N + 16"));
    let generic = parse(&budgeted);
    let model = algorithm_of(&generic);
    let budget = model
        .signature
        .budget
        .as_ref()
        .expect("the declared budget");
    assert!(budget.over_parameters());
    assert_eq!(budget.form().to_string(), "8 * $N + 16");
    check_generic(model).expect("5*N + 6 is within 8*N + 16 at every N");
    check(model, &[]).expect("a budget of the parameters is no number to judge the generic by");

    let dir = tempfile::tempdir().expect("tempdir");
    let n = 4_000_000_u32;
    let term = 5 * u128::from(n) + 6;
    assert!(term > u128::from(DEFAULT_CALL_BUDGET));
    let instance = instance_at(dir.path(), "budgeted.scxml", &budgeted, n);
    let model = algorithm_of(&instance);
    assert_eq!(
        model.signature.budget,
        Some(DeclaredBudget::of(8 * u64::from(n) + 16)),
        "the instance writes the budget as its number at its argument"
    );
    if let Err(refused) = check(model, &[]) {
        panic!("{term} ticks are within the instance's budget: {refused}");
    }

    let instance = instance_at(dir.path(), "unbudgeted.scxml", &walk(None), n);
    assert_eq!(
        refused_code(algorithm_of(&instance)),
        DiagnosticCode::ObligationCostOverBudget
    );
}

/// A generic whose term is not at most its budget coefficient by coefficient is
/// judged on each instance, as the document it is: `5*$N + 6` is not at most
/// `4 * $N + 100` everywhere, so the generic is read, its instance at 10 is
/// within its 140 ticks, and its instance at 1000 is past its 4100.
#[test]
fn a_generic_its_budget_does_not_dominate_is_judged_on_each_instance() {
    let text = walk(Some("4 * $N + 100"));
    let generic = parse(&text);
    check_generic(algorithm_of(&generic)).expect("judged on each instance, not here");

    let dir = tempfile::tempdir().expect("tempdir");
    let small = instance_at(dir.path(), "small.scxml", &text, 10);
    if let Err(refused) = check(algorithm_of(&small), &[]) {
        panic!("56 ticks are within 140: {refused}");
    }
    let large = instance_at(dir.path(), "large.scxml", &text, 1000);
    assert_eq!(
        refused_code(algorithm_of(&large)),
        DiagnosticCode::ObligationCostOverBudget
    );
}

/// A generic whose cost reads no parameter, held to a budget that reads none,
/// costs the same at every instance: past its budget it is refused where it is
/// read, with no instance. A loop of 1000 passes costs 7008 ticks, past 4096.
#[test]
fn a_generic_whose_cost_reads_no_parameter_is_refused_where_it_is_read() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="counted" version="1.0">
  <sce:bound-param name="N"/>
  <sce:signature>
    <sce:param name="data" type="bytes[$N]"/>
    <sce:return type="uint16"/>
    <sce:budget ticks="4096"/>
  </sce:signature>
  <sce:body>
    <sce:var name="s" type="uint16" init="0"/>
    <sce:while cond="s &lt; 1000" max-iter="1000">
      <sce:assign target="s" expr="s + 1"/>
    </sce:while>
    <sce:return expr="s"/>
  </sce:body>
</scxml>
"#;
    let refused = match parse_forge_with_imports(text, LABEL) {
        Ok(_) => panic!("a generic past its budget at every instance is read"),
        Err(refused) => refused,
    };
    let record = refused.error.to_diagnostics().remove(0);
    assert_eq!(
        record.code,
        DiagnosticCode::ObligationCostOverBudget,
        "{}",
        refused.error
    );
    let value = FRAME + 1 + 1001 * 3 + 1000 * 4;
    let why = refused.error.to_string();
    assert!(why.contains(&format!("{value} in all")), "{why}");
    assert_eq!(record.actual, None, "{why}");

    // The same body, held to a budget of its parameter, is judged on its
    // instances, and the generic is read.
    let deferred = parse(&text.replace(r#"ticks="4096""#, r#"ticks="4096 * $N""#));
    if let Err(refused) = check_generic(algorithm_of(&deferred)) {
        panic!("a budget of the parameter defers the judgement: {refused}");
    }
}

/// The documents of the to-do list whose cost grows with a limit the build of
/// a team moves (`backends/rust/world/build.rs`'s `large`, which
/// `c11_integration_static_large` replays), and `undo_set_readds`, whose
/// lists are of the same limit: each walks a list of `merge_entries` or
/// `merge_values` inside a walk of another, so its cost is a square of the
/// limit, and its budget is a term of the limit.
const GROWN_BY_A_TEAM: &[&str] = &[
    "../stdlib/merge/orset_union.scxml",
    "../stdlib/merge/orset_live.scxml",
    "../stdlib/merge/undo_set_readds.scxml",
    "../stdlib/shared/register_values.scxml",
    "tests/fixtures/static_datamodel/event_conflict.scxml",
    "tests/fixtures/static_datamodel/event_agenda.scxml",
];

/// What a call of the algorithm at `document`, under `sce-build`, costs, its
/// imports read beside it, every bound and its budget read under `limits`.
fn cost_under(document: &str, limits: &Limits) -> AlgorithmCost {
    let _scope = sce_build::limits::scope(limits);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(document);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{document} reads: {e}"));
    let parsed = parse(&text);
    match document_cost(
        &parsed.document,
        &parsed.imports,
        path.parent().expect("a document is in a directory"),
    ) {
        Some(ImportCost::Algorithm(cost)) => cost,
        other => panic!("{document}: an algorithm has a cost: {other:?}"),
    }
}

/// Each document of [`GROWN_BY_A_TEAM`] is within the budget it declares at
/// the limits it is written with and at the 65536 values and entries of a
/// team, and at a team's limits its cost passes the budget it declares at its
/// own: a budget written as a number would refuse the build of a team, where a
/// term of the limit holds at both.
#[test]
fn a_cost_grown_by_a_teams_limits_is_within_its_budget() {
    let team =
        Limits::parse(["merge_values=65536", "merge_entries=65536"]).expect("the limits of a team");
    for document in GROWN_BY_A_TEAM {
        let mut values = Vec::new();
        for limits in [Limits::none(), team.clone()] {
            let cost = cost_under(document, &limits);
            let value = cost.term.at_build().unwrap_or_else(|| {
                panic!(
                    "{document}: the term {} has no value at the build",
                    cost.term
                )
            });
            let budget = cost
                .budget
                .unwrap_or_else(|| panic!("{document} declares a budget"));
            assert!(
                value <= u128::from(budget),
                "{document} at [{}]: the term {} is {value} ticks, past its budget {budget}",
                limits.canonical(),
                cost.term
            );
            values.push((value, budget));
        }
        let (_, own_budget) = values[0];
        let (team_value, team_budget) = values[1];
        assert!(
            team_value > u128::from(own_budget),
            "{document}: {team_value} ticks at a team's limits are within {own_budget}, \
             the budget at its own, so its budget need not move"
        );
        assert!(team_budget > own_budget, "{document}: the budget moves");
    }
}
