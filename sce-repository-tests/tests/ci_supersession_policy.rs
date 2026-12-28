// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Every lane keeps its run in flight and queues only the newest commit, and
//! this counts what that costs.
//!
//! ⛔ **REVERSED AGAIN 2026-10-01 by owner decision.** The rule is that a push
//! arriving while a lane is running does NOT cancel it, and that when the run
//! in flight ends, the lane runs once, for the LAST commit pushed meanwhile --
//! not once per commit. Every lane declares `cancel-in-progress: false` on a
//! group shared by every push to a ref. GitHub then holds at most one waiting
//! run per group, and a newer push replaces the waiting one, so the commits
//! between the run in flight and the newest never get a run of their own.
//!
//! The history of this file is two reversals, and both are kept because a
//! reason deleted is a reason that cannot be re-weighed:
//!
//! - Until 2026-09-15 the flag was DERIVED from a median: a lane slower than the
//!   gap between pushes declared `false` or keyed its group on `github.sha`.
//! - On 2026-09-15 the owner required `true` everywhere, because the account's
//!   four repositories put 20-27 runs an hour into one hosted pool that executed
//!   nothing for 165 minutes with 36 runs queued and the oldest at 8.4 hours.
//!   Under a queue that deep `false` protects a run that never started.
//! - On 2026-10-01 the owner required `false` everywhere. Measured that day,
//!   123 runs were active across the account and 55 were `mutation-rounds.yml`,
//!   whose group carried `github.sha`: every push queued beside the last, with
//!   nothing to clear it. That is the queue the 09-15 flip was answering, and it
//!   came from a per-commit group rather than from `false`. A group shared per
//!   ref bounds a lane to one running and one waiting run.
//!
//! **The cost is real and is counted rather than argued away.** A run in flight
//! goes on finishing a commit that is already stale, and holds a runner while
//! it does. For a lane that needs longer than the gap between pushes, the run
//! that follows is for whichever commit was newest when the first one ended, so
//! the lane answers about a commit that may already be old.
//!
//! ⭐ **And what is lost is narrower than "a verdict".** Hosted CI checks out a
//! sha and judges the TREE at it, not the diff, so a green run on a later sha
//! subsumes the runs that never happened: what is lost is not verification of
//! what is on `main` now, but ATTRIBUTION -- which commit broke a thing, once
//! something is broken. Skipping an intermediate commit is safe for exactly
//! that reason, and charges exactly that price: a red costs more to bisect.
//!
//! ⚠⚠ **That subsumption holds for a lane whose answer is about a BRANCH, and
//! NOT for one whose answer is about a COMMIT.** `mutation-rounds.yml` selects
//! by change set: "nothing re-selects them afterwards", so a skipped commit's
//! casefiles are judged by no later run unless that run's range reaches back
//! over them. The old repair was a per-commit group, which is what let the
//! queue grow without bound. This rule forbids it ([`group_is_per_commit`]) and
//! asks of such a lane instead that its range start at the last round that
//! reached a verdict, read from its own run history
//! ([`reads_its_own_run_history`]), never at the push's own `before`.
//!
//! [`must_not_supersede`] still identifies the slow lanes; it no longer decides
//! anything, and the case asserts both populations stay non-empty so the price
//! this decision pays keeps a number attached to it.
//!
//! ## The threshold is measured, not chosen
//!
//! Every number below is re-derivable, and the case named
//! `the_recipe_names_every_field_its_columns_need` holds these commands to the
//! columns they have to fill — a recipe that cannot produce a column is how a
//! table stops being a measurement.
//!
//! ```sh
//! # 1. how often `main` is actually PUSHED -> median 17.6 min (26 gaps over 27
//! #    pushes, 2026-08-30T14:44 .. 2026-09-02T08:46, read 2026-09-02T09:24Z).
//! #    Derive it from the distinct SHAs runs were created for, NOT from
//! #    `git log`: several commits ride one push, so counting COMMIT gaps
//! #    invents gaps no push ever made. Measured 2026-09-02 over one window,
//! #    `git log -40 main` says 21.0 and the pushed SHAs say 17.6 -- the three
//! #    commits at 2026-08-30T23:43 alone contribute two 0.3-minute "gaps".
//! gh run list --limit 300 --json createdAt,headSha,headBranch,event
//! #    keep event=="push" && headBranch=="main", take each SHA's EARLIEST
//! #    createdAt, then the median of adjacent differences
//!
//! # 2. every column of [`LANES`] except the file name, over ITS OWN last 25
//! #    runs -- not a global window, see the warning below.
//! #      cancelled  = conclusion == "cancelled"
//! #      successes  = conclusion == "success"
//! #      median     = successes only, over updatedAt - createdAt
//! #      unfinished = conclusion is null AND status is queued|pending|in_progress
//! #    The last one is why the field list carries `status`: a run that never
//! #    started and one that was skipped both report a null conclusion.
//! for f in .github/workflows/*.yml; do
//!     gh run list --workflow="$(basename "$f")" --limit 25 \
//!         --json conclusion,status,createdAt,updatedAt
//! done
//!
//! # 3. how long each lane goes WITHOUT ANSWERING -- the longest run of
//! #    consecutive pushes for which no run of that lane reached `success` or
//! #    `failure`. Sort the same listing by `createdAt` and take the longest
//! #    streak of runs that are neither. This is the column that separates a
//! #    lane losing verdicts from one deferring them; the cancellation count
//! #    does not, see the warning below.
//! ```
//!
//! A lane whose median successful run exceeds the median push gap cannot be
//! expected to finish between two pushes, so for that lane supersession is not
//! deferral. Measured 2026-09-02 the two populations still separate, but less
//! comfortably than they did that morning: eight lanes from 17.9 to 79.1
//! minutes, and the next one down at 15.2. [`LANES`] carries every figure.
//!
//! ⚠ The eighth arrived by the table's own instruction. `deploy-visualizer.yml`
//! carried a comment naming itself "the one to re-measure first" at 15.9; it
//! was re-measured a few hours later and read 17.9, which is past the line.
//! A row that says what would move it is the only kind that gets moved.
//!
//! ⚠ **A cancellation COUNT is not evidence of the defect, and must not be read
//! as one.** `cancel-in-progress: false` still cancels a PENDING run, so a
//! repaired lane goes on reporting cancellations forever. Measured 2026-09-02,
//! `cpp-suite.yml` -- repaired at `83fc43272a` and long since declaring `false`
//! -- shows 12 cancellations in its last 25 runs, and its eight newest
//! cancelled NO JOB AT ALL: every one was still entirely pending. That is the
//! setting working, not failing.
//!
//! What that reading separates is `true` from `false`, per job rather than per
//! run:
//!
//! ```sh
//! gh run view <id> --json jobs   # a cancelled job with startedAt < completedAt
//! ```
//!
//! ⚠⚠ **And that is ALL it separates -- an earlier version of this paragraph
//! offered it as the discriminator for whether a lane is losing answers, which
//! it is not.** Probed across the whole directory on 2026-09-02, every
//! cancellation of every lane declaring `true` killed started work, down to
//! `sce-forge-codec-clippy.yml` at 1.4 minutes; every cancellation of a lane
//! declaring `false` killed none. Of course: killing the run in flight is what
//! `true` MEANS. A reading that is a restatement of the setting cannot be
//! evidence about the setting.
//!
//! What does discriminate is how long the lane goes without answering --
//! consecutive pushes for which no run reached `success` or `failure`.
//! Measured over each lane's own last 25 runs: `deploy-visualizer` 1,
//! `rust-workspace-tests` 1, `forge-conformance` 2, `regen-reproduces` 5 over
//! 42 min, `cpp-suite` 5, `tree-hygiene` 10, `w3c-tests` 12 over 317 min,
//! `mutation-rounds` 14 over 342 min.
//!
//! ⚠⚠⚠ Read that column and the doctrine below stops being sufficient. The
//! four worst lanes were all repaired by 2026-09-02, three by `false` and one by
//! a per-commit key. `false` protects the run IN FLIGHT, and under a saturated
//! runner pool no run reaches flight to be protected -- `w3c-tests`'s eight
//! newest cancellations were all still pending. The lever this file asserts can
//! be set correctly on every lane and still not control the outcome. What
//! remains is runners, which no assertion here can buy. The 2026-10-01 reading
//! of the same column is the reason the per-commit key is now forbidden: it was
//! the one lever that made the queue deeper rather than shorter.
//!
//! ⚠ **Take the numbers from a global run window and they say something else.**
//! Read first from `gh run list --limit 300`, the same lanes reported 0
//! cancellations for everything under 20 minutes, which made "ever cancelled"
//! look like a clean discriminator. It is not: over each lane's own history
//! even a 0.4-minute lane has been cancelled three times. A global window is
//! dominated by whichever lanes ran most recently and under-samples the rest,
//! so it is the per-workflow query above that this table is built from.
//!
//! ## What `false` does and does not buy
//!
//! With `cancel-in-progress: false` a newly queued run still cancels a PENDING
//! one -- only the run IN FLIGHT and the LATEST commit survive. That is the
//! correct trade here and not a shortfall: these lanes re-ask a fixed
//! population against whatever the tree now holds, so their answer is about a
//! BRANCH and an intermediate commit's verdict is deferred into the next run.
//!
//! A lane whose answer is about a COMMIT cannot lean on that deferral, because
//! nothing re-asks its question afterwards. Until 2026-10-01 it was given a
//! per-commit concurrency key instead, and that key is what let its queue grow
//! without bound: a group carrying `github.sha` puts every push in a group of
//! its own, so nothing ever replaces a waiting run. `mutation-rounds.yml` is
//! that lane. It now shares one group per ref like every other, and starts its
//! range at the last round that reached a verdict so the commits a replaced
//! round would have judged fall inside the next one;
//! `mutation_round_survives_the_next_push` holds that.
//!
//! ⚠ The rule reads the mechanism off the file rather than from a roster of
//! names: [`group_is_per_commit`] looks for `github.sha` in the group, and
//! [`reads_its_own_run_history`] looks for the run listing. Reading only the
//! flag was a defect once: it judged `mutation-rounds.yml` by a property that
//! lane does not depend on.
//!
//! ## Why the table lists every workflow
//!
//! A policy that names only the lanes it repairs cannot tell a lane it has
//! never heard of from one it approved. The completeness case below compares
//! the table against the directory in BOTH directions, so a new workflow is red
//! until somebody measures it -- unclassified is not a pass.

use sce_repository_tests as common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The median gap between pushes to `main`, in minutes.
///
/// A lane slower than this cannot finish between two of them. Re-derive with
/// command 1 in this module's docs -- from PUSHED SHAs, not from `git log`.
///
/// ⚠ This one number classifies every row in [`LANES`], so moving it moves the
/// whole table at once and is never a local edit. It carried 18.9 until
/// 2026-09-02, taken over 2026-08-28/29 by a `git log` recipe that counted
/// commit gaps; re-derived from pushes over one window it is 17.6. Re-take it
/// and the rows TOGETHER, from a single window, or the table ends up comparing
/// lanes measured in one week against a threshold measured in another.
///
/// ⚠⚠ The `--limit` in that recipe is PART of the measurement, not an
/// incidental of it. Re-derived 2026-09-02T09:35Z from the one command at
/// three widths: 12.8 over 20 pushes at `--limit 200`, 17.6 over 27 at 300,
/// and 21.8 over 33 at 400. A wider window reaches back into quieter
/// stretches and the figure climbs with it, so a re-deriver who reads a
/// different number should check the width before concluding this constant
/// has drifted. That conclusion was reached once already, off a recipe that
/// had changed what it measured without saying so.
///
/// ⚠⚠⚠ Which direction that error runs in is the part to keep:
/// [`must_not_supersede`] fires only ABOVE this number, so a LARGER gap
/// classifies fewer lanes as long and is the PERMISSIVE reading. Widening the
/// window loosens the rule, and a re-derivation that widens it has to say so.
const MEDIAN_PUSH_GAP_MINUTES: f64 = 17.6;

/// One row per workflow in `.github/workflows/`, as MEASURED.
///
/// `(file, median successful run in minutes, runs cancelled, successful runs
/// the median was taken over, runs that never finished)`. The window asked for
/// is each lane's own last 25 runs; a lane younger than that reports all it
/// has — `ecma262-lowered-kotlin.yml` has 6, which is why the counts are read
/// alongside the sample size and not as a ratio out of 25.
///
/// ⚠⚠⚠ The fifth column arrived 2026-09-02, and what it replaced was a hole
/// rather than a number. The table recorded cancellations and successes, so a
/// run that did NEITHER — still queued, never started — was in no column at
/// all. `mutation-rounds.yml` is where that mattered: its `0` cancellations
/// read as a healthy lane while FOURTEEN of its last twenty-five runs sat
/// unstarted, the oldest for 5.7 hours. A per-commit group cannot record a
/// supersession by construction, so its cancellation column could never have
/// been anything but zero, and a column that cannot move is not evidence.
///
/// The remaining slack — `25 - (cancelled + successes + unfinished)` — is
/// verdicts of other kinds, a failure or a timeout. Those are ANSWERS, which
/// is why they are the one bucket this table can leave implicit: every run is
/// cancelled, unfinished, or answered.
///
/// The supersession policy is DERIVED from the median rather than written down
/// beside it, so a row cannot record one thing and demand another. Editing a
/// number is therefore the only way to move a lane, which is a visible act;
/// flipping the flag in the workflow is not, and that is what this file exists
/// to catch.
const LANES: &[(&str, f64, u32, u32, u32)] = &[
    // ⚠ STAND-IN, re-borrowed 2026-09-24 when the lane gained a second job
    // that builds `sce-codegen` (its 86 run-driven cases had been skipping).
    // A run now ends with its slower job, so the nearest lane is no longer
    // `spec-snapshot-drift.yml` (0.3, Python only) but `example-codegen.yml`
    // (8.5): a cached debug build of `sce-codegen`, then `scripts/gate`.
    //
    // The residue, stated rather than hidden: the borrowed lane runs its gate
    // over examples, this one over a 413-case suite measured at 72s locally,
    // so the true median may sit a minute or two above 8.5. Both are far under
    // the 17.6-minute push gap, so no plausible correction changes the
    // classification. Replace it after 25 runs of its own, the way
    // `ecma262-lowered-kotlin.yml` was replaced, and delete this paragraph
    // when the number is its own.
    ("authoring-core.yml", 8.5, 0, 0, 0),
    // STAND-IN, 2026-12-21, for a lane of no history: it runs `bazel test` of the trees the module
    // declares, which builds the generator and its crates with Bazel from a cold output base, priced
    // as a cold cargo build of the generator, `windows-msvc.yml`'s borrowed figure (23.7), and above
    // the gap. The lane states the figure in its own workflow, as a long lane must. Replace it after
    // 25 runs of its own and delete this paragraph.
    ("bazel-trees.yml", 23.7, 0, 0, 0),
    // ⚠ STAND-IN, borrowed 2026-10-14 for a lane of no history: it builds `sce-codegen` and then runs
    // `scripts/gate`, as `authoring-core.yml` does (8.5). Its own work is a 34-case suite measured at
    // 81s locally, three of them building and running a C++ library, so the true median may sit a minute
    // or two above 8.5; both are far under the 17.6-minute push gap, so no plausible correction changes
    // the classification. Replace it after 25 runs of its own and delete this paragraph.
    ("targets.yml", 8.5, 0, 0, 0),
    // ⚠ STAND-IN, borrowed 2026-10-28 for a lane of no history: it builds `sce-codegen` and then runs
    // `scripts/gate`, as `targets.yml` does (8.5). It also unpacks the pinned Swift toolchain (cached by
    // version and digest after the first run) and builds three SwiftPM packages; the gate measured 38s and
    // 19s through bx, so the true median may sit a few minutes above 8.5 on a cold runner, both far under
    // the 17.6-minute push gap, so no plausible correction changes the classification. Replace it after 25
    // runs of its own and delete this paragraph.
    ("swift-backend.yml", 8.5, 0, 0, 0),
    // STAND-IN, borrowed 2026-11-20 for a lane of no history: it builds `sce-codegen` and then runs
    // `scripts/gate`, as `authoring-core.yml` does (8.5). Its own work is six C11 generations, a few
    // dozen small cross compiles and six QEMU runs of seconds each, after Arm's toolchain tarball
    // (cached by its install script's hash) and an apt install of QEMU, so the true median may sit a
    // few minutes above 8.5; both are far under the 17.6-minute push gap, so no plausible correction
    // changes the classification. Replace it after 25 runs of its own and delete this paragraph.
    ("c11-mcu.yml", 8.5, 0, 0, 0),
    // STAND-IN, 2026-12-16, for a lane of no history: it runs the CBOR pin's capture over the seven
    // backends, which took 14 and 32 minutes on a build machine as the bx action `capture-cbor-pin`,
    // beside which a hosted runner with four cores builds the generator, the Rust conformance crate,
    // the Kotlin driver and a Swift release package from a cold cache, so the median is put at 45 and
    // above the gap. The lane states the figure in its own workflow, as a long lane must. Replace it
    // after 25 runs of its own and delete this paragraph.
    ("cbor-pin.yml", 45.0, 0, 0, 0),
    ("clang-format-check.yml", 0.8, 0, 25, 0),
    ("clippy-check.yml", 7.7, 0, 22, 1),
    // STAND-IN, 2026-12-24, for a lane of no history: it compiles `sce-codegen` twice from nothing and
    // through no cache, which is what it is for. A build machine takes 2m49s to 3m59s for one, and a
    // hosted runner with four cores longer, so the median is about twenty minutes and above the gap; the
    // lane states the figure in its own workflow, as a long lane must. Replace it after 25 runs of its own
    // and delete this paragraph.
    ("codegen-reproduces.yml", 20.0, 0, 0, 0),
    // ⚠ STAND-IN, borrowed 2026-10-27 for a lane of no history: it configures a scratch tree of the
    // main CMake project from cold after a cached generator build, as `ecma262-lowered-cpp.yml` does
    // (23.7). It then runs only the generation rules and some 2,600 syntax-only compiles in a GCC 15
    // container, so the true median may sit on either side; the lane states the figure in its own
    // workflow, as a long lane must. Replace it after 25 runs of its own and delete this paragraph.
    ("cpp-interface-standard.yml", 23.7, 0, 0, 0),
    // STAND-IN, borrowed 2026-12-17 for a lane of no history: it builds sce-build's test with the
    // generator and then runs `scripts/gate`, as `targets.yml` does (8.5). Its own work is three runs
    // of that test, each compiling the engine's compiled base and seven C++ drivers, so the true median
    // may sit a few minutes above 8.5; both are under the 17.6-minute push gap, so no plausible
    // correction changes the classification. Replace it after 25 runs of its own and delete this
    // paragraph.
    ("cpp-link-toolchains.yml", 8.5, 0, 0, 0),
    // STAND-IN, 2026-12-26, for a lane of no history: it pulls an image, asks clang-query and clang-tidy
    // some fifty questions of files of a few lines, and compiles nothing, as `clang-format-check.yml` pulls one and formats
    // (0.8). The pull is most of it, so the median is put at 3; no plausible correction reaches the
    // 17.6-minute push gap. Replace it after 25 runs of its own and delete this paragraph.
    ("cpp-rule-set-cases.yml", 3.0, 0, 0, 0),
    // STAND-IN, 2026-12-26, for a lane of no history: it builds the C++ scenario suite, whose program
    // alone first built in 56 minutes on a hosted runner, and reads some four hundred files with three
    // compilers and two tools, so the median is put at 90. No plausible correction brings it below the
    // 17.6-minute push gap. Replace it after 25 runs of its own and delete this paragraph.
    ("cpp-rule-set.yml", 90.0, 0, 0, 0),
    // STAND-IN, 2026-12-26, for a lane of no history: it runs one Python script over the tree's text and
    // builds nothing, so the checkout is most of it and the median is put at 1. Replace it after 25 runs
    // of its own and delete this paragraph.
    ("cpp-rule-set-text.yml", 1.0, 0, 0, 0),
    // 12 of its last 25 cancelled while declaring `false`, and that is the
    // setting WORKING: probed 2026-09-02, its eight newest cancellations
    // killed no job at all -- every one was still entirely pending. Its repair
    // (`83fc43272a`, 2026-08-29T00:53) sits BEFORE this window, so the count is
    // post-fix history.
    ("cpp-suite.yml", 79.1, 12, 11, 2),
    // ⚠ STAND-IN, borrowed 2026-12-09 for a lane of no history: it builds the C++ W3C label whole and
    // integration_tests with ThreadSanitizer and runs them, where `w3c-tests.yml` (70.0) builds and runs
    // the same label without it over six shards, so the true median may sit on either side; the lane
    // states the figure in its own workflow, as a long lane must. Replace it after 25 runs of its own
    // and delete this paragraph.
    ("cpp-thread-safe-suites.yml", 70.0, 0, 0, 0),
    // ⚠ STAND-IN, 2026-12-25, for a lane of no history: it checks out the tree and reads the Rust
    // sources of sce-build once in one python3 process, 11 seconds on a workstation, and builds
    // nothing, so the median is about a minute and far below the gap. Replace it after 25 runs of its
    // own and delete this paragraph.
    ("crate-layers.yml", 1.0, 0, 0, 0),
    // ⚠⚠⚠ CROSSED THE LINE, 15.9 -> 17.9 against a 17.6 gap. The row it
    // replaces named itself "the one to re-measure first"; re-measured on
    // instruction 2026-09-02T10:2xZ, it had moved past the threshold, and the
    // rule now requires the `false` this lane carries.
    //
    // ⚠ Its OUTCOME did not deteriorate with it: 22 successes in the window
    // and a longest run of consecutive pushes without an answer of ONE. It is
    // healthier than every repaired lane in this table, and the reason is its
    // `paths:` filter -- most pushes never reach it, so the gap it actually
    // faces is wider than the one this table compares it against.
    //
    // That mismatch is deliberate and its DIRECTION is the argument: the
    // pushes reaching a filtered lane are a SUBSET of all pushes, and the gaps
    // between a subset are never smaller. So [`MEDIAN_PUSH_GAP_MINUTES`] is a
    // conservative stand-in for every filtered lane -- it can demand `false`
    // where it was not needed, never withhold it where it was. Queueing a
    // deploy nothing needed queued is the price of that direction, and it is
    // the cheap side.
    ("deploy-visualizer.yml", 17.9, 2, 22, 1),
    ("doc-check.yml", 0.6, 0, 24, 0),
    ("doc-content-gate.yml", 11.4, 1, 24, 0),
    ("drift-verify.yml", 7.2, 1, 23, 1),
    ("ecma262-lowered-cpp.yml", 23.7, 2, 16, 1),
    // Now measured from ITS OWN hosted runs. This row carried 4.8 borrowed
    // from the `Kotlin W3C Tests` job of `w3c-tests.yml` -- a strict superset
    // of its work -- because the lane had landed 2026-08-30 with no history to
    // take a median over, and the borrowing was recorded here with the
    // instruction to replace it once it had. It has six successes now, median
    // 6.3, so the stand-in is retired.
    //
    // The borrowed bound held: 6.3 is above the 4.8 it stood in for and still
    // far below the gap, so the substitution never changed a classification.
    ("ecma262-lowered-kotlin.yml", 6.3, 0, 6, 0),
    ("embed-vendor-smoke.yml", 15.2, 4, 15, 0),
    ("example-codegen.yml", 8.5, 1, 23, 1),
    ("fmt-check.yml", 8.2, 0, 24, 1),
    // Moved 8.9 -> 22.2 -> 25.5 over one day. Its cancellations killed work
    // rather than a queue slot, which is what `false` is for: `Rust Forge
    // Conformance` was 44.9 min in when the push at 15:29Z took it, and `Build
    // sce-codegen` 20.9 min in at 15:50Z. This lane fans out to five
    // languages, so one supersession discards all five.
    //
    // ⚠ A calmer day does not bring this row back down: measured at 22.2, the
    // six runs of the quietest day median 22.15 -- the same figure as the full
    // window. The heavy tail moved and the middle did not, so moving this row
    // needs a faster lane, not a quieter day.
    ("forge-conformance.yml", 25.5, 4, 19, 2),
    // ⚠ STAND-IN, borrowed 2026-11-16 for a lane of no history: it builds `sce-codegen` and
    // materializes every declared tree, as `regen-reproduces.yml` does (13.9). It does both twice,
    // once at the base and once at the head, so the true median may sit near twice the borrowed
    // figure, past the 17.6-minute push gap; the lane already declares `false` like every other,
    // so the cost of being wrong is a row filed under the wrong population, not a missing guard.
    // Replace it after 25 runs of its own and delete this paragraph.
    ("generated-diff.yml", 13.9, 0, 0, 0),
    // ⚠ STAND-IN, 2026-12-09, for two lanes of no history: the builder of the gate images and
    // its weekly rebuild. Each builds an image from its context on a hosted runner, and the host
    // image compiles its transports from source, so a cold build is put at about three quarters
    // of an hour; neither has been timed. Both declare `false` like every other lane and state
    // the figure in their own workflow. Replace them after 25 runs of their own and delete this
    // paragraph.
    //
    // Since the second amendment of 2026-12-18 to ADR 0215 a push to main that moves a build
    // context starts the builder, and no clock does, so the comparison applies to it on those
    // pushes alone. A push that waits behind a build in flight and is replaced by a newer one
    // loses nothing: a run builds every image of its commit that the registry lacks, not only
    // the ones its push changed, so the newer commit's run builds what the replaced one would
    // have that main still names. Most runs will find a context moved by a push that the
    // registry lacks and build, so the figure that replaces this one is a build's; a run that
    // finds nothing missing ends in about a minute.
    ("gate-images.yml", 45.0, 0, 0, 0),
    ("gate-images-reproduce.yml", 45.0, 0, 0, 0),
    // ⚠ STAND-IN, borrowed 2026-11-17 for a lane of no history: it builds `sce-codegen` and
    // materializes the consumer packages' trees, a subset of what `regen-reproduces.yml` does
    // (13.9), then packs and publishes them. It runs only on a release tag, so its population is
    // a handful of runs a year and no push ever waits on it. Replace it after 25 runs of its own
    // and delete this paragraph.
    ("release.yml", 13.9, 0, 0, 0),
    // Landed 2026-10-10 with the GenMC gate it runs, and reached this table by
    // failing `every_workflow_is_classified` on the push that added it.
    //
    // ⚠ ONE run, so the median is a single observation and not a median.
    // Measured 2026-10-10 over its own listing: created 08:29:00Z, updated
    // 08:32:35Z, conclusion success -- 3.6 minutes, no cancellation, none
    // unfinished. It is the lane's first run, so the cache of the GenMC build
    // was empty for it; whether a warm run is faster is not yet measured.
    // Re-measure it once it has a window; the classification is not close
    // (3.6 against a 17.6 gap), but the number is not yet what the column says
    // it is.
    // ⚠ STAND-IN, borrowed 2026-11-22 for a lane of no history: the gate takes about five minutes on
    // a build machine and a hosted runner has four cores, so the median may sit at 10 to 20. The lane
    // declares `false` like every other. Replace it after 25 runs of its own and delete this paragraph.
    ("formal-models.yml", 13.9, 0, 0, 0),
    // ⚠ STAND-IN, 2026-12-04, for a lane of no history: its parts run at once and the longest,
    // Apalache's search of W3CTest388Flat at its bound, took about 95 minutes on a build machine
    // with one core busy, beside which a hosted runner builds the generator, so the median is about
    // 100 minutes and above the gap. Replace it after 25 runs of its own and delete this paragraph.
    ("formal-symbolic.yml", 100.0, 0, 0, 0),
    // ⚠ STAND-IN, 2026-11-23, for a lane of no history: the gate takes 22 seconds on the workstation
    // (one file, eleven mutants), beside which a hosted runner fetches Verus (36 MB) and installs a
    // minimal Rust release, so the median is a few minutes at the most and below the gap either way.
    // Replace it after 25 runs of its own and delete this paragraph.
    ("formal-proofs.yml", 2.0, 0, 0, 0),
    // ⚠ STAND-IN, 2026-12-06, for a lane of no history in parts: its eight parts run at once, and
    // the longest, Apalache's validation of W3CTest570's run, took up to about 22 minutes on a build
    // machine, beside which a hosted runner builds the generator, so the median is about 35 minutes
    // and above the gap. Replace it after 25 runs of its own and delete this paragraph.
    ("formal-traces.yml", 35.0, 0, 0, 0),
    // ⚠ STAND-IN, 2026-12-11, for a lane of no history: with TLAPS kept in its cache a run is the
    // generator's build, the build of sce-build's `formal_judge` suite, its tests over a fixture of a
    // few states and the proofs of the follower of docs/formal (its nine action modules, its lemmas and
    // the run without a part) and of Door's flat module (one run by hand, 2,796 s with two tlapm at
    // once, and its run without its part as long again), which no machine has timed whole, so the
    // median is put at two hours and five minutes and above the gap; a run on a cold cache also builds
    // TLAPS from its source. Replace it after 25 runs of its own and delete this paragraph.
    ("formal-theorems.yml", 125.0, 0, 0, 0),
    // ⚠ STAND-IN, 2026-12-02, for a lane of no history: the judge alone took 1400 s on a build
    // machine with one core busy (three bodies of one seam and four mutants under Kani), beside
    // which a hosted runner builds the generator and installs the nightly Kani runs on, so the
    // median is about half an hour and above the gap. Replace it after 25 runs of its own and
    // delete this paragraph.
    ("formal-seams.yml", 30.0, 0, 0, 0),
    // ⚠ STAND-IN, 2026-11-27, for a lane of no history: the gate builds the generator in the host
    // image and reads the commits of one range through git, so the median is the build's few
    // minutes and below the gap either way. Its range starts at the last run that reached a
    // verdict, as `mutation-rounds.yml`'s does. Replace it after 25 runs of its own and delete
    // this paragraph.
    ("formal-isolation.yml", 4.0, 0, 0, 0),
    ("genmc-queue.yml", 3.6, 0, 1, 0),
    ("http-endpoint-ssot.yml", 6.0, 7, 17, 1),
    // ⚠ STAND-IN, borrowed 2026-10-27 for a lane of no history: it configures and builds a scratch tree
    // of the main CMake project from cold after a cached generator build, as `ecma262-lowered-cpp.yml`
    // does (23.7), with no tests, then installs it and builds four small probe projects against the
    // prefix, so the true median may sit on either side; the lane states the figure in its own
    // workflow, as a long lane must. Replace it after 25 runs of its own and delete this paragraph.
    ("install-consumer.yml", 23.7, 0, 0, 0),
    // ⚠ STAND-IN, borrowed 2026-12-09 for a lane of no history. It landed 2026-12-07
    // (9460928766a) without a row, and `every_workflow_is_classified` was red from then. It builds every
    // target of the workspace with `cli,sce-rust-mesh/wss` in a target directory of its own, after a
    // `cargo update`, and runs the unit tests, as `clippy-check.yml` (7.7) checks the same targets with
    // the same features through the same compile cache. A build is a check plus code generation and
    // links, and the unit tests follow it, so the true median sits above 7.7: its registry entry prices
    // it at 900s. Both are under the 17.6-minute push gap, which is the first thing its own runs must
    // confirm; past it, its workflow must state its figure. Replace it after 25 runs of its own (it runs
    // weekly and on a manifest change, so that is months) and delete this paragraph.
    ("latest-dependencies.yml", 7.7, 0, 0, 0),
    ("license-verify.yml", 0.3, 0, 3, 0),
    // ⚠⚠⚠ This row is why the fifth column exists, and it was taken under a
    // group that no longer exists. Measured 2026-09-02 its concurrency group
    // carried `github.sha`, so a later push landed in a different group and
    // could supersede nothing, and its `0` cancellations were being read as
    // health when a per-commit group CANNOT record a supersession. What the
    // zero was hiding is the fifth column -- 14 of its last 25 runs had still
    // not started, the oldest queued 5.7 hours. Nothing cancelled them and
    // nothing ran them.
    //
    // ⚠ OWED, 2026-10-01: the key was retired that day, so the cancelled and
    // unfinished columns describe a lane that is gone, and the median is the
    // one figure that still applies. Re-measure the whole row after 25 runs of
    // the shared group. It is kept rather than zeroed because a figure replaced
    // by a guess is worse than one that says what it was taken under.
    ("mutation-rounds.yml", 49.8, 0, 10, 14),
    // Landed 2026-09-14 with the closure ledger it measures, and reached this
    // table by failing `every_workflow_is_classified` on the next round —
    // which is the mechanism working: an unmeasured lane is red, not absent.
    //
    // ⚠ ONE run, so the median is a single observation and not a median.
    // Measured 2026-09-14T05:5xZ over its own listing: created 04:00:37Z,
    // updated 04:04:48Z, conclusion success — 4.2 minutes, no cancellation,
    // no push left unanswered. Re-measure it once it has a window; the
    // classification is not close (4.2 against a 17.6 gap) so a spread of a
    // few minutes cannot move it, but the number is not yet what the column
    // says it is.
    ("nl-ir-closure.yml", 4.2, 0, 1, 0),
    // ⚠ REFUTED, and the row it replaces said the opposite. That row called
    // this lane "the standing evidence that the typical case is not the whole
    // distribution" and implied a repair was owed. Measured 2026-09-02 over
    // its own last 25 runs, the longest run of consecutive pushes leaving it
    // without an answer is FIVE, spanning 42 minutes -- mid-pack, and better
    // than `cpp-suite` (5 / 38 min), `tree-hygiene` (10 / 87 min), `w3c-tests`
    // (12 / 317 min) and `mutation-rounds` (14 / 342 min), every one of which
    // is already repaired. Its deferral works: it answers, later.
    //
    // What made the old claim look strong was the count -- 12 cancellations,
    // all killing started work. That is not evidence: probed across the whole
    // directory, EVERY cancellation of a lane declaring `true` killed started
    // work, because that is what `true` means. The discriminator separates
    // `true` from `false`; it does not separate a lane that loses answers from
    // one that defers them. Consecutive silence does, and is what to measure.
    ("regen-reproduces.yml", 13.9, 12, 12, 1),
    ("rust-workspace-tests.yml", 41.6, 0, 17, 1),
    ("sce-forge-codec-clippy.yml", 1.4, 1, 24, 0),
    ("sce-forge-codec-no-alloc.yml", 1.1, 1, 24, 0),
    ("sce-rust-runtime-no-std.yml", 1.6, 0, 25, 0),
    ("spec-citations.yml", 9.0, 1, 23, 1),
    ("spec-snapshot-drift.yml", 0.3, 0, 24, 0),
    // Re-measured 2026-09-02 and MOVED: 9.9 -> 20.1, cancellations 0 -> 12.
    // The row it replaces was true when it was taken -- bucket that same
    // query by day and 2026-08-28 and 2026-08-29 still median 9.9 and 10.2.
    //
    // What grew is not the work. The `tree-wide gates` job's own successful
    // compute is 8.5..12.4 min, median 11.1, unchanged. The extra ten minutes
    // are QUEUE, and this row measures `createdAt -> updatedAt` because that
    // is the right clock for the question: a run waiting for a runner is
    // exactly the run the next push takes away.
    //
    // The confirming count here is not a ratio, it is unanimous. All of those
    // cancellations killed a job that had ALREADY STARTED, 68s to 1264s of
    // work in -- so `false`, which saves the run in flight, is the setting
    // every one of them needed. Ten are consecutive: every push from
    // `0c5c6204db` (04:28Z) through `0277f53058` (05:56Z), among them
    // `d003d94e1d`, the commit repairing a red THIS job had raised at
    // `070793ddea`. The lane stopped answering at the moment its answer
    // mattered, and stayed stopped.
    //
    // Split the job verdicts out rather than reading the run conclusion --
    // check runs from other workflows land on this run and are not this lane:
    //
    //   gh run list --workflow=tree-hygiene.yml --limit 25 --json databaseId
    //   gh run view <id> --json jobs   # select .name == "tree-wide gates"
    //
    // The reason the drift ran for four days: this lane is where
    // `ci_supersession_policy` runs, so a stale row here silences the only
    // check that would move it.
    // Re-taken in the common window at 20.5 with 11 cancellations over 9
    // successes: the repair pushed at 08:46Z added a success and slid the
    // oldest cancellation out of the 25-run window. Still long, still `false`.
    // ⚠ STAND-IN, borrowed 2026-12-18 for a lane of no history: each job builds AWS-LC for its
    // target, the generator the Mesh's build script runs on the host, and the TLS crates above
    // them, cold where no compile cache serves (the macOS jobs), as `windows-msvc.yml`'s borrowed
    // figure (23.7) prices a cold generator build and more. Replace it after 25 runs of its own and
    // delete this paragraph.
    ("tls-targets.yml", 23.7, 0, 0, 0),
    ("tree-hygiene.yml", 20.5, 11, 9, 1),
    // ⚠ `false` and still the second-worst answer rate in the table: 9
    // successes, and a longest consecutive silence of 12 pushes over 317
    // minutes. Its eight newest cancellations killed NO started work -- every
    // one was cancelled while still entirely pending. That is not the setting
    // failing to protect a run in flight; it is no run ever reaching flight.
    // `false` protects the run that started, and under a saturated runner pool
    // there is none to protect.
    ("w3c-tests.yml", 70.0, 14, 9, 2),
    // STAND-IN, borrowed when the lane landed: it has no run of its own that
    // has finished, so the median below is `clippy-check.yml`'s (7.7) and not
    // an observation. The nearest lane: a cached cargo build of the Rust
    // workspace's crates with warnings denied, then a short run.
    //
    // The residue, stated rather than hidden: a run that misses both caches
    // also compiles `wasm-bindgen-cli` (`cargo install`, a few minutes) and
    // the engine with 44 generated machines in release, so a COLD hosted run
    // may run several times the borrowed figure. It would have to pass 17.6
    // to change the classification, and the lane already declares `false`
    // like every other, so the cost of being wrong is a row filed under the
    // wrong population, not a missing guard. Replace it after 25 runs of its
    // own, and delete this paragraph when the number is its own.
    ("wasm32-scenarios.yml", 7.7, 0, 0, 0),
    // ⚠ STAND-IN, borrowed 2026-11-18 for a lane of no history: after a cached generator build it
    // configures the main CMake project from cold and builds part of it, as `ecma262-lowered-cpp.yml`
    // does (23.7), on a Windows runner with MSVC. It also builds two vcpkg ports and runs a cold Bazel
    // through two channels, so the true median may sit above the borrowed one; the lane states the
    // figure in its own workflow, as a long lane must. Replace it after 25 runs of its own and delete
    // this paragraph.
    ("windows-msvc.yml", 23.7, 0, 0, 0),
    // ⚠ STAND-IN, 2026-12-09, for a lane of no history: it builds the Zenoh binding with upstream's
    // client, the server suite and sce-build's suite of the collision rule, then runs the server at
    // ten thousand sessions, guessed at half an hour and above the gap. Replace it after 25 runs of
    // its own and delete this paragraph.
    ("workspace-ignored.yml", 30.0, 0, 0, 0),
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package has a parent")
        .to_path_buf()
}

fn workflow_dir() -> PathBuf {
    repo_root().join(".github/workflows")
}

/// Every `.yml` in the workflow directory, by file name.
fn workflows_on_disk() -> BTreeSet<String> {
    let dir = workflow_dir();
    let entries =
        std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()));
    entries
        .map(|e| {
            e.expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|n| n.ends_with(".yml") || n.ends_with(".yaml"))
        .collect()
}

/// The `cancel-in-progress:` value of the TOP-LEVEL `concurrency:` block.
///
/// Read as text rather than through a YAML parser, for the reason
/// `mutation_round_survives_the_next_push` gives: what matters is the literal
/// the file carries. Only a block starting at column zero is read, so a
/// job-level `concurrency:` cannot answer for the workflow.
///
/// Returns `None` when the file declares no such block -- which the caller must
/// treat as a failure and not as a default, because a workflow with no
/// `concurrency:` at all supersedes nothing and queues nothing, and that is a
/// third state this table does not describe.
fn top_level_cancel_in_progress(workflow: &str) -> Option<bool> {
    let mut lines = workflow.lines();
    while let Some(line) = lines.next() {
        if line.trim_end() != "concurrency:" {
            continue;
        }
        for body in lines.by_ref() {
            let trimmed = body.trim_start();
            if trimmed.starts_with('#') || trimmed.is_empty() {
                continue;
            }
            // Left the block without meeting the key.
            if !body.starts_with(' ') {
                return None;
            }
            if let Some(value) = trimmed.strip_prefix("cancel-in-progress:") {
                return match value.trim() {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => None,
                };
            }
        }
        return None;
    }
    None
}

/// The `group:` expression of the TOP-LEVEL `concurrency:` block.
///
/// Read as text, and only from a block starting at column zero, for the same
/// reasons [`top_level_cancel_in_progress`] is. Returns `None` when the block
/// declares no `group:`.
fn top_level_concurrency_group(workflow: &str) -> Option<String> {
    let mut lines = workflow.lines();
    while let Some(line) = lines.next() {
        if line.trim_end() != "concurrency:" {
            continue;
        }
        for body in lines.by_ref() {
            let trimmed = body.trim_start();
            if trimmed.starts_with('#') || trimmed.is_empty() {
                continue;
            }
            // Left the block without meeting the key.
            if !body.starts_with(' ') {
                return None;
            }
            if let Some(value) = trimmed.strip_prefix("group:") {
                return Some(value.trim().to_owned());
            }
        }
        return None;
    }
    None
}

/// Whether a lane's concurrency group changes with every commit.
///
/// A group keyed on `github.sha` puts each push in a group of its OWN, so no
/// later push ever replaces a waiting run -- the two are never in the same
/// group to begin with -- and every commit gets a run of its own. That is the
/// opposite of what the owner asked for on 2026-10-01 (the last commit only),
/// and it is also how a queue grows without bound, so it is forbidden.
///
/// Read off the mechanism in the file rather than from a roster of names: a
/// roster would let a lane escape by being named.
fn group_is_per_commit(workflow: &str) -> bool {
    top_level_concurrency_group(workflow).is_some_and(|g| g.contains("github.sha"))
}

/// Whether this lane builds its range from the history of its own runs.
///
/// A lane that selects by change set and takes its range from the push's own
/// `before` loses a commit the moment a pending run is replaced: the replaced
/// run's commits are in nobody's range. The repair is to start the range at the
/// last run of THIS workflow that reached a verdict, which needs the run
/// listing -- `actions/workflows/<file>/runs` -- and the conclusion to filter it
/// by. Comment lines are skipped, so prose describing the mechanism cannot
/// stand in for it.
fn reads_its_own_run_history(workflow: &str) -> bool {
    let code: Vec<&str> = workflow
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();
    let any = |needle: &str| code.iter().any(|l| l.contains(needle));
    any("/actions/workflows/") && any("/runs?") && any(".conclusion ==")
}

/// Whether this lane SELECTS its work from the change set — the property that
/// decides whether a later green subsumes a run that never happened, or
/// replaces nothing.
///
/// Read off the mechanism rather than from a list, for the reason above: a
/// named exemption escapes by being named. A lane that resolves a BASE COMMIT
/// is answering about a COMMIT; one that checks out a sha and runs a fixed
/// suite is answering about a BRANCH, and the newest run of it says everything
/// the skipped ones would have.
///
/// ⚠ **The base is what to look for, not the diff.** Written first as a sweep
/// for `changed-files` / `--changed-from` / `git diff`, this found
/// `mutation-rounds.yml` only through a line of its PROSE. It hands a base to
/// `scripts/gate`, and the selection happens inside the gate script. So a
/// needle list aimed at the diff reads the wrong file: the half that lives in
/// the workflow is the base, and that is the half this can see. (The first
/// spelling's own control caught this, which is the whole reason the control
/// is here.) `event.before` stays a needle although the lane now starts at the
/// last verdict: it remains the fallback for a branch with none.
fn selects_by_change_set(workflow: &str) -> bool {
    const NEEDLES: &[&str] = &[
        // the base a lane hands to whatever selects for it
        "event.before",
        "base_sha",
        "base_ref",
        // or a lane that resolves the change set itself
        "changed-files",
        "tj-actions",
        "--changed-from",
        "CHANGED_FILES",
    ];
    workflow
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .any(|l| NEEDLES.iter().any(|n| l.contains(n)))
}

fn read_workflow(name: &str) -> String {
    let path = workflow_dir().join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// Whether this lane is long enough that supersession loses its verdict.
///
/// ⛔ **No longer decides the flag — kept because it still names a real cost.**
/// Owner's decision 2026-09-15 is that every lane supersedes, so the flag is a
/// constant and this predicate only classifies which lanes PAY for it. The
/// assertion below quotes that population rather than acting on it: a cost
/// nothing counts is one nobody can re-weigh, and this is the number to read if
/// the decision is ever revisited.
fn must_not_supersede(median_minutes: f64) -> bool {
    median_minutes > MEDIAN_PUSH_GAP_MINUTES
}

#[test]
fn every_workflow_is_classified() {
    let on_disk = workflows_on_disk();
    let in_table: BTreeSet<String> = LANES.iter().map(|(f, ..)| (*f).to_owned()).collect();

    // Lower bound before either comparison: an empty directory read, or a
    // table that lost its rows, would satisfy a subset check in one direction
    // and prove nothing.
    assert!(
        on_disk.len() >= 20,
        "only {} workflow file(s) found under {} -- the directory moved or the \
         read failed, and this case cannot say anything about files it did not see",
        on_disk.len(),
        workflow_dir().display()
    );

    let unclassified: Vec<&String> = on_disk.difference(&in_table).collect();
    assert!(
        unclassified.is_empty(),
        "workflow(s) that no row in `LANES` measures: {unclassified:?}\n\
         A supersession policy that has not heard of a lane cannot tell it from \
         one it approved, so an unclassified lane is red and not a pass. Measure \
         it -- the two commands are in this module's docs -- and add its row.",
    );

    let stale: Vec<&String> = in_table.difference(&on_disk).collect();
    assert!(
        stale.is_empty(),
        "`LANES` names workflow(s) that are not in {}: {stale:?}\n\
         A row for a deleted lane is a measurement nothing can contradict.",
        workflow_dir().display()
    );
}

/// A row cannot report more outcomes than its window holds.
///
/// The window the docs prescribe is each lane's OWN last 25 runs, so the three
/// outcome columns summing above 25 is arithmetically impossible for that
/// query however plausible the duration looks. Nothing offline can tell a
/// stale row from a fresh one, but this does catch the shape a hand-edited or
/// half-updated row takes: one column re-taken and the others left behind.
///
/// ⚠ The sum includes `unfinished`, and has to. While the row was two columns
/// wide the check passed on `mutation-rounds.yml` reporting 11 of 25 outcomes,
/// because the fourteen it did not report were in no column to be counted.
#[test]
fn no_row_counts_more_runs_than_the_window_holds() {
    const WINDOW: u32 = 25;
    let mut checked = 0;

    for &(file, _, cancelled, successes, unfinished) in LANES {
        assert!(
            cancelled + successes + unfinished <= WINDOW,
            "{file} reports {cancelled} cancellation(s), {successes} \
             success(es) and {unfinished} unfinished -- {} outcomes out of a \
             {WINDOW}-run window. The columns came from different readings.",
            cancelled + successes + unfinished
        );
        checked += 1;
    }

    assert!(
        checked >= 20,
        "only {checked} row(s) examined -- `LANES` has lost its rows, and this \
         case passes trivially on an empty table"
    );
}

/// The rule: every lane keeps its run in flight and shares one group per ref.
///
/// Three properties, each read off the workflow file rather than from a roster:
///
/// 1. the top-level `cancel-in-progress` is `false`;
/// 2. the group is not per-commit, so a newer push can replace a waiting run;
/// 3. a lane that selects by change set reads its own run history, so the
///    commits a replaced run would have judged fall inside the next range.
///
/// The cost of 1 and 2 is counted at the foot of the case; the readers behind
/// all three are held by `the_mechanism_readers_tell_their_cases_apart`.
#[test]
fn every_lane_keeps_its_run_in_flight_and_queues_only_the_newest() {
    let mut long = 0;
    let mut short = 0;

    for &(file, median, cancelled, successes, unfinished) in LANES {
        let workflow = read_workflow(file);
        let declared = top_level_cancel_in_progress(&workflow);

        let Some(declared) = declared else {
            panic!(
                "{file} declares no top-level `concurrency:` with a \
                 `cancel-in-progress:` literal. That is a third state this \
                 table does not describe -- the lane neither supersedes nor \
                 queues -- so it cannot be judged against a measurement. Give \
                 it a `concurrency:` block."
            );
        };

        // EVERY lane keeps its run in flight. Owner's decision 2026-10-01, and
        // the requirement runs in the direction the decision points: a lane
        // that declares `true` is red, which is the half a workflow edit could
        // otherwise make invisible.
        assert!(
            !declared,
            "{file} declares `cancel-in-progress: true`. Every lane in this \
             repository keeps the run in flight (owner's decision 2026-10-01): \
             a push that arrives while it runs waits in the group's one pending \
             slot, and when the run in flight ends only the newest commit runs. \
             This lane's own row reads {median} min median, {cancelled} \
             cancellation(s), {successes} success(es), {unfinished} that never \
             finished. Set `cancel-in-progress: false`. If this lane genuinely \
             must be cancelled by the next push -- it writes something a stale \
             run leaves broken -- that is a case for a person, not for this \
             flag: say so here and change this assertion with it."
        );

        // A group that changes with the commit gives every commit a run of its
        // own and lets the waiting runs pile up with nothing to replace them.
        // Measured 2026-10-01, that was 55 of the 123 runs active across the
        // account.
        assert!(
            !group_is_per_commit(&workflow),
            "{file} keys its concurrency group on `github.sha`, so every push \
             lands in a group of its own: nothing replaces a waiting run and \
             every commit gets one. The owner asked for the last commit only \
             (2026-10-01). Key the group on `github.workflow` and `github.ref`."
        );

        // ⚠ The lane shape that a replaced run would genuinely damage. A lane
        // that selects from the change set is answering about a COMMIT, so no
        // later run re-takes what a skipped one would have judged. Its range
        // must therefore reach back to the last run that reached a verdict, and
        // the push's own `before` does not.
        //
        // Measured 2026-10-01: `mutation-rounds.yml` is the only lane selecting
        // this way. The sweep is what makes the claim a property of the tree
        // rather than a quotation from one workflow's own prose.
        assert!(
            !selects_by_change_set(&workflow) || reads_its_own_run_history(&workflow),
            "{file} selects its work from the change set, so its answer is \
             about a COMMIT and nothing re-selects it later -- but its range \
             does not start at the last run of this workflow that reached a \
             verdict. A run that replaces a waiting one would then drop the \
             commits that run was for. List the workflow's own completed runs \
             (`actions/workflows/<file>/runs`, filtered on `.conclusion ==`) \
             and start the range at the newest `success` or `failure`."
        );

        if must_not_supersede(median) {
            long += 1;
        } else {
            short += 1;
        }
    }

    // ⚠ THE COST, COUNTED RATHER THAN ARGUED. These lanes cannot finish between
    // two pushes, so the run that follows the one in flight is for whichever
    // commit was newest when it ended, and the one in flight goes on finishing a
    // commit that is already stale. That is what the decision bought, and the
    // number is kept visible so it can be re-weighed rather than rediscovered.
    //
    // Both populations stay non-empty for the reason they always did: if every
    // lane fell on one side, the split below would be describing a table that
    // no longer has two kinds of row in it.
    assert!(
        long >= 1,
        "no lane in `LANES` is slower than the push gap, so the cost this \
         decision accepted is no longer being counted -- either the lanes got \
         faster (re-measure and say so) or the table lost its rows"
    );
    assert!(
        short >= 1,
        "every lane in `LANES` is slower than the push gap, so the short-lane \
         population is empty and the split below says nothing"
    );

    // ⚠ The control for the change-set assertion above. A reader that answered
    // "no" for every file would satisfy it everywhere and assert nothing, which
    // is the vacuous green this module distrusts elsewhere. One lane in this
    // repository does select that way, so the sweep has to find it.
    let change_set_lanes: Vec<&str> = LANES
        .iter()
        .map(|(f, ..)| *f)
        .filter(|f| selects_by_change_set(&read_workflow(f)))
        .collect();
    assert!(
        !change_set_lanes.is_empty(),
        "no lane reads as selecting by change set, so the assertion that \
         protects those lanes was never evaluated. `mutation-rounds.yml` did \
         when this was written -- either it stopped, or the needles in \
         `selects_by_change_set` no longer match how selection is spelled."
    );
}

/// The readers behind the rule, held against inputs this case constructs.
///
/// The rule above can only go red on a workflow that violates it, and none
/// does: every lane complies, so a reader that answered "fine" for every file
/// would pass the rule everywhere and no mutation of the reader could turn it
/// red. Measured 2026-09-15, before this case existed, the mutation
/// `g.contains("github.")` SURVIVED 0/6 for exactly that reason. So each reader
/// is asked here about text that is built to be a violation and text built to
/// be clean, and has to tell them apart.
#[test]
fn the_mechanism_readers_tell_their_cases_apart() {
    let shared = "concurrency:\n  group: ${{ github.workflow }}-${{ github.ref }}\n  \
                  cancel-in-progress: false\n";
    let per_commit = "concurrency:\n  group: ${{ github.workflow }}-${{ github.sha }}\n  \
                      cancel-in-progress: false\n";
    let cancelling = "concurrency:\n  group: ${{ github.workflow }}-${{ github.ref }}\n  \
                      cancel-in-progress: true\n";
    let job_level = "jobs:\n  a:\n    concurrency:\n      group: x\n      \
                     cancel-in-progress: true\n";

    // The flag, from both sides, and a block that is not the workflow's own.
    assert_eq!(top_level_cancel_in_progress(shared), Some(false));
    assert_eq!(top_level_cancel_in_progress(cancelling), Some(true));
    assert_eq!(
        top_level_cancel_in_progress(job_level),
        None,
        "a job-level `concurrency:` answered for the workflow"
    );

    // The group, from both sides.
    assert!(group_is_per_commit(per_commit), "`github.sha` was not read");
    assert!(
        !group_is_per_commit(shared),
        "a group shared per ref was read as per-commit"
    );

    // The run-history reader needs all three needles in CODE, and a comment
    // that merely describes them must not stand in for them.
    let listing =
        "      base=$(gh api \"repos/x/actions/workflows/mutation-rounds.yml/runs?branch=main\" \
                   --jq 'select(.conclusion == \"success\")')\n";
    assert!(reads_its_own_run_history(listing));
    let only_prose =
        "      # gh api actions/workflows/f.yml/runs?x selects .conclusion == success\n";
    assert!(
        !reads_its_own_run_history(only_prose),
        "a comment describing the run listing was read as the listing"
    );
    assert!(
        !reads_its_own_run_history("      base='${{ github.event.before }}'\n"),
        "the push's own `before` was read as the run history"
    );

    // The change-set reader: code counts, prose does not.
    assert!(selects_by_change_set(
        "      base='${{ github.event.before }}'\n"
    ));
    assert!(
        !selects_by_change_set("      # the push event carries event.before\n"),
        "a comment mentioning the base was read as selecting by change set"
    );
    assert!(!selects_by_change_set("      run: cargo test\n"));
}

// ## The prose copies of these two numbers
//
// Both figures above are also written in English, in the workflow that each
// row is about and in two files that argue from them. Those copies are what a
// person reads when they open a lane and ask why it declares what it declares,
// and until 2026-09-02 nothing held them to the table: moving the constant
// from 18.9 to 17.6 left SEVEN copies behind, in five workflows, a design doc
// and `tools/git-hooks/gate_registry.py`, every one of them still naming a gap
// no measurement supported.
//
// A rationale nobody re-measures is worse than none, because it promises a
// derivation it no longer has. The three cases below give the copies an owner.

/// The phrase every prose copy of a measured minute figure is written in.
///
/// A claim is a NUMBER immediately in front of this phrase, so a mention of
/// the phrase without one -- this scanner's own source included -- is not a
/// claim and needs no exemption to be skipped.
const CLAIM_PHRASE: &str = "min median";

/// What separates a claim about the PUSH GAP from a claim about one lane.
const GAP_SUFFIX: &str = "gap between pushes";

/// How far a stated figure may sit from the measured one, in minutes.
///
/// The columns carry one decimal, so this admits a rounding difference and
/// nothing else.
const CLAIM_TOLERANCE: f64 = 0.05;

/// One prose statement of a measured minute figure.
struct Claim {
    minutes: f64,
    about_the_gap: bool,
}

/// Flatten a file to a single line so a claim wrapped across two lines still
/// reads as one sentence.
///
/// Leading comment markers go, and so do the three characters prose uses to
/// quote or emphasise: `*` for markdown bold, a backtick for a code span, and
/// `"` for a sentence split across adjacent string literals. Without that last
/// one the copy in `tools/git-hooks/gate_registry.py` -- whose sentence is
/// built from two literals on consecutive source lines -- reads as a lane
/// claim rather than the gap claim it is.
fn flatten(text: &str) -> String {
    let mut raw = String::new();
    for line in text.lines() {
        let mut trimmed = line.trim();
        for marker in ["///", "//", "#"] {
            if let Some(rest) = trimmed.strip_prefix(marker) {
                trimmed = rest.trim_start();
                break;
            }
        }
        raw.push_str(&trimmed.replace(['*', '`', '"'], " "));
        raw.push(' ');
    }
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Every stated minute figure in `text`, classified.
fn claims(text: &str) -> Vec<Claim> {
    let flat = flatten(text);
    let mut found = Vec::new();
    let mut from = 0;

    while let Some(at) = flat[from..].find(CLAIM_PHRASE) {
        let start = from + at;
        let token = flat[..start].trim_end().rsplit(' ').next().unwrap_or("");
        if let Ok(minutes) = token.parse::<f64>() {
            let after = flat[start + CLAIM_PHRASE.len()..].trim_start();
            found.push(Claim {
                minutes,
                about_the_gap: after.starts_with(GAP_SUFFIX),
            });
        }
        from = start + CLAIM_PHRASE.len();
    }

    found
}

/// Every file git tracks, as an absolute path.
fn tracked_files() -> Vec<PathBuf> {
    let root = repo_root();
    common::repository::paths_git_tracks(&[])
        .into_iter()
        .map(|p| root.join(p))
        .collect()
}

/// Every `--json` field the recipe must ask for, and the column it fills.
///
/// A column is only measured if the command written above can produce it. That
/// stopped being true the moment `unfinished` was added: the recipe asked for
/// `conclusion` alone, and a run that never started reports the same null
/// conclusion as one that was skipped. The number went into the table and its
/// stated derivation could not have reached it — which is the exact defect
/// this file exists to refuse, committed by the round that added the column.
const RECIPE_FIELDS: &[(&str, &str)] = &[
    ("conclusion", "the `cancelled` and `successes` columns"),
    (
        "status",
        "the `unfinished` column, which a null conclusion cannot fill",
    ),
    ("createdAt", "the median's start, and the push-gap window"),
    ("updatedAt", "the median's end"),
    ("headSha", "the distinct pushes the gap is measured between"),
    ("headBranch", "restricting the gap to `main`"),
    ("event", "restricting the gap to pushes"),
];

/// The COMMANDS in the shell block of this module's own documentation.
///
/// Read from the file rather than from `include_str!` of a fragment, because
/// the thing under test is what a person opening this file actually reads.
///
/// ⚠ Shell comments are stripped, and the first version of this reader did not
/// strip them. Its mutation case survived because of it: removing `status`
/// from the `--json` list left the sentence *"`status` is in the field list
/// because ..."* standing three lines above, and the reader accepted the prose
/// as the field. A scanner that counts an explanation as the thing explained
/// certifies exactly the tree it was built to refuse.
fn recipe_block() -> String {
    let path = repo_root().join("sce-repository-tests/tests/ci_supersession_policy.rs");
    let src =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));

    let mut inside = false;
    let mut block = String::new();
    for line in src.lines() {
        let Some(doc) = line.strip_prefix("//!") else {
            continue;
        };
        let doc = doc.strip_prefix(' ').unwrap_or(doc);
        if doc.trim() == "```sh" {
            inside = true;
            continue;
        }
        if inside && doc.trim() == "```" {
            break;
        }
        if inside {
            // Commands only. See this function's docs for what naming a field
            // in a comment was allowed to prove.
            if doc.trim_start().starts_with('#') {
                continue;
            }
            block.push_str(doc);
            block.push('\n');
        }
    }
    block
}

/// The recipe asks for every field the table's columns are derived from.
#[test]
fn the_recipe_names_every_field_its_columns_need() {
    let block = recipe_block();

    assert!(
        block.contains("--json"),
        "the module's shell block carries no `--json` invocation, so either \
         the recipe has gone or this reader stopped finding it -- and a reader \
         that finds nothing agrees that nothing is missing"
    );

    let mut missing = Vec::new();
    for &(field, fills) in RECIPE_FIELDS {
        if !block.contains(field) {
            missing.push(format!("  {field}: fills {fills}"));
        }
    }

    assert!(
        missing.is_empty(),
        "the recipe in this module's docs does not ask for field(s) the table \
         is built from:\n{}\n\
         A column whose stated derivation cannot produce it is not a \
         measurement. Add the field to the `gh run list --json` list above, or \
         drop the column it fills.",
        missing.join("\n")
    );
}

/// The rows this file classifies as unable to finish between two pushes.
fn long_lanes() -> Vec<(&'static str, f64)> {
    LANES
        .iter()
        .filter(|(_, median, _, _, _)| must_not_supersede(*median))
        .map(|(file, median, _, _, _)| (*file, *median))
        .collect()
}

/// No file states a push gap other than [`MEDIAN_PUSH_GAP_MINUTES`].
///
/// The scan is `git ls-files` rather than a list of the files that carry a
/// copy today, because the copy this exists to catch is the NEXT one, written
/// into a file that does not exist yet. A list of today's answers cannot name
/// it by construction.
///
/// ⚠ What this does NOT catch: a copy phrased some other way. The gate owns
/// the canonical sentence, so "a median gap of 17.6 min" evades it. That is
/// the limit of reading English as text, and it is stated here rather than
/// left for a reader to discover -- the answer to a copy in a new phrasing is
/// to rewrite it into this one, not to widen the scanner until it guesses.
#[test]
fn no_tracked_file_states_a_push_gap_other_than_the_constant() {
    let root = repo_root();
    let mut wrong = Vec::new();
    let mut seen = 0;

    for path in tracked_files() {
        // Not UTF-8 means no prose to read, which is not a failure.
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for claim in claims(&text).iter().filter(|c| c.about_the_gap) {
            seen += 1;
            if (claim.minutes - MEDIAN_PUSH_GAP_MINUTES).abs() > CLAIM_TOLERANCE {
                let shown = path.strip_prefix(&root).unwrap_or(&path);
                wrong.push(format!(
                    "  {}: states {} min",
                    shown.display(),
                    claim.minutes
                ));
            }
        }
    }

    assert!(
        wrong.is_empty(),
        "file(s) state a push gap that `MEDIAN_PUSH_GAP_MINUTES` \
         ({MEDIAN_PUSH_GAP_MINUTES}) does not:\n{}\n\
         The constant is the one authority. Moving it moves every copy in the \
         same commit -- a rationale left behind still reads as derived.",
        wrong.join("\n")
    );

    // Each long lane carries one copy, so the floor is read off the table
    // rather than written down. Zero here means the scanner stopped finding
    // claims, and a scanner that finds none agrees with everything.
    let floor = long_lanes().len();
    assert!(
        seen >= floor,
        "only {seen} push-gap claim(s) found where the {floor} long lane(s) in \
         `LANES` each carry one -- the scanner has stopped reading the phrase \
         it owns, and would pass a tree where every copy is stale."
    );
}

/// Every long lane states, in its own workflow, the two numbers that decide it.
///
/// Presence is required rather than merely checked, and that is the point: a
/// rule that only validates copies it happens to find is escaped by deleting
/// the sentence, which is the cheapest way to make a comment stop disagreeing
/// with a measurement.
///
/// A workflow may state its OWN median and no other lane's. A figure copied
/// from a neighbouring lane has nothing that would ever re-derive it.
#[test]
fn every_long_lane_states_its_measured_numbers_in_its_own_workflow() {
    let mut faults = Vec::new();
    let lanes = long_lanes();

    for (file, median) in &lanes {
        let found = claims(&read_workflow(file));
        let (gap, lane): (Vec<_>, Vec<_>) = found.iter().partition(|c| c.about_the_gap);

        if gap.is_empty() {
            faults.push(format!(
                "  {file}: states no push gap. Add \"against a \
                 {MEDIAN_PUSH_GAP_MINUTES} {CLAIM_PHRASE} {GAP_SUFFIX} to `main`\"."
            ));
        }
        if !lane
            .iter()
            .any(|c| (c.minutes - median).abs() <= CLAIM_TOLERANCE)
        {
            faults.push(format!(
                "  {file}: `LANES` measures it at {median} min and its own \
                 comments state {:?}.",
                lane.iter().map(|c| c.minutes).collect::<Vec<_>>()
            ));
        }
        for other in lane
            .iter()
            .filter(|c| (c.minutes - median).abs() > CLAIM_TOLERANCE)
        {
            faults.push(format!(
                "  {file}: states {} min, which is not its own {median} min \
                 row -- a lane speaks for itself or points at the table.",
                other.minutes
            ));
        }
    }

    assert!(
        faults.is_empty(),
        "long lane(s) whose comments disagree with `LANES`:\n{}",
        faults.join("\n")
    );

    // `every_lane_keeps_its_run_in_flight_and_queues_only_the_newest` already refuses an
    // empty long population; this floor keeps THIS case from passing on one.
    assert!(
        !lanes.is_empty(),
        "no lane in `LANES` is slower than the push gap, so this case examined \
         nothing"
    );
}

// ── The runners are shared, so a lane has a budget ──────────────────────────
//
// Everything above is about what a push does to a RUN. Three reversals of the
// cancel flag (09-15, 10-01, and the two before them) never touched the thing
// that kept producing the queue, because the queue was never made by the flag.
//
// The account is a GitHub Free user account, and that plan allows 20 hosted
// jobs to run at once -- in all, for every repository it owns, and the repos
// here share it. A job beyond the twentieth waits for a runner, and neither
// `cancel-in-progress` nor a per-ref group has any say in how long.
//
// Measured 2026-10-02 / 10-03, when the lane below went quiet for nine hours:
//
// - One `mutation-rounds.yml` run, selected wide by a template edit, was 100
//   jobs and 7,939 job-minutes (132 job-hours), the longest job 304 minutes.
//   Every other lane of the same push, together, is about 39 jobs and 285
//   job-minutes. One lane was 28 times the rest of the repository.
// - Nothing capped it, so it took every runner that came free for about eight
//   hours. A `cpp-suite.yml` job was created at 18:44Z and started at 00:53Z,
//   6h09m in the queue for 47 minutes of work, and a run of another repository
//   (21 jobs) waited one to two hours for its own first job.
//   Nothing was wrong with either of them.
// - One of the round jobs then hung until its ceiling. It held the lane's
//   concurrency group, which `cancel-in-progress: false` makes a hold on EVERY
//   later run of the lane: 30 consecutive runs of `mutation-rounds.yml` ended
//   `cancelled` with no job in them, and the lane answered nothing for nine
//   hours.
// - The same shape had been measured and not named twice: 2026-09-02, fourteen
//   of twenty-five runs of this lane unstarted, the oldest for 5.7 hours; and
//   2026-09-15, 36 runs queued across the account with the oldest at 8.4 hours.
//   Both were answered by changing the flag.
//
// So two things bound a lane's claim on the pool, and each is held here:
//
// 1. A job declares how long it may run. A job with no ceiling inherits the
//    platform's 360 minutes, and a hung one keeps its runner -- and, under
//    `false`, its group -- for all of them. The ceilings are measured: twice
//    the longest success in the last eight runs of the lane for a job of 20
//    minutes or more, three times for a shorter one, never under ten.
// 2. A matrix declares how many of its jobs run at once. A generated matrix is
//    as wide as the change that selected it, so without a ceiling its width is
//    the author of the edit's to decide, and a template edit decides 100.
//
// What this does not do, stated rather than left to be discovered: it makes a
// wide selection of mutation rounds ANSWER LATER. At 8 at a time, 100 jobs of
// an hour's work is most of a day. That is the right side of the trade -- a
// lane that cannot finish is not made faster by starving the lanes beside it --
// and the remedy for a selection too wide to answer in a day is narrowing the
// selection, never raising the ceiling.

/// The longest a job may declare. The platform's own is 360; this is the 30
/// minutes of margin `mutation-rounds.yml` already made explicit, so that a
/// timeout arrives with this lane's name on it and not as the platform's.
const JOB_CEILING_MINUTES: u32 = 330;

/// The most of the account's 20-job pool one matrix may take at once: half of
/// it. The other half is what every other lane of every repository shares.
const MATRIX_CEILING: u32 = 10;

/// One job of a workflow: its key, and the lines of its own block.
struct JobBlock<'a> {
    key: &'a str,
    lines: Vec<&'a str>,
}

/// The jobs under the top-level `jobs:` of a workflow, read as text for the
/// reason [`top_level_cancel_in_progress`] gives. A job key is a line indented by
/// exactly two spaces and ending in a colon; its block runs to the next one.
fn job_blocks(workflow: &str) -> Vec<JobBlock<'_>> {
    let mut blocks: Vec<JobBlock<'_>> = Vec::new();
    let mut in_jobs = false;
    for line in workflow.lines() {
        if !in_jobs {
            in_jobs = line.trim_end() == "jobs:";
            continue;
        }
        let blank_or_comment = line.trim().is_empty() || line.trim_start().starts_with('#');
        // A line at column zero that is not a comment ends the `jobs:` block.
        if !blank_or_comment && !line.starts_with(' ') {
            break;
        }
        let key = line
            .strip_prefix("  ")
            .filter(|rest| !rest.starts_with(' '))
            .and_then(|rest| rest.strip_suffix(':'));
        match key {
            Some(key) if !key.is_empty() && !key.contains(' ') => {
                blocks.push(JobBlock {
                    key,
                    lines: Vec::new(),
                });
            }
            _ => {
                if let Some(block) = blocks.last_mut() {
                    block.lines.push(line);
                }
            }
        }
    }
    blocks
}

impl JobBlock<'_> {
    /// The value of `key` declared on the job itself -- four spaces in, so a
    /// step's own `timeout-minutes:` cannot answer for the job.
    fn own(&self, key: &str) -> Option<&str> {
        let prefix = format!("    {key}:");
        self.lines
            .iter()
            .find_map(|line| line.strip_prefix(prefix.as_str()))
            .map(str::trim)
    }

    /// The value of `key` inside the job's `strategy:` block -- six spaces in.
    fn strategy(&self, key: &str) -> Option<&str> {
        let prefix = format!("      {key}:");
        let mut inside = false;
        for line in &self.lines {
            if line.trim_end() == "    strategy:" {
                inside = true;
                continue;
            }
            if !inside {
                continue;
            }
            // Out of the block at the next key of the job.
            if !line.trim().is_empty()
                && !line.trim_start().starts_with('#')
                && !line.starts_with("      ")
            {
                return None;
            }
            if let Some(value) = line.strip_prefix(prefix.as_str()) {
                return Some(value.trim());
            }
        }
        None
    }

    /// A job that calls a reusable workflow runs no steps of its own, and the
    /// ceiling is the called workflow's to declare.
    fn calls_a_workflow(&self) -> bool {
        self.own("uses").is_some()
    }
}

/// Every workflow's text, with its file name.
fn workflow_texts() -> Vec<(String, String)> {
    workflows_on_disk()
        .into_iter()
        .map(|name| {
            let text = read_workflow(&name);
            (name, text)
        })
        .collect()
}

#[test]
fn every_job_declares_how_long_it_may_run() {
    let mut examined = 0;
    let mut faults = Vec::new();
    for (file, text) in workflow_texts() {
        for job in job_blocks(&text) {
            if job.calls_a_workflow() {
                continue;
            }
            examined += 1;
            match job.own("timeout-minutes").map(str::parse::<u32>) {
                Some(Ok(minutes)) if (1..=JOB_CEILING_MINUTES).contains(&minutes) => {}
                Some(Ok(minutes)) => faults.push(format!(
                    "  {file}: `{}` declares {minutes} minutes, outside 1..={JOB_CEILING_MINUTES}",
                    job.key
                )),
                _ => faults.push(format!(
                    "  {file}: `{}` declares no `timeout-minutes:` of its own (or not a \
                     number), so it inherits the platform's 360",
                    job.key
                )),
            }
        }
    }
    assert!(
        examined >= 40,
        "only {examined} job(s) read -- the workflow directory moved or the reader \
         lost the `jobs:` block, and this case cannot judge what it did not see"
    );
    assert!(
        faults.is_empty(),
        "job(s) with no ceiling the platform's would not outlast:\n{}\n\
         A hung job keeps its runner, and under `cancel-in-progress: false` its \
         workflow's group, for the whole of that time. Declare what the lane \
         measures: twice its longest success for a job of 20 minutes or more, three \
         times for a shorter one, never under ten.",
        faults.join("\n")
    );
}

#[test]
fn every_matrix_declares_how_many_of_its_jobs_run_at_once() {
    let mut matrices = 0;
    let mut faults = Vec::new();
    for (file, text) in workflow_texts() {
        for job in job_blocks(&text) {
            if job.strategy("matrix").is_none() {
                continue;
            }
            matrices += 1;
            match job.strategy("max-parallel").map(str::parse::<u32>) {
                Some(Ok(width)) if (1..=MATRIX_CEILING).contains(&width) => {}
                Some(Ok(width)) => faults.push(format!(
                    "  {file}: `{}` runs {width} at once, outside 1..={MATRIX_CEILING}",
                    job.key
                )),
                _ => faults.push(format!(
                    "  {file}: `{}` is a matrix with no `max-parallel:` of its own (or not \
                     a number), so it takes every runner that comes free",
                    job.key
                )),
            }
        }
    }
    // A generated matrix is a `strategy.matrix` whose value is an expression, so
    // the one this account has is in this count; none would mean the reader
    // stopped seeing it.
    assert!(
        matrices >= 1,
        "no matrix read -- `mutation-rounds.yml` declares one, so the reader lost it"
    );
    assert!(
        faults.is_empty(),
        "matrix(es) with no share of the pool:\n{}\n\
         The account's 20 hosted jobs are shared by every repository it owns, and a \
         generated matrix is as wide as the change that selected it: one run of \
         `mutation-rounds.yml` was 100 jobs and held the pool for eight hours.",
        faults.join("\n")
    );
}

/// The words after `option` in a command line, or nothing where it has none.
fn argument<'a>(command: &'a str, option: &str) -> Option<&'a str> {
    let mut words = command.split_whitespace();
    words.find(|word| *word == option)?;
    words.next()
}

/// A lane that reads the runs an earlier run of it kept (docs/adr/0250), or the page
/// it left (docs/adr/0251, D3), takes them from the last run of `main`, so what a pull request or a branch made
/// must never stand under that name. In each such lane one job leaves the
/// store, and it runs on `main`, for no pull request, and whatever the jobs
/// before it ended with.
///
/// The lanes are those that fetch a store, read of every workflow, so the next
/// one is held to this on the day it is written.
#[test]
fn only_a_run_of_main_writes_a_store_of_runs() {
    let mut lanes = 0;
    for (file, text) in workflow_texts() {
        let Some(fetch) = text.lines().find(|line| {
            ["kept_runs.py", "mutation_page.py"]
                .iter()
                .any(|tool| line.contains(&format!("scripts/lib/{tool} fetch ")))
        }) else {
            continue;
        };
        lanes += 1;
        assert_eq!(
            argument(fetch, "--workflow"),
            Some(file.as_str()),
            "{file} reads the runs another workflow kept"
        );
        let lane = argument(fetch, "--lane").expect("a fetch names its lane");
        let store = format!("name: {lane}-kept");
        let (_, jobs) = common::workflow::split_workflow(&text);
        let writers: Vec<&common::workflow::Job> = jobs
            .iter()
            .filter(|job| {
                job.steps.iter().any(|step| {
                    let says = |what: &str| step.body.iter().any(|(_, line)| line.contains(what));
                    says("actions/upload-artifact@") && says(&store)
                })
            })
            .collect();
        assert_eq!(writers.len(), 1, "the store of {file} has one writer");
        let when = writers[0]
            .prelude
            .lines()
            .find_map(|line| line.trim().strip_prefix("if: ${{ "))
            .and_then(|when| when.strip_suffix(" }}"))
            .unwrap_or_else(|| panic!("the job that writes the store of {file} has no condition"));
        // A lane may ask for more, and for nothing instead of these.
        let asks: BTreeSet<&str> = when.split(" && ").collect();
        for held in [
            "always()",
            "github.ref == 'refs/heads/main'",
            "github.event_name != 'pull_request'",
        ] {
            assert!(
                asks.contains(held) && !when.contains("||"),
                "the job that writes the store of {file} runs where `{held}` is not held: {when}"
            );
        }
    }
    assert!(
        lanes >= 3,
        "only {lanes} workflow(s) read as fetching a store of runs; the checkers of \
         the queues and of the formal models each keep one and the mutation rounds a \
         page, so the reader lost them"
    );
}

#[test]
fn the_job_readers_tell_their_cases_apart() {
    let workflow = "\
name: x
on: push
jobs:
  bare:
    runs-on: ubuntu-latest
    steps:
      - run: true
        timeout-minutes: 5

  bounded:
    runs-on: ubuntu-latest
    timeout-minutes: 15
    steps:
      - run: true

  called:
    uses: ./.github/workflows/other.yml

  fanned:
    runs-on: ubuntu-latest
    timeout-minutes: 20
    strategy:
      # a comment inside the block
      fail-fast: false
      max-parallel: 8
      matrix: ${{ fromJSON(needs.x.outputs.m) }}
    steps:
      - run: true

  unbounded-fan:
    runs-on: ubuntu-latest
    strategy:
      matrix:
        os: [a, b]
    steps:
      - run: true
";
    let jobs = job_blocks(workflow);
    let keys: Vec<&str> = jobs.iter().map(|j| j.key).collect();
    assert_eq!(
        keys,
        ["bare", "bounded", "called", "fanned", "unbounded-fan"]
    );
    let by = |key: &str| jobs.iter().find(|j| j.key == key).expect("a job");

    // A step's own ceiling is not the job's.
    assert_eq!(by("bare").own("timeout-minutes"), None);
    assert_eq!(by("bounded").own("timeout-minutes"), Some("15"));
    assert!(by("called").calls_a_workflow());
    assert!(!by("bounded").calls_a_workflow());

    assert_eq!(by("fanned").strategy("max-parallel"), Some("8"));
    assert!(by("fanned").strategy("matrix").is_some());
    assert!(by("unbounded-fan").strategy("matrix").is_some());
    assert_eq!(by("unbounded-fan").strategy("max-parallel"), None);
    assert!(by("bounded").strategy("matrix").is_none());
}
