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
//! The standard library alone, so that a test crate which takes nothing else
//! of the generator includes this file by its path and gives the same answer.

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
/// `reason` completes the sentence "SKIP `<reason>`" and names the check and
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

/// Say that a check did not run, by `reason`.
pub(crate) fn say(reason: &str) {
    eprintln!("SKIP {reason}");
}
