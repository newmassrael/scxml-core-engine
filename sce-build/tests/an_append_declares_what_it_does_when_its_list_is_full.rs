// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A statechart's `<sce:append>` that declares what it does when its list is
//! full (docs/adr/0157, D4): `on-full`, `limit` and `outcome`, judged by the
//! `sce-static` checker, lowered for the Interpreter, the reference for what
//! each does, and refused by name by every generated lane until the ring an
//! evict-oldest append holds its list in lands on it.
//!
//! The documents are `fixtures/append_policy/append_policy.scxml`, a list
//! variable under each policy and a limit read where the append runs, and
//! `append_policy_at_a_key.scxml`, a list held at a key of a map. What the
//! Interpreter does when it runs them is held by
//! `tests/integration/AStaticDatamodelRunsLoweredUnderTheInterpreterTest.cpp`
//! (`AnAppendDoesWhatItDeclaresWhenItsListIsFull`), which replays the
//! scenarios beside them. Each refusal is the well-formed document with one
//! thing changed, so the refusal is the change's and nothing else's.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::event_schema_check::ComposedLowering;
use sce_build::generator::Language;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/append_policy")
}

/// The well-formed statechart of a list variable, as committed.
fn policy() -> String {
    std::fs::read_to_string(fixtures().join("append_policy.scxml")).expect("read the statechart")
}

/// `text` with the one occurrence of `from` replaced by `to`.
fn edited(text: &str, from: &str, to: &str) -> String {
    assert_eq!(
        text.matches(from).count(),
        1,
        "`{from}` stands once in the document"
    );
    text.replacen(from, to, 1)
}

/// `sce-codegen --error-format=json <args> <path>`: whether it passed, and
/// what it printed.
fn run(args: &[&str], path: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// `check` of `document`, written as `name` in a scratch directory.
fn check_as(name: &str, document: &str) -> (bool, String) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join(name);
    std::fs::write(&path, document).expect("write the document");
    run(&["check"], &path)
}

/// `document` is refused by `check` with `code`, its message holding `part`.
fn refused(document: &str, code: &str, part: &str) {
    let (ok, out) = check_as("append_policy.scxml", document);
    assert!(!ok, "expected a refusal holding `{part}`:\n{out}");
    assert!(
        out.contains(&format!("\"code\":\"{code}\"")) && out.contains(part),
        "expected {code} holding `{part}`:\n{out}"
    );
}

/// What every generated lane answers an append that declares its policy with,
/// `append_policy_not_lowered` in `sce-build/src/forge/static_lowering.rs`.
const NOT_LOWERED: &str = "an append that declares its full policy, a limit or an outcome has no";

/// `generate -l <language>` of the committed document `name`: whether it
/// passed, and what it printed.
fn generate(language: Language, name: &str) -> (bool, String) {
    let lane = language.canonical_name();
    let out_dir = tempfile::tempdir().expect("an output directory");
    let out_dir = out_dir.path().to_str().expect("a utf-8 path").to_string();
    let mut args = vec!["generate", "-l", lane, "-o", out_dir.as_str()];
    if language == Language::Go {
        args.extend(["--go-module-prefix", "example.test/generated"]);
    }
    run(&args, &fixtures().join(name))
}

/// docs/adr/0157, D4: the document is accepted by `check`, and every lane that
/// generates a statechart refuses it by name, naming the append and the step
/// that lowers it, rather than lowering an append that ignores its policy.
#[test]
fn an_append_that_declares_its_policy_is_checked_and_refused_by_every_lane_by_name() {
    let (ok, out) = run(&["check"], &fixtures().join("append_policy.scxml"));
    assert!(ok, "check accepts the statechart:\n{out}");
    for &language in Language::ALL {
        let lane = language.canonical_name();
        let (ok, out) = generate(language, "append_policy.scxml");
        assert!(
            !ok,
            "{lane} lowers no append that declares its policy yet:\n{out}"
        );
        assert!(
            out.contains("\"code\":\"generate/unsupported-feature\"")
                && out.contains(NOT_LOWERED)
                && out.contains("<sce:append target='held'")
                && out.contains("(docs/adr/0157, D4)"),
            "{lane}:\n{out}"
        );
    }
}

/// The same through a list held at a key of a map (docs/adr/0108, D12): a lane
/// that holds such a list refuses the append by name, and every other refuses
/// the map before it reaches the append (D10).
#[test]
fn an_append_through_a_key_that_declares_its_policy_is_refused_by_name() {
    let (ok, out) = run(&["check"], &fixtures().join("append_policy_at_a_key.scxml"));
    assert!(ok, "check accepts the statechart:\n{out}");
    for &language in Language::ALL {
        let lane = language.canonical_name();
        let (ok, out) = generate(language, "append_policy_at_a_key.scxml");
        assert!(
            !ok,
            "{lane} lowers no append that declares its policy yet:\n{out}"
        );
        assert!(
            out.contains("\"code\":\"generate/unsupported-feature\""),
            "{lane}:\n{out}"
        );
        if ComposedLowering::of(language).map_values {
            assert!(
                out.contains(NOT_LOWERED) && out.contains("<sce:append target='nearby[1]'"),
                "{lane} holds a list at a key and refuses the append by name:\n{out}"
            );
        }
    }
}

/// The Interpreter's lowering replaces each such append with a call of the
/// library's `appendUnder`, handed the list, its bound, the limit (`null` for
/// none), the policy's word and the value as a function: an `<assign>` of the
/// list written again where no outcome is named, by `appendUnderOrFail`, and a
/// `<script>` that writes the list and the outcome together where one is.
#[test]
fn the_interpreter_lowers_each_policy_with_the_library() {
    let path = fixtures().join("append_policy.scxml");
    let lowered =
        sce_build::forge::static_js::lower_file(path.to_str().expect("a utf-8 path"), Vec::new())
            .unwrap_or_else(|refusal| panic!("the Interpreter lowers the append: {refusal:?}"));
    for held in [
        // `keep`: refuse, written, with an outcome.
        "$SceStatic.appendUnder(held, 4, null, &apos;refuse&apos;, function () { return ",
        "$sceWrote.list; appendResult = $sceWrote.outcome;",
        // `force`: a limit and no outcome.
        "$SceStatic.appendUnderOrFail(held, 4, ",
        // `drop`, `evict` and `settle`.
        "&apos;drop-newest&apos;, function () { return ",
        "&apos;evict-oldest&apos;, function () { return ",
    ] {
        assert!(lowered.contains(held), "no `{held}` in:\n{lowered}");
    }
    assert_eq!(
        lowered.matches("$SceStatic.appendUnderOrFail(").count(),
        2,
        "`force` and `settle` name no outcome:\n{lowered}"
    );
    assert_no_append_left(&lowered);

    let path = fixtures().join("append_policy_at_a_key.scxml");
    let lowered =
        sce_build::forge::static_js::lower_file(path.to_str().expect("a utf-8 path"), Vec::new())
            .unwrap_or_else(|refusal| panic!("the Interpreter lowers the append: {refusal:?}"));
    for held in [
        "(function () { var $sceOutcome; nearby = ",
        "$SceStatic.appendUnder(",
        "&apos;evict-oldest&apos;, function () { return ",
        "nearResult = $sceOutcome; })();",
    ] {
        assert!(lowered.contains(held), "no `{held}` in:\n{lowered}");
    }
    assert_no_append_left(&lowered);
}

/// No `<sce:append>` is left in a document the Interpreter runs. Asked of the
/// elements, not the text: the fixture's own comment names the statement.
fn assert_no_append_left(lowered: &str) {
    const SCE: &str = "http://sce.dev/ext";
    let document = roxmltree::Document::parse(lowered).expect("the lowered document is XML");
    for element in document.descendants().filter(|node| node.is_element()) {
        let name = element.tag_name();
        assert!(
            !(name.namespace() == Some(SCE) && name.name() == "append"),
            "<sce:append> is left in the document the Interpreter runs:\n{lowered}"
        );
    }
}

/// A full policy is one of the three words of D1's table.
#[test]
fn an_on_full_that_names_no_policy_is_refused() {
    refused(
        &edited(&policy(), "on-full=\"drop-newest\"", "on-full=\"oldest\""),
        "scxml/static-datamodel-rule",
        "on-full is what an append to a full list does",
    );
}

/// A limit is an integer expression.
#[test]
fn a_limit_that_is_no_integer_is_refused() {
    refused(
        &edited(
            &policy(),
            "expr=\"next\" limit=\"heldMax\"/>",
            "expr=\"next\" limit=\"true\"/>",
        ),
        "scxml/static-datamodel-rule",
        "limit is an integer expression",
    );
}

/// An outcome names a variable of the standard append outcome.
#[test]
fn an_outcome_of_another_type_is_refused() {
    refused(
        &edited(
            &policy(),
            "on-full=\"drop-newest\" outcome=\"appendResult\"",
            "on-full=\"drop-newest\" outcome=\"lost\"",
        ),
        "scxml/static-datamodel-rule",
        "outcome names a variable of the standard enum \
         sce:std/collection/append_outcome.scxml (appended, full, dropped, evicted)",
    );
}

/// An algorithm's append fills a buffer, and declares none of the three.
#[test]
fn an_algorithms_append_that_declares_a_policy_is_refused() {
    let algorithm = std::fs::read_to_string(
        repo_root().join("sce-build/tests/fixtures/static_datamodel/algorithm_day_run.scxml"),
    )
    .expect("read the algorithm");
    let (ok, out) = check_as(
        "algorithm_day_run.scxml",
        &edited(
            &algorithm,
            "<sce:append target=\"out\" expr=\"first + i\"/>",
            "<sce:append target=\"out\" expr=\"first + i\" on-full=\"evict-oldest\"/>",
        ),
    );
    assert!(!ok, "an algorithm's append declares no policy:\n{out}");
    assert!(
        out.contains("\"code\":\"validation/attribute-rule-violated\"")
            && out.contains("an algorithm's append fills a buffer, which declares none of them"),
        "{out}"
    );
}
