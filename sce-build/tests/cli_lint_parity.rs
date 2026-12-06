// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// `sce-codegen --lint` vs the library compile entry point.
//
// The two surfaces run different code paths by construction: the CLI
// re-implements parse -> analyze -> generate, while
// `compile_scxml_lang_typed` walks `lib.rs::compile_model`'s chain.
// Before `lint_statechart` existed, the design-time lints lived only in
// that chain, so `sce-codegen check` answered `status: ok` for
// documents the library rejected — the CLI is the surface consumers
// read, so the checks were effectively absent.
//
// Three claims are pinned here, and none is self-evident:
//
//   1. **Opt-in, not absent.** `--lint` reaches every lint the library
//      chain runs. One document per diagnostic, each rejected with the
//      code the library produces.
//   2. **Same verdict.** For the same document, CLI `--lint` and the
//      library entry either both accept or both reject with the same
//      diagnostic code. A lint added to one call sequence and not the
//      other reds here.
//   3. **Off by default.** Without the flag the CLI accepts these
//      documents. The lints reject *legal* SCXML — the W3C IRP corpus
//      deliberately declares unreachable states — so default-on would
//      refuse conformance documents that build and run.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::generator::Language;
use sce_build::{compile_scxml_lang_typed, find_template_dir_for};

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

static SCRATCH_ID: AtomicU64 = AtomicU64::new(0);

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(label: &str) -> Self {
        let id = SCRATCH_ID.fetch_add(1, Ordering::SeqCst);
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("{label}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create scratch dir");
        ScratchDir(dir)
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, content).expect("write fixture");
        path
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `check` exit code plus the first stderr line.
fn cli_check(path: &Path, lint: bool) -> (i32, String) {
    let mut cmd = Command::new(sce_codegen_bin());
    cmd.arg("check").arg(path).arg("-l").arg("rust");
    if lint {
        cmd.arg("--lint");
    }
    let out = cmd.output().expect("run sce-codegen check");
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    (out.status.code().unwrap_or(-1), stderr)
}

/// `check` over the document set `paths` (one `--document` each): the
/// verdict `orchestrate` reaches on the set, its exit code and stderr.
fn cli_check_set(paths: &[&Path], lint: bool) -> (i32, String) {
    let mut cmd = Command::new(sce_codegen_bin());
    cmd.arg("check");
    for path in paths {
        cmd.arg("--document").arg(path);
    }
    cmd.arg("-l").arg("rust");
    if lint {
        cmd.arg("--lint");
    }
    let out = cmd.output().expect("run sce-codegen check");
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    (out.status.code().unwrap_or(-1), stderr)
}

/// The wire `code` the CLI emits, read from the NDJSON stream so the
/// comparison is against the same string the library produces rather
/// than against prose.
fn cli_check_wire_code(path: &Path, lint: bool) -> Option<String> {
    let mut cmd = Command::new(sce_codegen_bin());
    cmd.arg("--error-format")
        .arg("json")
        .arg("check")
        .arg(path)
        .arg("-l")
        .arg("rust");
    if lint {
        cmd.arg("--lint");
    }
    let out = cmd.output().expect("run sce-codegen check");
    if out.status.success() {
        return None;
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let line = stderr.lines().find(|l| l.starts_with('{'))?;
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    value
        .get("code")
        .and_then(|c| c.as_str())
        .map(|s| s.to_string())
}

/// The wire `code` the library entry point produces, or `None` when it
/// accepts the document.
fn library_wire_code(path: &Path) -> Option<String> {
    let template_dir = find_template_dir_for(Language::Rust);
    match compile_scxml_lang_typed(path.to_str().unwrap(), &template_dir, Language::Rust) {
        Ok(_) => None,
        Err(e) => {
            let diags = e.error.to_diagnostics();
            assert!(!diags.is_empty(), "a rejection must carry a diagnostic");
            Some(diags[0].code.as_str().to_string())
        }
    }
}

/// One document per lint, plus a clean control.
const CASES: &[(&str, &str, Option<&str>)] = &[
    (
        "unreachable_state",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" name="unreachable_state" initial="idle">
  <state id="idle">
    <transition event="go" target="done_state"/>
  </state>
  <final id="done_state"/>
  <final id="orphan"/>
</scxml>
"#,
        Some("scxml/unreachable-state"),
    ),
    (
        "dead_transition",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" name="dead_transition" initial="idle">
  <state id="idle">
    <transition event="go" target="done_state"/>
  </state>
  <state id="orphan">
    <transition event="never" target="idle"/>
  </state>
  <final id="done_state"/>
</scxml>
"#,
        Some("scxml/dead-transition"),
    ),
    (
        "non_exhaustive",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" name="non_exhaustive" initial="dispatch">
  <state id="dispatch" initial="idle">
    <state id="idle">
      <transition event="cmd.start" target="active"/>
      <transition event="cmd.stop" target="idle"/>
    </state>
    <state id="active">
      <transition event="cmd.start" target="active"/>
    </state>
  </state>
</scxml>
"#,
        Some("scxml/non-exhaustive-event-handling"),
    ),
    (
        "always_false_guard",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" name="always_false_guard" initial="idle" datamodel="ecmascript">
  <state id="idle">
    <transition event="go" cond="1==2" target="done_state"/>
    <transition event="go" target="idle"/>
  </state>
  <final id="done_state"/>
</scxml>
"#,
        Some("scxml/always-false-guard"),
    ),
    (
        // A wait armed with a number and no unit: the document is legal
        // SCXML, the send raises the argument error, and only the lint says so.
        "send_delay_invalid",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" name="send_delay_invalid" initial="idle">
  <state id="idle">
    <onentry><send event="go" delay="10000"/></onentry>
    <transition event="go" target="done_state"/>
  </state>
  <final id="done_state"/>
</scxml>
"#,
        Some("scxml/send-delay-invalid"),
    ),
    (
        "clean",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" name="clean" initial="idle">
  <state id="idle">
    <transition event="go" target="done_state"/>
  </state>
  <final id="done_state"/>
</scxml>
"#,
        None,
    ),
];

#[test]
fn lint_flag_reaches_every_library_chain_lint() {
    let scratch = ScratchDir::new("lint-reaches");
    let mut reached = 0usize;
    for (name, body, expected) in CASES {
        let path = scratch.write(&format!("{name}.scxml"), body);
        let actual = cli_check_wire_code(&path, true);
        assert_eq!(
            actual.as_deref(),
            *expected,
            "`check --lint` verdict for {name}"
        );
        if expected.is_some() {
            reached += 1;
        }
    }
    // Lower bound: a run that silently stopped exercising the lints
    // (e.g. every fixture drifting into acceptance) would otherwise
    // report success with zero rejections.
    assert!(
        reached >= 5,
        "expected at least 5 lint rejections, got {reached}"
    );
}

#[test]
fn cli_lint_and_library_entry_agree() {
    let scratch = ScratchDir::new("lint-parity");
    for (name, body, _) in CASES {
        let path = scratch.write(&format!("{name}.scxml"), body);
        let cli = cli_check_wire_code(&path, true);
        let lib = library_wire_code(&path);
        assert_eq!(
            cli, lib,
            "CLI --lint and the library entry disagree about {name}"
        );
    }
}

#[test]
fn lints_are_off_by_default() {
    // The lints reject legal SCXML. `resources/278` — a W3C IRP
    // document whose second state exists only to host a datamodel read
    // from outside its lexical scope — must keep building without the
    // flag, or the conformance corpus stops generating.
    let scratch = ScratchDir::new("lint-default-off");
    for (name, body, expected) in CASES {
        let path = scratch.write(&format!("{name}.scxml"), body);
        let (code, stderr) = cli_check(&path, false);
        assert_eq!(
            code, 0,
            "{name} must pass without --lint (expected lint {expected:?}), stderr: {stderr}"
        );
    }

    let w3c = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .join("resources/278/test278.scxml");
    if w3c.exists() {
        let (code, stderr) = cli_check(&w3c, false);
        assert_eq!(
            code, 0,
            "W3C test278 must build without --lint, stderr: {stderr}"
        );
        let (lint_code, _) = cli_check(&w3c, true);
        assert_ne!(
            lint_code, 0,
            "W3C test278 declares a deliberately unreachable state — \
             `--lint` is expected to flag it, which is why the flag is \
             opt-in rather than default"
        );
    }
}

/// …and the one check that is NOT off by default, because it is not a lint.
///
/// A `sce:unhandled` declaration the document contradicts is a false
/// statement about the document, not design advice. The distinction is
/// visible in the parser: the attribute's SHAPE is already refused
/// unconditionally — a wildcard, a repeat, an empty value all reject with
/// `validation/attribute-rule-violated` and no flag involved — while its TRUTH
/// used to be judged only under `--lint`. One attribute, two regimes, and
/// the half that could rot silently was the half that says something.
///
/// The `non_exhaustive` case above stays in the off-by-default set and must:
/// "which of these compounds should an author be told about" IS the
/// design-intent question, and turning it on by default refuses the W3C
/// corpus. So the two live on opposite sides of the same flag, which is the
/// whole point of separating them.
#[test]
fn a_false_declaration_is_refused_without_the_flag() {
    let scratch = ScratchDir::new("declaration-always-on");

    // `active` names an event NO sibling handles, so the declaration exempts
    // nothing. `tick` gives the compound its common ground, so the report
    // would fire here too — the point is that the DECLARATION check is what
    // rejects without the flag.
    let stale = scratch.write(
        "stale.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" name="stale" initial="dispatch">
  <state id="dispatch" initial="active">
    <state id="active" sce:unhandled="cmd.nobody.handles">
      <transition event="cmd.stop" target="idle"/>
      <transition event="tick" target="active"/>
    </state>
    <state id="idle">
      <transition event="cmd.start" target="active"/>
      <transition event="tick" target="idle"/>
    </state>
  </state>
</scxml>
"#,
    );
    let (code, stderr) = cli_check(&stale, false);
    assert_ne!(
        code, 0,
        "a declaration the document contradicts built clean without --lint"
    );
    assert!(
        stderr.contains("cmd.nobody.handles"),
        "the refusal does not name the declared event: {stderr}"
    );

    // The other direction, and the reason this is safe to run on every
    // build: a TRUE declaration is accepted without the flag, including in
    // the protocol-stage shape where nothing is reported at all.
    let true_declaration = scratch.write(
        "true_declaration.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" name="true_declaration" initial="watch">
  <state id="watch" initial="alive">
    <state id="alive" sce:unhandled="session.ready">
      <transition event="session.lost" target="rebuilding"/>
    </state>
    <state id="rebuilding">
      <transition event="session.ready" target="alive"/>
    </state>
  </state>
</scxml>
"#,
    );
    let (ok_code, ok_stderr) = cli_check(&true_declaration, false);
    assert_eq!(
        ok_code, 0,
        "a true declaration was refused without --lint: {ok_stderr}"
    );

    // And a document declaring nothing is untouched, which is what keeps
    // this off the W3C corpus's back entirely.
    let none = scratch.write(
        "no_declaration.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" name="no_declaration" initial="watch">
  <state id="watch" initial="alive">
    <state id="alive">
      <transition event="session.lost" target="rebuilding"/>
    </state>
    <state id="rebuilding">
      <transition event="session.ready" target="alive"/>
    </state>
  </state>
</scxml>
"#,
    );
    let (none_code, none_stderr) = cli_check(&none, false);
    assert_eq!(
        none_code, 0,
        "a document with no declaration was refused: {none_stderr}"
    );

    // A set is judged as one document is: the compile of a set holds no
    // statechart to the lints without the flag, and judges its declarations
    // all the same.
    let (set_code, set_stderr) = cli_check_set(&[&stale, &none], false);
    assert_ne!(
        set_code, 0,
        "a set holding a declaration its document contradicts built clean without --lint"
    );
    assert!(
        set_stderr.contains("cmd.nobody.handles"),
        "the set's refusal does not name the declared event: {set_stderr}"
    );
    let (true_set_code, true_set_stderr) = cli_check_set(&[&true_declaration, &none], false);
    assert_eq!(
        true_set_code, 0,
        "a set holding a true declaration was refused without --lint: {true_set_stderr}"
    );
}

/// A set asks the lints when the flag does, as one document does: a gap the
/// exhaustiveness lint reports is accepted without `--lint`, on one document
/// and in a set alike, and refused under it, on both alike.
///
/// The compile of a set linted every statechart whatever the flag said, so
/// `orchestrate --deploy` refused documents `generate --deploy` accepted.
#[test]
fn a_set_asks_the_lints_when_one_document_does() {
    let scratch = ScratchDir::new("set-lint-parity");
    let gap = scratch.write(
        "gap.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" name="gap" initial="dispatch">
  <state id="dispatch" initial="idle">
    <state id="idle">
      <transition event="cmd.start" target="active"/>
      <transition event="cmd.stop" target="idle"/>
    </state>
    <state id="active">
      <transition event="cmd.stop" target="idle"/>
    </state>
  </state>
</scxml>
"#,
    );

    let (one_code, one_stderr) = cli_check(&gap, false);
    assert_eq!(
        one_code, 0,
        "one document was linted without --lint: {one_stderr}"
    );
    let (set_code, set_stderr) = cli_check_set(&[&gap], false);
    assert_eq!(set_code, 0, "a set was linted without --lint: {set_stderr}");

    let (one_linted, one_linted_stderr) = cli_check(&gap, true);
    assert_ne!(one_linted, 0, "one document passed --lint with a gap");
    let (set_linted, set_linted_stderr) = cli_check_set(&[&gap], true);
    assert_ne!(set_linted, 0, "a set passed --lint with a gap");
    for stderr in [&one_linted_stderr, &set_linted_stderr] {
        assert!(
            stderr.contains("cmd.start"),
            "the refusal does not name the gap's event: {stderr}"
        );
    }
}

/// …and the always-on entry runs pass 1 ONLY: it judges declarations and
/// reports no gap.
///
/// The three fixtures above cannot see the difference, and the reason is
/// structural rather than an oversight to be repaired by adding an
/// assertion to them. The always-on entry short-circuits before the walk
/// when the document declares nothing, so `no_declaration` never reaches
/// the gap code at all; `stale` is rejected in pass 1 before pass 2 could
/// run; and `true_declaration` is the protocol-stage shape whose compound
/// fails the common-ground precondition, so its reportable set is empty
/// and a pass 2 running there would produce the same silence. Widening
/// the always-on entry to the full walk therefore changed no verdict any
/// of them asks for, which is how it survived a mutation round.
///
/// What distinguishes the two is a document where a TRUE declaration and
/// an UNCOVERED reportable gap coexist — `b` declares the gap it has,
/// `c` has the same gap and declares nothing, and `tick` gives the
/// compound the common ground the report needs. Pass 1 accepts, pass 2
/// would reject, so the two answers differ and the flag is what chooses
/// between them.
///
/// Both halves are asserted, because the first alone is an absence: a
/// later change that stopped considering this compound reportable would
/// leave the no-flag half passing for the wrong reason. The `--lint` half
/// is what keeps the discriminator alive, and it names `c` alone —
/// evidence that pass 1 read `b`'s declaration rather than that the gap
/// went unnoticed.
#[test]
fn the_always_on_entry_does_not_report_gaps() {
    let scratch = ScratchDir::new("declaration-without-report");

    let declared_beside_a_gap = scratch.write(
        "declared_beside_a_gap.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" name="declared_beside_a_gap" initial="dispatch">
  <state id="dispatch" initial="a">
    <state id="a">
      <transition event="cmd.start" target="b"/>
      <transition event="tick" target="c"/>
    </state>
    <state id="b" sce:unhandled="cmd.start">
      <transition event="tick" target="a"/>
    </state>
    <state id="c">
      <transition event="tick" target="a"/>
    </state>
  </state>
</scxml>
"#,
    );

    let (code, stderr) = cli_check(&declared_beside_a_gap, false);
    assert_eq!(
        code, 0,
        "the always-on entry reported a gap: the declaration check is not \
         a lint, but the gap report is — stderr: {stderr}"
    );

    let (lint_code, lint_stderr) = cli_check(&declared_beside_a_gap, true);
    assert_ne!(
        lint_code, 0,
        "the fixture no longer has a reportable gap, so the assertion \
         above no longer distinguishes pass 1 from the full walk"
    );
    assert!(
        lint_stderr.contains("cmd.start"),
        "`--lint` rejected for some other reason than the gap: {lint_stderr}"
    );
    assert!(
        lint_stderr.contains("non-handlers: [\"c\"]"),
        "`--lint` must report `c` alone — `b` declared the same gap, so \
         naming it would mean pass 1 never read the declaration: {lint_stderr}"
    );
}

/// Every wire `code` `check --lint --error-format=json` emits, in order,
/// with the exit status.
fn cli_check_wire_codes(path: &Path) -> (i32, Vec<String>) {
    let out = Command::new(sce_codegen_bin())
        .args(["--error-format", "json", "check"])
        .arg(path)
        .args(["-l", "rust", "--lint"])
        .output()
        .expect("run sce-codegen check");
    let stderr = String::from_utf8_lossy(&out.stderr);
    let codes = stderr
        .lines()
        .filter(|l| l.starts_with('{'))
        .map(|l| {
            let value: serde_json::Value =
                serde_json::from_str(l).unwrap_or_else(|e| panic!("NDJSON line {l}: {e}"));
            value["code"]
                .as_str()
                .expect("record has a code")
                .to_string()
        })
        .collect();
    (out.status.code().unwrap_or(-1), codes)
}

/// `--lint` reports every finding, not the first.
///
/// Until 2026-09-28 each lint returned on its first violation and the
/// chain returned on the first lint that found one, so a document with
/// two orphans, a dispatch gap and a dead guard took four build rounds to
/// learn about — and an author reached through an MCP tool saw one
/// problem and fixed one. The streams always allowed several records per
/// run (SCE_ERROR_CONTRACT.md §1); the producers stopped.
///
/// The fixture carries a finding for EACH walker, and two for one of
/// them, so a regression to "first per walker" and a regression to "first
/// overall" each lose records this compares. The first record must still
/// be the library's rejection: the single-error entry point is defined as
/// the first of this list, which is what keeps the two from disagreeing
/// about why a document is refused.
#[test]
fn lint_reports_every_finding_in_one_run() {
    let scratch = ScratchDir::new("lint-all");
    let path = scratch.write(
        "several.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" name="several" initial="dispatch" datamodel="ecmascript">
  <state id="dispatch" initial="idle">
    <state id="idle">
      <transition event="cmd.start" target="active"/>
      <transition event="cmd.stop" target="idle"/>
    </state>
    <state id="active">
      <transition event="cmd.start" target="active"/>
      <transition event="tick" cond="1==2" target="idle"/>
      <transition event="tick" target="active"/>
    </state>
  </state>
  <final id="orphan_a"/>
  <final id="orphan_b"/>
</scxml>
"#,
    );

    let (status, codes) = cli_check_wire_codes(&path);
    assert_ne!(
        status, 0,
        "a document with findings is refused under --lint"
    );
    assert_eq!(
        codes,
        [
            "scxml/unreachable-state",
            "scxml/unreachable-state",
            "scxml/non-exhaustive-event-handling",
            "scxml/always-false-guard",
        ],
        "every finding, reachability then exhaustiveness then guards"
    );
    assert_eq!(
        library_wire_code(&path).as_deref(),
        Some(codes[0].as_str()),
        "the library rejects on the record the CLI lists first"
    );
}
