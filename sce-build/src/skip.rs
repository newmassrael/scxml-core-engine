// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a test does with a check it could not run, decided in one place.
//!
//! libtest ends a test that returns as `ok` or `FAILED` and has no third
//! answer, so a test that finds its compiler missing and returns early reads
//! as a pass of a check nobody ran. Whether it may is the run's to say and not
//! the test's: a developer without a tool can still run the rest, and a lane
//! that claims its tools are there sets [`REQUIRE_TOOLS_VAR`], under which the
//! same miss is a failure. Every test that gives a check up therefore does it
//! through [`skipped`], itself or by `toolchain::require_or_skip`, and never
//! by a print of its own: `skip_condition_failures` in
//! `tools/git-hooks/gate_registry.py` refuses one.
//!
//! A check given up in a run that may is said in one line,
//! `SKIP <n> <test>: <reason>`, where `<n>` counts the checks this test binary
//! has given up, so that its last such line holds how many. libtest shows
//! nothing a passing test prints, and `eprintln!` is what it takes; the line is
//! written past that, to the standard error of the process. So a reader finds
//! it on either stream it took them from, and not always at the start of a
//! line: a run on one thread writes the name of a test before it runs it.
//!
//! The standard library alone, so that a test crate which takes nothing else
//! of the generator includes this file by its path and gives the same answer.

use std::io::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Environment variable that promotes a missing tool from a skip into a
/// hard failure. Any value other than `0`, `false`, or the empty string
/// enables it.
pub const REQUIRE_TOOLS_VAR: &str = "SCE_REQUIRE_TOOLS";

/// Whether the environment demands that every check actually run.
///
/// The variable is a claim about the lane and not about one way of finding a
/// tool: a suite that reaches for something `PATH` cannot describe (a binary
/// under a revision-keyed install root, a build product of another build)
/// makes the same promise and needs the same answer. Asked once and spelled
/// once: two readings of one variable are two answers waiting to disagree.
#[must_use]
pub fn tools_are_required() -> bool {
    std::env::var(REQUIRE_TOOLS_VAR)
        .map(|raw| !matches!(raw.trim(), "" | "0" | "false" | "FALSE" | "False"))
        .unwrap_or(false)
}

/// Record that a check is being skipped because this run lacks what it needs.
///
/// `reason` ends the line the check is given up in and names the check and
/// what is missing, e.g. `"smoke_c11: no clang or gcc"`. The caller returns
/// after it. What it lacks is outside the tree: a tool, a build another
/// command makes, a user the operating system holds to a permission. A subject
/// that does not generate, load or compile is the subject's failure and fails
/// the test.
///
/// # Panics
///
/// When [`REQUIRE_TOOLS_VAR`] is set. A skipped check is an unrun check; a
/// lane that declares its tools present must fail rather than report success
/// for work it did not do.
pub fn skipped(reason: &str) {
    assert!(
        !tools_are_required(),
        "{REQUIRE_TOOLS_VAR} is set, but this check skipped: {reason}. Supply what it lacks \
         (a tool the harness locates can also be named by its SCE_TOOL_* variable), or unset \
         {REQUIRE_TOOLS_VAR}.",
    );
    say(reason);
}

/// How many checks this process has given up.
static GIVEN_UP: AtomicUsize = AtomicUsize::new(0);

/// Say that a check did not run, by `reason`, where a reader of the run sees
/// it and a gate counts it.
///
/// The test is the name of its thread, as libtest gives it. A run on one thread
/// has every test on `main`, which is then the name.
///
/// # Panics
///
/// When standard error cannot be written: a check that did not run and does not
/// say so reads as one that passed.
pub(crate) fn say(reason: &str) {
    let count = GIVEN_UP.fetch_add(1, Ordering::Relaxed) + 1;
    let thread = std::thread::current();
    let said = line(count, thread.name().unwrap_or("unnamed"), reason);
    // In one write, so that two tests at once do not write into one line.
    std::io::stderr()
        .write_all(said.as_bytes())
        .expect("say on standard error that a check did not run");
}

/// The line `say` writes: one line whatever `reason` holds, and `test` one
/// word of it.
fn line(count: usize, test: &str, reason: &str) -> String {
    let words =
        |text: &str, between: &str| text.split_whitespace().collect::<Vec<_>>().join(between);
    format!(
        "SKIP {count} {}: {}\n",
        words(test, "_"),
        words(reason, " ")
    )
}

/// What a test of a check given up needs. One that gave a check up in the run
/// itself would be counted there as a check that did not run, so it does it in
/// this binary run again as a child, whose streams it reads.
#[cfg(test)]
pub(crate) mod tests {
    use super::{line, skipped, REQUIRE_TOOLS_VAR};
    use std::process::Command;

    /// Set for the child.
    const IN_THE_CHILD: &str = "SCE_SKIP_IS_SAID_IN_A_CHILD";

    /// Whether this run is the child.
    pub(crate) fn in_the_child() -> bool {
        std::env::var_os(IN_THE_CHILD).is_some()
    }

    /// The test `name` of the module `module` (`module_path!()`), run alone by
    /// this binary again, with `REQUIRE_TOOLS_VAR` at `claims_its_tools`: the
    /// path libtest knows it by, whether it passed, and what the child wrote to
    /// its standard output and to its standard error.
    pub(crate) fn run_in_a_child(
        module: &str,
        name: &str,
        claims_its_tools: Option<&str>,
    ) -> (String, bool, String, String) {
        let (_, below) = module.split_once("::").expect("a module of a crate");
        let test = format!("{below}::{name}");
        let mut again = Command::new(std::env::current_exe().expect("this test binary"));
        again
            .args([test.as_str(), "--exact", "--test-threads=2"])
            .env(IN_THE_CHILD, "1")
            .env_remove(REQUIRE_TOOLS_VAR);
        if let Some(value) = claims_its_tools {
            again.env(REQUIRE_TOOLS_VAR, value);
        }
        let out = again.output().expect("the test binary runs again");
        let printed = String::from_utf8_lossy(&out.stdout).into_owned();
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(
            printed.contains("running 1 test"),
            "the child ran no test of the name {test}:\n{printed}\n{said}"
        );
        (test, out.status.success(), printed, said)
    }

    #[test]
    fn a_reason_of_many_lines_is_said_in_one() {
        assert_eq!(
            line(3, "a_module::a test", "no compiler:\n  not on PATH\n"),
            "SKIP 3 a_module::a_test: no compiler: not on PATH\n"
        );
    }

    /// libtest shows nothing of a passing test, and a check given up is shown
    /// all the same, with its test and its count; a run that claims its tools
    /// fails it.
    #[test]
    fn a_check_given_up_is_shown_of_a_test_that_passes() {
        if in_the_child() {
            println!("what a passing test prints");
            skipped("the first check: no tool");
            skipped("the second check: no tool");
            return;
        }
        let run = |claims_its_tools| {
            run_in_a_child(
                module_path!(),
                "a_check_given_up_is_shown_of_a_test_that_passes",
                claims_its_tools,
            )
        };

        let (test, passed, printed, said) = run(None);
        assert!(passed, "the child failed:\n{printed}\n{said}");
        assert!(
            !printed.contains("what a passing test prints"),
            "this harness shows what a passing test prints, so a line shown proves nothing:\n\
             {printed}"
        );
        assert_eq!(
            said,
            format!(
                "SKIP 1 {test}: the first check: no tool\n\
                 SKIP 2 {test}: the second check: no tool\n"
            )
        );

        let (_, passed, printed, said) = run(Some("1"));
        assert!(
            !passed
                && printed.contains(&format!(
                    "{REQUIRE_TOOLS_VAR} is set, but this check skipped"
                )),
            "a run that claims its tools passed a check it gave up:\n{printed}\n{said}"
        );
        assert!(
            !said.contains("SKIP "),
            "a check that failed is said to be given up as well:\n{said}"
        );
    }
}
