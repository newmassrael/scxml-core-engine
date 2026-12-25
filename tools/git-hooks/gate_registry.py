#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The gate registry: what gates exist, what triggers each, what each needs
# built first, and what each costs.
#
# Gates are identified by a slug, never by position. The previous table
# keyed them by run order ("1", "1b", "2c", "8b"), which made the identifier
# and the schedule the same thing: reordering renamed gates, so the order
# could not be improved without breaking every reference to it, and each new
# gate had to be wedged in with a letter suffix instead of taking a place of
# its own. The evidence that this had stopped working was in the hook
# itself — three gates carried block comments naming a number two lower than
# their own label, left behind by an earlier renumbering, four gates
# mirroring one workflow were split across two number families, five gates
# were missing from the header list, and every label read "N/8" while
# seventeen gates existed.
#
# With slugs, order is derived rather than declared: `deps` says what must
# run first, `cost_s` says what is cheap, and the runner sorts by both. A
# gate added tomorrow lands in the right place without touching any other
# entry.
#
# Which gate a change needs is answered by the `paths:` filter on the CI
# workflow it mirrors, so those filters are read out of
# `.github/workflows/*.yml` rather than restated here — the hook cannot
# drift from CI the way a hand-copied table would, and a workflow that gains
# a path starts triggering its gate on the same commit that widens CI.
#
# Three rules keep the filtering from becoming a coverage hole, which is the
# failure mode a selective hook invites:
#
#   1. A changed path matching NO known glob — not a gate trigger and not
#      the inert list below — forces the FULL run. A new top-level directory
#      therefore gets more verification, never less.
#   2. Gates with no CI counterpart carry an explicit local trigger with the
#      reason written next to it, rather than being silently always-on or
#      silently never-on.
#   3. A gate whose trigger is the catch-all `**` is selected always and
#      counts as classifying nothing. Its workflow runs on every push, so a
#      match carries no information about whether a path is understood —
#      letting it count would mark every path in the repository known and
#      rule 1 would never fire again.

from __future__ import annotations

import argparse
import ast
import calendar
import contextlib
import hashlib
import importlib.util
import io
import json
import os
import pathlib
import posixpath
import re
import shutil
import subprocess
import sys
import types
import urllib.parse
from typing import NamedTuple
from pathlib import Path


def _gate_table() -> types.ModuleType:
    """`gate_table.py`: the entries' reader, and the derivations a gate's run
    shares with this file ("One file per gate" there).

    Compiled from its source and kept under the name it gives itself, the
    three steps its `sibling` takes for every other module, which cannot
    load the module that defines it. Not imported, for the reason `sibling`
    gives: an import reads and writes `__pycache__/`.
    """
    if "gate_table" not in sys.modules:
        path = Path(__file__).resolve().with_name("gate_table.py")
        module = types.ModuleType("gate_table")
        module.__file__ = str(path)
        sys.modules["gate_table"] = module
        exec(compile(path.read_text(encoding="utf-8"), str(path), "exec"),
             module.__dict__)
    return sys.modules["gate_table"]


gate_table = _gate_table()
trigger_globs = gate_table.sibling("trigger_globs")
gate_image = gate_table.sibling("gate_image")

from gate_table import (  # noqa: E402  (loaded by path, above)
    INPUTS_ARE_READS,
    INPUTS_ARE_TRIGGERS,
    PEAK_GENERATOR_BUILD,
    glob_to_regex,
)
from trigger_globs import (  # noqa: E402
    BUILT_INPUTS,
    GENERATOR_WITNESS,
    MAIN_TREE_CONFIGURE,
    READS_DERIVED_FROM,
    build_script_reads,
    built_inputs,
    built_reads,
    bx_action_tables,
    cargo_answer_globs,
    cargo_build_closure,
    cargo_build_targets,
    cargo_command_loads_in,
    cargo_command_reads_in,
    cargo_commands_in,
    cargo_package_load_reads,
    cargo_path_deps,
    cargo_reads_beside,
    cargo_run_reads,
    cargo_workspace_manifests,
    clippy_config,
    compiles_the_generator,
    crate_named_files,
    enrolled_globs,
    generator_features,
    generator_run_time_schemas,
    generator_witness_globs,
    loaded_program,
    named_files_in,
    paths_given,
    pathspec_pattern,
    pattern_gives,
    reads_left_out,
    schema_imports,
    script_with_sources,
    searched_pathspecs_in,
    searched_reads,
    shell_code,
    tracked_paths,
    workflow_paths,
)


# ── Gate table ────────────────────────────────────────────────────
#
# `workflows` names the CI workflow(s) a gate mirrors; its `paths:` filter
# is the trigger. `extra` adds locally-known triggers for what the
# workflow's filter cannot express, and `local` is for gates CI has no
# counterpart for. `deps` names gates whose output this one executes;
# `compiles_generator_apart` says why a gate a landing judges compiles the
# generator itself and names no `codegen-build` there ("A gate that compiles the
# generator says why", below). `judged_by` says of a gate a landing runs only for
# the gates that need it what judges each thing it does ("A prerequisite is run
# for the gates that need it", below).
# `builds` names what the gate builds that other gates build alike (the main
# CMake tree, the generator); what each of those reads is derived once, in
# `BUILT_INPUTS`, and joins the trigger of every gate that names it (see
# "What a build reads" in trigger_globs.py). `searched_by` names the script
# whose text says what the gate reads of the tracked tree ("What a gate's
# own script reads" there), `reads_declared_by` the program that says
# what a run of it reads ("What a gate's program says it reads"), and
# `cargo_run_by` the script whose cargo commands load the workspace ("What a
# gate's cargo commands read"); each joins the gate's key and never its
# trigger. `cargo_answered_by` names the script whose cargo commands' answer is
# the gate's verdict, and what changes that answer, derived from the script
# (the same section), joins its trigger. `oracles_written_by` names the
# bx action that writes the oracles the gate's test judges by, and what that
# action reads and writes, as bx.toml declares it, joins the gate's trigger
# ("The oracles an action writes, judged by a gate" in trigger_globs.py, and
# `oracle_gate_failures` below). `ignored_tests` names, by the
# file each is in, the tests marked `#[ignore]` that the gate's script runs
# by name with `--ignored`, since they need what only that gate has; the
# self-test (`ignored-tests-are-run`) holds each to its file and the script
# ("Tests marked #[ignore]", below). `nothing_to_judge_without` maps a variable
# that names what the gate judges to the words saying so, and a run given none
# leaves the gate out ("A gate with nothing to judge", below); `caller_env` names
# the variables of its caller a unit of the gate is given.
#
# `cost_s` is wall-clock seconds, MEASURED by `scripts/gate --measure --all`
# on a warm tree, not estimated. Warm is the right basis: a push happens on
# a tree the developer has just built, and a cold first build is paid once
# in whatever order the gates run. Two limits are worth stating rather than
# discovering later. The numbers come from a full run, so a gate that
# benefits from an earlier gate having warmed the cargo cache reads cheaper
# here than it would in isolation — which is the number that matters for
# ordering a full run, and the wrong one for judging a single gate.
#
# The clock used to be whole seconds, which put a floor under this table: a
# gate finishing in a fifth of a second read 0, so its declaration could
# never be checked against anything and stayed a chosen number. `scripts/gate`
# keeps a millisecond clock since 2026-09-02 and `cost_s` carries fractions
# where a gate earns them; `a sub-second cost keeps the clock that read it`
# in the self-test refuses to let that instrument go away again.
#
# Re-measure after any gate's work changes materially; a stale cost is a
# wrong order, not a wrong comment. The value that motivated all of this
# was `ledger-citations`: the hook's prose called it "sub-second per
# workspace" and it sat last of seventeen, while a measurement puts the
# whole gate at 157s — still nowhere near last, and the prose was
# describing one step of it.

# ── Tests marked #[ignore] ────────────────────────────────────────
#
# A test marked `#[ignore]` needs what no Rust lane has (a tool one gate
# installs or carries in its image, or minutes the suites cannot spend), and
# every `cargo test` that does not ask for it skips it, which reads as a pass.
# So the gate that has what it needs names it in `ignored_tests` and runs it by
# name through the one library that runs such a test and holds it to having
# run (`sce_gate_ignored_tests`); `ignored-tests-are-run` in the self-test
# holds the three together. `every-ignored-test-is-named` reads the other way,
# from the tree: a tracked Rust test marked `#[ignore]` that no gate's
# `ignored_tests` names is run by nobody whatever its reason says, so it is
# refused, and so is an `#[ignore]` that gives no reason
# (`ignored_test_failures`). On 2026-12-09, when the rule arrived, no gate ran
# any of those the tree held.
#
# The other runners' markers that leave a test out of every run, Kotlin's
# `@Ignore` and `@Disabled`, Swift Testing's `.disabled(`, Python's
# `@unittest.skip(` and `@pytest.mark.skip(`, and GoogleTest's `DISABLED_`,
# have no switch a gate could pass to run the test, so the same rule refuses
# them (`UNCONDITIONAL_SKIPS`). A test that needs what a machine may lack skips
# on that absence instead (a variable a gate sets, a tool it installs), which
# the gate that provides it then runs.
#
# A GoogleTest test compiled only under a preprocessor condition, and a test
# registered only under a CMake option that defaults OFF, are left out of every
# tree where the condition is false; the same rule holds each such condition
# to the gates whose build meets it (CONDITIONAL_TESTS, OPTION_GUARDED_TESTS).
IGNORED_TESTS_LIBRARY = "scripts/lib/ignored_tests.sh"
IGNORED_TESTS_RUNNER = "sce_gate_ignored_tests"

# ── The push budget ───────────────────────────────────────────────
#
# The ceiling on what a push may cost the developer, in the wall-clock
# seconds `cost_s` is measured in. Since 2026-11-28 a gate a landing judges
# declares what it takes WHERE THE LANDING QUEUE JUDGES IT (the median of its
# last ten landing runs in the integrator's timings.tsv): the queue's
# judgment is what this ceiling bounds, it runs each unit in a copy of the
# tree on a build machine, and there the gates read three to ninety times
# their warm figures (nl-ir-closure 1.3s warm, 117s there). A warm figure
# under-declares the one cost the budget exists to bound. Set by the owner: a push
# takes under five minutes. It bounds every push, an update to main
# included: the landing queue's judgment selects what any push selects, and
# the gates that do not fit are `ci_only`, which hosted CI audits after they
# land (see "What `ci_only` means" above GATES).
#
# It bounds the WORST case, not the average. Rule 1 hands back every gate
# a push can run for any unclassified path, so that set is what a developer
# can actually be made to wait for, and bounding the median would leave the
# longest pushes — the ones that decide whether anybody keeps using the
# hook — unbounded.
#
# The costs it sums are the WORSE of two `--measure` runs of the same set,
# not one run. Measured 2026-08-22: the same gates varied by as much as 27s
# between consecutive warm runs (`clippy` alone read 15s and then 42s), so a
# ceiling built on a single run is a ceiling met on lucky runs. Taking the
# max is what makes "under five minutes" a property of every push rather
# than of the run that happened to be measured.
#
# What this replaced is worth recording, because the numbers were wrong in a
# direction nobody would have noticed. Before the ceiling, the local set was
# never timed end to end: the declared costs summed to 659s and the first
# real measurement of them was 529s — with `tree-hygiene` alone reading 193s
# against a declared 13. Selections over the previous forty commits, priced
# with those stale numbers, came out at median 382s and worst 969s, so even
# the diagnosis that motivated this was built on figures that were fifteen
# times off in one place.
#
# `budget_is_not_exceeded` in the self-test enforces it. That is the point
# of writing it down as a number: a gate that grows past the ceiling, or a
# new one that does not fit, fails here rather than being discovered as a
# push somebody started bypassing. The fix is to move the most expensive
# gate to `ci_only` — the same greedy rule that produced today's set —
# never to raise this constant without the owner saying so.
#
# 300 -> 120 on 2026-12-07, by the owner, who asked that every heavy gate move to CI
# (docs/adr/0196 quotes the instruction).
# At 300 the judgment the model priced at 295s took a median 987s a round in
# the queue's own record, and four units carried it: `clippy` 260s,
# `ecma262-lowered-kotlin` 187s, `w3c-go` 143s and `nl-ir-closure` 117s,
# each a build the landing seat pays and a developer's tree does not. The
# greedy rule above, run against 120, moves exactly those four and leaves a
# judgment of 67s; the rest are checks of the tree that build nothing but the
# generator `formal-isolation` needs, whose verdict a follow-up commit cannot
# repay because it judges how the commits are cut.
PUSH_BUDGET_S = 120

# ── A gate the landing judges over the ceiling: `judged_over_ceiling` ──
#
# The greedy rule above moves the most expensive gate to `ci_only` until the
# rest fit, and it is the rule for every gate but one kind: a gate the owner
# has the landing judge whatever it costs, because what it finds is a red no
# follow-up commit repays cheaply. Its entry says `judged_over_ceiling`, with
# the reason as its value, and the budget holds the rest (`held_to_ceiling`):
# its cost is said where it is paid, in the plan and the queue's own timings,
# and not folded into a ceiling it does not fit. It is no way out of the
# budget for a gate that is merely slow: such a gate is not `ci_only`, keeps
# its verdict (`cache: True`) and is keyed on what it reads, so it costs a
# landing only when the change reaches its key, and docs/adr/0196 names it
# with the owner's reason; `a-gate-judged-over-the-ceiling-says-why` in the
# self-test holds the first three.
#
# Two gates today. `forge-goldens` judges the goldens of tests/forge/expected,
# the oracles of `forge_conformance`, which the landing queue neither writes
# (bx.toml `[land]`) nor, until this gate, read: a golden the generator no
# longer writes could land, and only hosted CI's run of the workspace suite
# after landing would find it (docs/adr/0196, the amendment of 2026-12-23).
# `workspace-compiles` judges that every target of the workspace compiles, on
# the candidate the queue lands: commits that apply to one another cleanly need
# not compile together, and a main that does not compile stops every branch and
# every lane built on it. Until it, each session compiled its own branch before
# it submitted, a tree nobody lands (the same record, the amendment of
# 2026-12-25).


def held_to_ceiling(table=None) -> set[str]:
    """The gates `PUSH_BUDGET_S` bounds: every gate a push can select (not
    `ci_only`) but the ones the landing judges over the ceiling
    (`judged_over_ceiling`)."""
    table = GATES if table is None else table
    return {slug for slug, spec in table.items()
            if not spec.get("ci_only") and not spec.get("judged_over_ceiling")}

# What the ceiling is held against: how long the judgment takes, not how many
# seconds of gates it adds up to (docs/adr/0160). The landing queue's judgment
# and a push's both hand the gates to bx as units, and bx runs them at once on
# the build machines that take this repository's units, so the judgment ends
# when its last unit does: a schedule's makespan. For m machines and units of
# costs c, no schedule finishes before max(max c, sum c / m), and greedy list
# scheduling finishes within a unit of it (Graham 1966), so that bound, plus
# what a batch costs beside its unit, is the judgment's length.
#
# LANDING_MACHINES: the machines whose landing runs the integrator recorded in
# timings.tsv (five build machines; 2026-11-28).
# BATCH_OVERHEAD_S: a batch's seconds beside its unit, on main ca4099e59bc
# (2026-11-28): 24, 35, 35, 29, 24 and one 108 on a machine that took a whole
# pack after a gc (bx's open item); median 32, declared 35.
LANDING_MACHINES = 5
BATCH_OVERHEAD_S = 35


def judgment_seconds(costs) -> float:
    """How long a judgment of units of these costs takes on the build machines:
    the lower bound of the schedule's makespan, plus a batch's overhead."""
    costs = [c for c in costs if c]
    if not costs:
        return 0.0
    return BATCH_OVERHEAD_S + max(max(costs), sum(costs) / LANDING_MACHINES)

# ── How much of that ceiling is declared in figures no run can check ──
#
# `PACE_NORMALISED` below records the costs that are a share of a full push
# rather than a stopwatch read of the gate alone. That distinction has a
# consequence the map itself does not state: such a figure cannot be
# checked. `budget_breach` compares a declaration against a measurement,
# and those two are the same kind of number only for a gate that was timed
# alone — so every paced entry is a slice of the ceiling that no run,
# however carefully it measures, can say is still true.
#
# `drift_report_lines` calls an empty map this work's success condition,
# "because each entry leaves when its gate is honestly re-measured on a
# quiet machine". Nothing measured that sentence and the map grew to six
# entries carrying 149s of the 177s a push can select, so the sentence
# became this number.
#
# The road works, and 2026-09-02 walked it to the end. Five entries left in
# one day — `nostd-mcu` 16->9, `forge-go` 36->15, `w3c-go` 52->10,
# `http-endpoint-ssot` 4->0.185, `codegen-build` 41->0.111 — and the share
# went 0.842, 0.782, 0.651, 0.421, 0.397, 0.0. Every declared cost a push
# can select is now a figure somebody read off a clock.
#
# ⚠ Zero does not retire this constant, it arms it. The check is an
# EQUALITY, so the first pace-normalised cost to reach the local set fails
# here — which is the state this was written to reach, not a reason to
# delete it.
#
# ⚠⚠ What zero does NOT cover, stated rather than hidden: `w3c-kotlin` is
# still in the map, and it is `ci_only`, so no push selects it and this
# fraction cannot see it. That is the right scope for a PUSH budget, and it
# does mean the map itself is not empty — the last entry is watched by
# nothing here.
#
# ⚠ Two things that attempt got wrong, worth keeping because both are easy
# to repeat. It first read a COLD figure (a push measured 32s that hour) as
# evidence against the warm one and kept the stale 16 — but the header says
# warm is the basis, and a cold reading says nothing about a warm figure.
# And "on a quiet machine" is not a condition this box can meet: five AI
# loops live here and the load moved 9 -> 95 while those runs were taken.
# What worked was repeating the measurement until it settled and reading
# the band, then taking the worse of the last pair. A single reading here
# says nothing; the first three of nine were still filling caches.
# 0.287 -> 0.237 on 2026-09-17. Nothing about the paced figures changed; the
# DENOMINATOR grew, because `forge-c11` added 17 measured seconds to what a push
# can select. The share is therefore smaller for a good reason, and the rule
# here is to follow it down rather than bank the slack: a ceiling left above
# the real share stops being a ratchet and silently permits the next
# unmeasured cost to be added back.
# 0.237 -> 0.133 on 2026-11-20, for the same kind of reason: `clippy` came back
# into the push with 82 measured seconds, so the denominator grew to 188.485s
# while the 25 paced seconds of `codegen-build` stayed where they were.
# 0.133 -> 0.031 on 2026-11-28: the landing gates declare what they take where
# the landing queue judges them (docs/adr/0160), so the denominator is now
# 815s while `codegen-build`'s 25 paced seconds stay.
# 0.031 -> 0.240 on 2026-12-07, the first rise, and for the same kind of reason
# as the falls: nothing became paced, the four gates the landing no longer
# judges left the denominator (docs/adr/0196), which is now 104s against
# `codegen-build`'s same 25.
# 0.240 -> 0.210 on 2026-12-09, for the same kind of reason as the falls before
# it: `formal-parse` joined the push with an estimated 15s, so the denominator
# is 119s against `codegen-build`'s same 25.
# 0.210 -> 0.152 on 2026-12-09, the same day and the same reason: `formal-parse`
# also reads the modules of the properties fixture, its estimate 15s -> 60s, so
# the denominator is 164s against `codegen-build`'s same 25.
# 0.152 -> 0.347 on 2026-12-24, a rise for the reason of 2026-12-07: nothing became
# paced, `formal-parse` and `nostd-mcu` left the denominator when their costs were
# read from the landing queue's runs (docs/adr/0196), and it is now 72s against
# `codegen-build`'s same 25.
PACED_BUDGET_SHARE_CEILING = 0.347

# ── When each cost_s was measured ─────────────────────────────────
#
# The header above says `cost_s` is warm wall-clock, measured rather than
# estimated, and that "a stale cost is a wrong order, not a wrong comment".
# It gives no way to ASK whether one is stale. Every date lives in prose
# beside the number — "77s measured 2026-08-22 (declared 42)", "41s,
# pace-normalised from the 2026-08-23 push" — and prose is not a thing a
# gate can read. Measured 2026-09-02: of 35 slugs, prose carries a date
# near 15 of them, and a scan cannot even tell those apart from the dates
# that describe an incident rather than a measurement, because a slug's
# comment block runs into its neighbour's.
#
# So the date moves here, where it is data. A slug ABSENT from this map is
# unmeasured, and that is not a free pass: `every_cost_declares_when_it_was
# _measured` in the self-test holds the absent count to the ceiling below,
# and the ceiling may only fall. Both directions fail — more unmeasured
# slugs than the ceiling is a regression, and FEWER means somebody measured
# one and left the ceiling behind, which is how a ratchet quietly stops
# ratcheting.
#
# Filling one in means running it: `scripts/gate --measure <slug>` on a warm
# tree, then putting the number in `cost_s` and today's date here. CI cannot
# do it — CI is cold by construction, and this repository's own measurement
# says the two differ by 24x in the worst case (`cpp-suite`: declared 110s,
# 2647s on a runner) and by 0.25x in the other direction (`ledger-citations`:
# declared 121s, 30s on a runner). That spread is why the date matters more
# than another number would: it is the only thing that says whether the
# figure still describes the gate.
COST_MEASURED: dict[str, str] = {
    # Measured on arrival at 0.262 on 2026-09-19, and not again while the
    # suite grew to 413 cases. Retaken 2026-09-24 as the suite run directly
    # (`python3 -m unittest discover`), because `scripts/gate --measure` is
    # now refused locally for this repository: 155s with an opt-0 generator,
    # 72s with the opt-1 one `Cargo.toml` now builds, under load 23. The
    # figure is a stopwatch read of the gate's own work, not paced.
    "authoring-core": "2026-09-24",
    # The suite run directly (`python3 -m unittest discover`) with the pinned generator, warm, 34
    # cases, 81s. The first runner time will replace it.
    "targets": "2026-10-14",
    # The gate script run once end to end through `bx --local` on 2026-10-08,
    # with Node and Chrome both replaying: 107s with the dependencies built,
    # under load 5. The run before Chrome was added read 128s on a first
    # dev-profile build, under load 20. Not taken by `scripts/gate --measure`,
    # which is refused locally for this repository.
    "wasm32-scenarios": "2026-10-08",
    # The four cheapest unmeasured gates, timed together on 2026-09-02.
    # Every `cost_s` here survived the re-measurement unchanged, and the two
    # that looked like drift are why this field is a DATE and not a second
    # number:
    #
    #   * `http-endpoint-ssot` ran 0s against a declared 4s and the drift
    #     report named it. Its own comment already explains that 4 — "4s,
    #     pace-normalised on 2026-08-24. It read 0 because the scan itself
    #     is 124ms; what the 0 left out is the process the runner has to
    #     start around it". Following the report would have undone a
    #     deliberate decision, so the number stays and the date moves.
    #   * `rustdoc-links` ran 3s against 4s. The report stayed quiet — that
    #     is inside its noise floor — and a one-second wobble is not a
    #     reason to rewrite a figure somebody chose.
    #
    # So a measurement can confirm a cost without changing it, and until
    # this map existed there was no way to record that it had happened.
    # The residue, stated rather than hidden: the registry still cannot say
    # WHICH numbers are pace-normalised — that lives in prose, and a future
    # drift report will keep pointing at `http-endpoint-ssot` every time.
    # `codegen-build` left `PACE_NORMALISED` on 2026-09-02 and took the last
    # local entry with it: no gate a push can select now declares a
    # pace-normalised cost, so `PACED_BUDGET_SHARE_CEILING` is 0.0.
    #
    # It was the entry three rounds called un-retirable, and the reason was
    # a misreading each time — first that a stopwatch could not replace a
    # paced figure, then that the warm 0 was the gate's nature rather than
    # the clock's floor. Both were answered by reading this file's own
    # header: warm is the basis, cold is paid once and out of scope.
    "codegen-build": "2026-09-02",
    "embed-manifest-failfast": "2026-09-02",
    # 0.04s on 2026-11-04 (`check --rev HEAD` over 196 inputs): two git
    # listings and a comparison, no build and no clang.
    "embed-manifest-stamp": "2026-11-04",
    # `forge-go` left `PACE_NORMALISED` on 2026-09-02, the second entry to go.
    # Seven readings: five `--measure` runs at 27 17 16 15 10 and two real
    # pushes at 10 and 12. Drop the first — caches were still filling — and
    # the band is 10-17s against a declared 36, which `cost_is_stale` calls
    # stale by a wide margin.
    #
    # ⚠ The three runs meant to confirm the band never happened, and the
    # reason is worth more than they were: `~/.cargo/.package-cache` is a
    # GLOBAL lock, and a sibling session's `cargo build --release
    # --workspace` in another repository held it for the whole attempt. This
    # gate looks like a Go gate but `conformance/generate.sh` rebuilds
    # `sce-codegen` when cargo is on PATH, so it queues behind that lock like
    # the other 14 of the 36 gate scripts that invoke cargo. A run that spent
    # its time blocked measures the lock, not the gate — such a reading is
    # discarded, not averaged in. The discriminator is `ps` for the holder,
    # never load average.
    "forge-go": "2026-09-02",
    "http-endpoint-ssot": "2026-09-02",
    "license-ssot": "2026-09-02",
    # 0.01s, three direct runs reading 0.01 0.01 0.01. It stats two
    # directories and greps one document; there is nothing in it that grows
    # with the tree except the number of vendored libraries, of which there
    # are two.
    "web-vendor-licenses": "2026-09-17",
    # 5.5s, three runs reading 5507 5593 5581 ms. Almost all of it is loading
    # the engine WASM once and laying out 13 documents; it grows with the
    # fixture count, which the gate derives rather than fixes.
    "visualizer-layout": "2026-09-17",
    # Re-timed 2026-09-15, when row S3 began asking the AOT registrar by
    # compiling a probe against it: `scripts/gate --measure nl-ir-closure`
    # read 1.198s, and five direct runs of the script read 1188 1223 1244
    # 1186 1309 ms, against 158-176 ms on the day it was written. The
    # difference is those two syntax-only compiles; the rest is still grep
    # over source (binaries and build trees pruned) plus one short Python
    # pass over the AOT headers. Load average was 1.3 with other sessions'
    # loops running, and this tree's costs are not trustworthy to within a
    # factor of two under that load.
    #
    # Re-timed again the same day, when row G4 began asking `sce-codegen
    # requirement-closure` the way S3 asks the registrar: 1.332 1.311 1.330s
    # with the binary current, so the three process starts cost about 0.13s
    # and the declared figure moved 1.2 -> 1.3. The run that found the binary
    # stale read 12.946s, 11.53s of it the rebuild — recorded here so the next
    # reader of a 13s reading knows which of the two they took.
    "nl-ir-closure": "2026-09-15",
    # `nostd-mcu` was re-timed on 2026-09-02 and LEFT `PACE_NORMALISED`: the
    # first entry to do so. Nine consecutive runs read
    #
    #     22  22  13  7  7  6  9  9  7
    #
    # — the first three still filling caches, then a settled 6-9s band. The
    # declared 16 was genuinely stale (`cost_is_stale(16, 9)` is true), so
    # `cost_s` is now 9, the worse of the last pair.
    #
    # ⚠ The first attempt at this round kept the 16 and argued that `cost_s`
    # has to predict a COLD push, because the same gate read 32s cold in a
    # push that hour. That reasoning contradicts the header twelve lines
    # above — "Warm is the right basis: a push happens on a tree the
    # developer has just built, and a cold first build is paid once" — and
    # the paragraph right here, which says filling an entry in means
    # "putting the number in `cost_s`". A cold reading is not evidence about
    # a warm figure. Recorded because the argument was persuasive and wrong.
    "nostd-mcu": "2026-12-24",
    # Read from the landing queue's runs of its unit (bx's timings.tsv), not by
    # `scripts/gate --measure`: the seat the push budget bounds.
    "formal-parse": "2026-12-24",
    "rustdoc-links": "2026-12-04",
    # `w3c-go` left `PACE_NORMALISED` on 2026-09-02, the third and cleanest.
    # Six runs read 9 10 9 10 10 10 with no cache-filling ramp and no lock
    # contention, against a declared 52 — stale by five times. The lock check
    # (`ps` for a cargo holder before starting, and a grep for "Blocking
    # waiting for file lock" in each run's log afterwards) is what turned a
    # measurement that had to be abandoned twice into one that settled on the
    # first try.
    "w3c-go": "2026-09-02",
    # 17s on a quiet machine (load 1.33, nothing else building in this tree).
    # Measured on the lane's first existence rather than inherited from a
    # sibling: the C11 arm generates 12 headers and compiles one C file, so
    # borrowing forge-cpp's 59s would have overstated it more than threefold
    # and eaten push budget that is not being spent.
    "forge-c11": "2026-09-17",
    # 52s, timed on the lane's first existence rather than inherited from a
    # sibling. Two readings were taken, 52 and 1, and the 1 is DISCARDED for
    # the reason `forge-go` above discards a lock-bound run: Gradle found every
    # task up to date and did no work, so that reading measures the cache and
    # not the gate. 52 is what it costs when it has something to do, which is
    # the only time the change set selects it.
    "forge-kotlin": "2026-09-18",
    # 38s, the worse of two runs of the gate script through bx (38 and 19).
    "swift-backend": "2026-10-28",
    # 76s, the lane script under the gate through bx (see the gate's own entry).
    "w3c-swift": "2026-11-01",
    # 11s, the lane script under the gate through bx (see the gate's own entry).
    "ecma262-lowered-swift": "2026-11-01",
    # 102s, the lane script under the gate through bx (see the gate's own entry).
    "forge-swift": "2026-11-01",
    # 72s, `scripts/gate genmc-queue` on a build machine with two harnesses and
    # ten mutants each, the first run that read GenMC's reports rather than its
    # exit codes.
    "genmc-queue": "2026-10-10",
    # 367s, the gate through bx with four cores, the first run with the models of
    # ADR 0116 and ADR 0117 (208s on a build machine with three cores before them).
    "formal-models": "2026-11-23",
    # 22s, `scripts/formal/proofs.py` on the workstation, eleven mutants, Verus fetched.
    "formal-proofs": "2026-11-23",
    # 451s, the gate's script through bx on a build machine, cold (its entry says why
    # that and not a warm reading).
    "rust-version": "2026-10-20",
    # 1363s against a declared 151 — the widest gap this table has recorded,
    # and the first entry for a `ci_only` gate, which is why it went unseen:
    # the drift report prices what a push selects, and nothing selects this.
    # `scripts/gate --measure workspace-tests` on a warm tree, load 4, with
    # `SCE_GATE_NO_FAIL_FAST` unset — the switch changes what is REPORTED,
    # not what is run, so it does not change the figure. Two nearby readings
    # corroborate the band rather than the number: 1231s for the same command
    # timed from outside, and 1184s for a fail-fast run that stopped at 180 of
    # 504 binaries. Load cannot account for nine times.
    "workspace-tests": "2026-09-20",
    # 641s, one run of the gate's unit through bx on eight cores, in a target
    # directory of its own and with its reads followed (see its entry).
    "workspace-compiles": "2026-12-25",
    # 490.4s, its unit in the landing of that day (see its entry).
    "forge-goldens": "2026-12-25",
}

# Exactly how many slugs are absent from COST_MEASURED. Not an upper bound
# with slack — an equality, so measuring one gate forces this down in the
# same commit and the count cannot drift away from the map.
#
# 25 -> 26 on 2026-10-20, the one direction this is not meant to move, and
# named here so it is not mistaken for slack: `w3c-rust` arrived as the gate
# form of a lane that had been running inline, with no timing of the script.
# Timing it on a warm tree and dating it in COST_MEASURED brings this back.
#
# 26 -> 27 on 2026-10-27, the same direction for the same kind of reason:
# `cpp-interface-standard` arrived with an estimated cost and no timing of its
# script. Its entry says how to take one.
#
# 27 -> 28 on 2026-10-27, once more in that direction: `install-consumer`
# arrived as the lane for a test no lane ran, with an estimated cost. Its entry
# says how to time it.
#
# 28 -> 29 on 2026-11-04, the same direction again: `w3c-wasm` arrived with a
# cost summed from readings of its parts, not a timing of its script. Its entry
# says which parts.
#
# 29 -> 30 on 2026-11-05, again: `cpp-suite-wasm` arrived as the lane for a
# tree nothing built whole, so its cost is an estimate its entry derives. Its
# first run read the build half only; the first green run reads the whole.
#
# 30 -> 31 on 2026-11-18, again: `windows-msvc` arrived as the first lane on a
# Windows host, which no push host is, so its cost is an estimate its entry
# derives. Its first run reads it.
#
# 31 -> 32, the same direction: `generated-deterministic` arrived declared and
# skipped, since the fleet cache it compares against does not exist yet. Its
# skip costs a shell start; its run is timed on the first machine that names a
# fleet.
#
# 32 -> 33 on 2026-11-20, the same direction: `c11-mcu` arrived written where
# no ARM compiler could run, so its cost is an estimate its entry derives. Its
# first run reads it.
#
# 33 -> 35 on 2026-11-26, the same direction: `clang-format` and
# `generated-diff` arrived as the gate forms of two lanes that ran their
# scripts inline, so that the lanes could run them in the host image
# (docs/adr/0145). Each entry derives its estimate; its first run reads it.
# 35 -> 36 on 2026-11-27, the same direction: `mutation-swift` arrived when the
# Swift rounds left `mutation-rounds` for an image of their own (ADR 0145), and
# declares that gate's figure until a run of its own is timed.
# 36 -> 37 the same day, the same direction: `release` arrived when the release
# pipeline's work moved into a gate in the host image, and declares its
# workflow's median until a run of the gate is timed.
# 37 -> 38 the same day, the same direction: `formal-traces` arrived as the
# first gate of the recorded runs (docs/adr/0115, D4 and D8), with a cost its
# entry estimates. Its first run reads it.
# 38 -> 39 the same day, the same direction: `formal-isolation` arrived when the
# judge of what changes a check left the push hook for a gate unit handed the
# push's ranges (docs/adr/0146, order step 5). Its first run reads it.
# 39 -> 40 on 2026-12-02, the same direction: `formal-seams` arrived as the
# first gate of the bodies of the seams under Kani (docs/adr/0170, D6), with
# the judge's own run on a build machine for its cost and no timing of its
# script. Its first run reads it.
# 40 -> 41 on 2026-12-04, the same direction: `formal-symbolic` arrived when the
# symbolic runs of docs/adr/0156 D17 left `formal-models` for a lane of their
# own, with the sum of Apalache's runs on a build machine for its cost and no
# timing of its script. Its first run reads it.
# 41 -> 42 on 2026-12-07, the same direction: `latest-dependencies` arrived as
# the lane that builds the workspace against the newest compatible releases
# (docs/adr/0053, the amendment of 2026-12-07), in a target directory no other
# gate shares, priced at a cold build of the clippy sweep's targets. Its first
# run reads it.
# 42 -> 43 on 2026-12-09, the same direction: `cpp-thread-safe` arrived as the
# lane for the event queue's thread-safety cases, which no tree compiled, with
# the cost of the nearest gate, `ecma262-lowered-cpp`. Its first run reads it.
# 43 -> 44 on 2026-12-09, the same direction: `cpp-thread-safe-suites` arrived
# as the lane that runs the C++ W3C label and the BasicHTTP integration cases
# in that configuration, priced at w3c-tests.yml's median. Its first run reads
# it.
# 44 -> 45 on 2026-12-09, the same direction: `formal-parse` arrived when the
# modules the formal models read were judged before landing, read by SANY
# alone, with a reading of SANY over docs/formal on a developer's machine for
# its cost and no timing of its script. Its first run reads it.
# 45 -> 46 on 2026-12-09, the same direction: `formal-theorems` arrived when
# the formal judge's tests that need TLAPS were bound to a gate that builds it,
# with a guess for its cost. Its first run reads it. 46 -> 47 the same day:
# `workspace-ignored` arrived when the workspace's other ignored tests were
# bound to a gate, with a guess for its cost.
# 47 -> 48 on 2026-12-16, the same direction: `cbor-pin` arrived when the CBOR
# pin's check left the landing queue's derive for a lane of its own, with the
# slower of the two runs of the action `capture-cbor-pin` the queue timed that
# day for its cost and no timing of its script. Its first run reads it.
# 48 -> 50 on 2026-12-18, the same direction: `tls-targets` and `tls-musl`
# arrived when the TLS crates were first built for the targets a device and a
# server run on, with guesses for their costs; neither has run. Their first
# runs read them.
# 50 -> 51 on 2026-12-21, the same direction: `bazel-trees` arrived when the
# criterion of docs/adr/0237 step (b) became a gate, with a guess for its cost;
# it has not run. Its first run reads it.
# 51 -> 52 on 2026-12-23, the same direction: `forge-goldens` arrived when the
# landing came to judge the goldens of tests/forge/expected, with the run of
# the action `regen-forge-goldens` in the landing queue's derive for its cost
# and no timing of its script. Its first run reads it.
# 52 -> 53 on 2026-12-23, the same direction: `cpp-link-toolchains` arrived as
# the lane that builds and runs the generated C++ link machines on the three
# toolchains of docs/adr/0233 D3, with an estimate from its parts for its cost
# and no timing of its script. Its first run reads it.
# 53 -> 52 on 2026-12-24, the way back: the cost of `formal-parse` was read from
# the landing queue's own runs of it.
# 52 -> 51 on 2026-12-25, the way back again: the cost of `forge-goldens` was read
# from the landing queue's own run of it.
# 51 -> 52 on 2026-12-26, the same direction as before: `codegen-reproduces`
# arrived when a landing came to build the generator in one copy, with two of the
# builds the queue timed for its cost and no timing of its script. Its first run
# reads it.
UNMEASURED_COST_CEILING = 52

# ── Costs that are deliberately NOT the raw stopwatch reading ─────
#
# Some `cost_s` values were normalised by hand: a figure taken on a loaded
# machine scaled to a quiet one, or a sub-second scan raised to cover the
# process the runner has to start around it. They are chosen numbers, and
# a re-measurement is SUPPOSED to disagree with them.
#
# `order_drift` did not know that, and the consequence was measured on
# 2026-09-02: timing the four cheapest gates produced
# `http-endpoint-ssot declared 4s ran 0s` and the advice "update cost_s".
# Following it would have undone a decision whose reasoning was sitting
# three lines above the number, in a comment — *"It read 0 because the
# scan itself is 124ms; what the 0 left out is the process the runner has
# to start around it"*. Six slugs carry that kind of note and the report
# would mislead about every one of them.
#
# So the fact moves here, where the report can read it. The report still
# NAMES the slug — suppressing it would hide a genuine regression behind
# a flag, and rule 6 of this repository's round rules is exactly that —
# it just stops telling the reader to lower the number.
#
# ⚠ The value is the reason, not a restatement of the number. It is
# printed to whoever is looking at the drift, so it has to say why the
# two figures differ.
PACE_NORMALISED: dict[str, str] = {
    "codegen-build": "25s is the Cargo.lock rebuild its own script records "
                     "at 24.6s; the 7.2-8.0s one-crate case and the 0.111s "
                     "no-op are both timed, that worst case is not",
    "w3c-kotlin": "152s, what it cost on 2026-08-24 under a full run",
}

# ── Whether a gate's verdict may be kept ──────────────────────────
#
# A push hands its gates to bx as a set of check units (`[checks.prepush]` in
# bx.toml): one unit per gate the change selects, planned from this table by
# `scripts/gate --plan` (`plan_units` below). bx keeps a unit's PASS in the
# site's action cache under a key made of the unit's argv, the content of its
# inputs and the platform bx.toml declares (bx RFC 0020, section 4), and does
# not run a unit again whose key already has a kept pass.
#
# That is correct only for a gate whose verdict is a function of that key, so
# every entry says which it is, and nothing defaults (`every-gate-says-whether-
# its-verdict-is-kept` in the self-test):
#
#   `"cache": True`   the verdict is a function of the tracked tree, of the
#                     platform bx.toml declares (its tools at their pinned
#                     versions) and of the Rust release the plan names. A fetch
#                     of content the tree pins (a digest, a revision, a version
#                     written in a tracked file) keeps that property.
#   `"cache": False`  it is not, and `no_cache_reason` says what else it reads:
#                     the clock, git history or refs, an artifact another gate
#                     leaves in an ignored directory, a tool whose absence makes
#                     it skip and pass, a host compiler or browser no
#                     declaration names, or thread interleavings it samples.
#
# A gate whose verdict outside a landing can rest on the machine says how in
# `kept_only_from_a_landing`: it skips and exits 0 where a tool or a
# prerequisite is missing, or it takes a tool the machine carries where the
# pinned one is absent. A landing closes every such path: its units run with
# `--landing`, the runner exports SCE_GATE_LANDING, and `sce_gate_requires_tool`
# (and the other skip sites of scripts/gates/lib.sh, and the gate's own check
# for its pinned tool) then end with 3, could not run, which bx reports as not
# measured and the integrator never lands. A skip is not a pass. Such a gate
# may claim `cache: True`, and its pass is kept only from a landing unit: a
# unit without `--landing` could still have skipped (`plan_units`).
#
# `needs` and `packages` name what one gate's unit needs of a machine beyond
# bx.toml's platform, as bx reads them on a plan line (bx RFC 0004, section 6):
# commands, and system packages. A machine without them is not given the unit
# and takes the others; the platform's own lists would refuse it for every job.
# What a gate may name in each is said beside `peak_gb` below (`packages`) and
# in "Gates that run in an image" (`needs`, of which only docker is one today).
#
# The residue, stated rather than hidden: a tool bx.toml requires by name only
# (`needs`, `packages`) is whatever version the machine carries, and a verdict
# that moved with that version would be kept across it. bx runs one kept pass in
# sixteen again and blocks a key whose verdict changed (RFC 0020, section 9),
# which is the instrument that finds such a gate.
#
# `inputs` is the other half of the key. `None` is the whole tracked tree; a list
# of patterns (bx RFC 0003, section 6) narrows the key to those files, and bx
# then runs the unit in a copy of them alone, under strace, and calls a read
# outside them "could not measure" (RFC 0020, section 5.2). The copy is a
# repository of one commit whose tree is the inputs (bx RFC 0026, implemented
# in bx 80cdd0de), so the runner and the gate library find their root in it as
# they do in a checkout. ADR 0120 (D2) decides that every gate's key is to be
# narrowed this way, a gate at a time.
#
# A gate's `inputs` names what its OWN script reads. `unit_inputs` adds what
# every unit reads around it: `RUNNER_INPUTS`, the gate's script, its entry
# and, for a gate in an image, the image's build context.
# Beyond the files the gate opens, the entry has to name:
#   * a directory the gate LISTS (`find`, a glob, cargo's discovery of
#     `tests/`, `examples/` and `src/bin`). bx keys a listing only when the
#     inputs give it (bx RFC 0020 section 4.2, key format 3, bx 340e9f9e): a
#     pattern that ends in `/` gives that directory's names (`third_party/`,
#     `./` for the root), and `dir/**` gives every listing under `dir`. A
#     listing the inputs do not give is "could not measure", and `check learn`
#     proposes the pattern for it;
#   * the paths a gate finds through git (`git ls-files`, `git grep`). The
#     copy's index holds the inputs alone, and the trace does not see git read
#     its objects, so the run in the copy searches a smaller tree and passes
#     where the checkout would fail. Such a gate is narrowed only to patterns
#     that cover every path its pathspec can name, and they are derived from
#     the script that writes the pathspec, not listed beside it
#     (`searched_by` and `INPUTS_ARE_READS`, as `http-endpoint-ssot` is);
#     one whose search names no pathspec reads the whole tree and keeps
#     `None`. `a-narrowed-gate's-inputs-cover-what-its-script-searches` in
#     the self-test asks git for the paths and holds each to the inputs;
#   * what a cargo command of its script reads beside the sources of what it
#     builds: the clippy configuration of a crate it lints, and the files a
#     test of the crate compiles in or opens by the crate's directory, which
#     are the trigger's; and what cargo looks for and lists in every member to
#     load the workspace, which is the key's alone (`cargo_run_by`, or a
#     build that gives it).
#     `a-narrowed-gate's-key-holds-what-its-cargo-commands-read` in the
#     self-test derives them from the script ("What a gate's cargo commands
#     read" in trigger_globs.py) and holds each to the inputs;
#   * a commit. The copy's one commit is not HEAD, so a gate that reads HEAD
#     or the change set keeps `inputs: None` until it is split (ADR 0120 D2).
#     `a-narrowed-gate-reads-no-commit` in the self-test holds that. A gate
#     whose verdict needs no commit reads the tree in HEAD's place and is
#     narrowed whole: `embed-manifest-stamp` compared HEAD's inputs with
#     HEAD's stamp, which the checkout it runs in holds as files.
#
# What whole-tree keys buy, measured against what was asked of them: one tree
# is judged once (a push retried over the same commits, a full run after a
# scoped one, two sessions verifying the same tree). A rebase over commits that
# touch nothing a gate reads still moves the tree, so it is a new key for every
# unit. A narrowed key survives every rebase that leaves its files alone.
#
# `whole_tree` says why a gate whose verdict is kept and reads no commit is
# still keyed on the whole tree (`inputs: None`). Such a unit runs again on
# every tree that differs anywhere from one it passed, and the landing queue
# counts it among the units every item reaches (bx RFC 0083, principle 4), so
# the key is narrowed wherever what the gate reads can be said. Where it
# cannot yet, the entry names the reason, one of `WHOLE_TREE_REASONS`, each
# written once below. `a-whole-tree-key-says-why` in the self-test refuses a
# gate keyed on the whole tree that names none, one that names a reason its
# entry already gives (it reads a commit, or keeps no verdict, and so is keyed
# on the tree whatever it reads), one that names a reason beside inputs it
# declares, and one that declares inputs while a gate its unit runs is keyed
# on the tree, which makes the unit's key the tree whatever its own entry says.
# A gate leaves the list as the narrowed gates above did: by inputs a trace of
# its run (`bx --checks prepush --learn <slug>`) or a derivation shows it
# reads inside.
WHOLE_TREE_REASONS: dict[str, str] = {
    # The run that reads the tree is the image's, started by the container
    # engine and not by the unit, so bx's trace of the unit does not see it. A
    # copy of narrowed inputs that lacked a file the run opens would show the
    # run the same tree less that file, and nothing would say so.
    "in-an-image": "it runs in an image, whose reads bx's trace does not see",
    # It reads every file of the tree, or the ones a file or a search names at
    # run time anywhere in it: a recursive search from the root, `git
    # ls-files` over a corpus, the targets a casefile names, the paths a ledger
    # enrols walked through git. In a copy of narrowed inputs git answers for
    # the inputs alone, which no trace shows.
    "walks-the-tree": "it reads the tree as a whole, or what a walk of it names",
    # What it reads is decided by what it runs, not by its script: a test
    # suite's fixtures and documents, a build tool's project of many modules.
    # No derivation here names it, so the key waits for a trace of the run. What
    # the build scripts of the workspace's members read was one of these until
    # 2026-12-25 and is derived since ("What a build script reads" in
    # trigger_globs.py): `workspace-compiles` is keyed on it, and `clippy`,
    # which compiles the same targets, waits for the trace alone.
    "reads-at-run-time": "what it runs decides what it reads, and nothing derives it",
}


def whole_tree_failures(table) -> list[str]:
    """What `a-whole-tree-key-says-why` refuses of `table` (see
    `WHOLE_TREE_REASONS`): a gate keyed on the whole tree whose verdict is
    kept and reads no commit and that names no reason in `whole_tree`, or
    one that is not; a reason beside an entry that is keyed on the tree for a
    reason it already states, or beside inputs it declares; and inputs
    declared by a gate whose unit runs one keyed on the tree."""
    failures = []
    for slug, spec in sorted(table.items()):
        if "inputs" not in spec:
            continue
        why = spec.get("whole_tree")
        stated = ([f"reads {spec['commits']}"] if spec.get("commits") else []) \
            + ([] if spec.get("cache") is True else ["keeps no verdict"])
        if spec["inputs"] is not None:
            if why is not None:
                failures.append(
                    f"whole-tree: {slug} declares its inputs and still names "
                    f"whole_tree={why!r}; one of the two is wrong")
            whole = sorted(d for d in gate_table.transitive_deps(slug, table)
                           if table[d].get("inputs", None) is None)
            if whole:
                failures.append(
                    f"whole-tree: {slug} declares its inputs and its unit runs "
                    f"{whole}, keyed on the whole tree, so the unit's key is the "
                    f"tree; narrow {whole[0]} first, or say {slug}'s reason")
            continue
        if stated:
            if why is not None:
                failures.append(
                    f"whole-tree: {slug} is keyed on the whole tree because it "
                    f"{' and '.join(stated)}, and names whole_tree={why!r} as "
                    f"well; one of the two is wrong")
            continue
        if why not in WHOLE_TREE_REASONS:
            failures.append(
                f"whole-tree: {slug} keeps its verdict, reads no commit and is "
                f"keyed on the whole tree (`inputs: None`) with "
                f"whole_tree={why!r}: a unit keyed so runs again on every tree, "
                f"so declare its inputs or name the reason, one of "
                f"{sorted(WHOLE_TREE_REASONS)}")
    return failures

# `commits` is what a verdict reads of git beyond the tree: the commits whose
# ids, ancestry or objects it asks about. The key holds the tree's content and
# no commit, so a verdict that reads one is a function of the key only when the
# commit's id is in the unit's argv. The plan carries two names. `"HEAD"`: it
# resolves HEAD once and puts `--at <id>` in the argv of every unit that runs
# such a gate, and the runner refuses (exit 3, "could not run") a checkout that
# is at any other commit. HEAD's id fixes its ancestry and its tree, so one id
# covers what these gates read. `"CHANGES"`: the
# commits the push publishes, for a gate that does its work per changed path
# (it reads `SCE_GATE_CHANGED_FILE`). The plan puts each `--changed-in
# <base>..<tip>` it was handed, both ends as the ids they name (`plan_ranges`),
# in the argv of every unit that runs such a gate, and the runner hands the
# gate the set those ids name: two ids mean the same on every machine the
# history reached, where the hook's path list is a file on this one. A unit cannot find the set itself, since the checkout it runs in is
# a build machine's and its refs say nothing about the push. Measured
# 2026-11-20: the first landing whose plan held `mutation-rounds` ran it as a
# bare unit, the gate took its base from that checkout's upstream (a51553493c)
# and selected 578 of 579 casefiles where the push's own range selects 14; it
# ran 2.4 hours on one core and held the queue behind it. A gate that reads a
# ref the plan cannot carry (an upstream branch, which moves) is `cache: False`
# and says so. `[]` is a verdict that reads no commit: `git ls-files` and
# `git grep` read the tracked tree, which is the key. The generator names
# itself by the digest of the sources it is built from
# (`GENERATOR_SOURCE_DIGEST`), a function of the tree, and carries no commit,
# so building it is not reading a commit. `the_binary_carries_no_commit` reads
# HEAD only to show the binary does not hold its id, which is the same verdict
# at every commit of one tree: no file of a tree can hold the id of a commit
# that contains it.
# `a-verdict-that-reads-head-carries-it` derives the HEAD readers a script
# shows and refuses one that does not declare it, and
# `a-verdict-that-reads-the-change-set-carries-it` does the same for a script
# that reads `SCE_GATE_CHANGED_FILE`.
#
# `peak_gb` is the memory one run of the gate's OWN script takes at its peak,
# in GiB; a unit asks bx for the largest figure among the gates it runs
# (`mem_gb`, bx RFC 0004, section 6). bx starts units on a machine only while
# their figures fit what it has free, and gives a unit no hard limit by it. The
# figures in `PEAK_MEASURED` were read off a run; every other one is the figure
# of its class, and is a scheduling estimate until a run is read: 5 for a gate
# that compiles (cargo, C and C++, Gradle, Go, Swift), 1 for a script that runs
# built tools over the tree.
#
# `packages` is the system packages a gate's own script runs a program of, past
# what the platform of bx.toml asks of every machine; a unit names those of
# every gate it runs (`packages`, bx RFC 0004, section 6), and bx places it only
# on a machine that has them. It is for a program whose release the verdict
# does not move with: one whose release it does move with is a tool of bx.toml
# with pinned bytes (bx RFC 0009, section 4.8), as the ARM compiler is. Absent
# is none, unlike `cache`, which nothing defaults, because the
# two errors differ: a gate that needs a package it does not name is placed on
# a machine without it and ends "could not run" (exit 3), which names the
# machine and claims nothing about the tree, where an unsaid `cache` would keep
# a pass it never earned.
# `every-unit-names-the-packages-its-gates-need` in the self-test holds the
# shape, and holds each name to the gate's script or one it runs, so a
# declaration cannot outlive the program it was for.
PEAK_MEASURED: dict[str, str] = {
    "codegen-build": "9.2 and 9.7 GiB committed at the peak of two cold "
                     "builds of sce-codegen (bx peaks.tsv, 2026-12-11 and "
                     "2026-12-21), where 4.98 GB was read on 2026-11-04 "
                     "(PEAK_GENERATOR_BUILD in gate_table.py)",
    "regen-reproduces": "5 to 6.3 GB over a full regeneration of the "
                        "committed trees (bx, 2026-11-04)",
    "w3c-wasm": "5.3 GB at the peak of a cold emscripten configure and build "
                "of both programs with three build slots (bx --local, "
                "2026-11-04), before the gate script existed",
    "formal-parse": "12.3 to 14.1 GiB committed at the peak of five runs of "
                    "its unit on one build machine (bx peaks.tsv, 2026-12-10 to "
                    "2026-12-13; the rows are beside its peak_gb)",
    "nostd-mcu": "13.81 GiB at the peak of its run in the landing of "
                 "2026-12-17 (bx), run again after the run held to its "
                 "declared 5 was ended for memory at 7071 MB",
    "workspace-tests": "10.5 to 12.8 GiB committed at the peak of four passing "
                       "runs (bx peaks.tsv, 2026-11-10), and killed at its own "
                       "16 GiB limit on a build machine (2026-11-13); declared 5, it was "
                       "killed at 5.2 and 7.8 GB in a landing (2026-11-20)",
    "workspace-compiles": "14.3 GiB needed at the peak of one run of its unit "
                          "on eight cores (bx, 2026-12-25), 15.5 GiB charged "
                          "with what the kernel can take back",
}

# `parallelism` and `inputs` take their marks from `gate_table.py`, where
# their reasons are written: `PARALLELISM_COMPILE`, `PARALLELISM_SCRIPT`,
# `INPUTS_ARE_TRIGGERS` and `INPUTS_ARE_READS` are the names an entry may
# use for a value.

# Every unit names this, so a machine runs one gate of a set at a time. The
# gates were written for a runner that ran them one after another in one
# checkout, and several share what that checkout holds: the CMake tree under
# `build/`, the endpoint port the C++ suites bind themselves, Gradle's project
# directories, and the headers `genmc-queue` rewrites in place while it runs. A
# batch's units run in one checkout, so two at once could read each other's
# half-written state, and a kept pass could be one of those readings. Spreading
# a set over machines is what runs gates side by side.
UNIT_EXCLUSIVE = "checkout"

# The status every unit names as its machine's, not a verdict
# (`unmeasured_status`, bx RFC 0004 5.2a): 3, "could not run". It is the
# runner's for every gate it runs, and so every unit's argv, since each unit is
# `scripts/gate`: the runner ends 3 when the Rust release the plan named is
# not installed (`gate_select_rust`), when HEAD is not the commit the plan
# named or a range's commit is missing, when docker or the image a gate runs in
# cannot be had, and in a landing for a skip; and every gate script ends 3 for a
# tool of its own it cannot find, or one that ended before it answered
# (`sce_gate_cannot_run` and `sce_gate_judge_ran` in scripts/gates/lib.sh). A
# unit that did not say so had its 3 read as a failure: in the judgment of
# landing item 828, `embed-manifest-failfast` ended 3 on two build machines
# that could not build its image, and each was counted against the tree. So the plan does not ask which units can end 3:
# any of them can.
UNIT_COULD_NOT_RUN = 3

# The shape of a Rust release a plan may name (`rustc --version`'s second word).
RUST_RELEASE = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+$")

# The keys of an entry that a plan line carries to bx as they are: what its
# unit needs of a machine. Absent is none.
UNIT_REQUIRES_KEYS = ("needs", "packages")

# The shape of a full commit id a plan carries (SHA-1, or SHA-256).
COMMIT_ID = re.compile(r"^(?:[0-9a-f]{40}|[0-9a-f]{64})$")

# The commit names a gate's `commits` may hold: the ones the plan carries.
CARRIED_COMMITS = ("HEAD", "CHANGES")

# The shape of a Debian package name (Debian Policy, section 5.6.1), which a
# gate's `packages` may hold.
PACKAGE_NAME = re.compile(r"^[a-z0-9][a-z0-9+.-]+$")

# The name of the one unit a plan carries when the change selects no gate: bx
# refuses a plan that lists nothing ("a plan that lists nothing has measured
# nothing"), and a selection that is empty is an answer, so it is said as a
# unit whose result is already known.
NOTHING_TO_VERIFY = "no-gate-applies"

# ── The set a session runs before it lands: `--pre-land` ──────────────
#
# Before a session submits a change to the landing queue it checks the change
# once, through bx, as one check set: `bx --checks prepush -- bash scripts/gate
# --plan --pre-land <base>..<tip>`. Until 2026-12-23 it ran four or five bx
# jobs of its own instead (a cargo check, a clippy of the workspace, a named
# test or two, a regeneration), each a command bx keys on nothing the queue
# reads, so the queue judged the change again from the start and none of those
# runs saved it a unit.
#
# The set is what the change reaches (`matched`), the `ci_only` gates among it
# included, since a session owes those before it lands (`clippy` above all,
# which is `ci_only`, so no landing runs it), less what
# the fleet cannot run: a gate whose platform it lacks, and one whose cost the
# change sets (`drop_hosted_only`), which the plan names as a landing names
# what it leaves to hosted CI. Every unit is planned as a landing's
# (`--landing`), with the same argv a landing's judgment gives it, so the key
# of a unit both run is one key, and the queue keeps the pass the session's
# run made (bx RFC 0083). Hosted CI audits after landing as before. The compile
# of the workspace is no reason to run the set: since 2026-12-25 the landing
# judges it on the candidate it lands (`workspace-compiles`), so a session owes
# none before it submits, of the set or beside it.
# `a-pre-land-plan-is-the-landing's-and-what-it-owes` in the self-test holds
# it.


# ── A landing's dry plan: the plan parameters ────────────────────────
#
# Before it judges anything, the landing queue asks which items a landing can
# make another verdict of (bx RFC 0083, 4.2): it plans the set (`bx --checks
# prepush --keys`, nothing run) on the target's value and on that value with
# each item put on it, and compares the units by name and key. A unit whose
# key moves is one the item reaches, and two items that reach one unit wait
# for each other. bx runs the set's own plan command for it (`[checks.prepush]
# plan` in bx.toml, `--plan --all`), since the hook's arguments belong to a
# push that has not happened, and hands it the range it is about as the two
# plan parameters `BX_LAND_BASE` and `BX_LAND_TIP` (bx RFC 0066, 4.4), the
# one value that crosses into a confined plan.
#
# A planner that reads neither answers for a run by hand, and that is the
# wrong question. `--all` is every gate, the `ci_only` ones among them, and
# no landing runs one of those (`drop_ci_only`): `bx-fleet land status
# --explain` named about 99 units "declares no inputs" or "keeps no
# verdict" (2026-12-09), the shards of `authoring-core`, `clippy`,
# `cpp-interface-standard` and the rest of the `ci_only` gates, none of
# which a landing's judgment runs. And no unit of it said `--landing`, which
# every unit of a landing's judgment says, so a unit the judgment ran never
# had the key its dry plan gave it, and every unit two items' judgments
# shared read as one both reached.
#
# So the planner reads the parameters (`land_plan_params`) when they are
# given to the set's own command, `--plan --all` without `--landing` or a
# range, and plans what a landing can run: every gate a push can select
# (`drop_ci_only`), each unit as a landing's (`--landing`), and a unit whose
# gate reads the change set handed `BX_LAND_BASE..BX_LAND_TIP` as the hook
# hands it the push's range. Any other plan command names its selection
# itself and is planned as it says: the hook's (`--changed-in`), and a full
# run's (`--all --landing`, `PREPUSH_FULL=1`), which bx confirms a failure
# with by the same command.
# `a-landing's-dry-plan-plans-what-a-landing-runs` in the self-test holds it.
LAND_PLAN_PARAMS = ("BX_LAND_BASE", "BX_LAND_TIP")


def land_plan_params(environ) -> tuple[str, str] | None:
    """The range a landing's dry plan is about, read from bx's plan
    parameters (`LAND_PLAN_PARAMS`) in `environ`: `(base, tip)`, or
    `None` when neither is given.

    bx gives both or neither, each a full object id (bx RFC 0066, 4.4), so a
    pair that is half given or names anything else did not come from bx, and
    `ValueError` says which; the plan then plans nothing.
    """
    given = [environ.get(name) or "" for name in LAND_PLAN_PARAMS]
    if not any(given):
        return None
    for name, value in zip(LAND_PLAN_PARAMS, given):
        if not COMMIT_ID.match(value):
            raise ValueError(f"{name}={value!r} is not a full commit id; bx "
                             f"gives {' and '.join(LAND_PLAN_PARAMS)} together, "
                             f"each a whole object id")
    return given[0], given[1]


@contextlib.contextmanager
def environment(names, values: dict[str, str]):
    """This process's environment with `values` set and every other name of
    `names` unset while the block runs, and as it was after."""
    saved = {name: os.environ.get(name) for name in {*names, *values}}
    try:
        for name in names:
            os.environ.pop(name, None)
        os.environ.update(values)
        yield
    finally:
        for name, value in saved.items():
            if value is None:
                os.environ.pop(name, None)
            else:
                os.environ[name] = value


def fixture_git_environment():
    """`environment` for a repository a case makes of its own: none of the
    caller's git variables (a hook's name its repository) and no
    configuration but an identity."""
    return environment(
        [name for name in os.environ if name.startswith("GIT_")],
        {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1",
         "GIT_AUTHOR_NAME": "fixture", "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
         "GIT_COMMITTER_NAME": "fixture",
         "GIT_COMMITTER_EMAIL": "fixture@example.invalid"})


def fixture_git(repository: Path, *words: str) -> str:
    """What git answers in a repository a case made."""
    return subprocess.run(["git", *words], cwd=repository, check=True,
                          capture_output=True, text=True).stdout.strip()


def plan_params(values: dict[str, str]):
    """`environment` with bx's plan parameters set to `values` alone, none
    when it is empty."""
    return environment(LAND_PLAN_PARAMS, values)


# ── What `ci_only` means: audited after landing, never judged before ──
#
# `ci_only` says that no push runs the gate, an update to main included: it
# does not fit `PUSH_BUDGET_S`, its cost has no bound in the tree, or it needs
# a platform the fleet lacks, and hosted CI runs it after the change lands.
# Every push selects one set, what its change reaches less the `ci_only` gates
# (`select`), so the hook, the runner and the plan cannot select differently.
# A push that updates main, which only the landing queue's integrator can make
# (bx RFC 0024), differs from a push of another ref in how its units run, not
# in which gates it selects: each unit carries `--landing`, so a gate that
# would skip for want of a tool ends 3, could not run, instead of passing
# (`kept_only_from_a_landing`, "Whether a gate's verdict may be kept").
#
# The owner's decision of 2026-11-25, which replaced ADR 0120's D1: "before
# landing, only fast, deterministic tests that finish in a few minutes; no
# automatic revert; a red found after landing is repaid by a follow-up
# commit". From 2026-11-08 an update to main had run every `ci_only` gate it
# reached as well (item 395), after cdba8e0eb0 landed on 7 gates while 34
# `ci_only` gates it reached ran only after it and main went red. A judgment
# of every reached gate then took about 1.5 h on the fleet, and the queue
# held every item behind it for that long. The trade is now the one a push of
# any ref always made: a red of a `ci_only` gate arrives after landing, on
# hosted CI's run of main, which the next round reads first and repays with a
# commit of its own. `--ci-owed` names, for the change at hand, the gates
# that audit is to judge, and the workflow that owns each.
#
# ── Where a gate can run: `platform` ─────────────────────────────────
#
# A gate runs on the platform bx.toml declares (`[platform.<name>]`) unless it
# names another in `platform`, with `platform_reason` saying what that runner
# has that the fleet does not. Such a gate is `ci_only`, so no push selects it,
# and hosted CI audits it after landing like every other `ci_only` gate. The
# attribute decides one selection still: a full run on the fleet (`--all
# --landing`, which `PREPUSH_FULL=1` asks for on an update to main) leaves out
# a gate whose `platform` bx.toml does not declare, and names it
# (`drop_hosted_only`). A unit bx cannot place on any machine ends "not
# measured" (exit 2), and the integrator sends an item judged that way back
# unlanded, so a full run that kept such a gate could never land. One
# attribute, read against bx.toml: when the fleet gains that platform, the
# gate joins a full fleet run without an edit here. A toolchain the fleet
# merely lacks is not a platform: it is a tool of bx.toml's platform, with an
# install, so bx provisions it and places the unit where it is (Swift, GenMC,
# the Python environment, emsdk, the mesh SDKs, Chrome for Testing,
# wasm-bindgen), and a compiler a gate's verdict belongs to is an image the
# gate runs in (`container`). One gate names a platform the fleet lacks:
# `windows-msvc`, whose verdict is MSVC's on a hosted Windows runner, and
# which every build machine, being the Linux platform bx.toml declares,
# cannot give. `a-gate-off-the-fleet-is-ci-only-and-says-why` in the
# self-test holds that such a gate is `ci_only`, names a workflow, and gives
# its reason.
BX_PLATFORM_HEADER = re.compile(r"^\[platform\.([A-Za-z0-9_-]+)\]\s*$")

# ── A gate whose cost the change sets: `audited_after_landing` ─────────
#
# Every `ci_only` gate is audited after landing ("What `ci_only` means"). This
# attribute marks the ones whose cost is the change's rather than the tree's,
# which even a deliberate full run on the fleet (`--all --landing`) cannot
# bound. The cost of a gate that does one build per mutation case its change
# reaches grows with the change, and nothing bounds it. Measured 2026-11-21 on
# item 346: its change set reaches 15 casefiles and 152 cases, and in its
# second attempt the one unit that ran them held one machine 10367s of the
# judgment's four hours (named by elimination: the account times the units it
# does not name). The unit keeps no verdict, so every attempt begins it again.
# Over the sixteen commits of main before 2026-11-22 the change set reaches 188
# casefiles and 1207 cases. No shard count makes that a run of the fleet's: at
# a minute a case it is a machine-day, and a ctest case is tens of minutes. The
# textbook place for it is an audit of what landed, where hosted CI already
# shards it and defers what is past its own ceiling (`SCE_PUSH_ROUND_JOBS`).
#
# So a full run on the fleet leaves out a gate that declares
# `audited_after_landing`, with the reason as its value, and names it beside
# the gates off the fleet (`drop_hosted_only`, `why_audited`). It is for a
# gate whose cost has no bound in the tree, never for one that is merely slow:
# a slow gate is `ci_only` and stays in a full run.
# `a-gate-audited-after-landing-is-ci-only-and-says-why` in the self-test holds
# that such a gate is `ci_only`, names the workflow that audits it, and gives
# its reason.

# ── Gates that run in an image: `container` ───────────────────────────
#
# A gate names, in `container`, the tracked Containerfile of the image it runs
# in (docs/adr/0145). The runner then never runs it on the machine it is on: it
# makes the image present and runs `scripts/gate <slug>` inside it, with the
# checkout mounted at its own path, so the gate and everything it depends on
# (`deps`, the generator build among them) run there and nowhere else. Hosted
# CI, a build machine and a workstation therefore judge it with the same
# system packages and toolchains, and the file is the one place they are named;
# no workflow installs a package at job time
# (sce-build/tests/no_workflow_installs_a_package_at_job_time.rs). The images
# are shared by environment, not made per gate (D4): a Containerfile's
# directory is its family, `tools/ci-images/host` for the Linux lanes'
# toolchains, `tools/ci-images/swift` for the Swift toolchain, and
# `tools/interface-standard` for the newest GCC that `cpp-interface-standard`
# measures with. `container_placement` says which gates of a run go into an
# image and which run where the runner is; the dependencies only a gate in an
# image needs go in with it.
#
# An image is named by its inputs, published once by one builder, and checked
# before anything runs in it (docs/adr/0215). Its address is the digest of its
# build context, the Containerfile's directory, in its family's repository:
# `ghcr.io/newmassrael/sce-gate-<family>:in-<digest>` (`address` in
# tools/git-hooks/gate_image.py). .github/workflows/gate-images.yml, run on
# main by a push that moves a context, is the one path that writes to an
# address: it builds the image, signs it without a key and attests its
# provenance. The runner asks `gate_image.py verified` for the image at the
# address, by the digest of the bytes the registry sent, whose signature and
# provenance are the builder's and name these inputs, and pulls and runs that
# digest. An image that does not verify is 1; a check or a pull that cannot
# be made is 3. An address the registry answers with 404 has no image
# published yet, and the runner builds it where it judges, from the tree's own
# context, with the recipe the builder publishes with (`BUILD_RECIPE`), loads
# it into the machine's docker and runs the gate in it, unsigned and said to
# be; it pushes nothing (`the-runner-builds-only-by-the-recipe-and-pushes-nothing`).
# A lane's job that runs such a gate uses `.github/actions/gate-image`, which
# installs the cosign the check runs and logs in, and declares
# `packages: read` (`a-lane-of-a-gate-in-an-image-pulls-it`); a build
# machine is given that cosign by bx (`a-gate-image-is-checked-with-the-pinned-cosign`).
#
# Until 2026-12-09 the runner built an image the registry did not hold, inside
# the unit that judged the gate, with a build of its own, and pushed it from a
# run on main. The registry held no host image of its context, so a unit of a
# gate in it built the image from the package archive first: in the judgment
# of landing item 828, `embed-manifest-failfast` (a gate of four seconds)
# spent some 4,000 seconds on one build machine fetching the image's packages
# before the build failed, and the build failed on a second one as well. From
# then until the second amendment of 2026-12-18 it built none, and a unit whose
# image was not yet published ended 3 until a person ran the builder. A build
# where the gate is judged now takes the builder's recipe, reads the fleet's
# caches of the packages and the artifacts (docs/adr/0215 D6), and starts only
# on a 404. Its memory is the unit's to ask for: a unit of a gate in an image
# asks for at least `IMAGE_BUILD_PEAK_GB`.
#
# A rebuild of one context yields the same packages (D3): the base image named
# by digest and the package archive read from a dated snapshot alone
# (`a-gate-image-is-pinned`), and every other input named by the SHA-256 of
# its bytes, fetched by that digest in instructions that do nothing else, and
# read by the others with no network
# (`a-gate-image-fetches-only-what-it-names-by-digest`, docs/adr/0215 D6),
# and every time in it is the epoch its Containerfile declares, the date of
# its snapshot, never a commit's
# (`a-gate-image-takes-its-time-from-its-context`), and nothing a program of
# the build keeps for itself, or a package's script writes of the machine, is
# in a layer as the build left it (`a-gate-image-keeps-no-state-of-its-build`). A
# release a script or bx.toml pins already is written in the Containerfile
# again, since nothing outside the context reaches the build, and
# `an-image-installs-the-releases-the-tree-pins` holds every such copy to its
# source. `IMAGES_NOT_YET_PINNED` names an image that does not yet name its
# base and archive so, with the reason, and is refused once the image does.
#
# The image starts from an environment of its own, so what a lane sets for the
# gate crosses by name: the variables its entry names in `container_env`
# (below), and its part as `--shard`. A variable a lane sets in the job that
# runs the gate that is neither would be read nowhere
# (`a-lane-sets-only-what-its-image-is-handed`), and a name no lane sets hands
# nothing in (`a-gate-in-an-image-is-handed-what-its-lane-sets`).
#
# A build machine runs containers only under its run account's rootless Docker
# (the registry's `containers = "rootless"`), so such a gate names
# `needs = ["docker"]` and bx gives its unit only to a
# machine that has one. `a-gate-in-an-image-says-so-everywhere` in the
# self-test holds the three together: the file exists, an edit of it selects
# the gate, and the unit asks for docker.
#
# The image carries no Rust. No gate installs a toolchain (the runner's "The
# Rust release the gates run on"), and an image that installed one would build
# the gate's generator with a compiler the unit's key does not name. The runner
# mounts the toolchain it selected, read-only, where the runner inside looks
# for a declared release, and names that release with `--rust`.
# `a-gate-image-builds-on-the-selected-rust` holds both halves: no line of a
# Containerfile's last stage, the image the gate runs in, installs Rust
# (`IMAGE_INSTALLS_RUST`; an earlier stage may build a dependency with one and
# hand the image what it installed, as the host image's zenoh-c stage does),
# and `gate_in_container` mounts the selected toolchain and passes its release
# in. The compile cache's sccache, the other Rust toolchains the machine
# declares (the pinned nightly among them) and the rev-pinned Mnemosyne build
# are handed in the same way, since their pins are the tree's and the runner
# provisions them.
#
# An image starts from an environment of its own, so a variable a lane sets
# for its gate does not reach the run inside unless the runner hands it in. A
# gate whose script, or a tool it runs, reads such a variable names it in
# `container_env`, and `gate_in_container` hands exactly those in
# (`gate_table.py container-env <slug>`). The part a sharded lane runs is not
# one of them: it goes in as `--shard`, which the runner inside checks.
# `a-gate-in-an-image-is-handed-what-its-lane-sets` holds every name to a
# gate in an image, to a variable's spelling, and to a lane that sets it.
#
# Every gate that runs on Linux names an image (ADR 0145, D1), one of a few
# shared by environment (D4): `tools/ci-images/host/Containerfile` for the C,
# C++, Rust, JVM, Go and Python lanes, `tools/ci-images/swift/Containerfile`
# for Swift, and `tools/interface-standard/Containerfile` for the newest GCC.
# The image is the builder's image of the directory that holds its
# Containerfile, addressed by the digest of those files, so that directory is
# one of the gate's triggers and is in the key of every unit that runs the gate
# (`image_context` in trigger_globs.py), and so is what the runner checks the
# image with (`GATE_IMAGE_INPUTS`): a version moved in the image is a change
# the gate judges (D3). A gate in an image names no `packages`: what
# its script runs is the image's, and the machine its unit goes to needs
# docker alone. A pin the gate reads from an install script has a second copy
# in the image that installs the tool, and the two are held to one
# (`a-gate-image-holds-the-pins-its-gate-reads`).
CONTAINER_NEED = "docker"
CONTAINER_ENV_NAME = re.compile(r"^[A-Z][A-Z0-9_]*$")
IMAGE_INSTALLS_RUST = re.compile(
    r"\brustup\b|sh\.rustup\.rs|static\.rust-lang\.org|\bcargo\s+install\b"
    r"|\brustc\b|\bcargo\b")
CONTAINER_RUNNER_MARKS = ('--rust "$release"', '.local/rust/$release:ro')
# What it holds to give cargo in the image the jobs the unit was given: cargo
# reads neither `BX_GRANT_CORES` nor a jobserver outside the container.
CONTAINER_JOBS_MARK = 'CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-$(sce_build_jobs_value)}'
# The build settings the runner hands every image (`BUILD_ENV` in scripts/gate,
# where their cost is measured), and what `gate_in_container` holds to hand them.
CONTAINER_BUILD_ENV = ("CARGO_INCREMENTAL", "CARGO_PROFILE_DEV_DEBUG",
                       "CARGO_PROFILE_TEST_DEBUG", "CARGO_PROFILE_DEV_STRIP",
                       "CARGO_PROFILE_TEST_STRIP")
CONTAINER_BUILD_ENV_MARK = '"${BUILD_ENV[@]}"'
# What `gate_in_container` holds to start a gate's image with the arguments its
# entry asks for (`gate_table.py container-options`): the question, and the
# arguments on the `docker run` line.
CONTAINER_OPTIONS_MARKS = ('container-options "$slug"',
                           '${options[@]+"${options[@]}"}')

# The default seccomp profile a gate's image starts from when its entry asks
# for a profile of its own (`SECCOMP_PROFILES` and `container_options` in
# gate_table.py): the default.json of github.com/moby/profiles/seccomp v0.3.0,
# the release Docker Engine docker-v29.10.1 vendors (vendor/modules.txt of
# moby/moby at that tag), kept verbatim at this path and pinned by its
# SHA-256. Copyright The Moby Authors, Apache License 2.0. Fetched from
# https://raw.githubusercontent.com/moby/moby/docker-v29.10.1/vendor/github.com/moby/profiles/seccomp/default.json
# A later release is taken by replacing the file, its name and this digest,
# and each profile gate_table.py names is written again from it: that default
# with the rules `SECCOMP_ADDITIONS` names for its entry key, after its last,
# and nothing else (`seccomp_profile_failures`).
SECCOMP_BASE = "tools/ci-images/seccomp/moby-profiles-seccomp-v0.3.0.json"
SECCOMP_BASE_SHA256 = (
    "6416b47770785a41ac59073cdc77d9fe98517df2799dc83ef207e622de3053f6")
# The rules `container_user_namespaces` adds. `unshare` is allowed when its
# flags name no namespace but a user and a network one: the mask is
# CLONE_NEWNS | CLONE_NEWCGROUP | CLONE_NEWUTS | CLONE_NEWIPC | CLONE_NEWPID |
# CLONE_NEWTIME, and the masked flags must be 0 (Docker reads `value` as the
# mask of SCMP_CMP_MASKED_EQ, as the default's own `clone` rule does).
# `setns` is allowed into a network namespace only (nstype CLONE_NEWNET).
# Nothing is added for `clone` or `clone3`: the cases run `unshare` and
# `nsenter` without --fork, so neither clones into a namespace, and the
# default's ENOSYS for `clone3` is what makes the C library fall back to
# `clone`.
USER_NAMESPACE_SECCOMP_ADDITIONS = (
    {"names": ["unshare"], "action": "SCMP_ACT_ALLOW",
     "args": [{"index": 0,
               "value": 0x00020000 | 0x02000000 | 0x04000000 | 0x08000000
               | 0x20000000 | 0x00000080,
               "op": "SCMP_CMP_MASKED_EQ"}],
     "comment": "Added for gates whose cases make their own user and network namespaces: unshare(2) whose flags name no namespace but a user and a network one (CLONE_NEWNS, CLONE_NEWCGROUP, CLONE_NEWUTS, CLONE_NEWIPC, CLONE_NEWPID and CLONE_NEWTIME masked to 0)"},
    {"names": ["setns"], "action": "SCMP_ACT_ALLOW",
     "args": [{"index": 1, "value": 0x40000000, "op": "SCMP_CMP_EQ"}],
     "comment": "Added for gates whose cases make their own user and network namespaces: setns(2) into a network namespace only (nstype CLONE_NEWNET)"},
)
# The rule `container_fixed_address_layout` adds: `personality` with the one
# persona `setarch "$(uname -m)" -R` sets, PER_LINUX (0) with
# ADDR_NO_RANDOMIZE (0x0040000). The default allows `personality` for PER_LINUX,
# PER_LINUX32, UNAME26, the last two together and the query (0xffffffff), and
# no persona with ADDR_NO_RANDOMIZE, so `setarch -R` is refused with EPERM in
# every image started under it, and a ThreadSanitizer program there starts with
# whatever layout the kernel draws (`sce_gate_tsan_start` in
# scripts/gates/lib.sh). With the bit set the kernel randomises no mapping of
# the program, so how many bits it would have randomised (vm.mmap_rnd_bits) no
# longer matters. The runtime itself asks only the query when the bit is
# already set. PER_LINUX32 with the bit (0x0040008) is what `setarch i386 -R`
# asks, which no gate runs, so it is not allowed.
ADDRESS_LAYOUT_SECCOMP_ADDITIONS = (
    {"names": ["personality"], "action": "SCMP_ACT_ALLOW",
     "args": [{"index": 0, "value": 0x0040000, "op": "SCMP_CMP_EQ"}],
     "comment": "Added for gates whose ThreadSanitizer programs start with address randomisation off: personality(2) with PER_LINUX | ADDR_NO_RANDOMIZE (0x0040000), the persona setarch -R sets on the machine's own architecture"},
)
# The rules each entry key of `gate_table.SECCOMP_PROFILES` adds to the default.
SECCOMP_ADDITIONS = {
    "container_user_namespaces": USER_NAMESPACE_SECCOMP_ADDITIONS,
    "container_fixed_address_layout": ADDRESS_LAYOUT_SECCOMP_ADDITIONS,
}


def seccomp_profile_failures(key: str, base: bytes, profile: bytes) -> list[str]:
    """What `a-gate-image-starts-with-the-seccomp-profile-its-entry-asks`
    refuses of the default profile kept in the tree (`base`, its bytes) and
    of the profile an image whose entry sets `key` starts with (`profile`):
    a default that is not the pinned release's, and a profile that is
    anything but that default with `SECCOMP_ADDITIONS[key]` after its last
    rule."""
    import hashlib

    failures: list[str] = []
    if hashlib.sha256(base).hexdigest() != SECCOMP_BASE_SHA256:
        failures.append(
            f"{key}: {SECCOMP_BASE} is not the pinned release's default profile "
            f"(SHA-256 {hashlib.sha256(base).hexdigest()}, pinned "
            f"{SECCOMP_BASE_SHA256})")
    try:
        default = json.loads(base)
        made = json.loads(profile)
    except ValueError as exc:
        return failures + [f"{key}: a profile is not JSON: {exc}"]
    expected = dict(default)
    expected["syscalls"] = (list(default.get("syscalls", []))
                            + [dict(rule) for rule in SECCOMP_ADDITIONS[key]])
    if made != expected:
        rules = made.get("syscalls", []) if isinstance(made, dict) else []
        more = [rule for rule in rules if rule not in expected["syscalls"]]
        fewer = [rule for rule in expected["syscalls"] if rule not in rules]
        failures.append(
            f"{key}: {gate_table.SECCOMP_PROFILES[key]} is not {SECCOMP_BASE} "
            f"with SECCOMP_ADDITIONS[{key!r}] after its last rule: it adds "
            f"{more!r}, lacks {fewer!r}, or differs in its order or outside "
            f"its rules")
    return failures


def container_seccomp_failures(table, runner_body):
    """What `a-gate-image-starts-with-the-seccomp-profile-its-entry-asks`
    refuses of `table`'s entries and, unless `runner_body` is None, of the
    body of `gate_in_container`: a key of `gate_table.SECCOMP_PROFILES`
    that is not True, set on a gate that runs in no image or for which
    gate_table.py names no option, and two of them on one entry, since an
    image starts with one profile."""
    failures: list[str] = []
    for slug, spec in sorted(table.items()):
        asked = [key for key in gate_table.SECCOMP_PROFILES if key in spec]
        for key in asked:
            if spec[key] is not True:
                failures.append(
                    f"{key}: {slug} declares {spec[key]!r}; it is True, or "
                    f"absent when the gate needs no more than the default")
            elif not spec.get("container"):
                failures.append(
                    f"{key}: {slug} asks its image for a seccomp profile and "
                    f"runs in no image")
            elif f"seccomp={gate_table.HERE.parent.parent / gate_table.SECCOMP_PROFILES[key]}" \
                    not in gate_table.container_options(spec):
                failures.append(
                    f"{key}: gate_table.py names no option of `docker run` "
                    f"for {slug} that starts its image with "
                    f"{gate_table.SECCOMP_PROFILES[key]}")
        if len(asked) > 1:
            failures.append(
                f"seccomp: {slug} asks for {asked}, and an image starts with "
                f"one profile; a profile that holds the rules of both is "
                f"written as one key of its own")
    if runner_body is not None:
        for mark in CONTAINER_OPTIONS_MARKS:
            if mark not in runner_body:
                failures.append(
                    f"seccomp: `gate_in_container` in scripts/gate no longer "
                    f"holds {mark!r}: an image whose gate asks for more than "
                    f"every gate's would start without it")
    return failures

# The action a lane's job runs before `scripts/gate` runs a gate in an image,
# and the permission a pull needs of the job's token: none for a public
# package, `read` for one that is not. No lane pushes an image: the builder
# (.github/workflows/gate-images.yml) is the one workflow that writes
# packages (`only-the-builder-writes-packages`), so none asks to.
GATE_IMAGE_ACTION = "./.github/actions/gate-image"
GATE_IMAGE_PERMISSION = "packages: read"

# The one recipe of every build of a gate image: the builder's, the weekly
# rebuild's and the runner's, where it judges (scripts/build_gate_image.sh).
BUILD_RECIPE = "scripts/build_gate_image.sh"

# What a unit of a gate in an image reads beside the image's build context to
# check the image, or to build it where none is published (`gate_image` and
# `gate_image_build` in scripts/gate): the reader of its address and of its
# signature and provenance, the line that pins the cosign it checks with, and
# the recipe.
GATE_IMAGE_INPUTS = ("tools/git-hooks/gate_image.py", "scripts/install_cosign.sh",
                     BUILD_RECIPE)

# The memory, in GiB, a unit of a gate in an image asks for at least: what a
# build of the image where the gate is judged takes at its peak when the
# registry holds none (`gate_image_build` in scripts/gate). The figure of a
# gate that compiles (`peak_gb` below), since the host image compiles its
# transports with `BUILD_JOBS` jobs; an estimate until a build is read.
IMAGE_BUILD_PEAK_GB = 5

# What `the-runner-builds-only-by-the-recipe-and-pushes-nothing` refuses
# outside the recipe in the runner, the lanes' image action, the builder and
# the weekly rebuild: a command that builds or pushes an image.
BUILDS_AN_IMAGE = re.compile(
    r"\bdocker\s+(?:image\s+|buildx\s+)?(?:build|push)\b|\bpodman\s+(?:build|push)\b")

# What `a-gate-image-is-pinned` reads: a `FROM` that names its base by digest,
# and the package sources an image that installs packages writes, each a list
# of mirrors (`URIs: mirror+file:/etc/apt/mirrors/<list>`,
# apt-transport-mirror(1)) that the instruction installs from the file of the
# same name in its build context. In each list every index comes from one
# dated snapshot of an archive alone (`type:index`), which serves the packages
# too, asked last; every other mirror serves packages alone (`type:deb`), which
# apt holds to the SHA-256 the snapshot's signed index gives. The image removes
# the sources its base came with before its first fetch, so those are the only
# ones apt reads.
IMAGE_BASE_BY_DIGEST = re.compile(r"^FROM\s+\S+@sha256:[0-9a-f]{64}(\s+AS\s+\S+)?\s*$", re.I)
IMAGE_INSTALLS_PACKAGES = re.compile(r"\b(?:apt-get|sce_apt)\b.*\binstall\b|\bapt\s+install\b")
IMAGE_MIRROR_SOURCE = re.compile(r"^mirror\+file:/etc/apt/mirrors/(mirrors-[a-z0-9-]+\.list)$")
IMAGE_MIRROR_INSTALL = "install -D -m 0644 /run/sce-apt/{name} /etc/apt/mirrors/{name}"
IMAGE_SNAPSHOT_ARCHIVE = re.compile(
    r"^https://(?:snapshot\.ubuntu\.com/ubuntu"
    r"|snapshot\.debian\.org/archive/(?:debian|debian-security))/\d{8}T\d{6}Z/$")
IMAGE_MIRROR_URI = re.compile(r"^https?://[A-Za-z0-9.-]+(?::\d+)?/\S*/$")
IMAGE_MIRROR_TYPES = frozenset({"index", "deb"})
IMAGE_SOURCE_URI = re.compile(
    r"\bURIs:\s*([^\s'\"]+)"
    r"|(?<![\w-])deb(?:-src)?\s+(?:\[[^\]]*\]\s+)?([A-Za-z][A-Za-z0-9+.-]*:/?/?[^\s'\"]+)")
IMAGE_BASE_SOURCES_REMOVED = ("rm -f /etc/apt/sources.list /etc/apt/sources.list.d/*.sources "
                              "/etc/apt/sources.list.d/*.list")

# An image that does not yet name its base by digest and its archive by date,
# with why; refused once it does, so the list is no longer than what is true.
IMAGES_NOT_YET_PINNED: dict[str, str] = {}


def image_last_stage(code: str) -> list[str]:
    """The lines of a Containerfile's last stage (from its last `FROM`), the
    image a gate runs in; every line when it names no `FROM`."""
    lines = code.splitlines()
    starts = [i for i, line in enumerate(lines) if re.match(r"^\s*FROM\s", line, re.I)]
    return lines[starts[-1]:] if starts else lines


def image_args(text: str) -> dict[str, str]:
    """The `ARG NAME=value` lines of a Containerfile, by name."""
    return dict(re.findall(r"^ARG\s+([A-Z0-9_]+)=(\S+)\s*$", text, re.M))


def image_runs(text: str) -> list[str]:
    """Each `RUN` of a Containerfile as one line, its continuations joined and
    its whole-line comments dropped."""
    runs: list[str] = []
    current: list[str] | None = None
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("#"):
            continue
        if current is None:
            if not re.match(r"^RUN\s", stripped):
                continue
            current = []
        current.append(stripped.rstrip("\\").strip())
        if not stripped.endswith("\\"):
            runs.append(" ".join(current))
            current = None
    if current is not None:
        runs.append(" ".join(current))
    return runs


def image_mirror_list_failures(text: str) -> list[str]:
    """What `a-gate-image-is-pinned` refuses in a list of mirrors an image's
    package source names (apt-transport-mirror(1): a URI, a tab, its metadata):
    a line that is not that, metadata other than one `priority:` and the
    `type:` values `index` and `deb`, a line of no type (served every
    file), an index from anything but one dated snapshot, a snapshot that does
    not serve the packages too, or one asked before a mirror, and a mirror of
    no URL of its own."""
    failures: list[str] = []
    entries = []
    for number, line in enumerate(text.splitlines(), 1):
        if not line or line.startswith("#"):
            continue
        uri, tab, metadata = line.partition("\t")
        if not tab or not uri or uri != uri.strip():
            failures.append(f"line {number} is not a URI, a tab and its metadata: {line!r}")
            continue
        priorities, types, other = [], set(), []
        for tag in metadata.split():
            key, _, value = tag.partition(":")
            if key == "priority" and value.isdigit():
                priorities.append(int(value))
            elif key == "type" and value in IMAGE_MIRROR_TYPES:
                types.add(value)
            else:
                other.append(tag)
        if other or len(priorities) != 1 or not types:
            failures.append(f"line {number} ({uri}) has the metadata {metadata!r}, not one "
                            f"priority:<n> and type:index or type:deb alone")
            continue
        entries.append((number, uri, priorities[0], types))
    index = [entry for entry in entries if "index" in entry[3]]
    if len(index) != 1:
        failures.append(f"{len(index)} mirrors serve the indexes, not the one dated "
                        f"snapshot every index comes from")
    for number, uri, priority, types in index:
        if not IMAGE_SNAPSHOT_ARCHIVE.match(uri):
            failures.append(f"line {number}: the indexes come from {uri}, which is not a "
                            f"dated snapshot (https://snapshot.ubuntu.com/ubuntu/<date>/, "
                            f"https://snapshot.debian.org/archive/<archive>/<date>/), so a "
                            f"rebuild resolves to whatever the archive holds that day")
        if "deb" not in types:
            failures.append(f"line {number}: the snapshot does not serve the packages, so "
                            f"one its mirrors no longer hold is not fetched at all")
        later = [n for n, _, p, t in entries if "index" not in t and p >= priority]
        if later:
            failures.append(f"line {number}: the snapshot is asked for a package before or "
                            f"with the mirror(s) of line(s) {later}, which it is the "
                            f"fallback of")
    for number, uri, _, types in entries:
        if "index" not in types and not IMAGE_MIRROR_URI.match(uri):
            failures.append(f"line {number}: {uri} is no http(s) URL of a mirror's root")
    return failures


def image_pin_failures(path: str, text: str,
                       context: dict[str, str] | None = None) -> list[str]:
    """What `a-gate-image-is-pinned` refuses in the Containerfile `text` at
    `path`, whose build context holds the files `context` (name to text): a
    base not named by digest, and in an image that installs packages, a
    package source that is not a list of mirrors the instruction installs
    from that context, a list `image_mirror_list_failures` refuses, no
    source of its own, and the base image's sources left in place for its
    first fetch to read."""
    failures: list[str] = []
    code = [line.strip() for line in text.splitlines()
            if line.strip() and not line.lstrip().startswith("#")]
    froms = [line for line in code if re.match(r"^FROM\s", line, re.I)]
    if not froms:
        failures.append(f"{path} names no base image")
    # A stage built from an earlier one (`FROM base`) names its base by that
    # stage, which is pinned where it is made.
    stages = {match.group(1).lower() for match in
              (re.search(r"\sAS\s+(\S+)\s*$", line, re.I) for line in froms) if match}
    for line in froms:
        named = line.split()[1].lower() if len(line.split()) > 1 else ""
        if named in stages:
            continue
        if not IMAGE_BASE_BY_DIGEST.match(line):
            failures.append(f"{path} names its base {line!r} by a tag, which the "
                            f"registry can move; name it by its digest (@sha256:...)")
    runs = image_runs(text)
    if not any(IMAGE_INSTALLS_PACKAGES.search(run) for run in runs):
        return failures
    context = context or {}
    sources = [found.group(1) or found.group(2)
               for run in runs for found in IMAGE_SOURCE_URI.finditer(run)]
    if not sources:
        failures.append(f"{path} installs packages and writes no package source of "
                        f"its own, so apt reads the base image's, which no date fixes")
    for source in sources:
        mirror_list = IMAGE_MIRROR_SOURCE.match(source)
        if mirror_list is None:
            failures.append(f"{path} reads packages from {source}, which is not a list of "
                            f"mirrors whose indexes come from a dated snapshot "
                            f"(mirror+file:/etc/apt/mirrors/mirrors-<archive>.list), so a "
                            f"rebuild reads whatever the archive holds that day")
            continue
        name = mirror_list.group(1)
        installed = IMAGE_MIRROR_INSTALL.format(name=name)
        if not any(installed in run and source in run
                   and f"--mount=type=bind,source={name},target=/run/sce-apt/{name}" in run
                   for run in runs):
            failures.append(f"{path} reads {source} and no instruction that writes that "
                            f"source installs it from the file of its build context "
                            f"({installed!r}, its bind mount beside)")
        if name not in context:
            failures.append(f"{path} reads {source}, and its build context holds no {name}")
            continue
        failures.extend(f"{path}: {name}: {f}"
                        for f in image_mirror_list_failures(context[name]))
    first = next(run for run in runs if re.search(r"\b(?:apt-get|sce_apt)\b", run))
    fetch = re.search(r"\b(?:apt-get|sce_apt)\b", first)
    removed = first.find(IMAGE_BASE_SOURCES_REMOVED)
    if fetch is not None and not 0 <= removed < fetch.start():
        failures.append(f"{path}: the first instruction that runs apt does not run "
                        f"{IMAGE_BASE_SOURCES_REMOVED!r} before it fetches, so apt "
                        f"reads the base image's own sources beside the snapshot")
    return failures


# What `a-gate-image-takes-its-time-from-its-context` reads (docs/adr/0215,
# the third amendment of 2026-12-18). Every time in an image is the
# SOURCE_DATE_EPOCH its Containerfile declares before its first stage
# (`gate_image.source_date_epoch`), the date of the dated snapshot its lists
# of mirrors read, and never a commit's: an image is addressed by its
# context, so two commits that hold one context must build one image. Every
# stage declares it again, bare, before it runs anything, which puts it in
# the key of every step a builder's cache holds: `rewrite-timestamp` only
# lowers a time to the epoch, so a step cached from a build of another epoch,
# or from one that ran before it, would keep the times that build wrote.
IMAGE_EPOCH_IN_STAGE = "ARG SOURCE_DATE_EPOCH"
IMAGE_EPOCH_OF_ITS_OWN = re.compile(r"^ARG\s+SOURCE_DATE_EPOCH\s*=")
IMAGE_MIRROR_LIST_NAME = re.compile(r"^mirrors-[a-z0-9-]+\.list$")
IMAGE_SNAPSHOT_DATE = re.compile(r"/(\d{8}T\d{6}Z)/$")
# How the recipe (`BUILD_RECIPE`) takes the epoch: it asks the reader of
# addresses for the one the context declares and hands that one to the build.
IMAGE_EPOCH_READ = re.compile(r'gate_image\.py"?\s+epoch\s+"\$containerfile"')
IMAGE_EPOCH_HANDED = 'SOURCE_DATE_EPOCH="$epoch" docker buildx build'
# What hands a build another time than its context's: the recipe's option of
# an epoch, which it no longer takes, and the time of a commit read from git.
IMAGE_OTHER_EPOCH = re.compile(r"(?<![\w-])--epoch\b|%[ac]t\b")


def image_epoch_failures(path: str, text: str,
                         context: dict[str, str] | None = None) -> list[str]:
    """What `a-gate-image-takes-its-time-from-its-context` refuses in the
    Containerfile `text` at `path`, whose build context holds the files
    `context` (name to text): no one SOURCE_DATE_EPOCH declared before the
    first stage, a stage that runs an instruction before it declares the
    epoch again, a stage that declares a value of its own, and an epoch that
    is not the time of the newest dated snapshot the context's lists of
    mirrors read."""
    failures: list[str] = []
    try:
        epoch: str | None = gate_image.source_date_epoch(text)
    except ValueError as error:
        failures.append(f"{path}: {error}")
        epoch = None
    stage = None
    declared = False
    for instruction in containerfile_instructions(text):
        word = instruction.split(None, 1)[0].upper()
        if word == "FROM":
            stage, declared = instruction, False
        elif stage is None:
            continue
        elif IMAGE_EPOCH_OF_ITS_OWN.match(instruction):
            failures.append(f"{path}: the stage {stage!r} declares an epoch of its own "
                            f"({instruction[:60]!r}); it declares the image's, bare "
                            f"({IMAGE_EPOCH_IN_STAGE})")
            declared = True
        elif instruction == IMAGE_EPOCH_IN_STAGE:
            declared = True
        elif word == "RUN" and not declared:
            failures.append(f"{path}: the stage {stage!r} runs {instruction[:50]!r} before "
                            f"it declares {IMAGE_EPOCH_IN_STAGE}, so a step a builder's "
                            f"cache holds from a build of another epoch is taken as it is")
            declared = True
    dates = []
    for name, body in sorted((context or {}).items()):
        if not IMAGE_MIRROR_LIST_NAME.match(name):
            continue
        for line in body.splitlines():
            uri = line.partition("\t")[0]
            if line.startswith("#") or not IMAGE_SNAPSHOT_ARCHIVE.match(uri):
                continue
            found = IMAGE_SNAPSHOT_DATE.search(uri)
            if found:
                dates.append(found.group(1))
    if epoch is not None and dates:
        newest = max(dates)
        stamp = calendar.timegm((int(newest[0:4]), int(newest[4:6]), int(newest[6:8]),
                                 int(newest[9:11]), int(newest[11:13]),
                                 int(newest[13:15]), 0, 0, 0))
        if epoch != str(stamp):
            failures.append(f"{path} declares SOURCE_DATE_EPOCH={epoch}, and the newest "
                            f"snapshot its context reads is of {newest} ({stamp}): an "
                            f"image's time is the date its packages were taken at")
    return failures


def image_epoch_recipe_failures(texts: dict[str, str]) -> list[str]:
    """What `a-gate-image-takes-its-time-from-its-context` refuses in `texts`
    (a repository path to its text, comments removed): a recipe that does not
    read the epoch its context declares (`gate_image.py epoch`) or does not
    hand that one to the build, and a recipe or a caller of it that hands a
    build another time or reads a commit's; of scripts/gate, the body of
    `gate_image_build` is read."""
    failures: list[str] = []
    recipe = texts.get(BUILD_RECIPE, "")
    if not IMAGE_EPOCH_READ.search(recipe) or IMAGE_EPOCH_HANDED not in recipe:
        failures.append(f"{BUILD_RECIPE} does not build with the epoch its context "
                        f"declares (gate_image.py epoch \"$containerfile\", handed to the "
                        f"build as {IMAGE_EPOCH_HANDED!r})")
    for path, text in sorted(texts.items()):
        if path == "scripts/gate":
            body = re.search(r"^gate_image_build\(\) \{\n(.*?)^\}", text, re.M | re.S)
            text = body.group(1) if body else ""
        found = IMAGE_OTHER_EPOCH.search(text)
        if found:
            failures.append(f"{path} names another time than the context's for a build "
                            f"({found.group(0)!r}); the recipe reads the epoch the "
                            f"Containerfile declares, and nothing hands it one")
    return failures


# What `a-gate-image-keeps-no-state-of-its-build` reads (docs/adr/0215, the
# third amendment of 2026-12-18). A program a build runs keeps state of its
# own for its next run in its home and in /tmp (Go's telemetry, Node's compile
# cache, Swift's TemporaryDirectory.*), and that state is of the machine and
# the moment, not of the inputs. Every instruction of the stages an image is
# made of runs with a tmpfs over both, so none of it reaches a layer; a build
# that needs room for a tree of its own builds in a stage the image copies
# from. What the packages' scripts write of the machine as they install is
# put in a state of the packages alone by `APT_SETTLE` (`APT_CACHE_HELPER`),
# which an instruction that installs runs after its last install.
IMAGE_TOOL_STATE_MOUNTS = ("--mount=type=tmpfs,target=/tmp", "--mount=type=tmpfs,target=/root")
APT_SETTLE = "sce_apt_settle"
APT_INSTALLS = re.compile(r"^sce_apt\b.*\binstall\b")


def image_held_stages(text: str) -> list[list[str]]:
    """The instructions of the stages the image of the Containerfile `text` is
    made of, each stage's after its `FROM`: its last stage, then the stage
    that one is built on (`FROM <stage>`), and so on to one built on an
    image of a registry."""
    stages: list[tuple[str, str, list[str]]] = []
    for instruction in containerfile_instructions(text):
        words = [word for word in instruction.split() if not word.startswith("--")]
        if words[0].upper() == "FROM":
            named = (words[3].lower() if len(words) >= 4 and words[2].upper() == "AS"
                     else "")
            stages.append((named, words[1].lower() if len(words) > 1 else "", []))
        elif stages:
            stages[-1][2].append(instruction)
    if not stages:
        return []
    by_name = {named: (base, body) for named, base, body in stages if named}
    _, base, body = stages[-1]
    held = [body]
    seen: set[str] = set()
    while base in by_name and base not in seen:
        seen.add(base)
        base, body = by_name[base]
        held.append(body)
    return held


def image_tool_state_failures(path: str, text: str) -> list[str]:
    """What `a-gate-image-keeps-no-state-of-its-build` refuses in the
    Containerfile `text` at `path`: an instruction of a stage the image is
    made of that runs without a tmpfs over /tmp and over root's home
    (`IMAGE_TOOL_STATE_MOUNTS`), and one that installs packages and does not
    run `APT_SETTLE` after its last install."""
    failures: list[str] = []
    for body in image_held_stages(text):
        for instruction in body:
            if not instruction.startswith("RUN "):
                continue
            flags, parts = image_run_parts(instruction)
            lacking = [mount for mount in IMAGE_TOOL_STATE_MOUNTS if mount not in flags]
            if lacking:
                failures.append(f"{path}: {instruction[:60]!r} runs in a stage of the image "
                                f"without {lacking}, so what a program keeps there for its "
                                f"next run is written into a layer")
            installs = [k for k, part in enumerate(parts) if APT_INSTALLS.match(part)]
            settled = [k for k, part in enumerate(parts) if part == APT_SETTLE]
            if installs and (not settled or max(settled) < max(installs)):
                failures.append(f"{path}: {instruction[:60]!r} installs packages and does "
                                f"not run {APT_SETTLE} after its last install, so the "
                                f"machine id and the caches the packages' scripts write "
                                f"are the build's")
    return failures


def image_release_failures(repo_root: Path) -> list[str]:
    """What `an-image-installs-the-releases-the-tree-pins` refuses: a release or
    checksum written in an image's Containerfile that is not the one the tree
    pins it to, read from the pin's own file. The releases a gate reads from
    an install script's `X_REV` line are held by
    `a-gate-image-holds-the-pins-its-gate-reads` too; this holds the checksums
    beside them and the releases no gate reads."""
    failures: list[str] = []

    def read(rel: str) -> str:
        try:
            return (repo_root / rel).read_text(encoding="utf-8")
        except OSError:
            failures.append(f"image-releases: {rel} could not be read")
            return ""

    def first(pattern: str, text: str) -> str:
        found = re.search(pattern, text, re.M)
        return found.group(1) if found else ""

    def held(image: str, args: dict[str, str], name: str, want: str, source: str):
        if not want:
            failures.append(f"image-releases: {source} names no value for {name} "
                            f"to hold {image} to")
        elif args.get(name) != want:
            failures.append(f"image-releases: {image} has {name}={args.get(name)!r} "
                            f"and {source} pins {want!r}")

    host = "tools/ci-images/host/Containerfile"
    args = image_args(read(host))
    go = first(r"^go ([0-9]+\.[0-9]+\.[0-9]+)\s*$", read("backends/go/forge-runtime/go.mod"))
    held(host, args, "GO_RELEASE", go, "backends/go/forge-runtime/go.mod")
    held(host, args, "GO_SHA256",
         first(r'"go' + re.escape(go) + r'\.linux-amd64\.tar\.gz ([0-9a-f]{64})"',
               read("scripts/install_go.sh")) if go else "", "scripts/install_go.sh")
    arm_script = read("scripts/install_arm_gnu_toolchain.sh")
    arm = first(r'^ARM_GNU_TOOLCHAIN_REV="([^"]+)"', arm_script)
    held(host, args, "ARM_GNU_TOOLCHAIN_REV", arm, "scripts/install_arm_gnu_toolchain.sh")
    held(host, args, "ARM_GNU_TOOLCHAIN_SHA256",
         first(r'"arm-gnu-toolchain-' + re.escape(arm)
               + r'-x86_64-arm-none-eabi\.tar\.xz ([0-9a-f]{64})"', arm_script) if arm else "",
         "scripts/install_arm_gnu_toolchain.sh")
    held(host, args, "GENMC_REV", first(r'^GENMC_REV="([^"]+)"', read("scripts/install_genmc.sh")),
         "scripts/install_genmc.sh")
    chrome = read("scripts/install_chrome.sh")
    held(host, args, "CHROME_REV", first(r'^CHROME_REV="([^"]+)"', chrome), "scripts/install_chrome.sh")
    held(host, args, "CHROME_ZIP_SHA256", first(r'^CHROME_ZIP_SHA256="([0-9a-f]{64})"', chrome),
         "scripts/install_chrome.sh")
    firefox = read("scripts/install_firefox.sh")
    held(host, args, "FIREFOX_REV", first(r'^FIREFOX_REV="([^"]+)"', firefox),
         "scripts/install_firefox.sh")
    held(host, args, "FIREFOX_SHA256", first(r'^FIREFOX_SHA256="([0-9a-f]{64})"', firefox),
         "scripts/install_firefox.sh")
    typescript = read("scripts/install_typescript.sh")
    held(host, args, "TYPESCRIPT_REV", first(r'^TYPESCRIPT_REV="([^"]+)"', typescript),
         "scripts/install_typescript.sh")
    held(host, args, "TYPESCRIPT_SHA256", first(r'^TYPESCRIPT_SHA256="([0-9a-f]{64})"', typescript),
         "scripts/install_typescript.sh")
    held(host, args, "WASM_BINDGEN_REV",
         first(r'^WASM_BINDGEN_REV="([^"]+)"', read("scripts/install_wasm_bindgen.sh")),
         "scripts/install_wasm_bindgen.sh")
    bazel = first(r'^SCE_BAZEL_VERSION="([^"]+)"', read("scripts/lib/bazel_pins.sh"))
    held(host, args, "BAZEL_RELEASE", bazel, "scripts/lib/bazel_pins.sh")
    held(host, args, "BAZEL_SHA256",
         first(r'"bazel-' + re.escape(bazel) + r'-linux-x86_64 ([0-9a-f]{64})"',
               read("scripts/install_bazel.sh")) if bazel else "", "scripts/install_bazel.sh")
    # Every release the mesh transports' installer pins, read from its own `X_TAG` and `X_REV`
    # lines rather than listed here, so a transport the installer adds is held on the day it does.
    mesh_pins = re.findall(r'^([A-Z][A-Z0-9_]*_(?:TAG|REV))="([^"]+)"',
                           read("scripts/install_mesh_transports.sh"), re.M)
    if len(mesh_pins) < 6:
        failures.append(f"image-releases: read only {len(mesh_pins)} release pin(s) from "
                        f"scripts/install_mesh_transports.sh; the reader is broken")
    for name, release in mesh_pins:
        held(host, args, name, release, "scripts/install_mesh_transports.sh")
    # The reference Zenoh router the Zenoh binding's test runs, at the protocol
    # version of the client the binding pins: a router of another release is
    # another protocol, and the test would judge the pair, not the binding.
    held(host, args, "ZENOHD_RELEASE",
         first(r'^zenoh = \{ version = "=([0-9.]+)"', read("backends/rust/mesh/Cargo.toml")),
         "backends/rust/mesh/Cargo.toml")

    def canonical(name: str) -> str:
        return re.sub(r"[-_.]+", "-", name).lower()

    def version_key(version: str) -> list[int]:
        return [int(part) for part in re.findall(r"[0-9]+", version)]

    pinned = {canonical(name): version for name, version in re.findall(
        r"^([A-Za-z0-9_.-]+)==([^\s\\]+)", read("tools/ci-images/host/python-requirements.txt"), re.M)}
    suite = first(r"^SUITE_PACKAGES=\(([^)]*)\)", read("scripts/install_sce_python.sh"))
    wanted = [(canonical(name), floor, "scripts/install_sce_python.sh")
              for name, floor in re.findall(r'"([A-Za-z0-9_.-]+)(?:>=([0-9.]+))?"', suite)]
    runtime = first(r"^dependencies = \[([^\]]*)\]", read("backends/python/runtime/pyproject.toml"))
    wanted += [(canonical(name), floor, "backends/python/runtime/pyproject.toml")
               for name, floor in re.findall(r'"([A-Za-z0-9_.-]+)(?:>=([0-9.]+))?"', runtime)]
    if len(wanted) < 4:
        failures.append(f"image-releases: read only {len(wanted)} Python requirement(s) from "
                        f"scripts/install_sce_python.sh and pyproject.toml; the reader is broken")
    for name, floor, source in wanted:
        if name not in pinned:
            failures.append(f"image-releases: {source} installs {name}, and the host "
                            f"image's python-requirements.txt does not")
        elif floor and version_key(pinned[name]) < version_key(floor):
            failures.append(f"image-releases: the host image pins {name}=={pinned[name]}, "
                            f"under the floor {floor} {source} names")

    # The Kotlin compiler the workspace suite compiles generated Kotlin with
    # alone reads the metadata of the runtime jars Gradle compiles, so it is
    # the release the Gradle builds name.
    held(host, args, "KOTLIN_RELEASE",
         first(r'^kotlin = "([^"]+)"', read("gradle/libs.versions.toml")),
         "gradle/libs.versions.toml")

    # The Swift gates' image and the host image, whose workspace suite compiles
    # generated Swift, install one release, the one the build machines do.
    bx = read("bx.toml")
    table = re.search(r"^\[platform\.linux\.tools\.swift\]\n(.*?)(?=^\[|\Z)", bx, re.M | re.S)
    for image in ("tools/ci-images/swift/Containerfile", host):
        image_swift = image_args(read(image))
        held(image, image_swift, "SWIFT_RELEASE",
             first(r'^version = "([^"]+)"', table.group(1)) if table else "",
             "bx.toml [platform.linux.tools.swift]")
        held(image, image_swift, "SWIFT_SHA256", first(r"ubuntu24\.04\) sum=([0-9a-f]{64})", bx),
             "bx.toml [platform.linux.tools.swift] (ubuntu24.04)")
    return failures


# A variable a lane sets in a job of its own, read by the job's other steps
# and never by the gate: the runner reads them outside the image.
# `SHARDS_RESULT` is a verdict job's; the four `SCE_` names are the selection
# step's of mutation-rounds.yml, whose own script cuts the gate's selection to
# the day's sweep slice and caps a push's jobs after the gate has answered.
LANE_ENV_OUTSIDE = ("SHARDS_RESULT", "SCE_PUSH_ROUND_JOBS", "SCE_ROUND_EVENT",
                    "SCE_SWEEP_SLICES", "SCE_SWEEP_SLICE")
# What the runner hands every image whatever `container_env` says (RUNNER_ENV
# in scripts/gate): the switch of the runner itself, which a lane may set.
LANE_ENV_RUNNER = ("SCE_GATE_NO_FAIL_FAST",)
LANE_ENV_KEY = re.compile(r"^\s+(?:-\s+)?(?:run:\s+)?([A-Z][A-Z0-9_]*)[:=]")
# What a job that runs a gate in an image allows for pulling that image, on
# top of what the gate itself takes. No job builds one any more
# (docs/adr/0215); the allowance was the build's, about 13 minutes on a hosted
# runner (drift-verify, run 45864708622, 2026-11-27), when jobs with a limit
# of 10 and 15 minutes were cancelled building it. A pull of the host image,
# of 10 to 16 GB, has not been timed on a hosted runner, so the allowance
# stays until one is. Every job of a lane in an image declares at least this
# plus a few minutes of its own gate.
IMAGE_PULL_MINUTES = 20
GATE_FLOOR_MINUTES = 5
JOB_TIMEOUT = re.compile(r"^    timeout-minutes:\s*(\d+)\s*$")


def image_lane_failures(repo_root: Path, table=None) -> list[str]:
    """What `a-lane-sets-only-what-its-image-is-handed` and
    `a-lane-of-a-gate-in-an-image-pulls-it` refuse, for every gate of `table`
    that runs in an image and every job of its workflows that runs it: a
    variable of this repository's (`SCE_`, `SPDLOG_`) the job sets, as an
    `env:` key or a `NAME=value` before a command, that the run inside is not
    handed (the gate's `container_env` or `shard_env`), a job that does not
    use the gate-image action, and one that does not declare the permission a
    pull of its image needs."""
    table = GATES if table is None else table
    failures: list[str] = []
    jobs_read = 0
    for slug, spec in sorted(table.items()):
        if not spec.get("container"):
            continue
        handed = set(spec.get("container_env") or []) | set(LANE_ENV_RUNNER)
        if spec.get("shard_env"):
            handed.add(spec["shard_env"])
        for workflow in spec.get("workflows", []):
            path = repo_root / ".github" / "workflows" / workflow
            if not path.is_file():
                continue
            lines = path.read_text(encoding="utf-8").splitlines()
            for job, start, end in workflow_jobs(lines):
                code = [line for line in lines[start:end]
                        if not line.lstrip().startswith("#")]
                if not gate_table.runs_slug("\n".join(code), slug):
                    continue
                jobs_read += 1
                where = f"{workflow} job `{job}`"
                for line in code:
                    key = LANE_ENV_KEY.match(line)
                    if not key or key.group(1) in LANE_ENV_OUTSIDE \
                            or not re.match(r"^(SCE_|SPDLOG_)", key.group(1)):
                        continue
                    name = key.group(1)
                    if name not in handed:
                        failures.append(f"container_env: {where} sets {name} for "
                                        f"{slug}, which runs in an image and is not "
                                        f"handed it (container_env of its entry)")
                if not any(re.match(r"^\s*(?:-\s+)?uses:\s*" + re.escape(GATE_IMAGE_ACTION)
                                    + r"\s*$", line) for line in code):
                    failures.append(f"gate-image: {where} runs {slug} in its image and "
                                    f"does not use {GATE_IMAGE_ACTION}, so its run has "
                                    f"no cosign to check the image with and does not "
                                    f"log in to pull it")
                limits = [int(m.group(1)) for m in map(JOB_TIMEOUT.match, code) if m]
                if limits and limits[0] < IMAGE_PULL_MINUTES + GATE_FLOOR_MINUTES:
                    failures.append(f"gate-image: {where} runs {slug} in its image within "
                                    f"{limits[0]} minute(s), which leaves no room to pull "
                                    f"the image ({IMAGE_PULL_MINUTES} minutes); declare at "
                                    f"least {IMAGE_PULL_MINUTES + GATE_FLOOR_MINUTES}")
                if not any(line.strip() == GATE_IMAGE_PERMISSION for line in code):
                    failures.append(f"gate-image: {where} runs {slug} in its image and "
                                    f"does not declare {GATE_IMAGE_PERMISSION!r}, which "
                                    f"a pull of an image the registry does not serve "
                                    f"publicly needs")
    if jobs_read == 0:
        failures.append("container_env: no job of any workflow runs a gate in an image, so "
                        "the case read nothing")
    return failures

# What a Containerfile that runs apt holds (tools/ci-images/host/Containerfile,
# "A package archive that fails to answer" and "A cache of the package
# archives"): apt's retries with no delay between them (LP#2003851), written
# before its first fetch, and the base image's docker-clean removed; on every
# instruction that runs apt, the package caches mounted, so a build tried again
# goes on with what it fetched, the logs and /run/sce-apt on a tmpfs,
# `APT_CACHE_HELPER` and the build's secret `apt-cache` mounted,
# `sce_apt_through_cache` called first, and apt-get run only through the
# watch `sce_apt`; the package lists never emptied; and no build argument
# named for a proxy or a cache, which the image's history would keep.
APT_CACHE_HELPER = "apt_through_cache.sh"
APT_RUN_MOUNTS = (
    "--mount=type=cache,target=/var/cache/apt,sharing=locked",
    "--mount=type=cache,target=/var/lib/apt/lists,sharing=locked",
    "--mount=type=tmpfs,target=/var/log",
    "--mount=type=tmpfs,target=/run/sce-apt",
    f"--mount=type=bind,source={APT_CACHE_HELPER},target=/run/sce-apt/{APT_CACHE_HELPER}",
    "--mount=type=secret,id=apt-cache,target=/run/sce-apt/cache")
# Beside them, the instruction that writes the package sources binds the lists
# of mirrors they name (`a-gate-image-is-pinned`), and no other file.
APT_MIRROR_MOUNT = re.compile(
    r"^--mount=type=bind,source=(mirrors-[a-z0-9-]+\.list),target=/run/sce-apt/\1$")
APT_CACHE_SOURCE = f"source /run/sce-apt/{APT_CACHE_HELPER}"
APT_CACHE_CALL = "sce_apt_through_cache"
APT_RETRIES = 'Acquire::Retries "10";'
APT_NO_DELAY = 'Acquire::Retries::Delay "false";'
APT_WATCH = re.compile(r"\bsce_apt\s")
APT_DOCKER_CLEAN = "/etc/apt/apt.conf.d/docker-clean"
# How the recipe of every build of a gate image (`BUILD_RECIPE`) hands a build
# the cache bx names: a secret, read from the environment, never a build
# argument.
APT_CACHE_SECRET = '--secret "id=apt-cache,env=BX_APT_CACHE"'
PROXY_ARGUMENT = re.compile(r"^ARG\s+\S*(proxy|apt_cache|artifact_cache)", re.IGNORECASE)


def containerfile_instructions(text: str) -> list[str]:
    """The instructions of a Containerfile, each with its continuation lines
    joined and its comment lines left out."""
    instructions: list[str] = []
    current: list[str] = []
    for line in text.splitlines():
        if line.lstrip().startswith("#"):
            continue
        if line.rstrip().endswith("\\"):
            current.append(line.rstrip()[:-1].strip())
            continue
        current.append(line.strip())
        joined = " ".join(part for part in current if part)
        if joined:
            instructions.append(joined)
        current = []
    if current:
        instructions.append(" ".join(part for part in current if part))
    return instructions


def apt_fetch_failures(text: str) -> list[str]:
    """What `a-gate-image-fetches-its-packages-through-failures-and-a-cache`
    refuses in a Containerfile: in one that runs apt, an instruction that runs
    apt-get other than through the watch `sce_apt`, or without
    `APT_RUN_MOUNTS`, or before it fetches through the cache it may be given,
    one that empties the package lists, no retries with no delay written
    before the first fetch, the base image's docker-clean left in place, and a
    build argument named for a proxy or a cache."""
    failures = [f"{line.strip()[:70]!r} is a build argument named for a proxy or a "
                f"cache, which the image's history keeps; a cache is the secret "
                f"apt-cache" for line in text.splitlines() if PROXY_ARGUMENT.match(line.strip())]
    runs = [i for i in containerfile_instructions(text) if i.startswith("RUN ")]
    apt_runs = [i for i in runs if re.search(r"\bapt-get\b", i) or APT_WATCH.search(i)]
    if not apt_runs:
        return failures
    for instruction in apt_runs:
        words = instruction.split()[1:]
        mounts = []
        for word in words:
            if not word.startswith("--mount="):
                break
            mounts.append(word)
        if sorted(m for m in mounts if not APT_MIRROR_MOUNT.match(m)
                  and m not in IMAGE_TOOL_STATE_MOUNTS) != sorted(APT_RUN_MOUNTS):
            failures.append(f"{instruction[:70]!r} runs apt with the mounts {mounts}, "
                            f"not {list(APT_RUN_MOUNTS)} and the lists of mirrors its "
                            f"sources name (and the tmpfs of IMAGE_TOOL_STATE_MOUNTS)")
        if re.search(r"\bapt-get\b", instruction):
            failures.append(f"{instruction[:70]!r} runs apt-get outside the watch "
                            f"sce_apt, so a fetch that stops (LP#2003851) stops the "
                            f"build")
        watched = APT_WATCH.search(instruction)
        fetch = watched.start() if watched else -1
        source = instruction.find(APT_CACHE_SOURCE)
        call = instruction.find(APT_CACHE_CALL)
        if not 0 <= source < call < fetch:
            failures.append(f"{instruction[:70]!r} runs apt before {APT_CACHE_SOURCE} "
                            f"and {APT_CACHE_CALL}, so it fetches past the cache it may "
                            f"be given")
        if re.search(r"rm\s+-[a-z]*\s+/var/lib/apt/lists", instruction):
            failures.append(f"{instruction[:70]!r} empties the package lists, which are "
                            f"a cache the next try reads")
    first = apt_runs[0]
    watched = APT_WATCH.search(first)
    fetch = watched.start() if watched else len(first)
    for line, why in ((APT_RETRIES, "the tries of a fetch"),
                      (APT_NO_DELAY, "no delay between them, which LP#2003851 waits "
                                     "forever on"),
                      (APT_DOCKER_CLEAN, "the removal of what deletes the fetched "
                                         "packages")):
        if line not in first or first.find(line) > fetch:
            failures.append(f"the first instruction that runs apt does not write "
                            f"{line} before it fetches: {why}")
    return failures


# What a Containerfile holds of what it fetches beside the packages
# (tools/ci-images/host/Containerfile, "What the image fetches beside the
# packages"; docs/adr/0215, D6). An instruction fetches through
# `FETCH_HELPER` and does nothing else: it mounts `FETCH_RUN_MOUNTS` (and
# binds a list of the context beside them at most), sources the helper, and
# runs `sce_fetch <sha256> <https URL> <path>` and
# `sce_fetch_list <list> <directory>` alone, each digest 64 hex digits
# written in the file or an `ARG` that holds them, each list a file of the
# context whose every line is `<sha256> <https URL>`. An instruction that
# runs apt fetches through apt, which checks what it fetches against the
# signed index; every other instruction runs with no network. No
# instruction runs a program that fetches on its own (`DIRECT_FETCH`), and
# a pip install reads no index.
FETCH_HELPER = "fetch_by_digest.sh"
FETCH_RUN_MOUNTS = (
    "--mount=type=tmpfs,target=/run/sce-fetch",
    f"--mount=type=bind,source={FETCH_HELPER},target=/run/sce-fetch/{FETCH_HELPER}",
    "--mount=type=secret,id=artifact-cache,target=/run/sce-fetch/cache")
FETCH_SOURCE = f"source /run/sce-fetch/{FETCH_HELPER}"
FETCH_LIST_MOUNT = re.compile(r"^--mount=type=bind,source=([A-Za-z0-9._-]+),"
                              r"target=/run/sce-fetch/\1$")
FETCH_CALL = re.compile(r"^sce_fetch\s+(\"[^\"]*\"|\S+)\s+(\"[^\"]*\"|\S+)\s+(\"[^\"]*\"|\S+)$")
FETCH_LIST_CALL = re.compile(r"^sce_fetch_list\s+/run/sce-fetch/([A-Za-z0-9._-]+)\s+(\S+)$")
FETCH_DIGEST_ARG = re.compile(r"^\$\{?([A-Z][A-Z0-9_]*)\}?$")
FETCH_LIST_LINE = re.compile(r"^[0-9a-f]{64} https://\S+$")
SHA256_HEX = re.compile(r"^[0-9a-f]{64}$")
NO_NETWORK = "--network=none"
DIRECT_FETCH = re.compile(
    r"\b(?:curl|wget|aria2c)\b|\bgit\s+(?:clone|fetch|pull|submodule|ls-remote|archive)\b"
    r"|\brustup(?:-init)?\b|\bnpm\s+(?:install|ci|i|update)\b|\bnpx\b"
    r"|\bcargo\s+(?:install|fetch|vendor|update)\b|\bgo\s+(?:get|install|mod\s+download)\b"
    r"|\bgem\s+install\b|\bconda\b|\buv\s+(?:pip|sync|tool)\b")
# A tar that unpacks as root gives each file the owner the archive records
# unless told not to, and a build in a user namespace (rootless Docker, the
# build machines') cannot give an id it does not map: a crate packed by uid
# 460880 fails there and nowhere else (2026-12-10). Every unpack takes
# --no-same-owner, so what it writes is the builder's, as the image wants.
TAR_COMMAND = re.compile(r"\btar\b[^;&|\n]*")
TAR_EXTRACT = re.compile(r"(?:^|\s)(?:-[A-Za-z]*x[A-Za-z]*|--extract|--get)\b")
PIP_INSTALL = re.compile(r"\bpip3?\s+install\b|\bpython3?\s+-m\s+pip\s+install\b")
# How `BUILD_RECIPE` hands a build the cache of fetched artifacts bx names.
ARTIFACT_CACHE_SECRET = '--secret "id=artifact-cache,env=BX_ARTIFACT_CACHE"'


def image_run_parts(instruction: str) -> tuple[list[str], list[str]]:
    """A `RUN` instruction's flags (the words before its command that start
    with `--`) and its command split at `&&`, each part stripped."""
    words = instruction.split(None, 1)[1] if " " in instruction else ""
    flags = []
    rest = words
    while rest.startswith("--"):
        flag, _, rest = rest.partition(" ")
        flags.append(flag)
        rest = rest.lstrip()
    return flags, [part.strip() for part in rest.split("&&")]


def image_fetch_failures(text: str, context: dict[str, str] | None = None) -> list[str]:
    """What `a-gate-image-fetches-only-what-it-names-by-digest` refuses in a
    Containerfile, `context` being the text of the files beside it by name:
    an instruction that runs a program that fetches on its own, a pip install
    that reads an index, an instruction that fetches through `FETCH_HELPER`
    without its mounts, with another mount, or with anything else to do, a
    fetch of no 64-digit SHA-256 or of no https URL, a list that is not in the
    context or has a line that is not `<sha256> <https URL>`, and any other
    instruction but apt's with a network."""
    context = context or {}
    args = image_args(text)
    failures: list[str] = []
    for instruction in containerfile_instructions(text):
        if not instruction.startswith("RUN "):
            continue
        shown = instruction[:70]
        flags, parts = image_run_parts(instruction)
        command = " && ".join(parts)
        # The packages an apt line names are names, not commands: `curl` is one.
        commands = " && ".join(part for part in parts
                               if not re.match(r"(?:sce_apt|apt-get)\b", part))
        direct = DIRECT_FETCH.search(commands)
        if direct:
            failures.append(f"{shown!r} runs a program that fetches on its own "
                            f"({direct.group(0)!r}); fetch the input by its digest "
                            f"with sce_fetch instead")
        for tar in TAR_COMMAND.finditer(command):
            if TAR_EXTRACT.search(tar.group(0)) and "--no-same-owner" not in tar.group(0):
                failures.append(f"{shown!r} unpacks with {tar.group(0)[:40]!r}, which keeps "
                                f"the owners the archive records; a build in a user "
                                f"namespace cannot give an id it does not map: pass "
                                f"--no-same-owner")
        if PIP_INSTALL.search(command) and "--no-index" not in command:
            failures.append(f"{shown!r} installs with pip from an index; install the "
                            f"wheels fetched by their digests with --no-index")
        apt = re.search(r"\b(?:apt-get|sce_apt)\b", command)
        fetches = re.search(r"\bsce_fetch(?:_list)?\b", command)
        if fetches:
            mounts = [flag for flag in flags if flag.startswith("--mount=")]
            if any(not flag.startswith("--mount=") for flag in flags):
                failures.append(f"{shown!r} fetches and sets {flags}; a fetch runs "
                                f"with the network and its mounts alone")
            if not set(FETCH_RUN_MOUNTS) <= set(mounts):
                failures.append(f"{shown!r} fetches without the mounts "
                                f"{list(FETCH_RUN_MOUNTS)}")
            lists = set()
            for mount in set(mounts) - set(FETCH_RUN_MOUNTS):
                bound = FETCH_LIST_MOUNT.match(mount)
                if bound is None:
                    failures.append(f"{shown!r} fetches with the mount {mount!r}, "
                                    f"which binds no list of the context into "
                                    f"/run/sce-fetch")
                else:
                    lists.add(bound.group(1))
            if parts[0] != FETCH_SOURCE:
                failures.append(f"{shown!r} fetches and does not start with "
                                f"{FETCH_SOURCE!r}")
            for part in parts[1:]:
                call = FETCH_CALL.match(part)
                listed = FETCH_LIST_CALL.match(part)
                if call is not None:
                    digest = call.group(1).strip('"')
                    named = FETCH_DIGEST_ARG.match(digest)
                    value = args.get(named.group(1), "") if named else digest
                    if not SHA256_HEX.match(value):
                        failures.append(f"{shown!r} fetches by {digest!r}, which is no "
                                        f"SHA-256 of 64 hex digits written in the file")
                    if not call.group(2).strip('"').startswith("https://"):
                        failures.append(f"{shown!r} fetches {call.group(2)!r}, which is "
                                        f"no https URL")
                elif listed is not None:
                    name = listed.group(1)
                    if name not in lists:
                        failures.append(f"{shown!r} fetches the list {name}, which it "
                                        f"does not bind from the context")
                    elif name not in context:
                        failures.append(f"{shown!r} fetches the list {name}, which is "
                                        f"not a file of the context")
                    else:
                        lines = [line for line in context[name].splitlines()
                                 if line.strip() and not line.startswith("#")]
                        wrong = [line for line in lines if not FETCH_LIST_LINE.match(line)]
                        if not lines or wrong:
                            failures.append(f"the list {name} has {len(wrong)} line(s) "
                                            f"that are not <sha256> <https URL> (the "
                                            f"first: {wrong[:1]!r}) among {len(lines)}")
                else:
                    failures.append(f"{shown!r} fetches and also runs {part[:50]!r}; an "
                                    f"instruction that fetches does nothing else")
        elif not apt and NO_NETWORK not in flags:
            failures.append(f"{shown!r} runs with the network and fetches neither "
                            f"through sce_fetch nor through apt; give it {NO_NETWORK}")
        if apt and fetches:
            failures.append(f"{shown!r} fetches through apt and through sce_fetch in "
                            f"one instruction")
        if not fetches and "://" in command and not apt:
            failures.append(f"{shown!r} names a URL outside a fetch by digest")
    return failures


def image_wheel_failures(requirements: str, wheels: str) -> list[str]:
    """What `a-gate-image-fetches-only-what-it-names-by-digest` refuses of an
    image's Python environment: a wheel the requirements name by a digest that
    the list of wheels to fetch does not hold, a wheel fetched that no
    requirement names, and one whose file is not of the release its digest is
    required at."""
    failures: list[str] = []

    def canonical(name: str) -> str:
        return re.sub(r"[-_.]+", "-", name).lower()

    required = {digest: (canonical(name), version) for name, version, digest in re.findall(
        r"^([A-Za-z0-9_.-]+)==(\S+)\s+\\\s*\n\s*--hash=sha256:([0-9a-f]{64})\s*$",
        requirements, re.M)}
    fetched = {}
    for line in wheels.splitlines():
        if line.strip() and not line.startswith("#"):
            digest, _, url = line.partition(" ")
            fetched[digest] = url.rsplit("/", 1)[-1]
    if not required:
        failures.append("the requirements name no wheel by its digest; the reader is broken")
    for digest in sorted(set(required) - set(fetched)):
        failures.append(f"{required[digest][0]}=={required[digest][1]} is required by "
                        f"the digest {digest[:12]}..., which no wheel to fetch has")
    for digest in sorted(set(fetched) - set(required)):
        failures.append(f"the wheel {fetched[digest]} is fetched and no requirement names it")
    for digest in sorted(set(fetched) & set(required)):
        name, version = required[digest]
        wheel = fetched[digest].split("-")
        if len(wheel) < 3 or (canonical(wheel[0]), wheel[1]) != (name, version):
            failures.append(f"the wheel {fetched[digest]} is fetched by the digest "
                            f"{name}=={version} is required at")
    return failures


# A port of Emscripten is a library emcc fetches and builds the first time a
# command asks for it, with a setting (`-sUSE_SDL=2`, and the formats a port is
# built for) or with `--use-port=`. An SDK whose cache is frozen refuses one it
# does not hold, so each `emsdk` this repository installs is given the ports its
# builds ask for before the cache is frozen, by the link of a program that asks
# for them (tools/ci-images/host/Containerfile, scripts/install_emsdk.sh).
EMSCRIPTEN_PORT = re.compile(
    r"(?<![\w-])(?:-s\s*((?:USE_[A-Z0-9_]+|SDL2_[A-Z]+_FORMATS)(?:=(?:\[[^\]]*\]|[^\s\"')]+))?)"
    r"|(--use-port=[^\s\"')]+))")
# The `USE_` settings of emcc that name no port.
EMSCRIPTEN_NO_PORT = frozenset({"USE_PTHREADS", "USE_WEBGL2", "USE_WEBGPU",
                                "USE_ES6_IMPORT_META", "USE_OFFSET_CONVERTER"})
EMSDK_INSTALL = "scripts/install_emsdk.sh"


def emscripten_ports(command: str) -> frozenset:
    """The ports one command asks emcc for, each as its setting with the quotes
    and brackets of a list dropped (`SDL2_MIXER_FORMATS=mid`)."""
    asked = set()
    for found in EMSCRIPTEN_PORT.finditer(command):
        setting = re.sub(r"[\[\]\\\"']", "", found.group(1) or found.group(2))
        if setting.partition("=")[0] not in EMSCRIPTEN_NO_PORT:
            asked.add(setting)
    return frozenset(asked)


def emscripten_port_failures(builds: dict[str, str], sdks: dict[str, str]) -> list[str]:
    """What `a-build-asks-for-no-port-the-image-lacks` refuses: a command of a
    file of `builds` (path to text: CMake list files and shell scripts) whose
    ports are not the ports an `emsdk` of `sdks` (path to text: Containerfiles
    and the install script) links from its frozen cache. The whole set of one
    command is compared, since a setting left out is a port asked for: a
    compile that names SDL2_mixer and no format asks for the default one."""
    failures: list[str] = []
    held: dict[str, set] = {}
    for path, text in sorted(sdks.items()):
        if path.endswith("Containerfile"):
            commands = [part for instruction in containerfile_instructions(text)
                        for part in instruction.split("&&")]
        else:
            commands = containerfile_instructions(text)
        frozen = next((i for i, part in enumerate(commands)
                       if re.search(r"FROZEN_CACHE = True.*>>", part)), None)
        if frozen is None:
            failures.append(f"{path} installs emsdk and freezes no cache, or the reader "
                            f"does not find where it does")
            continue
        # A script names the ports once, in a list both its links take.
        named = [part for i, part in enumerate(commands)
                 if i > frozen or not path.endswith("Containerfile")]
        held[path] = {ports for ports in map(emscripten_ports, named) if ports}
    read = 0
    for path, text in sorted(builds.items()):
        commands = ([(line, line) for line in containerfile_instructions(text)]
                    if path.endswith(".sh")
                    else [(name, args) for _, name, args in cmake_commands(text)])
        for shown, command in commands:
            asked = emscripten_ports(command)
            if not asked:
                continue
            read += 1
            for sdk, sets in sorted(held.items()):
                if asked not in sets:
                    failures.append(
                        f"{path}: `{shown[:40]}` asks emcc for the "
                        f"ports {sorted(asked)}, and {sdk} links "
                        f"{sorted(map(sorted, sets))} from its frozen cache; emcc ends a "
                        f"build that asks for another (\"FROZEN_CACHE is set\"): name the "
                        f"same ports, every setting of them, in each, and their sources "
                        f"in tools/ci-images/host/emsdk-ports.txt")
    if not read:
        failures.append("no build of the tree asks for a port of Emscripten, and the DOOM "
                        "example does; the reader is broken")
    return failures


# The build job's steps of .github/workflows/gate-images.yml in the order a
# build writes (docs of the job): the image by its digest, its signature,
# GitHub's attestation, the provenance a reader checks, and last the address.
BUILDER_WRITES = ("Build and push the image by its digest", "Sign the image",
                  "Attest GitHub's build provenance",
                  "Attest the provenance a reader checks", "Name the image by its address")


def builder_order_failures(text: str) -> list[str]:
    """What `the-builder-names-an-address-last` refuses in the builder's text:
    a write out of `BUILDER_WRITES`'s order, a build that pushes to a tag
    rather than by its digest to the repository (the recipe's `--publish`),
    and an address written by any step but the last."""
    steps = [(m.start(), m.group(1).strip())
             for m in re.finditer(r"^    - name: (.+)$", text, re.MULTILINE)]
    names = [name for _, name in steps]
    failures = []
    found = [name for name in names if name in BUILDER_WRITES]
    if found != list(BUILDER_WRITES):
        failures.append(f"the build job writes in the order {found}, not "
                        f"{list(BUILDER_WRITES)}")
    bounds = {name: (start, steps[k + 1][0] if k + 1 < len(steps) else len(text))
              for k, (start, name) in enumerate(steps)}
    if BUILDER_WRITES[0] in bounds:
        start, end = bounds[BUILDER_WRITES[0]]
        build = text[start:end]
        if f'{BUILD_RECIPE} --publish "$repository"' not in build \
                or '--publish "$ADDRESS"' in build:
            failures.append(f"the build does not push by its digest alone to the "
                            f"repository ({BUILD_RECIPE} --publish \"$repository\")")
    tagged = [name for name, (start, end) in bounds.items()
              if '--tag "$ADDRESS"' in text[start:end]]
    if tagged != [BUILDER_WRITES[-1]]:
        failures.append(f"the address is written by {tagged}, not by "
                        f"{BUILDER_WRITES[-1]!r} alone")
    return failures

# Who builds a gate image, and how (docs/adr/0215): the recipe builds, and
# every other text that builds one calls it. The builder publishes with
# `--publish`, the weekly rebuild compares with `--rebuild`, and the runner
# loads with `--load` where it judges, only when the registry answered 404,
# and never pushes or chooses a BuildKit (a build machine routes a run's builds
# to its own). Keyed by repository path; the texts with their whole-line
# comments removed.
IMAGE_BUILD_CALLERS = {
    "scripts/gate": "--load",
    gate_image.BUILDER_WORKFLOW: "--publish",
    ".github/workflows/gate-images-reproduce.yml": "--rebuild",
}
IMAGE_BUILD_READERS = (".github/actions/gate-image/action.yml",)


def image_build_failures(texts: dict[str, str]) -> list[str]:
    """What `the-runner-builds-only-by-the-recipe-and-pushes-nothing`
    refuses in `texts` (a repository path to its text, comments removed):
    a build or a push outside `BUILD_RECIPE`; a caller of
    `IMAGE_BUILD_CALLERS` that does not call the recipe with its own mode,
    or calls it with another; a runner that builds on any answer but the 404
    (`gate_image.ABSENT_STATUS`) or hands the recipe a BuildKit; and a recipe
    that holds anything but one build, pushes, or publishes to a tag."""
    failures: list[str] = []
    modes = ("--publish", "--rebuild", "--load")
    for path in [*IMAGE_BUILD_CALLERS, *IMAGE_BUILD_READERS, BUILD_RECIPE]:
        if path not in texts:
            failures.append(f"{path} could not be read")
    for path, text in sorted(texts.items()):
        joined = text.replace("\\\n", " ")
        if path == BUILD_RECIPE:
            builds = [line for line in joined.splitlines() if BUILDS_AN_IMAGE.search(line)]
            if len(builds) != 1 or not re.search(r"\bdocker\s+buildx\s+build\b", builds[0]):
                failures.append(f"{path} holds {len(builds)} build(s) or push(es) of an "
                                f"image, and it is the one `docker buildx build` of a "
                                f"gate image")
            if re.search(r"(?<![\w-])--push\b|\bpush=true\b",
                         joined.replace("push-by-digest=true,push=true", "")):
                failures.append(f"{path} pushes an image other than by its digest")
            if "push-by-digest=true" not in joined or "type=docker,name=$name" not in joined:
                failures.append(f"{path} does not publish by the digest alone "
                                f"(push-by-digest=true) or does not load into the "
                                f"machine's docker (type=docker)")
            if re.search(r"(?<![\w-])--tag\b", joined):
                failures.append(f"{path} names what it builds by a tag; the builder "
                                f"writes the address last")
            continue
        for line in joined.splitlines():
            if BUILDS_AN_IMAGE.search(line):
                failures.append(f"{path} builds or pushes an image itself "
                                f"({line.strip()[:70]!r}); every build of a gate image "
                                f"is {BUILD_RECIPE}'s")
        calls = [line for line in joined.splitlines() if BUILD_RECIPE in line]
        mode = IMAGE_BUILD_CALLERS.get(path)
        if mode is None:
            if calls:
                failures.append(f"{path} builds a gate image ({calls[0].strip()[:70]!r}); "
                                f"it checks and pulls")
            continue
        if not any(mode in line for line in calls):
            failures.append(f"{path} does not build with {BUILD_RECIPE} {mode}")
        for line in calls:
            other = [m for m in modes if m != mode and m in line]
            if other:
                failures.append(f"{path} calls {BUILD_RECIPE} {other[0]}, and its builds "
                                f"are {mode}")
        if path == "scripts/gate":
            if any("--buildkit" in line or "--builder" in line for line in calls):
                failures.append(f"{path} hands the recipe a BuildKit; a build machine "
                                f"gives a run its own and refuses one the run chooses")
            if f"(( status == {gate_image.ABSENT_STATUS} ))" not in joined \
                    or not re.search(r"^gate_image_build\(\) \{$", text, re.M):
                failures.append(f"{path} does not build only where the registry "
                                f"answered 404 (`gate_image.py verified` ends "
                                f"{gate_image.ABSENT_STATUS})")
    return failures


def builder_trigger_failures(repo_root: Path, name: str, contexts: list[str]) -> list[str]:
    """What `the-builder-builds-on-the-push-that-needs-it` refuses of the
    workflow `name` under `repo_root`, the builder: one that a push to main
    does not start, one that keeps a clock, a push filter that leaves out a
    build context of `contexts` (globs, `image_context`), the reader of
    addresses or the recipe, and a builder that reads the landing queue's
    record or asks for `actions: read`, which only a sweep of the queue
    needed."""
    path = repo_root / ".github" / "workflows" / name
    if not path.is_file():
        return [f"there is no {name}"]
    text = path.read_text(encoding="utf-8")
    started = events_after_landing(text)
    failures: list[str] = []
    if "push" not in started:
        failures.append(f"{name} is started by no push to main, so the image a change "
                        f"needs is published by no event")
    if "schedule" in started:
        failures.append(f"{name} keeps a clock; a push to main is the event that needs "
                        f"an image, and GitHub drops and delays scheduled runs")
    allow = workflow_paths(repo_root, name)
    if allow != ["**"]:
        patterns = [glob_to_regex(glob) for glob in allow]
        for wanted in [*contexts, "tools/git-hooks/gate_image.py", BUILD_RECIPE]:
            probe = wanted.replace("**", "Containerfile")
            if not any(pattern.match(probe) for pattern in patterns):
                failures.append(f"{name} does not start for a push that changes "
                                f"{wanted}, whose image the registry would then lack")
    code = "\n".join(line for line in text.splitlines()
                     if not line.lstrip().startswith("#"))
    for word in ("refs/bx-land/main/log", "actions: read"):
        if word in code:
            failures.append(f"{name} holds {word!r}, which only a sweep of the landing "
                            f"queue read")
    return failures


def cosign_tool_failures(repo_root: Path, table=None, tables=None) -> list[str]:
    """What `a-gate-image-is-checked-with-the-pinned-cosign` refuses: a build
    machine is given the cosign the runner checks a gate image with by bx, as
    `[platform.linux.tools.cosign]` declares it, so the declaration reads the
    release from the line `gate_image.py` reads it from, puts the binary where
    `gate_image.cosign_program` looks, and is needed by every gate in an image
    and by no other. `table` and `tables` replace the gates and bx.toml's
    tool tables, so the self-test can show a drifted declaration refused."""
    table = GATES if table is None else table
    tables = bx_tool_tables(repo_root) if tables is None else tables
    install = gate_image.COSIGN_INSTALL
    declared = {name: spec for name, spec in tables.items()
                if install in spec.get("install", "")}
    if len(declared) != 1:
        return [f"{len(declared)} [platform.linux.tools.*] table(s) install with "
                f"{install} ({sorted(declared)}), and one does: without it a gate in "
                f"an image goes to a machine with no cosign to check the image with, "
                f"and every unit of it ends 3"]
    name, spec = next(iter(declared.items()))
    in_images = sorted(slug for slug, entry in table.items()
                       if isinstance(entry.get("container"), str))
    shape = {
        "version_file": spec.get("version_file") == install,
        "path": spec.get("path") == gate_image.COSIGN_PLACE,
        "prefix_file": spec.get("prefix_file") == "bin/cosign",
        "version_args": spec.get("version_args") == ["version"],
        "install_inputs": spec.get("install_inputs") == [install],
        "needed_by": sorted(spec.get("needed_by") or []) == in_images,
    }
    failures = [f"[platform.linux.tools.{name}] {key} is {spec.get(key)!r}: the release "
                f"is read from {install}, installed where gate_image.py looks "
                f"({gate_image.COSIGN_PLACE}), asked its version as `cosign version`, "
                f"keyed by {install}, and needed by every gate in an image ({in_images})"
                for key, ok in shape.items() if not ok]
    version = bx_tool_version(repo_root, spec)
    program = gate_image.cosign_program(repo_root)
    expected = (None if version is None else
                str(Path(gate_image.COSIGN_PLACE.format(version=version)).expanduser()))
    if program is None or program != expected:
        failures.append(f"[platform.linux.tools.{name}] resolves to the release "
                        f"{version!r}, and gate_image.py checks with {program}: the two "
                        f"read one line of {install}")
    return failures


# What only the builder of the gate images may ask of a job's token
# (docs/adr/0215, D2): to write packages, to be given an identity token to sign
# with, and to write attestations. A lane that held any of them could move a
# gate image's tag or sign as something it is not; a reader refuses what the
# builder did not sign either way, and a lane has no use for them.
BUILDER_PERMISSIONS = ("packages: write", "id-token: write", "attestations: write")


def write_permission_failures(workflows: dict[str, str]) -> list[str]:
    """What `only-the-builder-writes-packages` refuses in `workflows` (a
    workflow's file name to its text): a workflow other than the builder that
    declares one of `BUILDER_PERMISSIONS` or `write-all`, and a builder that
    does not declare all of `BUILDER_PERMISSIONS`. A comment is prose and is
    not read."""
    builder = gate_image.BUILDER_WORKFLOW.rsplit("/", 1)[1]
    failures: list[str] = []
    for name, text in sorted(workflows.items()):
        declared = set()
        for line in text.splitlines():
            code = line.split("#", 1)[0].strip()
            if code in BUILDER_PERMISSIONS:
                declared.add(code)
            elif re.match(r"^permissions:\s*write-all$", code):
                declared.update(BUILDER_PERMISSIONS)
        if name == builder:
            missing = sorted(set(BUILDER_PERMISSIONS) - declared)
            if missing:
                failures.append(f"{name} is the builder of the gate images and does not "
                                f"declare {missing}, which it builds, signs and attests "
                                f"with")
        elif declared:
            failures.append(f"{name} declares {sorted(declared)}; only {builder}, the "
                            f"builder of the gate images, may write packages, sign or "
                            f"attest")
    if builder not in workflows:
        failures.append(f"there is no {builder}, the one builder of the gate images")
    return failures


# Every gate's entry is a file of its own, `tools/git-hooks/gates/<slug>.py`,
# read by `gate_table.load_table`: the fields above, with the reasons for
# their values beside them. A gate's run reads its own entry and those of the
# gates it depends on, and not this file ("One file per gate" in
# gate_table.py).
GATES: dict[str, dict] = gate_table.load_table()

# ── Workflows with no gate ────────────────────────────────────────
#
# The other direction of the mirror. Every case in the self-test below asks
# whether a GATE has a workflow — it maps one that exists, it delegates or
# says why, it declares `no_ci_reason` when CI has no counterpart. Nothing
# asked whether a WORKFLOW has a gate, and a registry that only checks its
# own entries can only find the gaps it already knows about.
#
# What that blindness cost is measured. On 2026-08-11 seven of nineteen
# workflows had no local mirror and nothing recorded that they did not — the
# largest being `w3c-tests.yml`, whose seven jobs run the C++, Rust, Kotlin,
# Python, Go and C11 conformance suites. Its C++ suite had been failing 233
# of 234 cases for three weeks while every gate in this file passed, because
# no gate ran it and the lane itself could not turn red.
#
# An entry here is the same kind of claim `no_ci_reason` is, pointed the
# other way: a statement that this workflow's verdict is reproduced
# somewhere a developer reaches before pushing, or that it has no verdict to
# reproduce. A `commit-hook:<command>` reason is checked rather than
# believed — the named command must appear in the commit hook.
UNMIRRORED_WORKFLOWS: dict[str, str] = {
    # It runs at commit time instead of push time, which is earlier than a
    # gate would catch it: a formatting fix-up never becomes its own commit.
    # The hook's stage comments named `rust-ci.yml` for years — a workflow
    # this repository does not have — which is exactly the drift
    # `rustdoc-links` had and the reason these claims are now checked.
    # `clang-format-check.yml` stood beside it until its check needed the
    # host image's clang-format-19, which a lane reaches through a gate
    # (`clang-format`, docs/adr/0145); the commit hook still runs it on the
    # staged files. rustfmt is run the same way (staged_rustfmt.py, 2026-12-16:
    # the whole workspace cost 118 s a commit): the verdict is the workflow's
    # by induction, since main is formatted and a commit changes only what it
    # stages.
    "fmt-check.yml": "commit-hook: staged_rustfmt.py",
    # The builder of the gate images and its weekly rebuild
    # (tools/git-hooks/gate_image.py): a publication run on main, by a push
    # that moves a build context and by hand, and a check of what was
    # published, with no verdict on a
    # change to reach before a push. What a reader of an image relies on of
    # them is held by this file's cases on an image's address, its provenance
    # and its check.
    "gate-images.yml": "publication: builds, signs and attests the gate images",
    "gate-images-reproduce.yml": "publication: rebuilds the published gate images "
                                 "every week and opens an issue on a difference",
    # `release.yml` was one too, a publication with no verdict to reproduce,
    # until its work moved into the `release` gate, which runs it in the host
    # image (ADR 0145): a workflow installs no package, so what it runs with an
    # image's packages is a gate's.
}

# Lines that report rather than run. A hook's `log_step "Stage 0/4 — cargo fmt
# --all -- --check"` names the command it is about to run, and searching the
# file as text cannot tell that line from the invocation on the next one — so
# deleting the invocation left the claim satisfied by its own announcement.
# Measured, not supposed: that mutation passed before this existed. It is the
# defect T1 found in its own parity gate, which is that a comment stood in for
# the thing it describes.
_REPORTING_PREFIXES = ("log_step", "echo", "printf", "cat", ":")


def hook_runs(hook_src: str, command: str) -> bool:
    """Whether `command` appears on a line of `hook_src` that executes it."""
    for line in hook_src.splitlines():
        stripped = line.strip()
        if stripped.startswith("#"):
            continue
        if stripped.split(" ", 1)[0] in _REPORTING_PREFIXES:
            continue
        if command in stripped:
            return True
    return False

# Paths that drive no path-scoped gate. Anything here is classified — and
# therefore may skip the full run — so an entry is a claim that no such gate
# reads it. Rule 3 gates are outside that claim by construction: they run
# for every change, so an inert path is still judged by them. Everything NOT
# matched here and NOT matched by a gate trigger forces FULL, which is what
# keeps this list from being load-bearing in the unsafe direction.
INERT = [
    ".claude/**",
    ".gitignore",
    ".gitattributes",
    "*.md",
    "docs/adr/**",
    # Every document under `docs/`, at any depth, by one rule rather than by
    # name. The list is consulted after every trigger (`matched`), so a
    # document a path-scoped gate reads selects that gate through the trigger
    # that names it (`docs/SCE_ACCEPTED_SUBSET.md` selects `workspace-tests`,
    # `docs/SCE_LUA_TRANSLATION_SEAM.md` and `docs/SCE_TTCN3_LANE.md` the same
    # suite, what `docs/formal/` and the ledgers' `docs/spec/` hold the formal
    # gates and `spec-snapshot`), and only a document no trigger names falls
    # through to here. Until 2026-12-23 each such document was named one by
    # one, each a claim somebody checked by hand with `git grep`, and the
    # `docs/**` this entry now is was refused for fear of the document a gate
    # reads and no trigger names, which it would pass over in silence. That
    # fear is answered by a derivation instead of a list:
    # `a-document-a-judged-gate-reads-selects-it` in the self-test reads, for
    # every gate a landing judges, the documents its script names and its
    # cargo commands compile in or open (`document_read_failures`), and
    # refuses one its trigger does not select. A document named nowhere in a
    # way the registry reads stays inert, as the list held it to be.
    #
    # What the list cost while it was one, measured 2026-12-23: two documents
    # added since it was written (`docs/SCE_SEAMS.md`, `docs/SCE_SIM_HOST.md`)
    # were unclassified, and rule 1 answered an edit of either with every gate
    # a landing can run, `formal-parse` alone 1140 s of it. A document's path
    # is the one kind a new file of the tree takes every week; what it costs to
    # leave unclassified is paid by whoever lands it next.
    #
    # Only documents: a file of another kind under `docs/` (a model, a
    # manifest, a ledger's store) is read by the gate whose trigger names it,
    # or is unclassified and buys rule 1's answer, as any unknown path does.
    "docs/**/*.md",
    "LICENSE*",
    # Local tooling. The one gate that reads these, `roadmap_marker_gate`,
    # reaches every change through `tree-hygiene`, and this file's own
    # cases run unconditionally before any gate is chosen.
    #
    # Narrower than it reads: a gate whose workflow delegates to the
    # runner (`runner_workflow`) names its own script, `scripts/gate` and
    # `scripts/gates/lib.sh` in that workflow's `paths:`, and a gate
    # trigger is consulted before this list — so editing one of those
    # selects its gate rather than falling through to here. What stays
    # inert is the scripts of gates CI still mirrors by restating their
    # commands, where the script is not an input to any workflow.
    "tools/git-hooks/**",
    "scripts/gates/**",
    "scripts/gate",
    # The mutation harness, for the same reason one line up: its only gate
    # is `mutation-cases`, which rides an unfiltered workflow and therefore
    # runs for every change regardless of what this list says. Without the
    # entry an edit here is an unclassified path, and rule 1 buys the entire
    # suite to verify a script that one always-on gate already exercises.
    "scripts/mutate",
    # The generator of the print diagram's glyph-advance table, inert on the
    # strongest reading of the claim: NOTHING reads it. Checked 2026-10-03
    # rather than assumed — a search of the tree for its name finds the two
    # `@generated` comments it leaves in `sce-build/src/diagram/` and its own
    # usage line, and no gate script, workflow or test opens it. What the
    # build and the tests consume is the table it WRITES
    # (`sce-build/src/diagram/metrics_table.rs`, path-scoped like every
    # source under that crate and pinned to one font revision by
    # `the_table_is_pinned_to_one_font_revision`), so an edit to the
    # generator that is not followed by a regeneration changes no behaviour
    # a gate could see.
    #
    # ⚠ What this entry does NOT claim is that the pair stays in step: the
    # generator needs the font file, which no lane has, so "the table is what
    # this script writes" is held by whoever regenerates it, not by a gate.
    # Before the entry the path was unclassified and an edit to it took the
    # Rule 1 branch, buying every gate for a script none of them runs.
    "tools/diagram/gen_font_metrics.py",
    # The fixture that confirms on the pinned Kani and CBMC each feature the
    # harnesses of a seam use (docs/adr/0170, order step 2), run by hand from
    # its README: no gate, workflow or test builds or reads it. Checked
    # 2026-12-02: `git grep seam_tools` finds the fixture and this line alone.
    # Its Rust crate is detached from the workspace (its own `[workspace]`), so
    # no workspace build or lint reaches it either.
    "tests/formal/seam_tools/**",
    # The rest of what was unclassified on 2026-12-23, each checked that day
    # with a search of the tracked tree for its name, every hit read:
    #
    # bx's trust of the fleet's signing key (`trust` of bx.toml, bx RFC 0058
    # 4.7): bx reads it to verify a signed send, and no gate, workflow or test
    # opens it. An edit changes which machines bx accepts, which bx refuses
    # or allows on the next send, and no gate's verdict can say.
    ".bx/trust/**",
    # The problem matchers four workflows add (`w3c-tests.yml`,
    # `cpp-suite.yml`, `cpp-thread-safe-suites.yml`,
    # `ecma262-lowered-cpp.yml`): they turn a compiler's lines into
    # annotations of the job's log, and a step's status does not read them.
    ".github/problem-matchers/**",
    # The default seccomp profile the two profiles a gate's image starts with
    # are derived from (SECCOMP_BASE above). This file's self-test reads it, on
    # every push before a gate is chosen, as it reads the rest of
    # `tools/git-hooks/`; a gate reads the derived profiles, whose own paths
    # select the gates that start with them (`SECCOMP_PROFILES` in
    # gate_table.py).
    SECCOMP_BASE,
    # The reference runs of other projects' code (sabre/dav, DAVx5, the
    # Signal server) whose answers tests/forge/conformance/numerical_reference.json
    # records, each run by hand against a checkout of that project: no gate,
    # workflow or test runs them. The one reader is the scan of
    # `no_file_keeps_a_copy_of_the_w3c_registry`, which reads every tracked
    # file, and whose suite is audited after landing as the scan of every
    # other inert path is.
    "tools/reference-oracles/**",
    # A one-off converter of the W3C `.txml` documents, run by hand: nothing
    # in the tree names it (`tools/txml_converter/` is the converter the
    # build runs).
    "tools/scripts/convert_all_txml.sh",
]

# Entries here list only TRACKED paths, because a changed path comes from
# `git diff --name-only` and a gitignored one can never appear there. An
# ignored directory in this list would be dead config that reads as a
# decision.


def gate_script(repo_root: Path, slug: str) -> Path:
    return repo_root / "scripts" / "gates" / f"{slug}.sh"


def workflow_ignored_paths(repo_root: Path, name: str) -> list[str]:
    """The deduped DENY-side (`paths-ignore:`) globs a workflow declares.

    Empty means "nothing is excluded", which is what every workflow without
    the key says. A missing workflow also returns empty: the safe reading is
    that nothing is excluded, so no caller may conclude CI will skip.

    GitHub Actions refuses `paths` and `paths-ignore` on the same event, so
    this and `workflow_paths` are never both narrowing at once.
    """
    wf = repo_root / ".github" / "workflows" / name
    if not wf.is_file():
        return []
    text = wf.read_text(encoding="utf-8")
    on_block = re.search(r"^on:\n(.*?)(?=^\S)", text, re.S | re.M)
    if not on_block:
        return []
    globs: list[str] = []
    for block in re.finditer(r"^(\s+)paths-ignore:\s*\n((?:\1\s+-.*\n|\s*#.*\n)*)",
                             on_block.group(1), re.M):
        for line in block.group(2).splitlines():
            line = line.strip()
            if line.startswith("- "):
                globs.append(line[2:].strip().strip("'\""))
    return list(dict.fromkeys(globs))


def workflow_starts_for(repo_root: Path, name: str, changed: list[str]) -> bool:
    """Whether CI would start `name` for this change set.

    `workflow_paths` answers what a workflow is triggered BY in general;
    this answers whether a particular push starts it, which is the only
    form of the question `ci_owed` can honestly delegate on. A gate whose
    workflow does not start is not "owned by CI" — for that push it is not
    run anywhere, which `drop_ci_only` calls a gate that was deleted.

    A change lands on main, so a workflow starts for it on a push to main
    whose filter it passes, or on its clock, which reads main whatever
    changed (`workflow_runs_after_landing`). One that starts on neither, on
    a release tag or a dispatch alone, runs for no change that lands.
    """
    if not changed:
        return False
    started = workflow_runs_after_landing(repo_root, name)
    if "schedule" in started:
        return True
    if "push" not in started:
        return False
    ignore = [glob_to_regex(g) for g in workflow_ignored_paths(repo_root, name)]
    allow = workflow_paths(repo_root, name)
    allow_pats = None if allow == ["**"] else [glob_to_regex(g) for g in allow]
    for path in changed:
        if any(p.match(path) for p in ignore):
            continue
        if allow_pats is None or any(p.match(path) for p in allow_pats):
            return True
    return False


# ── What runs a `ci_only` gate after landing ──────────────────────
#
# A `ci_only` gate is judged by no push, an update to main included ("What
# `ci_only` means"), so the only verdict it gives is a run of a workflow it
# names after the change has landed. Main moves only by a push the landing
# queue's integrator makes (bx RFC 0024), never by a pull request, so that run
# is one a push to main starts, or a clock. A workflow that starts on a pull
# request, a tag, another branch or a dispatch alone runs the gate for no
# change that lands, and `every_ci_only_gate_has_a_workflow` reads it as
# covered all the same: the gate was deleted with a workflow standing in for
# it. `a-ci-only-gate-runs-after-landing-or-on-a-clock` in the self-test
# refuses that shape, and `CI_ONLY_RUN_ELSEWHERE` names each gate a workflow
# runs on another event on purpose, with what judges after landing what a
# change owes it.
#
# Found 2026-12-09, by the question it answers rather than by a gate of this
# shape: `formal-models` ran on every push to main that changed a model, and
# went red on each from 2026-12-02 on; a Values.tla TLC could not parse reached
# main on 2026-12-04 and again on 2026-12-08 among those reds. That gate is
# started on main and now on a clock as well. `formal-parse`, which reads the
# modules alone, judged them before landing until its builds were timed over the
# landing's ceiling (docs/adr/0196, the amendment of 2026-12-24).
CI_ONLY_RUN_ELSEWHERE: dict[str, str] = {
    "release": "release.yml makes the release of a commit a release tag names, "
               "and starts on that tag alone. What a change owes the gate, that "
               "tools/codegen/release.toml declares its packages by their "
               "trees, is the test a_release_declares_its_packages_by_their_trees "
               "of the workspace suite, which rust-workspace-tests.yml runs on a "
               "push to main that changes the declaration or its reader.",
}


def workflow_runs_after_landing(repo_root: Path, name: str) -> list[str]:
    """The events by which the workflow `name` starts on main with nobody
    asking (`events_after_landing`); none for a workflow that is not there."""
    wf = repo_root / ".github" / "workflows" / name
    if not wf.is_file():
        return []
    return events_after_landing(wf.read_text(encoding="utf-8"))


def event_values(body: list[str], key: str) -> "list[str] | None":
    """The values of `key:` among the lines of one event of an `on:` block,
    inline (`[ main, develop ]`) or as a list under it; None where the event
    names no such key."""
    for at, line in enumerate(body):
        match = re.match(r"^\s+" + re.escape(key) + r":\s*(.*)$", line)
        if not match:
            continue
        inline = match.group(1).split("#")[0].strip()
        if inline:
            return [value.strip().strip("'\"")
                    for value in inline.strip("[]").split(",") if value.strip()]
        values: list[str] = []
        for item in body[at + 1:]:
            entry = re.match(r"^\s+-\s*(.+)$", item)
            if entry:
                values.append(entry.group(1).split("#")[0].strip().strip("'\""))
            elif item.strip() and not item.strip().startswith("#"):
                break
        return values
    return None


def events_after_landing(text: str) -> list[str]:
    """The events by which a workflow of the text `text` starts on main with
    nobody asking: `push`, where its `push:` names main among its branches,
    or ignores branches main is not among, or filters neither branches nor
    tags; and `schedule`, where it names a clock. A push filtered by tags
    alone, named or ignored, starts on no branch, and a pull request and a
    dispatch are asked for. The `on:` block runs to the next key at the
    margin or to the end of the text: a comment at the margin is no key."""
    on_block = re.search(r"^on:\n(.*?)(?=^[^\s#]|\Z)", text, re.S | re.M)
    if not on_block:
        return []
    events: dict[str, list[str]] = {}
    current = None
    for line in on_block.group(1).splitlines():
        key = re.match(r"^  ([a-z_]+):", line)
        if key:
            current = key.group(1)
            events[current] = []
        elif current is not None and line.startswith("    "):
            events[current].append(line)
    started: list[str] = []
    push = events.get("push")
    if push is not None:
        branches = event_values(push, "branches")
        ignored = event_values(push, "branches-ignore")
        if branches is not None:
            on_main = any(glob_to_regex(branch).match("main") for branch in branches)
        elif ignored is not None:
            on_main = not any(glob_to_regex(branch).match("main") for branch in ignored)
        else:
            on_main = (event_values(push, "tags") is None
                       and event_values(push, "tags-ignore") is None)
        if on_main:
            started.append("push")
    if any("cron:" in line for line in events.get("schedule", [])):
        started.append("schedule")
    return started


# Assembled rather than spelled so this file does not match itself when a
# reader greps for scripts that enumerate the tree.
_SWEEP_CALL = re.compile("ls-" + r"files((?:\s+'[^']*')+)")


def swept_globs(src: str) -> list[str]:
    """Globs a gate script hands to git's tracked-file enumeration.

    A sweep is what makes a gate's input set wider than its trigger. The
    trigger below decides WHEN a gate runs, from a path list written
    here; a sweep inside the script decides WHAT it judges, from the tree
    at run time. The two are separate statements about the same gate and
    nothing kept them in step.
    """
    out: list[str] = []
    for match in _SWEEP_CALL.finditer(src):
        out.extend(re.findall(r"'([^']*)'", match.group(1)))
    return out


def tracked_matching(repo_root: Path, glob: str) -> list[str]:
    """Tracked paths a sweep glob actually yields, asked of git itself.

    Comparing the sweep glob to a trigger glob as text would need a
    containment rule between two glob dialects. The tree answers the
    question directly and without a rule to get wrong.
    """
    return tracked_paths(repo_root, glob)


def script_read_paths(body: str, tracked: set) -> tuple[set, set]:
    """The tracked paths a gate script NAMES AS A VALUE, by how it names them.

    Returned as two sets — quoted values and bare words — because they are
    two arms of one scan and either can be blinded on its own. A caller
    that unions them without measuring both would keep reporting a healthy
    count off whichever arm still works.

    A path a script hands to a command or binds to a variable is an input:
    editing it changes what the gate answers. A path spelled inside a
    SENTENCE is the script explaining itself, and the two look identical to
    a scan that only looks for the characters.

    Both readings are live here. Measured 2026-09-03 across the 35 gate
    scripts: `w3c-kotlin` names `docs/SCE_LUA_TRANSLATION_SEAM.md` only in
    the failure message that tells a reader where to argue an entry, and
    `mutation-rounds` names `scripts/prepare_ctest_tree.sh` only in the
    sentence "Prepare one with ..." — while the same file invokes
    `scripts/mutate` twice for real. Declaring the first two as inputs
    would put a document nothing opens into a lane's triggers; missing the
    third leaves an edit to the harness judged by no lane at all.

    The discriminator is the quoted region: a value is quoted alone
    (`X="path"`) or not quoted at all, while prose is a quoted region that
    merely CONTAINS the path among other words. That is the same reading
    `common::rust_source::code_only` makes for Rust — a signature in a
    comment is a file explaining an input, not reading one — arriving here
    through failure messages instead of comments.
    """
    quoted: set = set()
    bare: set = set()
    outside: list[str] = []
    i, n = 0, len(body)
    while i < n:
        if body[i] == '"':
            j = i + 1
            while j < n and body[j] != '"':
                j += 2 if body[j] == "\\" else 1
            region = body[i + 1:j]
            if region in tracked:
                quoted.add(region)
            i = j + 1
            continue
        outside.append(body[i])
        i += 1
    for word in re.findall(r"[A-Za-z0-9_./-]+", "".join(outside)):
        if word in tracked:
            bare.add(word)
    return quoted, bare


def script_code(path: Path) -> str:
    """A gate script with its whole-line comments removed."""
    return "\n".join(
        line
        for line in path.read_text(encoding="utf-8").splitlines()
        if not line.lstrip().startswith("#")
    )


# The runner runs this file's self-test once, and what a failure shows is what
# that run said (`the-runner-shows-the-self-test-run-that-failed`).
SELF_TEST_RUN = re.compile(r"--self-test\b")


def runner_self_test_failures(code: str) -> list[str]:
    """What `the-runner-shows-the-self-test-run-that-failed` refuses in the
    runner's `code` (`script_code`, whole-line comments removed): a number of
    self-test runs other than one, and a run whose output is thrown away. A
    second run to explain a failed first prints its own verdict, which passes
    where the first failed on a moment of its own."""
    runs = [line.strip() for line in code.splitlines() if SELF_TEST_RUN.search(line)]
    failures = []
    if len(runs) != 1:
        failures.append(f"scripts/gate runs the registry's self-test {len(runs)} "
                        f"time(s), not once: {runs}")
    failures.extend(f"scripts/gate throws away what a run of the self-test says: {run}"
                    for run in runs if "/dev/null" in run)
    return failures


def shell_functions_reaching(code: str, names: set) -> set:
    """`names`, and every function of the shell text `code` (`name() {` to the
    `}` alone at the start of a line) whose body names one of them, through
    other functions of the text too."""
    bodies = {found.group(1): set(re.findall(r"\w+", found.group(2)))
              for found in re.finditer(r"^(\w+)\(\) \{\n(.*?)^\}$", code, re.M | re.S)}
    reached = set(names)
    while more := {name for name, words in bodies.items()
                   if name not in reached and words & reached}:
        reached |= more
    return reached


SOURCED_GATE_SCRIPT = re.compile(
    r'^\s*source\s+"\$\(dirname\s+"\$\{BASH_SOURCE\[0\]\}"\)/([A-Za-z0-9_-]+)\.sh"')


def gate_script_code(path: Path) -> str:
    """A gate script's code (`script_code`), followed by the code of any other
    gate's script it sources beside it: `mutation-swift` is `mutation-rounds`'s
    script run over the Swift share of the corpus, so what that script reads,
    this gate reads. `lib.sh`, which every gate script sources, is a library
    and not followed."""
    code = script_code(path)
    parts = [code]
    for line in code.splitlines():
        found = SOURCED_GATE_SCRIPT.match(line)
        if found and found.group(1) != "lib":
            sourced = path.parent / f"{found.group(1)}.sh"
            if sourced.is_file() and sourced != path:
                parts.append(script_code(sourced))
    return "\n".join(parts)


# A library of scripts/lib a shell file sources by the repository root, as the
# runner, the gate library and a gate script name it.
SOURCED_LIBRARY = re.compile(
    r'^\s*source\s+"\$(?:SCE_)?REPO_ROOT/(scripts/lib/[A-Za-z0-9_]+\.sh)"', re.M)

# What bash 4 and later added, each with the release that added it: a hosted
# macOS runner's /bin/bash is 3.2, so a shell file a gate on that runner reads
# writes none of these (the header of scripts/gates/lib.sh says why). Read off
# the code of each line, a whole-line comment passed over.
BASH_AFTER_3_2 = (
    (re.compile(r"\b(?:declare|local|typeset)\s+-[A-Za-z]*A"), "an associative array", "4.0"),
    (re.compile(r"\b(?:mapfile|readarray)\b"), "mapfile", "4.0"),
    (re.compile(r"\$\{[#!]?[A-Za-z_][A-Za-z0-9_]*(?:\[[^]]*\])?[\^,]"),
     "a case modification", "4.0"),
    (re.compile(r"\|&|&>>"), "|& or &>>", "4.0"),
    (re.compile(r";;&|;&\s*$"), "a case that falls through", "4.0"),
    (re.compile(r"\bcoproc\b"), "coproc", "4.0"),
    (re.compile(r"\bshopt\s+-s\s+(?:globstar|lastpipe|autocd|direxpand|checkjobs"
                r"|inherit_errexit|localvar_inherit|localvar_unset|assoc_expand_once)\b"),
     "a shell option bash 3.2 lacks", "4.0"),
    (re.compile(r"\b(?:declare|local|typeset)\s+-[A-Za-z]*n\b"), "a nameref", "4.3"),
    (re.compile(r"\bdeclare\s+-[A-Za-z]*g"), "declare -g", "4.2"),
    (re.compile(r"(?:\[\[|\[|\btest)\s+-v\s"), "a test of -v", "4.2"),
    (re.compile(r"%\([^)]*\)T"), "printf's %(...)T", "4.2"),
    (re.compile(r"\$\{[A-Za-z_][A-Za-z0-9_]*\[-[0-9]"), "a negative subscript", "4.3"),
    (re.compile(r"\bwait\s+-n\b"), "wait -n", "4.3"),
    (re.compile(r"\$\{[A-Za-z_][A-Za-z0-9_]*(?:\[[^]]*\])?@[A-Za-z]\}"),
     "a parameter transformation", "4.4"),
    (re.compile(r"\b(?:BASHPID|EPOCHSECONDS|EPOCHREALTIME|BASH_ARGV0)\b"),
     "a variable bash 3.2 lacks", "4.0"),
)


def bash_after_3_2(label: str, text: str) -> list[str]:
    """Each line of the shell `text` (named `label`) that writes what bash
    3.2 lacks (`BASH_AFTER_3_2`), with its number and the release it needs."""
    found = []
    for number, line in enumerate(text.splitlines(), 1):
        if line.lstrip().startswith("#"):
            continue
        found.extend(f"{label}:{number}: {what} (bash {release}): {line.strip()}"
                     for pattern, what, release in BASH_AFTER_3_2
                     if pattern.search(line))
    return found


def shell_files_sourced(repo_root: Path, script: Path) -> list[Path]:
    """`script`, the gate library, and every shell file either sources, through
    the files they source: by the repository root (`SOURCED_LIBRARY`) or
    beside the file (`SOURCED_GATE_SCRIPT`). A file that is not there is not
    named here; the cases on a gate's inputs judge that."""
    pending = [script, repo_root / "scripts" / "gates" / "lib.sh"]
    seen: set = set()
    while pending:
        path = pending.pop()
        if path in seen or not path.is_file():
            continue
        seen.add(path)
        code = script_code(path)
        pending.extend(repo_root / lib for lib in SOURCED_LIBRARY.findall(code))
        pending.extend(path.parent / f"{found.group(1)}.sh"
                       for found in map(SOURCED_GATE_SCRIPT.match, code.splitlines())
                       if found)
    return sorted(seen)


def gate_triggers(repo_root: Path, slugs=None) -> dict[str, list[str]]:
    """Each gate's trigger globs, derived from its workflow and its own lists
    (`triggers_of` in trigger_globs.py, which says how); those of `slugs`
    alone when it is given.

    A gate's globs are derived from its own entry and nothing else, so asking
    for one gate reads its workflows, its builds and its ledgers and no other
    gate's.
    """
    return {slug: trigger_globs.triggers_of(repo_root, spec)
            for slug, spec in GATES.items()
            if slugs is None or slug in slugs}


def gate_reads(repo_root: Path, slugs=None) -> dict[str, list[str] | None]:
    """What each gate's run reads that does not select it (`reads_of` in
    trigger_globs.py); those of `slugs` alone when it is given. A gate keyed
    on its triggers is keyed on these too, and a gate keyed on its reads on
    these without its triggers (`gate_inputs`); see "What a build reads that
    does not select it" and "What a gate's own script reads" in
    trigger_globs.py. `None` for a gate whose reads could not be derived,
    which keys it on the whole tree."""
    return {slug: trigger_globs.reads_of(repo_root, spec)
            for slug, spec in GATES.items()
            if slugs is None or slug in slugs}


def run_order(slugs, table=None) -> list[str]:
    """Dependencies first, then cheapest first (`run_order` in
    gate_table.py), over `table`, every gate's entry unless given."""
    return gate_table.run_order(slugs, GATES if table is None else table)


# Measurement noise floor for the drift report below. `scripts/gate` times
# with bash's `SECONDS`, whose resolution is one second, and a gate's reading
# moves by a second or two between runs for reasons that say nothing about the
# declaration — a warm cache, a busy machine. A declared cost is treated as
# still true unless the run disagrees by more than this.
COST_NOISE_S = 2.0
COST_NOISE_FRACTION = 0.25


def cost_is_stale(declared, measured, no_op=None) -> bool:
    """Whether a run's timing genuinely disagrees with the declared cost.

    `no_op` is the other half of a CONDITIONAL cost. A gate reached through
    `deps` on a tree whose own sources have not moved may have nothing to
    do — `codegen-build` finds its binary already built and returns in a
    tenth of a second — while the same gate, selected by its own triggers,
    rebuilds. Both figures are true, and which one a run produces is
    decided by the change set rather than by the table.

    Without this the cheap reading is read as drift on every warm push, and
    the only way to quiet that was `PACE_NORMALISED`, which says "do not
    trust the comparison" rather than "here is the other case". Declaring
    the second number lets the comparison stay honest in both.
    """
    if declared is None:
        return True  # an unmeasured gate has just been measured
    if no_op is not None and not cost_is_stale(no_op, measured):
        return False
    return abs(measured - declared) > max(COST_NOISE_S, declared * COST_NOISE_FRACTION)


def order_drift(measured: dict, table=None):
    """Report whether this run's timings would have ordered the gates differently.

    `cost_s` is hand-updated from `scripts/gate --measure --all`, and nothing
    noticed when a value went stale: every gate still passed, and the run order
    — the only thing the number decides — was quietly wrong. The registry's own
    order case cannot see it either, and says so: it derives the expected order
    from `cost_s` and then checks the order against `cost_s`, so editing a cost
    moves the gate and the property still holds.

    The question that is not a tautology is whether the TRUTH would have
    ordered them differently. This substitutes the run's own measurements for
    the declarations that have genuinely moved and re-derives the order; a
    difference means the declared costs are steering the run wrongly, and the
    caller says so. It is a report, not a verdict: a slow machine is not a
    reason to refuse a push.

    Returns None when the order stands, otherwise the two orders and the
    entries whose cost moved.
    """
    table = GATES if table is None else table
    slugs = [s for s in measured if s in table]
    if len(slugs) < 2:
        return None  # one gate cannot be out of order with itself
    declared_order = run_order(slugs, table)

    moved, fresh = [], {}
    for s in slugs:
        declared = table[s].get("cost_s")
        if cost_is_stale(declared, measured[s], table[s].get("cost_s_no_op")):
            moved.append((s, declared, measured[s]))
            fresh[s] = dict(table[s], cost_s=measured[s])
        else:
            fresh[s] = table[s]
    if not moved:
        return None
    measured_order = run_order(slugs, fresh)
    if measured_order == declared_order:
        return None
    return {"declared": declared_order, "measured": measured_order, "moved": moved}


def drift_report_lines(drift, paced=None) -> list[str]:
    """What a reader is told when the declared costs mis-order a run.

    A function rather than prints inlined in `main` so the self-test can
    read it. The advice this returns is the whole point of PACE_NORMALISED
    — an inlined version was written first and nothing could check that the
    advice ever changed, which is the same "no witness for the effect"
    shape the registry keeps being bitten by.

    `paced` is injectable for the same reason `order_drift` takes a table:
    the self-test drives this from a FIXTURE, not from the live map. A case
    that reached into PACE_NORMALISED for a slug to demonstrate on would go
    vacuous the day the map empties — and an empty map is this work's
    SUCCESS condition, because each entry leaves when its gate is honestly
    re-measured on a quiet machine. A witness that dies when the work
    finishes is not a witness.
    """
    paced = PACE_NORMALISED if paced is None else paced
    lines = ["\ngate: the declared costs no longer order this run correctly."]
    for slug, declared, actual in drift["moved"]:
        was = "unmeasured" if declared is None else f"{declared}s"
        lines.append(f"    {slug:<26} declared {was:>12}  ran {actual:g}s")
        if slug in paced:
            lines.append(f"    {'':<26} ^ pace-normalised on purpose: "
                         f"{paced[slug]}")
    lines.append(f"  ran in:   {' '.join(drift['declared'])}")
    lines.append(f"  would be: {' '.join(drift['measured'])}")
    if any(s in paced for s, _, _ in drift["moved"]):
        # Named, not hidden: the slug still appears above, because a
        # normalised cost can go stale like any other. What changes is the
        # instruction — "update cost_s" is wrong for these, and a reader
        # who follows it undoes somebody's measurement.
        lines.append("  A pace-normalised cost is EXPECTED to read lower "
                     "than it declares.")
        lines.append("  Do not lower it to the raw figure; re-measure the "
                     "others.\n")
    else:
        lines.append("  Re-measure with `scripts/gate --measure --all` and "
                     "update cost_s.\n")
    return lines


def budget_breach(measured: dict, table=None):
    """Whether this run PROVES the push budget is breached.

    `order_drift` above deliberately stops at a report, and the reason it
    gives is right: a slow machine is not a reason to refuse a push. But the
    number it is reporting on does not only decide the run order — it is what
    `budget_is_not_exceeded` sums, so a stale `cost_s` also means the ceiling
    is being checked against a fiction. Measured 2026-08-22: `tree-hygiene`
    was declared 13s and ran 193s, and the runner threw that measurement away
    (`scripts/gate` called this file with `|| true`), so a gate fifteen times
    its declared cost sat inside the budget for as long as nobody timed it by
    hand.

    The slow-machine objection is answered rather than ignored. A machine that
    is uniformly slow inflates every gate by about the same FACTOR, so the
    run's own median ratio estimates its pace and dividing it out leaves each
    gate expressed in the units `cost_s` is written in. What survives that is
    a gate whose cost moved relative to its siblings — which is a fact about
    the table, not about the machine, and is the only thing this refuses a
    push for.

    Returns None when the ceiling still stands, otherwise the recomputed worst
    case and the gates whose measurement put it over.
    """
    table = GATES if table is None else table
    local = held_to_ceiling(table)
    seen = [s for s in measured if s in local]

    # Pace needs several gates with a non-trivial declared cost: one gate
    # cannot tell a slow machine from a grown gate, and a gate declared 0s
    # has no ratio to contribute.
    ratios = sorted(
        measured[s] / table[s]["cost_s"]
        for s in seen
        if (table[s].get("cost_s") or 0) >= COST_NOISE_S
    )
    if len(ratios) < 3:
        return None
    mid = len(ratios) // 2
    pace = ratios[mid] if len(ratios) % 2 else (ratios[mid - 1] + ratios[mid]) / 2
    if pace <= 0:
        return None
    # A pace below 1 is not divided out — it is clamped away.
    #
    # This threshold fires in ONE direction: it refuses when the total is too
    # high and is silent otherwise. So the two halves of the pace estimate are
    # not symmetric. A pace ABOVE 1 (a slow machine) divides measurements DOWN,
    # which is the forgiving side and the reason the estimate exists. A pace
    # BELOW 1 divides them UP — it manufactures cost, on the only side that can
    # refuse a push, out of a run that was FASTER than the table.
    #
    # And the median is pulled below 1 structurally, not by accident.
    # `PACE_NORMALISED` holds five of the eight local gates whose `cost_s`
    # clears the noise floor, and every one of those figures is a share of a
    # full push rather than a stopwatch read of the gate alone — this file
    # says so where it prints them ("A pace-normalised cost is EXPECTED to
    # read lower than it declares"). Their ratios therefore sit near 0.3
    # whatever the machine is doing, and they are the majority of the sample.
    #
    # Measured 2026-09-02: `55620099a7` was refused at "317s over the 300s
    # ceiling" with all nine gates passing and ~101s actually spent. The
    # median came to 0.33, and dividing by it read `nostd-mcu` at 32s as 96s
    # and `rustdoc-links` — which had matched its declaration to the second —
    # as 12s. The same commit was pushed again minutes later and passed; the
    # only thing that had changed was a warm build cache. A gate that answers
    # red and then green for one tree is not measuring the tree.
    #
    # Clamping keeps the half that was doing work and drops the half that was
    # inventing it: a slow machine is still forgiven, and a genuinely grown
    # gate is still caught, because at pace 1 the comparison is simply the
    # measurement against the declaration.
    pace = max(pace, 1.0)

    costs = []
    grown = []
    for slug in local:
        declared = table[slug].get("cost_s") or 0
        if slug not in measured:
            costs.append(declared)
            continue
        # What this gate would have cost on the machine the table was measured
        # on, so the comparison is like for like.
        at_table_pace = measured[slug] / pace
        if cost_is_stale(declared, at_table_pace,
                         table[slug].get("cost_s_no_op")):
            costs.append(at_table_pace)
            grown.append((slug, declared, round(at_table_pace)))
        else:
            costs.append(declared)
    total = judgment_seconds(costs)
    if total <= PUSH_BUDGET_S:
        return None
    grown.sort(key=lambda row: row[1] - row[2])
    return {"total": round(total), "grown": grown, "pace": round(pace, 2)}


def transitive_deps(slug: str, table=None) -> set[str]:
    """Every gate `slug` needs, directly or through another gate."""
    return gate_table.transitive_deps(slug, GATES if table is None else table)


def triggered(repo_root: Path, changed: list[str]) -> tuple[set[str], str]:
    """Every gate the change set reaches by the gate's own triggers, and why.

    What those depend on is not among them: it joins a selection last, once
    every gate that is left out is left out (`settle`).
    """
    if not changed:
        return (set(), "no changed paths — nothing to verify")

    triggers = gate_triggers(repo_root)
    # Rule 3. Held out of `compiled` so they cannot classify a path, and
    # seeded into `selected` so they still run. `workflow_paths` also
    # returns the catch-all for a workflow it cannot find, which lands here
    # as "run it, learn nothing" — the safe reading of a missing file.
    always_on = {k for k, globs in triggers.items() if "**" in globs}
    compiled = {k: [glob_to_regex(g) for g in v]
                for k, v in triggers.items() if k not in always_on}
    inert = [glob_to_regex(g) for g in INERT]

    selected: set[str] = set(always_on)
    for path in changed:
        hit = False
        for slug, pats in compiled.items():
            if any(p.match(path) for p in pats):
                selected.add(slug)
                hit = True
        if hit:
            continue
        if any(p.match(path) for p in inert):
            continue
        # Rule 1: an unclassified path buys the full run rather than silence.
        return (set(GATES),
                f"unclassified path '{path}' — running every gate")

    return (selected, "path-scoped selection")


def matched(repo_root: Path, changed: list[str]) -> tuple[set[str], str]:
    """Every gate the change set reaches, itself (`triggered`) or because one
    that is reached depends on it, BEFORE any is left out.

    What `ci_owed` reads: it keeps exactly the `ci_only` gates among them,
    which is what the hook prints so a developer knows which verdicts the push
    handed to CI. `select` starts from the same `triggered`: a second copy of
    the matching would be a second answer to "what does this change touch",
    and the two would disagree the first time a trigger moved.
    """
    asked, reason = triggered(repo_root, changed)
    return with_needs(asked), reason


def select(repo_root: Path, changed: list[str], given=None) -> tuple[list[str], str]:
    """Return (gates to run in order, reason). Empty list means nothing to do.

    The one selection every push makes, an update to main included (see
    "What `ci_only` means"): every gate the change reaches, less the
    `ci_only` ones (`drop_ci_only`) and the ones with nothing to judge given
    the names `given` (every name, unless given), and what the ones that are
    left depend on (`settle`). What a landing changes is how its units run
    (`plan_units`, `--landing`), never which gates it selects, so the hook,
    the runner and the plan cannot select differently.
    """
    asked, reason = triggered(repo_root, changed)
    return (run_order(settle(asked, left_to_ci(asked), given).selected), reason)


# ── A prerequisite is run for the gates that need it ──────────────────
#
# `deps` names a gate whose product another gate uses, so a selection holds what
# its gates depend on. That closure is taken LAST, after every gate that is left
# out is left out: a gate is run if it is judged itself, or if a gate that is run
# depends on it (`settle`). Whatever leaves a gate out is one of the removals and
# comes before: `ci_only` (`drop_ci_only`), what the fleet cannot run
# (`drop_hosted_only`), and nothing to judge (`split_lacking`).
#
# A closure taken first keeps a product nobody uses. Until 2026-12-25 it was, and
# a landing whose `ci_only` gates and whose `generated-deterministic`, which had
# no cache to judge, were left out went on to build the program they run.
# `codegen-build` was a unit of its own in 11 of the 20 landings up to item 1028
# (computed by `--plan --landing` over each one's paths, with no
# `SCE_FLEET_CACHE` as the queue has none); in that one it took 228.7 s.
#
# In 10 of those 11 the change reached `codegen-build` by its own triggers, so
# the closure alone does not answer them. Such a gate is a prerequisite: what it
# does is a step of other gates, and whatever it judges on the way is judged
# elsewhere in the same landing. `judged_by` in its entry says so, and says by
# what, each with the thing it judges. It is then run only for a gate that needs
# it, or by its own name. What judges for it is one of:
#   * a gate a landing judges, never one that is `ci_only` or can have nothing
#     to judge, whose triggers cover this one's, so no change reaches the
#     prerequisite and not its judge;
#   * an action that makes a product an action of the landing queue's derive
#     reads (bx.toml `[land] derive`). The derive is run on the candidate before
#     the judge starts, for every path the product's inputs hold as for its own
#     (bx RFC 0024, 4.5d), and first makes the product: a failure lands nothing.
#     The product is kept by the digest of what it is made from, so one taken from
#     the store was built from this tree's sources. The action's own script runs
#     the same cargo command, and its inputs and its bootstrap hold everything the
#     generator compiles in (`generator_witness_globs`). An action that reads the
#     product is no judge, though a script it sources holds the command: it
#     compiles only where it is given no generator, which no landing is to do;
#   * a `ci_only` gate that depends on the prerequisite, for what the first two
#     leave, after the landing: the workflow that runs it starts on main for
#     every path the prerequisite's triggers cover. An action always leaves
#     something: it builds in its own way (`--locked`, no debug info), and the
#     units of the landing are given what it built, so the prerequisite's own
#     command is run by none of them.
# So a prerequisite names at least one of the first kind, a hosted one beside an
# action, and between them its judges run every cargo command its script runs and
# call every check of the gate library it calls
# (`prerequisite_failures`). That is held over the scripts' text: that an action
# reaches the line that compiles is not.
#
# Nothing goes in silence: a run and a plan name each prerequisite they do not
# hold and why (`name_unneeded`), beside the gates left to hosted CI and the
# ones with nothing to judge. Hosted CI runs a gate by its name, with what it
# depends on, and nothing here is asked of it.
# `a-prerequisite-is-run-for-the-gates-that-need-it` and
# `a-prerequisite-says-what-judges-it` in the self-test hold it.


class Settled(NamedTuple):
    """What a run or a plan holds of the gates it was asked for (`settle`):
    the gates it runs, the ones with nothing to judge here, and the
    prerequisites no gate it runs needs, each of those two with why."""
    selected: set[str]
    lacking: dict[str, str]
    unneeded: dict[str, str]


def with_needs(slugs, table=None) -> set[str]:
    """`slugs` and every gate one of them depends on."""
    held = set(slugs)
    for slug in slugs:
        held |= transitive_deps(slug, table)
    return held


def left_to_ci(asked) -> set[str]:
    """The gates no push runs of what `asked` reaches: its `ci_only` ones."""
    reached = with_needs(asked)
    return reached - drop_ci_only(reached)


def settle(asked, left=(), given=None, table=None, by_name=False) -> Settled:
    """What is run of the gates `asked` for, each for itself: not the ones of
    `left`, which hosted CI judges, not the ones with nothing to judge given
    the names `given` (every name, unless given), and not a prerequisite
    (`judged_by`), unless it was asked for `by_name`; and with the rest, last,
    what they depend on. See "A prerequisite is run for the gates that need
    it"."""
    table = GATES if table is None else table
    judged, lacking = set(asked) - set(left), {}
    if given is not None:
        judged, lacking = split_lacking(judged, given, table)
    if not by_name:
        judged = {s for s in judged if not table[s].get("judged_by")}
    selected = with_needs(judged, table)
    reached = with_needs(asked, table)
    unneeded = {}
    for slug in reached - selected - set(left) - set(lacking):
        judges = table[slug].get("judged_by", {}) if slug in asked else {}
        users = run_order({s for s in reached if slug in transitive_deps(s, table)},
                          table)
        unneeded[slug] = (
            "what it judges is judged by "
            + "; ".join(f"{judge} ({what})" for judge, what in judges.items())
            if judges else
            f"only {', '.join(users[:3])}"
            + (f" and {len(users) - 3} more" if len(users) > 3 else "")
            + " would run it, and none of them is judged here")
    return Settled(selected, lacking, unneeded)


def name_unneeded(unneeded: dict[str, str]) -> None:
    """Say on stderr, a line a gate, which prerequisites nothing here needs."""
    for slug in run_order(unneeded):
        print(f"  NOT JUDGED HERE, no gate judged here runs it: {slug}: "
              f"{unneeded[slug]}", file=sys.stderr)


def fleet_platforms(repo_root: Path) -> set[str]:
    """The platforms bx.toml declares (`[platform.<name>]`), which bx places on.

    Read by its table headers rather than parsed as TOML: the registry runs
    on the Python the build machines carry, and Ubuntu 22.04's 3.10 has no
    `tomllib`. A tool's table (`[platform.linux.tools.swift]`) has a dot in
    what follows `platform.` and is not a platform. A bx.toml that cannot be
    read declares nothing, so every gate that names a platform is left out
    of a full fleet run rather than handed to a fleet that may not run it.
    """
    try:
        text = (repo_root / "bx.toml").read_text(encoding="utf-8")
    except OSError:
        return set()
    return {m.group(1) for m in map(BX_PLATFORM_HEADER.match, text.splitlines())
            if m}


def drop_hosted_only(selected, platforms, table=None) -> set[str]:
    """Remove the gates a full run on the fleet (`--all --landing`) leaves to
    hosted CI.

    Two kinds: a gate whose `platform` is not one the fleet has, and one whose
    cost the change sets (`audited_after_landing`). A gate that names no
    platform runs on bx.toml's own and stays. What the removed ones depend on
    is run for the gates that are left, and not for these (`settle`). A
    selection by change never comes here: `select` has already dropped every
    `ci_only` gate, and both kinds are `ci_only`.
    """
    table = GATES if table is None else table
    return {slug for slug in selected
            if (table[slug].get("platform") is None
                or table[slug]["platform"] in platforms)
            and not table[slug].get("audited_after_landing")}


def why_audited(slug: str, platforms, table=None) -> str:
    """Why a landing leaves `slug` to hosted CI's audit, for the line naming it.

    A gate whose cost has no bound is named by that cost, a gate off the
    fleet by its platform (the platform would be the reason only if the
    fleet could bear the cost), and any other `ci_only` gate by the
    workflows that audit it after landing.
    """
    table = GATES if table is None else table
    spec = table[slug]
    audited = spec.get("audited_after_landing")
    if audited:
        return f"is audited after landing ({audited})"
    platform = spec.get("platform")
    if platform is not None and platform not in platforms:
        return (f"needs platform {platform!r}, which bx.toml does not declare "
                f"({spec.get('platform_reason', '')})")
    workflows = ", ".join(spec.get("workflows") or ["no workflow"])
    return f"is ci_only, audited after landing by {workflows}"


def name_audited(repo_root: Path, slugs) -> None:
    """Say on stderr, a line a gate, which gates a landing leaves to hosted CI.

    The judgment's own account of what it did not measure, so the log of a
    landing names the verdicts the next round reads off hosted CI's run of
    main. A landing by change names `ci_owed`, the reached `ci_only` gates
    whose workflow starts for it; the ones none starts for are the hook's
    `--ci-unowed` notice, since no audit after landing judges them either.
    """
    platforms = fleet_platforms(repo_root)
    for slug in run_order(set(slugs)):
        print(f"  NOT JUDGED HERE, hosted CI audits it after landing: {slug} "
              f"{why_audited(slug, platforms)}", file=sys.stderr)


# ── A gate with nothing to judge ──────────────────────────────────
#
# A gate whose entry says what it has nothing to judge without
# (`nothing_to_judge_without`, "What a gate has nothing to judge without" in
# gate_table.py) is neither a unit of a plan nor a gate of a run that was given
# none of it: a unit would hold a machine's memory to say nothing, and its end
# would read as a pass. `matched` stays a function of the change, so what a change
# reaches is one answer on every machine; what a run was given leaves gates out
# with the other removals (`settle`), where a selection becomes a plan
# (`print_plan`) or a run (`print_selection`), and each gate left out is named
# beside the ones left to hosted CI.
#
# What a run was given:
#   * the commits of a change (`RANGES_VARIABLE`): the ranges of a plan or of
#     the run. A landing is of commits, so one handed none keeps the gate, whose
#     unit then ends 3: that caller lost what it had to say, and a landing that
#     judged no commit is not one that had none to judge.
#     OPEN since 2026-12-24: `PREPUSH_FULL=1` on an update to main is such a
#     caller. The hook then asks for `--all --landing` before it has read the
#     ranges of its refs, so `formal-isolation` ends 3, and the full run with
#     it, whatever the push holds. Handing it those ranges is the repair;
#   * a name its unit takes from its caller (`caller_env`), by the environment, and to a plan by `--given NAME` too:
#     bx runs a plan with an environment of its own, so the push hook reads what
#     its environment sets and says it in the plan's words (`run_gates`). The
#     unit is then given the variable by its name.
#
# A gate named by hand runs and says why it judges nothing. A plan of it is a
# unit whose result is known, "not measured", so nothing waits for a machine and
# nothing passes. A lane that names one hands it what it judges or fails, since a
# lane that skips is green (`commitless_lane_failures`, for a gate of commits).
#
# Such a gate is nobody's dependency, discharges no obligation and judges no
# action's check or oracle (`subject_failures`): each of those reads a gate that
# did not fail as one that judged, and this one may not have.
# `a-gate-with-nothing-to-judge-is-no-unit-and-no-pass` in the self-test holds
# all of it.
RANGES_VARIABLE = "SCE_GATE_CHANGE_RANGES"
# The status bx reports for a unit whose plan decided it can have no verdict
# (`Decided` in bx's checks.rs, with `unmeasured` true).
KNOWN_UNMEASURED = 2


def given_subjects(changes=(), landing=False, asked=(), environ=None) -> set[str]:
    """The names of `nothing_to_judge_without` a plan or a run is given: those
    `environ` sets (this process's unless given), those `asked` names, and
    the commits of a change for `changes` or a landing."""
    given = gate_table.set_here(gate_table.caller_subjects(GATES), environ)
    given |= set(asked)
    if changes or landing:
        given.add(RANGES_VARIABLE)
    return given


def split_lacking(selected, given, table=None) -> tuple[set[str], dict[str, str]]:
    """`(judged, lacking)`: the gates of `selected` that have something to judge
    given the names `given`, and why each other one has nothing."""
    table = GATES if table is None else table
    lacking = {slug: why for slug in selected
               if (why := gate_table.lacking(slug, table, given))}
    return set(selected) - set(lacking), lacking


def name_lacking(lacking: dict[str, str]) -> None:
    """Say on stderr, a line a gate, which gates have nothing to judge here."""
    for slug in run_order(lacking):
        print(f"  NOT JUDGED HERE, it has nothing to judge: {slug}: "
              f"{lacking[slug]}", file=sys.stderr)


def nothing_to_judge(slug: str, why: str) -> dict:
    """The unit of a gate a plan names and that has nothing to judge: no
    verdict, and known before anything runs."""
    return {"name": slug, "result": {"exit": KNOWN_UNMEASURED,
                                     "unmeasured": True,
                                     "note": f"nothing to judge: {why}"}}


def subject_failures(table, script_of, check_actions=None) -> list[str]:
    """What breaks a `nothing_to_judge_without` or a `caller_env` of `table`,
    each failure one sentence. `script_of` gives a slug's script code, and
    `check_actions` (`CHECK_ACTIONS` unless given) the gates that judge an
    action's check."""
    check_actions = CHECK_ACTIONS if check_actions is None else check_actions
    failures = []
    for slug, spec in sorted(table.items()):
        subjects = spec.get("nothing_to_judge_without")
        carried = spec.get("caller_env")
        asks = "sce_gate_requires_subject" in script_of(slug).split()
        if carried is not None and (
                not isinstance(carried, list) or not carried
                or len(set(carried)) != len(carried)
                or not all(CONTAINER_ENV_NAME.match(name) for name in carried)):
            failures.append(f"{slug} declares caller_env={carried!r}; it is a "
                            f"non-empty list of variables, each once")
            continue
        if spec.get("container"):
            unhanded = sorted(set(carried or [])
                              - set(spec.get("container_env") or []))
            if unhanded:
                failures.append(f"{slug} runs in an image that is not handed "
                                f"{unhanded} of its caller_env (container_env)")
        if asks != (subjects is not None):
            failures.append(
                f"{slug} "
                + ("declares nothing_to_judge_without and its script never calls "
                   "sce_gate_requires_subject, so named by hand it runs with "
                   "nothing to judge" if subjects is not None else
                   "calls sce_gate_requires_subject and declares no "
                   "nothing_to_judge_without, so a plan holds it whatever it "
                   "was given"))
        if subjects is None:
            continue
        if not isinstance(subjects, dict) or not subjects or not all(
                CONTAINER_ENV_NAME.match(name) and isinstance(why, str)
                and why.startswith("which ") and len(why) >= 30
                for name, why in subjects.items()):
            failures.append(f"{slug} declares nothing_to_judge_without="
                            f"{subjects!r}; it maps each variable to the words "
                            f"that end \"it was given no <variable>, ...\", "
                            f"which begin with `which`")
            continue
        for name in subjects:
            if name == RANGES_VARIABLE:
                if "CHANGES" not in spec.get("commits", []):
                    failures.append(f"{slug} has nothing to judge without the "
                                    f"commits of a change and does not declare "
                                    f"commits=['CHANGES'], so no unit of it is "
                                    f"handed them")
            elif name not in (carried or []):
                failures.append(f"{slug} has nothing to judge without {name} and "
                                f"its caller_env does not name it, so a unit of "
                                f"it is not given what the plan was")
        relied_on = sorted(other for other in table
                           if slug in transitive_deps(other, table))
        if relied_on:
            failures.append(f"{relied_on} depend on {slug}, which may have had "
                            f"nothing to judge; what they need of it has to be "
                            f"a gate that always judges")
        if spec.get("discharges_obligations"):
            failures.append(f"{slug} discharges obligations and may have nothing "
                            f"to judge, so an obligation would stand undischarged "
                            f"with no gate red")
        if spec.get("oracles_written_by") or slug in check_actions.values():
            failures.append(f"{slug} judges what an action writes or checks and "
                            f"may have nothing to judge, so the action would be "
                            f"judged by nothing")
    return failures


def commitless_lane_failures(workflows: dict[str, list[str]],
                             table) -> tuple[list[str], int]:
    """Each line of `workflows` that runs a gate of `table` with nothing to
    judge without the commits of a change and may leave it none, each one
    sentence, and how many such lines there are. The gate skips there, and the
    lane ends green having judged nothing."""
    failures, calls = [], 0
    for slug in sorted(s for s, spec in table.items() if RANGES_VARIABLE
                       in spec.get("nothing_to_judge_without", {})):
        for rel, lines in sorted(workflows.items()):
            for i, line in enumerate(lines):
                words = line.split()
                if line.lstrip().startswith("#") or "scripts/gate" not in words:
                    continue
                words = words[words.index("scripts/gate") + 1:]
                if slug not in words:
                    continue
                calls += 1
                if "--change-set" not in words[:-1]:
                    failures.append(
                        f"{rel}:{i + 1} runs {slug} and hands it no commits "
                        f"(--change-set <base>..<head>), so it skips and the "
                        f"lane is green with nothing judged")
                start, end = step_bounds(lines, i)
                if step_values(lines[start:end], "if"):
                    failures.append(
                        f"{rel}:{i + 1} runs {slug} in a step with an `if:`, "
                        f"which leaves the lane green where it is false; fail "
                        f"the step that found no commits instead")
    return failures, calls


# ── A gate that ends early says which of two ends it is ───────────
#
# A gate script that ends 0 before its last line has judged what it was asked
# for (or the tree holds none of it), or was kept from judging by a cause
# outside the tree: a tool, a host, a variable. Only the second is no pass, and
# the status is one 0 for both. So each is said by a function of the gate
# library, `sce_gate_judged` and `sce_gate_skip` ("A gate that ends early says
# which of two ends it is" in scripts/gates/lib.sh), and `gate_end_failures`
# refuses, in every gate script and every other script that sources the library:
#   * an `exit` whose status is not a literal other than 0, which says neither;
#   * `sce_gate_judged` reached because a tool is not here, because of the host,
#     or because a variable the script does not set is empty (`outside_cause`):
#     that is a skip under a pass's name. A `return 0` out of a function for the
#     tool or the host is the same skip of one part, and is refused too; for an
#     empty variable it is not, since that is how a helper is told what to do;
#   * `sce_gate_requires_tool` whose status decides something: it ends the gate
#     itself, so what follows it is never reached or is a second way out;
#   * any of the three where an `exit` ends a subshell and not the gate.
# A shape it cannot read is refused too, and so never passed over.
#
# The conditions read are the ones written where the end is: a cause kept in a
# variable first, a part of a script left out by an `if` with no end in it, and
# what a program the gate starts leaves out are not seen here.
# `a-gate-ends-early-in-one-of-two-ways` in the self-test holds it.
GATE_ENDS = ("sce_gate_judged", "sce_gate_skip", "sce_gate_requires_tool")
SOURCES_GATE_LIBRARY = re.compile(r"^\s*(?:source|\.)\s.*/lib\.sh\"?\s*$", re.M)
_HEREDOC = re.compile(r"<<(-?)[ \t]*(\\?)(['\"]?)([A-Za-z_]\w*)\3")
_SHELL_OPERATOR = re.compile(r";;&|;;|;&|;|&&|\|\||\|&|\||&|\(|\)")
_HOST_ASKED = re.compile(r"\buname\b|\b(?:OSTYPE|HOSTTYPE|MACHTYPE)\b")
_TOOL_ASKED = re.compile(r"\b(?:command\s+-v|type\s+-[pP]|which|hash)\s")
_EXPANDED_NAME = re.compile(r"\$(?:\w+|.)?", re.S)
_NAME_EMPTY = re.compile(r'-([zn])\s+"?\$\{?([A-Z][A-Z0-9_]*)\b')


class UnreadShell(ValueError):
    """Shell text a reader here cannot follow to its end."""


def shell_tokens(text: str) -> list[tuple[str, int]]:
    """The words and operators of the shell text `text`, each with its line.

    Comments and here-documents are left out, and so is what a quote holds
    literally: a quoted word keeps its quote marks and the expansions inside
    them. A substitution is part of the word it stands in, its own quotes read
    the same way. Text that ends inside a quote, an expansion or a
    here-document, and a backquote, raise `UnreadShell`.
    """
    tokens: list[tuple[str, int]] = []
    word: list[str] = []
    word_line = 1
    # What is open, innermost last: `"`, `}` (a parameter), `)` (a
    # substitution, or a parenthesis inside one).
    opened: list[str] = []
    bodies: list[tuple[str, bool]] = []
    i, line, n = 0, 1, len(text)

    def keep(piece: str) -> None:
        nonlocal word_line
        if not word:
            word_line = line
        word.append(piece)

    def end_word() -> None:
        if word:
            tokens.append(("".join(word), word_line))
            word.clear()

    while i < n:
        c = text[i]
        inner = opened[-1] if opened else ""
        if c == "\\" and i + 1 < n:
            if text[i + 1] == "\n":
                line += 1
            elif inner != '"':
                keep(text[i:i + 2])
            i += 2
            continue
        if c == "`":
            raise UnreadShell(f"line {line}: a backquote")
        if text.startswith("$(", i) or (
                inner != '"' and inner != "}" and text[i:i + 2] in ("<(", ">(")):
            keep(text[i:i + 2])
            opened.append(")")
            i += 2
            continue
        if text.startswith("${", i):
            keep("${")
            opened.append("}")
            i += 2
            continue
        if inner == '"':
            if c == '"':
                keep(c)
                opened.pop()
            elif c == "$":
                name = _EXPANDED_NAME.match(text, i).group()
                if name.endswith(('"', "\\")):
                    name = "$"
                keep(name)
                i += len(name)
                line += name.count("\n")
                continue
            line += c == "\n"
            i += 1
            continue
        if c == '"':
            keep(c)
            opened.append(c)
            i += 1
            continue
        if c == "'":
            escaped = i > 0 and text[i - 1] == "$"
            end = i + 1
            while end < n and text[end] != "'":
                end += 2 if escaped and text[end] == "\\" else 1
            if end >= n:
                raise UnreadShell(f"line {line}: a quote that does not close")
            keep("''")
            line += text.count("\n", i, end)
            i = end + 1
            continue
        if inner == "}":
            if c == "}":
                opened.pop()
            keep(c)
            line += c == "\n"
            i += 1
            continue
        # Commands: the text itself, or a substitution's.
        if c == "#" and (i == 0 or text[i - 1] in " \t\n;|&()"):
            i = text.find("\n", i)
            if i < 0:
                break
            continue
        heredoc = _HEREDOC.match(text, i) if c == "<" and text[i - 1:i] != "<" else None
        if heredoc:
            bodies.append((heredoc.group(4), bool(heredoc.group(1))))
            keep("<<")
            i = heredoc.end()
            continue
        if c == "\n":
            if inner:
                keep(" ")
            else:
                end_word()
                tokens.append(("\n", line))
            line += 1
            i += 1
            for name, tabs in bodies:
                while True:
                    if i >= n:
                        raise UnreadShell(f"line {line}: no end of the "
                                          f"here-document {name}")
                    stop = text.find("\n", i)
                    stop = n if stop < 0 else stop
                    said = text[i:stop]
                    i, line = stop + 1, line + 1
                    if (said.lstrip("\t") if tabs else said) == name:
                        break
            bodies.clear()
            continue
        if inner == ")":
            if c == "(":
                opened.append(")")
            elif c == ")":
                opened.pop()
            keep(c)
            i += 1
            continue
        if c in " \t":
            end_word()
            i += 1
            continue
        if c == "&" and (text[i - 1:i] in ("<", ">") or text[i + 1:i + 2] == ">"):
            keep(c)
            i += 1
            continue
        operator = _SHELL_OPERATOR.match(text, i)
        if operator:
            end_word()
            tokens.append((operator.group(), line))
            i = operator.end()
            continue
        keep(c)
        i += 1
    if opened or bodies:
        raise UnreadShell(f"line {line}: the text ends with {opened or bodies} open")
    end_word()
    tokens.append(("\n", line))
    return tokens


def shell_commands(text: str) -> list[dict]:
    """The commands of the shell text `text`, in order, substitutions' own
    left in the words they stand in. Each says its `line` and `words`, whether
    its status is read by an `if` or a loop (`asked`) or by the operator after
    it (`then`), whether it runs in a subshell or a pipeline (`apart`), and the
    `guards` it is reached through: `(conditions, held)` pairs, where
    `conditions` are lists of words and `held` is whether they held, or None
    for the word of a `case`. An `a && b || c` before a command is read by its
    last operator alone, for each of its parts. Text whose blocks do not close
    raises `UnreadShell`."""
    commands: list[dict] = []
    frames: list[dict] = []
    parts: list[tuple[list[str], str]] = []
    words: list[str] = []
    at = 0
    in_test = in_array = False
    last = ""

    def before() -> list[tuple[list[list[str]], bool | None]]:
        return [([w for w, _ in parts], parts[-1][1] != "||")] if parts else []

    def end_command(operator: str) -> None:
        nonlocal words
        if words:
            commands.append({
                "line": at, "words": words, "then": operator,
                "first": not parts,
                "asked": any(f["asking"] for f in frames),
                "apart": (any(f["kind"] == "(" for f in frames)
                          or operator in ("|", "|&", "&")
                          or any(op in ("|", "|&") for _, op in parts[-1:])),
                "guards": [g for f in frames for g in f["guards"]] + before()})
            parts.append((words, operator))
            words = []

    def end_statement() -> None:
        end_command("")
        if frames and frames[-1]["asking"]:
            frames[-1]["asked_of"].extend(w for w, _ in parts)
        parts.clear()

    def open_frame(kind: str, asking: bool = False) -> None:
        nonlocal words
        frames.append({"kind": kind, "asking": asking, "asked_of": [],
                       "guards": before(), "parts": list(parts)})
        parts.clear()
        words = []

    def close_frame(*kinds: str) -> None:
        nonlocal words
        end_statement()
        if not frames or frames[-1]["kind"] not in kinds:
            raise UnreadShell(f"line {line}: a {kinds[0]!r} that does not close here")
        parts[:] = frames.pop()["parts"]
        words = ["()"]

    for text_, line in shell_tokens(text):
        after, last = last, text_ if text_ != "\n" else last
        if in_array:
            in_array = text_ != ")"
            continue
        if in_test:
            if text_ in ("&&", "||"):
                parts.append((words, text_))
                words = []
            elif text_ != "\n":
                words.append(text_)
                in_test = text_ != "]]"
            continue
        fresh = all(w == "!" for w in words)
        top = frames[-1] if frames else {"kind": "", "asking": False}
        if text_ == "\n":
            if words or not parts:
                end_statement()
        elif text_ in (";", ";;", ";&", ";;&"):
            end_statement()
        elif text_ == "&":
            end_command(text_)
            end_statement()
        elif text_ in ("&&", "||", "|", "|&"):
            end_command(text_)
        elif text_ == "(":
            if top["kind"] == "case" and after in ("in", ";;", ";&", ";;&"):
                pass  # it opens a pattern
            elif fresh:
                open_frame("(")
            elif words[-1].endswith("="):
                in_array = True
        elif text_ == ")":
            if top["kind"] == "(" and not (after == "(" and words):
                close_frame("(")
            else:
                # The end of a `case` pattern, or of a function's `name()`.
                parts.clear()
                words = []
        elif not fresh:
            if text_ == "in" and top["kind"] == "case" and top["asking"]:
                top["guards"].append(([words], None))
                top["asking"] = False
                words = []
            else:
                words.append(text_)
        elif text_ in ("if", "while", "until"):
            open_frame(text_, asking=True)
        elif text_ == "case":
            open_frame(text_, asking=True)
        elif text_ in ("for", "select"):
            open_frame("for", asking=True)
        elif text_ == "{":
            open_frame("{")
        elif text_ in ("then", "do"):
            end_statement()
            if not top["asking"]:
                raise UnreadShell(f"line {line}: a {text_!r} with nothing asked")
            if top["kind"] != "for":
                top["guards"].append((top["asked_of"], top["kind"] != "until"))
            top["asking"], top["asked_of"] = False, []
        elif text_ in ("elif", "else"):
            end_statement()
            if top["kind"] != "if" or top["asking"]:
                raise UnreadShell(f"line {line}: an {text_!r} outside an if")
            top["guards"][-1] = (top["guards"][-1][0], False)
            top["asking"] = text_ == "elif"
        elif text_ == "fi":
            close_frame("if")
        elif text_ == "done":
            close_frame("while", "until", "for")
        elif text_ == "esac":
            close_frame("case")
        elif text_ == "}":
            close_frame("{")
        else:
            if not words:
                at = line
            words.append(text_)
            in_test = text_ == "[["
    if frames or in_test or in_array:
        raise UnreadShell("the text ends inside "
                          + repr([f["kind"] for f in frames] or "a test or a list"))
    return commands


def outside_cause(guards, own: set[str] | None) -> str:
    """The cause outside the tree by which a command reached through `guards`
    (`shell_commands`) runs, in words, or "" when none is written there. `own`
    names the variables the script sets itself, and None asks after no
    variable."""
    for conditions, held in guards:
        for words in conditions:
            text = " ".join(words) + " "
            true = None if held is None else held != bool(words.count("!") % 2)
            if _HOST_ASKED.search(text):
                return "of the host it runs on"
            if true is False and _TOOL_ASKED.search(text):
                return "a tool is not here"
            for test, name in _NAME_EMPTY.findall(text):
                if own is not None and name not in own and true is (test == "z"):
                    return f"{name} is not set"
    return ""


def gate_end_failures(where: str, text: str) -> list[str]:
    """What the ends of the gate script `where`, whose text is `text`, get
    wrong ("A gate that ends early says which of two ends it is"), each a
    sentence that names its line."""
    try:
        commands = shell_commands(text)
    except UnreadShell as unread:
        return [f"{where}: {unread}: how the script ends cannot be read"]
    own = {name for name, value in re.findall(
        r"^\s*(?:export |local |readonly |declare (?:-\w+ )*)?([A-Z][A-Z0-9_]*)="
        r"(.*)$", text, re.M) if f"${{{name}" not in value}
    failures = []
    for command in commands:
        words = [w for w in command["words"] if w != "!"]
        while words and re.match(r"[A-Za-z_]\w*=", words[0]):
            words = words[1:]
        said = f"{where}:{command['line']}"
        for word in command["words"]:
            hidden = [end for end in GATE_ENDS
                      if re.search(rf"[(;|&\s]{end}\b", word)]
            failures.extend(f"{said}: {end} inside a substitution ends that and "
                            f"not the gate" for end in hidden)
        if not words:
            continue
        name, args = words[0], words[1:]
        if name == "exit":
            if not args or not re.fullmatch(r"0*[1-9]\d*", args[0]):
                failures.append(
                    f"{said}: `{' '.join(words)}` says neither end of a gate: "
                    f"sce_gate_judged for what the tree answers, sce_gate_skip "
                    f"for what this machine or this run cannot judge")
        elif name in GATE_ENDS and command["apart"]:
            failures.append(f"{said}: {name} in a subshell or a pipeline ends "
                            f"that and not the gate")
        elif name == "sce_gate_requires_tool":
            if command["asked"] or command["then"] or not command["first"] \
                    or "!" in command["words"]:
                failures.append(f"{said}: sce_gate_requires_tool ends the gate "
                                f"itself, so it is a statement of its own and "
                                f"its status decides nothing")
        elif name == "sce_gate_judged" or (
                name == "return" and args[:1] in ([], ["0"])):
            cause = outside_cause(command["guards"],
                                  own if name == "sce_gate_judged" else None)
            if cause:
                failures.append(f"{said}: `{name}` is reached because {cause}, "
                                f"which is no answer about the tree: that end is "
                                f"sce_gate_skip")
    return failures


def scripts_with_gate_ends(repo_root: Path) -> list[str]:
    """The scripts `gate_end_failures` reads: every one beside the gate library
    and every other tracked one that sources it. The library's own ends are
    the functions' and are not read."""
    library = "scripts/gates/lib.sh"
    return [path for path in tracked_paths(repo_root, "scripts/*.sh")
            if path != library
            and (path.startswith("scripts/gates/") or SOURCES_GATE_LIBRARY.search(
                (repo_root / path).read_text(encoding="utf-8")))]


def container_placement(order, table=None) -> list[tuple[str, str, str]]:
    """Where each gate of a run in `order` runs (`container_placement` in
    gate_table.py, which the runner asks)."""
    return gate_table.container_placement(order, GATES if table is None else table)


def hosted_only(repo_root: Path, selected) -> list[str]:
    """The gates of `selected` a full fleet run leaves to hosted CI, in order."""
    return run_order(set(selected)
                     - drop_hosted_only(selected, fleet_platforms(repo_root)))


def ci_owed(repo_root: Path, changed: list[str]) -> list[str]:
    """The gates this change reaches that only CI will run.

    A push that silently stops running four gates is how a lane stays red for
    eight pushes without anybody noticing — measured on this repository. The
    hook prints this list so the delegation is stated at the moment it
    happens, in the same terminal, naming the workflow that now owns each
    verdict.

    ⚠ A gate is only listed when a workflow carrying it would actually START
    for this change. Reaching a gate and delegating it are two different
    claims, and until 2026-08-29 nothing separated them, because no workflow
    had ever declared a `paths-ignore:`. `cpp-suite.yml` then acquired one
    and this list went on promising a `cpp-suite` verdict for a docs-only
    push that CI had just been told to skip — a promise nobody could see
    break, since the whole purpose of the line is to be the last word before
    the push. `drop_ci_only` already names what that would be: "a gate
    excluded from the push and absent from CI is a gate that was deleted."
    The exclusion is per-change, so the check has to be too.

    Reported rather than silently dropped is deliberate: `ci_unowed` below
    hands the hook the gates a change reaches that NEITHER side will run, so
    a deny-list that quietly removes coverage is visible at the same moment
    in the same terminal rather than inferred later from a lane that stopped
    reporting.

    "Only CI" is whatever the push left out, every reached `ci_only` gate,
    and it is the same for every push: on an update to main it is the list
    of what hosted CI audits after landing. Derived from the selection
    rather than from the field, so the notice cannot name a gate the push ran.
    """
    return run_order({s for s in left_out(repo_root, changed)
                      if any(workflow_starts_for(repo_root, wf, changed)
                             for wf in GATES[s].get("workflows", []))})


def ci_unowed(repo_root: Path, changed: list[str]) -> list[str]:
    """Gates this change reaches that the push left out and NO workflow starts for.

    The residue of `ci_owed`, and the reason a deny-list cannot remove
    coverage in silence. A gate here is run by neither the push nor CI, so
    the change is going out unjudged by it. That is sometimes exactly right
    — a README cannot break a C++ ctest suite — and the point is that it is
    said out loud rather than discovered when a lane has been quiet for
    eight pushes.
    """
    return run_order({s for s in left_out(repo_root, changed)
                      if not any(workflow_starts_for(repo_root, wf, changed)
                                 for wf in GATES[s].get("workflows", []))})


def left_out(repo_root: Path, changed: list[str]) -> set[str]:
    """The gates this change reaches that no push runs: its `ci_only` ones."""
    return left_to_ci(triggered(repo_root, changed)[0])


def drop_ci_only(selected) -> set[str]:
    """Remove the gates no push runs. What a removed one depends on is run for
    the gates that are left, and not for it (`settle`).

    Every push comes here, an update to main included: the landing queue's
    judgment is the set that fits `PUSH_BUDGET_S`, by the owner's decision of
    2026-11-25 ("What `ci_only` means" above GATES), and hosted CI audits
    the rest after landing.

    The hook mirrors CI for every other gate, and that symmetry is worth
    stating before breaking it: a check that runs in both places can be
    verified before pushing, which is the property the runner's toolchain pin
    exists to protect.

    `ci_only` buys back the two things a push cannot afford.

    The first is a cost unbounded by anything the developer chose.
    `mutation-rounds` measured 877s on the first push whose change set
    reached its casefiles, against 4s on a push that reached none, and there
    is no value of `cost_s` that is honest about both.

    The second is simply not fitting in `PUSH_BUDGET_S`. The set is derived,
    not curated: take the most expensive gate still local until the rest fit
    the ceiling. That produced `embed-vendor`, `workspace-tests`,
    `regen-reproduces` and `cpp-suite`, in that order, and left 280s. Greedy
    by cost is the honest reading of a budget — it moves the fewest gates,
    and it does not let "this one feels important" quietly raise the ceiling
    for everything else. Each moved gate states its own trade in its entry;
    `workspace-tests` has the sharpest one and says so.

    The trade recorded here is the owner's: a red arrives one round later
    (for an update to main, after landing, repaid by a commit of its own),
    and the push stays a length somebody will keep paying. What makes that
    survivable is that every gate here has a CI workflow that runs it —
    `every_ci_only_gate_has_a_workflow` refuses one that does not, because a
    gate excluded from the push and absent from CI is a gate that was
    deleted.

    Applied at the end so it covers the full-run path too. Rule 1 hands back
    every gate for an unclassified path, and a gate excluded from the hook has
    to be excluded there as well or the exclusion holds only while the paths
    are understood — which is the one case it would matter least.
    """
    return {slug for slug in selected if not GATES[slug].get("ci_only")}


def tracked_tree_is_head(repo_root: Path) -> bool:
    """Whether every tracked file holds what HEAD holds.

    A kept verdict's key is made of the working tree's content, and a gate
    may judge HEAD instead (`regen-reproduces` regenerates in a worktree of
    it). The two are the same tree only when the working tree is HEAD's, so a
    plan made over any other keeps no verdict. The push hook already refuses
    such a tree; this is what makes a set run by hand just as safe. Anything
    git cannot answer counts as a difference.
    """
    try:
        done = subprocess.run(["git", "diff", "--quiet", "HEAD", "--"],
                              cwd=repo_root, stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL, check=False)
    except OSError:
        return False
    return done.returncode == 0


# What `bash scripts/gate --unit <slug>` reads before and around the gate's own
# script, read off `bx-fleet check learn` on 2026-11-23 for four gates, which
# agreed on it: the runner and the library it sources, the toolchain selectors
# (Rust's pin, Go's module for its release, the mesh transports' revision the
# library reads), the gate table's reader, and `.cargo/`, whose configuration every cargo run
# reads. Read again on 2026-11-24 with bx 340e9f9e, which traces listings:
# seven gates agreed that every unit also lists the root (`./`) and
# `tools/git-hooks/`. bx's trace refuses a unit that reads a file or lists a
# directory outside its inputs, so a runner that starts reading another fails
# the unit ("could not measure"), never passes it.
#
# The runner read this file then, and lists `tools/git-hooks/` and the root
# because it ran it with its directory, or the working one, first on
# `sys.path`. It reads `gate_table.py` instead since 2026-11-25, as
# `python3 -I`, which lists neither, and `unit_inputs` adds the entries of
# the gates a unit runs ("One file per gate" in gate_table.py);
# `a-gate-run-reads-its-own-entries` holds that reading. The root stays: what
# else in the runner lists it was never traced apart from Python.
RUNNER_INPUTS = (
    "./",
    "scripts/gate",
    "scripts/gates/lib.sh",
    "scripts/lib/rust_toolchains.sh",
    "scripts/lib/go_toolchain.sh",
    # What the gate library sources when a gate calls for it: the build's
    # parallelism, the generator, the HTTP fixture, the emscripten Rust and
    # the Swift pin. `bx --checks prepush --learn genmc-queue` (2026-11-24)
    # read the first and no input named it;
    # `every-library-the-runner-sources-is-a-runner-input` holds the list.
    "scripts/lib/sce_build_jobs.sh",
    "scripts/lib/sce_codegen.sh",
    "scripts/lib/sce_http_endpoint.sh",
    "scripts/lib/wasm_rust.sh",
    "scripts/lib/swift_pin.sh",
    # What the gate library sources for every gate: the mapping that keeps
    # Cargo's home out of what a Rust build writes, and the flag that makes
    # every rustc warning an error.
    "scripts/lib/reproducible_paths.sh",
    "scripts/lib/rust_warnings.sh",
    # What the runner and the gate library source for every gate: the tag that
    # marks a kept directory as a cache.
    "scripts/lib/cachedir_tag.sh",
    # What the runner says of how a red gate ended (its status, a signal, the
    # build it was running).
    "scripts/lib/gate_end.sh",
    # What the gate library runs around every suite a gate runs, and when one
    # fails, to name the smallest command that reproduces it
    # (`sce_gate_tested`), and the reading of a ctest tree it asks then.
    "scripts/lib/repro.py",
    "scripts/lib/ctest_shards.py",
    "scripts/install_mesh_transports.sh",
    "tools/git-hooks/gate_table.py",
    "rust-toolchain.toml",
    "backends/go/forge-runtime/go.mod",
    ".cargo/**",
)

def gate_inputs(slug, table=None, triggers=None, reads=None):
    """What `slug`'s OWN script reads, as its key names it (`gate_inputs` in
    gate_table.py)."""
    return gate_table.gate_inputs(slug, GATES if table is None else table,
                                  triggers, reads)


def unit_inputs(closure, table=None, triggers=None, reads=None):
    """The input patterns of a unit that runs every gate in `closure`.

    `None`, the whole tracked tree, as soon as one of them reads the whole
    tree: a key narrower than what the unit reads would let a pass outlive
    a change to the part left out. Otherwise the union of their patterns
    (`gate_inputs`, with `triggers` and `reads` for a gate keyed on its
    triggers), of `RUNNER_INPUTS`, and of each gate's script and entry,
    sorted so that one closure always yields one key. A gate in an image adds
    the image's build context (`image_context`), whose digest is the address
    of the image the gate runs in, and `GATE_IMAGE_INPUTS`, which the runner
    checks that image with.
    """
    table = GATES if table is None else table
    patterns: set[str] = set(RUNNER_INPUTS)
    for slug in closure:
        own = gate_inputs(slug, table, triggers, reads)
        if own is None:
            return None
        patterns.update(own)
        patterns.add(f"scripts/gates/{slug}.sh")
        patterns.add(gate_table.entry_input(slug))
        if table[slug].get("container"):
            patterns.add(trigger_globs.image_context(table[slug]["container"]))
            patterns.update(GATE_IMAGE_INPUTS)
    return sorted(patterns)


# The tracer `a-gate-run-reads-its-own-entries` runs a question of the runner
# under: `gate_table.py` as `python3 -I` starts it (no directory first on
# `sys.path`; `runpy` adds none for a file), with Python's audit hook
# writing every file the run opened and every directory it listed, one a line,
# to the file its first argument names.
RUN_TRACER = r"""
import os, runpy, sys
log, target = sys.argv[1], sys.argv[2]
sys.argv = [target] + sys.argv[3:]
seen, live = [], [True]
def hook(event, args):
    if not live[0]:
        return
    if event == "open" and isinstance(args[0], (str, bytes)):
        seen.append("open " + os.path.abspath(os.fsdecode(args[0])))
    elif event in ("os.listdir", "os.scandir"):
        path = args[0] if args and args[0] is not None else "."
        if isinstance(path, (str, bytes)):
            seen.append("list " + os.path.abspath(os.fsdecode(path)))
sys.addaudithook(hook)
code = 0
try:
    runpy.run_path(target, run_name="__main__")
except SystemExit as exc:
    code = exc.code if isinstance(exc.code, int) else 1
live[0] = False
with open(log, "w", encoding="utf-8") as out:
    out.write("\n".join(seen))
sys.exit(code)
"""


def traced_run_reads(question: list[str]) -> tuple[int, list[tuple[str, str]]]:
    """The status of `gate_table.py <question>` and what its run read of this
    checkout: `(kind, path)`, `kind` "open" or "list", the path relative to
    the checkout `gate_table.py` belongs to."""
    return traced_reads(gate_table.HERE.parent.parent,
                        gate_table.HERE / "gate_table.py", question)


def traced_reads(root: Path, program: Path,
                 args: list[str]) -> tuple[int, list[tuple[str, str]]]:
    """The status of the Python program `program` run with `args` from
    `root` under `RUN_TRACER`, and what the run read of `root`: `(kind,
    path)`, `kind` "open" or "list", the path relative to `root` ("." for
    `root` itself)."""
    import tempfile

    root = root.resolve()
    with tempfile.TemporaryDirectory() as scratch:
        log = Path(scratch) / "reads"
        done = subprocess.run(
            [sys.executable, "-I", "-c", RUN_TRACER, str(log), str(program),
             *args],
            cwd=root, capture_output=True, text=True, check=False)
        lines = log.read_text(encoding="utf-8").splitlines() \
            if log.is_file() else []
    reads = []
    for line in lines:
        kind, _, path = line.partition(" ")
        full = Path(path)
        if full == root or root in full.parents:
            reads.append((kind, full.relative_to(root).as_posix() if full != root
                          else "."))
    return done.returncode, reads


# A Python program a gate script runs by its path, and the words up to the end
# of its command.
_PYTHON_PROGRAM = re.compile(
    r"\bpython3\s+(?P<program>[^\s$\"'-][^\s$\"']*\.py)(?P<args>[^\n|;&()<>]*)")


def python_programs_in(text: str) -> list[tuple[str, list[str]]]:
    """The Python programs a shell script's `text` runs by their path, each
    with the words it hands them: `(program, args)`, the program as the script
    spells it. Whole-line comments are not commands (`shell_code`). A program
    handed a word that holds a variable or a quote is left out, as is one run
    as a module (`python3 -m`): what it would run with is not in the text."""
    programs = []
    for found in _PYTHON_PROGRAM.finditer(shell_code(text)):
        args = found.group("args").split()
        if not any("$" in a or '"' in a or "'" in a for a in args):
            programs.append((found.group("program"), args))
    return programs


def unit_read_failures(repo_root: Path, table=None) -> list[str]:
    """What `a-gate-run-reads-its-own-entries` refuses, for the gates of
    `table` it picks by what they declare: one alone, one with a dependency,
    one in an image, one in shards, the first whose unit is narrowed, and the
    first keyed on its triggers, whose run derives nothing of them.

    Each question the runner asks of a unit's gates (`order`, `placement`,
    `uses`, `shard-env` for a gate in shards) is run under `RUN_TRACER`, and its
    reads are held to three things: of `tools/git-hooks/` it opens
    `gate_table.py` and the entries of the gates the unit runs, it lists no
    directory of the checkout, and every file it
    opens is among the inputs the plan gives the unit (`unit_inputs`) when
    those are narrowed. A run that opened neither `gate_table.py` nor its
    gate's entry traced nothing, and is refused as a reading that did not
    happen.
    """
    table = GATES if table is None else table
    triggers = gate_triggers(repo_root)
    reads = gate_reads(repo_root)

    def first(wanted):
        return next((s for s in sorted(table) if wanted(s, table[s])), None)

    picks = {
        "a gate alone": first(lambda s, e: not e.get("deps")
                              and not e.get("container")),
        "a gate with a dependency": first(lambda s, e: bool(e.get("deps"))
                                          and not e.get("container")),
        "a gate in an image": first(lambda s, e: bool(e.get("container"))),
        "a gate in shards": first(lambda s, e: bool(e.get("shard_env"))),
        "a narrowed gate": first(lambda s, e: unit_inputs(
            {s} | transitive_deps(s, table), table, triggers, reads) is not None),
        "a gate keyed on its triggers": first(
            lambda s, e: e.get("inputs") == INPUTS_ARE_TRIGGERS),
    }
    failures = [f"no {what} in the table to trace" for what in
                ("a gate alone", "a gate with a dependency")
                if picks[what] is None]
    for what, slug in picks.items():
        if slug is None:
            continue
        closure = {slug} | transitive_deps(slug, table)
        order = run_order(closure, table)
        allowed = {"tools/git-hooks/gate_table.py"} | {
            gate_table.entry_input(s) for s in closure}
        inputs = unit_inputs(closure, table, triggers, reads)
        files = [glob_to_regex(p) for p in inputs or [] if not p.endswith("/")]
        questions = [["order", slug], ["placement", *order], ["uses", slug]]
        if table[slug].get("shard_env"):
            questions.append(["shard-env", slug])
        for question in questions:
            asked = f"{what} ({slug}): gate_table.py {' '.join(question)}"
            status, seen = traced_run_reads(question)
            if status != 0:
                failures.append(f"{asked} ended {status}")
                continue
            opened = {path for kind, path in seen if kind == "open"}
            for path in sorted(path for kind, path in seen if kind == "list"):
                failures.append(f"{asked} listed {path}/, which no unit's "
                                f"inputs give and no entry read needs")
            for path in sorted(p for p in opened if p.startswith("tools/git-hooks/")
                               and p not in allowed):
                failures.append(f"{asked} opened {path}, which the verdict of "
                                f"{sorted(closure)} does not rest on")
            if inputs is not None:
                for path in sorted(p for p in opened
                                   if not any(r.match(p) for r in files)):
                    failures.append(f"{asked} opened {path}, outside the "
                                    f"inputs its unit is planned with")
            if not {"tools/git-hooks/gate_table.py",
                    gate_table.entry_input(slug)} <= opened:
                failures.append(f"{asked} was traced opening neither "
                                f"gate_table.py nor the gate's entry, so the "
                                f"trace read nothing: {sorted(opened)}")
    return failures


# A gate script that names the generator runs it: the helpers that obtain it
# (`sce_gate_codegen`, `sce_codegen_require`, `sce_codegen_path`) or the
# program itself (`sce-codegen`).
NAMES_THE_GENERATOR = re.compile(r"sce[-_]codegen|sce_gate_codegen")


def generator_builds(repo_root: Path) -> set[str]:
    """The shared builds (`BUILT_INPUTS`) that compile the generator crate,
    whose build script embeds the schemas a run of the generator reads."""
    return {name for name, (_, crates, _) in BUILT_INPUTS.items()
            if "sce-build" in cargo_build_closure(repo_root, crates)}


def runs_the_generator(repo_root: Path, slug: str, table=None,
                       built=None) -> bool:
    """Whether a unit of `slug` builds or runs the generator: a gate the unit
    runs, `slug` or one it depends on, names a build that compiles the
    generator crate (`built`, `generator_builds`, which a caller that asks for
    many gates computes once), or has a script that names the generator
    (`NAMES_THE_GENERATOR`)."""
    table = GATES if table is None else table
    built = generator_builds(repo_root) if built is None else built
    for gate in sorted({slug} | transitive_deps(slug, table)):
        if any(b in built for b in table[gate].get("builds") or []):
            return True
        script = gate_script(repo_root, gate)
        if script.is_file() and NAMES_THE_GENERATOR.search(gate_script_code(script)):
            return True
    return False


def generator_schema_failures(repo_root: Path, table=None, triggers=None,
                              reads=None) -> list[str]:
    """What `a-gate-that-runs-the-generator-is-keyed-on-the-schemas-a-run-reads`
    refuses of `table`: a gate whose unit builds or runs the generator
    (`runs_the_generator`) and is planned with inputs (`unit_inputs`, with
    `triggers` and `reads` for a gate keyed on its triggers) that hold no
    pattern for one of the schemas a run reads
    (`generator_run_time_schemas`). A unit keyed on the whole tree holds them.

    The build script of the generator crate embeds each schema, and a run of
    the generator in a checkout of its sources validates each document against
    the files themselves, so a unit that does either reads them: see "What a
    build reads" in trigger_globs.py.
    """
    table = GATES if table is None else table
    schemas = generator_run_time_schemas(repo_root)
    built = generator_builds(repo_root)
    failures = []
    for slug in sorted(table):
        if not runs_the_generator(repo_root, slug, table, built):
            continue
        inputs = unit_inputs({slug} | transitive_deps(slug, table), table,
                             triggers, reads)
        if inputs is None:
            continue
        files = [glob_to_regex(p) for p in inputs if not p.endswith("/")]
        for schema in schemas:
            if not any(r.match(schema) for r in files):
                failures.append(
                    f"a unit of {slug} builds or runs the generator, which "
                    f"reads {schema}, and the unit's inputs hold no pattern "
                    f"for it: bx reads its run in a copy of them as no verdict "
                    f"and runs it again in the whole tree. A gate keyed on its "
                    f"triggers that names a build of the generator crate, or "
                    f"depends on a gate that does, is given it (`built_inputs`); "
                    f"a gate keyed on a list names it there")
    return failures


def searched_outside(repo_root: Path, inputs, text: str):
    """The tracked paths the searches in a shell script's `text` can open
    that the input patterns `inputs` leave out, sorted; `None` when a search
    is there and cannot be read (`searched_pathspecs_in`).

    Which paths a pathspec names is asked of git itself (`tracked_paths`),
    as `tracked_matching` asks it for a sweep: no rule between git's pattern
    dialect and an input pattern's stands between the search and the answer,
    so this does not repeat the translation the key is derived by
    (`pathspec_pattern`). A listing (`<dir>/`) gives no file.
    """
    searches = searched_pathspecs_in(text)
    if searches is None:
        return None
    files = [glob_to_regex(p) for p in inputs if not p.endswith("/")]
    return sorted({path for pathspecs in searches
                   for path in tracked_paths(repo_root, *pathspecs)
                   if not any(r.match(path) for r in files)})


def script_read_failures(repo_root: Path, table=None, triggers=None,
                         reads=None) -> list[str]:
    """What `a-narrowed-gate's-inputs-cover-what-its-script-searches` refuses
    of `table`, for each gate whose unit is planned with inputs
    (`unit_inputs`, with `triggers` and `reads`):
      * a search of the tracked tree in its script, in the script it names in
        `searched_by`, or in a library either sources, that cannot be read or
        that can open a tracked path the inputs leave out
        (`searched_outside`). bx runs the unit in a repository of its inputs
        alone, where the search would pass over a file the checkout holds;
      * for a gate keyed on its reads (`INPUTS_ARE_READS`), a tracked file
        its script names as a value (`script_read_paths`, the reader
        `script-read-coverage` holds a trigger to) that the inputs leave out.
    And of a gate keyed on its reads: an entry that names nothing to derive
    them from (`READS_DERIVED_FROM`), and of any gate that names something, a
    derivation that could not be read, which keys the unit on the whole tree
    while its entry says otherwise.

    See "What a gate's own script reads" and "What a gate's program says it
    reads" in trigger_globs.py.
    """
    table = GATES if table is None else table
    tracked = set(tracked_paths(repo_root))
    failures = []
    for slug in sorted(table):
        spec = table[slug]
        on_reads = spec.get("inputs") == INPUTS_ARE_READS
        sources = [spec[name] for name in READS_DERIVED_FROM if spec.get(name)]
        named = spec.get("searched_by")
        if on_reads and not sources:
            failures.append(
                f"{slug} is keyed on its reads and names nothing they are "
                f"derived from ({', '.join(sorted(READS_DERIVED_FROM))})")
            continue
        if gate_inputs(slug, table, triggers, reads) is None:
            if sources and spec.get("inputs") is not None:
                failures.append(
                    f"{slug} names {', '.join(sources)} for what its run reads "
                    f"and that could not be derived, so the unit is keyed on "
                    f"the whole tree while its entry says otherwise. A script "
                    f"is read when it searches, each pathspec a single-quoted "
                    f"word after `--`; a program when it loads and its "
                    f"`reads()` names literal paths; the cargo commands of a "
                    f"script when each names its crate by a literal `-p` or "
                    f"`--manifest-path`, or names `--workspace`, and one of "
                    f"them loads the workspace. "
                    f"Repair it, or declare `inputs: None`")
            continue
        inputs = unit_inputs({slug} | transitive_deps(slug, table), table,
                             triggers, reads)
        if inputs is None:
            continue
        files = [glob_to_regex(p) for p in inputs if not p.endswith("/")]
        for script in dict.fromkeys(
                [f"scripts/gates/{slug}.sh"] + ([named] if named else [])):
            text = script_with_sources(repo_root, script, tracked)
            if text is None:
                if script == named:
                    failures.append(f"{slug} names {named} in `searched_by` "
                                    f"and it could not be read")
                continue
            outside = searched_outside(repo_root, inputs, text)
            if outside is None:
                failures.append(
                    f"{slug} is planned with inputs and {script} searches the "
                    f"tracked tree with pathspecs that cannot be read from "
                    f"its text, so nothing says the inputs hold what the "
                    f"search opens; declare `inputs: None`")
            elif outside:
                failures.append(
                    f"{slug} is planned with inputs and the search in {script} "
                    f"can open {outside[0]} ({len(outside)} such path(s)), "
                    f"which no input pattern gives: in the copy bx runs the "
                    f"unit in, the search passes over a file the checkout "
                    f"holds")
            if on_reads:
                quoted, bare = script_read_paths(
                    script_code(repo_root / script), tracked)
                for path in sorted(quoted | bare):
                    if not any(r.match(path) for r in files):
                        failures.append(
                            f"{slug} is keyed on its reads and {script} names "
                            f"{path} as a value, which no input pattern gives")
    return failures


def cargo_read_failures(repo_root: Path, table=None, triggers=None,
                        reads=None, texts=None) -> list[str]:
    """What `a-narrowed-gate's-key-holds-what-its-cargo-commands-read` refuses
    of `table`, for each gate whose unit is planned with inputs
    (`unit_inputs`, with `triggers` and `reads`):
      * a cargo command in its script, or in a library the script sources,
        whose crate the text does not say;
      * a tracked file a cargo command of it reads that changes what the
        command answers (`cargo_command_reads_in`) and that no input pattern
        of the unit gives. For a gate keyed on its triggers it is held to
        what the unit is given without the gates' derived reads, since such a
        file in the key alone would leave the gate unselected by an edit
        of it;
      * a file, or the listing of a directory, that cargo reads for a command
        beside those (`cargo_command_loads_in`: the load of the workspace,
        and a crate whose build script it runs), that no input pattern of the
        unit gives (`reads_left_out`).
    bx runs such a unit in a copy of its inputs, where cargo finds no such
    file, and reads the run as not measured, so the gate's pass is not kept
    and the unit runs again in the whole tree.

    `texts` gives the text of a gate's script by its slug, in place of
    `scripts/gates/<slug>.sh`, for a table of gates that have none.

    See "What a gate's cargo commands read" in trigger_globs.py.
    """
    table = GATES if table is None else table
    listed = tracked_paths(repo_root)
    tracked = set(listed)
    failures = []
    for slug in sorted(table):
        if gate_inputs(slug, table, triggers, reads) is None:
            continue
        inputs = unit_inputs({slug} | transitive_deps(slug, table), table,
                             triggers, reads)
        if inputs is None:
            continue
        script = f"scripts/gates/{slug}.sh"
        text = (texts or {}).get(slug)
        if text is None:
            text = script_with_sources(repo_root, script, tracked)
        if text is None:
            continue
        derived = cargo_command_reads_in(repo_root, text)
        if derived is None:
            failures.append(
                f"{slug} is planned with inputs and {script} runs a cargo "
                f"command whose crate cannot be read from its text, so nothing "
                f"says the inputs hold what it reads; name the crate with a "
                f"literal `-p` or `--manifest-path`, or every member with "
                f"`--workspace`, or declare `inputs: None`")
            continue
        beside = reads_left_out(
            inputs, cargo_command_loads_in(repo_root, text) or [], listed)
        if beside:
            failures.append(
                f"{slug} is planned with inputs and cargo, to load what a "
                f"command of {script} builds, reads {beside[0]} ({len(beside)} "
                f"such file(s) and listing(s): {', '.join(beside[:6])}), which "
                f"no input pattern gives: in the copy bx runs the unit in cargo "
                f"does not find it, so the run is no verdict and runs again in "
                f"the whole tree. An edit of it changes no answer, so it is no "
                f"trigger: name {script} in the entry's `cargo_run_by`, which "
                f"joins it to the key of a gate keyed on its triggers or its "
                f"reads; a declared list names it itself")
        if table[slug].get("inputs") == INPUTS_ARE_TRIGGERS:
            closure = {slug} | transitive_deps(slug, table)
            inputs = unit_inputs(closure, table, triggers,
                                 {s: [] for s in closure}) or inputs
        files = [glob_to_regex(p) for p in inputs if not p.endswith("/")]
        missing: list[str] = []
        for pattern in derived:
            wanted = glob_to_regex(pattern)
            missing.extend(path for path in listed if wanted.match(path)
                           and not any(r.match(path) for r in files))
        missing = sorted(dict.fromkeys(missing))
        if missing:
            failures.append(
                f"{slug} is planned with inputs and a cargo command of {script} "
                f"reads {missing[0]} ({len(missing)} such path(s): "
                f"{', '.join(missing[:4])}), which no input pattern gives: in the "
                f"copy bx runs the unit in the command reads without it, and an "
                f"edit of it changes what the command answers; add it to the "
                f"gate's trigger (its workflow's `paths:`, or `extra`)")
    return failures


def document_read_failures(repo_root: Path, table=None, triggers=None,
                           texts=None) -> list[str]:
    """What `a-document-a-judged-gate-reads-selects-it` refuses: a tracked
    document under `docs/` (`docs/**/*.md`, which INERT holds inert when no
    trigger names it) that a gate a landing judges reads, and that the gate's
    trigger does not select. Read are the documents its script names as a
    value (`script_read_paths`, over the code of the script and of what it
    sources, its whole-line comments left out, as `script_code` leaves them) and the
    ones its cargo commands compile in or open (`cargo_command_reads_in`).
    `table` (`GATES`), `triggers` (each slug's trigger globs,
    `gate_triggers`) and `texts` (a script's text by slug, in place of
    `scripts/gates/<slug>.sh`) default to the tree's."""
    table = GATES if table is None else table
    tracked = set(tracked_paths(repo_root))
    documents = {p for p in tracked if p.startswith("docs/") and p.endswith(".md")}
    judged = sorted(s for s in table if not table[s].get("ci_only"))
    triggers = gate_triggers(repo_root, judged) if triggers is None else triggers
    failures = []
    for slug in judged:
        text = (texts or {}).get(slug)
        if text is None:
            text = script_with_sources(repo_root, f"scripts/gates/{slug}.sh",
                                       tracked)
        if text is None:
            continue
        code = "\n".join(line for line in text.splitlines()
                         if not line.lstrip().startswith("#"))
        quoted, bare = script_read_paths(code, tracked)
        read = (quoted | bare) & documents
        for pattern in cargo_command_reads_in(repo_root, text) or []:
            wanted = glob_to_regex(pattern)
            read |= {p for p in documents if wanted.match(p)}
        selects = [glob_to_regex(g) for g in triggers.get(slug, [])]
        unselected = sorted(p for p in read
                            if not any(r.match(p) for r in selects))
        if unselected:
            failures.append(
                f"{slug} reads {', '.join(unselected)}, which its trigger does "
                f"not select: an edit of it is inert (`docs/**/*.md` in INERT) "
                f"and changes what {slug} answers; add it to the gate's "
                f"trigger")
    return failures


def head_commit(repo_root: Path):
    """The full id of the commit HEAD names, or None when git cannot say."""
    try:
        done = subprocess.run(["git", "rev-parse", "--verify", "HEAD^{commit}"],
                              cwd=repo_root, capture_output=True, text=True,
                              check=False)
    except OSError:
        return None
    commit = done.stdout.strip()
    return commit if done.returncode == 0 and COMMIT_ID.match(commit) else None


# ── A plan names commits, never refs ──────────────────────────────
#
# A range reaches the plan as its caller names it, `origin/main..HEAD` as
# readily as two ids, and what a unit carries (`--change-set`) is the ids those
# names have where the plan is made. A name in a unit's argv is wrong twice.
# The copy a unit runs in has the history and not the refs, so the unit ends 3
# on every machine: measured 2026-12-24, `formal-isolation` planned from
# `origin/main..HEAD` ended so on two machines ("origin/main is no commit this
# checkout has"), and the set waited 80 minutes for a unit that could not pass.
# And the argv is what the unit's kept pass is keyed under, so a pass kept for
# `origin/main..HEAD` would be handed back once origin/main had moved, for
# commits it never judged. The push hook names ids, so no landing was planned
# so; a plan asked for by hand was. HEAD's id (`--at`, `head_commit`) is the
# same rule, and `plan_units`, which writes both, refuses anything else.
# `a-plan-names-commits-never-refs` in the self-test holds it.


def commit_range(change: str) -> tuple[str, str]:
    """The two ends of `<base>..<tip>`, as `change` spells them.

    `ValueError` for any other shape: a missing end, a second `..`, and git's
    `A...B`, which is what B changes since it left A and so another set than
    `A..B`; `scripts/gate --plan --pre-land A..B` plans that one."""
    base, dots, tip = change.partition("..")
    if not (base and dots and tip) or tip.startswith(".") or ".." in tip:
        raise ValueError(f"a range is <base>..<tip>, got {change!r}")
    return base, tip


def plan_ranges(repo_root: Path, changes) -> tuple[str, ...]:
    """`changes`, each `<base>..<tip>` as a caller names it, with both ends as
    the full ids of the commits they name in `repo_root` now.

    `ValueError` for an end that names no commit there, with git's words for
    why, and for what is no range (`commit_range`)."""
    def git(*words):
        return subprocess.run(["git", *words], cwd=repo_root, check=False,
                              capture_output=True, text=True)

    named = []
    for change in changes:
        ends = []
        for end in commit_range(change):
            found = git("rev-parse", "--verify", "--quiet", "--end-of-options",
                        f"{end}^{{commit}}").stdout.strip()
            if not COMMIT_ID.match(found):
                why = git("cat-file", "-e", f"{end}^{{commit}}").stderr.strip()
                raise ValueError(f"{change}: {end} names no commit of this "
                                 f"checkout ({why})")
            ends.append(found)
        named.append("..".join(ends))
    return tuple(named)


# ── A gate planned as shards ──────────────────────────────────────
#
# A gate whose script runs one part of itself when a variable names `k/N`
# (`shard_env` in its entry) is planned as N units, one per part, so the parts
# run on as many machines at once (ADR 0120, D3). N is read from the workflow
# that runs the same parts as jobs (`<variable>: ${{ matrix.shard }}/N`), so
# the lane and the landing split the gate one way. A shard's unit is named
# `<slug>-shard-<k>-of-<N>` and runs `scripts/gate --shard k/N <slug>`, which
# hands the gate the variable; its kept pass is that part's, under its argv.
SHARD_UNIT = re.compile(r"^(?P<gate>.+)-shard-(?P<k>[0-9]+)-of-(?P<n>[0-9]+)$")


def shard_count(repo_root: Path, slug: str, table=None) -> int:
    """How many parts a plan runs `slug` in: 1 unless it declares
    `shard_env` and a workflow it mirrors sets that variable per shard."""
    spec = (GATES if table is None else table)[slug]
    env = spec.get("shard_env")
    if not env:
        return 1
    per_job = re.compile(r"^\s*" + re.escape(env)
                         + r":\s*\$\{\{\s*matrix\.shard\s*\}\}/([0-9]+)\s*$",
                         re.M)
    for wf in spec.get("workflows", []):
        try:
            text = (repo_root / ".github" / "workflows" / wf).read_text(
                encoding="utf-8")
        except OSError:
            continue
        found = per_job.search(text)
        if found:
            return int(found.group(1))
    return 1


def unit_gate(name: str) -> str:
    """The gate a unit of a plan runs: its name, less a shard's suffix."""
    found = SHARD_UNIT.match(name)
    return found.group("gate") if found else name


def unit_peak_gb(closure, table) -> float:
    """The memory a unit that runs the gates of `closure` asks bx for: the
    largest `peak_gb` among them, and at least `IMAGE_BUILD_PEAK_GB` when one
    runs in an image, which the unit builds where the registry holds none.

    `closure` is the gate and everything its `deps` reach, so a gate that
    runs a build inherits the build's peak: a gate of a script of 1 GiB that
    depends on `codegen-build` asks for `PEAK_GENERATOR_BUILD`
    (`a-unit-that-builds-the-generator-asks-for-its-peak`). A unit that is
    given what the build makes runs no build and asks for none: `table` is
    then the entries as that unit has them (`unit_entries` of
    gate_table.py)."""
    peak = max(table[s]["peak_gb"] for s in closure)
    if any(table[s].get("container") for s in closure):
        peak = max(peak, IMAGE_BUILD_PEAK_GB)
    return peak


def plan_units(selected, rust=None, tree_is_head=True, table=None,
               head=None, landing=False, changes=(), shards=None,
               triggers=None, reads=None) -> list[dict]:
    """The bx check units (bx RFC 0004, section 6) that verify `selected`.

    `selected` is a set the registry already chose: `select` for a change,
    every gate for `--all`, a named closure. The plan adds no selection of
    its own, which is what lets the push run the same gates whether bx
    carries them or the runner runs them in place.

    ONE UNIT PER GATE THAT NO OTHER SELECTED GATE RUNS. A unit is
    `bash scripts/gate [--rust R] [--landing] [--at <id>]
    [--change-set <base>..<tip>...] <slug>`, and the runner gives a named
    gate its dependency closure and stops at the first failure, so a
    dependency's verdict is part of every dependent's unit. A unit of its
    own would be the same build again on another machine, measuring nothing
    new.

    A UNIT THAT READS HEAD CARRIES ITS ID. When a gate the unit runs
    declares `commits: ["HEAD"]`, the argv gets `--at <head>`, so the commit
    is in the key, and the runner refuses a checkout at any other commit.
    The unit also says `commit: true`, so bx keys it by the commit and runs it
    where HEAD is that commit, its isolated copy included (bx RFC 0088, 7.1).
    The runner's refusal of a checkout at another commit ends 3, which every
    unit names as not measured (below).

    EVERY UNIT SAYS WHICH STATUS IS ITS MACHINE'S. `unmeasured_status` is
    `[UNIT_COULD_NOT_RUN]` on every unit, since every unit is the runner and
    the runner ends 3 for a machine that cannot run the gate, whatever the
    gate. bx then runs the unit on another machine, and reports it not
    measured when none is left, never as a failure.

    A UNIT THAT READS THE CHANGE SET CARRIES ITS RANGES. When a gate the unit
    runs declares `commits: ["CHANGES"]`, the argv gets `--change-set R` for
    each `<base>..<tip>` in `changes`, the ranges the push publishes, and the
    runner hands the gate the paths they change. It is not `--changed-in`,
    which selects gates: the plan has already selected, and the ranges are
    only what the gate reads. Without ranges (a plan of
    `--all`, of named gates, or of a path list) the argv carries none, and
    the gate answers for an unknown set as its script says.

    A UNIT'S VERDICT IS KEPT (`cache`) only when all of these hold:
      * the plan names the Rust release (`rust`), because every unit's argv
        then carries it and a new pinned release is a new key. Without it a
        unit runs whatever cargo its machine has on PATH, which is not in
        the key;
      * the tracked tree is HEAD's (`tree_is_head`, see
        `tracked_tree_is_head`);
      * every gate the unit runs declares `cache: True`;
      * a unit that reads HEAD has its id (`head`) to carry;
      * a unit that reads the change set has its ranges (`changes`) to carry;
      * a unit that runs a gate whose verdict outside a landing can rest on
        the machine (`kept_only_from_a_landing`) is a landing's, where a skip
        or a missing pinned tool ends 3 instead of passing.
    Each unit says `cache` either way, because the set in bx.toml keeps
    verdicts by default and a unit that is not to be kept has to say so.

    A LANDING'S UNIT SAYS SO. `landing` puts `--landing` in every unit's
    argv: the runner then counts no skip as a pass (see "Whether a gate's
    verdict may be kept"), and the flag is in the key, so a pass kept from a
    landing is never handed to a run that could have skipped, or back.

    AN ARGV NAMES COMMITS BY THEIR IDS. `ValueError` for a `head` or an end of
    a range in `changes` that is no full id ("A plan names commits, never
    refs"); `head_commit` and `plan_ranges` are what name them.

    A GATE KEYED ON ITS TRIGGERS needs `triggers` (`gate_triggers`) and, when
    it names a build, `reads` (`gate_reads`), which the caller computes once;
    see `INPUTS_ARE_TRIGGERS`.

    A GATE IN SHARDS IS N UNITS. `shards` maps a slug to its count
    (`shard_count`); a gate counted above one is a unit per part, named and
    run as "A gate planned as shards" says, its declared cost divided among
    them.

    `exclusive` is `UNIT_EXCLUSIVE` for every unit. `secs` is the declared
    cost of everything the unit runs, a first estimate that bx replaces with
    its own timings, `mem_gb` the largest `peak_gb` among them (at least
    `IMAGE_BUILD_PEAK_GB` for a unit of a gate in an image, `unit_peak_gb`), and
    `parallelism` the largest `parallelism`. `needs` and `packages` are the union of what the
    gates it runs name in theirs, sorted, and absent when there is none, as bx
    reads an absent key; `env` is the same of their `caller_env`, the
    variables of its caller bx gives the unit and keys it on.

    A UNIT IS GIVEN WHAT ITS GATE NAMES. `uses` is the actions of bx.toml the
    unit's own gate names in its entry, and a unit given one asks for the
    figures its gates have then (`unit_entries` of gate_table.py), which are
    smaller where the build of what it was given falls away.
    """
    table = GATES if table is None else table
    for name in ([head] if head is not None else []) \
            + [end for change in changes for end in commit_range(change)]:
        if not COMMIT_ID.match(name):
            raise ValueError(f"{name!r} is no full commit id, and a unit's argv "
                             f"names commits by nothing else")
    chosen = set(selected)
    run_by_another: set[str] = set()
    for slug in chosen:
        run_by_another |= transitive_deps(slug, table)
    units = []
    for slug in run_order(chosen - run_by_another, table):
        closure = {slug} | transitive_deps(slug, table)
        reads_head = any("HEAD" in table[s].get("commits", []) for s in closure)
        reads_changes = any("CHANGES" in table[s].get("commits", [])
                            for s in closure)
        figures = gate_table.unit_entries(slug, closure, table)
        can_skip = any(table[s].get("kept_only_from_a_landing") for s in closure)
        kept = (rust is not None and tree_is_head
                and all(table[s]["cache"] is True for s in closure)
                and (head is not None or not reads_head)
                and (bool(changes) or not reads_changes)
                and (landing or not can_skip))
        argv = ["bash", "scripts/gate"]
        if rust is not None:
            argv += ["--rust", rust]
        # A unit runs the gates the plan chose; the plan ran the registry's
        # self-test over the same tree, so the unit does not run it again
        # and its reads are the gates' own (see "--unit" in scripts/gate).
        argv.append("--unit")
        if landing:
            argv.append("--landing")
        if reads_head and head is not None:
            argv += ["--at", head]
        if reads_changes:
            for change in changes:
                argv += ["--change-set", change]
        count = (shards or {}).get(slug, 1)
        cost = sum(figures[s].get("cost_s") or 0 for s in closure)
        inputs = unit_inputs(closure, table, triggers, reads)
        for part in range(1, count + 1):
            name = slug if count == 1 else f"{slug}-shard-{part}-of-{count}"
            own = argv + ([] if count == 1 else ["--shard", f"{part}/{count}"])
            unit = {
                "name": name,
                "argv": own + [slug],
                "exclusive": [UNIT_EXCLUSIVE],
                "cache": kept,
                "broke": f"gate {name} FAILED: its log ends with the smallest "
                         f"command that reproduces each failure, and the whole "
                         f"gate is `scripts/gate {' '.join(own[len(argv):] + [slug])}`",
                "blind": f"gate {name} COULD NOT RUN on that machine: it "
                         f"judged nothing, for the reason its log names (a tool, "
                         f"a package or the Rust release the plan named missing "
                         f"there, or a tool that ended before it answered). "
                         f"Nothing is claimed about the tree.",
            }
            if cost > 0:
                unit["secs"] = float(cost) / count
            unit["mem_gb"] = float(unit_peak_gb(closure, figures))
            unit["parallelism"] = float(max(figures[s]["parallelism"]
                                            for s in closure))
            # What bx makes once and lays in the copy the unit runs in (bx RFC
            # 0105, 4.6): its bytes are in the unit's key.
            if table[slug].get("uses"):
                unit["uses"] = sorted(table[slug]["uses"])
            for key in UNIT_REQUIRES_KEYS:
                wanted = {item for s in closure for item in table[s].get(key, [])}
                if wanted:
                    unit[key] = sorted(wanted)
            carried = {name for s in closure
                       for name in table[s].get("caller_env", [])}
            if carried:
                unit["env"] = sorted(carried)
            # A unit that reads history, HEAD's or a range's, runs in a copy of
            # the tree at the tree's commit, with its history (bx RFC 0088 7.1,
            # `commit`); without it the copy's HEAD is a commit bx makes of the
            # files alone, with no parent, and a range's base is no commit it has.
            if (reads_head and head is not None) or (reads_changes and changes):
                unit["commit"] = True
            unit["unmeasured_status"] = [UNIT_COULD_NOT_RUN]
            if kept and inputs:
                unit["inputs"] = inputs
            units.append(unit)
    return units


def nothing_to_verify(reason: str) -> dict:
    """The one unit of a plan whose selection is empty: a known pass."""
    return {"name": NOTHING_TO_VERIFY, "result": {"exit": 0, "note": reason}}


def mapping_table() -> dict[str, dict]:
    """The table `--mapping` publishes: GATES plus what only prose knew.

    `cost_s` alone does not say whether it is a stopwatch reading. Six of
    them are not — they are paced figures — and until this key existed the
    only place that was written was a comment, so a consumer comparing its
    own timings against the table had to scrape this file's source or get
    six gates wrong. Asking the registry is the whole point of `--mapping`;
    this makes the question askable.

    The key is emitted for EVERY gate, `None` where the cost is a raw
    reading. An absent key would mean both "this cost is raw" and "the
    registry is too old to say", and a consumer cannot tell those apart —
    the same absence-as-answer shape that made the drift report advise
    lowering numbers somebody had deliberately chosen. Its value is the
    REASON rather than a flag, because `true` alone sends the reader back
    to the prose this key exists to replace.

    `image_build_peak_gb` is the memory a unit of a gate in an image asks
    for at least (`unit_peak_gb`), since it builds the image where the
    registry holds none, and `None` for a gate that runs in no image: a
    consumer that checks what a unit asks for reads the floor here rather
    than spelling the number again.
    """
    return {
        slug: dict(spec, pace_normalised=PACE_NORMALISED.get(slug),
                   image_build_peak_gb=(IMAGE_BUILD_PEAK_GB if spec.get("container")
                                        else None))
        for slug, spec in GATES.items()
    }


# ── The Rust toolchains bx.toml declares ──────────────────────────
#
# Every toolchain a gate runs is a `[platform.linux.tools.rust*]` table of
# bx.toml whose install is `scripts/install_rust.sh`: bx installs each once per
# build machine and places a unit only where the tables its command line names
# by `needed_by` are installed. No gate installs one there (the header of
# `scripts/lib/rust_toolchains.sh` says why). That makes the tables a claim
# with three halves, and each can go stale without a gate turning red: the
# release is pinned in `rust-toolchain.toml` and the nightly in
# `scripts/lib/rust_toolchains.sh`, the
# release each package builds with is its manifest's `rust-version`, and the
# units that need a table are the ones whose gates ask for it. A table a unit
# needs and does not name is a unit placed on a machine without its compiler,
# which ends "could not run"; one it names and does not need keeps that unit
# off every machine that lacks it, for nothing.
RUST_TOOLCHAIN_INSTALL = "scripts/install_rust.sh"
RUST_TOOLCHAIN_PINS = "scripts/lib/rust_toolchains.sh"
# The release is pinned once, in the file rustup reads for every cargo run in
# the checkout; `scripts/lib/rust_toolchains.sh` and the release table both
# read it from there, so the gates and the rest of the tree run one release.
RUST_TOOLCHAIN_FILE = "rust-toolchain.toml"
RUST_TOOLCHAIN_PLACE = "~/.local/rust/{version}"
# The file that pins Verus and the Rust release it runs on (docs/adr/0146, D3), and
# the judge that runs it, which a gate body names to need that release.
VERUS_MANIFEST = "sce-build/src/formal/toolchain.json"
VERUS_JUDGE = "formal proofs --manifest"
# The same file pins Kani and the dated nightly its bundle was built against
# (docs/adr/0146, D3), which one table installs as it installs Verus's release.
KANI_MANIFEST = VERUS_MANIFEST
# The judge that runs Kani (docs/adr/0170, D6), which a gate body names to need
# that nightly, and Verus's release beside it for the body of a pure seam
# (docs/adr/0170, the amendment in order step 7).
KANI_JUDGE = "formal seams --manifest"
# The one other place a release is linked: the directory of the run account's
# rustup home where rustup's proxy finds the release rust-toolchain.toml pins,
# so a cargo a run starts outside a gate unit installs nothing on its first use
# (`[platform.linux.tools.rust-rustup]` in bx.toml says why). The host is the
# one scripts/install_rust.sh installs for.
RUSTUP_PROXY_PLACE = "~/.rustup/toolchains/{version}-x86_64-unknown-linux-gnu"
# How every Rust table's install line begins: the install's own rustup home and
# cargo home, then the one script, the toolchain and the store entry.
RUST_INSTALL_HEAD = (f"RUSTUP_HOME={{scratch}}/rh CARGO_HOME={{scratch}}/ch "
                     f"bash {RUST_TOOLCHAIN_INSTALL} {{version}} {{prefix}}")
# What a rustup command that adds a toolchain or a part of one looks like. No
# gate body and not the runner runs one; the gate library alone does, for a
# hosted runner (`sce_gate_require_rust` and its siblings).
RUSTUP_INSTALLS = re.compile(
    r"\brustup\s+(?:toolchain\s+install|target\s+add|component\s+add)\b")


def bx_tool_tables(repo_root: Path) -> dict[str, dict]:
    """The `[platform.linux.tools.<name>]` tables of bx.toml, by name.

    Read by its lines, as bx's shell reads a tool table: each value on one
    line, a quoted string or an array of them (bx refuses any other spelling
    in a tool table). Not a TOML parser because the one in the standard
    library arrived in Python 3.11, and a build machine runs this on 3.10.
    """
    tables: dict[str, dict] = {}
    current = None
    for raw in (repo_root / "bx.toml").read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("["):
            header = re.fullmatch(r"\[platform\.linux\.tools\.([A-Za-z0-9_.-]+)\]",
                                  line)
            current = tables.setdefault(header.group(1), {}) if header else None
            continue
        pair = re.fullmatch(r"([a-z_]+)\s*=\s*(.+)", line)
        if current is None or not pair:
            continue
        key, value = pair.group(1), pair.group(2).strip()
        if value.startswith("["):
            current[key] = [a or b for a, b in
                            re.findall(r'"([^"]*)"|\'([^\']*)\'', value)]
        elif value[:1] in ('"', "'") and value[-1:] == value[:1]:
            current[key] = value[1:-1]
    return tables


def bx_tool_version(repo_root: Path, table: dict):
    """A tool table's version as bx resolves it, or None when it has none.

    Written (`version`), or the first group of the lines of `version_file`
    that `version_pattern` matches, every one of which must say the same.
    """
    if "version" in table:
        return table["version"]
    file, pattern = table.get("version_file"), table.get("version_pattern")
    if not file or not pattern or not (repo_root / file).is_file():
        return None
    found = set()
    for line in (repo_root / file).read_text(encoding="utf-8").splitlines():
        match = re.search(pattern, line)
        if match:
            found.add(match.group(1))
    return found.pop() if len(found) == 1 else None


def workspace_rust_versions(repo_root: Path) -> dict[str, list[str]]:
    """Each `rust-version` the workspace's packages declare, with the packages.

    The members are the root manifest's `members` list and a member that says
    `rust-version.workspace = true` declares the root's, which is what
    `cargo metadata` reports and `scripts/gates/rust-version.sh` builds by.
    """
    root_text = (repo_root / "Cargo.toml").read_text(encoding="utf-8")
    workspace = re.search(r'^\[workspace\.package\][^\[]*?^rust-version\s*=\s*"([^"]+)"',
                          root_text, re.M | re.S)
    declared: dict[str, list[str]] = {}
    for member in workspace_members(repo_root):
        manifest = repo_root / member / "Cargo.toml"
        if not manifest.is_file():
            continue
        text = manifest.read_text(encoding="utf-8")
        own = re.search(r'^rust-version\s*=\s*"([^"]+)"', text, re.M)
        inherited = re.search(r"^rust-version\.workspace\s*=\s*true", text, re.M)
        if own:
            version = own.group(1)
        elif inherited and workspace:
            version = workspace.group(1)
        else:
            continue
        declared.setdefault(version, []).append(member)
    return declared


def workspace_members(repo_root: Path) -> list[str]:
    """The `members` list of the root manifest, as written there."""
    root_text = (repo_root / "Cargo.toml").read_text(encoding="utf-8")
    members_block = re.search(r"^members\s*=\s*\[(.*?)\]", root_text, re.M | re.S)
    return re.findall(r'"([^"]+)"', members_block.group(1)) if members_block else []


# A manifest that inherits the workspace's lints: a `[lints]` table whose first
# key, past blank and comment lines, is `workspace = true`. Cargo allows no
# other key beside it.
INHERITS_WORKSPACE_LINTS = re.compile(
    r"^\[lints\][ \t]*\n(?:[ \t]*(?:#[^\n]*)?\n)*workspace[ \t]*=[ \t]*true[ \t]*$", re.M)


def workspace_lint_failures(repo_root: Path) -> list[str]:
    """Every workspace member that does not inherit `[workspace.lints]`.

    The root manifest's `[workspace.lints.rust]` holds the lint settings every
    member builds with (the cfgs a build may set, among them), and a member is
    held to them only by `[lints] workspace = true`; cargo reports a missing
    table only as a warning of its own. Ten members had none until
    2026-11-14, among them every crate of the shared list and the Mesh crate.
    Whether a warning fails a build is not the table's to say
    (`warnings_denial_failures`).
    """
    root_text = (repo_root / "Cargo.toml").read_text(encoding="utf-8")
    if not re.search(r"^\[workspace\.lints\.rust\]", root_text, re.M):
        return ["the root Cargo.toml has no [workspace.lints.rust] table, so there "
                "is no workspace lint policy for a member to inherit"]
    members = workspace_members(repo_root)
    failures: list[str] = []
    for member in members:
        manifest = repo_root / member / "Cargo.toml"
        if not manifest.is_file():
            failures.append(f"{member} is a workspace member with no Cargo.toml")
            continue
        if not INHERITS_WORKSPACE_LINTS.search(manifest.read_text(encoding="utf-8")):
            failures.append(
                f"{member}/Cargo.toml does not inherit the workspace lints: add "
                f"`[lints]` with `workspace = true`, or it builds on rustc's own "
                f"lint levels")
    # A lower bound, so a members list the parse stopped finding cannot pass.
    if len(members) < 20:
        failures.append(f"read {len(members)} workspace member(s) from the root "
                        f"Cargo.toml; a broken parse passes by reading none")
    return failures


# An inner attribute that denies or forbids lints, at the start of a line (a
# doc comment quoting one is prose), and the lints it names.
LINT_DENIAL_ATTRIBUTE = re.compile(r"^[ \t]*#!\[\s*(?:deny|forbid)\s*\(([^)]*)\)\s*\]", re.M)

# A lints table's line that denies or forbids the whole `warnings` group,
# as a level or as a table with a level.
WARNINGS_DENIAL_LEVEL = re.compile(
    r'^[ \t]*warnings[ \t]*=[ \t]*(?:"(?:deny|forbid)"|\{[^}\n]*\blevel[ \t]*=[ \t]*"(?:deny|forbid)")',
    re.M)

# Members whose own source may deny warnings: the probes are instruments no
# dependent compiles, and the checks build some of them for
# thumbv7em-none-eabihf, whose rustflags in .cargo/config.toml replace the
# `-D warnings` scripts/lib/rust_warnings.sh gives every other build.
WARNINGS_DENIAL_EXEMPT = ("backends/rust/probes/",)


def denies_warnings_in_source(text: str) -> bool:
    """Whether a crate root's `text` denies or forbids the `warnings` group."""
    return any(re.search(r"(?<![\w:])warnings\b", lints)
               for lints in LINT_DENIAL_ATTRIBUTE.findall(text))


def warnings_denial_failures(repo_root: Path) -> list[str]:
    """Where a crate a dependent compiles denies rustc warnings itself.

    A crate's own lint levels reach every build of it: cargo caps the lints of
    a registry or git dependency, not of a path one. On 2026-12-07 a crate
    that took `backends/rust/scenarios` by path resolved libxml 0.3.28, which
    deprecated a constructor `sce-build` called, and the workspace's
    `warnings = "deny"` failed its build on a line it could not change. So
    neither the workspace's lints nor a member's crate root deny the group;
    the checks build with `-D warnings` (scripts/lib/rust_warnings.sh,
    docs/adr/0053, the amendment of 2026-12-07).
    """
    failures: list[str] = []
    root_text = (repo_root / "Cargo.toml").read_text(encoding="utf-8")
    table = re.search(r"^\[workspace\.lints\.rust\][ \t]*\n(.*?)(?=^\[|\Z)",
                      root_text, re.M | re.S)
    if table and WARNINGS_DENIAL_LEVEL.search(table.group(1)):
        failures.append("the root Cargo.toml's [workspace.lints.rust] denies "
                        "`warnings`, which every member, and every build of one a "
                        "dependent makes by path, inherits")
    for member in workspace_members(repo_root):
        if member.startswith(WARNINGS_DENIAL_EXEMPT):
            continue
        for root in ("src/lib.rs", "src/main.rs"):
            path = repo_root / member / root
            if path.is_file() and denies_warnings_in_source(
                    path.read_text(encoding="utf-8")):
                failures.append(
                    f"{member}/{root} denies `warnings` in its source, so a "
                    f"warning a new dependency or compiler raises fails a "
                    f"dependent's build; the checks deny them "
                    f"(scripts/lib/rust_warnings.sh)")
    return failures


# ── A skip names what the run lacks, never what the subject did ───────────────
#
# A test that turns its own preparation failing (a document that does not
# load, a machine that does not start, an insert the collection refuses) into
# a skip reports a fault of the code under test as a case nobody chose to run,
# and every gate that counts a skip as no failure passes it. Until 2026-12-09
# the interactive W3C suite (tests/w3c/ComprehensiveInteractiveTest.cpp)
# skipped every fixture it could not find, load or start, and the W3C gate's
# floor was written around the skips that made (scripts/gates/lib.sh). A skip
# is legitimate only where the run lacks what the test runs on, which
# SKIP_KINDS names. So:
#
#   1. every tracked source that holds a skip is listed in SKIP_CONDITIONS, by
#      its path or a directory above it, with the kinds of condition its skips
#      name and why; an entry that holds no skip any more is stale;
#   2. no skip's text says the subject failed to prepare
#      (SKIP_SUBJECT_FAILURE), read from the line before the skip to the two
#      after it, where a message split over lines ends;
#   3. no Python skip turns on whether a path constant exists
#      (SKIP_ON_A_TRACKED_PATH): such a constant names a file of the tree, which
#      is part of what the test reads, so a file moved or deleted fails the test
#      instead of silencing it. A tool is found by a function that locates it
#      (`_default_codegen()`, `shutil.which`), which this does not read.
SKIP_KINDS = {
    # A program, library or build product the test runs is not on this
    # machine: a compiler, a toolchain, the generator another lane builds. A
    # lane that claims its tools sets SCE_REQUIRE_TOOLS or builds them first.
    "tool",
    # The run is on an operating system, architecture, sanitizer, build
    # configuration or privilege the case cannot be judged on.
    "platform",
    # A record the test reads declares the case outside what its oracle judges
    # (a fixture whose run is not the same twice, a row a backend does not
    # lower and refuses by name), or the case is an instrument run by name.
    "declared",
}

SKIP_LANGUAGE = {".cpp": "cpp", ".cc": "cpp", ".c": "cpp", ".h": "cpp", ".hpp": "cpp",
                 ".swift": "swift", ".go": "go", ".kt": "kotlin", ".py": "python",
                 ".rs": "rust"}

# What a skip is written as, per language. Rust has no skip: a test that
# cannot run says so and returns, or is `#[ignore]`d; the line that says so is
# what is read (a skip word in a printed literal, before any interpolation).
SKIP_SITE = {
    "cpp": re.compile(r"\bGTEST_SKIP\b"),
    "swift": re.compile(r"\bXCTSkip(?:If|Unless)?\b"),
    "go": re.compile(r"\b[tb]\.Skip(?:f|Now)?\("),
    "kotlin": re.compile(r"\bassume(?:True|False|That)\(|\bAssume\.|\bAssumptions\.|@Disabled\b|@Ignore\b"),
    "python": re.compile(r"\bskipTest\(|\bskip(?:Unless|If)\(|\bunittest\.skip\b|\bpytest\.skip\("
                         r"|\bpytest\.mark\.skip(?:if)?\b|\bimportorskip\("),
    "rust": re.compile(r'\be?println!\(\s*"[^"{]*\b(?:[Ss]kip(?:ped|ping|s)?|SKIP(?:PED)?)\b|#\[ignore\b'),
}

# A line that is a comment, in any of the languages above (a Rust attribute
# `#[...]` is not one).
SKIP_COMMENT = re.compile(r"^\s*(?://|#(?!\[)|\*|/\*)")

SKIP_SUBJECT_FAILURE = re.compile(
    r"(?i)\b(?:fail(?:ed|s)?|unable|could\s+not|cannot|did\s+not)\s+(?:to\s+)?"
    r"(?:load|initiali[sz]e|parse|start|generate|open|compile)\b"
    r"|\b(?:was|is|were)\s+refused\b|\bfile\s+not\s+found\b")

SKIP_ON_A_TRACKED_PATH = re.compile(
    r"\bskip(?:Unless|If)\(\s*(?:[^()]*\band\s+)?[A-Z][A-Z0-9_]*\.(?:exists|is_file|is_dir)\(\)")

# Every tracked source that holds a skip: a path, or a directory (ending in
# "/") that holds such sources, mapped to the kinds of condition its skips
# name and why.
SKIP_CONDITIONS = {
    "backends/go/forge-runtime/broadcastlog/history_test.go": (
        ("tool",), "the histories are written only where a lane names their folder "
        "(SCE_BROADCAST_HISTORY_DIR) for the checker that judges them"),
    "backends/go/forge-runtime/queue/contract_test.go": (
        ("platform", "declared"), "the SCQ row is absent on a GOARCH scq.go's build "
        "constraint leaves out; the intrusive row is one the generator refuses for Go by name"),
    "backends/go/forge-runtime/queue/history_test.go": (
        ("tool",), "the histories are written only where a lane names their folder "
        "(SCE_QUEUE_HISTORY_DIR) for the checker that judges them"),
    "backends/go/tests/engine_inbox/an_inbox_history_of_every_run_is_linearizable_to_its_promise_test.go": (
        ("tool",), "the judge of the runs is the sce-codegen SCE_CODEGEN names"),
    "backends/kotlin/forge-runtime/src/jvmTest/kotlin/com/sce/forge/runtime/broadcastlog/BroadcastLogHistoryTest.kt": (
        ("tool",), "the histories are written only where a lane names their folder for "
        "the checker that judges them"),
    "backends/kotlin/forge-runtime/src/jvmTest/kotlin/com/sce/forge/runtime/queue/QueueHistoryTest.kt": (
        ("tool",), "the histories are written only where a lane names their folder for "
        "the checker that judges them"),
    "backends/rust/mesh/tests/zenoh_through_a_router.rs": (
        ("tool",), "a Zenoh router (zenohd) on the PATH or named by ZENOH_ROUTER_BIN"),
    "backends/rust/mls-capi/tests/a_c_abi_is_what_the_lanes_call_and_replays_the_recorded_scenario.rs": (
        ("tool",), "a lane's compiler or runtime, or the Kotlin replay another lane builds; "
        "SCE_REQUIRE_TOOLS fails the case"),
    "backends/rust/peer-capi/tests/a_c_abi_is_what_the_lanes_call_and_replays_the_recorded_scenario.rs": (
        ("tool",), "a lane's compiler or runtime, or a replay another lane builds; "
        "SCE_REQUIRE_TOOLS fails the case"),
    "sce-build/src/formal/tlc.rs": (
        ("tool",), "the pinned Java and TLC, which sce-codegen formal install puts in place"),
    "sce-build/src/formal/verdicts.rs": (
        ("tool",), "the pinned Java and TLC, which sce-codegen formal install puts in place"),
    "sce-build/src/formal/verdicts/deployment.rs": (
        ("tool",), "the pinned Java and TLC, which sce-codegen formal install puts in place"),
    "sce-build/src/target_atomics.rs": (("tool",), "rustc"),
    "sce-build/src/toolchain.rs": (
        ("tool",), "the one place a located tool's absence is reported; SCE_REQUIRE_TOOLS "
        "fails the case"),
    "sce-build/tests/a_configure_asks_each_plan_once_per_input_state.rs": (("tool",), "cmake 3.20 or later"),
    "sce-build/tests/a_forge_declaration_is_spelled_the_way_the_collision_rule_says.rs": (
        ("declared",), "a measuring instrument for adding a row to the table, run by name"),
    "sce-build/tests/a_judgment_and_a_grandfather_list_are_written_by_the_generator.rs": (
        ("tool",), "the pinned Java and Apalache (sce-codegen formal install)"),
    "sce-build/tests/a_plan_names_the_machine_a_hyphenated_stem_spells.rs": (("tool",), "cmake 3.20 or later"),
    "sce-build/tests/c11_log_without_script_engine.rs": (("tool",), "a C compiler"),
    "sce-build/tests/c11_session_identity.rs": (("tool",), "a C compiler"),
    "sce-build/tests/cmake_option_guard_scope.rs": (("tool",), "cmake"),
    "sce-build/tests/codegen_binary_resolution.rs": (("tool",), "cmake"),
    "sce-build/tests/formal_judge.rs": (
        ("tool",), "the pinned Java, TLC, Apalache and TLAPS (sce-codegen formal install)"),
    "sce-build/tests/mutation_a_binary_that_dies_is_not_a_survivor.rs": (("tool",), "kill(1)"),
    "sce-build/tests/mutation_a_go_panic_leaves_the_tests_red.rs": (("tool",), "a Go toolchain"),
    "sce-build/tests/mutation_baseline_says_why.rs": (("tool",), "pytest"),
    "sce-build/tests/mutation_case_liveness.rs": (("tool",), "ninja and objcopy"),
    "sce-build/tests/mutation_runner_under_miri.rs": (
        ("tool",), "a rustup that can run the toolchain the probe declares"),
    "sce-build/tests/sample_callback_codegen_wireup.rs": (("tool",), "a C compiler"),
    "sce-build/tests/sce_driver_section.rs": (("tool",), "gcc and readelf"),
    "sce-specs/tests/acceptance_product.rs": (("tool",), "the generator SCE_CODEGEN names"),
    "sce-specs/tests/figures.rs": (("tool",), "the generator SCE_CODEGEN names"),
    "tests/engine/SessionManagementTest.cpp": (
        ("platform",), "WASM's synchronous mode runs no concurrent operation"),
    "tests/integration/WhatAnotherThreadPostsEntersThroughTheInboxAotTest.cpp": (
        ("platform",), "a release build, which makes no owner check"),
    "tests/integration/WhatAnotherThreadPostsEntersThroughTheInboxTest.cpp": (
        ("platform",), "WASM, which cannot spawn sce-codegen"),
    "tests/server/tests/delayed_sends_survive_a_killed_server.rs": (
        ("declared",), "ten thousand sessions take minutes; run by name"),
    "tests/server/tests/group_commit_throughput.rs": (
        ("declared",), "a measurement recorded in docs/SCE_SERVER_DEPLOY.md, not a gate"),
    "tests/w3c/TXMLConverterTest.cpp": (
        ("platform",), "WASM, where pthread and exceptions together are unstable under EXPECT_THROW"),
    "tools/authoring/tests/": (
        ("tool", "platform"), "the generator or the spec binary (authoring-core.sh builds both), "
        "a pack (SCE_REQUIRE_PDF_PACK), jsonschema, Linux's kernel limits and /proc, fork, "
        "symlinks"),
    "tools/mnemosyne-adoption/tests/": (
        ("tool",), "the pinned Mnemosyne CLI (_mnemosyne_bin.py)"),
    "tools/targets/tests/": (("tool",), "the generator (targets.sh builds it) and a C++ compiler"),
}


def skip_sites(path: str, text: str) -> list[tuple[int, str]]:
    """The skips of the source `path` holds as `text`: each line number, with
    the line before it and the two after it, where its message ends."""
    language = SKIP_LANGUAGE.get(Path(path).suffix)
    if language is None:
        return []
    site = SKIP_SITE[language]
    lines = text.splitlines()
    return [(index + 1, "\n".join(lines[max(0, index - 1):index + 3]))
            for index, line in enumerate(lines)
            if site.search(line) and not SKIP_COMMENT.match(line)]


def skip_condition_of(path: str, conditions: dict):
    """The entry of `conditions` that lists `path`: its own, or the deepest
    directory above it; `None` where none does."""
    if path in conditions:
        return path
    above = [key for key in conditions if key.endswith("/") and path.startswith(key)]
    return max(above, key=len) if above else None


def skip_texts(repo_root: Path) -> dict[str, str]:
    """Every tracked source of a language SKIP_SITE reads that may hold a skip,
    by its path. Narrowed by git to the files that hold a skip's word; this file
    is left out, since its cases write skips to be refused."""
    out = subprocess.run(
        ["git", "-C", str(repo_root), "grep", "-l", "-I", "-i", "-F",
         "-e", "skip", "-e", "assum", "-e", "@disabled", "-e", "@ignore", "-e", "#[ignore",
         "--", *(f"*{suffix}" for suffix in SKIP_LANGUAGE)],
        capture_output=True, text=True, check=False)
    if out.returncode not in (0, 1):
        raise RuntimeError(f"git grep for skips failed: {out.stderr.strip()}")
    own = Path(__file__).resolve()
    texts = {}
    for path in out.stdout.splitlines():
        if (repo_root / path).resolve() == own:
            continue
        texts[path] = (repo_root / path).read_text(encoding="utf-8", errors="replace")
    return texts


def skip_condition_failures(repo_root: Path, conditions=None, texts=None) -> list[str]:
    """Where a skip hides the subject's failure, or names no condition.

    `conditions` replaces SKIP_CONDITIONS and `texts` the tracked sources, so
    the self-test can show each refusal on a fixture.
    """
    conditions = SKIP_CONDITIONS if conditions is None else conditions
    texts = skip_texts(repo_root) if texts is None else texts
    failures: list[str] = []
    listed = set()
    for path in sorted(texts):
        sites = skip_sites(path, texts[path])
        if not sites:
            continue
        entry = skip_condition_of(path, conditions)
        if entry is None:
            failures.append(
                f"{path}:{sites[0][0]}: a skip SKIP_CONDITIONS does not list; name the "
                f"tool, platform or declaration it turns on there, or fail the case")
        else:
            listed.add(entry)
        for number, window in sites:
            if SKIP_SUBJECT_FAILURE.search(window):
                failures.append(
                    f"{path}:{number}: a skip that says the subject failed to prepare; "
                    f"a document that does not load or a step the subject refuses is the "
                    f"subject's failure, so the case fails")
            if Path(path).suffix == ".py" and SKIP_ON_A_TRACKED_PATH.search(window):
                failures.append(
                    f"{path}:{number}: a skip on whether a path constant exists; the file "
                    f"is the tree's and part of what the test reads, so a missing one fails it")
    for key in sorted(conditions):
        kinds, reason = conditions[key]
        if key not in listed:
            failures.append(f"SKIP_CONDITIONS lists {key}, which holds no skip any more")
        unknown = sorted(set(kinds) - SKIP_KINDS)
        if not kinds or unknown:
            failures.append(f"SKIP_CONDITIONS gives {key} the kinds {list(kinds)}; each is "
                            f"one of {sorted(SKIP_KINDS)}")
        if not reason.strip():
            failures.append(f"SKIP_CONDITIONS gives {key} no reason")
    return failures


def msrv_release(version: str):
    """The release a `rust-version` names: `1.87` is `1.87.0`, the oldest it
    admits (`sce_rust_msrv_release` in scripts/lib/rust_toolchains.sh)."""
    if re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        return version
    if re.fullmatch(r"[0-9]+\.[0-9]+", version):
        return version + ".0"
    return None


# ── The Rust a lane installs ──────────────────────────────────────
#
# Every CI lane installs the release `rust-toolchain.toml` pins, through the
# one action that reads it, and a script that needs a nightly names the dated
# one `scripts/lib/rust_toolchains.sh` pins. A channel that moves (`stable`,
# `beta`, a bare `nightly`) is whatever that channel is on the day a run
# starts: on 2026-11-14 main turned red with no commit when the runners'
# `stable` moved to 1.100 and its clippy found what 1.99 had passed. The
# sweep reads every tracked workflow, action and shell script with its
# whole-line comments removed.
#
# Two things around the install move too unless they are held. The upstream
# action is code that runs between the pin and the compiler, so it is named
# by a commit, not a branch or a tag; that holds for every action a lane
# runs, and `unpinned_action_failures` below is where it is held. And a cache
# of cargo's registry downloaded by one release is restored into a run of the
# next (Rust build state is kept by no cache: "The compile cache" below): its
# key, and every restore-key prefix, carry the hash of `rust-toolchain.toml`,
# so a move starts the cache afresh instead of dragging the old release's
# index along for good.
RUST_INSTALL_ACTION = ".github/actions/install-rust/action.yml"
# The upstream action the one above delegates the install to; no lane names it.
RUST_INSTALL_UPSTREAM = "dtolnay/rust-toolchain"
TOOLCHAIN_CACHE_KEY = "hashFiles('rust-toolchain.toml')"
CACHE_STEP = re.compile(
    r"^\s*(?:-\s+)?uses:\s*(actions/cache(?:/restore|/save)?|Swatinem/rust-cache)@")
MOVING_RUST_CHANNEL = re.compile(
    r"(?<![\w.+-])\+(?:stable|beta|nightly)(?![\w.-])"
    r"|\btoolchain:\s*['\"]?(?:stable|beta|nightly)['\"]?\s*$"
    r"|\brustup\s+(?:default|toolchain\s+install|install|update|run|override\s+set)\s+"
    r"(?:stable|beta|nightly)(?![\w.-])"
    r"|\bRUSTUP_TOOLCHAIN=['\"]?(?:stable|beta|nightly)(?![\w.-])")


def moving_rust_failures(repo_root: Path) -> list[str]:
    """Where a lane or a script installs or names a Rust that moves."""
    failures: list[str] = []
    action = repo_root / RUST_INSTALL_ACTION
    action_text = action.read_text(encoding="utf-8") if action.is_file() else ""
    if RUST_TOOLCHAIN_FILE not in action_text:
        failures.append(f"{RUST_INSTALL_ACTION} does not install what "
                        f"{RUST_TOOLCHAIN_FILE} pins, and every lane installs Rust "
                        f"through it")
    # A gate in an image runs on the lane's release mounted read-only, with no
    # rustup to add a part it lacks, so the lane installs every part the
    # release every gate runs on declares.
    if "[platform.linux.tools.rust]" not in action_text:
        failures.append(f"{RUST_INSTALL_ACTION} does not read the components and "
                        "targets of [platform.linux.tools.rust] in bx.toml, so a "
                        "gate that runs in an image on the lane's release finds "
                        f"only the parts {RUST_TOOLCHAIN_FILE} lists")
    swept = 0
    lanes = 0
    upstream_pins = 0
    for rel in tracked_paths(repo_root, ".github", "*.sh", "scripts"):
        path = repo_root / rel
        if Path(rel).suffix not in (".yml", ".yaml", ".sh", ""):
            continue
        try:
            lines = path.read_text(encoding="utf-8").splitlines()
        except (OSError, UnicodeDecodeError):
            continue
        swept += 1
        for number, line in enumerate(lines, 1):
            if line.lstrip().startswith("#"):
                continue
            if RUST_INSTALL_UPSTREAM in line and rel != RUST_INSTALL_ACTION:
                failures.append(
                    f"{rel}:{number} installs Rust with {RUST_INSTALL_UPSTREAM} "
                    f"itself: a lane installs it through ./{Path(RUST_INSTALL_ACTION).parent}, "
                    f"which takes the release from {RUST_TOOLCHAIN_FILE}")
            elif RUST_INSTALL_UPSTREAM in line:
                upstream_pins += 1
            if MOVING_RUST_CHANNEL.search(line):
                failures.append(
                    f"{rel}:{number} names a Rust channel that moves "
                    f"({line.strip()[:80]!r}): the release is pinned in "
                    f"{RUST_TOOLCHAIN_FILE} and the nightly by its date in "
                    f"{RUST_TOOLCHAIN_PINS}")
            if f"uses: ./{Path(RUST_INSTALL_ACTION).parent}" in line:
                lanes += 1
    # Lower bounds, so a sweep that stopped reading cannot pass by reading nothing.
    if swept < 20 or lanes < 20:
        failures.append(
            f"the sweep read {swept} file(s) and found {lanes} lane step(s) that "
            f"install the pinned Rust; a broken enumeration passes by reading nothing")
    if upstream_pins == 0:
        failures.append(
            f"{RUST_INSTALL_ACTION} names {RUST_INSTALL_UPSTREAM} nowhere, so the "
            f"check that no lane names it but that action reads nothing and needs "
            f"re-aiming")
    failures.extend(rust_cache_failures(repo_root))
    return failures


# ── The actions a lane runs ───────────────────────────────────────
#
# A `uses:` names code that runs inside the job, with the job's token and its
# checkout. A tag or a branch is a name the action's owner can point at other
# code at any time, and a run then executes code no commit of this repository
# chose: release tags moved to a commit that printed the runner's secrets is a
# supply-chain attack that has happened on exactly this line. So an
# action from outside this repository is named by the full commit it runs, and
# the release that commit was taken from follows in a trailing comment, for a
# reader and for the tool that moves the pin
# (`uses: actions/checkout@<40 hex> # v6.1.0`). A container (`docker://`) is
# named by its digest. A local action (`./...`) is this repository's own code,
# fixed by the commit it is checked out at, and is left alone. A whole-line
# comment is prose and is not read.
#
# The sweep reads every tracked workflow and action file, and a lower bound on
# what it reads keeps a broken enumeration from passing by reading nothing.
ACTION_USES = re.compile(
    r"^\s*(?:-\s+)?uses:\s*(?P<ref>[^\s#]+)\s*(?:#\s*(?P<note>\S.*))?$")
PINNED_ACTION = re.compile(r"^[^@\s]+@(?:[0-9a-f]{40}|[0-9a-f]{64})$")
PINNED_IMAGE = re.compile(r"^docker://[^@\s]+@sha256:[0-9a-f]{64}$")


def unpinned_uses(lines: list[str]) -> list[tuple[int, str]]:
    """Each `uses:` of a workflow or action file that runs code by a name
    which moves, as its 1-based line number and what is wrong with it."""
    found: list[tuple[int, str]] = []
    for number, line in enumerate(lines, 1):
        if line.lstrip().startswith("#"):
            continue
        match = ACTION_USES.match(line)
        if not match:
            continue
        ref = match.group("ref").strip("'\"")
        if ref.startswith("./"):
            continue
        if ref.startswith("docker://"):
            if not PINNED_IMAGE.match(ref):
                found.append((number, f"names the image {ref!r} by a tag, not by "
                                      f"its sha256 digest"))
            continue
        if not PINNED_ACTION.match(ref):
            found.append((number, f"names {ref!r}, not a full commit"))
        elif not match.group("note"):
            found.append((number, f"pins {ref} with no trailing `# <release>` "
                                  f"naming the release that commit is"))
    return found


def unpinned_action_failures(repo_root: Path) -> list[str]:
    """Where a tracked workflow or action runs an action by a name that moves."""
    failures: list[str] = []
    files = 0
    actions = 0
    for rel in tracked_paths(repo_root, ".github"):
        if Path(rel).suffix not in (".yml", ".yaml"):
            continue
        try:
            lines = (repo_root / rel).read_text(encoding="utf-8").splitlines()
        except (OSError, UnicodeDecodeError):
            continue
        files += 1
        for line in lines:
            match = ACTION_USES.match(line)
            if match and not line.lstrip().startswith("#") \
                    and not match.group("ref").strip("'\"").startswith("./"):
                actions += 1
        for number, why in unpinned_uses(lines):
            failures.append(
                f"{rel}:{number} {why}: a tag or a branch is a name the action's "
                f"owner can point at other code, which then runs with this job's "
                f"token. Name the commit it resolves to and keep the release in a "
                f"trailing comment (`gh api repos/<owner>/<repo>/commits/<tag> "
                f"--jq .sha`)")
    # Lower bounds, so a sweep that stopped reading cannot pass by reading nothing.
    if files < 20 or actions < 100:
        failures.append(
            f"the sweep read {files} workflow or action file(s) and found {actions} "
            f"action(s) from outside the repository; a broken enumeration passes by "
            f"reading nothing")
    return failures


def step_bounds(lines: list[str], index: int) -> tuple[int, int]:
    """The step of a workflow or action that holds line `index` (0-based):
    from the line that opens it (`- `) to the next line at that indent or
    less, as a 0-based start and end."""
    start = index
    while start > 0 and not re.match(r"^\s*-\s", lines[start]):
        start -= 1
    indent = len(lines[start]) - len(lines[start].lstrip())
    end = start + 1
    while end < len(lines):
        nxt = lines[end]
        if nxt.strip() and len(nxt) - len(nxt.lstrip()) <= indent:
            break
        end += 1
    return start, end


def workflow_steps(lines: list[str], uses: "re.Pattern[str]"):
    """Each step of a workflow or action whose `uses:` line matches `uses`.

    Yields the 1-based number of the `uses:` line, the action it names and
    the step's lines (`step_bounds`).
    """
    for i, line in enumerate(lines):
        match = uses.match(line)
        if not match:
            continue
        start, end = step_bounds(lines, i)
        yield i + 1, match.group(1), lines[start:end]


def workflow_jobs(lines: list[str]) -> list[tuple[str, int, int]]:
    """Each job of a workflow, as its name and the 0-based start and end of
    its lines: the keys two spaces in under the top-level `jobs:`."""
    heads: list[tuple[str, int]] = []
    end = len(lines)
    inside = False
    for i, line in enumerate(lines):
        if not inside:
            inside = bool(re.match(r"^jobs:\s*$", line))
            continue
        if line.strip() and not line[0].isspace() and not line.startswith("#"):
            end = i
            break
        match = re.match(r"^  ([A-Za-z0-9_-]+):\s*$", line)
        if match:
            heads.append((match.group(1), i))
    return [(name, start, heads[k + 1][1] if k + 1 < len(heads) else end)
            for k, (name, start) in enumerate(heads)]


def workflow_texts(repo_root: Path) -> dict[str, list[str]]:
    """Every tracked workflow and action file under .github, by its path, as
    its lines."""
    workflows: dict[str, list[str]] = {}
    for rel in tracked_paths(repo_root, ".github"):
        if Path(rel).suffix not in (".yml", ".yaml"):
            continue
        try:
            workflows[rel] = (repo_root / rel).read_text(encoding="utf-8").splitlines()
        except (OSError, UnicodeDecodeError):
            continue
    return workflows


def step_values(step: list[str], key: str) -> list[str]:
    """The values of `key:` in a step: its inline value, or each line of the
    block scalar under it (`path: |`, `restore-keys: |`)."""
    for j, line in enumerate(step):
        match = re.match(r"^(\s*)" + re.escape(key) + r":\s*(.*)$", line)
        if not match:
            continue
        inline = match.group(2).strip()
        if inline and inline not in ("|", "|-", ">", ">-"):
            return [inline]
        indent = len(match.group(1))
        values: list[str] = []
        for nxt in step[j + 1:]:
            if not nxt.strip():
                continue
            if len(nxt) - len(nxt.lstrip()) <= indent:
                break
            values.append(nxt.strip())
        return values
    return []


def step_script(lines: list[str], name: str) -> tuple[set[str], str]:
    """The step `name` of a workflow as a shell is given it: the variables its
    `env:` sets, and its `run: |` script. Raises `ValueError` where the
    workflow has no such step or the step no such script."""
    at = next((i for i, line in enumerate(lines)
               if line.strip() == f"- name: {name}"), None)
    if at is None:
        raise ValueError(f"no step is named {name!r}")
    start, end = step_bounds(lines, at)
    step = lines[start:end]
    opens = next((i for i, line in enumerate(step)
                  if re.match(r"^\s*run:\s*\|\s*$", line)), None)
    if opens is None:
        raise ValueError(f"the step {name!r} has no `run: |` script")
    outer = len(step[opens]) - len(step[opens].lstrip())
    script = []
    for line in step[opens + 1:]:
        if line.strip() and len(line) - len(line.lstrip()) <= outer:
            break
        script.append(line)
    indent = min((len(line) - len(line.lstrip()) for line in script
                  if line.strip()), default=0)
    variables = {value.split(":", 1)[0] for value in step_values(step, "env")
                 if not value.startswith("#")}
    return variables, "\n".join(line[indent:] for line in script) + "\n"


HASHED_FILES = re.compile(r"hashFiles\(([^)]*)\)")


def key_hashed_sources(key: str) -> list[str]:
    """The source files a cache key hashes: a `.rs` glob or a `src/` tree.

    A key of cargo's registry download names what it holds (the toolchain
    and Cargo.lock), never the sources: a key that moves with every commit
    saves a new entry for each. On 2026-11-24 five lanes hashed sce-build's
    sources into the key of their `target`, so each commit that touched them
    saved a new one of 380 to 620 MB, and with the repository's caches past
    their 10 GB GitHub evicted the C++ compiler caches. Rust build state is now
    kept by no key at all (`compile_cache_failures`).
    """
    found = []
    for args in HASHED_FILES.findall(key):
        for glob in re.findall(r"'([^']*)'", args):
            if glob.endswith(".rs") or "/src/" in f"/{glob}":
                found.append(glob)
    return found


CARGO_DOWNLOAD = re.compile(r"(?:^|/)\.?cargo/(?:registry|git)(?:/|$)")
SAVED_KEY = re.compile(r"^\$\{\{\s*steps\.([\w-]+)\.outputs\.cache-primary-key\s*\}\}$")


def rust_cache_failures(repo_root: Path) -> list[str]:
    """A cache of cargo's registry download whose key does not move with the
    release, or moves with the sources.

    Rust build state is kept by no snapshot (`compile_cache_failures`): what a
    lane compiles goes through the shared compile cache, and the one Rust
    cache kept is cargo's registry download, which
    `.github/actions/compile-cache` restores. A cache whose `path` holds
    cargo's registry or git checkouts carries `hashFiles('rust-toolchain.toml')`
    in its `key` and each of its `restore-keys`: a prefix without it hands a
    miss the previous release's index. A save that names its restore's key
    (`steps.<id>.outputs.cache-primary-key`) is read as that key.
    """
    failures: list[str] = []
    found = 0
    for rel, lines in sorted(workflow_texts(repo_root).items()):
        restored: dict[str, list[str]] = {}
        for _number, _action, step in workflow_steps(lines, CACHE_STEP):
            ids = step_values(step, "id")
            if ids:
                restored[ids[0]] = step_values(step, "key")
        for number, _action, step in workflow_steps(lines, CACHE_STEP):
            paths = step_values(step, "path")
            if not any(CARGO_DOWNLOAD.search(p) for p in paths):
                continue
            found += 1
            keys: list[str] = []
            for key in step_values(step, "key"):
                saved = SAVED_KEY.match(key)
                keys.extend(restored.get(saved.group(1), [key]) if saved else [key])
            if not keys:
                failures.append(
                    f"{rel}:{number} caches cargo's registry with no `key` that "
                    f"carries {TOOLCHAIN_CACHE_KEY}, so a release move restores the "
                    f"old release's index")
            for key in keys:
                for source in key_hashed_sources(key):
                    failures.append(
                        f"{rel}:{number} keys cargo's registry by the sources "
                        f"{source!r}: every commit that touches them saves another "
                        f"copy, which evicts the caches beside it; key it by the "
                        f"toolchain and Cargo.lock, which name what it holds")
            for key in keys + step_values(step, "restore-keys"):
                if TOOLCHAIN_CACHE_KEY not in key:
                    failures.append(
                        f"{rel}:{number} caches cargo's registry under {key!r}, "
                        f"which lacks {TOOLCHAIN_CACHE_KEY}: a release move would "
                        f"restore the old release's index into the new one's run")
    # A lower bound, so a step parse that stopped finding caches cannot pass:
    # the compile cache's restore and save, which also serve a gate in an image
    # (`gate_in_container` mounts the download into the image's cargo home).
    if found < 2:
        failures.append(
            f"found {found} cargo registry cache step(s) in .github; a broken step "
            f"parse passes by finding none")
    return failures


# A Gradle cache's `path`: the runner's own home, or the home a gate in an
# image keeps Gradle in on the runner (`~/.cache/sce-gate-containers/<slug>/home`,
# `gate_in_container` in scripts/gate).
GRADLE_CACHE_PATH = re.compile(r"^~/(?:\.cache/sce-gate-containers/[\w.-]+/home/)?\.gradle/caches$")


def is_gradle_cache(path: str) -> bool:
    """Whether a cache step's `path` entry is a Gradle home's caches: the
    runner's (`~/.gradle/caches`), or the home of an image a gate runs in
    (`~/.cache/sce-gate-containers/<slug>/home/.gradle/caches`, ADR 0145),
    which a lane keeps across runs the same way."""
    return GRADLE_CACHE_PATH.match(path) is not None


def shared_gradle_cache_keys(workflows: dict[str, list[str]]) -> tuple[list[str], int]:
    """Gradle cache keys two workflows share, and how many Gradle caches there were.

    A Gradle cache holds the dependencies of the tasks its lane ran. A key two
    lanes share is saved by whichever misses it first, and the other restores
    it, finds a hit, saves nothing, and downloads what it lacks from Maven
    Central on every run: run 45416235401 of `ecma262-lowered-kotlin` was
    refused `kotlinx-coroutines` there (429) from a cache another lane had
    saved. So each workflow keys its Gradle cache by itself. A restore-key
    prefix may be shared: it seeds a first run and is never saved under.
    """
    owners: dict[str, list[str]] = {}
    found = 0
    for rel, lines in sorted(workflows.items()):
        for number, _action, step in workflow_steps(lines, CACHE_STEP):
            if not any(is_gradle_cache(p) for p in step_values(step, "path")):
                continue
            found += 1
            for key in step_values(step, "key"):
                owners.setdefault(key, []).append(f"{rel}:{number}")
    failures = []
    for key, places in sorted(owners.items()):
        files = {place.rsplit(":", 1)[0] for place in places}
        if len(files) > 1:
            failures.append(
                f"the Gradle cache key {key!r} is saved by {len(files)} lanes "
                f"({', '.join(places)}): a lane restores another's dependencies, "
                f"finds a hit, and downloads the rest on every run; key it by the lane")
    return failures, found


def gradle_cache_failures(repo_root: Path) -> list[str]:
    """`shared_gradle_cache_keys` over every workflow in the tree."""
    failures, found = shared_gradle_cache_keys(workflow_texts(repo_root))
    # A lower bound, so a step parse that stopped finding caches cannot pass.
    if found < 5:
        failures.append(
            f"found {found} Gradle cache step(s) in .github; a broken step parse "
            f"passes by finding none")
    return failures


KEEP_ONE_CACHE_STEP = re.compile(r"^\s*(?:-\s+)?uses:\s*(\./\.github/actions/keep-one-cache)\s*$")
PER_RUN_KEY = re.compile(r"\$\{\{\s*github\.(?:sha|run_id)\s*\}\}")


def per_run_cache_failures(workflows: dict[str, list[str]]) -> tuple[list[str], int]:
    """Caches saved under a key new on every run, and families of which
    `keep-one-cache` keeps one that begin one another; with how many cache
    steps were read.

    A key that carries the commit or the run saves a new entry on every run.
    It is the shape a snapshot of build state takes (a ccache or sccache
    directory saved after each build), and every run's entry stayed until
    GitHub evicted the least recently used caches of the whole repository to
    stay within its 10 GB; such state now goes through the shared compile
    cache (`compile_cache_failures`), so no key carries the run. A family
    whose key moves with what it holds (vcpkg's packages, the generator's
    plans) is kept to one entry by `./.github/actions/keep-one-cache`, and no
    family it keeps is the beginning of another's, or keeping one of it would
    delete the other lane's.
    """
    failures: list[str] = []
    families: dict[str, str] = {}
    found = 0
    for rel, lines in sorted(workflows.items()):
        for number, _action, step in workflow_steps(lines, CACHE_STEP):
            found += 1
            for key in step_values(step, "key"):
                if PER_RUN_KEY.search(key):
                    failures.append(
                        f"{rel}:{number} saves a cache under {key!r}, new on every "
                        f"run: each run's entry stays until GitHub evicts other "
                        f"lanes' caches for room. Compile output goes through "
                        f"./.github/actions/compile-cache; any other cache is keyed "
                        f"by what it holds")
        for number, _action, step in workflow_steps(lines, KEEP_ONE_CACHE_STEP):
            for family in step_values(step, "prefix"):
                families.setdefault(family, f"{rel}:{number}")
    for family, place in sorted(families.items()):
        for other, other_place in sorted(families.items()):
            if other != family and other.startswith(family):
                failures.append(
                    f"the cache family {family!r} ({place}) begins {other!r} "
                    f"({other_place}): keeping one of the first deletes the second's")
    return failures, found


def per_run_cache_sweep(repo_root: Path) -> list[str]:
    """`per_run_cache_failures` over every workflow in the tree."""
    failures, found = per_run_cache_failures(workflow_texts(repo_root))
    # A bound on the parse, not on the tree: 28 steps were read on 2026-11-26,
    # once the toolchains the lanes cached moved into the gates' images
    # (ADR 0145), and the lanes still migrating remove more of them.
    if found < 10:
        failures.append(
            f"found {found} cache step(s) in .github; a broken step parse passes "
            f"by finding none")
    return failures


# ── The compile cache ─────────────────────────────────────────────
#
# What a lane compiles is kept by its content, not by the lane:
# `.github/actions/compile-cache` installs sccache, pinned by release and
# checksum, on the GitHub Actions cache, and compiles Rust (RUSTC_WRAPPER),
# CMake's C and C++ (CMAKE_<LANG>_COMPILER_LAUNCHER) and emcc
# (EM_COMPILER_WRAPPER) through it: one cache entry per compilation, keyed by
# its inputs, so every lane and shard that compiles a unit alike shares the
# one entry, and the eviction that makes room drops one object, not a lane's
# whole build. The structure it replaced, a snapshot per Rust lane of its
# whole `target` and per C/C++ job of its ccache directory, held 10.14 GB in
# 31 entries on 2026-11-25 against the repository's 10 GB, most of it the
# same dependency crates stored once per lane.
#
# So no cache step holds compile output (a Rust `target`, which
# Swatinem/rust-cache saves too; a compiler cache's directory; a whole CMake
# build tree), no lane installs or names a compiler cache past that action,
# and a job that uses it prints `sccache --show-stats` after it, whatever the
# job's outcome, so its log says what the cache answered and what it could
# not. The sweep reads every tracked workflow and action file; whole-line
# comments are prose and are not read.
COMPILE_CACHE_ACTION = ".github/actions/compile-cache/action.yml"
COMPILE_CACHE_USES = re.compile(r"^\s*(?:-\s+)?uses:\s*\./\.github/actions/compile-cache\s*$")
COMPILER_CACHE_ACTIONS = ("mozilla-actions/sccache-action", "hendrikmuhs/ccache-action")
CCACHE_WORD = re.compile(r"(?<![\w.~/-])ccache(?![\w-])")
COMPILER_CACHE_DIRS = frozenset({"ccache", ".ccache", "sccache", ".sccache"})


def compile_snapshot(path: str) -> str:
    """What compile output a cache step's `path` entry holds, or "" for none."""
    parts = [part for part in re.split(r"[\\/]", path.strip()) if part not in ("", ".", "~")]
    if not parts:
        return ""
    if parts[-1] == "target":
        return "a Rust `target`"
    if COMPILER_CACHE_DIRS.intersection(parts):
        return "a compiler cache's directory"
    if len(parts) == 1 and re.fullmatch(r"build(?:_[\w-]*)?", parts[0]):
        return "a whole CMake build tree"
    return ""


def compile_cache_failures(workflows: dict[str, list[str]]) -> tuple[list[str], int]:
    """Where a workflow or action keeps compile output as a snapshot, compiles
    through a cache past `./.github/actions/compile-cache`, or uses that action
    and never says what it answered; with how many jobs use the action."""
    failures: list[str] = []
    users = 0
    for rel, lines in sorted(workflows.items()):
        for number, action, step in workflow_steps(lines, CACHE_STEP):
            if action == "Swatinem/rust-cache":
                failures.append(
                    f"{rel}:{number} caches with Swatinem/rust-cache, a snapshot of "
                    f"`target` for this lane alone: Rust compiles through "
                    f"./.github/actions/compile-cache, which every lane shares")
                continue
            for path in step_values(step, "path"):
                what = compile_snapshot(path)
                if what:
                    failures.append(
                        f"{rel}:{number} saves {what} ({path!r}), compile output "
                        f"stored again for one lane: compilations go through "
                        f"./.github/actions/compile-cache, one entry per compilation "
                        f"for every lane")
        for number, line in enumerate(lines, 1):
            if line.lstrip().startswith("#"):
                continue
            for action in COMPILER_CACHE_ACTIONS:
                if re.match(r"^\s*(?:-\s+)?uses:\s*" + re.escape(action) + r"@", line):
                    failures.append(
                        f"{rel}:{number} installs a compiler cache with {action}: a "
                        f"lane compiles through ./.github/actions/compile-cache, which "
                        f"pins sccache by release and checksum")
            if CCACHE_WORD.search(line):
                failures.append(
                    f"{rel}:{number} names ccache ({line.strip()[:80]!r}): a lane "
                    f"compiles through ./.github/actions/compile-cache")
        for job, start, end in workflow_jobs(lines):
            opened = next((i for i in range(start, end)
                           if COMPILE_CACHE_USES.match(lines[i])), None)
            if opened is None:
                continue
            users += 1
            reported = False
            for i in range(opened + 1, end):
                if lines[i].lstrip().startswith("#") or "sccache --show-stats" not in lines[i]:
                    continue
                step_start, step_end = step_bounds(lines, i)
                if any(re.match(r"^\s*(?:-\s+)?if:.*\balways\(\)", step_line)
                       for step_line in lines[step_start:step_end]):
                    reported = True
            if not reported:
                failures.append(
                    f"{rel}:{opened + 1} job `{job}` compiles through "
                    f"./.github/actions/compile-cache and prints no "
                    f"`sccache --show-stats` after it in a step that runs "
                    f"`if: always()`: its log would not say what the cache answered")
    return failures, users


def compile_cache_sweep(repo_root: Path) -> list[str]:
    """`compile_cache_failures` over every workflow and action in the tree,
    and the action's own pin: a release, and a checksum checked for every
    archive it downloads."""
    failures, users = compile_cache_failures(workflow_texts(repo_root))
    action = repo_root / COMPILE_CACHE_ACTION
    text = action.read_text(encoding="utf-8") if action.is_file() else ""
    targets = re.findall(r"^\s*target=\S+", text, re.M)
    sums = re.findall(r"^\s*sha256=[0-9a-f]{64}\s*$", text, re.M)
    if not re.search(r"^\s*SCCACHE_RELEASE:\s*v\d+\.\d+\.\d+\s*$", text, re.M) \
            or not targets or len(targets) != len(sums) or "sha256sum --check" not in text:
        failures.append(
            f"{COMPILE_CACHE_ACTION} does not pin sccache: a release (vX.Y.Z) in "
            f"SCCACHE_RELEASE and a sha256 checked for each archive it names "
            f"({len(targets)} target(s), {len(sums)} checksum(s))")
    # A lower bound, so a job parse that stopped finding the action cannot pass.
    if users < 35:
        failures.append(
            f"found {users} job(s) that compile through ./.github/actions/compile-cache; "
            f"a broken job parse passes by finding none")
    return failures


def rust_toolchain_file(repo_root: Path) -> dict:
    """`channel`, `components` and `targets` of rust-toolchain.toml.

    Read by its lines, each value on one line, as the shell readers read it
    (`scripts/lib/rust_toolchains.sh`, `.github/actions/install-rust`), and for
    the reason `bx_tool_tables` gives for not parsing TOML. A key written any
    other way is absent here, which the checks that use it report.
    """
    path = repo_root / RUST_TOOLCHAIN_FILE
    if not path.is_file():
        return {}
    found: dict = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        scalar = re.fullmatch(r'channel = "([^"]+)"', line)
        if scalar:
            found["channel"] = scalar.group(1)
        listed = re.fullmatch(r'(components|targets) = \[(.*)\]', line)
        if listed:
            found[listed.group(1)] = re.findall(r'"([^"]+)"', listed.group(2))
    return found


def rust_install_parts(install: str) -> dict[str, set[str]]:
    """The components (`-c`) and targets (`-t`) on an install line."""
    return {"components": set(re.findall(r"(?:^|\s)-c\s+(\S+)", install)),
            "targets": set(re.findall(r"(?:^|\s)-t\s+(\S+)", install))}


def rustup_proxy_failures(repo_root: Path, proxied: dict[str, dict],
                          pinned: dict, install_head: str) -> list[str]:
    """What is wrong with the release bx.toml links into rustup's home.

    One table, the release rust-toolchain.toml pins, read from that file;
    installed as every Rust table is, with exactly the components and targets
    that file lists, so rustup's proxy finds all it asks for and nothing else;
    and needed by every run, since any run may start cargo through the proxy.
    """
    failures: list[str] = []
    if len(proxied) != 1:
        return [f"{len(proxied)} [platform.linux.tools.*] table(s) link a Rust "
                f"toolchain at {RUSTUP_PROXY_PLACE} ({sorted(proxied)}), and one "
                f"does: without it a cargo a run starts outside a gate unit "
                f"installs the release through the account's rustup proxy on first "
                f"use, and two such runs race in that install"]
    name, spec = next(iter(proxied.items()))
    install = spec.get("install", "")
    shape = {
        "version_file": spec.get("version_file") == RUST_TOOLCHAIN_FILE,
        "install": install.startswith(install_head),
        "path": spec.get("path") == RUSTUP_PROXY_PLACE + "/bin/cargo",
        "check": spec.get("check") == "cargo {version}",
        "install_inputs": spec.get("install_inputs") == [RUST_TOOLCHAIN_INSTALL],
        "needed_by": not spec.get("needed_by"),
    }
    for key, ok in shape.items():
        if not ok:
            failures.append(
                f"[platform.linux.tools.{name}] {key} is {spec.get(key)!r}: the "
                f"release rustup's proxy finds is read from {RUST_TOOLCHAIN_FILE}, "
                f"installed by `{install_head} ...`, linked at {RUSTUP_PROXY_PLACE} "
                f"with its cargo checked there, keyed by {RUST_TOOLCHAIN_INSTALL}, "
                f"and needed by every run")
    channel = pinned.get("channel")
    version = bx_tool_version(repo_root, spec)
    if version != channel:
        failures.append(
            f"[platform.linux.tools.{name}] resolves to Rust {version!r} and "
            f"{RUST_TOOLCHAIN_FILE} pins {channel!r}: the proxy would still install "
            f"the pinned release on first use")
    on_line = rust_install_parts(install)
    for key in ("components", "targets"):
        want = set(pinned.get(key) or [])
        if on_line[key] != want:
            failures.append(
                f"[platform.linux.tools.{name}] installs the {key} "
                f"{sorted(on_line[key])} and {RUST_TOOLCHAIN_FILE} lists "
                f"{sorted(want)}: the toolchain rustup's proxy finds is the one that "
                f"file asks for, so the proxy installs no missing part on first use "
                f"and the toolchain is the one any other checkout's rustup installs")
    return failures


def verus_rust_release(repo_root: Path) -> str | None:
    """The Rust release sce-build/src/formal/toolchain.json says Verus runs on."""
    manifest = repo_root / VERUS_MANIFEST
    if not manifest.is_file():
        return None
    return json.loads(manifest.read_text(encoding="utf-8")).get("verus", {}).get("toolchain")


def kani_rust_release(repo_root: Path) -> str | None:
    """The nightly sce-build/src/formal/toolchain.json says Kani runs on."""
    manifest = repo_root / KANI_MANIFEST
    if not manifest.is_file():
        return None
    return json.loads(manifest.read_text(encoding="utf-8")).get("kani", {}).get("toolchain")


def rust_toolchain_failures(repo_root: Path) -> list[str]:
    """What is wrong with the Rust toolchains bx.toml declares, as sentences."""
    failures: list[str] = []
    installed = {name: spec for name, spec in bx_tool_tables(repo_root).items()
                 if RUST_TOOLCHAIN_INSTALL in spec.get("install", "")}
    # The table linked into rustup's home is the proxy's release, held on its
    # own below; every other one is a toolchain a gate runs.
    proxied = {name: spec for name, spec in installed.items()
               if spec.get("prefix_link") == RUSTUP_PROXY_PLACE}
    tables = {name: spec for name, spec in installed.items() if name not in proxied}
    if not tables:
        return [f"bx.toml declares no Rust toolchain: no [platform.linux.tools.*] "
                f"table installs with {RUST_TOOLCHAIN_INSTALL}"]

    pin_text = (repo_root / RUST_TOOLCHAIN_PINS).read_text(encoding="utf-8")
    pins: dict[str, str] = {}
    nightly_pin = re.search(r'^SCE_RUST_NIGHTLY="([^"]+)"$', pin_text, re.M)
    if nightly_pin:
        pins["SCE_RUST_NIGHTLY"] = nightly_pin.group(1)
    else:
        failures.append(f"{RUST_TOOLCHAIN_PINS} has no SCE_RUST_NIGHTLY=\"...\" line")

    pinned = rust_toolchain_file(repo_root)
    channel = pinned.get("channel")
    if channel is None or not RUST_RELEASE.match(channel):
        failures.append(
            f"{RUST_TOOLCHAIN_FILE} pins {channel!r} on a `channel = \"...\"` line, "
            f"not a release such as 1.91.0: a channel that moves is a build no "
            f"one can repeat")
    else:
        pins["SCE_RUST_RELEASE"] = channel
    if re.search(r'^SCE_RUST_RELEASE="[0-9]', pin_text, re.M) \
            or RUST_TOOLCHAIN_FILE not in pin_text:
        failures.append(
            f"{RUST_TOOLCHAIN_PINS} does not read SCE_RUST_RELEASE from "
            f"{RUST_TOOLCHAIN_FILE}: a release written there too is a second pin, "
            f"and the gates would run one release while the tree builds with another")

    install_head = RUST_INSTALL_HEAD
    versions: dict[str, str] = {}
    for name, spec in sorted(tables.items()):
        version = bx_tool_version(repo_root, spec)
        if version is None:
            failures.append(f"[platform.linux.tools.{name}] resolves to no one version")
            continue
        versions[name] = version
        shape = {
            "install": spec.get("install", "").startswith(install_head),
            "path": spec.get("path") == RUST_TOOLCHAIN_PLACE + "/bin/cargo",
            "prefix_link": spec.get("prefix_link") == RUST_TOOLCHAIN_PLACE,
            "install_inputs": spec.get("install_inputs") == [RUST_TOOLCHAIN_INSTALL],
            "needed_by": bool(spec.get("needed_by")),
        }
        for key, ok in shape.items():
            if not ok:
                failures.append(
                    f"[platform.linux.tools.{name}] {key} is {spec.get(key)!r}: every "
                    f"Rust toolchain is installed by `{install_head} ...`, linked at "
                    f"{RUST_TOOLCHAIN_PLACE} where the gates look, keyed by "
                    f"{RUST_TOOLCHAIN_INSTALL}, and needed by the units named")
    failures.extend(rustup_proxy_failures(repo_root, proxied, pinned, install_head))

    by_version: dict[str, list[str]] = {}
    for name, version in versions.items():
        by_version.setdefault(version, []).append(name)
    for version, names in sorted(by_version.items()):
        if len(names) > 1:
            failures.append(
                f"Rust {version} is declared by {sorted(names)}: two tables of one "
                f"toolchain are two store entries linked at one place")

    def table_of(var: str):
        names = by_version.get(pins.get(var, ""), [])
        if not names:
            failures.append(f"no [platform.linux.tools.rust*] table declares "
                            f"{var} ({pins.get(var)}), so bx installs it nowhere")
        return names[0] if names else None

    release = table_of("SCE_RUST_RELEASE")
    nightly = table_of("SCE_RUST_NIGHTLY")
    if release and tables[release].get("version_file") != RUST_TOOLCHAIN_FILE:
        failures.append(f"[platform.linux.tools.{release}] does not read the release "
                        f"from {RUST_TOOLCHAIN_FILE}, the one line that pins it")
    if release:
        # What a checkout's rustup installs with the release, a build
        # machine's release has as well, or a gate passes on one and cannot
        # run on the other.
        on_line = rust_install_parts(tables[release].get("install", ""))
        for key, flag in (("components", "-c"), ("targets", "-t")):
            for item in sorted(set(pinned.get(key) or []) - on_line[key]):
                failures.append(
                    f"{RUST_TOOLCHAIN_FILE} lists {key[:-1]} {item!r} and the install "
                    f"line of [platform.linux.tools.{release}] has no `{flag} {item}`, "
                    f"so a build machine's release lacks what every other checkout's has")
    # The release Verus runs on (sce-build/src/formal/toolchain.json), which is no package's
    # and not this tree's: one table, read from the manifest that pins Verus.
    pins["VERUS_RUST"] = verus_rust_release(repo_root) or ""
    verus = table_of("VERUS_RUST")
    if verus and tables[verus].get("version_file") != VERUS_MANIFEST:
        failures.append(f"[platform.linux.tools.{verus}] does not read the release "
                        f"Verus runs on from {VERUS_MANIFEST}, which pins Verus")
    # The nightly Kani runs on, read the same way from the same pins.
    pins["KANI_RUST"] = kani_rust_release(repo_root) or ""
    kani = table_of("KANI_RUST")
    if kani and tables[kani].get("version_file") != KANI_MANIFEST:
        failures.append(f"[platform.linux.tools.{kani}] does not read the nightly "
                        f"Kani runs on from {KANI_MANIFEST}, which pins Kani")
    if nightly and tables[nightly].get("version_file") != RUST_TOOLCHAIN_PINS:
        failures.append(f"[platform.linux.tools.{nightly}] does not read the nightly "
                        f"from {RUST_TOOLCHAIN_PINS}, the one line that pins it")

    # The release each package declares, and a table for each, in both directions.
    declared = workspace_rust_versions(repo_root)
    if not declared:
        failures.append("no workspace package declares a rust-version, so the "
                        "MSRV tables below are held to nothing")
    wanted: dict[str, list[str]] = {}
    for version, packages in declared.items():
        release_of = msrv_release(version)
        if release_of is None:
            failures.append(f"rust-version {version!r} of {packages} is not a release")
        else:
            wanted.setdefault(release_of, []).extend(packages)
    msrv = {name: version for name, version in versions.items()
            if name not in (release, nightly, verus, kani)}
    for version in sorted(set(wanted) - set(msrv.values())):
        failures.append(
            f"{sorted(wanted[version])} declare rust-version {version} and no "
            f"[platform.linux.tools.rust*] table declares Rust {version}, so "
            f"`rust-version` could not run on any build machine")
    for name in sorted(n for n, v in msrv.items() if v not in wanted):
        failures.append(
            f"[platform.linux.tools.{name}] declares Rust {msrv[name]}, which no "
            f"workspace package names as its rust-version: a toolchain installed "
            f"for nothing, and a unit kept off every machine without it")

    # The units each table must be named by: the plan's unit for every gate,
    # and the gates whose scripts ask for a toolchain beyond the release.
    def asks(slug: str) -> set[str]:
        script = gate_script(repo_root, slug)
        if not script.is_file():
            return set()
        code = script_code(script)
        if "sce_rust_msrv_release" in code:
            return {"msrv"}
        if VERUS_JUDGE in code:
            return {"verus"}
        if KANI_JUDGE in code:
            # The judge of seams runs Kani on every body and Verus on each
            # body of a pure seam (docs/adr/0170, the amendment in order
            # step 7), so it needs the release of each.
            return {"kani", "verus"}
        if "sce_gate_require_rust " in code or "sce_gate_configure_wasm_tree" in code:
            return {"nightly"}
        return set()

    kind = {slug: asks(slug) for slug in GATES}
    lines = {}
    triggers = gate_triggers(repo_root)
    reads = gate_reads(repo_root)
    for slug in GATES:
        unit = plan_units({slug}, rust=pins.get("SCE_RUST_RELEASE", "0.0.0"),
                          head="0" * 40, triggers=triggers, reads=reads)
        lines[slug] = " ".join(unit[0]["argv"]) if unit else ""

    def named(name: str, line: str) -> bool:
        return any(e and e in line for e in tables[name].get("needed_by", []))

    for name in sorted(versions):
        if name == release:
            want_kind = None
        elif name == nightly:
            want_kind = "nightly"
        elif name == verus:
            # A gate whose script runs the judge of proofs (`VERUS_JUDGE`) or
            # of seams (`KANI_JUDGE`) needs the release Verus runs on.
            want_kind = "verus"
        elif name == kani:
            # A gate whose script runs the judge of seams (`KANI_JUDGE`)
            # needs the nightly Kani runs on, and no other does.
            want_kind = "kani"
        else:
            want_kind = "msrv"
        for slug in sorted(GATES):
            closure = {slug} | transitive_deps(slug)
            needs = want_kind is None or any(want_kind in kind[s] for s in closure)
            if needs and not named(name, lines[slug]):
                failures.append(
                    f"the unit `{lines[slug]}` needs [platform.linux.tools.{name}] "
                    f"and its needed_by {tables[name].get('needed_by')} does not "
                    f"name it, so bx may place it on a machine without that Rust")
            if not needs and named(name, lines[slug]):
                failures.append(
                    f"[platform.linux.tools.{name}]'s needed_by "
                    f"{tables[name].get('needed_by')} names the unit `{lines[slug]}`, "
                    f"which needs no such Rust, and keeps it off machines without it")
    if release and named(release, "bash scripts/gate --plan --all"):
        failures.append(f"[platform.linux.tools.{release}]'s needed_by names the plan "
                        f"command, which reads the pin and runs no compiler")

    # Nothing in the runner or a gate body installs any part of a toolchain.
    bodies = [repo_root / "scripts" / "gate"] + [gate_script(repo_root, s) for s in GATES]
    for body in bodies:
        if body.is_file() and RUSTUP_INSTALLS.search(script_code(body)):
            failures.append(
                f"{body.relative_to(repo_root)} installs a toolchain, a target or a "
                f"component through rustup; a build machine runs units side by side "
                f"in one rustup home, so what a gate needs is declared in bx.toml "
                f"and asked for through scripts/gates/lib.sh")
    return failures


# ── The Go release bx.toml declares ───────────────────────────────
#
# The Go modules declare a release (`go x.y.z` in each backends/go/*/go.mod)
# that the build machines' distribution Go is older than, and a run there
# relied on GOTOOLCHAIN=auto fetching it from the network at run time, which a
# machine that cannot fetch fails. So bx.toml declares the release as
# `[platform.linux.tools.go]`, installed by `scripts/install_go.sh` and chosen
# for a run by `sce_go_select` (scripts/lib/go_toolchain.sh). The claim has
# four halves that can each go stale without a gate turning red: the table
# reads the one go.mod line every module states, the install pins a digest for
# that release, the runs that start go choose it, and `needed_by` names exactly
# the units that start go. A unit it misses goes to a machine without the
# release; one it names for nothing is kept off such machines for nothing.
GO_TOOLCHAIN_INSTALL = "scripts/install_go.sh"
GO_TOOLCHAIN_LIB = "scripts/lib/go_toolchain.sh"
GO_VERSION_FILE = "backends/go/forge-runtime/go.mod"
GO_TOOLCHAIN_PLACE = "~/.local/share/go/{version}"
# The gates that start go, each with how. A gate whose script runs go itself is
# found by GO_COMMAND as well, so one added tomorrow cannot be missed here; the
# others start it through a program the scan cannot follow.
GO_GATES = {
    "forge-go": "runs `go test` over the forge runtime, and its generate.sh "
                "runs `go build`",
    "w3c-go": "runs `go test` over the generated W3C suite and the Go modules",
    "workspace-tests": "runs the sce-build tests and the C ABI suites that "
                       "build, vet and run Go (`forge_conformance` among them)",
    "forge-goldens": "runs `forge_conformance`, which builds and vets the Go "
                     "it writes",
    "mutation-rounds": "scripts/mutate builds a Go casefile's tests with "
                       "`go test -c`",
    "regen-reproduces": "runs every regeneration step, `forge-goldens` "
                        "among them",
}
# The actions of bx.toml whose run starts go, each with how.
GO_ACTIONS = {
    "capture-cbor-pin": "`go run` of the Go CBOR driver",
    "regen-forge-goldens": "`forge_conformance` builds and vets the Go it writes",
}
# The named commands of bx.toml whose run starts go, each with how. Such a
# command chooses the release on its own line (`sce_go_select`), which is what
# needed_by names it by.
GO_COMMANDS = {
    "verify": "`cargo test --workspace` runs the sce-build tests and the C ABI "
              "suites that build, vet and run Go",
}
# A go command in a script's code: a subcommand that builds or runs Go, or gofmt.
GO_COMMAND = re.compile(
    r"(?:^|[\s;&|(])go\s+(?:build|test|run|vet|generate|install|tool)\b|\bgofmt\b",
    re.M)


def bx_action_runs(repo_root: Path, kind: str = "actions") -> dict[str, str]:
    """The `run` line of each `[<kind>.<name>]` table of bx.toml, by name:
    the actions, or with `kind="commands"` the named commands.

    Read by its lines, as `bx_tool_tables` reads the tool tables: a run is one
    quoted string on one line.
    """
    runs: dict[str, str] = {}
    current = None
    for raw in (repo_root / "bx.toml").read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("["):
            header = re.fullmatch(rf"\[{re.escape(kind)}\.([A-Za-z0-9_.-]+)\]", line)
            current = header.group(1) if header else None
            continue
        pair = re.fullmatch(r"run\s*=\s*(['\"])(.*)\1", line)
        if current is not None and pair:
            runs[current] = pair.group(2)
    return runs


# ── What an action that builds the generator reads ────────────────
#
# An action of bx.toml whose run builds or runs the generator compiles in every
# file the generator witness names (`generator_witness_globs`: WITNESS_FILES,
# WITNESS_TREES, RUN_TIME_TREE and RUN_TIME_SCHEMAS of GENERATOR_WITNESS). bx
# keys the action's result on its `inputs`, so a member they leave out is an
# edit after which the action hands back the result of the generator before it.
# The inputs are written by hand, a block of them in each action, and the
# witness grows in its own file: on 2026-12-09 every action but one missed the
# eight modules of docs/formal the generator compiles in, the six crates it
# links beside the runtime and the content model, and eight of them named the
# Kotlin harness at a path it had left. Held here as a set inclusion, member by
# member and file by file, so a member added to the witness without its line in
# each block is refused by name.
#
# The one member left out on purpose is the generator's committed bootstrap:
# the tree the action named for it writes, whose bytes are a function of what
# every such action reads already (bx.toml, "WHAT LOOKS LIKE A READ-AFTER-WRITE
# AND IS NOT ONE"). Naming it would put every action in that action's chain. A
# bootstrap is held to be a witness member that its action writes, so the
# exemption cannot outlive either.
GENERATOR_BOOTSTRAP = {
    "backends/rust/runtime/generated/**": "regen-trees",
}
# A cargo command's package (`-p sce-build`, `--package=sce-build`).
_CARGO_PACKAGE = re.compile(r"(?:^|\s)(?:-p|--package)(?:\s+|=)([A-Za-z0-9_-]+)")
_CARGO_DEV_DEP_TABLE = re.compile(
    r"^\[(?:target\.[^\]]+\.)?dev-dependencies(?:\.[A-Za-z0-9_-]+)?\]\s*$")
_CARGO_PACKAGE_NAME = re.compile(r'^\s*name\s*=\s*"([^"]+)"')


# ── An action that checks: judged by a gate, never derived ────────────
#
# The landing queue derives the committed trees: `[land] derive` of bx.toml
# names the actions it runs on each candidate, and it commits what they changed
# (docs/adr/0097, the amendment of 2026-12-16). An action that writes nothing a
# change did not ask for is a check, and a check in the derive is time every
# landing its inputs reach spends writing nothing: measured 2026-12-16,
# `capture-cbor-pin` took 14 and 32 minutes of a 68 to 78 minute derive. Such
# an action is named here with the gate that judges it instead, and
# `check_action_failures` holds each pairing: the action is declared and not
# derived, the gate's script runs the action's `run`, and a workflow of the
# gate starts on every input the action declares, so the lane cannot miss a
# change the action would have seen. `a-check-is-judged-by-a-gate-and-not-derived`
# in the self-test runs it over the tree and over a table of its own.
CHECK_ACTIONS: dict[str, str] = {
    # It holds every case tests/forge/cbor_pin/captured.json pins and writes
    # only a case cases.json gains, which an author pins by running it
    # (docs/adr/0101).
    "capture-cbor-pin": "cbor-pin",
}


def bx_critical(repo_root: Path) -> list[str]:
    """The keys `critical` of bx.toml names, for which a release of bx that does
    not know one refuses the file; read by its lines, as `bx_land_derive`
    reads its list, before the file's first table. None where it names none."""
    named: list[str] = []
    open_list = False
    for raw in (repo_root / "bx.toml").read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("[") and not open_list:
            break
        listed = re.fullmatch(r"critical\s*=\s*(.*)", line)
        if listed or open_list:
            value = listed.group(1) if listed else line
            named.extend(re.findall(r'"([^"]*)"', value))
            open_list = not value.endswith("]")
    return named


def bx_land_derive(repo_root: Path) -> list[str]:
    """The actions `derive` of bx.toml's `[land]` table names, read by its
    lines as `bx_action_tables` reads an action's lists; none where bx.toml
    has no `[land]` table or the table no `derive`."""
    derive: list[str] = []
    in_land = False
    open_list = False
    for raw in (repo_root / "bx.toml").read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if open_list:
            derive.extend(re.findall(r'"([^"]*)"', line))
            if line.endswith("]"):
                open_list = False
            continue
        if line.startswith("["):
            in_land = line == "[land]"
            continue
        listed = re.fullmatch(r"derive\s*=\s*(.*)", line) if in_land else None
        if listed:
            value = listed.group(1)
            derive.extend(re.findall(r'"([^"]*)"', value))
            open_list = not value.endswith("]")
    return derive


def check_action_failures(repo_root: Path, pairs=None, tables=None,
                          derive=None, gates=None, script_of=None,
                          paths_of=None) -> list[str]:
    """What breaks a pairing of `CHECK_ACTIONS` (or `pairs`, action to gate),
    each failure one sentence. `tables` (`bx_action_tables`), `derive`
    (`bx_land_derive`), `gates` (`GATES`), `script_of` (a slug's script
    code, `script_code`) and `paths_of` (a workflow's `paths:` globs,
    `workflow_paths`) default to the tree's, and the self-test hands its own.
    """
    pairs = CHECK_ACTIONS if pairs is None else pairs
    tables = bx_action_tables(repo_root) if tables is None else tables
    derive = bx_land_derive(repo_root) if derive is None else derive
    gates = GATES if gates is None else gates
    if script_of is None:
        def script_of(slug):
            path = gate_script(repo_root, slug)
            return script_code(path) if path.is_file() else ""
    if paths_of is None:
        def paths_of(name):
            return workflow_paths(repo_root, name)
    failures = []
    for action, slug in sorted(pairs.items()):
        table = tables.get(action)
        if table is None:
            failures.append(f"{action} is paired with the gate {slug} and "
                            f"bx.toml declares no [actions.{action}]")
            continue
        if action in derive:
            failures.append(f"[land] derive names {action}, a check: every "
                            f"landing its inputs reach would run it to write "
                            f"nothing, where the gate {slug} judges it")
        spec = gates.get(slug)
        if spec is None:
            failures.append(f"{action} is judged by {slug}, which is no gate")
            continue
        if not table["run"] or table["run"] not in script_of(slug):
            failures.append(f"the script of {slug} does not run "
                            f"`{table['run']}`, the run of [actions.{action}]")
        workflows = spec.get("workflows", [])
        started = {glob for name in workflows for glob in paths_of(name)}
        if not workflows:
            failures.append(f"{slug} judges {action} and names no workflow")
        elif "**" not in started:
            missed = [glob for glob in table["inputs"] if glob not in started]
            if missed:
                failures.append(f"no workflow of {slug} ({workflows}) starts "
                                f"on {missed}, input(s) of [actions.{action}]: "
                                f"a change there moves what the action checks "
                                f"and starts no lane that checks it")
    return failures


# ── The oracles an action writes, judged by a gate ────────────────
#
# A gate that names an action in `oracles_written_by` judges what the action
# writes, the oracles a test reads ("The oracles an action writes, judged by a
# gate" in trigger_globs.py). The pairing holds when the action is declared and
# reads and writes something, the landing queue's derive does not run it (the
# queue would write the oracles the gate then judges), the gate is one a
# landing judges, keeps its pass and is keyed, its trigger holds every pattern
# the action declares, and its script runs, without `UPDATE_GOLDEN`, a test
# the action's run runs. `a-gate-judges-the-oracles-an-action-writes` in the
# self-test holds it of the tree and of tables of its own.


def oracle_gate_failures(repo_root: Path, gates=None, tables=None, derive=None,
                         script_of=None, run_text_of=None,
                         triggers=None) -> list[str]:
    """What breaks a gate's `oracles_written_by` pairing, each failure one
    sentence. `gates` (`GATES`), `tables` (`bx_action_tables`), `derive`
    (`bx_land_derive`), `script_of` (a slug's script code), `run_text_of`
    (the text an action's run runs: the script it names, or the run itself)
    and `triggers` (a slug's trigger globs, `triggers_of`) default to the
    tree's, and the self-test hands its own."""
    gates = GATES if gates is None else gates
    tables = bx_action_tables(repo_root) if tables is None else tables
    derive = bx_land_derive(repo_root) if derive is None else derive
    if script_of is None:
        def script_of(slug):
            path = gate_script(repo_root, slug)
            return script_code(path) if path.is_file() else ""
    if run_text_of is None:
        def run_text_of(run):
            words = run.split()
            path = repo_root / words[0] if words else None
            if path is not None and path.is_file():
                return path.read_text(encoding="utf-8")
            return run + "\n"
    if triggers is None:
        def triggers(slug):
            return trigger_globs.triggers_of(repo_root, gates[slug])

    def named_tests(text):
        return {(command.crates, command.tests)
                for command in cargo_commands_in(repo_root, text)
                if command.kind == "test" and command.crates and command.tests}

    failures = []
    for slug, spec in sorted(gates.items()):
        action = spec.get("oracles_written_by")
        if not action:
            continue
        table = tables.get(action)
        if table is None:
            failures.append(f"{slug} judges the oracles of {action} and bx.toml "
                            f"declares no [actions.{action}]")
            continue
        if not table["inputs"] or not table["outputs"]:
            failures.append(f"[actions.{action}] declares no inputs or no "
                            f"outputs, so nothing says what {slug} is keyed on "
                            f"or what it judges")
        if action in derive:
            failures.append(f"[land] derive names {action}, whose outputs are "
                            f"the oracles {slug} judges: the queue would write "
                            f"them and then judge what it wrote")
        if spec.get("ci_only"):
            failures.append(f"{slug} judges the oracles of {action} and is "
                            f"`ci_only`, so no landing judges them")
        if spec.get("cache") is not True or spec.get("inputs") is None:
            failures.append(f"{slug} judges the oracles of {action} and keeps "
                            f"no pass keyed on what the action reads, so every "
                            f"landing runs it whatever it changes")
        own = set(triggers(slug))
        missed = [p for p in table["inputs"] + table["outputs"] if p not in own]
        if missed:
            failures.append(f"the trigger of {slug} misses {missed}, declared "
                            f"by [actions.{action}]: a change there moves what "
                            f"{slug} judges and selects no run of it")
        script = script_of(slug)
        if "UPDATE_GOLDEN" in script:
            failures.append(f"the script of {slug} names UPDATE_GOLDEN, so it "
                            f"writes the oracles it is there to judge")
        gate_tests = named_tests(script)
        action_tests = named_tests(run_text_of(table["run"]))
        if not gate_tests or not gate_tests <= action_tests:
            failures.append(f"the script of {slug} runs no test of those "
                            f"`{table['run']}` runs ({sorted(gate_tests)} "
                            f"against {sorted(action_tests)})")
    return failures


# ── The generator is built once for a landing ─────────────────────────
#
# A landing runs the generator in the actions of `[land] derive` and in the units
# of the gates it plans. Each had it compiled in whatever slot or image it landed
# in: measured on landing item 920 (2026-12-17), ten of sixteen actions compiled
# the same sce-codegen in 2m49s to 3m59s each, about 31 of the 45 minutes the
# actions worked, and in item 974 the image of `formal-isolation` compiled it
# from nothing and ran out of its memory doing it. So bx builds it once, as the
# product of the action `GENERATOR_PRODUCT` of bx.toml (bx RFC 0105), and every
# such run is given it: an action by an input that names the file, a unit by the
# `uses` of its gate's entry ("What a unit is given ready made" in
# gate_table.py), both where scripts/lib/sce_codegen.sh looks first
# (docs/adr/0097, the amendment "the generator is built once for a landing").
#
# Nothing fails where a run is left out: each finds no generator given, builds
# one, and comes out right. The landing is only slower, or the unit out of the
# memory it was placed for, which is why it is held here.
# `the-generator-is-built-once-for-a-landing` in the self-test runs the
# functions below over the tree and over tables of its own.
#
# Every one of those runs is keyed on the product's bytes, so two builds of one
# source that differed would start each again. bx can tell, by making a product
# in two copies where its action does not say `reproducible = false`, one after
# the other in the landing that makes it. That is the second compile the product
# is there to spare, so the gate `GENERATOR_REPRODUCTION` compares two builds
# instead, on hosted CI. One of the two does it and not both
# (`product_comparison_failures`; `the-generators-bytes-are-compared-once` in
# the self-test, which runs the gate over a build of its own as well).
GENERATOR_PRODUCT = "sce-codegen"
GENERATOR_REPRODUCTION = "codegen-reproduces"
GENERATOR_LOCATOR = "scripts/lib/sce_codegen.sh"
_GENERATOR_PLACE = re.compile(r'^SCE_CODEGEN_PRODUCT="([^"]+)"$', re.M)


def generator_place(repo_root: Path) -> str:
    """The path a run looks for the generator it was given at, as the locator
    names it (`SCE_CODEGEN_PRODUCT`); "" where it names none."""
    found = _GENERATOR_PLACE.search(
        (repo_root / GENERATOR_LOCATOR).read_text(encoding="utf-8"))
    return found.group(1) if found else ""


def product_comparison_failures(action, gate, script: str, lanes) -> list[str]:
    """Why the bytes of the product `action` (of `bx_action_tables`) makes are
    not compared by one of the two that can, each reason one sentence: bx, in the
    landing that makes it, where the action does not say `reproducible =
    false`; and the gate `GENERATOR_REPRODUCTION`, whose entry is `gate` (None
    where the table has none), `script` its code, and `lanes` the lines of its
    workflows, by their paths."""
    if action.get("reproducible") is not False:
        return [] if gate is None else [
            f"[actions.{GENERATOR_PRODUCT}] of bx.toml does not say reproducible = "
            f"false, so a landing makes the product twice and bx compares the "
            f"bytes, and {GENERATOR_REPRODUCTION} compares them too"]
    if gate is None:
        return [f"[actions.{GENERATOR_PRODUCT}] of bx.toml says reproducible = "
                f"false and there is no gate {GENERATOR_REPRODUCTION}, so nothing "
                f"compares two builds of the generator"]
    failures = []
    if not gate.get("ci_only"):
        failures.append(f"{GENERATOR_REPRODUCTION} is not `ci_only`, so a landing "
                        f"compiles the generator twice more to compare it")
    if action["run"] not in script:
        failures.append(f"the script of {GENERATOR_REPRODUCTION} does not run "
                        f"{action['run']}, which makes the product, so it compares "
                        f"two of something else")
    nightly = 0
    for rel, lines in sorted(lanes.items()):
        nightly += any(re.match(r"^\s+- cron:\s", line) for line in lines)
        failures.extend(
            f"{rel}:{i} compiles through the shared compile cache, which hands "
            f"the second build the objects of the first"
            for i, line in enumerate(lines, 1) if COMPILE_CACHE_USES.match(line))
    if not nightly:
        failures.append(f"no workflow of {GENERATOR_REPRODUCTION} runs on a "
                        f"schedule, and its paths leave out the sources of the "
                        f"generator, so an edit of one is never judged")
    return failures


def uses_failures(table, tables, script_of) -> list[str]:
    """What breaks a `uses` of the gate table `table`, each failure one
    sentence: a name that is no action of `tables` (`bx_action_tables`) that
    makes products; a figure that is none of `USED_FIGURES` or not under the
    gate's own; and figures without a script (`script_of`, a slug's code) that
    asks what it was given (`sce_gate_uses`), or the other way round, since a
    script that does not ask does what it always did."""
    failures = []
    for slug, spec in sorted(table.items()):
        uses = spec.get("uses", {})
        script = script_of(slug)
        if not isinstance(uses, dict) or not all(
                isinstance(figures, dict) for figures in uses.values()):
            failures.append(f"{slug} declares uses={uses!r}; it maps each action "
                            f"to the figures that are smaller where the gate is "
                            f"given what it makes")
            continue
        for action, figures in sorted(uses.items()):
            if not tables.get(action, {}).get("products"):
                failures.append(f"{slug} uses {action}, which is no action of "
                                f"bx.toml that makes products")
            for key, value in sorted(figures.items()):
                if key not in gate_table.USED_FIGURES:
                    failures.append(f"{slug} says {key} of a unit given {action}, "
                                    f"and only {gate_table.USED_FIGURES} are asked")
                elif not value < (spec.get(key) or 0):
                    failures.append(f"{slug} given {action} has {key}={value!r}, "
                                    f"which is not under its own {spec.get(key)!r}")
            if bool(figures) != (f"sce_gate_uses {action}" in script):
                failures.append(
                    f"{slug} "
                    + (f"has smaller figures where it is given {action}, and its "
                       f"script never asks `sce_gate_uses {action}`, so it does "
                       f"there what it does anywhere" if figures else
                       f"asks `sce_gate_uses {action}` and its entry gives no "
                       f"figure of what it does then"))
    return failures


def generator_use_failures(repo_root: Path, place: str, tables, derive, table,
                           runs, script_of) -> list[str]:
    """Each run of a landing that would build a generator of its own, as a
    sentence: the action `GENERATOR_PRODUCT` of `tables` not making the file
    `place`; an action of `derive` that runs the generator
    (`builds_the_generator`) and has no input that names it; a gate of `table`
    a landing plans (not `ci_only`) whose unit runs it (`runs`, asked of a
    slug) and whose `uses` does not name the action; and a gate that names it
    while its script (`script_of`) takes the generator from cargo's own place,
    where nothing given is looked for."""
    failures = []
    made = tables.get(GENERATOR_PRODUCT, {}).get("products", [])
    if made != [place]:
        failures.append(f"[actions.{GENERATOR_PRODUCT}] of bx.toml makes {made}, "
                        f"and a run looks for the generator it was given at "
                        f"{place!r} ({GENERATOR_LOCATOR})")
    tracked = set(tracked_paths(repo_root))
    packages = cargo_package_dirs(repo_root)
    for name in derive:
        action = tables.get(name)
        if action is None or not builds_the_generator(
                repo_root, action["run"], tracked, packages):
            continue
        if not any(glob_to_regex(p).match(place) for p in action["inputs"]):
            failures.append(f"[actions.{name}], which [land] derive names, runs "
                            f"the generator and none of its inputs names {place}, "
                            f"so a landing compiles the generator once more in it")
    own_place = shell_functions_reaching(
        script_code(repo_root / "scripts/gates/lib.sh"),
        {"sce_codegen_require_built"})
    for slug, spec in sorted(table.items()):
        if GENERATOR_PRODUCT not in spec.get("uses", {}):
            if not spec.get("ci_only") and runs(slug):
                failures.append(f"a landing plans {slug}, whose unit runs the "
                                f"generator, and its uses does not name "
                                f"{GENERATOR_PRODUCT}, so the unit compiles one "
                                f"of its own")
            continue
        script = script_of(slug)
        beside = sorted(own_place & set(re.findall(r"\w+", script)))
        if "target/debug/sce-codegen" in script:
            beside.append("target/debug/sce-codegen")
        if beside:
            failures.append(f"{slug} is given the generator at {place} and its "
                            f"script takes it from where cargo puts it "
                            f"({', '.join(beside)}), which a unit that was given "
                            f"one does not build")
    return failures


# The words of a shell line that name a variable a gate keeps a build tree in,
# and the value such a variable is given as text (a default counts:
# `"${SCE_W3C_BUILD_DIR:-build}"` is `build`).
_BUILD_TREE_NAMED = re.compile(r'"\$(\w*BUILD_DIR)"')
_BUILD_TREE_VALUE = re.compile(
    r'^\s*(?:local\s+)?(\w*BUILD_DIR)="(?:\$\{\w+:-)?([^"${}]+)\}?"', re.M)


def tagged_build_trees(repo_root: Path) -> tuple[set[str], set[str]]:
    """The directories of the checkout a build tags as a cache (`CACHEDIR.TAG`):
    cargo's `target`, and each one a gate hands a function of the gate library
    that reaches `sce_cachedir_tag`. The second set is the variables so handed
    that no line gives a value as text."""
    library = script_code(repo_root / "scripts/gates/lib.sh")
    tagging = shell_functions_reaching(library, {"sce_cachedir_tag"})
    calls = re.compile(r"\b(?:" + "|".join(sorted(tagging)) + r")\b([^\n]*)")
    trees, unread = {"target"}, set()
    for script in sorted((repo_root / "scripts/gates").glob("*.sh")):
        text = script_code(script).replace("\\\n", " ")
        values: dict[str, set[str]] = {}
        for name, value in _BUILD_TREE_VALUE.findall(library + "\n" + text):
            values.setdefault(name, set()).add(value)
        for call in calls.finditer(text):
            for name in _BUILD_TREE_NAMED.findall(call.group(1)):
                trees |= values.get(name, set())
                if name not in values:
                    unread.add(f"{name} in scripts/gates/{script.name}")
    return trees, unread


def product_place_failures(repo_root: Path, place: str, trees) -> list[str]:
    """Why bx would not take a product at `place` in a checkout whose build
    trees are `trees` (bx RFC 0105, 4.3), each reason one sentence: a directory
    tagged as a cache holds it; git does not ignore it; or git tracks a file in
    its directory, which bx lays read-only."""
    failures = [f"{place} lies under {tree}/, which a build tags as a cache "
                f"(CACHEDIR.TAG)" for tree in sorted(trees)
                if f"{place}/".startswith(f"{tree}/")]
    if failures:
        # Refused whatever git says, and git may have no answer: a checkout can
        # keep a build tree as a link, and git reads no path behind one.
        return failures
    ignored = subprocess.run(["git", "check-ignore", "-q", "--", place],
                             cwd=repo_root, capture_output=True, check=False)
    if ignored.returncode != 0:
        failures.append(f"git does not ignore {place}, so the file would be a "
                        f"change of the tree that is given it")
    held = tracked_paths(repo_root, posixpath.dirname(place) or place)
    if held:
        failures.append(f"git tracks {held[0]}, beside {place}")
    return failures


_SOURCED_BESIDE = re.compile(r'\$\(dirname "\$\{BASH_SOURCE\[0\]\}"\)/([\w./-]+)')


def generator_product_reads(repo_root: Path, run: str) -> list[str]:
    """The tracked files the build `run` of the generator has to find, sorted,
    less its bootstrap (`GENERATOR_BOOTSTRAP`): what the build compiles
    (`built_inputs`), what cargo reads of each package to load the workspace
    (`cargo_package_load_reads`, with `cargo_named_targets` in place of its
    listings), the release rustup reads, and the scripts the run names and
    those source. The rest of a crate that has a build script, which cargo
    fingerprints whole (`built_reads`), is not among them: cargo takes the
    files of a package from git, and the copy an action runs in is a repository
    of its inputs alone, so what they leave out is not looked for there."""
    tracked = tracked_paths(repo_root)
    names = set(tracked)
    patterns = built_inputs(repo_root, "sce-codegen") + [
        p for package in trigger_globs.cargo_loaded_packages(repo_root)
        for p in trigger_globs.cargo_package_load_reads(repo_root, package)
        if not p.endswith("/")]
    wide = [glob_to_regex(p) for p in patterns if "*" in p]
    files = {p for p in tracked if any(r.match(p) for r in wide)}
    files |= names & {*patterns, "rust-toolchain.toml",
                      *trigger_globs.cargo_named_targets(repo_root)}
    pending = named_files_in(run, names)
    while pending:
        script = pending.pop()
        if script in files:
            continue
        files.add(script)
        text = shell_code((repo_root / script).read_text(encoding="utf-8"))
        for line in text.splitlines():
            if line.lstrip().startswith("source "):
                pending.extend(named_files_in(line, names))
                pending.extend(
                    posixpath.join(posixpath.dirname(script), beside)
                    for beside in _SOURCED_BESIDE.findall(line))
    bootstrap = [glob_to_regex(p) for p in GENERATOR_BOOTSTRAP]
    return sorted(f for f in files if not any(r.match(f) for r in bootstrap))


def generator_product_input_failures(repo_root: Path, action) -> list[str]:
    """Where the inputs of `action`, the table that makes the generator, are
    not exactly `generator_product_reads`, a sentence each way. bx runs it in a
    copy that holds its inputs and nothing else, so a file left out fails the
    first run that has to make the generator. And bx keeps the generator by the
    content of its inputs, so a file that is none of the build's gives the
    product another key whenever it moves: a generator a session built is then
    not the landing's, and one that moves with every commit would leave no
    product to find at all."""
    held = [glob_to_regex(p) for p in action["inputs"]]
    reads = set(generator_product_reads(repo_root, action["run"]))
    named = {f for f in tracked_paths(repo_root) if any(r.match(f) for r in held)}
    failures = []
    for files, what in (
            (sorted(reads - named), "leave out {} file(s) its build opens"),
            (sorted(named - reads), "name {} file(s) its build does not open, "
                                    "each of which moves its key")):
        if files:
            failures.append(
                f"the inputs of [actions.{GENERATOR_PRODUCT}] "
                f"{what.format(len(files))}: {', '.join(files[:8])}"
                f"{', ...' if len(files) > 8 else ''}")
    return failures


# The key of bx.toml that names a producing action's bootstrap, as `critical`
# names it.
BOOTSTRAP_KEY = "actions.*.bootstrap"


def generator_bootstrap_failures(action, critical) -> list[str]:
    """Where bx.toml does not say what `action`, the table that makes the
    generator, is built from that its readers write, a sentence each: its
    `bootstrap` is not `GENERATOR_BOOTSTRAP`, so the copy it runs in lacks a
    tree the build opens or the key holds one it does not; or `critical` does
    not name the key, so a release of bx that does not know it would build
    without the tree instead of refusing."""
    failures = []
    if action.get("bootstrap", []) != list(GENERATOR_BOOTSTRAP):
        failures.append(
            f"[actions.{GENERATOR_PRODUCT}] of bx.toml has the bootstrap "
            f"{action.get('bootstrap', [])}, and what its readers write and it is "
            f"compiled from is {list(GENERATOR_BOOTSTRAP)}")
    if BOOTSTRAP_KEY not in critical:
        failures.append(
            f"critical of bx.toml does not name {BOOTSTRAP_KEY}, so a release of bx "
            f"that does not know the key builds the generator without its bootstrap "
            f"and keeps it by a key that does not say so")
    return failures


# ── A gate that compiles the generator says why ───────────────────────
#
# `codegen-build` builds the generator, and a gate that runs its program names
# that gate in `deps`, so the two are one unit of a plan, in one copy of the tree
# and one target directory (`plan_units`). A gate a landing judges whose own
# script compiles the generator into code either does the same, directly or
# through another gate, or says in its entry why it compiles its own
# (`compiles_generator_apart`). The generator is the longest compile a landing
# has: in the one of 2026-12-25 `codegen-build` took 228.7 s and
# `forge-goldens`, whose test compiles it again, 490.4 s, and nothing asked why.
#
# A dependency is the answer where cargo takes what the build left, which it does
# for a crate whose profile, features and dependencies are the same. Where it
# takes next to nothing, a dependency adds the whole build to the unit, and the
# reason is the answer (docs/adr/0196, the amendment of 2026-12-25 on the
# generator, has the counts of one case).
#
# Which gates they are is read off their scripts' cargo commands
# (`compiles_the_generator`, "What compiles the generator" in
# trigger_globs.py), so a gate that starts to is asked on the commit that has it.
# A `ci_only` gate is not asked: hosted CI runs it as a job of its own, with
# nothing beside it to take a build from. It is asked on the commit that has a
# landing judge it.
# `a-gate-that-compiles-the-generator-says-why` in the self-test runs it over the
# tree and over tables of its own.


def generator_compile_failures(repo_root: Path, table=None, script_of=None) -> list[str]:
    """What `a-gate-that-compiles-the-generator-says-why` refuses, as
    sentences: a gate of `table` (GATES, by default) a landing judges whose
    script compiles the generator (`compiles_the_generator`), that depends on
    `codegen-build` nowhere and gives no reason in `compiles_generator_apart`;
    and a reason that excuses nothing, because the gate is `ci_only`, compiles
    no generator or depends on `codegen-build`, or because it says none.
    `script_of` answers a gate's script with what it sources by name, by
    default from the tree."""
    table = GATES if table is None else table
    if script_of is None:
        tracked = set(tracked_paths(repo_root))

        def script_of(slug):
            return script_with_sources(repo_root, f"scripts/gates/{slug}.sh",
                                       tracked) or ""
    failures = []
    for slug, spec in sorted(table.items()):
        why = spec.get("compiles_generator_apart")
        if slug == "codegen-build" or (spec.get("ci_only") and why is None):
            continue
        compiling = [command for command in cargo_commands_in(repo_root, script_of(slug))
                     if compiles_the_generator(repo_root, command)]
        joined = "codegen-build" in transitive_deps(slug, table)
        if why is None:
            if compiling and not joined:
                failures.append(
                    f"{slug}: its script's cargo {compiling[0].kind} compiles the "
                    f"generator, which codegen-build builds: declare "
                    f"deps=['codegen-build'], or say in compiles_generator_apart "
                    f"why it compiles its own")
            continue
        excused = ("is `ci_only`, which this asks nothing of" if spec.get("ci_only")
                   else "compiles no generator" if not compiling
                   else "depends on codegen-build" if joined else None)
        if excused:
            failures.append(f"{slug}: declares compiles_generator_apart and "
                            f"{excused}, so it excuses nothing")
        elif not isinstance(why, str) or len(why.strip()) < 30:
            failures.append(f"{slug}: declares compiles_generator_apart={why!r}; "
                            f"it says why this gate compiles its own generator")
    return failures


# A function of the gate library a script calls, and those that judge nothing of
# their own: two run a command and report it, one asks what the unit was given,
# and two end the gate with what the lines before them found.
GATE_FUNCTION = re.compile(r"\bsce_gate_[a-z0-9_]+")
GATE_JUDGES_NOTHING = {"sce_gate_tested", "sce_gate_fail", "sce_gate_uses",
                       "sce_gate_cannot_run", "sce_gate_judged"}


def reached_beside(repo_root: Path, globs, by) -> list[str]:
    """What `globs` reach and none of `by` does, sorted: tracked files, and
    under each pattern with a wildcard a file that is new there."""
    mine = [glob_to_regex(g) for g in globs]
    theirs = [glob_to_regex(g) for g in by]
    paths = {p for p in tracked_paths(repo_root) if any(r.match(p) for r in mine)}
    paths |= {g.replace("**", "new/file").replace("*", "new") for g in globs}
    return sorted(p for p in paths if not any(r.match(p) for r in theirs))


def prerequisite_failures(repo_root: Path, table=None, script_of=None,
                          triggers=None, actions=None, derive=None) -> list[str]:
    """What `a-prerequisite-says-what-judges-it` refuses, as sentences ("A
    prerequisite is run for the gates that need it"): a `judged_by` of `table`
    (GATES, by default) that is no map of judges to words, on a gate no run
    needs it from, that names what is no judge of it in a landing or after
    one, that leaves a path, a cargo command or a check of its script to
    none, or that rests on an action alone. `script_of` answers a gate's
    script by name, `triggers` are `gate_triggers`' answer, `actions` and
    `derive` bx.toml's (`bx_action_tables`, `bx_land_derive`), each by
    default the tree's."""
    table = GATES if table is None else table
    triggers = gate_triggers(repo_root) if triggers is None else triggers
    actions = bx_action_tables(repo_root) if actions is None else actions
    derive = bx_land_derive(repo_root) if derive is None else derive
    if script_of is None:
        def script_of(slug):
            path = gate_script(repo_root, slug)
            return script_code(path) if path.is_file() else ""

    def commands_in(text):
        return {(command.kind, command.crates, command.in_workspace,
                 command.tests, command.features)
                for command in cargo_commands_in(repo_root, text)}

    def checks_in(slug):
        return set(GATE_FUNCTION.findall(script_of(slug))) - GATE_JUDGES_NOTHING

    tracked = set(tracked_paths(repo_root))
    failures = []
    for slug, spec in sorted(table.items()):
        judges = spec.get("judged_by")
        if judges is None:
            continue
        if not isinstance(judges, dict) or not judges or not all(
                isinstance(what, str) and len(what.strip()) >= 30
                for what in judges.values()):
            failures.append(f"{slug}: declares judged_by={judges!r}; it maps each "
                            f"judge to what of this gate it judges, in words")
            continue
        if spec.get("ci_only"):
            failures.append(f"{slug}: declares judged_by and is `ci_only`, which "
                            f"no landing runs, so there is nothing to answer for")
        if not any(slug in transitive_deps(other, table) for other in table):
            failures.append(f"{slug}: declares judged_by and no gate depends on "
                            f"it, so nothing but its own name would run it")
        ran, checked = set(), set()
        landing = hosted = derived = False
        for judge in judges:
            other = table.get(judge)
            if other is not None and other.get("ci_only"):
                hosted = True
                if slug not in transitive_deps(judge, table):
                    failures.append(f"{slug}: is judged by {judge}, which is "
                                    f"`ci_only` and does not depend on it, so "
                                    f"hosted CI's run of {judge} runs no {slug}")
                left = [reached_beside(repo_root, triggers[slug],
                                       workflow_paths(repo_root, workflow))
                        for workflow in other.get("workflows", [])
                        if "push" in workflow_runs_after_landing(repo_root, workflow)]
                if [] not in left:
                    failures.append(
                        f"{slug}: is judged by {judge} after a landing, and no "
                        f"workflow of it starts on main for "
                        f"{min(left, key=len)[0] if left else 'any change'}")
            elif other is not None:
                landing = True
                if other.get("judged_by") or other.get("nothing_to_judge_without"):
                    failures.append(f"{slug}: is judged by {judge}, which a landing "
                                    f"that reaches it may not run itself")
                left = reached_beside(repo_root, triggers[slug], triggers[judge])
                if left:
                    failures.append(f"{slug}: is judged by {judge}, whose triggers "
                                    f"do not cover {left[0]}"
                                    + (f" and {len(left) - 1} more"
                                       if len(left) > 1 else ""))
                ran |= commands_in(script_of(judge))
                checked |= checks_in(judge)
            elif judge in actions:
                derived = True
                made = actions[judge].get("products", [])
                if not any(glob_to_regex(pattern).match(product) for product in made
                           for name in derive if name in actions
                           for pattern in actions[name]["inputs"]):
                    failures.append(
                        f"{slug}: is judged by the action {judge}, "
                        + ("whose product no action of bx.toml's [land] derive "
                           "reads, so no landing runs it" if made else
                           "which makes no product: it compiles only where it is "
                           "given no generator, if it compiles one at all"))
                left = reached_beside(
                    repo_root, generator_witness_globs(repo_root),
                    [*actions[judge]["inputs"], *actions[judge].get("bootstrap", [])])
                if left:
                    failures.append(f"{slug}: is judged by the action {judge}, "
                                    f"whose inputs and bootstrap do not hold "
                                    f"{left[0]}, which the generator compiles in")
                # Its own script, not what that sources: the locator holds the
                # command for whoever is given no generator.
                for script in named_files_in(actions[judge]["run"], tracked):
                    ran |= commands_in(
                        (repo_root / script).read_text(encoding="utf-8"))
            else:
                failures.append(f"{slug}: is judged by {judge}, which is neither a "
                                f"gate nor an action of bx.toml")
        if not landing:
            failures.append(f"{slug}: no gate a landing judges is among what "
                            f"judges it ({', '.join(judges)})")
        if derived and not hosted:
            failures.append(f"{slug}: an action judges it, which builds in its own "
                            f"way and never by this gate's script, and no "
                            f"`ci_only` gate is named for what that leaves")
        for command in sorted(commands_in(script_of(slug)) - ran, key=str):
            failures.append(f"{slug}: its script's cargo {command[0]} of "
                            f"{' '.join(command[1] or ('the workspace',))} is run "
                            f"by none of what judges it in a landing")
        for check in sorted(checks_in(slug) - checked):
            failures.append(f"{slug}: its script calls {check}, and no gate that "
                            f"judges it in a landing does")
    return failures


def cargo_package_dirs(repo_root: Path) -> dict[str, str]:
    """The directory of each package of the workspace, by the name its
    manifest's `[package]` table gives it (`sce-build`: `sce-build`)."""
    dirs: dict[str, str] = {}
    for manifest in cargo_workspace_manifests(repo_root):
        try:
            text = (repo_root / manifest).read_text(encoding="utf-8")
        except OSError:
            continue
        table = ""
        for line in text.splitlines():
            stripped = line.strip()
            if stripped.startswith("["):
                table = stripped
                continue
            found = _CARGO_PACKAGE_NAME.match(line)
            if table == "[package]" and found:
                dirs[found.group(1)] = posixpath.dirname(manifest) or "."
                break
    return dirs


def cargo_dev_path_deps(repo_root: Path, crate: str) -> list[str]:
    """The directories of the path dependencies `crate/Cargo.toml` names
    under `[dev-dependencies]`: what `cargo test` of the crate compiles
    beside its dependencies (`cargo_path_deps`)."""
    try:
        text = (repo_root / crate / "Cargo.toml").read_text(encoding="utf-8")
    except OSError:
        return []
    found: list[str] = []
    in_deps = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("["):
            in_deps = bool(_CARGO_DEV_DEP_TABLE.match(stripped))
            continue
        if in_deps and not stripped.startswith("#"):
            found.extend(posixpath.normpath(f"{crate}/{rel}")
                         for rel in re.findall(r'\bpath\s*=\s*"([^"]+)"', stripped))
    return found


def run_texts(repo_root: Path, run: str, tracked) -> list[str]:
    """What the run line of an action runs, as text: the line, and the code of
    each script it names with what that script sources
    (`script_with_sources`)."""
    texts = [run]
    for script in named_files_in(run, tracked):
        text = script_with_sources(repo_root, script, tracked)
        if text is not None:
            texts.append(shell_code(text))
    return texts


def builds_the_generator(repo_root: Path, run: str, tracked, packages) -> bool:
    """Whether a run builds or runs the generator: the run line, or the code
    of a script it names and of what that script sources
    (`script_with_sources`), names the generator (`NAMES_THE_GENERATOR`) or
    hands cargo a package whose build compiles the generator crate.

    A package's dev-dependencies count as well as its dependencies: `cargo
    test` compiles them, and naming more than a build reads costs the action a
    result it could have kept, never a stale one.
    """
    for text in run_texts(repo_root, run, tracked):
        if NAMES_THE_GENERATOR.search(text):
            return True
        for package in _CARGO_PACKAGE.findall(text):
            crate = packages.get(package)
            if crate is None:
                continue
            crates = [crate] + cargo_path_deps(repo_root, crate) \
                + cargo_dev_path_deps(repo_root, crate)
            if "sce-build" in cargo_build_closure(repo_root, crates):
                return True
    return False


def generator_action_input_failures(repo_root: Path, tables=None,
                                    bootstrap=None) -> list[str]:
    """What `an-action-that-builds-the-generator-reads-what-it-compiles-in`
    refuses, as sentences: an action of `tables` (bx.toml's, by default)
    whose run builds or runs the generator (`builds_the_generator`) and whose
    inputs hold no pattern for a file the generator compiles in, read as the
    witness members (`generator_witness_globs`) but those of `bootstrap`
    (GENERATOR_BOOTSTRAP, by default), each tree as the tracked files under
    it; and a bootstrap that is no witness member or that the action it names
    does not write.
    """
    tables = bx_action_tables(repo_root) if tables is None else tables
    bootstrap = GENERATOR_BOOTSTRAP if bootstrap is None else bootstrap
    witness = generator_witness_globs(repo_root)
    failures: list[str] = []
    for glob, writer in sorted(bootstrap.items()):
        if glob not in witness:
            failures.append(
                f"GENERATOR_BOOTSTRAP names {glob}, which the generator witness "
                f"({GENERATOR_WITNESS}) does not, so it exempts nothing the "
                f"generator compiles in")
        elif glob not in tables.get(writer, {}).get("outputs", []):
            failures.append(
                f"GENERATOR_BOOTSTRAP leaves {glob} out of every action that "
                f"builds the generator as what [actions.{writer}] writes, and "
                f"that action does not write it")
    members = [g for g in witness if g not in bootstrap]
    trees = [g[:-3] for g in members if g.endswith("/**")]
    under = tracked_paths(repo_root, *trees) if trees else []
    tracked = set(tracked_paths(repo_root))
    packages = cargo_package_dirs(repo_root)
    for name, table in sorted(tables.items()):
        if not builds_the_generator(repo_root, table["run"], tracked, packages):
            continue
        held = [glob_to_regex(p) for p in table["inputs"]]
        for member in members:
            if member.endswith("/**"):
                paths = [p for p in under if p.startswith(member[:-2])] or [member]
            else:
                paths = [member]
            missing = [p for p in paths if not any(r.match(p) for r in held)]
            if missing:
                more = f" and {len(missing) - 1} more" if len(missing) > 1 else ""
                failures.append(
                    f"[actions.{name}] builds or runs the generator, which "
                    f"compiles in {member} ({GENERATOR_WITNESS}), and its inputs "
                    f"hold no pattern for {missing[0]}{more}: bx keys the "
                    f"action's result on its inputs, so after an edit of it the "
                    f"action hands back the result of the generator before the "
                    f"edit; name it in the action's generator block")
    return failures


# A formal judge that runs a tool, as a gate's script runs it. `install` puts
# the tools in place, and `isolation` reads commits and runs none.
FORMAL_JUDGE = re.compile(r"\bsce-codegen\"?\s+formal\s+(?!install\b|isolation\b)([a-z-]+)")
# A gate's own arm for a status that says a judge judged nothing
# (SCE_ERROR_CONTRACT.md §6: no tool, no memory, no time).
FORMAL_JUDGED_NOTHING_ARM = re.compile(r"(?:^|[\s|(])1[567]\s*(?:\|[^)\n]*)?\)", re.M)
# The answer of `formal install`, whose 15 is a tool that could not be had.
FORMAL_INSTALL_CASE = re.compile(r'case "\$install" in.*?^\s*esac\b', re.S | re.M)


def formal_judge_status_failures(code: str, where: str) -> list[str]:
    """What is wrong with how a gate's script, its comments removed, reads the
    exit status of the formal judges it runs, as sentences.

    Every one is read by `sce_gate_judge_ran` (scripts/gates/lib.sh), which
    says why a judge judged nothing: a missing tool, a tool out of memory and
    one a clock ended each have a status. A gate that skips it calls all three
    a finding about the tree, and one with an arm of its own for one of them
    reports it by the reason it thought of."""
    failures = []
    judges = FORMAL_JUDGE.findall(code)
    read = len(re.findall(r"^\s*sce_gate_judge_ran ", code, re.M))
    if len(judges) != read:
        failures.append(f"{where} runs {len(judges)} formal judge(s) ({', '.join(judges)}) and "
                        f"reads {read} of their statuses by sce_gate_judge_ran")
    if judges and FORMAL_JUDGED_NOTHING_ARM.search(FORMAL_INSTALL_CASE.sub("", code)):
        failures.append(f"{where} reads a formal judge's 15, 16 or 17 by an arm of its own, "
                        f"where sce_gate_judge_ran says the reason of each")
    return failures


def go_gates_by_scan(repo_root: Path) -> set[str]:
    """The gates whose own script runs a go command (GO_COMMAND)."""
    return {slug for slug in GATES
            if gate_script(repo_root, slug).is_file()
            and GO_COMMAND.search(script_code(gate_script(repo_root, slug)))}


def setup_go_failures(lines: list[str], where: str) -> list[str]:
    """Each `actions/setup-go` step of a workflow's `lines` that does not read
    the release from GO_VERSION_FILE (`go-version-file:`), as sentences.

    A step's inputs are the lines after its `uses:` that are indented more
    deeply, or its `with:` at the same depth.
    """
    failures: list[str] = []
    for number, line in enumerate(lines):
        stripped = line.strip()
        if not re.match(r"(?:-\s+)?uses:\s*['\"]?actions/setup-go@", stripped):
            continue
        indent = len(line) - len(line.lstrip())
        inputs: list[str] = []
        for after in lines[number + 1:]:
            text = after.strip()
            if not text or text.startswith("#"):
                continue
            depth = len(after) - len(after.lstrip())
            if depth < indent or (depth == indent and not text.startswith("with:")):
                break
            inputs.append(text)
        if f"go-version-file: {GO_VERSION_FILE}" not in inputs \
                or any(i.startswith("go-version:") for i in inputs):
            failures.append(
                f"{where}:{number + 1} sets Go up without `go-version-file: "
                f"{GO_VERSION_FILE}`, so the lane runs another release than the one "
                f"the build machines run ([platform.linux.tools.go] in bx.toml)")
    return failures


def go_toolchain_failures(repo_root: Path, tables=None, actions=None,
                          commands=None) -> list[str]:
    """What is wrong with the Go release bx.toml declares, as sentences.

    `tables`, `actions` and `commands` replace bx.toml's tool tables, action
    run lines and named commands' run lines, so the self-test can show a
    drifted declaration refused.
    """
    tables = bx_tool_tables(repo_root) if tables is None else tables
    actions = bx_action_runs(repo_root) if actions is None else actions
    commands = bx_action_runs(repo_root, "commands") if commands is None else commands
    declared = {name: spec for name, spec in tables.items()
                if GO_TOOLCHAIN_INSTALL in spec.get("install", "")}
    if len(declared) != 1:
        return [f"{len(declared)} [platform.linux.tools.*] table(s) install with "
                f"{GO_TOOLCHAIN_INSTALL} ({sorted(declared)}), and one does: without "
                f"it a Go unit goes to any machine with some go, which fetches the "
                f"release the modules declare at run time or fails"]
    name, spec = next(iter(declared.items()))
    failures: list[str] = []
    shape = {
        "version_file": spec.get("version_file") == GO_VERSION_FILE,
        "path": spec.get("path") == GO_TOOLCHAIN_PLACE + "/sce-go-version",
        "prefix_link": spec.get("prefix_link") == GO_TOOLCHAIN_PLACE,
        "check": spec.get("check") == "go version go{version} linux",
        "install_inputs": spec.get("install_inputs") == [GO_TOOLCHAIN_INSTALL],
        "needed_by": bool(spec.get("needed_by")),
    }
    for key, ok in shape.items():
        if not ok:
            failures.append(
                f"[platform.linux.tools.{name}] {key} is {spec.get(key)!r}: the Go "
                f"release is read from {GO_VERSION_FILE}, linked at "
                f"{GO_TOOLCHAIN_PLACE} where {GO_TOOLCHAIN_LIB} looks, checked by the "
                f"`go version` its sce-go-version prints, keyed by "
                f"{GO_TOOLCHAIN_INSTALL}, and needed by the units named")

    version = bx_tool_version(repo_root, spec)
    if version is None or not RUST_RELEASE.match(version):
        failures.append(f"[platform.linux.tools.{name}] resolves to {version!r}, not "
                        f"one release such as 1.23.0 read from {GO_VERSION_FILE}")
        return failures

    # Every module builds on the one release, under GOTOOLCHAIN=local.
    for mod in sorted((repo_root / "backends" / "go").glob("*/go.mod")):
        lines = re.findall(r"^go (\S+)$", mod.read_text(encoding="utf-8"), re.M)
        if lines != [version]:
            failures.append(
                f"{mod.relative_to(repo_root)} states go {lines} and the declared "
                f"release is {version}: every Go run uses that one release with "
                f"GOTOOLCHAIN=local, so a module that asks for another fails there")

    # The install pins the digest of that release's archive.
    install = repo_root / GO_TOOLCHAIN_INSTALL
    install_text = install.read_text(encoding="utf-8") if install.is_file() else ""
    if not re.search(rf'"go{re.escape(version)}\.linux-amd64\.tar\.gz [0-9a-f]{{64}}"',
                     install_text):
        failures.append(
            f"{GO_TOOLCHAIN_INSTALL} pins no SHA-256 for go{version}.linux-amd64.tar.gz, "
            f"so provision refuses to install the release the modules declare")

    # The hosted lanes set up the release from the same line.
    for workflow in sorted((repo_root / ".github" / "workflows").glob("*.yml")):
        failures.extend(setup_go_failures(
            workflow.read_text(encoding="utf-8").splitlines(),
            str(workflow.relative_to(repo_root))))

    # What chooses the release reads it where the table does, and the runs that
    # start go choose it.
    lib = repo_root / GO_TOOLCHAIN_LIB
    lib_text = lib.read_text(encoding="utf-8") if lib.is_file() else ""
    if GO_VERSION_FILE not in lib_text or ".local/share/go/" not in lib_text:
        failures.append(f"{GO_TOOLCHAIN_LIB} does not read the release from "
                        f"{GO_VERSION_FILE} or look for it under ~/.local/share/go/")
    choosers = ["scripts/gate"] + sorted({
        actions[a].split()[0] for a in GO_ACTIONS if a in actions and actions[a].split()})
    for rel in choosers:
        path = repo_root / rel
        if not path.is_file() or "sce_go_select" not in script_code(path):
            failures.append(f"{rel} starts go and does not choose the declared release "
                            f"(`sce_go_select` of {GO_TOOLCHAIN_LIB})")

    def named(line: str) -> bool:
        return any(e and e in line for e in spec.get("needed_by", []))

    for slug in sorted(go_gates_by_scan(repo_root) - set(GO_GATES)):
        failures.append(f"scripts/gates/{slug}.sh runs go and GO_GATES does not "
                        f"name it, so needed_by is held to nothing for it")
    triggers = gate_triggers(repo_root)
    reads = gate_reads(repo_root)
    for slug in sorted(GATES):
        unit = plan_units({slug}, rust="0.0.0", head="0" * 40,
                          triggers=triggers, reads=reads)
        line = " ".join(unit[0]["argv"]) if unit else ""
        needs = bool(({slug} | transitive_deps(slug)) & set(GO_GATES))
        if needs and not named(line):
            failures.append(f"the unit `{line}` starts go and needed_by "
                            f"{spec.get('needed_by')} does not name it, so bx may "
                            f"place it on a machine without Go {version}")
        if not needs and named(line):
            failures.append(f"needed_by {spec.get('needed_by')} names the unit "
                            f"`{line}`, which starts no go, and keeps it off "
                            f"machines without Go {version}")
    for action in sorted(set(GO_ACTIONS) - set(actions)):
        failures.append(f"GO_ACTIONS names `{action}`, which bx.toml does not declare")
    for action, run in sorted(actions.items()):
        needs = action in GO_ACTIONS
        if needs and not named(run):
            failures.append(f"the action `{action}` starts go and needed_by "
                            f"{spec.get('needed_by')} does not name its run `{run}`")
        if not needs and named(run):
            failures.append(f"needed_by {spec.get('needed_by')} names the run `{run}` "
                            f"of `{action}`, which starts no go")
    for command in sorted(set(GO_COMMANDS) - set(commands)):
        failures.append(f"GO_COMMANDS names `{command}`, which bx.toml does not declare")
    for command, run in sorted(commands.items()):
        needs = command in GO_COMMANDS
        if needs and "sce_go_select" not in run:
            failures.append(f"[commands.{command}] starts go and does not choose the "
                            f"declared release on its line (`sce_go_select` of "
                            f"{GO_TOOLCHAIN_LIB})")
        if needs and not named(run):
            failures.append(f"[commands.{command}] starts go and needed_by "
                            f"{spec.get('needed_by')} does not name its run")
        if not needs and named(run):
            failures.append(f"needed_by {spec.get('needed_by')} names the run of "
                            f"[commands.{command}], which starts no go")
    if named("bash scripts/gate --plan --all"):
        failures.append(f"needed_by {spec.get('needed_by')} names the plan command, "
                        f"which runs no go")
    return failures


# ── The ARM compiler bx.toml declares ─────────────────────────────
#
# `c11-mcu` holds each machine's bytes to backends/c/mcu/footprint.budget, and
# those figures are the compiler's, so the compiler is a tool with pinned bytes
# (bx RFC 0009, section 4.8): Arm's tarball of the release
# `scripts/install_arm_gnu_toolchain.sh` pins with a digest per host. The claim
# has five halves that can each go stale without a gate turning red: the table
# reads the script's release line and checks Arm's build by name, the script pins
# a digest for every host it accepts, the gate puts that release first on PATH
# and refuses another build, the image the gate runs in installs it by the same
# pin, and the budget names the build its figures are measured with. QEMU is no tool
# here: its release does not move the verdict, so it is `packages` of the gate.
ARM_TOOLCHAIN_INSTALL = "scripts/install_arm_gnu_toolchain.sh"
ARM_TOOLCHAIN_PLACE = "~/.local/share/arm-gnu-toolchain/{version}"
ARM_TOOLCHAIN_GATE = "c11-mcu"
ARM_TOOLCHAIN_BUDGET = "backends/c/mcu/footprint.budget"
# The hosts the install accepts, as Arm names them in its archives.
ARM_TOOLCHAIN_HOSTS = ("x86_64", "aarch64")
# The shape of an Arm GNU Toolchain release (`13.2.rel1`).
ARM_TOOLCHAIN_RELEASE = re.compile(r"^[0-9]+\.[0-9]+\.rel[0-9]+$")


def arm_toolchain_failures(repo_root: Path, tables=None) -> list[str]:
    """What is wrong with the ARM compiler bx.toml declares, as sentences.

    `tables` replaces bx.toml's tool tables, so the self-test can show a
    drifted declaration refused.
    """
    tables = bx_tool_tables(repo_root) if tables is None else tables
    declared = {name: spec for name, spec in tables.items()
                if ARM_TOOLCHAIN_INSTALL in spec.get("install", "")}
    if len(declared) != 1:
        return [f"{len(declared)} [platform.linux.tools.*] table(s) install with "
                f"{ARM_TOOLCHAIN_INSTALL} ({sorted(declared)}), and one does: without "
                f"it `{ARM_TOOLCHAIN_GATE}` goes to a machine whose compiler is "
                f"whatever release it carries, and its budget is one build's"]
    name, spec = next(iter(declared.items()))
    failures: list[str] = []
    shape = {
        "version_file": spec.get("version_file") == ARM_TOOLCHAIN_INSTALL,
        "path": spec.get("path") == ARM_TOOLCHAIN_PLACE + "/bin/arm-none-eabi-gcc",
        "prefix_link": spec.get("prefix_link") == ARM_TOOLCHAIN_PLACE,
        "check": spec.get("check") == "Arm GNU Toolchain {version}",
        "install_inputs": spec.get("install_inputs") == [ARM_TOOLCHAIN_INSTALL],
        "needed_by": spec.get("needed_by") == [ARM_TOOLCHAIN_GATE],
    }
    for key, ok in shape.items():
        if not ok:
            failures.append(
                f"[platform.linux.tools.{name}] {key} is {spec.get(key)!r}: the "
                f"release is read from {ARM_TOOLCHAIN_INSTALL}, linked at "
                f"{ARM_TOOLCHAIN_PLACE} where the gate looks, checked by the name "
                f"Arm's build prints, keyed by {ARM_TOOLCHAIN_INSTALL}, and needed "
                f"by `{ARM_TOOLCHAIN_GATE}` alone")

    version = bx_tool_version(repo_root, spec)
    if version is None or not ARM_TOOLCHAIN_RELEASE.match(version):
        failures.append(f"[platform.linux.tools.{name}] resolves to {version!r}, not "
                        f"one release such as 13.2.rel1 read from {ARM_TOOLCHAIN_INSTALL}")
        return failures
    build = f"Arm GNU Toolchain {version}"

    # The install pins the digest of that release's archive for every host.
    install = repo_root / ARM_TOOLCHAIN_INSTALL
    install_text = install.read_text(encoding="utf-8") if install.is_file() else ""
    for host in ARM_TOOLCHAIN_HOSTS:
        archive = f"arm-gnu-toolchain-{version}-{host}-arm-none-eabi.tar.xz"
        if not re.search(rf'"{re.escape(archive)} [0-9a-f]{{64}}"', install_text):
            failures.append(f"{ARM_TOOLCHAIN_INSTALL} pins no SHA-256 for {archive}, "
                            f"so provision refuses to install {build} on a {host} host")

    # The gate reads the release from the script's line, puts it first on PATH
    # and refuses another build.
    script = gate_script(repo_root, ARM_TOOLCHAIN_GATE)
    code = script_code(script) if script.is_file() else ""
    for needle, what in (
            (ARM_TOOLCHAIN_INSTALL, f"read the release from {ARM_TOOLCHAIN_INSTALL}"),
            (".local/share/arm-gnu-toolchain/", "put the release's bin/ on PATH"),
            ("Arm GNU Toolchain $ARM_GNU_TOOLCHAIN_REV", "refuse another build")):
        if needle not in code:
            failures.append(f"scripts/gates/{ARM_TOOLCHAIN_GATE}.sh does not {what} "
                            f"(no `{needle}` in its code)")

    # The image the gate runs in, on the hosted lane as on every other machine
    # (ADR 0145, D1), installs the same build: with the same script, or by the
    # release and the digest the script pins for the hosted runners' x86_64
    # archive (D3). Never the distribution's.
    containerfile = GATES.get(ARM_TOOLCHAIN_GATE, {}).get("container")
    image = repo_root / containerfile if isinstance(containerfile, str) else None
    if image is None or not image.is_file():
        failures.append(f"`{ARM_TOOLCHAIN_GATE}` names no image it runs in "
                        f"({containerfile!r}), so the hosted lane judges it with "
                        f"whatever compiler its runner carries")
    else:
        image_code = script_code(image)
        x86 = re.search(rf'"arm-gnu-toolchain-{re.escape(version)}-x86_64-arm-none-eabi'
                        rf'\.tar\.xz ([0-9a-f]{{64}})"', install_text)
        by_script = ARM_TOOLCHAIN_INSTALL in image_code
        by_pin = x86 is not None and version in image_code \
            and x86.group(1) in image_code
        if not (by_script or by_pin):
            failures.append(f"{containerfile}, the image `{ARM_TOOLCHAIN_GATE}` runs in, "
                            f"installs no {build}: it runs {ARM_TOOLCHAIN_INSTALL}, or "
                            f"names the release and the x86_64 digest that script pins")
        if "gcc-arm-none-eabi" in image_code.split():
            failures.append(f"{containerfile} installs the distribution's "
                            f"gcc-arm-none-eabi, another build than {build}")

    # The budget names the build its figures are measured with.
    budget = repo_root / ARM_TOOLCHAIN_BUDGET
    measured = [line for line in (budget.read_text(encoding="utf-8").splitlines()
                                  if budget.is_file() else [])
                if line.startswith("MEASURED_WITH=")]
    if len(measured) != 1 or f"({build} " not in measured[0]:
        failures.append(f"{ARM_TOOLCHAIN_BUDGET} states MEASURED_WITH {measured}, which "
                        f"does not name {build}, the build the gate runs")
    return failures


def distribution_link_failures(tables: dict[str, dict]) -> list[str]:
    """Each tool table whose install links a file of the distribution, as a
    sentence.

    bx keys a tool by its declared version and checks it by what `path`
    prints, and a link into /usr is a file apt can replace under the same key
    (bx RFC 0009, section 4.8). A program whose release moves the verdict is a
    tool with pinned bytes; one whose release does not is a requirement of the
    unit (`packages` of a gate), not a tool.
    """
    return [f"[platform.linux.tools.{name}] installs by linking a file of the "
            f"distribution ({spec.get('install')!r}): its bytes are apt's and not "
            f"the declaration's; pin a tarball, or make it `packages` of the gate"
            for name, spec in sorted(tables.items())
            if re.search(r"\bln\s+-[a-zA-Z]*s[a-zA-Z]*\s+/usr/", spec.get("install", ""))]


# The attribute that marks a Rust test `#[ignore]`, with the reason it gives
# (group 1, None for a bare `#[ignore]`), and the `fn` a test is.
IGNORE_ATTRIBUTE = re.compile(r'^\s*#\[ignore(?:\s*=\s*"((?:[^"\\]|\\.)*)")?\s*\]')
RUST_FN = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?"
    r"fn\s+([A-Za-z_][A-Za-z0-9_]*)")


def ignored_tests_in(text: str) -> list[tuple[str | None, str | None, int]]:
    """The tests a Rust source marks `#[ignore]`: for each attribute its test's
    name, the reason it gives (None for a bare `#[ignore]`) and its line.

    The test is the first `fn` after the attribute past other attributes,
    comments and blank lines; its name is None when something else comes
    first. An attribute written in a comment is none."""
    found: list[tuple[str | None, str | None, int]] = []
    lines = text.splitlines()
    for index, line in enumerate(lines):
        marked = IGNORE_ATTRIBUTE.match(line)
        if not marked:
            continue
        name = None
        for following in lines[index + 1:]:
            stripped = following.strip()
            if not stripped or stripped.startswith(("#[", "//")):
                continue
            named = RUST_FN.match(following)
            name = named.group(1) if named else None
            break
        found.append((name, marked.group(1), index + 1))
    return found


def ignored_test_selector(source: str) -> str:
    """The `cargo test` selector a gate's script runs the ignored tests of
    `source` with: `--lib` for a unit test of a crate's `src/`, and
    `--test <stem>` for a suite of `tests/`."""
    if "src" in Path(source).parts:
        return "--lib"
    return f"--test {Path(source).stem}"


# The markers that leave a test out of its runner whatever the run asks for
# ("Tests marked #[ignore]" above): the files each is looked for in, the bytes
# a file must hold to be read, the line that marks a test, and how the refusal
# names it.
UNCONDITIONAL_SKIPS = (
    (("*.kt", "*.kts"), (b"@Ignore", b"@Disabled"),
     re.compile(r"^\s*@(?:Ignore|Disabled)\b"), "Kotlin's `@Ignore` or `@Disabled`"),
    (("*.swift",), (b".disabled",),
     re.compile(r"^\s*@(?:Test|Suite)\b.*\.disabled\s*\("), "Swift Testing's `.disabled(`"),
    (("*.py",), (b"skip",),
     re.compile(r"^\s*@(?:unittest\.skip|pytest\.mark\.skip)\s*\("),
     "Python's `@unittest.skip(` or `@pytest.mark.skip(`"),
    (("*.cpp", "*.cc", "*.cxx", "*.h", "*.hpp"), (b"DISABLED_",),
     re.compile(r"^\s*(?:TEST|TEST_F|TEST_P|TYPED_TEST|TYPED_TEST_P)\s*\([^)]*\bDISABLED_"),
     "GoogleTest's `DISABLED_`"),
)


def unconditional_skips_in(text: str, marker: "re.Pattern[str]") -> list[int]:
    """The lines of `text` that mark a test with `marker`, one of
    UNCONDITIONAL_SKIPS."""
    return [index + 1 for index, line in enumerate(text.splitlines())
            if marker.match(line)]


# A GoogleTest test inside a preprocessor conditional is compiled only where the
# condition holds, and a build where it does not holds no trace of it: no runner
# reports a test it was never given. On 2026-12-09 the four cases of
# tests/concurrency/EventQueueManagerThreadSafetyTest.cpp were that. They were
# compiled only where SCE_THREAD_SAFE is defined, every tree a gate built left
# it undefined, and a case that skipped in their place was all any run saw.
#
# So every condition a test is compiled under is named in CONDITIONAL_TESTS,
# with the gates whose build meets it and runs the test, each with a witness:
# a file of the tree and a pattern it holds where that build makes the
# condition true (the option's default, the definition the gate's configure
# passes, the image the gate builds in). The rule refuses a test compiled under
# a condition the table does not name, an entry whose gate is not a gate or
# whose witness the tree no longer holds, and an entry no test is compiled
# under.
#
# A test's condition is the conjunction of the branches it sits in, outermost
# first (`conditional_tests_in`): `#ifdef X` is `X`, `#ifndef X` is `!X`,
# `#if` is its expression with `defined(X)` read as `X`, and a branch after
# the first is the negation of each branch before it and, for an `#elif`, its
# own expression. An include guard (`#ifndef X` and then `#define X`) is no
# condition.
CONDITIONAL_TESTS: dict[str, tuple[tuple[str, str, str], ...]] = {
    # The engines' own cases, in every tree that builds the engine: both script
    # engines are options that default ON, and sce_scripting makes each
    # definition PUBLIC (sce/CMakeLists.txt).
    "SCE_ENABLE_LUA": (
        ("cpp-suite", "sce/CMakeLists.txt", r'^option\(SCE_ENABLE_LUA "[^"]*" ON\)'),),
    "SCE_ENABLE_QUICKJS": (
        ("cpp-suite", "sce/CMakeLists.txt", r'^option\(SCE_ENABLE_QUICKJS "[^"]*" ON\)'),),
    "SCE_ENABLE_LUA && SCE_ENABLE_QUICKJS": (
        ("cpp-suite", "sce/CMakeLists.txt", r'^option\(SCE_ENABLE_LUA "[^"]*" ON\)'),
        ("cpp-suite", "sce/CMakeLists.txt", r'^option\(SCE_ENABLE_QUICKJS "[^"]*" ON\)'),
    ),
    # The spdlog backend, an option that defaults ON and that sce_base makes
    # PUBLIC.
    "SCE_USE_SPDLOG": (
        ("cpp-suite", "sce/CMakeLists.txt", r'^option\(SCE_USE_SPDLOG "[^"]*" ON\)'),),
    # Native and Linux: the main tree, built in the host image.
    "!__EMSCRIPTEN__": (
        ("cpp-suite", "scripts/gates/cpp-suite.sh", r"^sce_main_build_dir$"),),
    "!_WIN32": (
        ("cpp-suite", "tools/ci-images/host/Containerfile", r"^FROM ubuntu:"),),
    # The reference host's COSE operations: built where libsodium is found
    # (AUTO, the default), which the host image holds, and required by the
    # Windows lane's configure.
    "SCE_HOST_COSE": (
        ("cpp-suite", "cmake/SCEHostCose.cmake", r'^set\(SCE_HOST_COSE "AUTO" CACHE STRING'),
        ("cpp-suite", "tools/ci-images/host/Containerfile", r"\blibsodium-dev\b"),
        ("windows-msvc", "scripts/gates/windows-msvc.sh", r"-DSCE_HOST_COSE=ON\b"),
    ),
    # The system clock on Windows, in the program the Windows lane builds and
    # runs, at C++20 (CMAKE_CXX_STANDARD).
    "_WIN32 && __cpp_lib_chrono && __cpp_lib_chrono >= 201907L": (
        ("windows-msvc", "scripts/gates/windows-msvc.sh",
         r"--target standard_host_scenario_test\b"),),
    # One source built three times against the router each deploy generates,
    # with neither definition, with SCE_HTTPS_INSTANCE_CLOSED and with
    # SCE_HTTPS_INSTANCE_RETRY (tests/cmake/mesh_https.cmake).
    "SCE_HTTPS_INSTANCE_RETRY": (
        ("cpp-suite", "tests/cmake/mesh_https.cmake",
         r"mesh_https_instance_retry_test PRIVATE SCE_HTTPS_INSTANCE_RETRY\)"),),
    "!SCE_HTTPS_INSTANCE_RETRY && !SCE_HTTPS_INSTANCE_CLOSED": (
        ("cpp-suite", "tests/cmake/mesh_https.cmake",
         r"foreach\(_SCE_HTTPS_PHONE open closed retry\)"),),
    "!SCE_HTTPS_INSTANCE_RETRY && SCE_HTTPS_INSTANCE_CLOSED": (
        ("cpp-suite", "tests/cmake/mesh_https.cmake",
         r"mesh_https_instance_closed_test PRIVATE SCE_HTTPS_INSTANCE_CLOSED\)"),),
}

GTEST_CASE = re.compile(
    r"^\s*(?:TEST|TEST_F|TEST_P|TYPED_TEST|TYPED_TEST_P)\s*\(\s*(\w+)?\s*(?:,\s*(\w+))?")
PP_DIRECTIVE = re.compile(r"^\s*#\s*(ifdef|ifndef|if|elif|else|endif|define)\b(.*)$")


def _encloses_whole(text: str) -> bool:
    """Whether `text` is one parenthesised expression, `(...)` from its first
    character to its last."""
    if not (text.startswith("(") and text.endswith(")")):
        return False
    depth = 0
    for at, char in enumerate(text):
        depth += {"(": 1, ")": -1}.get(char, 0)
        if depth == 0 and at < len(text) - 1:
            return False
    return True


def pp_condition(expression: str) -> str:
    """An `#if` or `#elif` expression as CONDITIONAL_TESTS spells it: comments
    dropped, `defined(X)` and `defined X` read as `X`, spaces collapsed."""
    text = re.sub(r"/\*.*?\*/", " ", expression).split("//", 1)[0]
    text = re.sub(r"\bdefined\s*\(\s*(\w+)\s*\)", r"\1", text)
    text = re.sub(r"\bdefined\s+(\w+)", r"\1", text)
    text = re.sub(r"!\s+", "!", text)
    return " ".join(text.split())


def pp_negation(condition: str) -> str:
    """The negation of a condition: `X` and `!X` flip, `!(c)` is `c`, and
    anything else is `!(...)`."""
    if re.fullmatch(r"!?\w+", condition):
        return condition[1:] if condition.startswith("!") else f"!{condition}"
    if condition.startswith("!") and _encloses_whole(condition[1:]):
        return condition[2:-1]
    return f"!({condition})"


def _pp_conjunct(part: str, alone: bool) -> str:
    """A branch's condition as one term of a conjunction: a disjunction is
    parenthesised unless it is the only term or is already enclosed."""
    if alone or "||" not in part or _encloses_whole(part) or (
            part.startswith("!") and _encloses_whole(part[1:])):
        return part
    return f"({part})"


def conditional_tests_in(text: str) -> list[tuple[str, str, int]]:
    """The GoogleTest tests of a C++ source compiled only under a preprocessor
    condition: for each its name (`Suite.Case`, `?` for a part on another
    line), its condition as CONDITIONAL_TESTS spells it, and its line."""
    found: list[tuple[str, str, int]] = []
    lines = text.splitlines()
    # One frame per open conditional: the conditions of its branches so far,
    # whether its `#else` has been reached, and whether it is an include guard.
    frames: list[tuple[list[str], list[bool], bool]] = []
    for index, line in enumerate(lines):
        directive = PP_DIRECTIVE.match(line)
        if directive:
            kind, rest = directive.group(1), pp_condition(directive.group(2))
            if kind in ("ifdef", "ifndef"):
                name = rest.split()[0] if rest.split() else ""
                following = next((later.strip() for later in lines[index + 1:]
                                  if later.strip()), "")
                guard = kind == "ifndef" and bool(re.fullmatch(
                    rf"#\s*define\s+{re.escape(name)}\b.*", following)) and bool(name)
                frames.append(([name if kind == "ifdef" else f"!{name}"], [False], guard))
            elif kind == "if":
                frames.append(([rest], [False], False))
            elif kind == "elif" and frames:
                frames[-1][0].append(rest)
            elif kind == "else" and frames:
                frames[-1][1][0] = True
            elif kind == "endif" and frames:
                frames.pop()
            continue
        case = GTEST_CASE.match(line)
        if not case or not frames:
            continue
        parts: list[str] = []
        for branches, otherwise, guard in frames:
            if guard:
                continue
            if otherwise[0]:
                parts.extend(pp_negation(branch) for branch in branches)
            else:
                parts.extend(pp_negation(branch) for branch in branches[:-1])
                parts.append(branches[-1])
        if not parts:
            continue
        condition = " && ".join(_pp_conjunct(part, len(parts) == 1) for part in parts)
        found.append((f"{case.group(1) or '?'}.{case.group(2) or '?'}", condition, index + 1))
    return found


def conditional_test_failures(repo_root: Path, table) -> list[str]:
    """What `every-ignored-test-is-named` refuses of the GoogleTest
    tests compiled under a preprocessor condition (CONDITIONAL_TESTS above)."""
    failures: list[str] = []
    seen: set[str] = set()
    for path in tracked_paths(repo_root, "*.cpp", "*.cc", "*.cxx", "*.h", "*.hpp"):
        if path.startswith(("third_party/", "vendor/")):
            continue
        try:
            data = (repo_root / path).read_bytes()
        except OSError:
            continue
        if b"TEST" not in data or b"#" not in data:
            continue
        for name, condition, line in conditional_tests_in(data.decode("utf-8", "replace")):
            seen.add(condition)
            if condition not in CONDITIONAL_TESTS:
                failures.append(
                    f"{path}:{line}: {name} is compiled only where `{condition}`, and "
                    f"CONDITIONAL_TESTS names no gate whose build makes that true; name "
                    f"the gates that build and run it with a witness, or compile the "
                    f"test where a gate's build does")
    for condition, witnesses in sorted(CONDITIONAL_TESTS.items()):
        if condition not in seen:
            failures.append(f"CONDITIONAL_TESTS names `{condition}`, under which no "
                            f"GoogleTest test of the tree is compiled; drop the entry")
        failures.extend(witness_failures(repo_root, table, "CONDITIONAL_TESTS",
                                         f"`{condition}`", witnesses))
    return failures


def witness_failures(repo_root: Path, table, named_in: str, what: str,
                     witnesses) -> list[str]:
    """What is wrong with the gates `named_in` (CONDITIONAL_TESTS or
    OPTION_GUARDED_TESTS) says build and run the tests of `what`: none named, a
    gate `table` does not have, or a witness the tree does not hold."""
    failures: list[str] = []
    if not witnesses:
        failures.append(f"{named_in} names no gate for {what}")
    for slug, witness, pattern in witnesses:
        if slug not in table:
            failures.append(f"{named_in} names {slug} for {what}, "
                            f"and no gate has that name")
        try:
            held = re.search(pattern, (repo_root / witness).read_text(encoding="utf-8"),
                             re.M)
        except OSError:
            held = None
        if not held:
            failures.append(
                f"{named_in} says {slug}'s build makes {what} true "
                f"where {witness} holds /{pattern}/, and it does not: the build "
                f"that compiled those tests may no longer exist")
    return failures


# A CMake option that defaults OFF leaves out of every tree that does not turn it
# on what it guards, and a test registered only under it is then in no build at
# all: ctest lists only what its tree registered. On 2026-12-09 six options
# guarded test registrations. The mesh (127 of them) and the thread-safe queue
# had a gate whose configure turned the option on; the GLib and Qt dispatchers
# and the mesh's two-host cases had none, and the install-tree consumer's
# registration was run by its gate through the script it registers, not through
# ctest.
#
# So every option declared with `option(<NAME> "..." OFF)` (or with no default)
# whose `if()` guards a test registration, when the option is read there other
# than as `NOT <NAME>`, is named in OPTION_GUARDED_TESTS, with the gates whose
# configure turns it on and runs what it guards (witnesses as in
# CONDITIONAL_TESTS), or in OPTION_GUARDED_TESTS_WITHOUT_A_GATE with why none
# can. A registration is `add_test`, a call of a function or macro that
# registers one, or an `include()` or `add_subdirectory()` of a file that does
# (`option_guarded_tests`). The rule refuses an option in neither table, in
# both, an entry for an option that guards no registration, and a witness as
# CONDITIONAL_TESTS does.
OPTION_GUARDED_TESTS: dict[str, tuple[tuple[str, str, str], ...]] = {
    # The mesh's transports and conformance drivers: the main tree's configure
    # (`sce_main_build_dir`) turns the mesh on, and cpp-suite reads it back.
    "SCE_ENABLE_MESH": (
        ("cpp-suite", "scripts/gates/lib.sh", r"-DBUILD_TESTS=ON -DSCE_ENABLE_MESH=ON\b"),
        ("cpp-suite", "scripts/gates/cpp-suite.sh",
         r"^for option in SCE_ENABLE_MESH SCE_DISPATCHER_GLIB SCE_ENABLE_NETNS_TESTS; do$"),
    ),
    # The GLib dispatcher's tests: the same configure turns it on, in the host
    # image, which installs GLib.
    "SCE_DISPATCHER_GLIB": (
        ("cpp-suite", "scripts/gates/lib.sh", r"-DSCE_DISPATCHER_GLIB=ON\b"),
        ("cpp-suite", "tools/ci-images/host/Containerfile", r"\blibglib2\.0-dev\b"),
        ("cpp-suite", "scripts/gates/cpp-suite.sh",
         r"^for option in SCE_ENABLE_MESH SCE_DISPATCHER_GLIB SCE_ENABLE_NETNS_TESTS; do$"),
    ),
    # The mesh's two-host cases: the same configure turns the option on, and
    # their harness makes its network namespaces itself, inside a user
    # namespace, where cpp-suite's image lets it (`container_user_namespaces`).
    "SCE_ENABLE_NETNS_TESTS": (
        ("cpp-suite", "scripts/gates/lib.sh", r"-DSCE_ENABLE_NETNS_TESTS=ON\b"),
        ("cpp-suite", "scripts/gates/cpp-suite.sh",
         r"^for option in SCE_ENABLE_MESH SCE_DISPATCHER_GLIB SCE_ENABLE_NETNS_TESTS; do$"),
    ),
    # The event queue built thread-safe, in a tree of its own.
    "SCE_THREAD_SAFE": (
        ("cpp-thread-safe", "scripts/gates/lib.sh", r"-DSCE_THREAD_SAFE=ON\b"),
        ("cpp-thread-safe", "scripts/gates/cpp-thread-safe.sh",
         r"^sce_gate_thread_safe_tree \"\$BUILD_DIR\" thread_safe$"),),
    # The install-tree consumer: its gate builds a tree of its own and runs the
    # script the option registers, without ctest.
    "SCE_BUILD_INSTALL_CONSUMER_TEST": (
        ("install-consumer", "scripts/gates/install-consumer.sh",
         r"^bash tests/install_tree_consumer/run\.sh "),),
}

# The options whose tests no gate runs, each with why none can.
OPTION_GUARDED_TESTS_WITHOUT_A_GATE: dict[str, str] = {
    "SCE_DISPATCHER_QT":
        "needs Qt's Core library and headers, which no gate image carries",
}


def cmake_commands(text: str) -> list[tuple[int, str, str]]:
    """The commands of a CMake file: for each its line, its name in lower case
    and its arguments on one line, comments dropped."""
    def code(line: str) -> str:
        quoted = False
        for at, char in enumerate(line):
            if char == '"':
                quoted = not quoted
            elif char == "#" and not quoted:
                return line[:at]
        return line

    lines = text.split("\n")
    found: list[tuple[int, str, str]] = []
    index = 0
    while index < len(lines):
        start = re.match(r"\s*([A-Za-z_]\w*)\s*\((.*)$", code(lines[index]))
        if not start:
            index += 1
            continue
        args, depth, end = start.group(2), 1, index
        depth += args.count("(") - args.count(")")
        while depth > 0 and end + 1 < len(lines):
            end += 1
            more = code(lines[end])
            args += " " + more
            depth += more.count("(") - more.count(")")
        found.append((index + 1, start.group(1).lower(), " ".join(args.rsplit(")", 1)[0].split())))
        index = end + 1
    return found


def _cmake_reads(condition: str, option: str) -> bool:
    """Whether an `if()` condition needs `option` on: it names it other than as
    `NOT <option>`."""
    names = re.finditer(rf"(?<![\w$\{{]){re.escape(option)}(?!\w)", condition)
    return any(not re.search(r"\bNOT\s*$", condition[:found.start()]) for found in names)


def option_guarded_tests_in(files: dict[str, str]) -> tuple[dict[str, tuple[str, int]],
                                                           list[tuple[str, str, int, str]]]:
    """Over CMake files by path: the options declared OFF, each with where, and
    the test registrations an `if()` reading one of them guards, each as (option,
    path, line, what is registered)."""
    commands = {path: cmake_commands(text) for path, text in files.items()}
    # An option is OFF when every declaration of it says so: a name another
    # project of the tree declares ON (scripts/embed_CMakeLists.txt beside
    # sce/CMakeLists.txt) is that project's, and the tree that registers the
    # tests reads its own.
    declarations: dict[str, list[tuple[str, int, str]]] = {}
    for path, found in commands.items():
        for line, name, args in found:
            declared = re.match(r'(\w+)\s+"[^"]*"\s*(\S*)', args) if name == "option" else None
            if declared:
                declarations.setdefault(declared.group(1), []).append(
                    (path, line, declared.group(2)))
    off: dict[str, tuple[str, int]] = {
        option: (where[0][0], where[0][1]) for option, where in declarations.items()
        if all(default in ("", "OFF") for _, _, default in where)}
    # The functions and macros that register a test, directly or through another.
    calls: dict[str, set[str]] = {}
    for found in commands.values():
        current = None
        for _, name, args in found:
            if name in ("function", "macro") and args.split():
                current = args.split()[0].lower()
                calls.setdefault(current, set())
            elif name in ("endfunction", "endmacro"):
                current = None
            elif current:
                calls[current].add(name)
    registering = {"add_test"}
    grew = True
    while grew:
        grew = False
        for function, called in calls.items():
            if function not in registering and called & registering:
                registering.add(function)
                grew = True
    # The files that register a test outside any function, directly or through a
    # file they include.
    def target_of(path: str, args: str) -> str | None:
        """The tracked file an `include()` or `add_subdirectory()` of `path`
        names, when its argument is a path from this directory or from the top
        of the tree; a module found on CMAKE_MODULE_PATH is not followed."""
        words = args.split()
        if not words:
            return None
        named = words[0].strip('"')
        here = path.rsplit("/", 1)[0] if "/" in path else ""
        for variable, base in (("CMAKE_CURRENT_SOURCE_DIR", here),
                               ("CMAKE_CURRENT_LIST_DIR", here),
                               ("CMAKE_SOURCE_DIR", ""), ("SCE_SOURCE_DIR", ""),
                               ("PROJECT_SOURCE_DIR", "")):
            if named.startswith("${" + variable + "}"):
                named = base + named[len(variable) + 3:]
                break
        else:
            if "$" in named:
                return None
            named = f"{here}/{named}"
        parts: list[str] = []
        for part in named.split("/"):
            if part == "..":
                if parts:
                    parts.pop()
            elif part not in ("", "."):
                parts.append(part)
        resolved = "/".join(parts)
        for candidate in (resolved, f"{resolved}/CMakeLists.txt"):
            if candidate in files:
                return candidate
        return None
    registers: set[str] = set()
    grew = True
    while grew:
        grew = False
        for path, found in commands.items():
            if path in registers:
                continue
            depth = 0
            for _, name, args in found:
                if name in ("function", "macro"):
                    depth += 1
                elif name in ("endfunction", "endmacro"):
                    depth -= 1
                elif depth == 0 and (name in registering or (
                        name in ("include", "add_subdirectory")
                        and target_of(path, args) in registers)):
                    registers.add(path)
                    grew = True
                    break
    guarded: list[tuple[str, str, int, str]] = []
    for path, found in sorted(commands.items()):
        frames: list[list[str]] = []
        depth = 0
        for line, name, args in found:
            if name in ("function", "macro"):
                depth += 1
            elif name in ("endfunction", "endmacro"):
                depth -= 1
            elif name == "if":
                frames.append([args])
            elif name == "elseif" and frames:
                frames[-1].append(args)
            elif name == "else" and frames:
                frames[-1].append("")
            elif name == "endif" and frames:
                frames.pop()
            elif depth == 0 and (name in registering or (
                    name in ("include", "add_subdirectory")
                    and target_of(path, args) in registers)):
                words = args.split()
                label = words[1] if words[:1] == ["NAME"] and len(words) > 1 else (
                    words[0] if words else "")
                what = f"{name}({label})"
                for option in sorted(off):
                    # The branch it sits in: an earlier branch of the same `if`
                    # is read as not taken, and so needs nothing on.
                    if any(_cmake_reads(frame[-1], option) for frame in frames):
                        guarded.append((option, path, line, what))
    return off, guarded


def option_guarded_tests(repo_root: Path):
    """`option_guarded_tests_in` over the CMake files git tracks, the vendored
    trees left out."""
    files: dict[str, str] = {}
    for path in tracked_paths(repo_root, "*CMakeLists.txt", "*.cmake"):
        if path.startswith(("third_party/", "vendor/")):
            continue
        try:
            files[path] = (repo_root / path).read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
    return option_guarded_tests_in(files)


def option_guarded_test_failures(repo_root: Path, table) -> list[str]:
    """What `every-ignored-test-is-named` refuses of the tests a CMake
    option that defaults OFF guards (OPTION_GUARDED_TESTS above)."""
    failures: list[str] = []
    off, guarded = option_guarded_tests(repo_root)
    guarding: dict[str, list[str]] = {}
    for option, path, line, what in guarded:
        guarding.setdefault(option, []).append(f"{path}:{line}: {what}")
    for option, sites in sorted(guarding.items()):
        if option not in OPTION_GUARDED_TESTS and option not in OPTION_GUARDED_TESTS_WITHOUT_A_GATE:
            failures.append(
                f"{sites[0]} is registered only where {option} is ON ({len(sites)} "
                f"registration(s)), which defaults OFF ({off[option][0]}:{off[option][1]}), "
                f"and neither OPTION_GUARDED_TESTS names a gate whose configure turns it "
                f"on nor OPTION_GUARDED_TESTS_WITHOUT_A_GATE says why none can")
    for option in sorted(set(OPTION_GUARDED_TESTS) & set(OPTION_GUARDED_TESTS_WITHOUT_A_GATE)):
        failures.append(f"{option} is in OPTION_GUARDED_TESTS and in "
                        f"OPTION_GUARDED_TESTS_WITHOUT_A_GATE; it is one or the other")
    for named_in, entries in (("OPTION_GUARDED_TESTS", OPTION_GUARDED_TESTS),
                              ("OPTION_GUARDED_TESTS_WITHOUT_A_GATE",
                               OPTION_GUARDED_TESTS_WITHOUT_A_GATE)):
        for option in sorted(entries):
            if option not in guarding:
                declared = ("defaults OFF and" if option in off
                            else "is no option that defaults OFF, and so")
                failures.append(f"{named_in} names {option}, which {declared} guards "
                                f"no test registration; drop the entry")
    for option, witnesses in sorted(OPTION_GUARDED_TESTS.items()):
        failures.extend(witness_failures(repo_root, table, "OPTION_GUARDED_TESTS",
                                         f"{option}=ON", witnesses))
    return failures


def ignored_test_failures(repo_root: Path, table=None) -> list[str]:
    """What `every-ignored-test-is-named` refuses ("Tests marked #[ignore]"
    above): a tracked Rust test marked `#[ignore]` that no gate of `table`
    names in `ignored_tests`, an `#[ignore]` that gives no reason or has no
    test after it, and a marker of another runner that no gate can ask to
    run; and a GoogleTest test compiled under a condition no gate's build is
    said to meet (`conditional_test_failures`), and a test registered under a
    CMake option that defaults OFF that no gate is said to turn on, with no
    reason why none can (`option_guarded_test_failures`)."""
    table = GATES if table is None else table
    named = {(source, name)
             for spec in table.values()
             for source, names in (spec.get("ignored_tests") or {}).items()
             for name in names}
    failures: list[str] = []
    for path in tracked_paths(repo_root, "*.rs"):
        try:
            data = (repo_root / path).read_bytes()
        except OSError:
            continue
        if b"#[ignore" not in data:
            continue
        for name, reason, line in ignored_tests_in(data.decode("utf-8", "replace")):
            where = f"{path}:{line}"
            if name is None:
                failures.append(f"{where}: an `#[ignore]` with no test function after it")
                continue
            if not (reason or "").strip():
                failures.append(
                    f"{where}: the `#[ignore]` of {name} gives no reason: write what "
                    f"the test needs as `#[ignore = \"...\"]`, or drop the `#[ignore]`")
            if (path, name) not in named:
                failures.append(
                    f"{where}: {name} is marked `#[ignore]` and no gate's "
                    f"`ignored_tests` names it, so no run ever asks for it: name it "
                    f"in the `ignored_tests` of the gate whose image has what it needs "
                    f"and run it there ({IGNORED_TESTS_RUNNER}), or drop the `#[ignore]`")
    for pathspecs, needles, marker, said in UNCONDITIONAL_SKIPS:
        for path in tracked_paths(repo_root, *pathspecs):
            try:
                data = (repo_root / path).read_bytes()
            except OSError:
                continue
            if not any(needle in data for needle in needles):
                continue
            for line in unconditional_skips_in(data.decode("utf-8", "replace"), marker):
                failures.append(
                    f"{path}:{line}: {said} leaves a test out of every run, and no gate "
                    f"can ask for it; skip on the absence of what the test needs, "
                    f"which a gate provides, or remove the test")
    failures.extend(conditional_test_failures(repo_root, table))
    failures.extend(option_guarded_test_failures(repo_root, table))
    return failures


def print_self_test_failures(failures: list[str]) -> int:
    """Print what the self-test found wrong, and the exit status it ends with."""
    for f in failures:
        print(f"SELF-TEST FAIL: {f}", file=sys.stderr)
    return 1


def obligation_gates_held_out(gates: dict[str, dict]) -> list[str]:
    """The gates that discharge obligations and are held out of the push.

    A gate whose entry says `"discharges_obligations": True` runs the
    discharge of the obligations the generator derives (docs/adr/0169, D7).
    A discharge is never `ci_only`: "fast set, CI later" is for tests (ADR
    0160), and an obligation is what main must never be red in, so a gate
    that discharges one runs where the landing is judged.
    """
    return sorted(slug for slug, spec in gates.items()
                  if spec.get("discharges_obligations") and spec.get("ci_only"))


def filtered_dump(reader, dump: bytes, include: str) -> tuple[int, str]:
    """The exit status and the output of scripts/_embed_manifest_filter.py,
    loaded as `reader`, given `dump` and the include directory `include`."""
    out, given = io.StringIO(), sys.stdin
    sys.stdin = types.SimpleNamespace(buffer=io.BytesIO(dump))
    try:
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            return reader.main(["filter", include]), out.getvalue()
    finally:
        sys.stdin = given


# ── A header's dump is read a declaration at a time ─────────────────
#
# scripts/_embed_manifest_filter.py finds the declarations of clang's dump by
# how clang lays it out, and parses only those that name a packaged header
# (docs/adr/0097, the amendment of 2026-12-24). So the dump of a small unit
# is given to it in blocks of every size, whose edges then fall at every place
# of it, and cut at every place, and it reads the one the same each time and
# refuses the other: read on, it would lose symbols and say nothing.
def embed_dump_failures(repo_root: Path) -> list[str]:
    """What `the-embed-filter-reads-a-dump-whole-or-not-at-all` refuses, as
    sentences: a block size that changes what the filter writes, a dump cut
    short that it takes, and a declaration parsed that names no packaged
    header but as the one it was included from."""
    failures: list[str] = []
    loaded = loaded_program(repo_root, "scripts/_embed_manifest_filter.py")
    if loaded is None:
        return ["embed-dump: scripts/_embed_manifest_filter.py could not be loaded"]
    reader = loaded[0]
    below = "/package/include/A.h"
    unit = {"kind": "TranslationUnitDecl", "loc": {}, "inner": [
        {"kind": "FunctionDecl", "name": "builtin", "loc": {}},
        {"kind": "FunctionDecl", "name": "theirs", "type": {"qualType": "void ()"},
         "loc": {"file": "/usr/include/system.h", "includedFrom": {"file": below}}},
        {"kind": "NamespaceDecl", "name": "SCE", "loc": {"file": below, "line": 1},
         "inner": [{"kind": "EnumDecl", "name": "Colour", "loc": {"line": 2}, "inner": [
             {"kind": "EnumConstantDecl", "name": "Red", "loc": {}}]}]},
    ]}
    dump = json.dumps(unit, indent=2).encode() + b"\n"
    parsed: list[str] = []

    def read(text: bytes, block: int) -> tuple[int, str]:
        size = reader._BLOCK
        parsed.clear()

        def loads(declaration):
            parsed.append(json.loads(declaration)["name"])
            return json.loads(declaration)

        reader._BLOCK, reader.json = block, types.SimpleNamespace(
            loads=loads, dumps=json.dumps, JSONDecodeError=json.JSONDecodeError)
        try:
            return filtered_dump(reader, text, "/package/include")
        finally:
            reader._BLOCK, reader.json = size, json

    whole = (0, json.dumps({"header": "A.h", "kind": "enum", "name": "SCE::Colour",
                            "values": ["Red"]}, sort_keys=True) + "\n")
    first = dump.index(b'"inner": [\n') + len(b'"inner": [\n')
    for block in range(first, len(dump) + 2):
        if (got := read(dump, block)) != whole:
            failures.append(f"embed-dump: a dump read in blocks of {block} bytes "
                            f"gave {got}, not {whole}")
            break
    if parsed != ["SCE"]:
        failures.append(f"embed-dump: of a unit with one declaration of a packaged "
                        f"header, the filter parsed {parsed}")
    for cut in range(len(dump) - 1):
        if read(dump[:cut], 1 << 20)[0] != 3:
            failures.append(f"embed-dump: a dump cut at {cut} of its {len(dump)} "
                            f"bytes was read as whole")
            break
    return failures


# ── A header is left out of a scan only where a scan would agree ──
#
# The regeneration has clang parse only the public headers that a scan would
# read otherwise than a recorded scan did, and takes what the others declare from
# the committed manifest (`Plan` of scripts/embed_manifest.py; docs/adr/0097, the
# amendments of 2026-12-24 and 2026-12-25). A case it did not know of would keep
# a stale declaration and say nothing. So each thing a scan reads is moved here,
# one at a time, in a small tree of the program's own: exactly the headers that
# read it have to be scanned, and what comes of that has to be, byte for byte,
# what comes of scanning every header. A clang stands in for the compiler: it
# follows the few directives the headers below use, and answers what the program
# and the emitter ask one, from files beside it, so what the machine gives a
# scan can be moved as well, and the case costs no compiler and no dependency's
# tree. The cases call it as a function; the emitter's own runs start it.
EMBED_CLANG = r'''#!/usr/bin/env -S python3 -S -E
import os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))


def held(name):
    with open(os.path.join(HERE, name), encoding="utf-8") as file:
        return file.read()


def node(word, rest, path, number):
    """The dump's record of the declaration at a line of a header."""
    at = {"name": re.match(r"\w+", rest)[0], "loc": {"file": path, "line": number}}
    if word == "struct":
        return {"kind": "CXXRecordDecl", "tagUsed": word, "completeDefinition": True, **at}
    if word == "enum":
        return {"kind": "EnumDecl", **at}
    placed = f"{word} ((lambda at {path}:{number}:1))"
    return {"kind": "FunctionDecl", "type": {"qualType": placed}, **at}


def answer(args):
    """The exit status, the output and the errors of clang given these."""
    if os.path.exists(os.path.join(HERE, "broken")):
        return 1, "", "clang: broken\n"
    if args[0] == "--version":
        return 0, held("version"), ""
    if args[0] == "-###":
        return 0, "", held("version") + held("driver") + " ".join(args) + "\n"
    roots = [after for flag, after in zip(args, args[1:]) if flag == "-I"]
    text, declared, macros, opened, errors = [held("probed")], [], set(), [], []

    def read(path):
        opened.append(path)
        text.append(f'# 1 "{path}" 1\n')
        with open(path, encoding="utf-8") as file:
            lines = file.read().splitlines()
        shown = True
        for number, line in enumerate(lines, 1):
            word, _, rest = line.partition(" ")
            if word == "#endif":
                shown = True
            elif word == "#ifdef":
                shown = rest in macros
            elif not shown or not line or line.startswith("//"):
                continue
            elif word == "#include":
                places = [HERE] if rest[0] == "<" else [os.path.dirname(path), *roots]
                found = [os.path.join(place, rest[1:-1]) for place in places]
                found = [at for at in found if os.path.isfile(at)]
                if not found:
                    errors.append(f"{path}:{number}: fatal error: {rest} file not found\n")
                elif found[0] not in opened:
                    read(found[0])
                    text.append(f'# {number + 1} "{path}" 2\n')
            else:
                text.append(f"{line}\n")
                if word == "#define":
                    macros.add(rest)
                else:
                    declared.append(node(word, rest, path, number))

    read(args[-1])
    status = 1 if errors else 0
    if "-ast-dump=json" not in args:
        return status, "".join(text), "".join(errors)
    # A header it cannot read whole still has a dump, of what it did read.
    import json
    unit = {"kind": "TranslationUnitDecl", "loc": {}, "inner": [
        {"kind": "TypedefDecl", "name": "builtin", "loc": {}}, *declared]}
    return status, json.dumps(unit, indent=2) + "\n", "".join(errors)


if __name__ == "__main__":
    status, out, err = answer(sys.argv[1:])
    sys.stdout.write(out)
    sys.stderr.write(err)
    sys.exit(status)
'''

# The machine's cmake, which says where a dependency's tree lies.
EMBED_CMAKE = r"""#!/bin/sh
name=${1#-DSCE_THIRD_PARTY=}
printf '%s\t%s\n' "$name" "${0%/bin/cmake}/$name"
"""

# Each header of the small tree by its path below the package's include/: the
# directory of the tree it is in, its text, and the headers whose scans read it.
# common/A.h declares Full only where a macro was defined before it, which none
# of them does as they stand. No scan parses SpdlogBackend.h.
EMBED_HEADERS = {
    "types.h": ("sce/include", "#include <system.h>\nstruct Types {};\n",
                {"types.h"}),
    "common/A.h": ("sce/include",
                   "#ifdef FULL\nstruct Full {};\n#endif\nstruct A {};\n",
                   {"common/A.h", "common/B.h", "common/Wide.h", "core/Engine.h"}),
    "common/B.h": ("sce/include", '#include "common/A.h"\nstruct B {};\n',
                   {"common/B.h", "core/Engine.h"}),
    "common/Wide.h": ("sce/include", '#include "../common/A.h"\nstruct Wide {};\n',
                      {"common/Wide.h"}),
    "common/SpdlogBackend.h": ("sce/include", "#include <spdlog.h>\n", set()),
    "core/Engine.h": ("sce/include",
                      '#include "common/B.h"\n#include "generated/reason.h"\n'
                      "struct Engine {};\n", {"core/Engine.h"}),
    "generated/reason.h": ("sce/include", "enum Reason {};\n",
                           {"generated/reason.h", "core/Engine.h"}),
    "sce/forge/span.h": ("backends/cpp/forge-runtime/include",
                         "struct Span {};\nvoid at(LAMBDA);\n", {"sce/forge/span.h"}),
    "sce/engine/tables.h": ("backends/c/runtime/include",
                            '#include "sce/portability.h"\nstruct Tables {};\n',
                            {"sce/engine/tables.h"}),
    "sce/portability.h": ("backends/c/runtime/include", "#define SCE_API\n",
                          {"sce/portability.h", "sce/engine/tables.h"}),
}


def embed_manifest_failures(repo_root: Path) -> list[str]:
    """What `the-embed-manifest-is-kept-only-where-a-scan-would-agree` refuses,
    as sentences: a plan of `scripts/embed_manifest.py` that leaves out a header
    a scan would read otherwise, or scans one it need not; a manifest or a stamp
    of some scans that is not that of all; a stamp `settle` leaves that does not
    say what is so; a `check` that passes a stamp or a manifest it should
    refuse; and a step, a gate or an action that does not ask as it has to."""
    import tempfile
    failures: list[str] = []
    program = "scripts/embed_manifest.py"
    emitter = "scripts/emit_embed_manifest.sh"

    def say(what: str) -> None:
        failures.append(f"embed-manifest: {what}")

    ours = loaded_program(repo_root, program)
    reader = loaded_program(repo_root, "scripts/_embed_manifest_filter.py")
    if ours is None or reader is None:
        return [f"embed-manifest: {program} or the filter could not be loaded"]
    with tempfile.TemporaryDirectory() as scratch:
        root, machine, package, work = (
            Path(scratch).resolve() / name for name in ("tree", "machine", "package", "work"))
        paths = {name: f"{tree}/{name}" for name, (tree, _, _) in EMBED_HEADERS.items()}
        texts = {name: text for name, (_, text, _) in EMBED_HEADERS.items()}
        readers = {name: by for name, (_, _, by) in EMBED_HEADERS.items()}
        every = {name for name, by in readers.items() if by}

        def put(path: str, content) -> None:
            target = root / path
            target.parent.mkdir(parents=True, exist_ok=True)
            if content is None:
                target.unlink()
            elif isinstance(content, bytes):
                target.write_bytes(content)
            else:
                target.write_text(content, encoding="utf-8")

        for path in [*ours[0].TOOLS, "third_party/dependencies.json",
                     "scripts/lib/sce_build_jobs.sh"]:
            put(path, (repo_root / path).read_bytes())
        put(ours[0].SOURCES_CMAKE,
            "set(SCE_BASE_INCLUDE_DIRS\n    common\n    core\n    generated\n)\n")
        for name, text in texts.items():
            put(paths[name], text)
        (machine / "bin").mkdir(parents=True)
        for name, text in {"clang": EMBED_CLANG, "bin/cmake": EMBED_CMAKE,
                           "version": "clang version 1\n",
                           "driver": "searches /usr/include\n",
                           "probed": "#define HAS_FORMAT 0\n",
                           "system.h": "struct System {};\n"}.items():
            (machine / name).write_text(text, encoding="utf-8")
        for name in ("clang", "bin/cmake"):
            (machine / name).chmod(0o755)
        for name in ours[0].INCLUDE_ROOT_DEPENDENCIES:
            (machine / name).mkdir()

        loaded = loaded_program(root, program)
        if loaded is None:
            return [f"embed-manifest: a copy of {program} could not be loaded"]
        module = loaded[0]
        module.sce_third_party.tree = lambda name: machine / name
        clang = {"__name__": "clang", "__file__": str(machine / "clang")}
        exec(compile(EMBED_CLANG, "clang", "exec"), clang)

        def run_clang(*args: str) -> subprocess.CompletedProcess:
            status, out, err = clang["answer"](args)
            if status:
                raise module.Unread(f"clang failed: {err}")
            return subprocess.CompletedProcess(args, 0, out.encode(), err.encode())

        module.run_clang = run_clang
        both = (module.MANIFEST, module.STAMP)

        def pack() -> None:
            shutil.rmtree(package, ignore_errors=True)
            module.copy_headers(package / "include")

        def planned() -> tuple[set[str], str]:
            """The headers a plan for the package has scanned, and why."""
            why = module.plan(package, work, 1, False)
            return set((work / module.SCAN).read_text(encoding="utf-8").splitlines()), why

        def scanned(every_header: bool = False) -> tuple[set[str], str]:
            """The headers planned for the package as it is, and why, with the
            manifest and the stamp of their scans written into it."""
            why = module.plan(package, work, 1, every_header)
            headers = (work / module.SCAN).read_text(encoding="utf-8").splitlines()
            flags = module.clang_flags(module.include_roots(package))
            for header in headers:
                _, dump, _ = clang["answer"](
                    ["-ast-dump=json", *flags, str(package / "include" / header)])
                gave = work / module.GAVE / f"{header}.jsonl"
                gave.parent.mkdir(parents=True, exist_ok=True)
                gave.write_text(
                    filtered_dump(reader[0], dump.encode(), str(package / "include"))[1],
                    encoding="utf-8")
            module.write(package, work)
            return set(headers), why

        def written() -> tuple[bytes, bytes]:
            return ((package / "MANIFEST.json").read_bytes(),
                    (package / "MANIFEST.inputs").read_bytes())

        def committed() -> tuple[bytes, ...]:
            return tuple((root / path).read_bytes() for path in both)

        def own(stamp: bytes, whole: bytes) -> str:
            """`stamp` with only the scans `whole` holds, those of this machine."""
            held, all_of_it = (module.stamped(part.decode()) for part in (stamp, whole))
            return held._replace(scans={
                name: {read: gave for read, gave in known.items()
                       if read in all_of_it.scans.get(name, {})}
                for name, known in held.scans.items()}).text()

        @contextlib.contextmanager
        def moved(changes):
            """The tree with each path of `changes` given the content beside it
            (`None` removes it, an absolute path is the machine's) and the package
            made from it, and then as it was, embed/ with it."""
            before = {}
            for path in {**changes, **dict.fromkeys(both)}:
                held = root / path
                before[path] = held.read_bytes() if held.is_file() else None
            try:
                for path, content in changes.items():
                    put(path, content)
                pack()
                yield
            finally:
                for path, content in before.items():
                    if content is not None or (root / path).is_file():
                        put(path, content)

        def scans(label: str, changes, wanted: set[str], reason: str = "") -> str:
            """Hold the plan after `changes` to the headers `wanted` and to a
            reason that names `reason`, and what comes of it to what comes of
            scanning every header; the manifest."""
            with moved(changes):
                headers, why = scanned()
                some = written()
                all_of_them, _ = scanned(every_header=True)
                whole = written()
            if headers != wanted:
                say(f"{label}: {sorted(headers)} were scanned, and what moved is read by "
                    f"{sorted(wanted)}: {why}")
            if reason not in why:
                say(f"{label}: the plan does not name {reason!r}: {why}")
            if not changes and all_of_them != every:
                say(f"{label}: every header was asked for, and {sorted(all_of_them)} "
                    f"were scanned")
            if some[0] != whole[0] or own(some[1], whole[1]) != whole[1].decode():
                say(f"{label}: the manifest or the stamp of scanning {sorted(headers)} is "
                    f"not, byte for byte, that of scanning every header")
            return some[0].decode()

        with environment([module.ALWAYS_SCAN], {}):
            (root / "embed").mkdir()
            pack()
            first, why = scanned()
            module.settle(package)
            if first != every or "there is no embed/MANIFEST.inputs" not in why:
                say(f"with no stamp yet, {sorted(first)} were scanned: {why}")
            scans("nothing moved", {}, set(), "clang version 1")
            manifest, stamp = (part.decode() for part in committed())
            lines = stamp.splitlines(keepends=True)
            entries = [line for line in lines if not line.startswith("#")]
            of_a = next(line for line in lines
                        if line.startswith("scan ") and line.endswith(" common/A.h\n"))
            read_a, gave_a = of_a.split(" ")[1:3]
            a, b, wide, engine, reason, types_h, span = (paths[name] for name in (
                "common/A.h", "common/B.h", "common/Wide.h", "core/Engine.h",
                "generated/reason.h", "types.h", "sce/forge/span.h"))

            def edited(path: str) -> bytes:
                return (root / path).read_bytes() + b"\n// moved\n"

            record = (root / "third_party/dependencies.json").read_text(encoding="utf-8")
            archive = module.sce_third_party.entry("quickjs", record)["sha256"]
            on_machine = {name: str(machine / name) for name in
                          ("version", "driver", "probed", "system.h", "broken")}
            # A comment at the end of a header changes no declaration, and its
            # scan reads another file all the same.
            for name, path in paths.items():
                scans(name, {path: edited(path)}, readers[name], path)
            for path in module.TOOLS:
                scans(path, {path: edited(path)},
                      every if path in module.SCANNERS else set(), path)

            # (what moved, the change, the headers to scan, what the plan names).
            nearer = "sce/include/core/common/B.h"
            for case in [
                ("a declaration of a header others include", {
                    a: texts["common/A.h"].replace("struct A", "struct Other")},
                 readers["common/A.h"], a),
                ("a header's lines, its text as it was", {
                    span: "// a line\n" + texts["sce/forge/span.h"]},
                 {"sce/forge/span.h"}, span),
                ("a header only the generator wrote", {
                    "sce/include/generated/fresh.h": "enum Fresh {};\n"},
                 {"generated/fresh.h"}, "have no scan recorded: generated/fresh.h"),
                ("a header found nearer than the one a scan read", {
                    nearer: "struct Near {};\n"},
                 {"core/common/B.h", "core/Engine.h"}, nearer),
                ("a system header", {on_machine["system.h"]: "struct Else {};\n"},
                 {"types.h"}, "no recorded scan of them read: types.h"),
                ("a system header's lines, its text as it was", {
                    on_machine["system.h"]: "// a line\nstruct System {};\n"},
                 {"types.h"}, "no recorded scan of them read: types.h"),
                ("what a header's __has_include finds", {
                    on_machine["probed"]: "#define HAS_FORMAT 1\n"},
                 every, "no recorded scan of them read"),
                ("the version of clang", {on_machine["version"]: "clang version 2\n"},
                 every, "read by clang version 2 here as no recorded scan"),
                ("a directory clang searches", {on_machine["driver"]: "searches /opt\n"},
                 every, "read by clang version 1 here as no recorded scan"),
                ("a dependency's archive", {
                    "third_party/dependencies.json": record.replace(archive, "0" * 64)},
                 every, "dependencies.json#quickjs"),
                # What the stamp cannot say of a header has the header scanned.
                ("a header's scan left out of the stamp", {
                    module.STAMP: stamp.replace(of_a, "")},
                 {"common/A.h"}, "have no scan recorded: common/A.h"),
                ("another reading recorded of a header", {
                    module.STAMP: stamp.replace(read_a, "0" * 64)},
                 {"common/A.h"}, "no recorded scan of them read: common/A.h"),
                ("other declarations recorded of a header", {
                    module.STAMP: stamp.replace(of_a, of_a.replace(gave_a, "0" * 64))},
                 {"common/A.h"}, "than the manifest holds of what they read: common/A.h"),
                # A stamp or a manifest that cannot be taken at its word has
                # every one scanned.
                ("no stamp", {module.STAMP: None}, every, "there is no embed/MANIFEST.inputs"),
                ("an empty stamp", {module.STAMP: ""}, every, "cannot be read as a stamp"),
                ("a stamp cut short", {module.STAMP: stamp[:len(stamp) * 2 // 3]},
                 every, "cannot be read as a stamp"),
                ("a stamp of the form before this one", {module.STAMP: "".join(
                    [*(line for line in lines if not line.startswith("scan ")),
                     f"scan {'0' * 64} clang version 1\n"])},
                 every, "cannot be read as a stamp"),
                ("a stamp without its manifest and scans", {module.STAMP: "".join(
                    line for line in lines if not line.startswith(("manifest", "scan")))},
                 every, "cannot be read as a stamp"),
                ("a stamp without its inputs", {module.STAMP: "".join(
                    line for line in entries if line.startswith(("manifest", "scan")))},
                 every, "cannot be read as a stamp"),
                ("a stamp of a merge", {module.STAMP: "".join(
                    [*lines[:-1], "<<<<<<< ours\n", lines[-1], ">>>>>>> theirs\n"])},
                 every, "cannot be read as a stamp"),
                ("a stamp naming an input twice", {
                    module.STAMP: stamp + "0" * 40 + entries[0][40:]}, every, "a second time"),
                ("a stamp naming a scan twice", {module.STAMP: stamp + of_a},
                 every, "a second time"),
                ("a stamp of other bytes", {module.STAMP: b"\xff\x00" + stamp.encode()},
                 every, "cannot be read as a stamp"),
                ("no manifest", {module.MANIFEST: None}, every, "there is no embed/MANIFEST.json"),
                ("a manifest cut short", {module.MANIFEST: manifest[:-2]},
                 every, "embed/MANIFEST.json cannot be read"),
                ("a manifest changed by hand", {
                    module.MANIFEST: manifest.replace('"Types"', '"Typed"')},
                 every, "not the manifest its stamp was written with"),
                ("a manifest whose labels alone differ", {
                    module.MANIFEST: manifest.replace('"unknown"', '"v1"')}, set(), ""),
            ]:
                scans(*case)
            python, module.platform = module.platform, types.SimpleNamespace(
                python_version=lambda: "0.0")
            scans("the Python of the tools", {}, every, "no recorded scan")
            module.platform = python
            flags, module.clang_flags = module.clang_flags, (
                lambda roots: [*flags(roots), "-DEXTRA"])
            scans("a flag clang is given", {}, every, "no recorded scan")
            module.clang_flags = flags
            with environment([], {module.ALWAYS_SCAN: "1"}):
                scans(f"{module.ALWAYS_SCAN}=1", {}, every, module.ALWAYS_SCAN)

            # A header that goes takes its declarations out of the manifest,
            # though the header that included it is all that is scanned.
            without = {b: None, engine: '#include "generated/reason.h"\nstruct Engine {};\n'}
            if '"B"' not in manifest or '"B"' in scans(
                    "a header taken away", without, {"core/Engine.h"}, b):
                say("a header was taken away, and its declaration is still in the manifest")
            # An include a header gains is followed from then on.
            with moved({reason: '#include "types.h"\n' + texts["generated/reason.h"]}):
                gained, _ = scanned()
                module.settle(package)
                if gained != readers["generated/reason.h"]:
                    say(f"a header gained an include, and {sorted(gained)} were scanned")
                scans("the header another gained an include of", {types_h: edited(types_h)},
                      {"types.h"} | readers["generated/reason.h"], types_h)
            # Full is declared in common/A.h, which does not move here, and only
            # the scan of common/Wide.h gives it. The manifest cannot say so:
            # whatever else includes common/A.h is scanned, not taken to give it,
            # and Full goes with the macro.
            macro = {wide: "#define FULL\n" + texts["common/Wide.h"]}
            if '"Full"' not in scans("a macro before an include", macro, {"common/Wide.h"}):
                say("a declaration one includer's macro brings is not in the manifest")
            with moved(macro):
                scanned()
                module.settle(package)
                scans("nothing, after a macro of one includer", {},
                      readers["common/A.h"] - {"common/Wide.h"}, "gave other declarations")
                if '"Full"' in scans("the macro of one includer taken away", {
                        wide: texts["common/Wide.h"]}, readers["common/A.h"]):
                    say("no scan gives a declaration any more, and it is still in the "
                        "manifest")

            # What cannot be asked, or does not belong together, is refused.
            def refused(label: str, call, wanted: str) -> None:
                try:
                    call()
                    say(f"{label}, and nothing refused it")
                except SystemExit as err:
                    if wanted not in str(err):
                        say(f"{label}, and the refusal does not name {wanted!r}: {err}")

            with moved({on_machine["broken"]: ""}):
                refused("clang does not run", planned, "clang: broken")
            with moved({engine: '#include "none.h"\n'}):
                asked, why = planned()
                if asked != {"core/Engine.h"} or "none.h" not in why:
                    say(f"clang cannot read core/Engine.h, and {sorted(asked)} are to be "
                        f"scanned: {why}")
            with moved({}):
                (package / "include/common/A.h").write_text("struct Old {};\n",
                                                            encoding="utf-8")
                asked, why = planned()
                if asked != every or "common/A.h" not in why:
                    say(f"a package holds another header than the tree's, and "
                        f"{sorted(asked)} are to be scanned: {why}")
                refused("the stamp of a package that holds another header than the tree's",
                        scanned, "common/A.h")
            with moved({a: edited(a)}):
                planned()
                refused("a header to scan was not scanned",
                        lambda: module.write(package, work), "common/A.h")
                scanned()
                (package / "include/common/New.h").write_text("", encoding="utf-8")
                refused("the package changed after the plan",
                        lambda: module.write(package, work), "other headers")

            # What a scan leaves in embed/. A run that judges the committed files
            # leaves them where it agrees, whichever clang it has, and writes what
            # contradicts them: other declarations, or another outcome of a scan
            # that read what a recorded one read.
            judged = {module.ALWAYS_SCAN: "1"}
            with moved({on_machine["version"]: "clang version 2\n"}), environment([], judged):
                scanned()
                module.settle(package)
                if committed() != (manifest.encode(), stamp.encode()):
                    say("a run that judges the committed manifest agreed with it and "
                        "changed embed/")
            for label, changes in (
                    ("the declarations", {a: "struct Other {};\n"}),
                    ("what a recorded scan gave", {
                        module.STAMP: stamp.replace(of_a, of_a.replace(gave_a, "0" * 64))})):
                with moved(changes), environment([], judged):
                    before = committed()
                    scanned()
                    module.settle(package)
                    if committed() == before:
                        say(f"a run that judges the committed files found {label} to be "
                            f"otherwise, and embed/ does not show it")
            # Two machines each keep their scans of a header, and one that scans a
            # header that moved leaves the other its scans of the rest.
            with moved({on_machine["version"]: "clang version 2\n",
                        a: texts["common/A.h"]}):
                turns = []
                for version, text in ((2, None), (1, None), (1, "struct Other {};\n"),
                                      (2, None), (1, None)):
                    put(on_machine["version"], f"clang version {version}\n")
                    if text is not None:
                        put(a, text)
                    pack()
                    turns.append(scanned()[0])
                    module.settle(package)
                    if len(turns) == 1 and committed()[0] != manifest.encode():
                        say("a scan that found the same declarations changed the manifest")
                if turns != [every, set(), readers["common/A.h"], readers["common/A.h"], set()]:
                    say(f"two machines took turns, and scanned "
                        f"{[sorted(headers) for headers in turns]}")
                kept = []
                for version in range(3, 4 + module.SCANS_KEPT):
                    put(on_machine["version"], f"clang version {version}\n")
                    scanned()
                    module.settle(package)
                    held = module.stamped((root / module.STAMP).read_text(encoding="utf-8"))
                    kept.append(max(map(len, held.scans.values())))
                if max(kept) != module.SCANS_KEPT or min(kept) != 1:
                    say(f"more machines than a stamp keeps scans of left {kept} of a header")

            # The emitter itself, over a plan and over every header.
            tools = {"CLANG": str(machine / "clang"), "JOBS": "4",
                     "PATH": f"{machine / 'bin'}{os.pathsep}{os.environ.get('PATH', '')}"}

            def ran(*command) -> subprocess.CompletedProcess:
                return subprocess.run([str(part) for part in command], cwd=root,
                                      capture_output=True, text=True,
                                      env={**os.environ, **tools})

            def planned_run() -> subprocess.CompletedProcess:
                shutil.rmtree(work, ignore_errors=True)
                asked = ran("python3", program, "plan", package, work, "--jobs", 4)
                return asked if asked.returncode else ran(
                    "bash", emitter, "-d", package, "--planned", work)

            with moved({**without, a: texts["common/A.h"].replace("struct A", "struct C")}):
                some = planned_run()
                of_some = written() if some.returncode == 0 else None
                whole = ran("bash", emitter, "-d", package)
                of_all = written() if whole.returncode == 0 else None
                if ("Scanning 3 header(s)" not in some.stdout
                        or f"Scanning {len(every) - 1} header(s)" not in whole.stdout
                        or of_some is None or of_some != of_all):
                    say(f"{emitter} over a plan of 3 headers and over all {len(every) - 1} "
                        f"does not write the same bytes: {some.stdout + some.stderr!r} "
                        f"{whole.stdout + whole.stderr!r}")
            with moved({engine: '#include "none.h"\n'}):
                broken = planned_run()
                if (broken.returncode == 0 or (package / "MANIFEST.json").exists()
                        or "clang failed to parse standalone header: core/Engine.h"
                        not in broken.stderr):
                    say(f"a planned header does not compile alone, and {emitter} ended "
                        f"{broken.returncode}: {broken.stderr!r}")

            # What `check`, the gate's question, refuses with no clang at all.
            for label, changes, wanted in (
                    ("nothing moved", {on_machine["broken"]: ""}, 0),
                    ("a header moved", {a: "struct A { int a; };\n"}, 1),
                    ("an engine header of the C runtime moved", {
                        paths["sce/engine/tables.h"]: "\n"}, 1),
                    ("a manifest changed by hand", {
                        module.MANIFEST: manifest.replace('"Types"', '"Typed"')}, 1),
                    ("a stamp cut short", {module.STAMP: stamp[:-9]}, 1),
                    ("no stamp", {module.STAMP: None}, 1)):
                with moved(changes), contextlib.redirect_stderr(io.StringIO()):
                    answered = module.check(module.Snapshot(), "the tree")
                if answered != wanted:
                    say(f"check gave {answered} with {label}, not {wanted}")

    # The step asks once the generator has written the tree the package takes
    # headers from, and scans what the plan names. What judges the committed
    # manifest takes no plan: it scans every header, or has the step do so.
    step = script_code(repo_root / "scripts/regen_all_committed_trees.sh")
    order = [step.find(part) for part in (
        "materialize runtime-cpp", "package_embed.sh", f"python3 {program} plan",
        "emit_embed_manifest.sh", "--planned", f"{program} settle")]
    if -1 in order or order != sorted(order):
        say(f"the step does not write the tree, package it, ask, and then scan what the "
            f"plan names and settle, in that order: {order}")
    judge = script_code(repo_root / "scripts/gates/regen-reproduces.sh")
    if not re.search(r"\bSCE_EMBED_MANIFEST_SCAN=1\s[^)]*regen_all_committed_trees\.sh",
                     judge):
        say("scripts/gates/regen-reproduces.sh judges the committed manifest and does "
            "not have the step scan for it (SCE_EMBED_MANIFEST_SCAN=1)")
    for path in ("scripts/gates/embed-vendor.sh", "scripts/verify_embed_manifest.sh",
                 "scripts/verify_embed_payload.sh", "scripts/package_embed.sh"):
        code = script_code(repo_root / path)
        if re.search(r"--planned\b|regen_all_committed_trees", code):
            say(f"{path} is of what judges the manifest by a scan of every header, and it "
                f"can leave one out")

    # bx runs the step where one of the action's inputs moved, so what the
    # package carries and the stamp records is of them, or of what the action
    # writes: the headers of the C runtime's engine were in neither.
    action = bx_action_tables(repo_root).get("regen-embed-manifest", {})
    held = [glob_to_regex(p) for p in [*action.get("inputs", []),
                                       *action.get("outputs", [])]]
    ours = ours[0]
    needed = ours.on_disk(ours.pathspecs(), ours.include_dirs(ours.Snapshot()))
    needed += [ours.sce_third_party.RECORD]
    missing = [p for p in needed if not any(r.match(p) for r in held)]
    missing += [p for p in (ours.MANIFEST, ours.STAMP) if p not in action.get("inputs", [])]
    if missing or len(needed) < 100:
        say(f"of the {len(needed)} files the manifest is made from, [actions."
            f"regen-embed-manifest] of bx.toml reads and writes all but {missing}")
    return failures


def self_test(repo_root: Path) -> int:
    """Cases that pin the rules the registry must not break."""
    failures = []
    cases = 0

    ap = build_parser()

    def cli(*argv):
        """The registry asked in process, as the hook asks it: (status,
        stdout, stderr)."""
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            status = run_cli(ap, ap.parse_args(["--repo-root", str(repo_root),
                                                *argv]))
        return status, out.getvalue(), err.getvalue()

    # The gates whose subject only a caller gives, which no plan or run of the
    # cases below is given unless the case says so ("A gate with nothing to
    # judge"); the environment those cases read is cleared of the names.
    unsupplied = {s for s in GATES if gate_table.caller_subjects({s: GATES[s]})}

    def check(label, changed, want_full=None, want_has=(), want_lacks=(),
              want_unreached=(), want_owed=()):
        nonlocal cases
        cases += 1
        # As the landing queue asks: the commits of the change are given, and
        # no variable of a caller is.
        given = given_subjects(landing=True, environ={})
        keys, reason = select(repo_root, changed, given)
        # "Full" is every gate a push can run. `select` is what the hook
        # calls, so a `ci_only` gate is not missing from its answer — it was
        # never on offer, and counting it would make rule 1 unprovable here.
        offered = settle(GATES, left_to_ci(GATES), given).selected
        full = len(keys) == len(offered)
        if want_full is not None and full != want_full:
            failures.append(f"{label}: full={full}, wanted {want_full} ({reason})")
        for k in want_has:
            if k not in keys:
                failures.append(f"{label}: gate {k} missing from {keys}")
        for k in want_lacks:
            if k in keys:
                failures.append(f"{label}: gate {k} unexpectedly selected")
        # What the change must not even reach, for a `ci_only` gate no
        # selection holds: a trigger that widened would show only here.
        reached = matched(repo_root, changed)[0]
        for k in want_unreached:
            if k in reached:
                failures.append(f"{label}: gate {k} is reached by {changed}")
        # An update to main selects what any push selects (the owner's
        # decision of 2026-11-25, "What `ci_only` means"). The hook asks for
        # it with `--landing`, so the case asks the same command line; a
        # selection that branched on a landing again turns this red.
        _, landed, _ = cli("--changed", *changed, "--landing")
        if landed.splitlines() != keys:
            failures.append(
                f"{label}: an update to main selects {landed.split()}, not "
                f"what any push selects: {keys}")
        # And what it leaves out, every reached `ci_only` gate, is named as
        # hosted CI's to audit after landing (`--ci-owed`, as the hook asks).
        if want_owed:
            _, owed_text, _ = cli("--changed", *changed, "--ci-owed", "--landing")
            owed = {ln.split()[0] for ln in owed_text.splitlines() if ln.strip()}
            for k in want_owed:
                if k not in owed:
                    failures.append(
                        f"{label}: --ci-owed on an update to main does not "
                        f"name {k}, a ci_only gate the change reaches, as "
                        f"audited after landing: {sorted(owed)}")

    # Rule 1 — the safety property. A path nobody classified runs everything.
    check("unclassified", ["some_new_top_level_dir/thing.txt"], want_full=True)
    # A `ci_only` gate is not on offer to the hook, including on the path
    # that hands back everything. Rule 1 is the case where an exclusion is
    # easiest to forget and least visible: it returns the whole table, so a
    # filter applied only to the narrow path would put the expensive gate
    # back into exactly the pushes that are already the longest.
    check("ci-only-stays-out-of-the-full-run",
          ["some_new_top_level_dir/thing.txt"], want_lacks=["mutation-rounds"])
    # Both halves of the mutation corpus are `ci_only` now — the applies-check
    # measured 168s once it was timed in a run of its own — so what this case
    # can still say is that editing a casefile is CLASSIFIED and buys neither
    # of them. That is the property rule 1 would otherwise hide by handing
    # back everything.
    check("ci-only-stays-out-of-a-scoped-run",
          ["sce-build/tests/mutations/ai_loop_history_rust.cases"],
          want_full=False, want_lacks=["mutation-rounds", "mutation-cases"])
    # Rule 3 — an always-on gate must not classify. Were the catch-all
    # allowed to count, this path would read as known and rule 1 would never
    # fire again for anything.
    # The witness is `mutation-cases` rather than `tree-hygiene`: both ride
    # the same unfiltered workflow and are therefore both always-on, and
    # `tree-hygiene` became `ci_only` when it was measured at 193s, so it is
    # no longer in any answer the hook gives. The property under test is
    # unchanged — an always-on gate still runs, and still does not classify.
    check("catch-all-does-not-classify", ["brand_new_dir/file.xyz"],
          want_full=True, want_has=["http-endpoint-ssot"])
    # Every other workflow classifies its own edits by naming itself in its
    # `paths:`. The unfiltered one has no such list to name itself in, so
    # editing it is unclassified and buys the full run.
    check("unfiltered-workflow-self", [".github/workflows/tree-hygiene.yml"],
          want_full=True)
    # Docs-only runs the tree-wide gates and nothing else: prose is still
    # tracked source as far as the marker gate is concerned.
    check("inert", ["README.md", ".claude/settings.json"],
          want_full=False, want_has=["http-endpoint-ssot"], want_lacks=["workspace-tests"])
    # A SCE-VERIFIES marker must reach the catalog gate.
    check("verifies-marker", ["tests/mesh/CustomTcpSocketOptionsTest.cpp"],
          want_has=["spec-snapshot"])
    # The hook's own sources are read by the tree-wide gates. They reach the
    # change through the unfiltered workflow, so the whole workspace sweep
    # no longer has to run to judge a hook edit.
    check("hook-self", ["tools/git-hooks/gate_registry.py"],
          want_full=False, want_has=["http-endpoint-ssot"], want_lacks=["workspace-tests"])
    # A gate script edit is judged the same way, for the same reason.
    check("gate-script-self", ["scripts/gates/clippy.sh"],
          want_full=False, want_has=["http-endpoint-ssot"], want_lacks=["workspace-tests"])
    # formal-isolation-sees-every-proved-file. A commit changes a check only
    # by changing a file of docs/formal or a file the proofs manifest declares
    # proved, so each of those selects the judge of what changes a check. Read
    # from the manifest, so a file proved tomorrow outside the gate's globs
    # turns this red rather than leaving its contracts unjudged.
    # A specification a proof includes (docs/adr/0165, D8) is held as its
    # contracts are, so it selects the judge too.
    proofs_manifest = repo_root / "docs" / "formal" / "proofs.json"
    declared_proofs = json.loads(proofs_manifest.read_text(encoding="utf-8")).get("proofs", [])
    proved = [proof.get("file") for proof in declared_proofs]
    included = [path for proof in declared_proofs for path in proof.get("includes", [])]
    if not proved:
        cases += 1
        failures.append("formal-isolation: docs/formal/proofs.json declares no proved "
                        "file, so the case below read nothing")
    for path in proved + included:
        check(f"formal-isolation-sees-{path}", [path], want_has=["formal-isolation"])
    # A seam document an implementation of docs/formal/seams.json is held to is
    # held whole, as a promise is (docs/adr/0170, D6), so it selects the judge
    # too. Read from the manifest for the reason the proved files are.
    seams_manifest = repo_root / "docs" / "formal" / "seams.json"
    declared_seams = json.loads(seams_manifest.read_text(encoding="utf-8")).get(
        "implementations", [])
    seam_documents = sorted({implementation.get("seam") for implementation in declared_seams})
    if not seam_documents:
        cases += 1
        failures.append("formal-isolation: docs/formal/seams.json declares no "
                        "implementation, so the case below read nothing")
    for path in seam_documents:
        check(f"formal-isolation-sees-{path}", [path], want_has=["formal-isolation"])
    # formal-seams-sees-every-implementation. What a body's verdict reads, its
    # seam and its file, and of a Rust body its crate's manifest, of a C11 body
    # its header, the other files it is compiled with and a header of each
    # directory it names, selects the judge of seams, read from the manifest so a
    # body declared tomorrow outside the gate's globs turns this red rather than
    # leaving its proof unrun.
    def read_by(implementation):
        paths = [implementation.get("seam"), implementation.get("file")]
        if implementation.get("lane") == "c11":
            paths.append(implementation.get("interface"))
            paths.extend(implementation.get("sources", []))
            paths.extend(f"{directory}/any.h" for directory in implementation.get("include", []))
        else:
            paths.append(f"{implementation.get('crate')}/Cargo.toml")
        return paths
    implementation_paths = sorted({path for implementation in declared_seams
                                   for path in read_by(implementation)})
    # The gate is `ci_only`, so no push selects it: the case asks that an
    # update to main names it as hosted CI's to audit after landing.
    for path in implementation_paths:
        check(f"formal-seams-sees-{path}", [path], want_owed=["formal-seams"])
    check("formal-seams-sees-its-manifest", ["docs/formal/seams.json"],
          want_owed=["formal-seams"])
    # formal-theorems-sees-every-module-of-a-theorem. What a theorem's proof
    # reads, the module of its model, its assumptions and its lemmas, selects
    # the judge of theorems, read from the manifest so a theorem declared
    # tomorrow over a module outside the gate's globs turns this red rather
    # than leaving its proof unrun. The gate refuses a manifest that declares
    # no theorem, so one that declares none turns this red too.
    models_manifest = repo_root / "docs" / "formal" / "models.json"
    declared_models = json.loads(models_manifest.read_text(encoding="utf-8")).get(
        "models", [])
    theorem_modules = sorted({
        name
        for model in declared_models
        for theorem in model.get("theorems", [])
        for name in [model.get("module"),
                     (theorem.get("assumptions") or {}).get("module"),
                     *theorem.get("lemmas", [])]
        if name})
    if not theorem_modules:
        cases += 1
        failures.append("formal-theorems: docs/formal/models.json declares no theorem, "
                        "which the gate refuses, so the case below read nothing")
    # The gate is `ci_only`, so no push selects it: the case asks that an
    # update to main names it as hosted CI's to audit after landing.
    for name in theorem_modules:
        path = f"docs/formal/{name}.tla"
        check(f"formal-theorems-sees-{path}", [path], want_owed=["formal-theorems"])
    check("formal-theorems-sees-its-manifest", ["docs/formal/models.json"],
          want_owed=["formal-theorems"])
    check("formal-isolation-sees-a-model", ["docs/formal/EngineInbox.tla"],
          want_has=["formal-isolation"])
    # A ledger-only edit needs the citation gates, not the C++ build.
    check("ledger-only", ["docs/sce-ledger/mesh/.atomic/workspace.atomic.json"],
          want_full=False, want_lacks=["nostd-mcu", "forge-cpp", "ledger-citations"])
    # Rust source pulls in the Rust gates a push still runs. `workspace-tests`
    # used to be asserted here and is now `ci_only`, so it is checked from the
    # other side: the path must still be CLASSIFIED. A ci_only gate keeps its
    # triggers for exactly this reason — they are what stop rule 1 from
    # handing back the whole table for a path the registry does understand.
    # `clippy` is `ci_only` too since docs/adr/0196, and stays classified the
    # same way.
    check("rust", ["sce-build/src/mesh/deploy.rs"], want_full=False,
          want_has=["forge-goldens", "workspace-compiles"],
          want_lacks=["workspace-tests", "clippy", "codegen-build"])
    # The same edit on an update to main: every `check` asks the hook's
    # `--landing` too, so this case says what the landing leaves to hosted
    # CI. The workspace suite is reached and `ci_only`: the landing does not
    # run it, and `--ci-owed` names it as audited after landing.
    check("rust-landing", ["sce-build/src/mesh/deploy.rs"], want_full=False,
          want_has=["forge-goldens", "workspace-compiles"],
          want_lacks=["workspace-tests", "clippy", "codegen-build"],
          want_owed=["workspace-tests", "clippy"])
    # the-landing-judges-that-the-workspace-compiles. A Rust source of a member
    # that is not the generator's crate, one of its tests or its manifest, or a
    # document a crate compiles in, selects the compile of the workspace on an
    # update to main, and the lint of the same targets stays hosted CI's to
    # audit. A document no crate compiles in selects neither: read over the
    # tree, whose documents under docs/ the compile reads by name alone.
    for path in ("backends/rust/mesh/src/lib.rs",
                 "backends/rust/mesh/tests/a_test_new_there.rs",
                 "backends/rust/mesh/Cargo.toml"):
        check(f"compiles-landing-{path}", [path], want_full=False,
              want_has=["workspace-compiles"],
              want_lacks=["clippy", "workspace-tests"],
              want_owed=["clippy", "workspace-tests"])
    check("compiles-landing-a-document-compiled-in",
          ["docs/SCE_SERVER_DEPLOY.md"], want_full=False,
          want_has=["workspace-compiles"], want_lacks=["clippy"],
          want_unreached=["clippy"])
    for path in ("docs/SCE_SIM_HOST.md", "README.md",
                 "docs/adr/0196-a-landing-judges-the-checks-that-finish-in-"
                 "two-minutes-and-hosted-ci-audits-every-gate-that-builds.md"):
        check(f"compiles-landing-prose-{path}", [path], want_full=False,
              want_unreached=["workspace-compiles", "clippy"])
    # And in the plan a landing runs, each unit by its name.
    cases += 1
    _, compiles_text, compiles_err = cli(
        "--plan", "--rust", "1.0.0", "--landing", "--changed",
        "backends/rust/mesh/src/lib.rs")
    compiles_planned = {unit_gate(json.loads(ln)["name"])
                        for ln in compiles_text.splitlines() if ln.strip()}
    if "workspace-compiles" not in compiles_planned or "clippy" in compiles_planned:
        failures.append(
            f"compiles-landing: a change to a Rust source of the Mesh crate is "
            f"planned for a landing as {sorted(compiles_planned)}, not with the "
            f"compile of the workspace and without its lint "
            f"({compiles_err.strip()})")
    # An integration test of the generator crate is compiled by the workspace
    # suite, the compile of the workspace and clippy, and by no build of the
    # generator or the C++ tree. The gates it must not reach are `ci_only` and
    # in no selection, so the case asks what the change reaches.
    check("crate-test-landing", ["sce-build/tests/gate_registry_contract.rs"],
          want_full=False, want_has=["workspace-compiles"],
          want_lacks=["workspace-tests", "clippy"],
          want_unreached=["cpp-suite-wasm", "w3c-cpp", "cpp-suite", "w3c-c11",
                          "w3c-wasm", "install-consumer",
                          "cpp-interface-standard", "forge-rust",
                          "drift-suites", "c11-mcu", "example-codegen",
                          "targets", "doc-content", "generated-deterministic"],
          want_owed=["workspace-tests", "clippy"])
    # a-document-a-judged-gate-reads-selects-it (INERT, `docs/**/*.md`). A
    # document under `docs/` that no trigger names is inert, so one a gate a
    # landing judges reads must be named by that gate's trigger. Held over the
    # tree, then over a fixture: a gate whose script hands a document to a
    # command is refused while its trigger leaves the document out, and passes
    # once it names it.
    cases += 1
    failures.extend(f"a-document-a-judged-gate-reads-selects-it: {f}"
                    for f in document_read_failures(repo_root))
    doc_probe = "docs/SCE_SEAMS.md"
    doc_text = f'python3 tools/probe.py "{doc_probe}"\n'
    for doc_triggers, want_refused in (({"doc-probe": ["tools/probe.py"]}, True),
                                       ({"doc-probe": [doc_probe]}, False)):
        said = document_read_failures(repo_root, {"doc-probe": {}},
                                      doc_triggers, {"doc-probe": doc_text})
        if want_refused != bool(said) or (said and doc_probe not in said[0]):
            failures.append(
                f"a-document-a-judged-gate-reads-selects-it: a gate whose "
                f"script reads {doc_probe} with triggers {doc_triggers} was "
                f"answered {said}")
    # Each document classified by the rule rather than by name, and a file
    # of another kind under `docs/` still unknown.
    for doc in ("docs/SCE_SEAMS.md", "docs/SCE_SIM_HOST.md",
                "docs/a_new_directory/A_NEW_NOTE.md"):
        check("document-by-rule", [doc], want_full=False,
              want_lacks=["formal-parse"])
    check("not-a-document-under-docs", ["docs/a_new_directory/model.json"],
          want_full=True)

    # Rule 1 on an update to main: every gate a push can run, which is the
    # set `PUSH_BUDGET_S` bounds, and no `ci_only` gate.
    check("unclassified-landing", ["some_new_top_level_dir/thing.txt"],
          want_full=True, want_has=["codegen-build", "formal-isolation",
                                    "workspace-compiles"],
          want_lacks=["cpp-suite-wasm", "windows-msvc", "mutation-rounds",
                      "clippy"])
    # A document under `docs/` that no path-scoped gate reads does not buy
    # rule 1's answer, and the two that a suite reads reach that suite. The
    # tree-wide sweep (`tree-hygiene`) and the suite are `ci_only`: hosted
    # CI audits them after landing, and `--ci-owed` says so.
    for doc in ("docs/SCE_CODEC_CONSUMER_MIGRATION.md",
                "docs/SCE_TEST_PROFILE.md"):
        check("document-landing", [doc], want_full=False,
              want_has=["http-endpoint-ssot"], want_lacks=["tree-hygiene"],
              want_unreached=["workspace-tests"], want_owed=["tree-hygiene"])
    for doc in ("docs/SCE_LUA_TRANSLATION_SEAM.md",
                "docs/SCE_TTCN3_LANE.md"):
        check("read-document-landing", [doc], want_full=False,
              want_lacks=["tree-hygiene", "workspace-tests"],
              want_owed=["tree-hygiene", "workspace-tests"])
    # Dependency closure: an example-only change reaches `example-codegen`,
    # which runs the program of `codegen-build` and is `ci_only`. Hosted CI runs
    # the one with the other; a push that runs neither builds no program.
    check("example-dep", ["examples/smart_light/smart_light.scxml"],
          want_lacks=["example-codegen", "codegen-build"],
          want_owed=["example-codegen"])
    # A template edit must reach the committed-tree drift gate, and the
    # goldens, which are what the templates write.
    check("template", ["tools/codegen/templates/mesh/cpp/mesh_transport.h.jinja2"],
          want_full=False, want_has=["forge-goldens"],
          want_lacks=["drift-suites", "codegen-build"], want_owed=["drift-suites"])
    # doc-check.yml edits must reach the gate that mirrors it. Under the
    # numbered table this gate was mapped to the no_std workflow, so an edit
    # to doc-check.yml alone did not select it.
    cases += 1
    # It is `ci_only`, so the reach is read before a push drops it.
    reached, _ = matched(repo_root, [".github/workflows/doc-check.yml"])
    if "rustdoc-links" not in reached:
        failures.append("doc-check-self: rustdoc-links missing from " + str(sorted(reached)))

    # ── The judgment of an update to main ───────────────────────────
    #
    # a-landing-leaves-every-reached-ci-only-gate-to-the-audit. The owner's
    # decision of 2026-11-25 ("What `ci_only` means"): a landing runs the
    # gates any push runs, each unit with `--landing`, and names the reached
    # `ci_only` gates as hosted CI's to audit after landing. A Rust source
    # edit reaches `workspace-tests`, which is `ci_only`, so the landing's
    # plan, asked as the hook asks it, has no unit of it, every unit it has
    # says `--landing`, and its account names the suite. A plan that branched
    # on a landing again (a unit of a `ci_only` gate), lost the flag
    # (`plan_units`) or stopped naming what it left (`name_audited`) turns
    # this red.
    cases += 1
    rust_path = ["sce-build/src/mesh/deploy.rs"]
    witness = "workspace-tests"
    if not GATES[witness].get("ci_only") \
            or witness not in matched(repo_root, rust_path)[0]:
        failures.append(
            f"landing: {witness} is no longer a ci_only gate {rust_path[0]} "
            f"reaches, so this case reads nothing; pick another witness")
    status, plan_text, plan_err = cli("--plan", "--rust", "1.0.0", "--changed",
                                      *rust_path, "--landing")
    landing_units = [json.loads(ln) for ln in plan_text.splitlines()
                     if ln.strip()]
    planned = {unit_gate(u["name"]) for u in landing_units}
    if status != 0 or not landing_units:
        failures.append(
            f"landing: the plan of an update to main that edits {rust_path[0]} "
            f"ended {status} with {len(landing_units)} unit(s): {plan_err}")
    if planned - set(select(repo_root, rust_path)[0]):
        failures.append(
            f"landing: the plan of an update to main runs "
            f"{sorted(planned - set(select(repo_root, rust_path)[0]))}, which "
            f"no push selects; a landing selects what any push selects")
    for unit in landing_units:
        if "--landing" not in unit.get("argv", []):
            failures.append(
                f"landing: unit {unit['name']} of an update to main runs "
                f"{unit.get('argv')}, without --landing, so a skip would pass")
    if f"after landing: {witness} is ci_only, audited after landing by " \
            not in plan_err:
        failures.append(
            f"landing: the plan of an update to main does not name {witness} "
            f"as left to hosted CI's audit: {plan_err}")
    # The notice is the same on every push: `--ci-owed` names what hosted CI
    # audits, and on an update to main that is what it audits after landing.
    cases += 1
    owed_main = cli("--changed", *rust_path, "--ci-owed", "--landing")[1]
    owed_branch = cli("--changed", *rust_path, "--ci-owed")[1]
    if owed_main != owed_branch:
        failures.append(
            f"landing: --ci-owed names {owed_main.split()} on an update to "
            f"main and {owed_branch.split()} on a push of another ref; both "
            f"leave out the same gates")
    if witness not in {ln.split()[0] for ln in owed_main.splitlines()
                       if ln.strip()}:
        failures.append(
            f"landing: --ci-owed does not name {witness} on an update to main, "
            f"which reaches it and leaves it to hosted CI: {owed_main!r}")

    # an-obligation-gate-is-never-ci-only (docs/adr/0169, D7). Every gate of
    # the table that discharges obligations runs where the landing is judged,
    # and the rule refuses one that does not: a probe marked both is named.
    cases += 1
    for slug in obligation_gates_held_out(GATES):
        failures.append(
            f"obligation-gate: {slug} discharges obligations and is ci_only; a "
            f"discharge is never left to hosted CI (docs/adr/0169, D7)")
    probe = {"probe": {"discharges_obligations": True, "ci_only": True},
             "tests": {"ci_only": True},
             "judged": {"discharges_obligations": True}}
    if obligation_gates_held_out(probe) != ["probe"]:
        failures.append(
            f"obligation-gate: the rule names {obligation_gates_held_out(probe)} "
            f"of a probe whose one obligation gate is ci_only, not ['probe']")

    # a-landing-leaves-out-exactly-the-ci-only-gates. An unclassified path
    # reaches every gate (rule 1), so the landing's answer there is the table
    # less every `ci_only` gate, the set `budget_is_not_exceeded` holds to
    # `PUSH_BUDGET_S`, and what it leaves out is exactly the `ci_only` gates.
    cases += 1
    ci_only_gates = {s for s in GATES if GATES[s].get("ci_only")}
    unclassified = ["some_new_top_level_dir/thing.txt"]
    full_keys = cli("--changed", *unclassified, "--landing")[1].split()
    judged_there = set(GATES) - ci_only_gates - unsupplied
    if set(full_keys) != judged_there:
        failures.append(
            f"landing: an unclassified path on an update to main runs "
            f"{len(full_keys)} gate(s), not the {len(judged_there)} that are not "
            f"ci_only and have something to judge; missing="
            f"{sorted(judged_there - set(full_keys))} "
            f"extra={sorted(set(full_keys) - judged_there)}")
    if left_out(repo_root, unclassified) != ci_only_gates:
        failures.append(
            f"landing: what an update to main leaves out is "
            f"{sorted(left_out(repo_root, unclassified))}, not the ci_only "
            f"gates {sorted(ci_only_gates)}")

    # a-full-fleet-run-leaves-out-what-the-fleet-cannot-place-or-bound. The
    # one selection that still reads `platform` and `audited_after_landing`:
    # `--plan --all --landing`, which `PREPUSH_FULL=1` asks for on an update
    # to main. It keeps every other gate, `ci_only` included, and names the
    # ones it left.
    cases += 1
    platforms = fleet_platforms(repo_root)
    if not platforms:
        failures.append(
            "platform: no `[platform.<name>]` table was read from bx.toml, so "
            "every gate that names a platform reads as off the fleet")
    off_fleet = {s for s in GATES
                 if GATES[s].get("platform") is not None
                 and GATES[s]["platform"] not in platforms}
    audited = {s for s in GATES if GATES[s].get("audited_after_landing")}
    status, full_text, full_err = cli("--plan", "--rust", "1.0.0", "--all",
                                      "--landing")
    full_covered: set[str] = set()
    for unit in (json.loads(ln) for ln in full_text.splitlines() if ln.strip()):
        gate = unit_gate(unit["name"])
        full_covered |= {gate} | transitive_deps(gate)
    left_there = off_fleet | audited | unsupplied
    if status != 0 or full_covered != set(GATES) - left_there:
        failures.append(
            f"full-landing: --plan --all --landing ended {status} covering "
            f"{len(full_covered)} gate(s), not every gate but the ones off the "
            f"fleet, the audited ones and the ones with nothing to judge; "
            f"missing={sorted(set(GATES) - left_there - full_covered)} "
            f"extra={sorted(full_covered & left_there)}")
    for slug in sorted(off_fleet | audited):
        if f"after landing: {slug} " not in full_err:
            failures.append(
                f"full-landing: --plan --all --landing leaves out {slug} "
                f"without naming it: {full_err}")
    # a-landing's-dry-plan-plans-what-a-landing-runs ("A landing's dry
    # plan"). The set's own command, given bx's plan parameters, plans every
    # gate a push can select and none other, each unit as a landing's, and a
    # unit whose gate reads the change set carries the range the parameters
    # name. A pair half given plans nothing. A command that names its
    # selection is planned as it says: the full run's gives the units it
    # gives without them.
    cases += 1
    land_base, land_tip = "1" * 40, "2" * 40
    with plan_params({"BX_LAND_BASE": land_base, "BX_LAND_TIP": land_tip}):
        status, dry_text, dry_err = cli("--plan", "--rust", "1.0.0", "--all")
        _, full_given_text, _ = cli("--plan", "--rust", "1.0.0", "--all",
                                    "--landing")
    landable = drop_ci_only(set(GATES)) - unsupplied
    for slug in list(landable):
        landable |= transitive_deps(slug)
    dry_covered: set[str] = set()
    carried_range = 0
    for unit in (json.loads(ln) for ln in dry_text.splitlines() if ln.strip()):
        gate = unit_gate(unit["name"])
        closure = {gate} | transitive_deps(gate)
        dry_covered |= closure
        if "--landing" not in unit.get("argv", []):
            failures.append(
                f"dry-plan: {unit['name']} is planned as {unit.get('argv')}, "
                f"without --landing, which every unit of a landing's "
                f"judgment carries")
        if any("CHANGES" in GATES[s].get("commits", []) for s in closure):
            if f"{land_base}..{land_tip}" in unit.get("argv", []):
                carried_range += 1
            else:
                failures.append(
                    f"dry-plan: {unit['name']} reads the change set and is "
                    f"planned as {unit.get('argv')}, without the range the "
                    f"plan parameters name")
    if status != 0 or dry_covered != landable:
        failures.append(
            f"dry-plan: the set's own plan given bx's plan parameters ended "
            f"{status} covering {len(dry_covered)} gate(s), not every gate a "
            f"push can select; missing={sorted(landable - dry_covered)} "
            f"extra={sorted(dry_covered - landable)} ({dry_err.strip()})")
    if carried_range == 0 and any("CHANGES" in GATES[s].get("commits", [])
                                  for s in landable):
        failures.append("dry-plan: no unit of the dry plan carried the range, "
                        "though a gate a push can select reads the change set")
    with plan_params({"BX_LAND_BASE": land_base}):
        half_status, half_text, _ = cli("--plan", "--rust", "1.0.0", "--all")
    if half_status != 2 or half_text.strip():
        failures.append(
            f"dry-plan: BX_LAND_BASE without BX_LAND_TIP ended {half_status} "
            f"and planned {len(half_text.splitlines())} unit(s); bx gives both "
            f"or neither, so a half pair plans nothing")
    given_names = sorted(json.loads(ln)["name"]
                         for ln in full_given_text.splitlines() if ln.strip())
    full_names = sorted(json.loads(ln)["name"]
                        for ln in full_text.splitlines() if ln.strip())
    if given_names != full_names:
        failures.append(
            f"dry-plan: --plan --all --landing plans {len(given_names)} unit(s) "
            f"given bx's plan parameters and {len(full_names)} without them; a "
            f"command that names its selection is planned as it says")

    # a-pre-land-plan-is-the-landing's-and-what-it-owes ("The set a session
    # runs before it lands"). For a change to the generator's library the plan
    # covers what the change reaches, the `ci_only` gates among it (`clippy`
    # and `workspace-tests`), less what the fleet cannot run, which it names;
    # every unit is a landing's, and a unit the landing's own plan of the same
    # change holds is planned with the same argv, so the queue keeps its pass.
    # The selections that are no change are refused.
    cases += 1
    pre_change = ["sce-build/src/lib.rs"]
    pre_status, pre_text, pre_err = cli("--plan", "--rust", "1.0.0",
                                        "--pre-land", "--changed", *pre_change)
    _, land_text, _ = cli("--plan", "--rust", "1.0.0", "--landing",
                          "--changed", *pre_change)
    pre_units = [json.loads(ln) for ln in pre_text.splitlines() if ln.strip()]
    pre_reached = matched(repo_root, pre_change)[0]
    pre_wanted = drop_hosted_only(pre_reached, fleet_platforms(repo_root)) \
        - unsupplied
    pre_covered: set[str] = set()
    for unit in pre_units:
        gate = unit_gate(unit["name"])
        pre_covered |= {gate} | transitive_deps(gate)
        if "--landing" not in unit.get("argv", []):
            failures.append(f"pre-land: {unit['name']} is planned as "
                            f"{unit.get('argv')}, without --landing")
    if pre_status != 0 or pre_covered != pre_wanted:
        failures.append(
            f"pre-land: the plan of {pre_change} ended {pre_status} covering "
            f"{len(pre_covered)} gate(s); missing="
            f"{sorted(pre_wanted - pre_covered)} "
            f"extra={sorted(pre_covered - pre_wanted)} ({pre_err.strip()})")
    for slug in ("clippy", "workspace-tests"):
        if slug not in pre_covered:
            failures.append(f"pre-land: a change to the generator's library "
                            f"does not plan {slug}, a ci_only gate it reaches")
    for slug in hosted_only(repo_root, pre_reached):
        if f"after landing: {slug} " not in pre_err:
            failures.append(f"pre-land: the plan leaves out {slug} without "
                            f"naming it: {pre_err.strip()}")
    land_argv = {json.loads(ln)["name"]: json.loads(ln).get("argv")
                 for ln in land_text.splitlines() if ln.strip()}
    shared = [u for u in pre_units if u["name"] in land_argv]
    if not shared:
        failures.append("pre-land: no unit of the plan is one the landing's "
                        "plan of the same change holds")
    for unit in shared:
        if unit.get("argv") != land_argv[unit["name"]]:
            failures.append(
                f"pre-land: {unit['name']} is planned as {unit.get('argv')} "
                f"before landing and {land_argv[unit['name']]} by the "
                f"landing, two keys for one unit")
    for refused in (("--all",), ("--named", "clippy"),
                    ("--landing", "--changed", *pre_change)):
        status, text, _ = cli("--plan", "--rust", "1.0.0", "--pre-land",
                              *refused)
        if status != 2 or text.strip():
            failures.append(f"pre-land: --pre-land {' '.join(refused)} ended "
                            f"{status} and planned {len(text.splitlines())} "
                            f"unit(s), not refused")

    # The filter itself, on a fixture, so it keeps measuring when the live
    # table has no gate off the fleet.
    cases += 1
    platform_fixture = {
        "anywhere": {},
        "on-linux": {"platform": "linux"},
        "on-macos": {"platform": "macos"},
        "audited": {"audited_after_landing": "its cost has no bound"},
    }
    kept = drop_hosted_only(set(platform_fixture), {"linux"},
                            table=platform_fixture)
    if kept != {"anywhere", "on-linux"}:
        failures.append(
            f"platform-fixture: with only `linux` declared the fleet keeps "
            f"{sorted(kept)}; a gate naming no platform and a gate naming a "
            f"declared one stay, a gate naming another goes, and so does one "
            f"audited after landing")
    # The reason a landing gives for each gate it leaves, one per kind: an
    # unbounded cost wins over a platform, a platform the fleet lacks is
    # named with its reason, and any other gate by its workflows.
    cases += 1
    why_fixture = {
        "unbounded": {"audited_after_landing": "its cost has no bound",
                      "platform": "macos"},
        "elsewhere": {"platform": "macos", "platform_reason": "a Mac"},
        "on-linux": {"platform": "linux", "workflows": ["l.yml"]},
        "slow": {"workflows": ["a.yml", "b.yml"]},
        "orphan": {},
    }
    for slug, want in (
            ("unbounded", "is audited after landing (its cost has no bound)"),
            ("elsewhere", "needs platform 'macos', which bx.toml does not "
                          "declare (a Mac)"),
            ("on-linux", "is ci_only, audited after landing by l.yml"),
            ("slow", "is ci_only, audited after landing by a.yml, b.yml"),
            ("orphan", "is ci_only, audited after landing by no workflow")):
        got = why_audited(slug, {"linux"}, table=why_fixture)
        if got != want:
            failures.append(f"why-audited: {slug} reads {got!r}, not {want!r}")

    # a-gate-audited-after-landing-is-ci-only-and-says-why. It is left out of
    # even a full fleet run for its cost, so it has to be `ci_only` (no push
    # can run it either), it has to name the workflow that audits it, and the
    # judgment prints the reason, so it has to be one.
    cases += 1
    for slug, spec in sorted(GATES.items()):
        if "audited_after_landing" not in spec:
            continue
        if not spec.get("ci_only"):
            failures.append(
                f"audited: {slug} is left out of a full fleet run and is not "
                f"ci_only; a push would run it")
        if not spec.get("workflows"):
            failures.append(
                f"audited: {slug} is left to hosted CI after landing and "
                f"names no workflow, so nothing judges it")
        why = spec["audited_after_landing"]
        if not isinstance(why, str) or len(why.strip()) < 40:
            failures.append(
                f"audited: {slug} is audited after landing with no reason "
                f"saying what bounds its cost in no landing")
    if not audited:
        failures.append(
            "audited: no gate says it is audited after landing, so the rule "
            "above is held by nothing")

    # a-gate-off-the-fleet-is-ci-only-and-says-why. Such a gate is left out of
    # even a full fleet run, so it has to be `ci_only` (no push can run it on
    # the fleet either), it has to name the workflow that audits it, and the
    # reason is printed in the judgment, so it has to be one.
    cases += 1
    for slug, spec in sorted(GATES.items()):
        if "platform" not in spec:
            continue
        if not isinstance(spec["platform"], str) or not spec["platform"]:
            failures.append(
                f"platform: {slug} declares platform={spec['platform']!r}; it "
                f"is the name of a platform, as bx.toml spells one")
            continue
        if spec["platform"] in platforms:
            continue
        if not spec.get("ci_only"):
            failures.append(
                f"platform: {slug} runs on {spec['platform']!r}, which bx.toml "
                f"does not declare, and is not ci_only; no push can run it")
        if not spec.get("workflows"):
            failures.append(
                f"platform: {slug} is off the fleet and names no workflow, so "
                f"nothing judges it before or after landing")
        why = spec.get("platform_reason")
        if not isinstance(why, str) or len(why.strip()) < 40:
            failures.append(
                f"platform: {slug} is off the fleet with no `platform_reason` "
                f"saying what that runner has that the fleet does not")

    # a-gate-in-an-image-runs-there-with-what-only-it-needs. On a fixture: a
    # dependency only the gate in an image needs goes in with it, and one a
    # gate on the host also needs stays on the host.
    cases += 1
    image_fixture = {
        "build": {},
        "on-host": {"deps": ["build"]},
        "boxed": {"deps": ["build"], "container": "x/Containerfile"},
    }
    alone = container_placement(["build", "boxed"], table=image_fixture)
    if alone != [("container", "boxed", "x/Containerfile")]:
        failures.append(
            f"placement-fixture: a gate in an image and its own dependency were "
            f"placed as {alone}; the dependency runs inside, with it")
    mixed = container_placement(["build", "on-host", "boxed"],
                                table=image_fixture)
    if mixed != [("host", "build", ""), ("host", "on-host", ""),
                 ("container", "boxed", "x/Containerfile")]:
        failures.append(
            f"placement-fixture: with a gate on the host that needs the same "
            f"dependency, the run was placed as {mixed}")

    # a-gate-in-an-image-says-so-everywhere. Its Containerfile is a tracked
    # file, an edit of it selects the gate, and its unit asks bx for docker,
    # which a build machine has only under a rootless daemon.
    cases += 1
    image_gates = 0
    image_triggers = gate_triggers(repo_root)
    for slug, spec in sorted(GATES.items()):
        containerfile = spec.get("container")
        if containerfile is None:
            continue
        image_gates += 1
        if not isinstance(containerfile, str) \
                or not (repo_root / containerfile).is_file():
            failures.append(
                f"container: {slug} runs in the image {containerfile!r} "
                f"builds, and there is no such file")
            continue
        pats = [glob_to_regex(g) for g in image_triggers[slug]]
        if not any(p.match(containerfile) for p in pats):
            failures.append(
                f"container: {slug} runs in the image {containerfile} builds, "
                f"and no trigger of its own selects an edit of that file")
        if CONTAINER_NEED not in spec.get("needs", []):
            failures.append(
                f"container: {slug} runs in an image and its unit does not ask "
                f"bx for {CONTAINER_NEED!r}, so it could go to a machine that "
                f"cannot start one")
    if image_gates == 0:
        failures.append(
            "container: no gate runs in an image, so this case read nothing; "
            "cpp-interface-standard does")

    # a-gate-image-builds-on-the-selected-rust. No image installs Rust: a
    # toolchain installed in the image is no release the unit's key names. The
    # runner hands its own selection in instead, mounted read-only where the
    # runner inside looks, with the release as `--rust`.
    cases += 1
    for slug, spec in sorted(GATES.items()):
        containerfile = spec.get("container")
        if not isinstance(containerfile, str) \
                or not (repo_root / containerfile).is_file():
            continue
        for line in image_last_stage(script_code(repo_root / containerfile)):
            if IMAGE_INSTALLS_RUST.search(line):
                failures.append(
                    f"container: {containerfile} (the image of {slug}) "
                    f"installs or runs Rust ({line.strip()[:70]!r}); the "
                    f"runner mounts the release it selected, and an image's "
                    f"own would be a compiler the unit's key does not name")
                break
    runner_file = repo_root / "scripts" / "gate"
    runner_text = script_code(runner_file) if runner_file.is_file() else ""
    in_container = re.search(r"^gate_in_container\(\)\s*\{\n(.*?)^\}",
                             runner_text, re.M | re.S)
    if in_container is None:
        failures.append(
            "container: scripts/gate defines no `gate_in_container`, so no gate "
            "in an image can run, and this case reads nothing")
    else:
        for mark in CONTAINER_RUNNER_MARKS:
            if mark not in in_container.group(1):
                failures.append(
                    f"container: `gate_in_container` in scripts/gate no longer "
                    f"holds {mark!r}: the gate in the image would not run on "
                    f"the Rust this run selected")
        if CONTAINER_JOBS_MARK not in in_container.group(1):
            failures.append(
                f"container: `gate_in_container` in scripts/gate no longer "
                f"holds {CONTAINER_JOBS_MARK!r}: a cargo in the image would start "
                f"a job for every processor of the machine, not the jobs the "
                f"unit was given")
        # a-gate-in-an-image-builds-with-this-run's-settings. The array names
        # the settings, the runner hands them in, and no entry names one again.
        named = re.search(r"^BUILD_ENV=\(([^)]*)\)", runner_text, re.M)
        if named is None or tuple(named.group(1).split()) != CONTAINER_BUILD_ENV \
                or CONTAINER_BUILD_ENV_MARK not in in_container.group(1):
            failures.append(
                f"container: scripts/gate no longer hands every image the build "
                f"settings {list(CONTAINER_BUILD_ENV)} (BUILD_ENV): a gate in an "
                f"image would build the generator with whole DWARF and "
                f"incrementally, whatever this run builds with")
        for slug, spec in sorted(GATES.items()):
            again = sorted(set(spec.get("container_env") or [])
                           & set(CONTAINER_BUILD_ENV))
            if again:
                failures.append(
                    f"container_env: {slug} names {again}, which the runner "
                    f"hands every image (BUILD_ENV in scripts/gate)")

    # a-gate-in-an-image-is-handed-what-its-lane-sets. A name in
    # `container_env` is a variable spelled as one, of a gate that runs in an
    # image, other than its part, and set by a workflow the gate mirrors (a
    # key of an `env:` mapping, or an assignment its steps make, to a command
    # or to `$GITHUB_ENV`): a name no lane sets hands nothing in and reads as
    # if it did.
    cases += 1
    for slug, spec in sorted(GATES.items()):
        names = spec.get("container_env")
        if names is None:
            continue
        if not spec.get("container"):
            failures.append(
                f"container_env: {slug} names variables to hand into an image "
                f"and runs in none")
        if not isinstance(names, list) or not names:
            failures.append(
                f"container_env: {slug} declares {names!r}; it is a list of "
                f"variable names, absent when there are none")
            continue
        lanes = "\n".join(
            (repo_root / ".github" / "workflows" / wf).read_text(encoding="utf-8")
            for wf in spec.get("workflows", [])
            if (repo_root / ".github" / "workflows" / wf).is_file())
        for name in names:
            if not isinstance(name, str) or not CONTAINER_ENV_NAME.match(name):
                failures.append(
                    f"container_env: {slug} names {name!r}, which is not a "
                    f"variable's name")
                continue
            if name == spec.get("shard_env"):
                failures.append(
                    f"container_env: {slug} names its part's variable {name}, "
                    f"which goes into the image as `--shard`")
            if not re.search(rf"^\s*{name}:|\b{name}=", lanes, re.M):
                failures.append(
                    f"container_env: {slug} hands {name} into its image and "
                    f"no workflow it mirrors ({spec.get('workflows')}) sets it")

    # a-gate-image-starts-with-the-seccomp-profile-its-entry-asks. Each key of
    # `gate_table.SECCOMP_PROFILES` is True or absent, on a gate that runs in
    # an image, one key an entry, and the runner starts that image with what
    # `gate_table.py container-options` names for it. Any other value would
    # read as asked and change nothing, and a runner that stopped reading the
    # options would start the image under Docker's default profile, under
    # which the namespaces of cpp-suite's cases are refused and
    # ThreadSanitizer's programs cannot start with randomisation off.
    # The fixture holds the reader to each refusal and to well-formed entries.
    cases += 1
    failures.extend(container_seccomp_failures(
        GATES, in_container.group(1) if in_container is not None else None))
    fixture_refusals = container_seccomp_failures(
        {"in-an-image": {"container": "tools/ci-images/host/Containerfile",
                         "container_user_namespaces": True},
         "fixed-layout": {"container": "tools/ci-images/host/Containerfile",
                          "container_fixed_address_layout": True},
         "says-yes": {"container": "tools/ci-images/host/Containerfile",
                      "container_fixed_address_layout": "yes"},
         "on-the-host": {"container_user_namespaces": True},
         "asks-for-both": {"container": "tools/ci-images/host/Containerfile",
                           "container_user_namespaces": True,
                           "container_fixed_address_layout": True}},
        "")
    if any("in-an-image" in f or "fixed-layout" in f for f in fixture_refusals) \
            or not any("says-yes" in f for f in fixture_refusals) \
            or not any("on-the-host" in f for f in fixture_refusals) \
            or not any("asks-for-both" in f for f in fixture_refusals) \
            or sum("no longer holds" in f for f in fixture_refusals) \
            != len(CONTAINER_OPTIONS_MARKS):
        failures.append(
            "seccomp: the reader no longer refuses exactly the fixture's "
            "malformed entries and the runner that holds none of the marks: "
            f"{fixture_refusals!r}")
    # A gate that names a key gets that key's profile, and no other; a gate
    # that names none gets no option at all, so every other image starts
    # under Docker's own default.
    for spec, wanted in (
            ({}, []),
            ({"container_user_namespaces": True},
             [gate_table.USER_NAMESPACE_PROFILE]),
            ({"container_fixed_address_layout": True},
             [gate_table.ADDRESS_LAYOUT_PROFILE])):
        got = gate_table.container_options(spec)
        want = [option for path in wanted for option in
                ("--security-opt",
                 f"seccomp={gate_table.HERE.parent.parent / path}")]
        if got != want:
            failures.append(
                f"seccomp: gate_table.py starts the image of an entry {spec!r} "
                f"with {got!r}, not {want!r}")
    # A ThreadSanitizer program starts with randomisation off only where its
    # image lets `setarch -R` set the persona: every gate in an image whose
    # script starts one (`sce_gate_tsan_start` in scripts/gates/lib.sh)
    # names `container_fixed_address_layout`, and no other gate does, so
    # no image is given the rule for a program it never starts.
    for slug, spec in sorted(GATES.items()):
        script = repo_root / "scripts" / "gates" / f"{slug}.sh"
        starts = script.is_file() and bool(re.search(
            r"^\s*sce_gate_tsan_start\b", script_code(script), re.M))
        asks = spec.get("container_fixed_address_layout") is True
        if starts and spec.get("container") and not asks:
            failures.append(
                f"container_fixed_address_layout: {slug} starts ThreadSanitizer "
                f"programs in its image (sce_gate_tsan_start) and does not ask "
                f"for the profile that lets setarch -R turn randomisation off")
        elif asks and not starts:
            failures.append(
                f"container_fixed_address_layout: {slug} asks for the profile "
                f"that lets setarch -R turn randomisation off and starts no "
                f"ThreadSanitizer program (sce_gate_tsan_start)")
    # Each profile those images start with is Docker's default and the rules
    # SECCOMP_ADDITIONS names for its key, and nothing more: a rule added
    # beside them would widen what every such image lets its cases do without
    # this file saying so. The fixture holds the reader to a profile with one
    # rule more and to a default that is not the pinned release's.
    base_path = repo_root / SECCOMP_BASE
    for key, profile_name in gate_table.SECCOMP_PROFILES.items():
        profile_path = repo_root / profile_name
        if not base_path.is_file() or not profile_path.is_file():
            failures.append(
                f"{key}: {SECCOMP_BASE} or {profile_name} is missing, so no "
                f"image can start with the profile its gate asks for")
            continue
        base_bytes = base_path.read_bytes()
        failures.extend(seccomp_profile_failures(
            key, base_bytes, profile_path.read_bytes()))
        widened = json.loads(profile_path.read_bytes())
        widened["syscalls"].append({"names": ["mount"], "action": "SCMP_ACT_ALLOW"})
        if not seccomp_profile_failures(
                key, base_bytes, json.dumps(widened).encode()) \
                or not seccomp_profile_failures(
                    key, base_bytes + b" ", profile_path.read_bytes()):
            failures.append(
                f"{key}: the reader accepts a profile with a rule more than "
                f"the default and its additions, or a default that is not the "
                f"pinned release's")

    # a-gate-image-is-pinned. Every image a gate runs in names its base by
    # digest and reads its package indexes from dated snapshots alone, its
    # packages from a mirror first and the snapshot after it, each held to the
    # snapshot's signed index, its base's own sources removed first, so a
    # rebuild of one context yields the same packages (docs/adr/0145, D3;
    # docs/adr/0215, D6); what else it reads is held by
    # `a-gate-image-fetches-only-what-it-names-by-digest`. An image in
    # IMAGES_NOT_YET_PINNED is read the other way: once it is pinned, the
    # entry is stale. The fixture holds the reader to each refusal.
    cases += 1
    digest = "a" * 64
    gi_list_name = "mirrors-ubuntu.list"
    ubuntu_source = f"mirror+file:/etc/apt/mirrors/{gi_list_name}"
    gi_snapshot = "https://snapshot.ubuntu.com/ubuntu/20261126T000000Z/"
    gi_mirror = "http://mirror.example.org/ubuntu/"
    gi_mirror_line = f"{gi_mirror}\tpriority:1 type:deb"
    gi_snapshot_line = f"{gi_snapshot}\tpriority:2 type:index type:deb"
    pinned_list = f"# a comment\n\n{gi_mirror_line}\n{gi_snapshot_line}\n"
    gi_list_mount = f"--mount=type=bind,source={gi_list_name},target=/run/sce-apt/{gi_list_name}"
    gi_list_install = IMAGE_MIRROR_INSTALL.format(name=gi_list_name)
    pinned_fixture = "\n".join([
        f"FROM ubuntu:24.04@sha256:{digest} AS base",
        f"RUN {gi_list_mount} \\",
        f"    {IMAGE_BASE_SOURCES_REMOVED} \\",
        f"    && {gi_list_install} \\",
        f"    && printf '%s\\n' 'Types: deb' 'URIs: {ubuntu_source}' \\",
        "        >/etc/apt/sources.list.d/archive.sources \\",
        "    && sce_apt update && sce_apt install -y git",
        "FROM base"])
    pinned_context = {gi_list_name: pinned_list}

    def gi_listed(*lines):
        return {gi_list_name: "\n".join(lines) + "\n"}

    for label, text, context, want in (
            ("pinned", pinned_fixture, pinned_context, 0),
            ("a base by tag", pinned_fixture.replace(f"@sha256:{digest}", ""), pinned_context, 1),
            ("a live archive", pinned_fixture.replace(
                ubuntu_source, "http://archive.ubuntu.com/ubuntu"), pinned_context, 1),
            ("a one-line live archive", pinned_fixture.replace(
                "'Types: deb' 'URIs:", "'deb http://deb.debian.org/debian trixie main' 'URIs:", 1),
             pinned_context, 1),
            ("no source of its own", "\n".join(
                line for line in pinned_fixture.splitlines() if "URIs:" not in line),
             pinned_context, 1),
            ("the base's sources kept", pinned_fixture.replace(IMAGE_BASE_SOURCES_REMOVED, "true"),
             pinned_context, 1),
            ("an install through apt-get", pinned_fixture.replace(
                ubuntu_source, "http://archive.ubuntu.com/ubuntu").replace("sce_apt", "apt-get"),
             pinned_context, 1),
            ("a list not installed", pinned_fixture.replace(gi_list_install, "true"),
             pinned_context, 1),
            ("a list not bound", pinned_fixture.replace(gi_list_mount, "--network=default"),
             pinned_context, 1),
            ("a list the context does not hold", pinned_fixture, {}, 1),
            ("an index from the mirror too", pinned_fixture, gi_listed(
                gi_mirror_line.replace("type:deb", "type:index type:deb"), gi_snapshot_line), 2),
            ("a snapshot of no date", pinned_fixture, gi_listed(
                gi_mirror_line, gi_snapshot_line.replace("20261126T000000Z", "latest")), 1),
            ("a live archive for the indexes", pinned_fixture, gi_listed(
                gi_mirror_line, gi_snapshot_line.replace(gi_snapshot,
                                                         "https://archive.ubuntu.com/ubuntu/")), 1),
            ("a snapshot that serves no package", pinned_fixture, gi_listed(
                gi_mirror_line, gi_snapshot_line.replace(" type:deb", "")), 1),
            ("a snapshot asked first", pinned_fixture, gi_listed(
                gi_mirror_line.replace("priority:1", "priority:3"), gi_snapshot_line), 1),
            ("a line of no type", pinned_fixture, gi_listed(
                gi_mirror_line.replace(" type:deb", ""), gi_snapshot_line), 1),
            ("a line of no priority", pinned_fixture, gi_listed(
                gi_mirror_line.replace("priority:1 ", ""), gi_snapshot_line), 1),
            ("a line of another type", pinned_fixture, gi_listed(
                gi_mirror_line.replace("type:deb", "type:dsc"), gi_snapshot_line), 1),
            ("a line with no tab", pinned_fixture, gi_listed(
                gi_mirror_line.replace("\t", " "), gi_snapshot_line), 1),
            ("a mirror over ftp", pinned_fixture, gi_listed(
                gi_mirror_line.replace("http://", "ftp://"), gi_snapshot_line), 1),
            ("no index at all", pinned_fixture, gi_listed(gi_mirror_line), 1)):
        got = image_pin_failures("x/Containerfile", text, context)
        if len(got) != want:
            failures.append(f"image-pinned: the fixture {label} gave {len(got)} "
                            f"refusal(s), not {want}: {got!r}")
    image_files = sorted({spec["container"] for spec in GATES.values()
                          if isinstance(spec.get("container"), str)})
    for containerfile in image_files:
        path = repo_root / containerfile
        if not path.is_file():
            continue
        found = image_pin_failures(
            containerfile, path.read_text(encoding="utf-8"),
            {entry.name: entry.read_text(encoding="utf-8", errors="replace")
             for entry in path.parent.iterdir() if entry.is_file()})
        if containerfile in IMAGES_NOT_YET_PINNED:
            if not found:
                failures.append(f"image-pinned: {containerfile} names its base by digest "
                                f"and its archive by date now; drop it from "
                                f"IMAGES_NOT_YET_PINNED")
            continue
        failures.extend(f"image-pinned: {f}" for f in found)
    for containerfile in sorted(set(IMAGES_NOT_YET_PINNED) - set(image_files)):
        failures.append(f"image-pinned: IMAGES_NOT_YET_PINNED names {containerfile}, "
                        f"which no gate runs in")

    # a-gate-image-takes-its-time-from-its-context. Every time in an image is
    # the SOURCE_DATE_EPOCH its Containerfile declares before its first stage,
    # the date of the snapshot its packages are read at, and not a commit's: an
    # image is addressed by its context, so two commits that hold one context
    # build one image (docs/adr/0215, the third amendment of 2026-12-18; issues
    # 2, 3 and 4, opened by the weekly rebuild, found the host image's layers
    # differing by the times a cached step kept). Every stage declares it again
    # before it runs anything, so a step a builder's cache holds was built with
    # it, and `rewrite-timestamp`, which only lowers a time, gives every file
    # that step wrote this one. The recipe reads it from the context and hands
    # it to the build, and neither the recipe nor a caller of it hands a build
    # another time or reads a commit's. The fixtures hold the readers to each.
    cases += 1
    for containerfile in image_files:
        path = repo_root / containerfile
        if not path.is_file():
            continue
        failures.extend(f"image-epoch: {f}" for f in image_epoch_failures(
            containerfile, path.read_text(encoding="utf-8"),
            {entry.name: entry.read_text(encoding="utf-8", errors="replace")
             for entry in path.parent.iterdir() if entry.is_file()}))
    gi_epoch = (f"ARG X_RELEASE=1\n"
                f"ARG SOURCE_DATE_EPOCH=1795651200\n"
                f"FROM ubuntu:24.04@sha256:{digest} AS base\n"
                f"{IMAGE_EPOCH_IN_STAGE}\n"
                f"RUN --network=none true\n"
                f"FROM base AS built\n"
                f"{IMAGE_EPOCH_IN_STAGE}\n"
                f"RUN --network=none \\\n    true\n"
                f"FROM base\n"
                f"{IMAGE_EPOCH_IN_STAGE}\n"
                f"COPY --from=built /x /x\n"
                f"RUN --network=none true\n")
    if gate_image.source_date_epoch(gi_epoch) != "1795651200":
        failures.append(f"image-epoch: the epoch of the fixture was read as "
                        f"{gate_image.source_date_epoch(gi_epoch)!r}, not '1795651200'")
    for label, text, context, refused in (
            ("an epoch every stage declares, the snapshot's", gi_epoch, pinned_context, False),
            ("an image that reads no snapshot", gi_epoch, {}, False),
            ("no epoch", gi_epoch.replace("ARG SOURCE_DATE_EPOCH=1795651200\n", ""),
             pinned_context, True),
            ("two epochs", gi_epoch.replace("ARG X_RELEASE=1\n",
                                            "ARG SOURCE_DATE_EPOCH=1795651200\n"),
             pinned_context, True),
            ("an epoch declared in the first stage alone", gi_epoch.replace(
                "ARG SOURCE_DATE_EPOCH=1795651200\n", "").replace(
                f"AS base\n{IMAGE_EPOCH_IN_STAGE}\n",
                f"AS base\n{IMAGE_EPOCH_IN_STAGE}=1795651200\n"), pinned_context, True),
            ("a stage that runs before it declares the epoch", gi_epoch.replace(
                f"FROM base AS built\n{IMAGE_EPOCH_IN_STAGE}\n", "FROM base AS built\n"),
             pinned_context, True),
            ("a stage that declares an epoch of its own", gi_epoch.replace(
                f"FROM base\n{IMAGE_EPOCH_IN_STAGE}\n",
                f"FROM base\n{IMAGE_EPOCH_IN_STAGE}=1\n"), pinned_context, True),
            ("the time of the commit that built it", gi_epoch.replace(
                "=1795651200", "=1797557674"), pinned_context, True),
            ("the date of an older snapshot", gi_epoch, gi_listed(
                gi_mirror_line, gi_snapshot_line.replace("20261126T", "20261127T")), True)):
        got = image_epoch_failures("x/Containerfile", text, context)
        if bool(got) != refused:
            failures.append(f"image-epoch: the fixture {label} was "
                            f"{'taken' if not got else f'refused: {got}'}")
    gi_epoch_texts = {path: script_code(repo_root / path)
                      for path in [*IMAGE_BUILD_CALLERS, BUILD_RECIPE]
                      if (repo_root / path).is_file()}
    failures.extend(f"image-epoch: {f}" for f in image_epoch_recipe_failures(gi_epoch_texts))
    if len(gi_epoch_texts) == len(IMAGE_BUILD_CALLERS) + 1:
        for label, path, change in (
                ("a recipe that takes no epoch from the context", BUILD_RECIPE,
                 lambda t: t.replace(' epoch "$containerfile"', ' address "$containerfile"')),
                ("a recipe that builds at the time it runs", BUILD_RECIPE,
                 lambda t: t.replace('SOURCE_DATE_EPOCH="$epoch"',
                                     'SOURCE_DATE_EPOCH="$(date +%s)"')),
                ("a builder that hands the recipe an epoch", gate_image.BUILDER_WORKFLOW,
                 lambda t: t.replace('--jobs "$SCE_GATE_BUILD_JOBS"',
                                     '--epoch "$SOURCE_DATE_EPOCH" --jobs "$SCE_GATE_BUILD_JOBS"')),
                ("a runner that builds at its commit's time", "scripts/gate",
                 lambda t: t.replace("gate_image_build() {\n",
                                     "gate_image_build() {\n"
                                     "    epoch=\"$(git log -1 --format=%ct HEAD)\"\n"))):
            gi_changed = dict(gi_epoch_texts)
            gi_changed[path] = change(gi_epoch_texts[path])
            if gi_changed[path] == gi_epoch_texts[path] \
                    or not image_epoch_recipe_failures(gi_changed):
                failures.append(f"image-epoch: {label} was taken")

    # a-gate-image-is-addressed-by-its-inputs. An image's address is the
    # digest of its build context in its family's repository
    # (tools/git-hooks/gate_image.py), so the tree names the image a gate runs
    # in and nothing beside the tree does. The fixture computes the digest as
    # the header of gate_image.py states it and holds the reader to it: an
    # edit of a file, of a file's execute bit, a new file and an edit one
    # directory down each move the address, and a link does not. The table's
    # images are one a family, since a family is a repository.
    cases += 1
    import base64
    import hashlib
    import tempfile

    with tempfile.TemporaryDirectory() as scratch:
        gi_root = Path(scratch)
        gi_context = gi_root / "images" / "fam"
        (gi_context / "sub").mkdir(parents=True)
        gi_file = "images/fam/Containerfile"
        gi_files = {"Containerfile": b"FROM scratch\n", "a.txt": b"a\n",
                    "sub/b.txt": b"b\n"}
        for gi_name, gi_content in gi_files.items():
            (gi_context / gi_name).write_bytes(gi_content)
            (gi_context / gi_name).chmod(0o644)
        gi_listing = "".join(
            f"{hashlib.sha256(gi_files[gi_name]).hexdigest()} - {gi_name}\n"
            for gi_name in sorted(gi_files, key=lambda name: name.encode("utf-8")))
        gi_expected = (f"{gate_image.REGISTRY}/sce-gate-fam:{gate_image.ADDRESS_PREFIX}"
                       f"{hashlib.sha256(gi_listing.encode('utf-8')).hexdigest()}")
        gi_addressed = gate_image.address(gi_root, gi_file)
        if gi_addressed != gi_expected:
            failures.append(f"image-address: the fixture's context is addressed as "
                            f"{gi_addressed}, not {gi_expected}")
        if gate_image.input_digest(gi_file, gi_addressed) \
                != gi_expected.rpartition(gate_image.ADDRESS_PREFIX)[2]:
            failures.append(f"image-address: {gi_addressed} was not read back as the "
                            f"digest of its context")
        for gi_other in (gi_addressed.replace("sce-gate-fam", "sce-gate-other"),
                         gi_addressed.replace(gate_image.ADDRESS_PREFIX, ""),
                         gi_addressed[:-1]):
            if gate_image.input_digest(gi_file, gi_other) is not None:
                failures.append(f"image-address: {gi_other} was read as an address "
                                f"of the image of {gi_file}")
        gi_unmoved = []

        def gi_moves(label, undo):
            if gate_image.address(gi_root, gi_file) == gi_addressed:
                gi_unmoved.append(label)
            undo()

        (gi_context / "a.txt").write_bytes(b"c\n")
        gi_moves("an edited file", lambda: (gi_context / "a.txt").write_bytes(b"a\n"))
        (gi_context / "a.txt").chmod(0o755)
        gi_moves("a file made executable", lambda: (gi_context / "a.txt").chmod(0o644))
        (gi_context / "new.txt").write_bytes(b"n\n")
        gi_moves("a new file", (gi_context / "new.txt").unlink)
        (gi_context / "sub" / "b.txt").write_bytes(b"d\n")
        gi_moves("an edit one directory down",
                 lambda: (gi_context / "sub" / "b.txt").write_bytes(b"b\n"))
        for label in gi_unmoved:
            failures.append(f"image-address: {label} left the address where it was, "
                            f"so two contexts would name one image")
        (gi_context / "link").symlink_to("a.txt")
        if gate_image.address(gi_root, gi_file) != gi_addressed:
            failures.append("image-address: a link moved the address; a build does "
                            "not read it as a file of the context")
    try:
        gi_images = gate_image.images(GATES)
    except ValueError as error:
        failures.append(f"image-address: {error}")
        gi_images = []
    if sorted(containerfile for _, containerfile in gi_images) != image_files:
        failures.append(f"image-address: the images listed for the builder are "
                        f"{gi_images}, and the gates run in {image_files}")
    try:
        gate_image.images({"a": {"container": "x/fam/Containerfile"},
                           "b": {"container": "y/fam/Containerfile"}})
        failures.append("image-address: two Containerfiles of one family were "
                        "listed, and they would share one repository")
    except ValueError:
        pass

    # a-provenance-names-the-inputs-of-its-image. The builder attests a SLSA
    # v1 provenance whose dependencies name the commit and the context by the
    # digest its address carries (`predicate` in gate_image.py), and a reader
    # takes an image only when such a provenance is of that image
    # (`provenance`). The fixture holds the reader to what the builder
    # writes, as an envelope and as a bare statement, and to a refusal of each
    # part that would let another image or other inputs through.
    cases += 1
    gi_file = "images/fam/Containerfile"
    gi_address = (f"{gate_image.REGISTRY}/sce-gate-fam:{gate_image.ADDRESS_PREFIX}"
                  f"{'1' * 64}")
    gi_digest = "sha256:" + "2" * 64
    gi_commit = "3" * 40

    def gi_attested(predicate, subject=gi_digest, kind=gate_image.PROVENANCE_TYPE,
                    envelope=True):
        statement = {"_type": "https://in-toto.io/Statement/v1",
                     "subject": [{"name": f"{gate_image.REGISTRY}/sce-gate-fam",
                                  "digest": {"sha256": subject.removeprefix("sha256:")}}],
                     "predicateType": kind, "predicate": predicate}
        if not envelope:
            return json.dumps(statement)
        return json.dumps({"payloadType": "application/vnd.in-toto+json",
                           "payload": base64.b64encode(
                               json.dumps(statement).encode("utf-8")).decode("ascii"),
                           "signatures": []})

    gi_built = gate_image.predicate(gi_file, gi_address, gi_commit,
                                    "https://builder.invalid", "https://run.invalid")

    def gi_altered(change):
        altered = json.loads(json.dumps(gi_built))
        change(altered["buildDefinition"])
        return altered

    for label, text in (("an envelope", gi_attested(gi_built)),
                        ("a bare statement", gi_attested(gi_built, envelope=False))):
        found, why = gate_image.provenance(text, gi_file, gi_address, gi_digest)
        if found != {"commit": gi_commit,
                     "build_jobs": str(gate_image.BUILD_JOBS),
                     "buildkit": gate_image.BUILDKIT_IMAGE}:
            failures.append(f"image-provenance: the builder's provenance as {label} "
                            f"was read as {found} ({why})")
    for label, text in (
            ("of another image", gi_attested(gi_built, subject="sha256:" + "5" * 64)),
            ("of another predicate type",
             gi_attested(gi_built, kind="https://slsa.dev/provenance/v0.2")),
            ("of another build type", gi_attested(gi_altered(
                lambda d: d.__setitem__("buildType", "https://builder.invalid/other")))),
            ("naming the context at another digest", gi_attested(gi_altered(
                lambda d: d["resolvedDependencies"][1]["digest"].__setitem__(
                    "sha256", "4" * 64)))),
            ("naming another context", gi_attested(gi_altered(
                lambda d: d["resolvedDependencies"][1].__setitem__(
                    "name", "images/other")))),
            ("naming no commit", gi_attested(gi_altered(
                lambda d: d["resolvedDependencies"].pop(0)))),
            ("naming a BuildKit by tag", gi_attested(gi_altered(
                lambda d: d["internalParameters"].__setitem__(
                    "buildkit", "moby/buildkit:latest")))),
            ("of nothing", "")):
        found, _ = gate_image.provenance(text, gi_file, gi_address, gi_digest)
        if found is not None:
            failures.append(f"image-provenance: a provenance {label} was taken")
    for label, arguments in (
            ("an address of another family",
             (gi_file, gi_address.replace("sce-gate-fam", "sce-gate-other"), gi_commit)),
            ("a commit by a short id", (gi_file, gi_address, gi_commit[:12]))):
        try:
            gate_image.predicate(*arguments, "b", "i")
            failures.append(f"image-provenance: a predicate was written for {label}")
        except ValueError:
            pass

    # a-registry-answer-is-held-to-its-bytes. A reader asks the registry what
    # an address holds and names the image by the digest of the bytes it was
    # sent (`resolve`), so a registry that answered with a header it chose
    # could not name another image; an index is read only as the bytes of its
    # digest (`platform_manifest`). Nothing at the address, or nothing shown
    # here, is `Absent`, and a registry that does not answer after every try
    # is `Unreachable`: the two the reader ends 3 for.
    cases += 1
    gi_index = json.dumps({
        "schemaVersion": 2, "mediaType": gate_image.INDEX_TYPES[0],
        "manifests": [
            {"digest": "sha256:" + "6" * 64,
             "platform": {"os": "linux", "architecture": "amd64"}},
            {"digest": "sha256:" + "7" * 64,
             "platform": {"os": "unknown", "architecture": "unknown"},
             "annotations": {"vnd.docker.reference.type": "attestation-manifest"}}],
    }).encode("utf-8")
    gi_image = (f"{gate_image.REGISTRY}/sce-gate-fam@sha256:"
                f"{hashlib.sha256(gi_index).hexdigest()}")
    gi_asked: list[str] = []

    def gi_registry(answers):
        answers = list(answers)

        def fetch(url, _headers):
            gi_asked.append(url)
            if "/token?" in url:
                return 200, b'{"token": "t"}'
            answer = answers.pop(0) if answers else (500, b"")
            if isinstance(answer, Exception):
                raise answer
            return answer
        return fetch

    def gi_no_wait(_seconds):
        return None

    def gi_answer(ask, *arguments):
        try:
            return ask(*arguments, gi_no_wait)
        except (gate_image.Absent, gate_image.Unreachable, ValueError) as error:
            return f"{type(error).__name__}: {error}"

    gi_got = gi_answer(gate_image.resolve, gi_address, gi_registry([(200, gi_index)]))
    if gi_got != gi_image:
        failures.append(f"image-registry: the image at an address was read as "
                        f"{gi_got}, not by the digest of the bytes the registry sent")
    gi_got = gi_answer(gate_image.resolve, gi_address,
                       gi_registry([(503, b""), (200, gi_index)]))
    if gi_got != gi_image:
        failures.append(f"image-registry: a registry that answered on the second try "
                        f"was read as {gi_got}; it was not asked again")
    gi_got = gi_answer(gate_image.platform_manifest, gi_image,
                       gi_registry([(200, gi_index)]))
    if gi_got != "sha256:" + "6" * 64:
        failures.append(f"image-registry: the linux/amd64 image of an index was read "
                        f"as {gi_got}, not the one it lists")
    try:
        gate_image.platform_manifest(gi_image, gi_registry([(200, gi_index + b" ")]),
                                     gi_no_wait)
        failures.append("image-registry: an index sent as bytes of another digest "
                        "was read")
    except ValueError:
        pass
    for label, answers, raised in (
            ("a 404", [(404, b"")], gate_image.Absent),
            ("a 403", [(403, b"")], gate_image.Absent),
            ("three 503s", [(503, b"")] * gate_image.TRIES, gate_image.Unreachable),
            ("no answer", [gate_image.Unreachable("down")] * gate_image.TRIES,
             gate_image.Unreachable)):
        gi_asked.clear()
        try:
            gate_image.resolve(gi_address, gi_registry(answers), gi_no_wait)
            failures.append(f"image-registry: {label} was read as an image")
        except raised:
            pass
        except (gate_image.Absent, gate_image.Unreachable) as error:
            failures.append(f"image-registry: {label} was read as "
                            f"{type(error).__name__}, not {raised.__name__}")
        asked_manifest = [url for url in gi_asked if "/manifests/" in url]
        if raised is gate_image.Unreachable and len(asked_manifest) != gate_image.TRIES:
            failures.append(f"image-registry: {label} was asked {len(asked_manifest)} "
                            f"time(s), not {gate_image.TRIES}")

    # the-builder-builds-what-the-registry-lacks. A push to main that moves a
    # context starts the builder, and it builds the images of the pushed commit
    # whose address the registry holds nothing at (`missing`); one the
    # registry will not show is kept, since the builder asks again with its
    # credentials, and a registry that does not answer stops the run rather
    # than reading as empty. The fixture holds the reader to each answer of
    # the registry and to a line of another shape.
    cases += 1
    gi_held = f"fam images/fam/Containerfile {gi_address}"
    gi_absent = f"fam images/fam/Containerfile {gi_address[:-1]}0"
    for label, answers, want in (
            ("a held address and an absent one", [(200, gi_index), (404, b"")], [gi_absent]),
            ("an address the registry will not show", [(200, gi_index), (403, b"")],
             [gi_absent]),
            ("two held addresses", [(200, gi_index), (200, gi_index)], []),
            ("a registry that does not answer",
             [(200, gi_index)] + [(503, b"")] * gate_image.TRIES, "Unreachable")):
        try:
            got = gate_image.missing([gi_held, "", gi_absent], gi_registry(answers),
                                     gi_no_wait)
        except (gate_image.Unreachable, ValueError) as error:
            got = type(error).__name__
        if got != want:
            failures.append(f"image-missing: of {label}, the builder would build "
                            f"{got}, not {want}")
    for label, line in (
            ("a line of two fields", f"fam {gi_address}"),
            ("a family the Containerfile is not of",
             f"other images/fam/Containerfile {gi_address}"),
            ("an address of another repository",
             "fam images/fam/Containerfile "
             + gi_address.replace("sce-gate-fam", "sce-gate-x"))):
        try:
            gate_image.missing([line], gi_registry([(404, b"")]), gi_no_wait)
            failures.append(f"image-missing: {label} was read as a line of `images`")
        except ValueError:
            pass

    # a-reader-refuses-what-does-not-verify-and-cannot-run-on-what-is-absent.
    # `verified` in gate_image.py is the whole check a reader makes before
    # running anything in an image: 0 with the image by its digest when the
    # signature and the provenance are the builder's and of these inputs, 1
    # when either does not hold, 3 when nothing could be asked or the registry
    # would not show the address, and `ABSENT_STATUS` (4), on which the
    # runner builds the image itself, only when the registry answered 404. Each scenario stands in for the
    # registry and for cosign, and every cosign call is held to the image by
    # its digest (never the tag, which can move after the check) and to the
    # builder's identity on main.
    cases += 1
    with tempfile.TemporaryDirectory() as scratch:
        gi_root = Path(scratch)
        (gi_root / "images" / "fam").mkdir(parents=True)
        (gi_root / gi_file).write_text("FROM scratch\n", encoding="utf-8")
        (gi_root / "scripts").mkdir()
        gi_pin = gi_root / gate_image.COSIGN_INSTALL
        gi_pin.write_text("COSIGN_VERSION=9.9.9\n", encoding="utf-8")
        gi_cosign_program = gate_image.cosign_program(gi_root)
        gi_address = gate_image.address(gi_root, gi_file)
        gi_body = b'{"schemaVersion": 2}'
        gi_image = (f"{gate_image.REGISTRY}/sce-gate-fam@sha256:"
                    f"{hashlib.sha256(gi_body).hexdigest()}")
        gi_good = gi_attested(gate_image.predicate(gi_file, gi_address, gi_commit, "b", "i"),
                              subject=gi_image.partition("@")[2])
        gi_other = gi_attested(gate_image.predicate(
            gi_file, f"{gi_address[:-64]}{'8' * 64}", gi_commit, "b", "i"),
            subject=gi_image.partition("@")[2])
        gi_calls: list[list[str]] = []

        def gi_cosign(verify, attest):
            def run(argv):
                gi_calls.append(argv)
                return verify if argv[1] == "verify" else attest
            return run

        gi_signed = (0, "[]", "")
        gi_attests = (0, gi_good, "")
        for label, answers, run, want in (
                ("a verified image", [(200, gi_body)], gi_cosign(gi_signed, gi_attests), 0),
                ("an address the registry holds nothing at", [(404, b"")],
                 gi_cosign(gi_signed, gi_attests), gate_image.ABSENT_STATUS),
                ("an address the registry will not show", [(403, b"")],
                 gi_cosign(gi_signed, gi_attests), 3),
                ("a registry that does not answer", [(503, b"")] * gate_image.TRIES,
                 gi_cosign(gi_signed, gi_attests), 3),
                ("an image signed by another identity", [(200, gi_body)],
                 gi_cosign((1, "", "Error: no matching signatures: none of the expected "
                                   "identities matched what was in the certificate"),
                           gi_attests), 1),
                ("an image with no signature", [(200, gi_body)],
                 gi_cosign((1, "", "Error: no signatures found"), gi_attests), 1),
                ("an image whose provenance is not the builder's", [(200, gi_body)],
                 gi_cosign(gi_signed, (1, "", "Error: no matching attestations: none of "
                                             "the expected identities matched")), 1),
                ("an image whose provenance names other inputs", [(200, gi_body)],
                 gi_cosign(gi_signed, (0, gi_other, "")), 1),
                ("a transparency log that does not answer", [(200, gi_body)],
                 gi_cosign((1, "", "Error: fetching trusted root: dial tcp: i/o timeout"),
                           gi_attests), 3),
                ("no cosign", [(200, gi_body)],
                 gi_cosign((127, "", "cosign: not found"), gi_attests), 3),
                ("a tree that pins no cosign", [(200, gi_body)],
                 gi_cosign(gi_signed, gi_attests), 3)):
            gi_calls.clear()
            if label == "a tree that pins no cosign":
                gi_pin.write_text("COSIGN_VERSION=9.9.9\nCOSIGN_VERSION=9.9.8\n",
                                  encoding="utf-8")
            status, answer = gate_image.verified(gi_root, gi_file, gi_registry(answers),
                                                 run, gi_no_wait)
            if status != want:
                failures.append(f"image-verify: {label} ended {status} ({answer}), "
                                f"not {want}")
            elif want == 0 and (answer.get("image") != gi_image
                                or answer.get("commit") != gi_commit):
                failures.append(f"image-verify: {label} was answered as {answer}; a run "
                                f"takes {gi_image}, built from {gi_commit}")
            for argv in gi_calls:
                if argv[0] != gi_cosign_program or argv[-1] != gi_image \
                        or gate_image.BUILDER_IDENTITY not in argv \
                        or gate_image.BUILDER_ISSUER not in argv:
                    failures.append(f"image-verify: {label} asked cosign {argv}, not of "
                                    f"{gi_image} by the builder's identity")
    # a-builder-finishes-only-what-it-signed. The builder asks what an address
    # holds before it builds (`standing` in gate_image.py): an image whose
    # signature and provenance verify is left as it is; one it signed and did
    # not attest is attested where it is, the one standing it completes; one
    # it did not sign, or attested as built from other inputs, is refused,
    # since signing it would make what another wrote the builder's; and what
    # cannot be asked is unknown. A reader ends 0 for the first alone and 3
    # for the last alone.
    cases += 1
    with tempfile.TemporaryDirectory() as scratch:
        gi_root = Path(scratch)
        (gi_root / "scripts").mkdir()
        (gi_root / gate_image.COSIGN_INSTALL).write_text("COSIGN_VERSION=9.9.9\n",
                                                        encoding="utf-8")
        gi_held = gi_image.rpartition("@")[0]
        for label, run, want in (
                ("a verified image", gi_cosign(gi_signed, gi_attests), gate_image.VERIFIED),
                ("an image signed and not attested",
                 gi_cosign(gi_signed, (1, "", "Error: no matching attestations")),
                 gate_image.UNATTESTED),
                ("an image with no signature",
                 gi_cosign((1, "", "Error: no signatures found"), gi_attests),
                 gate_image.REFUSED),
                ("an image signed by another identity",
                 gi_cosign((1, "", "Error: none of the expected identities matched"),
                           gi_attests), gate_image.REFUSED),
                ("an image attested as built from other inputs",
                 gi_cosign(gi_signed, (0, gi_other, "")), gate_image.REFUSED),
                ("a transparency log that does not answer a signature's check",
                 gi_cosign((1, "", "Error: dial tcp: i/o timeout"), gi_attests),
                 gate_image.UNKNOWN),
                ("a transparency log that does not answer a provenance's check",
                 gi_cosign(gi_signed, (1, "", "Error: dial tcp: i/o timeout")),
                 gate_image.UNKNOWN),
                ("no cosign", gi_cosign((127, "", "cosign: not found"), gi_attests),
                 gate_image.UNKNOWN)):
            found, answer = gate_image.standing(gi_root, gi_file, gi_address, gi_image,
                                                run, gi_no_wait)
            if found != want:
                failures.append(f"image-standing: {label} stood as {found} ({answer}), "
                                f"not {want}")
            elif want == gate_image.VERIFIED and answer.get("image") != gi_image:
                failures.append(f"image-standing: {label} was answered as {answer}")
        for gi_wrong in (gi_held + ":latest", gi_image.replace("sce-gate-fam", "sce-gate-x"),
                         gi_image[:-1]):
            try:
                gate_image._standing(gi_root, gi_file, gi_address, gi_wrong)
                failures.append(f"image-standing: {gi_wrong} was checked as the image "
                                f"at {gi_address}; the builder checks its image by digest")
            except ValueError:
                pass
    if gate_image.ABSENT_STATUS in (0, 1, 2, 3):
        failures.append(f"image-standing: a reader ends {gate_image.ABSENT_STATUS} on a "
                        f"404, a status it ends with for another answer, so the runner "
                        f"would build on that answer too")
    if gate_image.READER_STATUS != {gate_image.VERIFIED: 0, gate_image.UNATTESTED: 1,
                                    gate_image.REFUSED: 1, gate_image.UNKNOWN: 3}:
        failures.append(f"image-standing: a reader ends {gate_image.READER_STATUS}; only "
                        f"a verified image runs, and only what could not be asked is 3")

    # the-builder-names-an-address-last. The builder pushes an image by its
    # digest, signs it, attests it twice and only then writes the address, so
    # an address the registry holds is a finished build, and a run that stops
    # part way leaves no address a reader refuses forever. The fixture holds
    # the reader to an address written first and to a build that pushes to it.
    cases += 1
    gi_builder_text = (repo_root / gate_image.BUILDER_WORKFLOW).read_text(encoding="utf-8")
    failures.extend(f"image-builder: {f}" for f in builder_order_failures(gi_builder_text))
    gi_fixture = "".join(
        f"    - name: {name}\n      run: {body}\n" for name, body in (
            ("Build and push the image by its digest",
             f'builder/{BUILD_RECIPE} --publish "$repository" "source/$CONTAINERFILE"'),
            ("Sign the image", "sign"), ("Attest GitHub's build provenance", "a"),
            ("Attest the provenance a reader checks", "b"),
            ("Name the image by its address", 'create --tag "$ADDRESS" "$IMAGE"')))
    if builder_order_failures(gi_fixture):
        failures.append(f"image-builder: the order the build job writes in was refused: "
                        f"{builder_order_failures(gi_fixture)}")
    for label, broken in (
            ("an address written before the signature", gi_fixture.replace(
                "    - name: Name the image by its address\n", "    - name: X\n").replace(
                "    - name: Sign the image\n",
                "    - name: Name the image by its address\n"
                "      run: x\n    - name: Sign the image\n")),
            ("a build that pushes to the address", gi_fixture.replace(
                '--publish "$repository"', '--publish "$ADDRESS"')),
            ("a tag written by the build", gi_fixture.replace(
                "run: sign", 'run: sign; create --tag "$ADDRESS" x'))):
        if not builder_order_failures(broken):
            failures.append(f"image-builder: {label} was taken")

    # the-builder-builds-on-the-push-that-needs-it. A push to main that moves
    # a build context is the event that makes its image needed by every
    # judgment after it, and the integrator's push to main starts workflows,
    # so that push starts the builder (docs/adr/0215, the second amendment of
    # 2026-12-18). No clock: GitHub delays and drops scheduled runs, and none
    # fired in the four hours the clock stood. Its push filter holds every
    # context a gate names, the reader of addresses and the recipe, and it
    # reads nothing of the landing queue's record. The fixture holds the
    # reader to a builder on a clock, one a push does not start, a filter
    # short of a context, and a builder that still reads the queue.
    cases += 1
    gi_contexts = sorted(trigger_globs.image_context(containerfile)
                         for _, containerfile in gi_images)
    gi_builder_name = gate_image.BUILDER_WORKFLOW.rsplit("/", 1)[1]
    failures.extend(f"image-trigger: {f}" for f in builder_trigger_failures(
        repo_root, gi_builder_name, gi_contexts))
    gi_on_push = ("on:\n  push:\n    branches: [main]\n    paths:\n"
                  "      - 'images/fam/**'\n      - 'tools/git-hooks/gate_image.py'\n"
                  f"      - '{BUILD_RECIPE}'\n  workflow_dispatch:\n\n"
                  "permissions: {}\n\njobs:\n  plan:\n    permissions:\n"
                  "      contents: read\n")
    with tempfile.TemporaryDirectory() as scratch:
        gi_root = Path(scratch)
        (gi_root / ".github" / "workflows").mkdir(parents=True)
        gi_wf = gi_root / ".github" / "workflows" / gi_builder_name
        for label, text, refused in (
                ("a builder a push that moves a context starts", gi_on_push, False),
                ("a builder on a clock", gi_on_push.replace(
                    "  workflow_dispatch:\n",
                    "  schedule:\n    - cron: '7 * * * *'\n  workflow_dispatch:\n"), True),
                ("a builder a push does not start", gi_on_push.replace(
                    "  push:\n    branches: [main]\n", "  pull_request:\n"), True),
                ("a filter short of a context", gi_on_push.replace(
                    "      - 'images/fam/**'\n", ""), True),
                ("a builder that reads the queue's record", gi_on_push.replace(
                    "      contents: read\n", "      contents: read\n      actions: read\n"),
                 True)):
            gi_wf.write_text(text, encoding="utf-8")
            got = builder_trigger_failures(gi_root, gi_builder_name, ["images/fam/**"])
            if bool(got) != refused:
                failures.append(f"image-trigger: {label} was "
                                f"{'taken' if refused else f'refused: {got}'}")

    # a-gate-image-fetches-its-packages-through-failures-and-a-cache. An
    # image that runs apt retries a fetch the archive fails with no delay
    # between the tries (LP#2003851), runs apt-get only through the watch
    # `sce_apt`, mounts the package caches on every instruction that runs it,
    # so a build tried again goes on with what it fetched, and fetches through
    # the cache of the archives the build may be given (the secret
    # `apt-cache`); the mounts and the cache write nothing into a layer, so
    # the image's bytes are the same with them and without them. Each image's
    # copy of `APT_CACHE_HELPER` is one file, and the recipe every build
    # takes (`BUILD_RECIPE`) hands the cache bx names as that secret. The fixture holds the
    # reader to each part a Containerfile could lose.
    cases += 1
    gi_helpers = {}
    for containerfile in image_files:
        path = repo_root / containerfile
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8")
        failures.extend(f"image-apt: {containerfile}: {f}" for f in apt_fetch_failures(text))
        gi_code = "\n".join(containerfile_instructions(text))
        if re.search(r"\bapt-get\b", gi_code) or APT_WATCH.search(gi_code):
            helper = path.parent / APT_CACHE_HELPER
            gi_helpers[containerfile] = (helper.read_bytes() if helper.is_file() else None)
    if not gi_helpers or None in gi_helpers.values() or len(set(gi_helpers.values())) > 1:
        failures.append(f"image-apt: the copies of {APT_CACHE_HELPER} beside the "
                        f"Containerfiles that run apt are not one file: "
                        f"{sorted(c for c, h in gi_helpers.items() if h is None)} have none, "
                        f"and {len(set(gi_helpers.values()) - {None})} differ")
    gi_recipe = script_code(repo_root / BUILD_RECIPE)
    gi_builds = [line for line in gi_recipe.replace("\\\n", " ").splitlines()
                 if re.search(r"\bdocker\s+(?:buildx\s+)?build\b", line)]
    if not gi_builds or APT_CACHE_SECRET not in gi_recipe \
            or not all('"${apt_cache[@]}"' in line for line in gi_builds):
        failures.append(f"image-apt: {BUILD_RECIPE} builds an image without handing it "
                        f"the cache bx names ({APT_CACHE_SECRET})")
    if re.search(r"--build-arg\s+\S*(?:APT_CACHE|proxy)", gi_recipe, re.IGNORECASE):
        failures.append(f"image-apt: {BUILD_RECIPE} hands a cache or a proxy as a build "
                        f"argument, which the image's history keeps")
    gi_mounts = " \\\n    ".join(APT_RUN_MOUNTS)
    gi_listed = "--mount=type=bind,source=mirrors-x.list,target=/run/sce-apt/mirrors-x.list"
    gi_apt = (f"FROM ubuntu@sha256:{'0' * 64}\n"
              f"ARG BUILD_JOBS=\n"
              f"RUN {gi_mounts} \\\n    {gi_listed} \\\n    {APT_CACHE_SOURCE} \\\n"
              f"    && rm -f {APT_DOCKER_CLEAN} \\\n"
              f"    && printf '%s\\n' '{APT_RETRIES}' '{APT_NO_DELAY}' \\\n"
              f"        >/etc/apt/apt.conf.d/80-retries \\\n"
              f"    && {APT_CACHE_CALL} \\\n"
              f"    && sce_apt update\n"
              f"# RUN apt-get is a comment\n"
              f"RUN {gi_mounts} \\\n    {APT_CACHE_SOURCE} \\\n"
              f"    && {APT_CACHE_CALL} \\\n    && sce_apt install -y git\n")
    if apt_fetch_failures(gi_apt):
        failures.append(f"image-apt: a Containerfile that fetches through retries, "
                        f"caches, a cache and the watch was refused: "
                        f"{apt_fetch_failures(gi_apt)}")
    for label, broken in (
            ("an install with no mounts", gi_apt.replace(
                f"RUN {gi_mounts} \\\n    {APT_CACHE_SOURCE} \\\n"
                f"    && {APT_CACHE_CALL} \\\n    && sce_apt install",
                f"RUN {APT_CACHE_SOURCE} && {APT_CACHE_CALL} && sce_apt install")),
            ("one cache mounted", gi_apt.replace(APT_RUN_MOUNTS[1], "")),
            ("another file bound", gi_apt.replace(gi_listed, gi_listed.replace(
                "mirrors-x.list,", "other.txt,").replace("/mirrors-x.list", "/other.txt"))),
            ("the logs left in the layer", gi_apt.replace(APT_RUN_MOUNTS[2], "")),
            ("no secret mounted", gi_apt.replace(APT_RUN_MOUNTS[5], "")),
            ("apt before the cache is read", gi_apt.replace(
                f"    && {APT_CACHE_CALL} \\\n    && sce_apt install -y git",
                f"    && sce_apt install -y git && {APT_CACHE_CALL}")),
            ("an install outside the watch", gi_apt.replace("sce_apt install -y git",
                                                            "apt-get install -y git")),
            ("an update outside the watch", gi_apt.replace(
                "sce_apt update", "sce_apt update && apt-get update")),
            ("the lists emptied", gi_apt.replace("sce_apt install -y git",
                                                 "sce_apt install -y git "
                                                 "&& rm -rf /var/lib/apt/lists/*")),
            ("no retries", gi_apt.replace(APT_RETRIES, "")),
            ("a delay between retries", gi_apt.replace(
                APT_NO_DELAY, 'Acquire::Retries::Delay "true";')),
            ("docker-clean kept", gi_apt.replace(f"rm -f {APT_DOCKER_CLEAN}", "true")),
            ("a proxy as a build argument",
             gi_apt.replace("ARG BUILD_JOBS=", "ARG http_proxy")),
            ("a cache as a build argument",
             gi_apt.replace("ARG BUILD_JOBS=", "ARG BX_APT_CACHE"))):
        if not apt_fetch_failures(broken):
            failures.append(f"image-apt: a Containerfile with {label} was taken")

    # the-watch-ends-a-fetch-that-stops-and-never-an-install. `sce_apt`
    # (`APT_CACHE_HELPER`) runs every fetch apt-get makes under `timeout`,
    # bounded as what it fetches is, and runs it again when it fails or is
    # ended, and installs what was fetched with no fetch and no watch, so a
    # fetch that stops (LP#2003851) costs a try, and dpkg is never ended half
    # way. Run here over the helper as an image holds it, with an apt-get that
    # answers as each scenario says and says what ran it and with what bound.
    # No answer races a clock: the watch keeps the bounds the helper declares,
    # which an answer given at once never comes near, and a fetch the watch
    # ended answers what `timeout` gives for one (124); ending a run past its
    # bound is timeout(1)'s, not the helper's. Measured 2026-12-19: with a
    # bound of 2 s, short enough to end a stub that stops, a stub held 2.5 s,
    # as a stalled runner holds a process, failed all four fetch scenarios.
    cases += 1
    gi_helper_path = next((repo_root / c).parent / APT_CACHE_HELPER
                          for c in sorted(gi_helpers))
    gi_helper_text = gi_helper_path.read_text(encoding="utf-8")
    gi_bound = {}
    for gi_name in ("SCE_APT_UPDATE_SECONDS", "SCE_APT_DOWNLOAD_SECONDS"):
        gi_declared = re.search(rf'^{gi_name}="\$\{{{gi_name}:-([0-9]+)\}}"$',
                                gi_helper_text, re.M)
        if gi_declared is None:
            failures.append(f"image-watch: {APT_CACHE_HELPER} declares no default "
                            f"{gi_name}, the bound the watch gives a fetch")
        gi_bound[gi_name] = (f"--kill-after=60 {gi_declared.group(1)}"
                             if gi_declared else "no bound declared")
    with tempfile.TemporaryDirectory() as scratch:
        gi_scratch = Path(scratch)
        gi_stub = gi_scratch / "apt-get"
        gi_stub.write_text(
            "#!/bin/bash\n"
            "comm=\"$(cat \"/proc/$PPID/comm\" 2>/dev/null || echo unknown)\"\n"
            "bound=''\n"
            "if [[ \"$comm\" == timeout ]]; then\n"
            "    bound=\"$(tr '\\0' ' ' <\"/proc/$PPID/cmdline\" | cut -d ' ' -f 2-3)\"\n"
            "fi\n"
            "printf '%s|%s|%s\\n' \"$comm\" \"$bound\" \"$*\" >>\"$STUB_LOG\"\n"
            "n=$(( $(cat \"$STUB_COUNT\" 2>/dev/null || echo 0) + 1 ))\n"
            "echo \"$n\" >\"$STUB_COUNT\"\n"
            "case \"$STUB_MODE\" in\n"
            "    fail-twice) (( n > 2 )) || exit 100 ;;\n"
            "    ended-once) (( n > 1 )) || exit 124 ;;\n"
            "    fail) exit 100 ;;\n"
            "esac\n"
            "exit 0\n", encoding="utf-8")
        gi_stub.chmod(0o755)

        def gi_watch(mode, command):
            log, count = gi_scratch / "log", gi_scratch / "count"
            for stale in (log, count):
                stale.unlink(missing_ok=True)
            env = {key: value for key, value in os.environ.items()
                   if not key.startswith("SCE_APT_")}
            env.update(PATH=f"{gi_scratch}:{os.environ.get('PATH', '')}",
                       STUB_LOG=str(log), STUB_COUNT=str(count), STUB_MODE=mode,
                       SCE_APT_TRIES="3", SCE_APT_BACKOFF_SECONDS="0")
            try:
                status = subprocess.run(
                    ["bash", "-c", f'set -euo pipefail; source "$1"; {command}', "bash",
                     str(gi_helper_path)], env=env, capture_output=True, text=True,
                    timeout=120, check=False).returncode
            except subprocess.TimeoutExpired:
                status = "still running after 120 s"
            calls = ([line.split("|", 2) for line in log.read_text().splitlines()]
                     if log.exists() else [])
            return status, calls

        gi_get = "--download-only"
        gi_put = "--no-download"
        gi_update_bound = gi_bound["SCE_APT_UPDATE_SECONDS"]
        gi_download_bound = gi_bound["SCE_APT_DOWNLOAD_SECONDS"]
        for label, mode, command, status, calls in (
                ("an update that fails twice", "fail-twice", "sce_apt -o A=b update", 0,
                 [["timeout", gi_update_bound, "-o A=b update"]] * 3),
                ("an install", "ok", "sce_apt -o A=b install -y git", 0,
                 [["timeout", gi_download_bound, f"-o A=b install -y git {gi_get}"],
                  ["bash", "", f"-o A=b install -y git {gi_put}"]]),
                ("an install whose fetch the watch ends once", "ended-once",
                 "sce_apt install -y git", 0,
                 [["timeout", gi_download_bound, f"install -y git {gi_get}"]] * 2
                 + [["bash", "", f"install -y git {gi_put}"]]),
                ("an install whose fetch always fails", "fail", "sce_apt install -y git",
                 100, [["timeout", gi_download_bound, f"install -y git {gi_get}"]] * 3),
                ("a command the watch does not know", "ok", "sce_apt upgrade", 2, [])):
            got_status, got_calls = gi_watch(mode, command)
            if (got_status, got_calls) != (status, calls):
                failures.append(f"image-watch: {label} ({command}) ended {got_status} "
                                f"having run {got_calls}, not {status} having run {calls}")

    # the-cache-reads-the-sources-and-the-mirror-lists-as-written. Given the
    # secret, `sce_apt_through_cache` (`APT_CACHE_HELPER`) hands apt a copy of
    # the package sources and of the lists of mirrors they name, each with
    # https:// turned into http:// so the cache can hold what it fetches, the
    # copied sources naming the copied lists, readable by the user apt fetches
    # as; the image's own are left as they are. Without the secret, or with
    # one that is no address, apt reads them as written. Run here over the
    # helper as an image holds it, over directories of its own.
    cases += 1
    with tempfile.TemporaryDirectory() as scratch:
        gi_root = Path(scratch)
        gi_etc = gi_root / "etc"
        (gi_etc / "sources.list.d").mkdir(parents=True)
        (gi_etc / "mirrors").mkdir()
        gi_sources = ("Types: deb\n"
                      f"URIs: mirror+file:{gi_etc}/mirrors/mirrors-x.list\n"
                      "Suites: noble\n\n"
                      "Types: deb\nURIs: https://example.org/plain\nSuites: noble\n")
        gi_list = ("# a comment\n"
                   "http://mirror.example.org/ubuntu/\tpriority:1 type:deb\n"
                   "https://snapshot.example.org/ubuntu/20261126T000000Z/"
                   "\tpriority:2 type:index type:deb\n")
        (gi_etc / "sources.list.d" / "archive.sources").write_text(gi_sources, encoding="utf-8")
        (gi_etc / "mirrors" / "mirrors-x.list").write_text(gi_list, encoding="utf-8")

        def gi_through(secret):
            run = gi_root / "run"
            shutil.rmtree(run, ignore_errors=True)
            run.mkdir(mode=0o700)
            if secret is not None:
                (run / "cache").write_text(secret, encoding="utf-8")
            env = {key: value for key, value in os.environ.items() if key != "APT_CONFIG"}
            env.update(SCE_APT_RUN=str(run), SCE_APT_ETC=str(gi_etc),
                       SCE_APT_LOG=str(gi_root / "log"))
            done = subprocess.run(
                ["bash", "-c", 'set -euo pipefail; source "$1"; sce_apt_through_cache; '
                 'printf %s "${APT_CONFIG:-}"', "bash", str(gi_helper_path)],
                env=env, capture_output=True, text=True, timeout=60, check=False)
            copies = {str(p.relative_to(run)): p.read_text(encoding="utf-8")
                      for p in sorted(run.rglob("*")) if p.is_file() and p.name != "cache"}
            return done, run, copies

        done, run, copies = gi_through("http://127.0.0.1:3142/\n")
        gi_want = {
            "sources.list": "",
            "sources.list.d/archive.sources": gi_sources.replace("https://", "http://").replace(
                f"mirror+file:{gi_etc}/mirrors/", f"mirror+file:{run}/mirrors/"),
            "mirrors/mirrors-x.list": gi_list.replace("https://", "http://"),
        }
        gi_conf = (f'Dir::Etc::SourceList "{run}/sources.list";\n'
                   f'Dir::Etc::SourceParts "{run}/sources.list.d";\n'
                   f'Acquire::http::Proxy-Auto-Detect "{run}/detect";\n')
        gi_got = {key: copies.get(key) for key in gi_want}
        if done.returncode != 0 or done.stdout != f"{run}/apt.conf":
            failures.append(f"image-through-cache: with the secret it ended {done.returncode} "
                            f"naming {done.stdout!r}, not 0 naming {run}/apt.conf: "
                            f"{done.stderr[-300:]!r}")
        if gi_got != gi_want or copies.get("apt.conf") != gi_conf:
            failures.append(f"image-through-cache: with the secret apt was handed "
                            f"{gi_got!r} and {copies.get('apt.conf')!r}, not {gi_want!r} "
                            f"and {gi_conf!r}")
        if any((path.stat().st_mode & 0o055) != 0o055 for path in (run, run / "mirrors")):
            failures.append("image-through-cache: the copied lists of mirrors are not "
                            "readable by the user apt fetches as")
        if ((gi_etc / "sources.list.d" / "archive.sources").read_text(encoding="utf-8")
                != gi_sources
                or (gi_etc / "mirrors" / "mirrors-x.list").read_text(encoding="utf-8") != gi_list):
            failures.append("image-through-cache: the sources or the lists the image keeps "
                            "were changed")
        for label, secret in (("no secret", None), ("a secret that is no address", "x\n")):
            done, run, copies = gi_through(secret)
            if done.returncode != 0 or done.stdout or copies or not (gi_root / "log").is_dir():
                failures.append(f"image-through-cache: with {label} it ended "
                                f"{done.returncode} naming {done.stdout!r} and wrote "
                                f"{sorted(copies)}, not 0, nothing and the log directory")

    # a-gate-image-keeps-no-state-of-its-build. What a program a build runs
    # keeps for its next run (Go's telemetry under the home, Node's compile
    # cache and Swift's TemporaryDirectory.* under /tmp) and what the packages'
    # scripts write of the machine as they install (a machine id, ldconfig's
    # and fontconfig's caches) made two builds of one context two images
    # (issues 2, 3 and 4, opened by the weekly rebuild; docs/adr/0215, the
    # third amendment of 2026-12-18). Every instruction of the stages an image
    # is made of runs with a tmpfs over /tmp and over root's home, and every
    # instruction that installs runs `APT_SETTLE` after its last install. The
    # fixtures hold the reader to each, and `APT_SETTLE` is run here over the
    # helper as an image holds it, over a root of its own.
    cases += 1
    for containerfile in image_files:
        path = repo_root / containerfile
        if path.is_file():
            failures.extend(f"image-state: {f}" for f in image_tool_state_failures(
                containerfile, path.read_text(encoding="utf-8")))
    gi_state_mounts = " ".join(IMAGE_TOOL_STATE_MOUNTS)
    gi_state = (f"FROM ubuntu:24.04@sha256:{'0' * 64} AS base\n"
                f"RUN --network=none {gi_state_mounts} true\n"
                f"RUN {gi_state_mounts} \\\n    {APT_CACHE_SOURCE} \\\n"
                f"    && sce_apt update && sce_apt install -y git \\\n"
                f"    && {APT_SETTLE}\n"
                f"FROM base AS built\n"
                f"RUN --network=none make -C /tmp/tree install\n"
                f"FROM base\n"
                f"COPY --from=built /opt/x /opt/x\n"
                f"RUN --network=none {gi_state_mounts} /opt/x/bin/x --version\n")
    for label, text, refused in (
            ("an image whose stages keep no state, one apart building in /tmp",
             gi_state, False),
            ("a last stage with no tmpfs over /tmp", gi_state.replace(
                f"--network=none {gi_state_mounts} /opt/x",
                f"--network=none {IMAGE_TOOL_STATE_MOUNTS[1]} /opt/x"), True),
            ("a last stage with no tmpfs over the home", gi_state.replace(
                f"--network=none {gi_state_mounts} /opt/x",
                f"--network=none {IMAGE_TOOL_STATE_MOUNTS[0]} /opt/x"), True),
            ("a stage the image is built on with no tmpfs", gi_state.replace(
                f"RUN --network=none {gi_state_mounts} true", "RUN --network=none true"), True),
            ("an install that leaves the machine's state", gi_state.replace(
                f" \\\n    && {APT_SETTLE}", ""), True),
            ("a settling before the install", gi_state.replace(
                "&& sce_apt install -y git \\\n", f"&& {APT_SETTLE} \\\n").replace(
                f"    && {APT_SETTLE}\n", "    && sce_apt install -y git\n"), True)):
        got = image_tool_state_failures("x/Containerfile", text)
        if bool(got) != refused:
            failures.append(f"image-state: the fixture {label} was "
                            f"{'taken' if not got else f'refused: {got}'}")
    if [len(body) for body in image_held_stages(gi_state)] != [2, 2]:
        failures.append(f"image-state: the fixture's image was read as made of the stages "
                        f"{image_held_stages(gi_state)}, not its last and base")
    gi_machine_id = re.search(r'^SCE_APT_MACHINE_ID="([0-9a-f]{32})"$',
                              gi_helper_path.read_text(encoding="utf-8"), re.M)
    if gi_machine_id is None:
        failures.append(f"image-state: {APT_CACHE_HELPER} gives no machine id of 32 hex "
                        f"digits (SCE_APT_MACHINE_ID) to the packages that write one")
    else:
        with tempfile.TemporaryDirectory() as scratch:
            gi_root = Path(scratch)
            gi_written = {"etc/machine-id": "e38bd2cb98290000000000000000000\n",
                          "var/lib/dbus/machine-id": "e38bd2cb98290000000000000000000\n",
                          "var/cache/ldconfig/aux-cache": "inodes\n",
                          "var/cache/fontconfig/d589-le64.cache-9": "times\n"}
            for gi_name, gi_content in gi_written.items():
                (gi_root / gi_name).parent.mkdir(parents=True, exist_ok=True)
                (gi_root / gi_name).write_text(gi_content, encoding="utf-8")
            (gi_root / "unwritten" / "etc").mkdir(parents=True)
            for gi_settled in (gi_root, gi_root / "unwritten"):
                done = subprocess.run(
                    ["bash", "-c", f'set -euo pipefail; source "$1"; {APT_SETTLE}', "bash",
                     str(gi_helper_path)], env={**os.environ, "SCE_APT_ROOT": str(gi_settled)},
                    capture_output=True, text=True, timeout=60, check=False)
                if done.returncode != 0:
                    failures.append(f"image-state: {APT_SETTLE} over {gi_settled} ended "
                                    f"{done.returncode}: {done.stderr[-300:]!r}")
            gi_left = sorted(str(p.relative_to(gi_root)) for p in gi_root.rglob("*")
                             if p.is_file())
            gi_ids = {name: (gi_root / name).read_text(encoding="utf-8")
                      for name in ("etc/machine-id", "var/lib/dbus/machine-id")
                      if (gi_root / name).is_file()}
            if gi_left != ["etc/machine-id", "var/lib/dbus/machine-id"] \
                    or set(gi_ids.values()) != {gi_machine_id.group(1) + "\n"} \
                    or not (gi_root / "var" / "cache" / "fontconfig").is_dir():
                failures.append(f"image-state: {APT_SETTLE} left {gi_left} with the ids "
                                f"{gi_ids}, not the two machine ids given "
                                f"{gi_machine_id.group(1)}, the caches removed and "
                                f"fontconfig's directory kept, and wrote no id where an "
                                f"install wrote none")

    # a-gate-image-fetches-only-what-it-names-by-digest. Every input of an
    # image beside its packages is named by the SHA-256 of its bytes and
    # fetched by that digest, through `FETCH_HELPER` and in instructions that
    # do nothing else; every other instruction but apt's runs with no network,
    # and none runs a program that fetches on its own, so what an image is
    # built from is what its context names (docs/adr/0215, D6). Each image's
    # copy of `FETCH_HELPER` is one file, the wheels it fetches are the ones
    # its requirements hold by digest, and `scripts/gate`, when it builds,
    # hands the cache of fetched artifacts bx names as a secret. The fixture
    # holds the reader to each part an image could lose.
    cases += 1
    gi_fetchers = {}
    for containerfile in image_files:
        path = repo_root / containerfile
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8")
        gi_context = {entry.name: entry.read_text(encoding="utf-8", errors="replace")
                      for entry in path.parent.iterdir() if entry.is_file()}
        failures.extend(f"image-fetch: {containerfile}: {f}"
                        for f in image_fetch_failures(text, gi_context))
        if re.search(r"\bsce_fetch(?:_list)?\b", "\n".join(containerfile_instructions(text))):
            helper = path.parent / FETCH_HELPER
            gi_fetchers[containerfile] = (helper.read_bytes() if helper.is_file() else None)
        if "python-requirements.txt" in gi_context or "python-wheels.txt" in gi_context:
            failures.extend(f"image-fetch: {containerfile}: {f}" for f in image_wheel_failures(
                gi_context.get("python-requirements.txt", ""),
                gi_context.get("python-wheels.txt", "")))
    if not gi_fetchers or None in gi_fetchers.values() or len(set(gi_fetchers.values())) > 1:
        failures.append(f"image-fetch: the copies of {FETCH_HELPER} beside the "
                        f"Containerfiles that fetch are not one file: "
                        f"{sorted(c for c, h in gi_fetchers.items() if h is None)} have none, "
                        f"and {len(set(gi_fetchers.values()) - {None})} differ")
    if not gi_builds or ARTIFACT_CACHE_SECRET not in gi_recipe \
            or not all('"${artifact_cache[@]}"' in line for line in gi_builds):
        failures.append(f"image-fetch: {BUILD_RECIPE} builds an image without handing it "
                        f"the cache of fetched artifacts bx names ({ARTIFACT_CACHE_SECRET})")
    gi_digest = "b" * 64
    gi_fetch_mounts = " \\\n    ".join(FETCH_RUN_MOUNTS)
    gi_fetch = (f"ARG X_SHA256={gi_digest}\n"
                f"FROM ubuntu@sha256:{'0' * 64} AS base\n"
                f"FROM base AS fetched\n"
                f"ARG X_SHA256\n"
                f"RUN {gi_fetch_mounts} \\\n"
                f"    --mount=type=bind,source=list.txt,target=/run/sce-fetch/list.txt \\\n"
                f"    {FETCH_SOURCE} \\\n"
                f'    && sce_fetch "${{X_SHA256}}" "https://example.org/x.tar.gz" /fetched/x.tar.gz \\\n'
                f"    && sce_fetch {gi_digest} https://example.org/y /fetched/y \\\n"
                f"    && sce_fetch_list /run/sce-fetch/list.txt /fetched/wheels\n"
                f"FROM base\n"
                f"# RUN curl https://example.org is a comment\n"
                f"RUN --network=none --mount=type=bind,from=fetched,source=/fetched,target=/fetched \\\n"
                f"    tar --no-same-owner -xzf /fetched/x.tar.gz -C /opt \\\n"
                f"    && python3 -m pip install --no-index --find-links /fetched/wheels -r r.txt\n")
    gi_list = {"list.txt": f"# a comment\n{gi_digest} https://example.org/a-1.0-py3-none-any.whl\n"}
    if image_fetch_failures(gi_fetch, gi_list):
        failures.append(f"image-fetch: a Containerfile that fetches only by digest was "
                        f"refused: {image_fetch_failures(gi_fetch, gi_list)}")
    for label, broken, listed in (
            ("a download by curl", gi_fetch.replace(
                "tar --no-same-owner -xzf /fetched/x.tar.gz -C /opt",
                "curl -fsSL -o /tmp/x https://example.org/x && tar -xzf /tmp/x -C /opt"), gi_list),
            ("an unpack that keeps the archive's owners", gi_fetch.replace(
                "tar --no-same-owner -xzf", "tar -xzf"), gi_list),
            ("a clone", gi_fetch.replace(
                "tar --no-same-owner -xzf /fetched/x.tar.gz -C /opt", "git clone /fetched/x /opt/x"), gi_list),
            ("a pip install from an index", gi_fetch.replace("--no-index ", ""), gi_list),
            ("an install with the network", gi_fetch.replace("--network=none ", ""), gi_list),
            ("a URL outside a fetch", gi_fetch.replace(
                "tar --no-same-owner -xzf /fetched/x.tar.gz -C /opt", "echo https://example.org/x"), gi_list),
            ("a fetch by a short digest", gi_fetch.replace(
                f"sce_fetch {gi_digest} https://", "sce_fetch abc123 https://"), gi_list),
            ("a fetch by an ARG of no digest", gi_fetch.replace(
                f"ARG X_SHA256={gi_digest}", "ARG X_SHA256=latest"), gi_list),
            ("a fetch by an ARG no file declares", gi_fetch.replace(
                "${X_SHA256}", "${Y_SHA256}"), gi_list),
            ("a fetch over http", gi_fetch.replace(
                "https://example.org/y", "http://example.org/y"), gi_list),
            ("a fetch that does more", gi_fetch.replace(
                "/fetched/y \\", "/fetched/y && tar -xzf /fetched/y -C /opt \\"), gi_list),
            ("a fetch without the cache's secret", gi_fetch.replace(
                FETCH_RUN_MOUNTS[2] + " ", ""), gi_list),
            ("a fetch without its helper", gi_fetch.replace(f"    {FETCH_SOURCE} \\\n    && ", "    "),
             gi_list),
            ("a fetch with another mount", gi_fetch.replace(
                FETCH_RUN_MOUNTS[0], FETCH_RUN_MOUNTS[0] + " --mount=type=cache,target=/root/.cache"),
             gi_list),
            ("a fetch with the network set", gi_fetch.replace(
                FETCH_RUN_MOUNTS[0], FETCH_RUN_MOUNTS[0] + " --network=host"), gi_list),
            ("a list not in the context", gi_fetch, {}),
            ("a list with a line of no digest",
             gi_fetch, {"list.txt": "https://example.org/a-1.0-py3-none-any.whl\n"}),
            ("an empty list", gi_fetch, {"list.txt": "# nothing\n"})):
        if not image_fetch_failures(broken, listed):
            failures.append(f"image-fetch: a Containerfile with {label} was taken")
    gi_requirements = f"a==1.0 \\\n    --hash=sha256:{gi_digest}\n"
    gi_wheels = f"{gi_digest} https://example.org/a-1.0-py3-none-any.whl\n"
    if image_wheel_failures(gi_requirements, gi_wheels):
        failures.append(f"image-fetch: wheels that match their requirements were refused: "
                        f"{image_wheel_failures(gi_requirements, gi_wheels)}")
    for label, requirements, wheels in (
            ("a required wheel not fetched", gi_requirements, ""),
            ("a fetched wheel not required", gi_requirements,
             gi_wheels + f"{'c' * 64} https://example.org/b-1.0-py3-none-any.whl\n"),
            ("a wheel of another release", gi_requirements,
             gi_wheels.replace("a-1.0-", "a-2.0-")),
            ("requirements the reader cannot read", "a==1.0\n", gi_wheels)):
        if not image_wheel_failures(requirements, wheels):
            failures.append(f"image-fetch: an environment with {label} was taken")

    # the-fetch-asks-the-cache-first-and-keeps-only-the-named-bytes.
    # `sce_fetch` (`FETCH_HELPER`) asks the cache it was given for the digest,
    # with the origin's URL percent-encoded, then the origin, and keeps only the
    # bytes of the digest named, so the cache can spare a fetch and cannot
    # change an input. Run here over the helper as an image holds it, with a
    # curl that answers as each scenario says and records what it was asked.
    cases += 1
    gi_fetch_helper = (next((repo_root / c).parent / FETCH_HELPER for c in sorted(gi_fetchers))
                       if gi_fetchers else repo_root / "tools/ci-images/host" / FETCH_HELPER)
    with tempfile.TemporaryDirectory() as scratch:
        gi_scratch = Path(scratch)
        gi_curl = gi_scratch / "bin" / "curl"
        gi_curl.parent.mkdir()
        gi_curl.write_text(
            "#!/bin/bash\n"
            "out='' url=''\n"
            "while (( $# )); do\n"
            "    case \"$1\" in\n"
            "        --output) out=\"$2\"; shift 2 ;;\n"
            "        --retry | --connect-timeout | --speed-limit | --speed-time) shift 2 ;;\n"
            "        -*) shift ;;\n"
            "        *) url=\"$1\"; shift ;;\n"
            "    esac\n"
            "done\n"
            "printf '%s\\n' \"$url\" >>\"$STUB_LOG\"\n"
            "case \"$url\" in http://cache.test*) how=\"$STUB_CACHE\" ;; *) how=\"$STUB_ORIGIN\" ;; esac\n"
            "case \"$how\" in\n"
            "    good) printf 'payload\\n' >\"$out\" ;;\n"
            "    other) printf 'other\\n' >\"$out\" ;;\n"
            "    *) exit 7 ;;\n"
            "esac\n", encoding="utf-8")
        gi_curl.chmod(0o755)
        gi_sha = hashlib.sha256(b"payload\n").hexdigest()
        gi_origin = "https://example.org/dl/x%2By.tar.gz?v=1&w=a+b"
        gi_asked = (f"http://cache.test:3142/sha256/{gi_sha}?url="
                    + urllib.parse.quote(gi_origin, safe=""))

        def gi_fetch_run(cache, origin, secret, command):
            log = gi_scratch / "log"
            log.unlink(missing_ok=True)
            secret_file = gi_scratch / "secret"
            secret_file.unlink(missing_ok=True)
            if secret is not None:
                secret_file.write_text(secret, encoding="utf-8")
            shutil.rmtree(gi_scratch / "out", ignore_errors=True)
            env = {**os.environ, "PATH": f"{gi_curl.parent}:{os.environ.get('PATH', '')}",
                   "STUB_LOG": str(log), "STUB_CACHE": cache, "STUB_ORIGIN": origin,
                   "SCE_FETCH_SECRET": str(secret_file)}
            done = subprocess.run(
                ["bash", "-c", f'set -euo pipefail; source "$1"; cd "$2"; {command}', "bash",
                 str(gi_fetch_helper), str(gi_scratch)], env=env, capture_output=True,
                text=True, timeout=120, check=False)
            asked = log.read_text(encoding="utf-8").splitlines() if log.exists() else []
            kept = sorted(str(p.relative_to(gi_scratch)) for p in (gi_scratch / "out").rglob("*")
                          if p.is_file())
            held = [(gi_scratch / k).read_bytes() for k in kept]
            return done.returncode, asked, kept, held

        gi_one = f"sce_fetch {gi_sha} '{gi_origin}' out/x"
        gi_cache = "http://cache.test:3142/\n"
        gi_good = [b"payload\n"]
        for label, cache, origin, secret, command, want in (
                ("a cache that holds it", "good", "down", gi_cache, gi_one,
                 (0, [gi_asked], ["out/x"], gi_good)),
                ("a cache that is down", "down", "good", gi_cache, gi_one,
                 (0, [gi_asked, gi_origin], ["out/x"], gi_good)),
                ("a cache that gives other bytes", "other", "good", gi_cache, gi_one,
                 (0, [gi_asked, gi_origin], ["out/x"], gi_good)),
                ("no cache", "good", "good", None, gi_one, (0, [gi_origin], ["out/x"], gi_good)),
                ("a secret that is no address", "good", "good", "not an address\n", gi_one,
                 (0, [gi_origin], ["out/x"], gi_good)),
                ("an origin that gives other bytes", "down", "other", gi_cache, gi_one,
                 (1, [gi_asked, gi_origin], [], [])),
                ("a digest of 12 digits", "good", "good", None,
                 f"sce_fetch {gi_sha[:12]} '{gi_origin}' out/x", (2, [], [], [])),
                ("an origin over http", "good", "good", None,
                 f"sce_fetch {gi_sha} http://example.org/x out/x", (2, [], [], [])),
                ("a list", "good", "good", None,
                 f"printf '# a comment\\n{gi_sha} https://example.org/a.whl\\n"
                 f"{gi_sha} https://example.org/b.whl\\n' >list && sce_fetch_list list out",
                 (0, ["https://example.org/a.whl", "https://example.org/b.whl"],
                  ["out/a.whl", "out/b.whl"], gi_good * 2)),
                ("a list with a line of three words", "good", "good", None,
                 f"printf '{gi_sha} https://example.org/a.whl x\\n' >list && sce_fetch_list list out",
                 (2, [], [], []))):
            got = gi_fetch_run(cache, origin, secret, command)
            if got != want:
                failures.append(f"image-fetch-run: {label}: got {got!r}, not {want!r}")

    # the-runner-builds-only-by-the-recipe-and-pushes-nothing. Every build of
    # a gate image is the recipe's (`BUILD_RECIPE`): the builder publishes
    # with it, the weekly rebuild compares with it, and the runner loads with it
    # where it judges, on a 404 alone and on the BuildKit its machine gives;
    # no other text builds or pushes an image, and the lanes' image action
    # builds none. The fixture holds the reader to each way a text could
    # leave the recipe.
    cases += 1
    if not BUILDS_AN_IMAGE.search("docker build --tag t .") \
            or not BUILDS_AN_IMAGE.search("docker buildx build --push .") \
            or not BUILDS_AN_IMAGE.search("docker push t") \
            or BUILDS_AN_IMAGE.search('docker pull --quiet "$image"') \
            or BUILDS_AN_IMAGE.search("docker buildx create --name b"):
        failures.append("image-build: the reader of a build or a push does not tell "
                        "`docker build` and `docker push` from `docker pull` and "
                        "`docker buildx create`")
    gi_texts = {}
    for gi_path in [*IMAGE_BUILD_CALLERS, *IMAGE_BUILD_READERS, BUILD_RECIPE]:
        if (repo_root / gi_path).is_file():
            gi_texts[gi_path] = script_code(repo_root / gi_path)
    failures.extend(f"image-build: {f}" for f in image_build_failures(gi_texts))
    if len(gi_texts) == len(IMAGE_BUILD_CALLERS) + len(IMAGE_BUILD_READERS) + 1:
        gi_runner_path = "scripts/gate"
        gi_builder_path = gate_image.BUILDER_WORKFLOW
        for label, path, change in (
                ("a runner that builds with docker itself", gi_runner_path,
                 lambda t: t + "\ndocker build --tag t .\n"),
                ("a runner that pushes", gi_runner_path,
                 lambda t: t + '\ndocker push "$address"\n'),
                ("a runner that publishes with the recipe", gi_runner_path,
                 lambda t: t.replace(f"{BUILD_RECIPE} --load", f"{BUILD_RECIPE} --publish")),
                ("a runner that chooses its BuildKit", gi_runner_path,
                 lambda t: t.replace(f"{BUILD_RECIPE} --load",
                                     f"{BUILD_RECIPE} --buildkit b --load")),
                ("a runner that builds on another answer than 404", gi_runner_path,
                 lambda t: t.replace(f"(( status == {gate_image.ABSENT_STATUS} ))",
                                     "(( status == 3 ))")),
                ("a builder that builds outside the recipe", gi_builder_path,
                 lambda t: t + "\n        docker buildx build --push .\n"),
                ("a rebuild that does not take the recipe",
                 ".github/workflows/gate-images-reproduce.yml",
                 lambda t: t.replace(BUILD_RECIPE, "scripts/other.sh")),
                ("an image action that builds", ".github/actions/gate-image/action.yml",
                 lambda t: t + f"\n      run: {BUILD_RECIPE} --load a x/Containerfile\n"),
                ("a recipe of two builds", BUILD_RECIPE,
                 lambda t: t + "\ndocker buildx build .\n"),
                ("a recipe that pushes", BUILD_RECIPE,
                 lambda t: t + "\ndocker buildx imagetools create --push x\n"),
                ("a recipe that publishes to a tag", BUILD_RECIPE,
                 lambda t: t.replace("push-by-digest=true,push=true", "push=true"))):
            gi_changed = dict(gi_texts)
            gi_changed[path] = change(gi_texts[path])
            if gi_changed[path] == gi_texts[path] or not image_build_failures(gi_changed):
                failures.append(f"image-build: {label} was taken")

    # only-the-builder-writes-packages. The builder of the gate images is the
    # one workflow whose jobs may write packages, be given an identity token or
    # write attestations, and it declares all three (docs/adr/0215, D2, D5).
    # Read from the directory, so a workflow added tomorrow is held by the
    # commit that adds it. The fixture holds the reader to a lane that writes, a
    # builder that cannot sign, `write-all` and a comment.
    cases += 1
    gi_workflows = {path.name: path.read_text(encoding="utf-8")
                    for path in sorted((repo_root / ".github" / "workflows").glob("*.y*ml"))}
    failures.extend(f"builder-only: {f}" for f in write_permission_failures(gi_workflows))
    gi_builder = gate_image.BUILDER_WORKFLOW.rsplit("/", 1)[1]
    gi_builds = ("permissions:\n  packages: write\n  id-token: write\n"
                 "  attestations: write\n")
    for label, fixture_workflows, refused in (
            ("the builder alone", {gi_builder: gi_builds,
                                   "lane.yml": "permissions:\n  packages: read\n"}, False),
            ("a lane that writes packages", {gi_builder: gi_builds,
                                             "lane.yml": "      packages: write\n"}, True),
            ("a lane given write-all", {gi_builder: gi_builds,
                                        "lane.yml": "    permissions: write-all\n"}, True),
            ("a lane that signs", {gi_builder: gi_builds,
                                   "lane.yml": "      id-token: write  # to sign\n"}, True),
            ("a builder that cannot sign",
             {gi_builder: "permissions:\n  packages: write\n  attestations: write\n"},
             True),
            ("a lane that says so in a comment",
             {gi_builder: gi_builds, "lane.yml": "# packages: write is the builder's\n"},
             False)):
        if bool(write_permission_failures(fixture_workflows)) != refused:
            failures.append(f"builder-only: {label} was "
                            f"{'taken' if refused else 'refused'}")

    # a-gate-image-is-checked-with-the-pinned-cosign. The runner checks an
    # image with the cosign release scripts/install_cosign.sh pins, where that
    # script puts it; a hosted job runs the script (.github/actions/gate-image)
    # and a build machine is given it by bx (`cosign_tool_failures`). The
    # fixture holds the reader to each part a drifted declaration could lose.
    cases += 1
    failures.extend(f"image-cosign: {f}" for f in cosign_tool_failures(repo_root))
    gi_tables = bx_tool_tables(repo_root)
    gi_cosign_name = next((name for name, spec in gi_tables.items()
                           if gate_image.COSIGN_INSTALL in spec.get("install", "")), None)
    if gi_cosign_name is not None:
        gi_spec = gi_tables[gi_cosign_name]
        for label, change in (
                ("needed by one gate in an image fewer",
                 lambda s: {**s, "needed_by": sorted(s.get("needed_by") or [])[1:]}),
                ("needed by every gate",
                 lambda s: {**s, "needed_by": ["scripts/gate"]}),
                ("installed elsewhere",
                 lambda s: {**s, "path": "~/.local/bin/cosign"}),
                ("asked its version as --version",
                 lambda s: {**s, "version_args": []}),
                ("installed by no table", None)):
            drifted = dict(gi_tables)
            if change is None:
                del drifted[gi_cosign_name]
            else:
                drifted[gi_cosign_name] = change(gi_spec)
            if not cosign_tool_failures(repo_root, tables=drifted):
                failures.append(f"image-cosign: a cosign declaration {label} was "
                                f"taken")

    if gi_cosign_program != str(Path.home() / ".local/share/cosign/9.9.9/bin/cosign"):
        failures.append(f"image-verify: the cosign a check runs was {gi_cosign_program}, "
                        f"not the release {gate_image.COSIGN_INSTALL} pins where it "
                        f"installs it")
    if gate_image.BUILDER_IDENTITY != (f"{gate_image.REPOSITORY_URL}/"
                                       f"{gate_image.BUILDER_WORKFLOW}@refs/heads/main") \
            or not (repo_root / gate_image.BUILDER_WORKFLOW).is_file():
        failures.append(f"image-verify: a signature is taken from "
                        f"{gate_image.BUILDER_IDENTITY}, which is not "
                        f"{gate_image.BUILDER_WORKFLOW} of this tree on main")

    # an-image-installs-the-releases-the-tree-pins. A release a script or
    # bx.toml pins is written in an image's Containerfile again, since nothing
    # outside its build context reaches the build; each copy is held to the
    # pin's own file, so the image and a build machine run one release.
    cases += 1
    failures.extend(image_release_failures(repo_root))

    # a-lane-sets-only-what-its-image-is-handed and
    # a-lane-of-a-gate-in-an-image-pulls-it. The image starts from an
    # environment of its own, so a variable a lane sets for a gate in an image
    # is in its `container_env`, or its part, or read nowhere; and the job that
    # runs it logs in to the registry and may push what it built
    # (.github/actions/gate-image).
    cases += 1
    failures.extend(image_lane_failures(repo_root))

    # the-fleet-and-the-lanes-install-one-emsdk. The build machines install
    # the release `scripts/install_emsdk.sh` pins, and the image a gate that
    # builds with emscripten runs in names one on its own `emsdk install`
    # line, as a workflow's step did before the lanes ran their gates in
    # images. A landing judged on one release and audited on another would
    # compare two compilers, so every such line names the script's, and every
    # image an emscripten gate runs in has one.
    cases += 1
    emsdk_script = repo_root / "scripts" / "install_emsdk.sh"
    pin = None
    if emsdk_script.is_file():
        found = re.search(r'^EMSDK_REV="([0-9.]+)"$',
                          emsdk_script.read_text(encoding="utf-8"), re.M)
        pin = found.group(1) if found else None
    if pin is None:
        failures.append(
            "emsdk: no EMSDK_REV line in scripts/install_emsdk.sh, the pin "
            "bx.toml's emsdk tool reads")
    else:
        named = 0
        installing: set[str] = set()
        sources = [str(w.relative_to(repo_root)) for w in
                   sorted((repo_root / ".github" / "workflows").glob("*.yml"))]
        sources += sorted({spec["container"] for spec in GATES.values()
                           if isinstance(spec.get("container"), str)
                           and (repo_root / spec["container"]).is_file()})
        for rel in sources:
            text = (repo_root / rel).read_text(encoding="utf-8", errors="replace")
            for step in re.finditer(r"emsdk (?:install|activate) (\S+)", text):
                named += 1
                installing.add(rel)
                if step.group(1) != pin:
                    failures.append(
                        f"emsdk: {rel} names emsdk {step.group(1)} "
                        f"and the build machines install {pin} "
                        f"(scripts/install_emsdk.sh)")
        emscripten = re.compile(
            r"\bemsdk\b|sce_gate_emscripten_node|sce_gate_configure_wasm_tree")
        for slug, spec in sorted(GATES.items()):
            containerfile = spec.get("container")
            script = gate_script(repo_root, slug)
            if not isinstance(containerfile, str) or not script.is_file() \
                    or not emscripten.search(script_code(script)):
                continue
            if containerfile not in installing:
                failures.append(
                    f"emsdk: {slug} builds with emscripten in the image "
                    f"{containerfile} builds, which has no `emsdk install "
                    f"{pin}` line: the release it builds with is then no "
                    f"one the build machines install")
        if named == 0:
            failures.append(
                "emsdk: no workflow or gate image names an `emsdk install` "
                "release, so this case read nothing")

    # a-build-asks-for-no-port-the-image-lacks. The cache of the emsdk a gate
    # builds with is frozen, so a port a build asks for is in it or the build
    # ends. From 2026-11-27, when the visualizer's gates moved into the image,
    # the DOOM example asked for SDL2 and SDL2_mixer, which the image did not
    # hold, and its compile for the ogg format beside, which its link did not:
    # the lane was red on every push until the image held the ports. The
    # fixtures hold the reader to each of those.
    cases += 1
    port_builds = {path: (repo_root / path).read_text(encoding="utf-8", errors="replace")
                   for path in tracked_paths(repo_root, "*CMakeLists.txt", "*.cmake", "*.sh")
                   if not path.startswith("third_party/") and path != EMSDK_INSTALL
                   and (repo_root / path).is_file()}
    port_sdks = {}
    for rel in sorted({EMSDK_INSTALL, *(spec["container"] for spec in GATES.values()
                                        if isinstance(spec.get("container"), str))}):
        if (repo_root / rel).is_file():
            text = (repo_root / rel).read_text(encoding="utf-8")
            if rel == EMSDK_INSTALL or re.search(r"emsdk install \S", text):
                port_sdks[rel] = text
    failures.extend(f"emscripten-ports: {f}"
                    for f in emscripten_port_failures(port_builds, port_sdks))
    port_settings = "-sUSE_SDL=2 -sUSE_SDL_MIXER=2 -sSDL2_MIXER_FORMATS=mid"
    port_image = ("RUN --network=none emsdk install 1.0.0 \\\n"
                  f"    && emcc /tmp/ports.c {port_settings} -o /tmp/ports.js \\\n"
                  "    && printf 'FROZEN_CACHE = True\\n' >>/opt/emsdk/.emscripten \\\n"
                  f"    && emcc /tmp/ports.c {port_settings} -o /tmp/ports.js\n")
    port_list = (f"set(PORTS {port_settings})  # SDL2 alone (and its mixer)\n"
                 "target_compile_options(x PRIVATE -sUSE_PTHREADS=1 ${PORTS})\n")
    for label, build, image, refused in (
            ("the ports the image links", port_list, port_image, False),
            ("the same ports, the format as a list",
             'target_link_options(x PRIVATE -sUSE_SDL=2 -sUSE_SDL_MIXER=2\n'
             '    "-sSDL2_MIXER_FORMATS=[\\"mid\\"]")\n', port_image, False),
            ("a compile that names no format, and so asks for ogg",
             port_list + "target_compile_options(x PRIVATE -sUSE_SDL=2 -sUSE_SDL_MIXER=2)\n",
             port_image, True),
            ("a port the image does not hold",
             port_list + "target_link_options(x PRIVATE --use-port=zlib)\n", port_image, True),
            ("an image that links no port",
             port_list, re.sub(r"(?m)^    && emcc .*$", "    && true \\\\", port_image), True),
            ("an image that links them before it freezes its cache alone",
             port_list, port_image.rsplit("    && emcc", 1)[0] + "    && true\n", True),
            ("no build that asks for a port", "add_library(x y.c)\n", port_image, True)):
        got = emscripten_port_failures({"x/CMakeLists.txt": build}, {"i/Containerfile": image})
        if bool(got) != refused:
            failures.append(f"emscripten-ports: {label} was "
                            f"{'taken' if not got else f'refused: {got}'}")

    # a-cache-is-seeded-from-what-the-sdk-holds. A gate's home outlives the SDK
    # its emscripten cache was seeded from, so an SDK of one release whose cache
    # gained a library (the ports above) is given a seed of its own, and one
    # whose cache did not change is given the seed it has. Run over the
    # function as scripts/gates/lib.sh holds it, with an SDK that is not there
    # to write.
    cases += 1
    seed_text = (repo_root / "scripts/gates/lib.sh").read_text(encoding="utf-8")
    seed_function = re.search(r"^sce_gate_writable_em_cache\(\) \{\n.*?^\}\n", seed_text,
                              re.M | re.S)
    if seed_function is None:
        failures.append("emscripten-seed: no sce_gate_writable_em_cache in scripts/gates/lib.sh")
    elif os.geteuid() == 0:
        pass  # Every directory is root's to write, so no SDK is sealed for it.
    else:
        with tempfile.TemporaryDirectory() as scratch:
            sdk = Path(scratch) / "sdk"
            library = sdk / "cache" / "sysroot" / "lib"
            library.mkdir(parents=True)
            (sdk / "emcc").write_text("#!/bin/sh\n", encoding="utf-8")
            (sdk / "emcc").chmod(0o755)
            (sdk / "emscripten-version.txt").write_text('"1.0.0"\n', encoding="utf-8")
            (library / "libc.a").write_text("c\n", encoding="utf-8")

            def seeded():
                (sdk / "cache").chmod(0o555)
                env = {k: v for k, v in os.environ.items()
                       if k not in ("EM_CACHE", "XDG_CACHE_HOME")}
                env.update(HOME=scratch, PATH=f"{sdk}:{os.environ.get('PATH', '')}")
                done = subprocess.run(
                    ["bash", "-c", f"set -euo pipefail\n{seed_function.group(0)}"
                     "sce_gate_writable_em_cache\nprintf '%s' \"$EM_CACHE\""],
                    env=env, capture_output=True, text=True, timeout=120, check=False)
                (sdk / "cache").chmod(0o755)
                names = sorted(p.name for p in Path(done.stdout).rglob("*.a")) \
                    if done.returncode == 0 and done.stdout else done.stderr
                return done.stdout, names

            first_seed = seeded()
            again = seeded()
            (library / "libSDL2.a").write_text("sdl\n", encoding="utf-8")
            grown = seeded()
            if first_seed[1] != ["libc.a"] or again != first_seed:
                failures.append(f"emscripten-seed: an unchanged SDK was seeded as {first_seed} "
                                f"and then as {again}")
            if grown[0] == first_seed[0] or grown[1] != ["libSDL2.a", "libc.a"]:
                failures.append(f"emscripten-seed: an SDK whose cache gained libSDL2.a was "
                                f"given {grown}, and the first seed was {first_seed}")

    # the-fleet-runs-the-wasm-bindgen-cargo-lock-holds. The tool refuses a
    # module another version of the crate built. The build machines install
    # the version scripts/install_wasm_bindgen.sh names (bx reads a version
    # from one line, which Cargo.lock does not give), and the hosted lane the
    # one Cargo.lock holds, so the two are held to one here, in the commit that
    # moves either.
    cases += 1
    bindgen_script = repo_root / "scripts" / "install_wasm_bindgen.sh"
    bindgen_pin = None
    if bindgen_script.is_file():
        found = re.search(r'^WASM_BINDGEN_REV="([0-9.]+)"$',
                          bindgen_script.read_text(encoding="utf-8"), re.M)
        bindgen_pin = found.group(1) if found else None
    lock = (repo_root / "Cargo.lock").read_text(encoding="utf-8")
    locked = re.findall(r'^name = "wasm-bindgen"\nversion = "([^"]+)"$', lock,
                        re.M)
    if bindgen_pin is None:
        failures.append(
            "wasm-bindgen: no WASM_BINDGEN_REV line in "
            "scripts/install_wasm_bindgen.sh, the pin bx.toml's tool reads")
    elif len(locked) != 1:
        failures.append(
            f"wasm-bindgen: Cargo.lock holds {len(locked)} wasm-bindgen "
            f"package(s), not one, so the tool's version is not defined")
    elif locked[0] != bindgen_pin:
        failures.append(
            f"wasm-bindgen: Cargo.lock holds {locked[0]} and the build "
            f"machines install {bindgen_pin} (scripts/install_wasm_bindgen.sh); "
            f"raise the script's WASM_BINDGEN_REV with the lock")

    # A gate that enumerates the tree must be triggered by everything it
    # enumerates. The two statements about a gate — when it runs and what
    # it judges — were written in different places and nothing compared
    # them, so they had drifted: `example-codegen` lints every authored
    # document under `integration_resources/` and its trigger named only
    # `examples/**`. Editing one of those documents ran the lint never.
    #
    # Worse than never-selected. Another gate's trigger matched the path,
    # so it counted as classified and rule 1 did not fire either — the
    # safety net that catches an unknown path cannot catch a known one
    # routed to the wrong gate.
    cases += 1
    triggers = gate_triggers(repo_root)
    sweeps_seen = 0
    for slug in sorted(GATES):
        script = gate_script(repo_root, slug)
        if not script.is_file():
            continue
        pats = [glob_to_regex(g) for g in triggers[slug]]
        for swept in swept_globs(script.read_text(encoding="utf-8")):
            sweeps_seen += 1
            for path in tracked_matching(repo_root, swept):
                if not any(p.match(path) for p in pats):
                    failures.append(
                        f"trigger: {slug} sweeps '{swept}' and judges "
                        f"'{path}', which no trigger of its own selects — "
                        f"the gate reads a path that never starts it")
                    break
    # A sweep extractor that stopped matching would leave the loop above
    # reading nothing and still passing, so the extractor answers for
    # itself here rather than being taken on the tree's word.
    #
    # ⚠ THIS USED TO REQUIRE A LIVE GATE TO CARRY ONE (`sweeps_seen >= 1`),
    # and that is a lower bound a repair can break: on 2026-09-22 the last
    # such loop left `example-codegen` for `sce-build/tests/cli_lint_sweep.rs`,
    # where the same sweep is derived and runs on every push rather than in
    # one workflow — and this case failed, reporting a broken extractor for
    # a tree that had simply stopped containing the shape. The four gates
    # that do enumerate the tree (`tree-hygiene`, `mutation-cases`,
    # `mutation-rounds`, `ledger-citations`) reach it through forms this
    # extractor deliberately does not read, and they are registered
    # unfilterable instead, which is the other half of the same contract.
    probe = "git ls-" + "files 'examples/*.scxml' 'integration_resources/*/*.scxml'"
    extracted = swept_globs(probe)
    cases += 1
    if extracted != ["examples/*.scxml", "integration_resources/*/*.scxml"]:
        failures.append(
            "trigger: the sweep extractor no longer reads a quoted-glob "
            f"`ls-files` call — it answered {extracted} for a call carrying "
            "two globs, so the loop above says nothing about any gate")

    # The push budget, held as a number rather than as an intention.
    #
    # What is bounded is the WORST case: rule 1 hands back every gate a push
    # can run for any unclassified path, so that set is what a developer can
    # actually be made to wait for. Bounding an average would leave the
    # longest pushes unbounded, and those are the ones that decide whether
    # the hook gets bypassed.
    cases += 1
    local = held_to_ceiling()
    worst = sum(GATES[slug].get("cost_s") or 0 for slug in local)
    judged = judgment_seconds(GATES[slug].get("cost_s") or 0 for slug in local)
    if judged > PUSH_BUDGET_S:
        over = sorted(((GATES[s].get("cost_s") or 0, s) for s in local),
                      reverse=True)[:3]
        failures.append(
            f"budget: a push can be made to judge {worst}s of gates, which on "
            f"{LANDING_MACHINES} machines takes {judged:.0f}s, over the "
            f"{PUSH_BUDGET_S}s ceiling. Most expensive still local: "
            + ", ".join(f"{s} ({c}s)" for c, s in over)
            + ". Move the top one to `ci_only` — that is the rule the current "
              "set was derived by — rather than raising PUSH_BUDGET_S, which "
              "is the owner's number.")

    # How much of that ceiling is declared in figures no run can check.
    #
    # A `PACE_NORMALISED` cost is a share of a full push, and `budget_breach`
    # can only compare a declaration against a measurement of the same kind —
    # so those seconds sit inside the ceiling with nothing able to say they
    # are still true. `drift_report_lines` already calls an empty map this
    # work's success condition; this is that sentence as a number, so the
    # share moves in the direction the prose named instead of drifting.
    cases += 1
    # This fails in BOTH directions, for the reason UNMEASURED_COST_CEILING
    # below spells out: a ratchet that only catches growth is one nobody ever
    # lowers, and the hole it guards then sits at whatever size it reached.
    # Growth means another cost became uncheckable; a drop means somebody
    # re-timed a gate honestly and left the ceiling behind.
    paced_local = sum((GATES[s].get("cost_s") or 0)
                      for s in local if s in PACE_NORMALISED)
    share = paced_local / worst if worst else 0.0
    if abs(share - PACED_BUDGET_SHARE_CEILING) > 0.005:
        carrying = sorted((((GATES[s].get("cost_s") or 0), s) for s in local
                           if s in PACE_NORMALISED), reverse=True)
        grew = share > PACED_BUDGET_SHARE_CEILING
        failures.append(
            f"paced-share: {paced_local}s of the {worst}s a push can select "
            f"is declared in pace-normalised figures — {share:.1%} against a "
            f"{PACED_BUDGET_SHARE_CEILING:.1%} ratchet. Those costs are "
            f"shares of a full push, so no run can check them; carrying it: "
            + ", ".join(f"{s} ({c}s)" for c, s in carrying[:3])
            + (". Another cost became uncheckable — a paced entry is a last "
               "resort, not a place to put a figure that was awkward to take."
               if grew else
               ". The share dropped and the ceiling was left behind — LOWER "
               "PACED_BUDGET_SHARE_CEILING to what it now is, which is what "
               "makes the shrinking visible instead of silent."))

    # The budget's other half: a run that PROVES the ceiling is breached must
    # say so, and a slow machine must not be mistaken for one.
    #
    # The second property is the subtle one and the one a later change is
    # likely to drop, because dropping it makes the check "stricter" and a
    # stricter check looks like a better one. It is not: refusing a push
    # because the developer's laptop is busy teaches people to reach for
    # SKIP_PREPUSH, and a bypassed gate is the state this repository has
    # already paid for twice.
    cases += 1
    local_costs = {s: (GATES[s].get("cost_s") or 0)
                   for s in held_to_ceiling()}
    if budget_breach(dict(local_costs)) is not None:
        failures.append(
            "budget-breach: a run that matches the declared costs exactly was "
            "read as a breach")
    for factor in (2, 3):
        slow = {s: c * factor for s, c in local_costs.items()}
        if budget_breach(slow) is not None:
            failures.append(
                f"budget-breach: a machine running uniformly {factor}x slower "
                f"was read as a breach — the pace division is not working, and "
                f"a push refused for being on a busy laptop is a push somebody "
                f"bypasses")

    # The other half of that property, and the one it was missing: a run read
    # FASTER than the table must not be read as a breach either.
    #
    # The slow cases above are uniform, and a uniform run is the easy half —
    # every ratio agrees, so any median describes it. What actually reaches
    # this check is a SPREAD: `PACE_NORMALISED` figures read low because they
    # are shares of a full push, while a gate carrying a cold build reads
    # high, and the median lands among the low ones. Dividing by a median
    # below 1 then multiplies the high readings instead of excusing them.
    #
    # These are the timings `scripts/gate` actually handed this function
    # while pushing `55620099a7` on 2026-09-02. Nine gates passed, ~101s was
    # spent, and the answer was "317s over the 300s ceiling". Pushing the
    # identical commit again minutes later passed, the only difference being
    # a warm cache — so this row is a tree that was called red and green.
    #
    # It is written as measurements rather than as a factor because that is
    # what made it wrong: no single factor reproduces it.
    cases += 1
    a_fast_spread = {
        "embed-manifest-failfast": 0, "rust-modrs-drift": 0,
        "http-endpoint-ssot": 0, "rustdoc-links": 4, "codegen-build": 13,
        "ecma262-lowered-kotlin": 25, "nostd-mcu": 32, "forge-go": 12,
        "w3c-go": 15,
    }
    # The run is judged against the table it was refused under, the local
    # gates' `cost_s` at `55620099a7`, not against today's: a recorded run is
    # one half of a recorded pair, and once docs/adr/0196 left four of its
    # gates to hosted CI, today's table held too few of them to estimate a
    # pace at all, so the case would have read nothing. Against the present
    # ceiling the pair still tells the two readings apart: the run clamped
    # judges 67s, and divided by its 0.33 pace it would judge 131s.
    the_table_it_was_refused_under = {
        slug: {"cost_s": cost} for slug, cost in {
            "codegen-build": 41, "ecma262-lowered-kotlin": 11,
            "embed-manifest-failfast": 0, "forge-go": 36,
            "http-endpoint-ssot": 4, "license-ssot": 0, "nostd-mcu": 16,
            "rust-modrs-drift": 0, "rustdoc-links": 4, "spec-snapshot": 13,
            "w3c-go": 52}.items()}
    breach = budget_breach(dict(a_fast_spread),
                           table=the_table_it_was_refused_under)
    if breach is not None:
        failures.append(
            "budget-breach: a run FASTER than the table was read as a breach "
            f"({breach['total']}s, pace {breach['pace']}x) — a pace below 1 "
            "inflates every reading on the one side that can refuse a push, "
            "and this exact run was refused and then passed on a retry")
    grown = dict(local_costs)
    # Whichever gate is dearest today, rather than a name: the set moves every
    # time the table is re-priced, and a hard-coded slug that has since become
    # `ci_only` leaves this case silently reading nothing.
    victim = max(local_costs, key=lambda s: (local_costs[s], s))
    grown[victim] = PUSH_BUDGET_S * 2
    breach = budget_breach(grown)
    if breach is None:
        failures.append(
            "budget-breach: a gate grown to twice the whole budget did not "
            "register — the check reads nothing")
    elif not any(row[0] == victim for row in breach["grown"]):
        failures.append(
            f"budget-breach: the breach did not name the gate that caused it: "
            f"{breach['grown']}")

    # A gate held out of the push must still run somewhere, or it was not
    # moved to CI — it was deleted. Naming a workflow is the first half.
    cases += 1
    ci_only_seen = 0
    for slug in sorted(GATES):
        if not GATES[slug].get("ci_only"):
            continue
        ci_only_seen += 1
        if not GATES[slug].get("workflows"):
            failures.append(
                f"ci-only-coverage: {slug} is ci_only and names no workflow, "
                f"so nothing runs it at all")
    # Lower bound, for the same reason every sweep here carries one: an empty
    # ci_only set satisfies the loop above and proves nothing.
    if ci_only_seen < 1:
        failures.append(
            "ci-only-coverage: no gate is ci_only, so this case read nothing")

    # a-ci-only-gate-runs-after-landing-or-on-a-clock ("What runs a `ci_only`
    # gate after landing"). The reader first, on workflows of each shape, so
    # a reader that saw every workflow as started, or none, fails here rather
    # than passing every gate below.
    cases += 1
    shapes = [
        ("a dispatch alone", "on:\n  workflow_dispatch:\n\njobs:\n", []),
        ("a pull request alone",
         "on:\n  pull_request:\n    branches: [ main ]\n\njobs:\n", []),
        ("a release tag alone",
         "on:\n  push:\n    tags: [ 'v*.*.*' ]\n\njobs:\n", []),
        ("another branch alone",
         "on:\n  push:\n    branches: [ develop ]\n\njobs:\n", []),
        ("every branch but main",
         "on:\n  push:\n    branches-ignore: [ main ]\n\njobs:\n", []),
        ("tags but a release's, and no branch",
         "on:\n  push:\n    tags-ignore: [ 'v*' ]\n\njobs:\n", []),
        ("main, narrowed by paths",
         "on:\n  push:\n    branches: [ main, develop ]\n    paths:\n"
         "      - 'docs/**'\n  workflow_dispatch:\n\njobs:\n", ["push"]),
        ("main in a list under the key",
         "on:\n  push:\n    branches:\n      # the trunk\n      - 'main'\n"
         "\njobs:\n", ["push"]),
        ("every push",
         "on:\n  push:\n  pull_request:\n\njobs:\n", ["push"]),
        ("a clock alone",
         "on:\n  # why a clock\n  schedule:\n    - cron: '29 16 * * *'\n"
         "  workflow_dispatch:\n\njobs:\n", ["schedule"]),
        ("main and a clock",
         "on:\n  push:\n    branches: [ main ]\n  schedule:\n"
         "    - cron: '17 17 * * *'\n\njobs:\n", ["push", "schedule"]),
        ("a clock after a comment at the margin",
         "on:\n  pull_request:\n# the daily run\n  schedule:\n"
         "    - cron: '29 16 * * *'\n\njobs:\n", ["schedule"]),
        ("main, the last key of the text",
         "name: x\non:\n  push:\n    branches: [ main ]\n", ["push"]),
    ]
    for label, text, want in shapes:
        got = events_after_landing(text)
        if got != want:
            failures.append(f"after-landing: a workflow started by {label} is read as "
                            f"started after landing by {got}, not {want}")
    after_landing_seen = 0
    for slug in sorted(GATES):
        spec = GATES[slug]
        if not spec.get("ci_only"):
            continue
        after_landing_seen += 1
        workflows = spec.get("workflows") or []
        started = sorted({event for name in workflows
                          for event in workflow_runs_after_landing(repo_root, name)})
        excuse = CI_ONLY_RUN_ELSEWHERE.get(slug)
        if not started and excuse is None:
            failures.append(
                f"after-landing: {slug} is ci_only, so no push judges it, and none "
                f"of {workflows} starts on a push to main or on a schedule, so "
                f"nothing judges it after landing either. Start one on a push to "
                f"main (paths: may narrow it) or on a schedule, or name in "
                f"CI_ONLY_RUN_ELSEWHERE what judges after landing what a change "
                f"owes it")
        elif started and excuse is not None:
            failures.append(
                f"after-landing: {slug} is excused in CI_ONLY_RUN_ELSEWHERE, and "
                f"{workflows} start on {started}; drop the excuse")
        elif excuse is not None and len(excuse.strip()) < 40:
            failures.append(
                f"after-landing: {slug} is excused in CI_ONLY_RUN_ELSEWHERE with no "
                f"reason saying what judges after landing what a change owes it")
    for slug in sorted(CI_ONLY_RUN_ELSEWHERE):
        if not GATES.get(slug, {}).get("ci_only"):
            failures.append(
                f"after-landing: CI_ONLY_RUN_ELSEWHERE names {slug}, which is no "
                f"ci_only gate; drop the entry")
    if after_landing_seen < 1:
        failures.append(
            "after-landing: no gate is ci_only, so this case read nothing")

    # The second half, and the one that actually bites. A gate that runs
    # locally may be triggered by paths its own workflow's `paths:` filter
    # does not list — `extra` exists precisely for inputs the filter cannot
    # express. While the gate is local that asymmetry is harmless: the hook
    # covers the difference. The moment it becomes `ci_only` the difference
    # becomes a hole, and a hole in the shape nobody looks at, because both
    # halves report green.
    #
    # Found this way rather than reasoned: `workspace-tests` declares
    # `schemas/**`, `apis/**` and the acceptance doc, and
    # rust-workspace-tests.yml listed none of the three. Moving the gate as
    # it stood would have left an edit to any of them verified nowhere.
    #
    # Compared over tracked files rather than glob text, because two globs
    # that describe the same set rarely spell it the same way — the same
    # method the `trigger:` case above uses.
    cases += 1
    pairs_seen = 0
    for slug in sorted(GATES):
        spec = GATES[slug]
        if not spec.get("ci_only"):
            continue
        wf_globs: list[str] = []
        for wf in spec.get("workflows") or []:
            wf_globs.extend(workflow_paths(repo_root, wf))
        if "**" in wf_globs:
            # An unfiltered workflow runs on every push, so it cannot miss a
            # path. `cpp-suite` and `mutation-rounds` are both this shape.
            pairs_seen += 1
            continue
        wf_pats = [glob_to_regex(g) for g in wf_globs]
        # What the gate builds (`builds`) is its trigger as much as `extra`
        # is, so a filtered workflow is held to the derived list too.
        built = [g for b in spec.get("builds") or []
                 for g in built_inputs(repo_root, b)]
        # The image a gate runs in selects it as its sources do
        # (`image_context`), so the lane runs for an edit of the image too.
        image = ([trigger_globs.image_context(spec["container"])]
                 if spec.get("container") else [])
        owns = ((spec.get("local") or []) + (spec.get("extra") or [])
                + built + image)
        for own in owns:
            pairs_seen += 1
            for path in tracked_matching(repo_root, own):
                if not any(p.match(path) for p in wf_pats):
                    failures.append(
                        f"ci-only-coverage: {slug} is ci_only and is "
                        f"triggered by '{own}', but "
                        f"{','.join(spec['workflows'])} does not run for "
                        f"'{path}'. The gate was not moved to CI, it was "
                        f"removed — widen the workflow's `paths:` to cover "
                        f"the gate's own triggers, or keep the gate local.")
                    break
    if pairs_seen < 1:
        failures.append(
            "ci-only-coverage: no ci_only gate declared a trigger to compare "
            "— the case read nothing")

    # The question both lists above are blind to.
    #
    # `ci-only-coverage` compares a gate's list against its workflow's, and
    # two lists can agree with each other while agreeing with nothing else.
    # What decides whether a suite goes red is what its sources
    # `include_str!`: those files are compiled into the test binary, so
    # editing one changes what the suite asserts without touching a `.rs`.
    # Measured 2026-08-27: nineteen such inputs reached NEITHER list —
    # `SCE_ERROR_CONTRACT.md` and `SCE_MESH.md` among them — so a commit
    # editing only those documents ran the test that judges them in no lane
    # at all, and `contract_docs_cite_only_real_codes` exists to catch a
    # phantom slug in exactly those two files.
    #
    # The check is a UNION over the gates that declare a root, not a
    # per-gate one: what has to be true is that SOME lane running the suite
    # starts for the path. Splitting the cheap assertions into a lane with a
    # wide filter is a valid way to satisfy it, and a per-gate check would
    # call that arrangement broken.
    cases += 1
    include_re = re.compile(r'include_str!\(\s*"([^"]+)"\s*\)')
    triggers_by_slug = gate_triggers(repo_root)
    roots: dict[str, list[str]] = {}
    for slug in sorted(GATES):
        for root_glob in GATES[slug].get("include_str_roots") or []:
            roots.setdefault(root_glob, []).append(slug)
    targets_seen = 0
    for root_glob, owners in sorted(roots.items()):
        # Each owner's reach: its triggers AND its workflow's filter, since
        # a gate held out of the push only runs when the workflow starts.
        reaches = []
        for slug in owners:
            wf_globs: list[str] = []
            for wf in GATES[slug].get("workflows") or []:
                wf_globs.extend(workflow_paths(repo_root, wf))
            trig = [glob_to_regex(g) for g in triggers_by_slug.get(slug, [])]
            if "**" in wf_globs:
                reaches.append((slug, trig, None))
            else:
                reaches.append((slug, trig, [glob_to_regex(g) for g in wf_globs]))
        for src in tracked_matching(repo_root, f"{root_glob}/**"):
            if not src.endswith(".rs"):
                continue
            try:
                text = (repo_root / src).read_text(encoding="utf-8")
            except OSError:
                continue
            for rel in include_re.findall(text):
                resolved = (repo_root / src).parent.joinpath(rel).resolve()
                try:
                    # `as_posix`: a trigger is a glob written with `/`, and a path
                    # spelled with the platform's own separator (`schemas\x.json` on
                    # Windows) matches none of them, which read as a hundred inputs
                    # that no lane starts for (measured 2026-10-03, the first run of
                    # this runner on Windows).
                    path = resolved.relative_to(repo_root).as_posix()
                except ValueError:
                    continue
                targets_seen += 1
                if any(
                    any(p.match(path) for p in trig)
                    and (wf is None or any(p.match(path) for p in wf))
                    for _, trig, wf in reaches
                ):
                    continue
                failures.append(
                    f"include-str-coverage: {src} compiles in '{path}', but "
                    f"no gate running the '{root_glob}' suite "
                    f"({', '.join(owners)}) starts for that path. Editing it "
                    f"changes what the suite asserts and no lane runs — widen "
                    f"a covering workflow's `paths:`, or give the assertion a "
                    f"lane whose filter reaches it.")
    if not roots:
        failures.append(
            "include-str-coverage: no gate declared `include_str_roots` — "
            "the case read nothing")
    if targets_seen < 1:
        failures.append(
            "include-str-coverage: no `include_str!` target was found under "
            "the declared roots — the case read nothing")

    # ignored-tests-are-run. A test marked `#[ignore]` is skipped by every
    # `cargo test` that does not ask for it, and a skip reads as a pass: the
    # test a gate names in `ignored_tests` is run by that gate alone, with the
    # tools the gate has and no lane does. So each one named must still be
    # ignored in its file (one that is not runs in the Rust lanes, and the
    # entry is stale), its file must start the gate (an edit of the test
    # selects the gate that runs it), and the gate's script must run it by
    # name from its target (`--test <stem>`, or `--lib` for a unit test of
    # `src/`) through scripts/lib/ignored_tests.sh, which runs each with
    # `--ignored --exact` and holds it to having run.
    cases += 1
    named_ignored = 0
    try:
        runner = (repo_root / IGNORED_TESTS_LIBRARY).read_text(encoding="utf-8")
    except OSError as exc:
        runner = ""
        failures.append(f"ignored-tests: {IGNORED_TESTS_LIBRARY} cannot be read: {exc}")
    if runner and not (f"{IGNORED_TESTS_RUNNER}()" in runner
                       and "--ignored --exact" in runner):
        failures.append(
            f"ignored-tests: {IGNORED_TESTS_LIBRARY} defines no "
            f"{IGNORED_TESTS_RUNNER} that runs a test with `--ignored --exact`")
    for slug, spec in sorted(GATES.items()):
        declared = spec.get("ignored_tests") or {}
        if not declared:
            continue
        script = gate_script(repo_root, slug)
        code = script_code(script) if script.is_file() else ""
        triggers = [glob_to_regex(g)
                    for g in gate_triggers(repo_root, [slug]).get(slug, [])]
        for source, names in sorted(declared.items()):
            try:
                text = (repo_root / source).read_text(encoding="utf-8")
            except OSError as exc:
                failures.append(f"ignored-tests: {slug} names tests of {source}, "
                                f"which cannot be read: {exc}")
                continue
            if not any(p.match(source) for p in triggers):
                failures.append(
                    f"ignored-tests: {slug} runs tests of {source}, which does "
                    f"not start it: an edit of the test selects no gate that "
                    f"runs it — add it to {slug}'s `extra`")
            selector = ignored_test_selector(source)
            if IGNORED_TESTS_RUNNER not in code or selector not in code:
                failures.append(
                    f"ignored-tests: scripts/gates/{slug}.sh does not run "
                    f"`{IGNORED_TESTS_RUNNER} ... {selector} -- <names>` "
                    f"({IGNORED_TESTS_LIBRARY}), so the tests {slug} names of "
                    f"{source} run nowhere")
            marked = {name for name, _, _ in ignored_tests_in(text)}
            for name in names:
                named_ignored += 1
                if name not in marked:
                    failures.append(
                        f"ignored-tests: {slug} names {name} of {source}, which "
                        f"is no test marked #[ignore] there: one that is not "
                        f"ignored runs in the Rust lanes, and one that is gone "
                        f"is run by name over nothing")
                if not re.search(r"(?<![A-Za-z0-9_])" + re.escape(name)
                                 + r"(?![A-Za-z0-9_])", code):
                    failures.append(
                        f"ignored-tests: {slug} names {name} of {source}, and "
                        f"scripts/gates/{slug}.sh does not run it by that name")
    if named_ignored < 1:
        failures.append("ignored-tests: no gate names a test in "
                        "`ignored_tests` — the case read nothing")

    # every-ignored-test-is-named. The case above reads from the registry to
    # the tree; this one reads from the tree: every tracked Rust test marked
    # `#[ignore]` is named in some gate's `ignored_tests` and gives its
    # reason, and no marker of another runner leaves a test out of every run
    # ("Tests marked #[ignore]" above). The fixtures hold the readers to each
    # shape they take and each they pass over, and the sweep is run once over
    # a table without one gate's `ignored_tests`, which must refuse exactly
    # the tests that gate names, so a reader that stopped matching cannot pass
    # by finding nothing.
    cases += 1
    fixture_source = "\n".join([
        "#[test]",
        '#[ignore = "needs a tool"]',
        "fn needs_a_tool() {}",
        "/// #[ignore] in a comment",
        "fn commented() {}",
        "#[ignore]",
        "#[cfg(unix)]",
        "/// its doc",
        "",
        "pub(crate) async fn bare() {}",
        '    #[ignore = "a \\"quoted\\" reason"]',
        "    fn nested() {}",
        '#[ignore = "x"]',
        "struct NotATest;",
    ])
    read = ignored_tests_in(fixture_source)
    expected = [("needs_a_tool", "needs a tool", 2), ("bare", None, 6),
                ("nested", 'a \\"quoted\\" reason', 11), (None, "x", 13)]
    if read != expected:
        failures.append(
            f"every-ignored-test-is-named: the fixture's source marks "
            f"{expected}, and the reader read {read}")
    for source, selector in (
            ("sce-build/tests/formal_judge.rs", "--test formal_judge"),
            ("sce-build/src/formal/verdicts/deployment.rs", "--lib")):
        told = ignored_test_selector(source)
        if told != selector:
            failures.append(
                f"every-ignored-test-is-named: the ignored tests of {source} run "
                f"with `{selector}`, and the reader told `{told}`")
    fixture_markers = {
        "Kotlin's": ["    @Ignore", '@Disabled("why")', "@DisabledOnOs(OS.MAC)",
                     "// @Ignore", "val Ignore = 1"],
        "Swift Testing's": ['@Test(.disabled("why"))', "@Suite(.disabled())",
                            "@Test(.enabled(if: ready))", "// @Test(.disabled())"],
        "Python's": ['@unittest.skip("why")', "    @pytest.mark.skip(reason='x')",
                     "@unittest.skipUnless(ok, 'why')", "@pytest.mark.skipif(x)",
                     "# @unittest.skip('why')"],
        "GoogleTest's": ["TEST(Suite, DISABLED_Case) {", "TEST_F(DISABLED_Suite, Case)",
                         "TEST(Suite, Case) {", "// TEST(Suite, DISABLED_Case)"],
    }
    for _, _, marker, said in UNCONDITIONAL_SKIPS:
        label = next(key for key in fixture_markers if said.startswith(key))
        marked = unconditional_skips_in("\n".join(fixture_markers[label]), marker)
        if marked != [1, 2]:
            failures.append(
                f"every-ignored-test-is-named: the fixture's lines 1-2 mark a "
                f"test with {said} and the others do not; the reader marked {marked}")
    dropped = "workspace-ignored"
    dropped_names = sorted(
        name for names in (GATES.get(dropped, {}).get("ignored_tests") or {}).values()
        for name in names)
    without = {slug: ({key: value for key, value in spec.items()
                       if key != "ignored_tests"} if slug == dropped else spec)
               for slug, spec in GATES.items()}
    refused = ignored_test_failures(repo_root, without)
    unnamed = sorted(name for name in dropped_names
                     if any(f": {name} is marked" in f for f in refused))
    if not dropped_names or unnamed != dropped_names or len(refused) != len(dropped_names):
        failures.append(
            f"every-ignored-test-is-named: without the `ignored_tests` of "
            f"{dropped}, the sweep must refuse exactly the tests it names "
            f"({dropped_names}), and it refused {refused}")
    failures.extend(f"every-ignored-test-is-named: {f}"
                    for f in ignored_test_failures(repo_root))

    # The same question one layer down, for the gates that ARE a shell
    # script. `include-str-coverage` above asks it of a Rust suite's
    # compiled-in inputs; a gate script's inputs are the tracked files it
    # opens, and nothing asked whether those are declared.
    #
    # What it costs when they are not is not hypothetical. `w3c-kotlin`
    # reads `tests/ecmascript/kotlin_frontend_refusals.json` and declares
    # neither it nor the fixture registry it walks, so a commit editing only
    # a divergence list was told — by `--ci-owed`, the report a round reads
    # to know which lanes will judge it — that w3c-tests.yml was not one of
    # them. The lane still ran, because that workflow declares no filter, so
    # the answer was wrong in the one direction nothing notices: a reader
    # looking at the wrong lane for a verdict that did exist.
    #
    # ⚠ The registry's own memory of this defect said the push hook was
    # failing to SELECT the gate. Measured 2026-09-03, that was false —
    # `w3c-kotlin` is `ci_only`, so no push selects it whatever it declares.
    # The report is what the missing declaration breaks.
    #
    # Three of the four gates this finds are `ci_only`, so declaring their
    # inputs costs a push nothing and buys the report its answer.
    cases += 1
    tracked_all = set(tracked_paths(repo_root))
    scripts_seen = 0
    quoted_seen = 0
    bare_seen = 0
    triggers_by_slug = gate_triggers(repo_root)
    for slug in sorted(GATES):
        script = gate_script(repo_root, slug)
        if not script.is_file():
            continue
        scripts_seen += 1
        pats = [glob_to_regex(g) for g in triggers_by_slug.get(slug, [])]
        quoted, bare = script_read_paths(script_code(script), tracked_all)
        quoted_seen += len(quoted)
        bare_seen += len(bare)
        for path in sorted(quoted | bare):
            if any(p.match(path) for p in pats):
                continue
            failures.append(
                f"script-read-coverage: {slug} reads '{path}' and declares no "
                f"trigger matching it, so a commit touching only that file is "
                f"not told this gate judges it. Add the path to the gate's "
                f"`local`/`extra`, or stop naming it as a value.")
    # A floor per arm, not one over the union. Blinding either half leaves
    # the other filling the count, and a scan that stopped looking then
    # wears the shape of a scan that found nothing to report — which is the
    # same failure `cli_feature_gating`'s sweeping arm was caught by.
    if scripts_seen < 1:
        failures.append(
            "script-read-coverage: no gate script was found — the case read "
            "nothing")
    if quoted_seen < 1:
        failures.append(
            "script-read-coverage: no gate script named a tracked file as a "
            "quoted value — that arm of the reader is blind")
    if bare_seen < 1:
        failures.append(
            "script-read-coverage: no gate script named a tracked file as a "
            "bare word — that arm of the reader is blind")

    # Rule 2, held rather than described. A gate with no CI counterpart
    # states why in a field, not in a comment a reader has to find and a
    # test cannot read. Checked both ways: a gate that maps a workflow
    # must not also claim to have none, or the claim is stale the moment
    # the counterpart lands.
    cases += 1
    for slug, spec in sorted(GATES.items()):
        has_workflow = bool(spec.get("workflows"))
        reason = spec.get("no_ci_reason")
        if has_workflow and reason:
            failures.append(
                f"no-ci: {slug} maps {spec['workflows']} and also carries "
                f"no_ci_reason — drop the reason, it now has a counterpart")
        if not has_workflow and not reason:
            failures.append(
                f"no-ci: {slug} has no CI counterpart and no no_ci_reason. "
                f"A gate that runs only at push time is skipped by "
                f"`--no-verify`; say why that is acceptable here, or give "
                f"it a workflow")

    # The same rule pointed the other way: a workflow with no gate.
    #
    # Read from the directory rather than from a list, so a workflow added
    # tomorrow is judged by this case on the commit that adds it. The
    # asymmetry this closes is not hypothetical — see UNMIRRORED_WORKFLOWS.
    cases += 1
    wf_dir = repo_root / ".github" / "workflows"
    mirrored = {w for spec in GATES.values() for w in spec.get("workflows", [])}
    workflows_seen = 0
    for wf in sorted(wf_dir.glob("*.yml")) + sorted(wf_dir.glob("*.yaml")):
        workflows_seen += 1
        name = wf.name
        if name in mirrored:
            if name in UNMIRRORED_WORKFLOWS:
                failures.append(
                    f"unmirrored: {name} is now mirrored by a gate and still "
                    f"carries an UNMIRRORED_WORKFLOWS reason — drop the reason")
            continue
        if name not in UNMIRRORED_WORKFLOWS:
            failures.append(
                f"unmirrored: {name} has no gate and no reason. CI runs a "
                f"check nothing local reproduces, so it can only be seen "
                f"after a push; add a gate that mirrors it, or record in "
                f"UNMIRRORED_WORKFLOWS where its verdict is reached instead")
    # Lower bound: a glob that stopped matching would leave this case
    # reading nothing and still passing — the failure mode it exists for.
    if workflows_seen < 10:
        failures.append(
            f"unmirrored: only {workflows_seen} workflow file(s) enumerated — "
            f"the sweep is broken, not the coverage")

    # A narrowing gate must be narrowing something, and must be left with a
    # trigger. Both halves have a failure mode worth naming: a `narrows` on a
    # gate whose workflow is filtered is dead config that reads as a decision,
    # and a `narrows` that removes the only trigger a gate had turns it off
    # while every other case here still passes.
    cases += 1
    narrowing = 0
    for slug, spec in sorted(GATES.items()):
        if not spec.get("narrows"):
            continue
        narrowing += 1
        unfiltered = [w for w in spec.get("workflows", [])
                      if workflow_paths(repo_root, w) == ["**"]]
        if not unfiltered:
            failures.append(
                f"narrows: {slug} declares a narrowing and none of "
                f"{spec.get('workflows')} is unfiltered — there is nothing "
                f"to narrow, so the field is dead config")
        # A `ci_only` gate is not selected by this table at all, so "left
        # with a trigger" cannot be what keeps it running — the unfiltered
        # workflow above is, and that is checked rather than assumed. The
        # requirement is replaced, not waived: for a hook-run gate the
        # trigger is what makes it run, and for this one the lane is, so each
        # is held to the thing that actually runs it.
        if not (spec.get("local") or spec.get("extra") or spec.get("builds")
                or spec.get("ci_only")):
            failures.append(
                f"narrows: {slug} narrows its workflow's catch-all away and "
                f"declares no local/extra trigger — the gate can never be "
                f"selected")
        if spec.get("ci_only") and not unfiltered:
            failures.append(
                f"narrows: {slug} is ci_only and narrows away the catch-all "
                f"of a filtered workflow — nothing selects it locally and "
                f"nothing starts it in CI either")
        if not str(spec["narrows"]).strip():
            failures.append(
                f"narrows: {slug} declares an empty narrowing reason — the "
                f"field is where the reader learns what CI runs that the "
                f"hook does not")

    # `both_filter_readers_agree`. One workflow file, two readers: this one
    # and `declares_path_filter` in
    # `sce-build/tests/workflow_trigger_coverage.rs`, which counts
    # `paths-ignore` because it is "the same filter with the sense flipped".
    # Until 2026-08-29 no workflow declared one, so the disagreement was
    # latent; `cpp-suite.yml` then acquired a deny-list and this file went on
    # calling the lane unfiltered. Two sources that agree only because
    # neither has been asked the hard case cannot be a check — the reader
    # here has to see the same three shapes the Rust one does.
    cases += 1
    for wf in sorted(p.name for p in (repo_root / ".github" / "workflows").glob("*.yml")):
        allow = workflow_paths(repo_root, wf)
        ignore = workflow_ignored_paths(repo_root, wf)
        text = (repo_root / ".github" / "workflows" / wf).read_text(encoding="utf-8")
        on = re.search(r"^on:\n(.*?)(?=^\S)", text, re.S | re.M)
        spells_ignore = bool(on) and any(
            line.strip() == "paths-ignore:" for line in on.group(1).splitlines())
        if spells_ignore and not ignore:
            failures.append(
                f"filters: {wf} spells `paths-ignore:` under `on:` and this "
                f"file reads no globs out of it — the deny-list is invisible "
                f"to every caller, which is how a skipped lane reads as a "
                f"passing one")
        if ignore and allow != ["**"]:
            failures.append(
                f"filters: {wf} declares both `paths:` and `paths-ignore:` — "
                f"GitHub Actions refuses that pairing, so one of the two is "
                f"not doing what its author believes")

    # `a_deny_list_cannot_remove_coverage_in_silence`. A `ci_only` gate is
    # excluded from the push on the promise that CI runs it; a `paths-ignore`
    # on its workflow is the one way that promise can lapse without anything
    # being deleted. The rule is not "no deny-list" — a README genuinely
    # cannot break a C++ ctest suite — it is that the lapse has a NAME, so
    # `ci_unowed` must report exactly the gates `ci_owed` stops claiming.
    # Held as a partition rather than as two lists, because two lists drift
    # and a partition cannot: every reached ci_only gate is in exactly one.
    cases += 1
    for probe in (["docs/SCE_LUA_TRANSLATION_SEAM.md"],
                  ["README.md"],
                  ["sce/src/scripting/LuaEngine.cpp"],
                  ["examples/cmake_function/README.md"]):
        reached, _ = matched(repo_root, probe)
        ci_gates = {s for s in reached if GATES[s].get("ci_only")}
        owed = set(ci_owed(repo_root, probe))
        unowed = set(ci_unowed(repo_root, probe))
        if owed | unowed != ci_gates:
            failures.append(
                f"ci-owed: for {probe} the owed/unowed split lost "
                f"{sorted(ci_gates - (owed | unowed))} — a gate the change "
                f"reaches that neither list accounts for is one nobody is "
                f"told about")
        if owed & unowed:
            failures.append(
                f"ci-owed: for {probe} {sorted(owed & unowed)} is reported "
                f"as both owed and unowed")
        for slug in owed:
            if not any(workflow_starts_for(repo_root, wf, probe)
                       for wf in GATES[slug].get("workflows", [])):
                failures.append(
                    f"ci-owed: {slug} is promised to CI for {probe} but no "
                    f"workflow carrying it starts for that change — the hook "
                    f"would name a verdict that never arrives")

    # A recorded reason is checked, not believed. `commit-hook:<command>`
    # claims the commit hook reaches the same verdict, so the command has to
    # be in it; a reason naming a workflow that no longer exists is stale.
    cases += 1
    hook_src = ""
    hook_path = repo_root / "tools" / "git-hooks" / "pre-commit"
    if hook_path.is_file():
        hook_src = hook_path.read_text(encoding="utf-8")
    for name, reason in sorted(UNMIRRORED_WORKFLOWS.items()):
        if not (wf_dir / name).is_file():
            failures.append(
                f"unmirrored: {name} is recorded here but no longer exists — "
                f"drop the entry")
            continue
        kind, _, arg = reason.partition(":")
        if kind != "commit-hook":
            continue
        if not arg.strip():
            failures.append(f"unmirrored: {name} declares commit-hook with no command")
        elif not hook_runs(hook_src, arg.strip()):
            failures.append(
                f"unmirrored: {name} claims the commit hook runs "
                f"`{arg.strip()}` and no executed line of the hook does — the "
                f"claim is the only thing standing in for a gate here")

    # A gate whose workflow delegates to the runner must actually call it.
    #
    # Mapping a workflow proves only that a file exists with the right
    # `paths:`. A workflow that stopped running its gate would keep the
    # trigger derivation working, keep every existing parity check green,
    # and verify nothing — the shape a push-time-only gate takes when it
    # is given a CI counterpart in name.
    cases += 1
    delegating = 0
    for slug, spec in sorted(GATES.items()):
        if not spec.get("runner_workflow"):
            continue
        delegating += 1
        for name in spec.get("workflows", []):
            wf = repo_root / ".github" / "workflows" / name
            if not wf.is_file():
                continue  # `every_workflow_the_registry_maps_exists` owns this
            if f"scripts/gate {slug}" not in wf.read_text(encoding="utf-8"):
                failures.append(
                    f"delegation: {name} is declared as running {slug} "
                    f"through the runner but never calls "
                    f"`scripts/gate {slug}` — either restore the call or "
                    f"drop `runner_workflow` and mirror the commands")
    if delegating < 1:
        failures.append(
            "delegation: no gate declares runner_workflow — the flag that "
            "tracks CI-calls-the-runner progress reads nothing")

    # ...and must not keep a second copy of what it delegates.
    #
    # Calling the runner while the old block sits beside it is the worst
    # of both: the commands still live in two files, and the flag now
    # says they do not. The check is on command lines rather than on
    # prose, so a workflow may still explain what the gate does.
    cases += 1
    verbs = ("cargo ", "ctest", "go test", "./gradlew", "python3 ", "bash scripts/")
    for slug, spec in sorted(GATES.items()):
        if not spec.get("runner_workflow"):
            continue
        script = gate_script(repo_root, slug)
        if not script.is_file():
            continue
        # Continuation backslashes and run-step indentation are
        # spelling, not command: a gate that wraps its arguments and a
        # workflow that does not were the same command, and comparing
        # the raw lines matched neither. Normalising is what lets the
        # duplicate be seen.
        def normalise(line: str) -> str:
            line = line.strip()
            if line.startswith("run:"):
                line = line[4:].strip()
            return " ".join(line.rstrip("\\").split())

        gate_cmds = {
            normalise(line)
            for line in script.read_text(encoding="utf-8").splitlines()
            if normalise(line).startswith(verbs)
        }
        for name in spec.get("workflows", []):
            wf = repo_root / ".github" / "workflows" / name
            if not wf.is_file():
                continue
            body = wf.read_text(encoding="utf-8")
            wf_cmds = {
                normalise(line)
                for line in body.splitlines()
                if normalise(line).startswith(verbs)
            }
            for dup in sorted(gate_cmds & wf_cmds):
                failures.append(
                    f"delegation: {name} calls `scripts/gate {slug}` and "
                    f"still restates its command `{dup}` — one of the two "
                    f"spellings is the one that will be edited")

    # A gate whose workflow does not delegate says why, next to itself.
    #
    # The count of delegating gates is a progress measure, and a
    # progress measure with no reason attached to the remainder reads
    # as "not done yet" forever. Each non-delegating entry carries a
    # `# Not delegated:` note stating the measured difference — the
    # lane adds a reporting flag, uploads an artifact, installs a tool.
    # Reading the entry's own source for the note is what keeps the note
    # from being optional; the same shape the `local`-only gates' reasons
    # take. The note sits in the first lines of the entry's dict, which the
    # entry's file opens on a line of its own. Read from this checkout's
    # entries (`gate_table.entry_source`), never from `--repo-root`, so one
    # checkout's comments are not judged against another checkout's table.
    cases += 1
    for slug, spec in sorted(GATES.items()):
        if not spec.get("workflows") or spec.get("runner_workflow"):
            continue
        entry_src = gate_table.entry_source(slug)
        entry = next((i for i, line in enumerate(entry_src) if line == "{"), None)
        if entry is None:
            failures.append(f"delegation: {gate_table.entry_input(slug)} opens "
                            f"no dict on a line of its own")
            continue
        window = "\n".join(entry_src[entry : entry + 12])
        if "Not delegated:" not in window:
            failures.append(
                f"delegation: {slug} still restates its gate's commands in CI and "
                f"says nothing about why — add a `# Not delegated:` note with the "
                f"measured difference, or convert the workflow to `scripts/gate {slug}`")

    # Every gate in the table has a script, and every script is in the table.
    cases += 1
    for slug in GATES:
        if not gate_script(repo_root, slug).is_file():
            failures.append(f"registry: {slug} has no scripts/gates/{slug}.sh")
    script_dir = repo_root / "scripts" / "gates"
    if script_dir.is_dir():
        for path in sorted(script_dir.glob("*.sh")):
            if path.name == "lib.sh":
                continue
            if path.stem not in GATES:
                failures.append(f"registry: scripts/gates/{path.name} is not registered")

    # Order is derived, not declared: dependencies first, then cheapest.
    cases += 1
    order = run_order(GATES.keys())
    pos = {s: i for i, s in enumerate(order)}
    for slug, spec in GATES.items():
        for dep in spec.get("deps", []):
            if pos[dep] > pos[slug]:
                failures.append(f"order: {slug} runs before its dependency {dep}")

    # Nothing expensive runs ahead of something cheap unless the cheap one
    # was waiting on it. Note what this does and does not catch: because the
    # order is computed from `cost_s`, editing a cost moves the gate and the
    # property still holds — so this cannot detect a stale measurement. What
    # it does detect is an ordering that stops consulting cost at all.
    cases += 1
    for i, earlier in enumerate(order):
        for later in order[i + 1:]:
            ce = GATES[earlier].get("cost_s")
            cl = GATES[later].get("cost_s")
            if ce is None or cl is None:
                continue
            if ce <= cl:
                continue
            # "Unless the cheap one was waiting on it" — waiting on ANY gate,
            # not only on this one. A gate whose dependency had not run yet
            # could not have been picked no matter what `earlier` cost, so
            # reporting it says nothing about whether cost is being consulted.
            #
            # The narrower reading (excuse only a direct dependency) held
            # while every dependency was cheap enough to be picked first, and
            # stopped holding the moment `codegen-build` was measured
            # honestly: at 19s it sorts behind eight cheaper gates, and the
            # nine gates that wait on it were all reported as having been
            # overtaken. Measured 2026-08-22 — nine false failures, no
            # ordering defect.
            blocked_by = {d for d in transitive_deps(later) if pos[d] >= i}
            if blocked_by:
                continue
            failures.append(
                f"order: {earlier} ({ce}s) runs before the cheaper "
                f"{later} ({cl}s), which was not waiting on anything")

    # The distinction the check above is blind to, on a fixture that pins it.
    # Taking one dependency LEVEL at a time satisfies every property stated
    # so far and still puts a 1s gate behind a 999s one, because the cheap
    # gate happens to have a dependency. Only taking the cheapest currently
    # available gate gets this right, and only a synthetic table can tell the
    # two apart — the real one would have to be reshaped to expose it.
    cases += 1
    fixture = {
        "prereq": {"cost_s": 1},
        "cheap-dependent": {"deps": ["prereq"], "cost_s": 1},
        "expensive-independent": {"cost_s": 999},
    }
    got = run_order(fixture.keys(), table=fixture)
    want = ["prereq", "cheap-dependent", "expensive-independent"]
    if got != want:
        failures.append(f"order: level-at-a-time regression — got {got}, want {want}")

    # Drift report — the answer to what the order case above is blind to. Each
    # case runs against a synthetic table, because the point is the rule and
    # not this week's numbers.
    drift_table = {
        "prereq": {"cost_s": 1},
        "cheap": {"cost_s": 2},
        "dear": {"cost_s": 100},
        "dependent": {"deps": ["prereq"], "cost_s": 3},
    }
    cases += 1
    if order_drift({s: drift_table[s]["cost_s"] for s in drift_table},
                   table=drift_table) is not None:
        failures.append("drift: a run that matches the declarations reported drift")

    cases += 1
    swap = order_drift({"prereq": 1, "cheap": 200, "dear": 100, "dependent": 3},
                       table=drift_table)
    if swap is None:
        failures.append("drift: a gate measured 100x its declared cost went unreported")
    elif swap["measured"].index("dear") > swap["measured"].index("cheap"):
        failures.append(f"drift: measured order did not reseat the pair: {swap}")

    cases += 1
    # Within the noise floor: `SECONDS` granularity must not nag.
    if order_drift({"prereq": 2, "cheap": 3, "dear": 101, "dependent": 4},
                   table=drift_table) is not None:
        failures.append("drift: reported a difference inside the measurement noise floor")

    cases += 1
    # A dependency still binds: measuring the dependent as free cannot lift it
    # above the gate whose output it consumes.
    dep = order_drift({"prereq": 50, "cheap": 2, "dear": 100, "dependent": 0},
                      table=drift_table)
    if dep is not None and dep["measured"].index("prereq") > dep["measured"].index("dependent"):
        failures.append(f"drift: measured order broke a dependency: {dep}")

    cases += 1
    # A gate with no declared cost is reported the first time it is timed —
    # `run_order` sorts it last, which is a guess the measurement can correct.
    if order_drift({"prereq": 1, "cheap": 2, "unmeasured": 0},
                   table=dict(drift_table, unmeasured={})) is None:
        failures.append("drift: an unmeasured gate's first timing went unreported")

    cases += 1
    # A date for a slug that no longer exists is worse than no date: it makes
    # the unmeasured count look smaller than it is, which is the one number
    # the ceiling below is trying to hold.
    stale_keys = sorted(set(COST_MEASURED) - set(GATES))
    if stale_keys:
        failures.append(
            f"COST_MEASURED names slugs the registry does not have: {stale_keys}")

    cases += 1
    # The value has to be a date, not a promise. "soon", "see comment" or an
    # empty string would satisfy "the key is present" while telling the next
    # reader nothing, and a field that accepts anything is not a field.
    for slug, when in sorted(COST_MEASURED.items()):
        if not (len(when) == 10 and when[4] == "-" and when[7] == "-"
                and when[:4].isdigit() and when[5:7].isdigit()
                and when[8:].isdigit()):
            failures.append(
                f"COST_MEASURED[{slug!r}] = {when!r} is not a YYYY-MM-DD date")

    cases += 1
    # `cost_s_no_op` is a claim with two halves, and both are checkable.
    #
    # It says: this gate can be reached without its own triggers firing, and
    # when that happens it costs nearly nothing. A gate nothing pulls in
    # through `deps` cannot be reached that way, so the field would be
    # describing a case that never occurs — and a cheaper-than-cost_s claim
    # that is not cheaper is just a second cost_s.
    for slug in sorted(GATES):
        no_op = GATES[slug].get("cost_s_no_op")
        if no_op is None:
            continue
        declared = GATES[slug].get("cost_s")
        if declared is None or no_op >= declared:
            failures.append(
                f"conditional cost: {slug} declares cost_s_no_op={no_op} "
                f"against cost_s={declared} — the no-op case has to be the "
                f"cheaper one, or the gate has one cost written twice")
        pullers = sorted(o for o in GATES
                         if slug in (GATES[o].get("deps") or []))
        if not pullers:
            failures.append(
                f"conditional cost: {slug} declares a no-op cost but no gate "
                f"lists it in `deps`, so it is only ever selected by its own "
                f"triggers — the case that figure describes cannot arise")

    cases += 1
    # The EFFECT, not the data: drive the two functions that consume the
    # field and check the answer changes.
    #
    # Calling `cost_is_stale` directly here would pass while every CALL SITE
    # ignored the field — measured 2026-09-02, when exactly that mutation
    # (dropping the argument in `order_drift`) left this case green. What
    # the field is for is the report, so the report is what gets driven.
    conditional = sorted(s for s in GATES if GATES[s].get("cost_s_no_op"))
    if not conditional:
        failures.append(
            "conditional cost: no gate declares cost_s_no_op, so this case "
            "is measuring nothing — drop it or restore the declaration")
    baseline = {s: (GATES[s].get("cost_s") or 0) for s in held_to_ceiling()}
    for slug in conditional:
        spec = GATES[slug]
        # `order_drift` cannot answer for a gate other gates depend on — the
        # order is dependency-first, so its cost never moves its position.
        # `budget_breach` names the gates it blamed, so drive that, and put
        # an unrelated gate over the ceiling so there is a verdict to read
        # rather than a None that would pass by measuring nothing.
        filler = max((s for s in baseline if s != slug),
                     key=lambda s: (baseline[s], s))

        no_op_run = dict(baseline)
        no_op_run[slug] = spec["cost_s_no_op"]
        no_op_run[filler] = PUSH_BUDGET_S * 3
        breach = budget_breach(no_op_run)
        if breach is None:
            failures.append(
                f"conditional cost: forcing a breach with {filler} did not "
                f"produce one, so the {slug} check below reads nothing")
        elif any(row[0] == slug for row in breach["grown"]):
            failures.append(
                f"conditional cost: a run where {slug} did its no-op counts "
                f"it as a GROWN gate against its {spec['cost_s']}s — "
                f"cost_s_no_op is not reaching `budget_breach`, so a warm "
                f"push is priced as though the gate had rebuilt")

        # The other direction, or the branch would excuse everything.
        slow_run = dict(baseline)
        slow_run[slug] = PUSH_BUDGET_S * 3
        breach = budget_breach(slow_run)
        if breach is None or not any(row[0] == slug for row in breach["grown"]):
            failures.append(
                f"conditional cost: {slug} at {PUSH_BUDGET_S * 3}s is not "
                f"blamed for the breach — the no-op branch is swallowing "
                f"real growth")

    cases += 1
    # A cost below a second is a claim about the RUNNER, so check the runner.
    #
    # `scripts/gate` timed with whole-second `SECONDS` until 2026-09-02, and
    # the consequence was not a rounding error: `http-endpoint-ssot` read 0
    # on every `--measure` run, its declared 4s could never be confirmed
    # against anything, and it sat in `PACE_NORMALISED` for that reason
    # alone. Its cost is now 0.185 — a number the old clock could not
    # produce. If the clock goes back, that figure silently becomes
    # unconfirmable again and the entry drifts back into the map.
    #
    # This is the effect, not the edit: it asks whether a sub-second cost
    # still has an instrument that can read it.
    sub_second = sorted(s for s in GATES
                        if 0 < (GATES[s].get("cost_s") or 0) < 1)
    if sub_second:
        runner_path = repo_root / "scripts" / "gate"
        runner = runner_path.read_text(encoding="utf-8", errors="replace")
        if re.search(r"^\s*start=\$SECONDS\b", runner, re.M):
            failures.append(
                f"sub-second cost: {sub_second} declare a cost under one "
                f"second, but {runner_path} times gates with whole-second "
                f"`SECONDS` — those figures cannot be re-measured, which is "
                f"how such a gate ends up in PACE_NORMALISED with a chosen "
                f"number instead of a read one")
        if "EPOCHREALTIME" not in runner:
            failures.append(
                f"sub-second cost: {sub_second} need a sub-second clock and "
                f"{runner_path} no longer has one")

    cases += 1
    # The ratchet, and it fails in BOTH directions on purpose. More unmeasured
    # slugs than declared means a gate arrived without its measurement date.
    # Fewer means somebody measured one and left the ceiling where it was —
    # the failure mode that turns a ratchet into a decoration, and the reason
    # this is an equality rather than `<=`.
    unmeasured = sorted(set(GATES) - set(COST_MEASURED))
    if len(unmeasured) != UNMEASURED_COST_CEILING:
        failures.append(
            f"UNMEASURED_COST_CEILING says {UNMEASURED_COST_CEILING} but "
            f"{len(unmeasured)} slug(s) carry no measurement date "
            f"({'more arrived' if len(unmeasured) > UNMEASURED_COST_CEILING else 'one was measured — lower the ceiling'}): "
            f"{unmeasured}")

    cases += 1
    unknown_paced = sorted(set(PACE_NORMALISED) - set(GATES))
    if unknown_paced:
        failures.append(
            f"PACE_NORMALISED names slugs the registry does not have: {unknown_paced}")

    cases += 1
    # The value is printed to whoever is reading a drift report, so an
    # empty one turns the note into a shrug.
    for slug, why in sorted(PACE_NORMALISED.items()):
        if len(why.strip()) < 10:
            failures.append(
                f"PACE_NORMALISED[{slug!r}] = {why!r} does not say why the "
                f"declared cost differs from a raw timing")

    cases += 1
    # The half that keeps this from rotting: the PROSE and the DATA have to
    # name the same slugs. Six comments in the entries said a cost was
    # pace-normalised, and until 2026-09-02 that was the only place it was
    # written — so the drift report told readers to "update cost_s" on
    # every one of them. A new normalisation that lands as a comment and
    # not as an entry here puts us straight back there, and nothing would
    # notice. Rule 10 of this repository's round rules, applied to the
    # registry's own files.
    #
    # Each entry is a file of its own, so a mention belongs to the gate whose
    # file holds it. While the entries were one literal in this file the
    # scanner had to find where one ended, and caught itself on 2026-09-02
    # attributing the mentions in this function and in the drift printer to
    # whichever slug happened to be last.
    prose_says = {slug for slug in GATES
                  if any("pace-normalis" in line
                         for line in gate_table.entry_source(slug))}
    if prose_says != set(PACE_NORMALISED):
        only_prose = sorted(prose_says - set(PACE_NORMALISED))
        only_data = sorted(set(PACE_NORMALISED) - prose_says)
        failures.append(
            f"PACE_NORMALISED disagrees with the comments in the entries: "
            f"prose-only={only_prose} data-only={only_data} — a normalised "
            f"cost the report cannot read is the defect this map exists for")

    cases += 1
    # The EFFECT, not just the data. A map nothing reads is a comment with
    # brackets, so this drives the report itself and checks all three of
    # the things that make it useful: the slug is still named (hiding it
    # would bury a real regression), the reason is printed, and the "update
    # cost_s" advice — correct everywhere else, wrong here — is gone.
    # Driven from a FIXTURE, not from the live map. Reaching into
    # PACE_NORMALISED for a slug to demonstrate on would tie this witness
    # to the defect's own survival: the map empties as its six gates are
    # honestly re-measured, and on the day the last one leaves, a case
    # built that way starts passing by having nothing to check. It would
    # also have died on a bogus entry with a KeyError, which prints no
    # failure list at all and so would swallow every other diagnostic in
    # the run — including the one naming the bogus entry.
    fixture = {"paced-gate": "a reason long enough to be a reason"}
    lines = drift_report_lines(
        {
            "declared": ["paced-gate", "other-gate"],
            "measured": ["other-gate", "paced-gate"],
            "moved": [("paced-gate", 4, 0)],
        },
        paced=fixture,
    )
    report = "\n".join(lines)
    # The slug's OWN row, not merely the string somewhere in the report:
    # the run-order lines at the foot spell every slug out, so a "is it
    # mentioned" check stays true even with the row suppressed, and the row
    # is the part a reader needs in order to see a normalised cost go stale.
    if not any("paced-gate" in line for line in lines if " declared " in line):
        failures.append(
            "drift report no longer gives a pace-normalised slug a row of "
            "its own — such a cost goes stale like any other, and dropping "
            "the row hides that behind the note")
    if "pace-normalised on purpose" not in report:
        failures.append(
            "drift report does not say why the declared cost differs")
    if fixture["paced-gate"] not in report:
        failures.append(
            "drift report prints the note without the reason behind it")
    if "update cost_s" in report:
        failures.append(
            "drift report still tells the reader to update a pace-normalised "
            "cost — following that undoes the normalisation")

    cases += 1
    # The other reader of the map is the published table, and it is the one
    # that matters to anybody outside this file: `--mapping` exists so a
    # consumer asks the registry instead of scraping it, and a consumer
    # asking "is this cost_s a stopwatch reading?" got no answer at all
    # until 2026-09-02. Three things have to hold, and each has been a real
    # defect elsewhere in this file: the key reaches every gate (so its
    # absence means an old registry, not "raw"), it carries the reason
    # rather than a flag, and it names the same six the map does.
    published = mapping_table()
    if set(published) != set(GATES):
        failures.append(
            f"--mapping no longer publishes every gate: "
            f"missing={sorted(set(GATES) - set(published))}")
    silent = sorted(s for s in published if "pace_normalised" not in published[s])
    if silent:
        failures.append(
            f"--mapping omits pace_normalised for {silent} — a consumer "
            f"cannot tell 'this cost is raw' from 'the registry is too old "
            f"to say', which is the absence-as-answer this key replaced")
    said = {s: v for s, v in published.items() if v.get("pace_normalised")}
    if set(said) != set(PACE_NORMALISED):
        failures.append(
            f"--mapping and PACE_NORMALISED name different gates: "
            f"published={sorted(said)} map={sorted(PACE_NORMALISED)}")
    for slug, spec in sorted(said.items()):
        why = spec["pace_normalised"]
        if not isinstance(why, str) or len(why.strip()) < 10:
            failures.append(
                f"--mapping publishes pace_normalised={why!r} for {slug} — a "
                f"flag sends the reader back to the prose this key exists to "
                f"replace")

    cases += 1
    # And the ordinary path still gives the ordinary advice, or the case
    # above would pass by having deleted the instruction for everyone.
    ordinary = "\n".join(drift_report_lines(
        {
            "declared": ["plain-gate", "other-gate"],
            "measured": ["other-gate", "plain-gate"],
            "moved": [("plain-gate", 4, 999)],
        },
        paced=fixture,
    ))
    if "update cost_s" not in ordinary:
        failures.append(
            "a slug that is NOT pace-normalised lost the re-measure advice")

    cases += 1
    # The binding the fixtures cannot see. Every case above drives an
    # injected map, so the live one could be disconnected from the report
    # entirely and they would all still pass. Both arms below are
    # assertions rather than a skip: the second is what a correct registry
    # looks like once the last paced cost has been honestly re-measured,
    # which is the state this work is trying to reach.
    live = next(iter(PACE_NORMALISED), None)
    if live is not None:
        default_report = "\n".join(drift_report_lines({
            "declared": [live, "other-gate"],
            "measured": ["other-gate", live],
            "moved": [(live, GATES.get(live, {}).get("cost_s"), 0)],
        }))
        if PACE_NORMALISED[live] not in default_report:
            failures.append(
                f"drift_report_lines no longer reads PACE_NORMALISED by "
                f"default — {live!r} loses its reason in the real report")
    else:
        default_report = "\n".join(drift_report_lines({
            "declared": ["plain-gate", "other-gate"],
            "measured": ["other-gate", "plain-gate"],
            "moved": [("plain-gate", 4, 999)],
        }))
        if "update cost_s" not in default_report:
            failures.append(
                "PACE_NORMALISED is empty, so every gate should take the "
                "ordinary re-measure branch, and one does not")

    cases += 1
    # A gate that obtains the generator runs its output, so it must declare
    # `codegen-build` and let `run_order` build it first. Without the edge the
    # gate is free to sort ahead of the build and `sce_codegen_require` pays
    # the rebuild inside it: `nl-ir-closure`, declared 1.3s, ran 288s on the
    # 2026-09-24 push that changed `sce-build`'s dev profile, and the budget
    # refused a push whose gates had all passed. Derived from the scripts, so
    # a new gate that calls the helper cannot join without the edge. A gate
    # obtains it through the library too, where a tree's configure asks for it:
    # `visualizer-wasm` did, named no helper and declared no edge, and its
    # DOOM part, which asked for none, found no generator when it ran as a job
    # of its own (2026-11-27 to 2026-12-17). So the library's functions that
    # reach the helper count as it.
    gates_dir = repo_root / "scripts" / "gates"
    obtaining = shell_functions_reaching(script_code(gates_dir / "lib.sh"),
                                         {"sce_codegen_require",
                                          "sce_codegen_require_built"})
    for provider in ("sce_gate_configure_wasm_web_tree", "sce_main_build_dir"):
        if provider not in obtaining:
            failures.append(f"codegen-build: {provider} in "
                            f"scripts/gates/lib.sh, which configures a tree "
                            f"with the generator, reads as asking for none; "
                            f"the reader is broken")
    for script in sorted(gates_dir.glob("*.sh")):
        slug = script.stem
        if slug not in GATES or slug == "codegen-build":
            continue
        if not obtaining & set(re.findall(r"\w+", script_code(script))):
            continue
        if "codegen-build" not in GATES[slug].get("deps", []):
            failures.append(
                f"{slug}: its script obtains sce-codegen but the gate does "
                f"not declare deps=['codegen-build'], so it can run before "
                f"the build and pay for it")

    # a-prerequisite-is-run-for-the-gates-that-need-it ("A prerequisite is run
    # for the gates that need it"). First the rule, over a table of its own: a
    # gate is run if it is judged itself or a gate that is run depends on it,
    # whichever removal took the one that did, and what is not run is said.
    cases += 1
    judges_it = "that it builds, by a gate that builds it as well"
    needs_table = {
        "made": {"judged_by": {"judge": judges_it}},
        "plain": {},
        "judge": {},
        "user": {"deps": ["made"]},
        "chained": {"deps": ["user"]},
        "hosted": {"deps": ["made", "plain"], "ci_only": "x"},
        "subject": {"deps": ["made"],
                    "nothing_to_judge_without": {"PROBE_THING": "which it reads"}}}
    said_judged = f"what it judges is judged by judge ({judges_it})"
    said_users = "would run it, and none of them is judged here"
    for label, asked, left, given, by_name, selected, unneeded in (
            ("a prerequisite the change alone asks for", {"made", "judge"}, (), (),
             False, {"judge"}, {"made": said_judged}),
            ("one a judged gate runs", {"made", "judge", "user"}, (), (), False,
             {"judge", "user", "made"}, {}),
            ("one a gate runs through another", {"chained"}, (), (), False,
             {"chained", "user", "made"}, {}),
            ("one only a gate left to hosted CI runs", {"judge", "hosted"},
             ("hosted",), (), False, {"judge"},
             {"made": f"only hosted {said_users}", "plain": f"only hosted {said_users}"}),
            ("a gate judged itself whose user is left out", {"plain", "hosted"},
             ("hosted",), (), False, {"plain"}, {"made": f"only hosted {said_users}"}),
            ("one only a gate with nothing to judge runs", {"judge", "subject"}, (),
             (), False, {"judge"}, {"made": f"only subject {said_users}"}),
            ("one whose user is given what it judges", {"judge", "subject"}, (),
             ("PROBE_THING",), False, {"judge", "subject", "made"}, {}),
            ("one asked for by its name", {"made"}, (), (), True, {"made"}, {}),
            ("one of a full run", set(needs_table), (), None, False,
             set(needs_table), {})):
        got = settle(asked, left, given, table=needs_table, by_name=by_name)
        if got.selected != selected or got.unneeded != unneeded:
            failures.append(f"needed-prerequisites: {label} is settled as {got}, "
                            f"not {sorted(selected)} without {unneeded}")

    # Then over the tree, planned as the landing queue's judge plans: the paths
    # and the range of a change, and no `SCE_FLEET_CACHE`. The three kinds of
    # change among the twenty landings up to item 1028: the generator's own
    # sources, which reach `codegen-build` by its triggers; the registry's, which
    # reach only `ci_only` gates that run it; and a model, which
    # `formal-isolation` judges with the program. The plan names what it does not
    # run in the first two, and told of a cache it holds
    # `generated-deterministic` and the program with it.
    cases += 1
    made = "codegen-build"
    caches = sorted(gate_table.caller_subjects({s: GATES[s] for s in unsupplied
                                                if made in transitive_deps(s)}))
    if not GATES[made].get("judged_by") or not caches:
        failures.append(f"needed-prerequisites: {made} declares no judged_by, or no "
                        f"gate that runs it has nothing to judge without a variable "
                        f"of its caller, so what follows reads nothing")
    for label, changed, told, held, named in (
            ("the generator's sources", ["sce-build/src/mesh/deploy.rs"], (),
             {"forge-goldens", "workspace-compiles"}, "what it judges is judged by "),
            ("the registry", ["tools/git-hooks/gate_table.py", "bx.toml"], (),
             {"http-endpoint-ssot"}, said_users),
            ("a model", ["docs/formal/EngineInbox.tla"], (), {"formal-isolation"},
             None),
            ("the generator's sources, with a cache", ["sce-build/src/mesh/deploy.rs"],
             [word for name in caches for word in ("--given", name)],
             {"forge-goldens", "generated-deterministic"}, None)):
        status, text, err = cli("--plan", "--rust", "1.0.0", "--landing", *told,
                                "--changed-in", "HEAD..HEAD", "--changed", *changed)
        units = {unit_gate(json.loads(ln)["name"])
                 for ln in text.splitlines() if ln.strip()}
        run = with_needs(units)
        said = [ln for ln in err.splitlines()
                if f"no gate judged here runs it: {made}: " in ln]
        if status != 0 or not held <= units or made in units \
                or (made in run) != (named is None) \
                or len(said) != (named is not None) \
                or any(named not in ln for ln in said):
            failures.append(
                f"needed-prerequisites: the landing's plan of {label} ended "
                f"{status} with {sorted(units)}, naming {said}; it holds "
                f"{sorted(held)}, no unit of {made}, and "
                + (f"says {named!r} of it" if named else "runs it in one of them"))
    for judge in GATES[made].get("judged_by", {}):
        _, _, err = cli("--plan", "--rust", "1.0.0", "--landing", "--changed",
                        "sce-build/src/mesh/deploy.rs")
        if f"{judge} (" not in err:
            failures.append(f"needed-prerequisites: a plan that runs no {made} does "
                            f"not say what {judge} judges of it: {err.strip()}")
    # A run in place prints the same selection as the plan, and a gate asked for
    # by name is planned.
    _, text, err = cli("--changed", "sce-build/src/mesh/deploy.rs", "--landing")
    if made in text.split() or f"no gate judged here runs it: {made}: " not in err:
        failures.append(f"needed-prerequisites: a run in place of a change to the "
                        f"generator's sources runs {text.split()} and says "
                        f"{err.strip()}")
    _, text, _ = cli("--plan", "--rust", "1.0.0", "--named", made)
    if [json.loads(ln)["name"] for ln in text.splitlines() if ln.strip()] != [made]:
        failures.append(f"needed-prerequisites: a plan of {made} by its name is "
                        f"{text.strip()}")
    # Hosted CI runs a gate by its name, and the runner puts what the gate needs
    # before it (`closure_order`), a prerequisite like any other.
    hosted_users = sorted(s for s in GATES if GATES[s].get("ci_only")
                          and made in transitive_deps(s))
    if not hosted_users:
        failures.append(f"needed-prerequisites: no `ci_only` gate runs {made}, so "
                        f"what a hosted run of one holds is read nowhere")
    for slug in hosted_users:
        order = gate_table.closure_order([slug], GATES)
        if made not in order or order.index(made) > order.index(slug):
            failures.append(f"needed-prerequisites: a run of {slug} by its name is "
                            f"{order}, without {made} before it")

    # a-prerequisite-says-what-judges-it (`prerequisite_failures`). Over the
    # tree, and over it again with every reader of the product of an action a
    # prerequisite names taken out of the derive, which it must refuse; and then
    # over tables of its own.
    cases += 1
    failures.extend(f"a-prerequisite-says-what-judges-it: {f}"
                    for f in prerequisite_failures(repo_root))
    derived_now = bx_land_derive(repo_root)
    actions_now = bx_action_tables(repo_root)
    named_actions = {judge for spec in GATES.values()
                     for judge in spec.get("judged_by", {}) if judge not in GATES}
    if not named_actions:
        failures.append("a-prerequisite-says-what-judges-it: no prerequisite names "
                        "an action, so the case below reads nothing")
    for action in sorted(named_actions):
        found = prerequisite_failures(
            repo_root,
            derive=[name for name in derived_now
                    if not any(glob_to_regex(pattern).match(product)
                               for pattern in actions_now[name]["inputs"]
                               for product in actions_now[action]["products"])])
        if len(found) != 1 or f"the action {action}, whose product no" not in found[0]:
            failures.append(f"a-prerequisite-says-what-judges-it: with the readers "
                            f"of what {action} makes out of the derive the tree "
                            f"gave {found}")
    beside = reached_beside(repo_root, ["Cargo.lock", "Cargo.toml", "no-such-tree/**"],
                            ["Cargo.lock"])
    if beside != ["Cargo.toml", "no-such-tree/new/file"]:
        failures.append(f"a-prerequisite-says-what-judges-it: beside Cargo.lock, a "
                        f"manifest and a tree were read to reach {beside}, not the "
                        f"manifest and a file new in the tree")
    beside = reached_beside(repo_root, ["sce-build/*.toml"], ["sce-build/new.toml"])
    if beside != ["sce-build/Cargo.toml"]:
        failures.append(f"a-prerequisite-says-what-judges-it: beside a manifest new "
                        f"in sce-build, its manifests were read to reach {beside}, "
                        f"not the one it has")
    build_line = "cargo build --bin sce-codegen --features cli -p sce-build"
    judge_scripts = {
        "made": f"if sce_gate_uses act; then\n"
                f"    sce_codegen_given || sce_gate_cannot_run \"it\"\n"
                f"    sce_gate_judged \"it was given\"\n"
                f"fi\n"
                f"sce_gate_tested -- {build_line} || sce_gate_fail \"it\"\n"
                f"sce_gate_generator_names_no_machine\n",
        "judge": "sce_gate_run_suite \"it\" cargo test -p sce-build --features cli\n"
                 "sce_gate_generator_names_no_machine\n",
        "blind": "sce_gate_run_suite \"it\" cargo test -p sce-build --features cli\n"}
    # The last is a trigger the workflow of `after-some` does not start for.
    judged_paths = ["Cargo.lock", "docs/formal/executors.json"]
    judge_triggers = {"made": ["sce-build/src/**", *judged_paths],
                      "narrow": ["sce-build/src/forge/**", *judged_paths]}
    whole_inputs = [g for g in generator_witness_globs(repo_root)
                    if g not in GENERATOR_BOOTSTRAP]
    builds_it = "scripts/build_codegen_product.sh"
    act = {"run": builds_it, "inputs": whole_inputs, "outputs": [],
           "products": ["probe/gen"], "bootstrap": list(GENERATOR_BOOTSTRAP)}
    judge_actions = {
        "act": act,
        "act-idle": {**act, "products": ["probe/idle"]},
        "act-short": {**act, "inputs": whole_inputs[1:]},
        "act-bare": {**act, "bootstrap": []},
        "act-other": {**act, "run": "python3 tests/forge/conformance/gen_cases.py"},
        "act-given": {"run": "scripts/regen_all_committed_trees.sh runtime-go",
                      "inputs": [*whole_inputs, *GENERATOR_BOOTSTRAP, "probe/g*"],
                      "outputs": [], "products": []}}
    others = {
        "judge": {}, "blind": {}, "narrow": {}, "user": {"deps": ["made"]},
        "stands-aside": {"judged_by": {"judge": judges_it}},
        "leans": {"deps": ["stands-aside"]},
        "lacks": {"nothing_to_judge_without": {"PROBE_THING": "which it reads"}},
        "after": {"ci_only": "x", "deps": ["made"], "workflows": ["nl-ir-closure.yml"]},
        "after-apart": {"ci_only": "x", "workflows": ["nl-ir-closure.yml"]},
        "after-some": {"ci_only": "x", "deps": ["made"], "workflows": ["cbor-pin.yml"]},
        "after-none": {"ci_only": "x", "deps": ["made"]},
        "after-tag": {"ci_only": "x", "deps": ["made"], "workflows": ["release.yml"]}}
    judge_triggers.update({name: ["sce-build/**", *judged_paths] for name in others
                           if name not in judge_triggers})
    for label, names, entry, table, wanted in (
            ("a gate, an action and a hosted gate", ("judge", "act", "after"), {}, {},
             []),
            ("words that say nothing", (), {"judged_by": {"judge": "all"}}, {},
             ["declares judged_by={'judge': 'all'}"]),
            ("no judge at all", (), {"judged_by": {}}, {}, ["declares judged_by={}"]),
            ("a gate hosted CI alone runs", ("judge", "act", "after"),
             {"ci_only": "x"}, {}, ["declares judged_by and is `ci_only`"]),
            ("a gate nothing depends on", ("judge", "act", "after-apart"), {},
             {name: spec for name, spec in others.items()
              if "deps" not in spec and "judged_by" not in spec},
             ["and no gate depends on it",
              "`ci_only` and does not depend on it"]),
            ("a judge that is nothing", ("judge", "act", "after", "gone"), {}, {},
             ["judged by gone, which is neither"]),
            ("a judge that may have nothing to judge", ("judge", "lacks", "act",
                                                        "after"), {}, {},
             ["judged by lacks, which a landing that reaches it may not"]),
            ("a judge that is a prerequisite itself", ("judge", "stands-aside", "act",
                                                       "after"), {}, {},
             ["judged by stands-aside, which a landing that reaches it may not"]),
            ("a judge some paths do not reach", ("judge", "narrow", "act", "after"),
             {}, {}, ["judged by narrow, whose triggers do not cover sce-build/src/"]),
            ("hosted CI's run of another gate", ("judge", "act", "after-apart"), {}, {},
             ["judged by after-apart, which is `ci_only` and does not depend"]),
            ("a workflow some paths do not start", ("judge", "act", "after-some"),
             {}, {}, ["no workflow of it starts on main for docs/formal/executors"]),
            ("a hosted gate no workflow runs", ("judge", "act", "after-none"), {}, {},
             ["no workflow of it starts on main for any change"]),
            ("a workflow no change of main starts", ("judge", "act", "after-tag"), {},
             {}, ["no workflow of it starts on main for any change"]),
            ("an action whose product the derive does not read",
             ("judge", "act-idle", "after"), {}, {},
             ["the action act-idle, whose product no action"]),
            ("an action of the derive that is given the generator",
             ("judge", "act-given", "after"), {}, {},
             ["the action act-given, which makes no product",
              "cargo build of sce-build is run by none"]),
            ("an action that does not read what is compiled in",
             ("judge", "act", "act-short", "after"), {}, {},
             [f"do not hold {whole_inputs[0]}"]),
            ("an action that does not say what it starts from",
             ("judge", "act-bare", "after"), {}, {},
             ["do not hold backends/rust/runtime/generated/"]),
            ("an action that builds something else", ("judge", "act-other", "after"),
             {}, {}, ["cargo build of sce-build is run by none"]),
            ("no action", ("judge", "after"), {}, {},
             ["cargo build of sce-build is run by none"]),
            ("an action alone after the landing's gate", ("judge", "act"), {}, {},
             ["no `ci_only` gate is named for what that leaves"]),
            ("no gate a landing judges", ("act", "after"), {}, {},
             ["no gate a landing judges is among", "calls sce_gate_generator_names"]),
            ("a judge that skips its check", ("blind", "act", "after"), {}, {},
             ["calls sce_gate_generator_names_no_machine, and no gate"])):
        found = prerequisite_failures(
            repo_root,
            table={**(table or others),
                   "made": {"judged_by": dict.fromkeys(names, judges_it), **entry}},
            script_of=lambda slug: judge_scripts.get(slug, ""),
            triggers=judge_triggers,
            actions=judge_actions, derive=["act-given"])
        if len(found) != len(wanted) or any(w not in f for w, f in zip(wanted, found)):
            failures.append(f"a-prerequisite-says-what-judges-it: {label} gave "
                            f"{found}, not {wanted}")

    # a-gate-that-compiles-the-generator-says-why ("A gate that compiles
    # the generator says why" above). Over the tree, with
    # `codegen-build`'s own script read as compiling it, so that a reader that
    # finds nothing cannot pass the tree by it; and then over tables of its
    # own.
    cases += 1
    failures.extend(f"a-gate-that-compiles-the-generator-says-why: {f}"
                    for f in generator_compile_failures(repo_root))
    if not any(compiles_the_generator(repo_root, command)
               for command in cargo_commands_in(
                   repo_root, script_code(gates_dir / "codegen-build.sh"))):
        failures.append("a-gate-that-compiles-the-generator-says-why: "
                        "codegen-build's own script was read as compiling no "
                        "generator; the reader is broken")
    unit_scripts = {
        "codegen-build": "cargo build --bin sce-codegen --features cli -p sce-build\n",
        "tests-it": "sce_gate_run_suite \"it\" \\\n"
                    "    cargo test -p sce-build --features cli --test x\n",
        "reads-it": "cargo clippy -p sce-build --features cli --all-targets\n",
        "hosted": "cargo test -p sce-build --features cli\n",
        "through": "cargo run -p sce-build --features cli --bin sce-codegen\n"}
    unit_reason = "its target is another machine's, and no unit shares that"
    for label, entries, wanted in (
            ("a gate that depends on the build",
             {"tests-it": {"deps": ["codegen-build"]}}, []),
            ("a gate that depends on it through another",
             {"tests-it": {"deps": ["codegen-build"]},
              "through": {"deps": ["tests-it"]}}, []),
            ("a gate that names no dependency", {"tests-it": {}},
             ["tests-it: its script's cargo test compiles the generator"]),
            ("a gate that depends on another gate alone",
             {"reads-it": {}, "through": {"deps": ["reads-it"]}},
             ["through: its script's cargo run compiles the generator"]),
            ("a gate that says why it compiles its own",
             {"tests-it": {"compiles_generator_apart": unit_reason}}, []),
            ("a gate hosted CI alone runs", {"hosted": {"ci_only": "x"}}, []),
            ("a gate that only reads the generator", {"reads-it": {}}, []),
            ("a reason that says nothing",
             {"tests-it": {"compiles_generator_apart": "slow"}},
             ["tests-it: declares compiles_generator_apart='slow'"]),
            ("a reason beside the dependency",
             {"tests-it": {"deps": ["codegen-build"],
                           "compiles_generator_apart": unit_reason}},
             ["tests-it: declares compiles_generator_apart and depends on "
              "codegen-build"]),
            ("a reason for a gate that compiles no generator",
             {"reads-it": {"compiles_generator_apart": unit_reason}},
             ["reads-it: declares compiles_generator_apart and compiles no"]),
            ("a reason for a gate hosted CI alone runs",
             {"hosted": {"ci_only": "x", "compiles_generator_apart": unit_reason}},
             ["hosted: declares compiles_generator_apart and is `ci_only`"])):
        found = generator_compile_failures(repo_root, table={"codegen-build": {}, **entries},
                                        script_of=unit_scripts.get)
        if len(found) != len(wanted) or any(w not in f for w, f in zip(wanted, found)):
            failures.append(f"a-gate-that-compiles-the-generator-says-why: "
                            f"{label} gave {found}, not {wanted}")

    # The reader that rule rests on ("What compiles the generator" in
    # trigger_globs.py), over a workspace of its own: its generator's program
    # requires `cli`, which `product` turns on too, and each other package
    # reaches the generator in one way.
    cases += 1
    with tempfile.TemporaryDirectory() as scratch:
        gen_root = Path(scratch)
        gen_dep = 'sce-build = { path = "../sce-build"'
        gen_packages = {
            "sce-build": "[features]\ndefault = [\"xsd\"]\nxsd = []\ncli = [\n"
                         "    \"xsd\",\n]\nproduct = [\"cli\"]\n\n"
                         "[[bin]]\nname = \"other\"\n\n[[bin]]\n"
                         "name = \"sce-codegen\"\nrequired-features = [\"cli\"]\n",
            "links": f"[dependencies]\n{gen_dep}, features = [\"cli\"] }}\n",
            "links-plain": f"[dependencies]\n{gen_dep}, default-features = false }}\n",
            "links-table": "[dependencies.sce-build]\npath = \"../sce-build\"\n"
                           "features = [\"product\"]\n",
            "links-over-lines": f"[dependencies]\n{gen_dep}, features = [\n"
                                f"    \"xsd\",\n] }}\n",
            "links-through": "[dependencies]\nlinks = { path = \"../links\" }\n",
            "forwards": f"[features]\nwhole = [\"sce-build?/cli\"]\n\n"
                        f"[dependencies]\n{gen_dep} }}\n",
            "tests-against": f"[dev-dependencies]\n{gen_dep}, features = [\"cli\"] }}\n",
            "builds-with": f"[build-dependencies]\n{gen_dep}, features = [\"cli\"] }}\n",
            "plain": f"# {gen_dep}, features = [\"cli\"] }}\n"}
        (gen_root / "Cargo.toml").write_text(
            "[workspace]\nmembers = [\n"
            + "".join(f'    "{name}",\n' for name in gen_packages) + "]\n",
            encoding="utf-8")
        for name, tables in gen_packages.items():
            (gen_root / name).mkdir()
            (gen_root / name / "Cargo.toml").write_text(
                f"[package]\nname = \"{name}\"\n\n{tables}", encoding="utf-8")
        if generator_features(gen_root) != ("cli",):
            failures.append(f"compiles-the-generator: the features the program "
                            f"requires were read as {generator_features(gen_root)}, "
                            f"not cli")
        for line, wanted in (
                ("cargo build -p sce-build --features cli", True),
                ("cargo run -p sce-build -F cli", True),
                ("cargo test -p sce-build --features cli --test x", True),
                ("cargo test -p sce-build --features \"xsd cli\"", True),
                ("cargo test -p sce-build --features=xsd,product", True),
                ("cargo test -p sce-build --features sce-build/cli", True),
                ("cargo build -p sce-build --all-features", True),
                ("cargo build -p sce-build --features \"$FEATURES\"", True),
                ("cargo build -p sce-build \"${FLAGS[@]}\"", True),
                ("cargo build -p sce-build $FLAGS", True),
                ("cargo build -p \"$CRATE\"", True),
                ("cargo build -p sce-build", False),
                ("cargo build -p sce-build --features xsd", False),
                ("cargo build --target \"$TARGET\" -p sce-build", False),
                ("cargo check -p sce-build --features cli --all-targets", False),
                ("cargo clippy -p sce-build --all-features", False),
                ("cargo build -p links", True),
                ("cargo build -p links-plain", False),
                ("cargo build -p links-table", True),
                ("cargo build -p links-over-lines", True),
                ("cargo build -p links-through", True),
                ("cargo build -p forwards", True),
                ("cargo test -p tests-against", True),
                ("cargo build -p tests-against", False),
                ("cargo build -p tests-against --all-targets", True),
                ("cargo test -p builds-with", False),
                ("cargo test -p plain --features cli", False),
                ("cargo build --workspace", True)):
            read = cargo_commands_in(gen_root, line + "\n")
            if [compiles_the_generator(gen_root, command) for command in read] != [wanted]:
                failures.append(f"compiles-the-generator: `{line}` was read as "
                                f"{read}, which should "
                                f"{'' if wanted else 'not '}compile the generator")

    # ── The gates as bx check units ─────────────────────────────────
    #
    # every-gate-says-whether-its-verdict-is-kept. A kept pass is reused for
    # every later run with the same key, so a gate whose verdict reads
    # something the key does not hold would pass forever on one reading.
    # Nothing defaults: a gate that does not say is refused, `cache: False`
    # carries the reason, and `cache: True` carries none (a reason beside a
    # True is a doubt somebody wrote down and did not act on).
    cases += 1
    for slug, spec in sorted(GATES.items()):
        if spec.get("cache") not in (True, False):
            failures.append(
                f"verdict: {slug} does not say `cache: True` or `cache: False`; "
                f"a gate whose verdict bx may keep has to claim it, and one "
                f"that reads the clock, the network or the machine has to say "
                f"so (see 'Whether a gate's verdict may be kept')")
        why = spec.get("no_cache_reason")
        if spec.get("cache") is False and (not isinstance(why, str)
                                           or len(why.strip()) < 40):
            failures.append(
                f"verdict: {slug} is `cache: False` with no `no_cache_reason` "
                f"saying what it reads that the key does not hold")
        if spec.get("cache") is True and why is not None:
            failures.append(
                f"verdict: {slug} is `cache: True` and still carries a "
                f"`no_cache_reason`; one of the two is wrong")
        commits = spec.get("commits")
        if not isinstance(commits, list) \
                or any(c not in CARRIED_COMMITS for c in commits):
            failures.append(
                f"verdict: {slug} declares commits={commits!r}; it is a list "
                f"of the commits its verdict reads, each one the plan carries "
                f"({', '.join(CARRIED_COMMITS)}), and `[]` when it reads none")
        peak = spec.get("peak_gb")
        if isinstance(peak, bool) or not isinstance(peak, (int, float)) \
                or peak <= 0:
            failures.append(
                f"verdict: {slug} declares peak_gb={peak!r}; it is the memory "
                f"its own script peaks at, in GiB, a number above 0")
        cores = spec.get("parallelism")
        if isinstance(cores, bool) or not isinstance(cores, int) or cores < 1:
            failures.append(
                f"verdict: {slug} declares parallelism={cores!r}; it is how many "
                f"processes its own script can keep busy, a whole number above 0")
        if "inputs" not in spec:
            failures.append(
                f"verdict: {slug} does not declare `inputs` (`None` for the "
                f"whole tracked tree, or a list of patterns)")
            continue
        inputs = spec["inputs"]
        if inputs is None:
            continue
        lists = spec.get("lists", [])
        derived = inputs in (INPUTS_ARE_TRIGGERS, INPUTS_ARE_READS)
        if lists and not derived:
            failures.append(
                f"verdict: {slug} declares lists and is keyed on neither its "
                f"triggers nor its reads; a declared list of inputs names its "
                f"listings itself")
        if not isinstance(lists, list) or any(
                not isinstance(p, str) or not p.endswith("/") or p.startswith("/")
                or ".." in p.split("/") for p in lists):
            failures.append(
                f"verdict: {slug} declares lists={lists!r}; each is a directory "
                f"under the root ending in `/`")
        if derived:
            if spec.get("cache") is not True:
                failures.append(
                    f"verdict: {slug} is keyed on its {inputs} and its verdict "
                    f"is not kept (cache={spec.get('cache')!r}); a key that "
                    f"keeps nothing is no narrowing")
            continue
        if not isinstance(inputs, list) or not inputs:
            failures.append(
                f"verdict: {slug} declares inputs={inputs!r}; it is `None`, "
                f"{INPUTS_ARE_TRIGGERS!r}, {INPUTS_ARE_READS!r} or a non-empty "
                f"list of patterns")
            continue
        for pattern in inputs:
            if (not isinstance(pattern, str) or not pattern
                    or pattern.startswith("/")
                    or ".." in pattern.split("/")):
                failures.append(
                    f"verdict: {slug} declares the input {pattern!r}, which is "
                    f"not a pattern under the repository root")
    # a-whole-tree-key-says-why (`WHOLE_TREE_REASONS`), over the table and
    # over a fixture that holds each refusal and each acceptance, so the case
    # keeps measuring once every live gate is narrowed.
    cases += 1
    failures.extend(whole_tree_failures(GATES))
    some_reason = sorted(WHOLE_TREE_REASONS)[0]
    kept_whole = {"cache": True, "commits": [], "inputs": None}
    whole_fixture = {
        "silent": dict(kept_whole),
        "said": dict(kept_whole, whole_tree=some_reason),
        "unknown-reason": dict(kept_whole, whole_tree="it is large"),
        "reads-head": dict(kept_whole, commits=["HEAD"]),
        "unkept": dict(kept_whole, cache=False),
        "said-twice": dict(kept_whole, cache=False, whole_tree=some_reason),
        "narrowed": {"cache": True, "commits": [], "inputs": ["a/**"]},
        "narrowed-and-said": {"cache": True, "commits": [], "inputs": ["a/**"],
                              "whole_tree": some_reason},
        "narrowed-over-whole": {"cache": True, "commits": [], "inputs": ["a/**"],
                                "deps": ["said"]},
    }
    refused = {f.split()[1] for f in whole_tree_failures(whole_fixture)}
    if refused != {"silent", "unknown-reason", "said-twice", "narrowed-and-said",
                   "narrowed-over-whole"}:
        failures.append(
            f"whole-tree: the fixture refuses {sorted(refused)}; it holds a "
            f"silent whole-tree key, an unknown reason, a reason beside one the "
            f"entry states, a reason beside inputs and inputs over a "
            f"whole-tree dependency, and nothing else to refuse")
    for name, said in WHOLE_TREE_REASONS.items():
        if not re.fullmatch(r"[a-z]+(-[a-z]+)*", name) or len(said) < 40:
            failures.append(f"whole-tree: the reason {name!r} is not a name "
                            f"with a sentence that says it")

    # The cases below plan units, and a plan reads these fields of every gate:
    # one that is missing is said here, not by a traceback of the planner.
    if any(f.startswith("verdict: ") for f in failures):
        return print_self_test_failures(failures)

    # every-tree-builder-names-what-it-builds. A gate whose script configures
    # the root CMake tree compiles the engine and, through it, the generator
    # crate; its trigger has to hold what that reads, and `builds` is where it
    # gets it. Derived from the scripts, so a new gate that builds the tree
    # and names nothing fails here, the state `w3c-python-bindings` and
    # `visualizer-wasm` were in until 2026-11-16.
    #
    # A gate off the fleet (`platform`, "Where a gate can run") is not asked:
    # no push and no landing selects it and no unit keys it, so what its
    # trigger holds decides neither. Its workflow's own filter is what starts
    # it, and that is the lane's choice (`windows-msvc` names the record of the
    # upstream sources its MSVC build compiles, not every tree the Linux build
    # reads).
    cases += 1
    configures_root = re.compile(
        r"sce_main_build_dir|prepare_ctest_tree\.sh|sce_gate_configure_wasm"
        r"|cmake\s+-S\s+(?:\"\$SCE_REPO_ROOT\"|\.)\s|^\s*(?:if\s+!\s+)?cmake\s+-B\b",
        re.M)
    fleet_now = fleet_platforms(repo_root)
    tree_builders = 0
    for slug, spec in sorted(GATES.items()):
        for built in spec.get("builds") or []:
            if built not in BUILT_INPUTS:
                failures.append(
                    f"builds: {slug} builds {built!r}, which BUILT_INPUTS does "
                    f"not declare")
        script = gate_script(repo_root, slug)
        if not script.is_file() or not configures_root.search(script_code(script)):
            continue
        tree_builders += 1
        if spec.get("platform") is not None and spec["platform"] not in fleet_now:
            continue
        if "main-tree" not in (spec.get("builds") or []):
            failures.append(
                f"builds: scripts/gates/{slug}.sh configures the root CMake "
                f"tree and {slug} does not name `main-tree` in `builds`, so "
                f"what the tree compiles neither selects it nor keys its unit")
    if tree_builders < 8:
        failures.append(
            f"builds: {tree_builders} gate script(s) were found configuring the "
            f"root tree, and eleven did when this case was written; the "
            f"pattern no longer reads them")

    # the-cargo-half-is-derived. What a build of the generator crate reads is
    # read off the manifests and the witness, never written: the workspace
    # files, the crate and each path dependency it builds, and every tree the
    # build script digests. A parse that stopped reading any of them fails
    # here rather than narrowing every key built on it.
    cases += 1
    main_tree = built_inputs(repo_root, "main-tree")
    expected = ["Cargo.lock", ".cargo/**", "sce-build/src/**",
                "sce-build/build.rs"] + cargo_workspace_manifests(repo_root)
    if len(cargo_workspace_manifests(repo_root)) < 10:
        failures.append(
            f"builds: the workspace manifests read as "
            f"{cargo_workspace_manifests(repo_root)}; the root lists 32 members")
    expected += [f"{d}/src/**" for d in cargo_path_deps(repo_root, "sce-build")]
    witness = generator_witness_globs(repo_root)
    if not cargo_path_deps(repo_root, "sce-build"):
        failures.append(
            "builds: no path dependency was read from sce-build/Cargo.toml, "
            "and it builds the Rust runtime; the manifest reader reads nothing")
    if not any(g.endswith("/**") for g in witness) or \
            not any("*" not in g for g in witness):
        failures.append(
            f"builds: the generator witness ({GENERATOR_WITNESS}) gave "
            f"{witness}; its WITNESS_FILES, WITNESS_TREES, RUN_TIME_TREE and "
            f"RUN_TIME_SCHEMAS are no longer read")
    covered = [glob_to_regex(g) for g in main_tree if "*" in g]
    for want in expected + list(MAIN_TREE_CONFIGURE) + witness:
        if want not in main_tree and not any(p.match(want) for p in covered):
            failures.append(
                f"builds: `main-tree` does not hold {want!r}, which a build "
                f"of the tree reads")

    # What a build does not read stays out. A crate's `tests/`, `benches/`
    # and `examples/` are compiled by `cargo test` or `--all-targets`, never
    # by the build these gates share, and a module behind `#[cfg(test)]` is
    # no part of it either. Measured 2026-11-24: with each crate taken whole,
    # an edit to one integration test of `sce-build` selected 39 gates of a
    # landing, 9536 s by their declared costs, `cpp-suite-wasm` (3353 s) among
    # them. A module named by `#[path]` and a file named by an `include_str!`
    # broken over lines are what the walk has to keep finding.
    for want in ("backends/rust/runtime/generated/mod.rs",
                 "backends/swift/forge-runtime/Sources/SceForgeRuntime/Codec.swift"):
        if not any(glob_to_regex(g).match(want) for g in main_tree):
            failures.append(
                f"builds: `main-tree` does not hold {want!r}, which the crate "
                f"compiles in by path; the module walk no longer finds it")
    for unread in ("sce-build/tests/gate_registry_contract.rs",
                   "sce-build/examples/gen_any.rs",
                   "sce-build/tests/common/executable.rs",
                   "tests/forge/expected/views/codec_tlv_entry.rs"):
        if any(glob_to_regex(g).match(unread) for g in main_tree):
            failures.append(
                f"builds: `main-tree` holds {unread!r}, which only a test "
                f"build compiles, so editing it selects every gate that builds "
                f"the tree")
    # A specification a proof includes by a `#[path]` under `cfg(verus_only)`
    # is read by Verus alone: no build compiles it, so an edit of it selects
    # the proofs gate (its `extra`) and no gate that builds the runtime.
    for name in BUILT_INPUTS:
        held = [g for g in built_inputs(repo_root, name)
                if glob_to_regex(g).match("backends/rust/formal-spec/compare.rs")]
        if held:
            failures.append(
                f"builds: `{name}` holds {held}, which only Verus reads "
                f"(a module under #[cfg(verus_only)]); the module walk "
                f"compiles what no build compiles")
    # Every build script a shared build runs is read: `sce-build`'s by the
    # generator witness, and any by what its own text names ("What a build
    # script reads" in trigger_globs.py). One that cannot be read would make
    # each of these builds' triggers the whole tree.
    for name, (_, crates, _) in BUILT_INPUTS.items():
        for crate in crates:
            closure, pending = [], [crate]
            while pending:
                c = pending.pop()
                if c not in closure:
                    closure.append(c)
                    pending.extend(cargo_path_deps(repo_root, c))
            for c in closure:
                script, _ = cargo_build_targets(repo_root, c)
                if script and "**" in build_script_reads(repo_root, c)[0]:
                    failures.append(
                        f"builds: {c} has a build script ({script}) and "
                        f"`{name}` compiles it, and what the script reads "
                        f"cannot be derived from its text, so the build is read "
                        f"as reading the whole tree")

    # what-a-build-reads-without-selecting-it. Read off the manifests, as the
    # trigger half is, and held to what `bx --checks prepush --learn forge-c11`
    # read (2026-11-24): a member that is not compiled is looked at for its
    # target roots and listed for its tests, a build script named by
    # `[package] build` is not looked for, one left to discovery is, and the
    # generator crate, whose build script the build runs, is read whole. None
    # of it selects: the triggers of the gate that builds the generator hold
    # none of it, its key holds all of it.
    cases += 1
    generator_reads = built_reads(repo_root, "sce-codegen")
    for want in ("sce-build/**", "sce-revision/src/lib.rs", "sce-specs/src/bin/",
                 "sce-specs/tests/", "backends/rust/scenarios/build.rs",
                 "backends/rust/runtime/tests/", "tests/server/src/bin/"):
        if want not in generator_reads:
            failures.append(
                f"build-reads: what a build of the generator reads beside what "
                f"it compiles does not hold {want!r}, which cargo reads to load "
                f"the workspace or to run the crate's build script")
    for unread in ("backends/rust/deploy-conformance/build.rs",
                   "sce-revision/tests/the_cases_the_python_gives.rs"):
        if any(glob_to_regex(g).match(unread) for g in generator_reads
               if not g.endswith("/")):
            failures.append(
                f"build-reads: what a build of the generator reads holds "
                f"{unread!r}, which cargo neither looks for nor compiles there")
    if built_reads(repo_root, "forge-runtime-rust"):
        failures.append(
            f"build-reads: the forge runtime built from a crate of a gate's own "
            f"reads {built_reads(repo_root, 'forge-runtime-rust')} beside what it "
            f"compiles, and `bx --checks prepush --learn codec-clippy` read "
            f"nothing there")
    building_triggers = [glob_to_regex(g)
                         for g in gate_triggers(repo_root)["codegen-build"]]
    for read in ("sce-revision/src/lib.rs", "sce-build/tests/common/executable.rs"):
        if any(p.match(read) for p in building_triggers):
            failures.append(
                f"build-reads: `codegen-build` is selected by {read!r}, which "
                f"its build reads and does not compile")
    if GATES["codegen-build"].get("inputs") == INPUTS_ARE_TRIGGERS:
        building_key = gate_inputs(
            "codegen-build",
            triggers=gate_triggers(repo_root, ["codegen-build"]),
            reads=gate_reads(repo_root, ["codegen-build"]))
        for read in generator_reads:
            if read not in building_key:
                failures.append(
                    f"build-reads: `codegen-build` is keyed on its triggers and "
                    f"its key does not hold {read!r}, which its build reads")

    # a-workflow-that-follows-the-generator-holds-its-build. A workflow that
    # starts for every source of the generator (`sce-build/src/**`) but not for
    # the rest of what cargo reads to build it (its manifest, its build script,
    # the trees the script digests, the files its sources include) runs the
    # lane for some changes to the generator and not others. Measured
    # 2026-11-24: three lanes named `sce-build/src/**` and none of the build
    # script or `kind-examples/`. Compared over tracked files of the crate.
    cases += 1
    built_pats = [glob_to_regex(g) for g in built_inputs(repo_root, "sce-codegen")]
    in_crate = [p for p in tracked_paths(repo_root, "sce-build")
                if any(b.match(p) for b in built_pats)]
    following = 0
    for wf in sorted((repo_root / ".github" / "workflows").glob("*.yml")):
        wf_globs = workflow_paths(repo_root, wf.name)
        if "sce-build/src/**" not in wf_globs or "sce-build/**" in wf_globs:
            continue
        following += 1
        wf_pats = [glob_to_regex(g) for g in wf_globs]
        missing = [p for p in in_crate if not any(x.match(p) for x in wf_pats)]
        if missing:
            failures.append(
                f"builds: {wf.name} starts for every source of the generator "
                f"(sce-build/src/**) but not for {missing[0]!r}"
                f"{f' and {len(missing) - 1} more' if len(missing) > 1 else ''}, "
                f"which a build of it reads; name what `sce-codegen` reads of "
                f"the crate")
    if following < 10:
        failures.append(
            f"builds: {following} workflow(s) were found following the "
            f"generator's sources, and sixteen did when this case was written; "
            f"the case no longer reads them")

    # A measured peak names a gate that exists, so the note beside it cannot
    # outlive the gate it was read off.
    cases += 1
    for slug in sorted(set(PEAK_MEASURED) - set(GATES)):
        failures.append(f"verdict: PEAK_MEASURED names {slug}, which is no gate")

    # every-unit-names-the-packages-its-gates-need. A gate's `packages` is
    # absent or a non-empty list of distinct package names, and each name is in
    # the code of the gate's script or of a script it runs, which is what runs
    # the package's program: a name neither mentions any longer would keep the
    # unit off machines for nothing. A gate in an image names none: its script
    # runs the image's programs, and its unit asks the machine for docker alone.
    cases += 1
    read_gates = 0
    for slug, spec in sorted(GATES.items()):
        if spec.get("container"):
            read_gates += 1
            if "packages" in spec:
                failures.append(
                    f"packages: {slug} runs in the image {spec['container']} "
                    f"builds and asks the machine for the package(s) "
                    f"{spec['packages']!r}; the image holds what its script "
                    f"runs, so its unit asks for {CONTAINER_NEED!r} alone")
            continue
        if "packages" not in spec:
            continue
        read_gates += 1
        packages = spec["packages"]
        if not isinstance(packages, list) or not packages \
                or len(set(packages)) != len(packages) \
                or any(not isinstance(p, str) or not PACKAGE_NAME.match(p)
                       for p in packages):
            failures.append(
                f"packages: {slug} declares packages={packages!r}; it is a "
                f"non-empty list of distinct package names, or absent for none")
            continue
        script = gate_script(repo_root, slug)
        code = script_code(script) if script.is_file() else ""
        run = set().union(*script_read_paths(code, set(tracked_paths(
            repo_root, "scripts/*.sh", "scripts/**/*.sh"))))
        code += "\n".join(script_code(repo_root / path) for path in sorted(run))
        for package in packages:
            if package not in code:
                failures.append(
                    f"packages: {slug} requires the package {package}, which "
                    f"neither scripts/gates/{slug}.sh nor a script it runs "
                    f"names in its code, so the requirement keeps its unit "
                    f"off machines for nothing")
    if read_gates == 0:
        failures.append(
            "packages: no gate declares a package and none runs in an image, "
            "so the check above read nothing")

    # a-verdict-that-reads-head-carries-it. A gate script that hands git the
    # name HEAD (`--rev HEAD`, `git worktree add … HEAD`, `git show HEAD:…`)
    # reads a commit the key does not hold, so a gate whose pass is kept has
    # to declare it and let the plan carry HEAD's id. Derived from the code
    # lines of each script, so a new reader cannot join without the
    # declaration. What a script cannot show (a Rust target that asks git
    # about HEAD's history) is declared by hand, beside the gate.
    cases += 1
    head_reader = re.compile(r"(\bgit\b.*\bHEAD\b|--rev\s+HEAD\b)")
    readers_seen = 0
    for slug, spec in sorted(GATES.items()):
        script = gate_script(repo_root, slug)
        if not script.is_file():
            continue
        if not any(head_reader.search(line)
                   for line in script_code(script).splitlines()):
            continue
        readers_seen += 1
        if spec.get("cache") is True and "HEAD" not in spec.get("commits", []):
            failures.append(
                f"commits: scripts/gates/{slug}.sh hands git HEAD, and the gate "
                f"keeps its pass without declaring commits=['HEAD']; the pass "
                f"would be reused for a commit it never read")
    if readers_seen == 0:
        failures.append(
            "commits: no gate script hands git HEAD, so the scan above read "
            "nothing; `regen-reproduces` does")

    # a-verdict-that-reads-the-change-set-carries-it. A gate script that
    # reads `SCE_GATE_CHANGED_FILE` does its work per changed path, and one
    # that reads `SCE_GATE_CHANGE_RANGES` per commit of the ranges; a unit
    # is a build machine's checkout whose refs say nothing about the push, so
    # the plan has to carry the push's ranges to it. Unlike HEAD this holds
    # whether or not the pass is kept: without the ranges the gate answers for
    # an unknown set. Derived from the code lines of each script, in both
    # directions, so a declaration cannot outlive its reader either.
    cases += 1
    change_reader = re.compile(r"\bSCE_GATE_CHANGE(?:D_FILE|_RANGES)\b")
    readers_seen = 0
    for slug, spec in sorted(GATES.items()):
        script = gate_script(repo_root, slug)
        reads = script.is_file() and any(
            change_reader.search(line)
            for line in gate_script_code(script).splitlines())
        declared = "CHANGES" in spec.get("commits", [])
        readers_seen += reads
        if reads and not declared:
            failures.append(
                f"commits: scripts/gates/{slug}.sh reads the change set "
                f"(SCE_GATE_CHANGED_FILE or SCE_GATE_CHANGE_RANGES) "
                f"and the gate does not declare commits=['CHANGES']; a "
                f"landing's unit of it would be handed no change set")
        if declared and not reads:
            failures.append(
                f"commits: {slug} declares commits=['CHANGES'] and "
                f"scripts/gates/{slug}.sh never reads SCE_GATE_CHANGED_FILE "
                f"or SCE_GATE_CHANGE_RANGES")
    if readers_seen == 0:
        failures.append(
            "commits: no gate script reads the change set, so the scan above "
            "read nothing; `mutation-rounds` and `formal-isolation` do")

    # a-narrowed-gate-reads-no-commit. bx runs a unit with input patterns in a
    # repository of one commit that holds them (bx RFC 0026). That commit is
    # not HEAD and carries no change set, so a gate that reads either would
    # be refused by the runner (`--at`) or handed an empty set there. Such a
    # gate keeps the whole tree until it is split into a part that reads the
    # tree and a part that reads the commits (ADR 0120, D2).
    cases += 1
    for slug, spec in sorted(GATES.items()):
        if spec.get("inputs") is not None and spec.get("commits"):
            failures.append(
                f"narrowed: {slug} declares input patterns and reads "
                f"{spec['commits']}; the copy bx runs a narrowed unit in has "
                f"one commit, which is neither HEAD nor the change set")

    # Each gate's triggers and what its builds read without selecting it, as
    # the checks below key a gate on them.
    triggers_of_inputs = gate_triggers(repo_root)
    reads_of_inputs = gate_reads(repo_root)

    # every-library-the-runner-sources-is-a-runner-input. A narrowed unit's copy
    # holds its inputs alone, so a library `scripts/gate` or the gate library
    # sources that `RUNNER_INPUTS` does not name is missing there, and a change
    # to it moves no narrowed key. Read off the `source` lines themselves.
    cases += 1
    sourced = set()
    for runner in ("scripts/gate", "scripts/gates/lib.sh"):
        try:
            text = (repo_root / runner).read_text(encoding="utf-8")
        except OSError:
            failures.append(f"runner-inputs: {runner} could not be read")
            continue
        sourced |= set(SOURCED_LIBRARY.findall(text))
    if len(sourced) < 5:
        failures.append(f"runner-inputs: the runner and the gate library source "
                        f"{sorted(sourced)}; the reader found too few to be reading")
    for lib in sorted(sourced - set(RUNNER_INPUTS)):
        failures.append(f"runner-inputs: {lib} is sourced by the runner or the gate "
                        f"library and RUNNER_INPUTS does not name it")

    # the-runner-shows-the-self-test-run-that-failed. scripts/gate runs this
    # self-test once and, when it fails, prints what that run said
    # (`runner_self_test_failures`). The runner ran it quietly and, on a
    # failure, ran it again to show why: twice on hosted runners on 2026-12-19
    # the second run printed "247 cases OK" under the refusal, and what failed
    # the first was lost. A fixture shows each refusal, and the shape the
    # runner writes passes.
    cases += 1
    failures.extend(f"runner-self-test: {f}" for f in runner_self_test_failures(
        script_code(repo_root / "scripts" / "gate")))
    for label, text, refused in (
            ("one run whose output is kept and shown on a failure",
             'if ! said="$(python3 "$REGISTRY" --self-test 2>&1)"; then\n'
             '    printf \'%s\\n\' "$said" >&2\n    exit 1\nfi', False),
            ("a quiet run and a loud one to explain it",
             'if ! python3 "$REGISTRY" --self-test >/dev/null 2>&1; then\n'
             '    python3 "$REGISTRY" --self-test >&2 || true\n    exit 1\nfi', True),
            ("one run whose output is thrown away",
             'python3 "$REGISTRY" --self-test >/dev/null 2>&1 || exit 1', True),
            ("no run", 'python3 "$REGISTRY" --list', True)):
        got = runner_self_test_failures(text)
        if bool(got) != refused:
            failures.append(f"runner-self-test: the fixture {label} was "
                            f"{'taken' if not got else f'refused: {got}'}")

    # a-gate-a-macos-host-runs-reads-as-bash-3.2. A gate whose platform is a
    # macOS host runs its script on a hosted macOS runner, whose bash is 3.2
    # and to which a workflow adds no package (docs/adr/0145). The script, the
    # gate library and every file they source write nothing bash 3.2 lacks
    # (`BASH_AFTER_3_2`): `tls-targets` ended every run with
    # "declare: -A: invalid option" at the library's map of configured trees,
    # before it built anything. A fixture shows each refusal, and what the
    # library writes in its place passes.
    cases += 1
    for label, text, want in (
            ("an associative array", "declare -A trees=()", 1),
            ("an associative local", "    local -A seen=()", 1),
            ("mapfile", "mapfile -t names < list", 1),
            ("readarray", "readarray -d '' words < <(cmd)", 1),
            ("a lowered case", 'name="${name,,}"', 1),
            ("a raised case", 'echo "${name^}"', 1),
            ("a pipe of stderr", "cmd |& tee log", 1),
            ("an appending redirect of both", "cmd &>> log", 1),
            ("a falling case", "    a) x ;;&", 1),
            ("a nameref", "    local -n ref=$1", 1),
            ("a global declare", "declare -g count=0", 1),
            ("a test of a set variable", '[[ -v name ]] && echo "$name"', 1),
            ("a negative subscript", 'echo "${words[-1]}"', 1),
            ("a quoted transformation", 'echo "${name@Q}"', 1),
            ("wait for any", "wait -n", 1),
            ("an indexed array and its count", "dirs=()\n(( ${#dirs[@]} > 1 ))", 0),
            ("an array that may be empty", 'cmd ${opts[@]+"${opts[@]}"}', 0),
            ("a read of NUL-ended words",
             "while IFS= read -r -d '' word; do\n    words+=(\"$word\")\ndone", 0),
            ("a default with a comma", 'echo "${list:-a,b}"', 0),
            ("a substitution of commas", 'echo "${list//,/ }"', 0),
            ("a comment that names one", "# mapfile is bash 4.0", 0)):
        got = bash_after_3_2("fixture.sh", text)
        if len(got) != want:
            failures.append(f"bash-3.2: the fixture {label} gave {len(got)} "
                            f"refusal(s), not {want}: {got!r}")
    macos_gates = sorted(slug for slug, spec in GATES.items()
                         if "macos" in str(spec.get("platform") or ""))
    if not macos_gates:
        failures.append("bash-3.2: no gate's platform is a macOS host, so the "
                        "check below read nothing; `tls-targets` is one")
    for slug in macos_gates:
        files = shell_files_sourced(repo_root, gate_script(repo_root, slug))
        if gate_script(repo_root, slug) not in files:
            failures.append(f"bash-3.2: {slug} runs on a macOS host and "
                            f"scripts/gates/{slug}.sh is not there to read")
        for path in files:
            failures.extend(
                f"bash-3.2: {slug} runs on a macOS host, whose bash is 3.2: {found}"
                for found in bash_after_3_2(str(path.relative_to(repo_root)),
                                            path.read_text(encoding="utf-8")))

    # a-unit-in-an-image-is-keyed-on-what-checks-its-image. The image a
    # unit's gate runs in is the one at the address its context's digest
    # names, checked with `GATE_IMAGE_INPUTS`, so a unit whose key is narrowed
    # holds the context and both of those: an edit of the context is a new
    # address and a new key, and a kept verdict is never handed to a run that
    # checks its image another way. Measured in the judgment of landing item
    # 828: two judgments of `embed-manifest-failfast`, one of them over a
    # later commit, shared one key while the image each would run in was
    # whatever its machine's build of the package archive gave.
    cases += 1
    boxed = plan_units({"boxed"}, rust="1.0.0", table={"boxed": {
        "cost_s": 1, "cache": True, "inputs": ["docs/**"], "commits": [],
        "peak_gb": 1, "parallelism": 1, "container": "images/fam/Containerfile",
        "needs": [CONTAINER_NEED]}})[0]
    if not {"images/fam/**", *GATE_IMAGE_INPUTS} <= set(boxed.get("inputs") or []):
        failures.append(
            f"image-key: a gate in the image of images/fam was planned as "
            f"{boxed}; its key does not hold the context and {GATE_IMAGE_INPUTS}")
    if boxed.get("mem_gb") != float(IMAGE_BUILD_PEAK_GB):
        failures.append(
            f"image-key: a gate of 1 GiB in the image of images/fam asks for "
            f"{boxed.get('mem_gb')} GiB, not the {IMAGE_BUILD_PEAK_GB} a build of its "
            f"image where it is judged takes")
    keyed_in_image = 0
    for slug, spec in sorted(GATES.items()):
        containerfile = spec.get("container")
        if not isinstance(containerfile, str):
            continue
        closure = {slug} | transitive_deps(slug)
        try:
            narrowed = unit_inputs(closure, GATES, triggers_of_inputs,
                                   reads_of_inputs)
        except ValueError:
            continue
        if narrowed is None:
            continue
        keyed_in_image += 1
        wanted = {trigger_globs.image_context(containerfile), *GATE_IMAGE_INPUTS}
        if not wanted <= set(narrowed):
            failures.append(
                f"image-key: the unit of {slug} is keyed on {narrowed}, which "
                f"holds not all of {sorted(wanted)}")
    if keyed_in_image == 0:
        failures.append("image-key: no gate in an image has a narrowed key, so the "
                        "case read nothing; embed-manifest-failfast has one")

    # a-gate-run-reads-its-own-entries. What a unit's run reads of
    # tools/git-hooks/ is what its verdict rests on ("One file per gate" in
    # gate_table.py): the runner's questions open gate_table.py and the
    # entries of the gates the unit runs, list nothing, and stay inside the
    # inputs the plan gives the unit. Traced as the runner starts them, with
    # Python's audit hook (`unit_read_failures`).
    cases += 1
    failures.extend(f"a-gate-run-reads-its-own-entries: {f}"
                    for f in unit_read_failures(repo_root))

    # a-gate-that-runs-the-generator-is-keyed-on-the-schemas-a-run-reads. The
    # build script of the generator crate embeds the schemas a run validates a
    # document against, and a run in this checkout reads the files themselves,
    # the forge schema and whatever it imports. No source names the forge
    # schema by path, so no trigger held it, and `codegen-build` gave no
    # verdict in a copy of its inputs and ran again in the whole tree
    # (measured 2026-12-08 on the landing queue). Held here in four parts: the
    # list is read and is closed over what its schemas import; what every build
    # of the crate compiles holds it; every gate whose unit builds or runs the
    # generator is planned with it; and the check that says so refuses a table
    # that is not.
    cases += 1
    run_time_schemas = generator_run_time_schemas(repo_root)
    if "schemas/sce-forge.xsd" not in run_time_schemas:
        failures.append(
            f"generator-schemas: RUN_TIME_SCHEMAS of {GENERATOR_WITNESS} read "
            f"as {run_time_schemas}, without the forge schema a run validates "
            f"every document against; the constant is no longer read")
    tracked_schemas = set(tracked_paths(repo_root, *run_time_schemas)) \
        if run_time_schemas else set()
    for schema in run_time_schemas:
        if schema not in tracked_schemas:
            failures.append(
                f"generator-schemas: RUN_TIME_SCHEMAS of {GENERATOR_WITNESS} "
                f"names {schema!r}, which is no tracked file; a member written "
                f"as a constant the reader does not resolve reads this way")
        for imported in schema_imports(repo_root, schema):
            if imported not in run_time_schemas:
                failures.append(
                    f"generator-schemas: {schema} loads {imported} beside "
                    f"itself and RUN_TIME_SCHEMAS does not name it, so a run "
                    f"reads a file no key holds and the build embeds no copy "
                    f"of it")
    if not any(schema_imports(repo_root, s) for s in run_time_schemas):
        failures.append(
            "generator-schemas: no run-time schema was read loading another, "
            "and the forge schema imports the extension schema; the reader of "
            "`schemaLocation` reads nothing")
    built_generator = generator_builds(repo_root)
    if "sce-codegen" not in built_generator \
            or "forge-runtime-rust" in built_generator:
        failures.append(
            f"generator-schemas: the builds that compile the generator crate "
            f"read as {sorted(built_generator)}; `sce-codegen` is one and "
            f"`forge-runtime-rust` is not")
    for name in sorted(built_generator):
        held = [glob_to_regex(g) for g in built_inputs(repo_root, name)]
        for schema in run_time_schemas:
            if not any(p.match(schema) for p in held):
                failures.append(
                    f"generator-schemas: `{name}` compiles the generator "
                    f"crate, whose build script embeds {schema}, and what the "
                    f"build compiles (`built_inputs`) does not hold it, so its "
                    f"edit selects no gate that builds the generator")
    generator_gates = [s for s in sorted(GATES)
                       if runs_the_generator(repo_root, s, built=built_generator)]
    if "codegen-build" not in generator_gates or len(generator_gates) < 10:
        failures.append(
            f"generator-schemas: {len(generator_gates)} gate(s) were found "
            f"building or running the generator ({generator_gates}); "
            f"`codegen-build` and every gate that depends on it do, so the "
            f"scan reads nothing")
    failures.extend(
        f"generator-schemas: {f}" for f in generator_schema_failures(
            repo_root, triggers=triggers_of_inputs, reads=reads_of_inputs))
    # The check itself, over a table of its own: a gate keyed on what a build
    # of the generator reads passes, as does the gate that runs it; with every
    # pattern that holds a schema taken out of that key both are refused, each
    # for each schema; and a gate keyed on the whole tree, or one that neither
    # builds nor runs the generator, is never asked.
    generator_fixture = {
        "fixture-builds": {"builds": ["sce-codegen"],
                           "inputs": INPUTS_ARE_TRIGGERS},
        "fixture-runs": {"deps": ["fixture-builds"], "inputs": ["docs/**"]},
        "fixture-whole": {"builds": ["sce-codegen"], "inputs": None},
        "fixture-elsewhere": {"inputs": ["docs/**"]},
    }

    def without_schemas(globs):
        return [g for g in globs
                if not any(glob_to_regex(g).match(s) for s in run_time_schemas)]

    compiled = built_inputs(repo_root, "sce-codegen")
    beside = built_reads(repo_root, "sce-codegen")
    refused = generator_schema_failures(
        repo_root, generator_fixture, triggers={"fixture-builds": compiled},
        reads={"fixture-builds": beside})
    if refused:
        failures.append(
            f"generator-schemas: a gate keyed on what a build of the generator "
            f"reads, and one that runs it, were refused: {refused}")
    refused = generator_schema_failures(
        repo_root, generator_fixture,
        triggers={"fixture-builds": without_schemas(compiled)},
        reads={"fixture-builds": without_schemas(beside)})
    for slug in ("fixture-builds", "fixture-runs"):
        for schema in run_time_schemas:
            if not any(f"a unit of {slug} " in f and f"reads {schema}," in f
                       for f in refused):
                failures.append(
                    f"generator-schemas: `{slug}` was planned with no pattern "
                    f"for {schema} and the check did not refuse it: {refused}")
    for slug in ("fixture-whole", "fixture-elsewhere"):
        if any(f"a unit of {slug} " in f for f in refused):
            failures.append(
                f"generator-schemas: `{slug}` reads the whole tree or runs no "
                f"generator, and the check refused it: {refused}")

    # the-schemas-compiled-into-the-generator-select-alike. Each schema the
    # build script embeds is an input of the generator in the one way the
    # others are, so an edit of any one of them reaches the gates an edit of
    # any other reaches, and leaves the same ones to no lane. The extension
    # schema reached every gate that builds the generator while the forge
    # schema reached none of them by their own trigger (until 2026-12-08),
    # because a source happens to name the first by path as well. A gate that
    # names a build of the generator crate is reached by each of them through
    # its own trigger, which is what keeps "alike" from meaning "by no gate".
    cases += 1
    reached_by = {schema: matched(repo_root, [schema])[0]
                  for schema in run_time_schemas}
    unowed_by = {schema: ci_unowed(repo_root, [schema])
                 for schema in run_time_schemas}
    for schema in run_time_schemas[1:]:
        first = run_time_schemas[0]
        if reached_by[schema] != reached_by[first]:
            failures.append(
                f"generator-schemas-select-alike: an edit of {schema} reaches "
                f"{sorted(reached_by[schema] - reached_by[first])} and an edit "
                f"of {first} does not, which reaches "
                f"{sorted(reached_by[first] - reached_by[schema])} alone; both "
                f"are compiled into the generator")
        if unowed_by[schema] != unowed_by[first]:
            failures.append(
                f"generator-schemas-select-alike: an edit of {schema} leaves "
                f"{unowed_by[schema]} to neither a push nor a lane, and an "
                f"edit of {first} leaves {unowed_by[first]}")
    builders = [slug for slug, spec in sorted(GATES.items())
                if any(b in built_generator for b in spec.get("builds") or [])]
    if "codegen-build" not in builders:
        failures.append(
            f"generator-schemas-select-alike: the gates that name a build of "
            f"the generator crate read as {builders}, without `codegen-build`")
    for slug in builders:
        own = [glob_to_regex(g) for g in triggers_of_inputs[slug]]
        for schema in run_time_schemas:
            if not any(p.match(schema) for p in own):
                failures.append(
                    f"generator-schemas-select-alike: {slug} builds the "
                    f"generator, which {schema} is compiled into, and its "
                    f"trigger does not hold the schema")

    # an-action-that-builds-the-generator-reads-what-it-compiles-in. bx keys an
    # action's result on its inputs, and an action of bx.toml that builds or
    # runs the generator compiles in every member of the generator witness, so
    # its inputs hold each (`generator_action_input_failures`; "What an action
    # that builds the generator reads" above). Held over bx.toml, after the
    # reader is shown to find the actions that build it and none other, and
    # then over a table of its own: actions that name every member pass, one
    # without a member is refused for that member alone, an action that builds
    # nothing is never asked, and a bootstrap no action writes is refused.
    cases += 1
    action_tables = bx_action_tables(repo_root)
    every_tracked = set(tracked_paths(repo_root))
    packages = cargo_package_dirs(repo_root)
    building = sorted(name for name, table in action_tables.items()
                      if builds_the_generator(repo_root, table["run"],
                                              every_tracked, packages))
    for name in ["regen-trees", "regen-forge-goldens", "capture-cbor-pin",
                 "regen-mesh-https-corpora", GENERATOR_PRODUCT] + sorted(
            name for name, table in action_tables.items()
            if table["run"].startswith("scripts/regen_all_committed_trees.sh ")):
        if name not in building:
            failures.append(
                f"generator-action-inputs: [actions.{name}] runs "
                f"scripts/regen_all_committed_trees.sh or capture_cbor_pin.sh, "
                f"which build the generator, or tests of a package whose build "
                f"script links it, and was not read as building it "
                f"(read as building it: {building})")
    for name in ("conformance-cases",):
        if name in building:
            failures.append(
                f"generator-action-inputs: [actions.{name}] builds no generator "
                f"and was read as building it")
    failures.extend(f"generator-action-inputs: {f}"
                    for f in generator_action_input_failures(repo_root, action_tables))
    whole = [g for g in generator_witness_globs(repo_root)
             if g not in GENERATOR_BOOTSTRAP]
    writer = next(iter(GENERATOR_BOOTSTRAP.values()))
    action_fixture = {
        "fixture-script": {"run": "scripts/regen_all_committed_trees.sh x",
                           "inputs": list(whole), "outputs": ["fixture/a/**"]},
        "fixture-cargo": {"run": "cargo test -p sce-build --test x",
                          "inputs": list(whole), "outputs": ["fixture/b/**"]},
        "fixture-elsewhere": {"run": "python3 tests/forge/conformance/gen_cases.py",
                              "inputs": [], "outputs": ["fixture/c/**"]},
        writer: {"run": "true", "inputs": [],
                 "outputs": list(GENERATOR_BOOTSTRAP)},
    }
    refused = generator_action_input_failures(repo_root, action_fixture)
    if refused:
        failures.append(
            f"generator-action-inputs: actions that name every member of the "
            f"generator witness were refused: {refused}")
    action_fixture["fixture-script"]["inputs"].remove("docs/formal/Map.tla")
    action_fixture["fixture-cargo"]["inputs"].remove("stdlib/**")
    refused = generator_action_input_failures(repo_root, action_fixture)
    expected_refusals = (("fixture-script", "docs/formal/Map.tla"),
                         ("fixture-cargo", "stdlib/**"))
    for name, member in expected_refusals:
        if not any(f.startswith(f"[actions.{name}] ") and f" {member} (" in f
                   for f in refused):
            failures.append(
                f"generator-action-inputs: [actions.{name}] builds the "
                f"generator and its inputs leave out {member}, and the check "
                f"did not refuse it: {refused}")
    if len(refused) != len(expected_refusals):
        failures.append(
            f"generator-action-inputs: two members were left out of two "
            f"actions and the check refused {len(refused)} time(s): {refused}")
    del action_fixture[writer]
    refused = generator_action_input_failures(repo_root, action_fixture)
    if not any(f.startswith("GENERATOR_BOOTSTRAP ") for f in refused):
        failures.append(
            f"generator-action-inputs: the bootstrap's action writes nothing "
            f"in the table and the exemption was not refused: {refused}")

    # an-entry-is-data. An entry is read, never run: literals and the names of
    # `ENTRY_NAMES` are its values, and anything else is refused, so an
    # entry can neither execute code in the runner nor name what
    # gate_table.py does not define. Every file in the entries' directory is
    # an entry, named by its gate's slug.
    cases += 1
    good = gate_table.parse_entry(
        '{\n    # a reason\n    "parallelism": PARALLELISM_SCRIPT,\n'
        '    "cost_s": -1.5, "inputs": INPUTS_ARE_TRIGGERS,\n'
        '    "deps": ["a", "b"], "summary": "x" "y",\n}\n', "fixture")
    if good != {"parallelism": gate_table.PARALLELISM_SCRIPT, "cost_s": -1.5,
                "inputs": INPUTS_ARE_TRIGGERS, "deps": ["a", "b"],
                "summary": "xy"}:
        failures.append(f"an-entry-is-data: the fixture read as {good}")
    for text in ('{"inputs": open("x")}', '{"x": __import__("os")}',
                 '{"x": [i for i in ()]}', '["not", "a", "dict"]',
                 '{"x": UNDEFINED}', '{1: 2}', '{"x": 1 + 2}', '{**{}}'):
        try:
            gate_table.parse_entry(text, "fixture")
            failures.append(f"an-entry-is-data: {text!r} was read as an entry")
        except gate_table.EntryError:
            pass
    for path in sorted(gate_table.ENTRIES.iterdir()):
        if path.suffix != ".py" or not gate_table.SLUG.match(path.stem):
            failures.append(f"an-entry-is-data: {path.name} in the entries' "
                            f"directory names no gate, so nothing reads it")

    # a-gate-keyed-on-its-triggers-is-narrowed-by-them. A gate whose key is its
    # trigger globs (`INPUTS_ARE_TRIGGERS`) gains nothing when a glob is the
    # whole tree, and its unit would claim a narrowed key while bx keys it on
    # every file; such a gate says `None` instead, which is what it is.
    cases += 1
    for slug, spec in sorted(GATES.items()):
        if spec.get("inputs") != INPUTS_ARE_TRIGGERS:
            continue
        whole = [g for g in triggers_of_inputs[slug] if glob_to_regex(g).match(
            "a-path-no-glob-names/at/any/depth.txt")]
        if whole:
            failures.append(
                f"narrowed: {slug} is keyed on its triggers and {whole} names "
                f"every path; declare `inputs: None`")

    # a-narrowed-gate's-inputs-cover-what-its-script-searches. A gate that
    # asks git which files to judge sees, in the copy bx runs a narrowed unit
    # in, the inputs alone: a tracked path its pathspec names and its inputs
    # leave out is a file the checkout's run reads and the copy's run passes
    # over, and no trace shows git reading its index. `http-endpoint-ssot`
    # kept the whole tree for that reason, so a change to a document or a
    # fixture ended its kept pass, and ran it again, on every landing. Its key
    # is derived from its script now (`searched_by`, `INPUTS_ARE_READS`),
    # and what is held here is not that derivation read back: git is asked
    # which tracked paths each pathspec names (`searched_outside`), and each
    # is held to the inputs the plan gives the unit. Held of every gate
    # planned with inputs, whatever its key is derived from, so a search added
    # to a gate keyed on a list or on its triggers is refused the same way.
    cases += 1
    failures.extend(f"searched: {f}" for f in script_read_failures(
        repo_root, None, triggers_of_inputs, reads_of_inputs))

    # The readers that case rests on, each on a text of its own, so that one
    # that stopped reading cannot pass the case above by finding no search.
    cases += 1
    search_probe = ("# git grep -l x -- '*.md'\n"
                    "mapfile -t FOUND < <(git grep -lF \"$WHAT\" -- \\\n"
                    "    '*.sh' 'CMakeLists.txt' \\\n"
                    "    '**/CMakeLists.txt' 2>/dev/null || true)\n")
    read = searched_pathspecs_in(search_probe)
    if read != [["*.sh", "CMakeLists.txt", "**/CMakeLists.txt"]]:
        failures.append(f"searched: the reader of a search answered {read} for "
                        f"a search of three pathspecs over two lines")
    if searched_pathspecs_in("grep -rn x scripts\ngit status --short\n") != []:
        failures.append("searched: a script that searches nothing was not "
                        "read as searching nothing")
    for unread in ('git grep -l x -- "$DIR"\n',
                   "git grep -l x -- backends\n",
                   "git grep -l x\n",
                   "git grep -l x -- '*.c' \"$MORE\"\n",
                   "git grep --untracked -l x -- '*.c'\n",
                   "git -C \"$WT\" grep -l x -- '*.c'\n"):
        if searched_pathspecs_in(unread) is not None:
            failures.append(
                f"searched: {unread!r} was read as a search whose pathspecs "
                f"are known; a key derived from it could leave out a file the "
                f"search opens")
    for pathspec, want in (
            ("*.c", "**/*.c"),
            ("**/CMakeLists.txt", "**/CMakeLists.txt"),
            ("tools/git-hooks/gate_table.py", "tools/git-hooks/gate_table.py"),
            ("tools/git-hooks", "tools/git-hooks/**"),
            ("tools/git-hooks/", "tools/git-hooks/**"),
            ("a/*.c", None), ("*", None), ("**", None), ("*.c*", None),
            ("src*.c", None), ("?.c", None), ("[ab].c", None),
            (":(glob)**/x", None), (":!docs", None), ("../x", None),
            ("/etc", None), ("", None)):
        got = pathspec_pattern(repo_root, pathspec)
        if got != want:
            failures.append(f"searched: the pathspec {pathspec!r} was read as "
                            f"the input pattern {got!r}, not {want!r}")
    named_probe = named_files_in(
        '# docs/a.md\nsource "$ROOT/scripts/x.sh"\nOWNER="tests/o.h"\n'
        'PAIRS=("src/m.kt|val p = \\"")\n'
        'fail "see docs/b.md, not /usr/bin/awk or docs/"\n',
        {"docs/a.md", "docs/b.md", "scripts/x.sh", "tests/o.h", "src/m.kt"})
    if named_probe != ["scripts/x.sh", "tests/o.h", "src/m.kt", "docs/b.md"]:
        failures.append(f"searched: the reader of the files a script names "
                        f"answered {named_probe}")

    # The same search held to three sets of inputs over this tree: the ones
    # its pathspecs translate to leave nothing out, a set without a pattern
    # for the scripts outside `scripts/` leaves those out and nothing else,
    # and a listing gives no file. A search that cannot be read has no answer.
    cases += 1
    held = searched_outside(repo_root, ["**/*.sh", "**/CMakeLists.txt"],
                            search_probe)
    if held != []:
        failures.append(f"searched: the inputs a search's own pathspecs "
                        f"translate to leave out {held[:3]}")
    left = searched_outside(
        repo_root, ["scripts/**", "**/CMakeLists.txt", "tools/"], search_probe)
    if not left or any(not p.endswith(".sh") or p.startswith("scripts/")
                       for p in left):
        failures.append(
            f"searched: inputs that hold the shell scripts of `scripts/` "
            f"alone were answered with {(left or [])[:3]}, not with the "
            f"scripts outside it")
    if searched_outside(repo_root, ["**"], 'git grep -l x -- "$DIR"\n') is not None:
        failures.append("searched: a search with a variable for a pathspec "
                        "was held to inputs as if it were read")

    # A key on a gate's reads (`INPUTS_ARE_READS`): what is derived and its
    # listings, without its triggers; the whole tree when the derivation is
    # unreadable or empty, for a gate keyed on its triggers too; refused
    # when no reads are given. And an entry that says so without a script to
    # derive them from, or whose derivation failed, is refused by name.
    cases += 1
    keyed = {"r": {"inputs": INPUTS_ARE_READS, "lists": ["d/"]},
             "t": {"inputs": INPUTS_ARE_TRIGGERS}}
    wide = {"r": ["**"], "t": ["x"]}
    for slug, given, want in (("r", {"r": ["b", "a"]}, ["a", "b", "d/"]),
                              ("r", {"r": None}, None),
                              ("r", {"r": []}, None),
                              ("t", {"t": ["y"]}, ["x", "y"]),
                              ("t", {"t": None}, None)):
        got = gate_table.gate_inputs(slug, keyed, wide, given)
        if got != want:
            failures.append(f"keyed-on-reads: {slug} given the reads {given} "
                            f"is keyed on {got}, not {want}")
    for given in (None, {}):
        try:
            gate_table.gate_inputs("r", keyed, wide, given)
            failures.append(f"keyed-on-reads: a gate keyed on its reads was "
                            f"given {given} and keyed all the same")
        except ValueError:
            pass
    for table, given, want in (
            ({"r": {"inputs": INPUTS_ARE_READS}}, {"r": ["a"]},
             "names nothing they are derived from"),
            ({"r": {"inputs": INPUTS_ARE_READS,
                    "reads_declared_by": "no/such.py"}},
             {"r": None}, "could not be derived"),
            ({"r": {"inputs": INPUTS_ARE_READS, "searched_by": "no/such.sh"}},
             {"r": None}, "could not be derived"),
            ({"t": {"inputs": INPUTS_ARE_TRIGGERS, "searched_by": "no/such.sh"}},
             {"t": None}, "could not be derived")):
        said = script_read_failures(repo_root, table, wide, given)
        if len(said) != 1 or want not in said[0]:
            failures.append(f"keyed-on-reads: the entry {table} was answered "
                            f"with {said}, not one refusal saying {want!r}")
    # The live gates that name a script, each held to a key that lost every
    # pattern but one: the refusal names a path the search opens. Skipped by
    # a tree in which no gate names one, which the readers above still hold.
    for slug in sorted(s for s, spec in GATES.items() if spec.get("searched_by")):
        derived = searched_reads(repo_root, GATES[slug]["searched_by"])
        if not derived or reads_of_inputs[slug] is None or not set(derived) <= set(
                reads_of_inputs[slug]):
            failures.append(f"keyed-on-reads: {slug} names a script whose "
                            f"reads derive as {derived} and its reads are "
                            f"{reads_of_inputs[slug]}")
            continue
        said = script_read_failures(
            repo_root, {slug: GATES[slug]}, triggers_of_inputs,
            {**reads_of_inputs, slug: derived[:1]})
        if len(derived) > 1 and not any("can open" in f for f in said):
            failures.append(f"keyed-on-reads: {slug} keyed on {derived[:1]} "
                            f"alone of {len(derived)} patterns was refused "
                            f"with {said}")

    # a-narrowed-gate's-key-holds-what-its-cargo-commands-read. A gate that runs
    # cargo itself reads, beside the sources of what it builds, the clippy
    # configuration of a crate it lints and the files a test of the crate
    # compiles in or opens by its directory ("What a gate's cargo commands
    # read" in trigger_globs.py). `nostd-mcu`, keyed on its triggers, read
    # `clippy.toml` and `tests/send_target/session_target_cases.json`, which
    # no trigger named, so the landing of 2026-12-17 kept none of its passes.
    # Held of every gate planned with inputs (`cargo_read_failures`), and the
    # two files that landing named are held by name as well, so a derivation
    # that stopped finding them cannot pass this by finding less.
    #
    # Beside those, cargo loads the whole workspace for each command, which
    # `forge-goldens` was planned without: bx named five paths of it, and
    # every landing ran the unit twice and kept neither pass (measured
    # 2026-12-24). The five are held by name below, each as the pattern that
    # gives it: a directory bx says was looked up is given by its own listing.
    cases += 1
    failures.extend(f"cargo-reads: {f}" for f in cargo_read_failures(
        repo_root, None, triggers_of_inputs, reads_of_inputs))
    nostd_inputs = unit_inputs({"nostd-mcu"} | transitive_deps("nostd-mcu"),
                               None, triggers_of_inputs, reads_of_inputs)
    if nostd_inputs is None:
        failures.append("cargo-reads: the unit of nostd-mcu is keyed on the "
                        "whole tree, and its entry keys it on its triggers")
    else:
        nostd_files = [glob_to_regex(p) for p in nostd_inputs
                       if not p.endswith("/")]
        for path in ("clippy.toml",
                     "tests/send_target/session_target_cases.json"):
            if not any(r.match(path) for r in nostd_files):
                failures.append(
                    f"cargo-reads: the unit of nostd-mcu is not keyed on "
                    f"{path}, which its clippy of a crate or a test of the "
                    f"runtime reads")
    # What bx named of the unit of `forge-goldens`: its key gives each and its
    # trigger none, and of a directory cargo only lists, the key gives the
    # names and none of the files, so an edit of a test there keeps the pass.
    cases += 1
    goldens_inputs = unit_inputs(
        {"forge-goldens"} | transitive_deps("forge-goldens"),
        None, triggers_of_inputs, reads_of_inputs) or []
    for read in ("backends/rust/runtime/tests/", "backends/rust/tests/build.rs",
                 "backends/rust/tests/src/bin/", "backends/rust/tests/src/lib.rs",
                 "backends/rust/tests/tests/", "tests/server/src/bin/"):
        if not any(pattern_gives(p, read) for p in goldens_inputs):
            failures.append(
                f"cargo-reads: the unit of forge-goldens is not keyed on "
                f"{read}, which cargo reads to load the workspace for its test")
        if any(pattern_gives(g, read) for g in triggers_of_inputs["forge-goldens"]):
            failures.append(
                f"cargo-reads: {read} selects forge-goldens, and cargo reads "
                f"it to load the workspace and compiles none of it there")
    listed_tests = [p for p in tracked_paths(repo_root, "backends/rust/tests/tests")
                    if p.endswith(".rs")]
    given_tests = [p for p in listed_tests
                   if any(pattern_gives(g, p) for g in goldens_inputs)]
    if not listed_tests or given_tests:
        failures.append(
            f"cargo-reads: of the {len(listed_tests)} tests cargo only lists in "
            f"backends/rust/tests/tests, the unit of forge-goldens is keyed on "
            f"the content of {given_tests[:3]}")

    # The readers that case rests on, each on a text or a crate of its own, so
    # that one that stopped reading cannot pass the case above by reading less.
    cases += 1
    cargo_probe = ("# cargo test -p sce-json-text\n"
                   "sce_gate_tested -- cargo clippy -p sce-json-text "
                   "--target=x -- -D warnings --all-targets \\\n"
                   "    || sce_gate_fail \"clippy\"\n"
                   "cargo build --manifest-path "
                   "backends/rust/probes/nostd-build/Cargo.toml >&2\n"
                   "cargo build -p sce-feature-unification-mcu --manifest-path "
                   "backends/rust/probes/feature-unification/Cargo.toml\n"
                   "cargo test -p sce-rust-runtime --features std --all-targets\n"
                   "cargo build -p \"$CRATE\"\n"
                   "echo \"  cargo build -p sce-build\" >&2\n"
                   "(cd \"$ROOT\" && RUSTFLAGS=-Dwarnings cargo check --workspace)\n"
                   "cargo check --workspace --all-targets --manifest-path "
                   "backends/rust/probes/feature-unification/Cargo.toml\n"
                   "sce_gate_run_suite \"the goldens\" \\\n"
                   "    cargo test -p sce-build --features cli --test forge_conformance\n"
                   "cargo rustc --locked --bin sce-codegen --features cli -p sce-build "
                   "-- -C strip=debuginfo\n")
    read_commands = cargo_commands_in(repo_root, cargo_probe)
    want_commands = [
        ("clippy", ("backends/rust/json-text",), True, False, (), ()),
        ("build", ("backends/rust/probes/nostd-build",), False, False, (), ()),
        ("build", ("backends/rust/probes/feature-unification/mcu",), False, False,
         (), ()),
        ("test", ("backends/rust/runtime",), True, True, (), ("std",)),
        ("build", None, True, False, (), ()),
        ("check", tuple(posixpath.dirname(m) for m
                        in cargo_workspace_manifests(repo_root)
                        if m != "Cargo.toml"), True, False, (), ()),
        ("check", ("backends/rust/probes/feature-unification/ap",
                   "backends/rust/probes/feature-unification/mcu"),
         False, True, (), ()),
        ("test", ("sce-build",), True, False, ("forge_conformance",), ("cli",)),
        ("build", ("sce-build",), True, False, (), ("cli",))]
    if read_commands != want_commands:
        failures.append(f"cargo-reads: the reader of a script's cargo commands "
                        f"answered {read_commands}, not {want_commands}")
    for crate, want_config in (("backends/rust/runtime",
                                "backends/rust/runtime/clippy.toml"),
                               ("backends/rust/json-text", "clippy.toml")):
        if clippy_config(repo_root, crate) != want_config:
            failures.append(
                f"cargo-reads: a clippy of {crate} was read as taking "
                f"{clippy_config(repo_root, crate)!r}, not {want_config!r}")
    runtime_compiled, runtime_opened = crate_named_files(
        repo_root, "backends/rust/runtime")
    if "schemas/sce-test-log.v1.schema.json" not in runtime_compiled:
        failures.append(f"cargo-reads: the files the runtime's sources compile "
                        f"in were read as {runtime_compiled[:4]}, without the "
                        f"test log's schema")
    if "tests/send_target/session_target_cases.json" not in runtime_opened:
        failures.append(f"cargo-reads: the files the runtime's tests open by "
                        f"its directory were read as {runtime_opened[:4]}, "
                        f"without the session-target table")
    # A gate keyed on what those commands read is refused nothing; one whose
    # key lost the two files is refused once, naming both, and so is one whose
    # key lost a target and a listing of the workspace's load; one keyed on its
    # triggers is refused the two files when its derived reads alone hold
    # them; one whose command names its crate by a variable is refused for
    # that.
    fixture_text = ("cargo test -p sce-rust-runtime\n"
                    "cargo clippy -p sce-json-text\n")
    fixture_reads = cargo_command_reads_in(repo_root, fixture_text) or []
    fixture_loads = cargo_command_loads_in(repo_root, fixture_text) or []
    lost = ("clippy.toml", "tests/send_target/session_target_cases.json")
    unloaded = ("backends/rust/tests/src/lib.rs", "backends/rust/tests/tests/")
    whole_key = fixture_reads + fixture_loads
    for how, selecting, reading, want_said in (
            ("a list of all of it", whole_key, None, ()),
            ("a list without the two files",
             [p for p in whole_key if p not in lost], None, lost),
            ("a list without two reads of the load",
             [p for p in whole_key if p not in unloaded], None, unloaded),
            ("its triggers, and the load by its reads",
             fixture_reads, fixture_loads, ()),
            ("its triggers, and two files of them by its reads alone",
             [p for p in fixture_reads if p not in lost],
             fixture_loads + list(lost), lost)):
        said = cargo_read_failures(
            repo_root, {"fixture-cargo": {"inputs": selecting} if reading is None
                        else {"inputs": INPUTS_ARE_TRIGGERS,
                              "cargo_run_by": "a/file"}},
            {"fixture-cargo": selecting}, {"fixture-cargo": reading},
            {"fixture-cargo": fixture_text})
        if (not want_said and said) or (want_said and (
                len(said) != 1 or not all(p in said[0] for p in want_said))):
            failures.append(f"cargo-reads: a gate keyed on {how} was answered "
                            f"with {said}")
    said = cargo_read_failures(repo_root, {"fixture-cargo": {"inputs": ["a/**"]}},
                               {}, {}, {"fixture-cargo": 'cargo build -p "$C"\n'})
    if len(said) != 1 or "cannot be read" not in said[0]:
        failures.append(f"cargo-reads: a command whose crate is a variable was "
                        f"answered with {said}")

    # How an input pattern gives a file and the listing of a directory, as bx
    # reads both (bx RFC 0020, 4.2), and what a set of patterns leaves out of
    # a tree that is read whole. And what the load rests on: a readme cargo
    # looks for in a package that names none, a build script's crate read
    # whole with each directory above it listed, and the reads of a script
    # that runs no cargo command, which are no key.
    cases += 1
    for pattern, read, want in (
            ("a/b.rs", "a/b.rs", True), ("a/**", "a/b.rs", True),
            ("a/b.rs", "a/", False), ("a/", "a/b.rs", False),
            ("a/", "a/", True), ("a/", "a/b/", False),
            ("a/*/tests/", "a/b/tests/", True), ("a/*/tests/", "a/tests/", False),
            ("a/**", "a/", True), ("a/**", "a/b/", True), ("a/**", "b/", False),
            ("a/*", "a/", False), ("./", "./", True), ("./", "a/", False),
            ("a/**", "./", False), ("**", "./", True), ("**/", "a/b/", True)):
        if pattern_gives(pattern, read) is not want:
            failures.append(f"cargo-reads: the pattern {pattern!r} was read as "
                            f"{'not ' if want else ''}giving {read!r}")
    ungiven = reads_left_out(
        ["a/src/**", "a/Cargo.toml"], ["a/**", "b/"],
        ["a/Cargo.toml", "a/src/lib.rs", "a/build.rs", "c/d.rs"])
    if ungiven != ["a/", "a/build.rs", "b/"]:
        failures.append(f"cargo-reads: two patterns were read as leaving "
                        f"{ungiven} out of a crate read whole and a listing")
    with_readme = "backends/rust/probes/nostd-build"
    if f"{with_readme}/README.md" not in cargo_package_load_reads(
            repo_root, with_readme):
        failures.append(f"cargo-reads: the load of {with_readme}, whose manifest "
                        f"names no readme, does not hold its README.md")
    with_script = cargo_reads_beside(repo_root, ["backends/rust/mesh"], False)
    if with_script != ["./", "backends/", "backends/rust/",
                       "backends/rust/mesh/**", "stdlib/mesh/", "stdlib/rate/",
                       "sce-build/**"]:
        failures.append(f"cargo-reads: a build from outside the workspace of a "
                        f"crate whose build script compiles sce-build was read "
                        f"as reading {with_script[:8]} beside what it compiles, "
                        f"not both crates whole, each directory above them and "
                        f"the two the script lists for its documents")
    for unkeyed in ("scripts/gates/license-ssot.sh", "no/such.sh"):
        if cargo_run_reads(repo_root, unkeyed) is not None:
            failures.append(f"cargo-reads: {unkeyed} runs no cargo command and "
                            f"was read as one a key can be derived from")

    # what-the-workspace-compiles-from-is-derived. A command with
    # `--workspace --all-targets` compiles every target of every member, and
    # what it reads is derived ("What a gate's cargo commands read" and "What a
    # build script reads" in trigger_globs.py), never listed. On a workspace
    # made here, where every file the derivation has a rule for stands beside
    # one it leaves out, so the answer is held as a whole: the workspace and
    # its members' sources, a `#[cfg(test)]` module by `#[path]` and what it
    # compiles in, a document compiled in, a path `concat!` builds from a
    # macro's argument, a file the build script names, the files the library the
    # script links joins to what it is handed (by a chain of names from the
    # directory above, by a constant, and beside it), and of the tree it has
    # written the manifest, the document a member's placeholder stands for and
    # the document that one names; and not prose, a file only a comment names,
    # a file no call of the macro completes, a file only a test module of that
    # library joins, one of the same name where nothing read is below it, or a
    # crate that is no member. Then one change at a time that makes a part
    # unreadable, each of which has to give the whole tree rather than a key
    # with a hole in it.
    cases += 1
    compile_fixture = {
        "Cargo.toml": '[workspace]\nmembers = ["one", "two"]\n',
        "Cargo.lock": "",
        "one/Cargo.toml": '[package]\nname = "one"\n\n'
                          '[dev-dependencies]\ntwo = { path = "../two" }\n\n'
                          '[build-dependencies]\nmaker = { path = "../maker" }\n',
        "one/build.rs": 'fn main() {\n'
                        '    let limits = "../settings/limits.toml";\n'
                        '    maker::render(limits);\n'
                        '    materialize_trees(limits, "machines");\n}\n',
        "maker/Cargo.toml": '[package]\nname = "maker"\n',
        "maker/src/lib.rs":
            'pub mod names;\n'
            'pub fn render(limits: &Path) {\n'
            '    let settings = limits.parent().expect("a directory");\n'
            '    let answers = settings\n        .parent()\n'
            '        .map(|p| p.join("cases").join("answers.json"));\n'
            '    read(answers, settings.join(names::UNITS),\n'
            '        limits.with_file_name("notice.txt"));\n}\n'
            '#[cfg(test)]\nmod tests {\n    fn reads() {\n'
            '        read(root().join("cases/unread.json"));\n    }\n}\n',
        "maker/src/names.rs": 'pub const UNITS: &str = "tables/units.csv";\n',
        "cases/answers.json": "{}\n",
        "settings/tables/units.csv": "",
        "settings/notice.txt": "",
        "one/src/lib.rs": '#[cfg(test)]\n#[path = "../../shared/cases.rs"]\n'
                          'mod cases;\n'
                          'pub const SPEC: &str =\n'
                          '    include_str!("../../docs/EMBEDDED.md");\n',
        "one/tests/whole.rs":
            'macro_rules! scene {\n    ($name:literal) => {\n'
            '        include_str!(concat!(env!("CARGO_MANIFEST_DIR"),\n'
            '            "/../scenes/", $name, ".txt"))\n    };\n}\n'
            'const DAWN: &str = scene!("dawn");\n',
        "two/Cargo.toml": '[package]\nname = "two"\n',
        "two/src/lib.rs": "",
        "shared/cases.rs": 'const TABLE: &str = include_str!("table.json");\n',
        "shared/table.json": "{}\n",
        "docs/EMBEDDED.md": "",
        "scenes/dawn.txt": "",
        "settings/limits.toml": "",
        "tools/codegen/trees/machines.toml":
            '[tree]\nname = "machines"\n\n[[generation]]\n'
            'each = { files = "models/*.scxml", as = "document" }\n'
            'arguments = ["generate", "models/{document}.scxml", "{out}"]\n',
        "models/a.scxml": '<scxml><invoke src="../parts/child.scxml"/>'
                          '<!-- ../parts/unnamed.scxml --></scxml>\n',
        "parts/child.scxml": "<scxml/>\n",
        "scripts/lib/features.sh": "FEATURES=cli\n",
    }
    compile_script = "scripts/gates/probe.sh"
    beside_fixture = {
        "docs/PROSE.md": "", "parts/unnamed.scxml": "<scxml/>\n",
        "cases/unread.json": "{}\n", "elsewhere/cases/answers.json": "{}\n",
        "scenes/dusk.txt": "", "three/Cargo.toml": '[package]\nname = "three"\n',
        "three/src/lib.rs": "",
        compile_script:
            'source "$SCE_REPO_ROOT/scripts/lib/features.sh"\n'
            'sce_gate_tested -- cargo check --workspace --all-targets '
            '--features "$FEATURES" \\\n    || sce_gate_fail "it"\n',
    }

    def compiled_from(files):
        """The answer over a repository that tracks `files`, and the tracked
        files it gives."""
        with tempfile.TemporaryDirectory() as scratch, fixture_git_environment():
            fixture_root = Path(scratch)
            for path, text in files.items():
                (fixture_root / path).parent.mkdir(parents=True, exist_ok=True)
                (fixture_root / path).write_text(text, encoding="utf-8")
            fixture_git(fixture_root, "init", "-q")
            fixture_git(fixture_root, "add", "-A")
            globs = cargo_answer_globs(fixture_root, compile_script)
        return globs, {path for pattern in globs
                       for path in paths_given(sorted(files), pattern)}

    whole_fixture = {**compile_fixture, **beside_fixture}
    compile_globs, compile_given = compiled_from(whole_fixture)
    if compile_given != set(compile_fixture):
        failures.append(
            f"compiles-from: a compile of a workspace was derived without "
            f"{sorted(set(compile_fixture) - compile_given)} and with "
            f"{sorted(compile_given - set(compile_fixture))}, by {compile_globs}")
    for label, changed in (
            ("a build script that writes a tree no manifest names",
             {"one/build.rs": 'fn main() {\n    materialize_trees(tree());\n}\n'}),
            ("a generation none of whose words is a path",
             {"tools/codegen/trees/machines.toml":
              '[[generation]]\narguments = ["generate", "{out}"]\n'}),
            ("a command whose crate is a variable",
             {compile_script: 'cargo check -p "$CRATE" --all-targets\n'}),
            ("a script that runs no cargo command",
             {compile_script: "true\n"})):
        globs, _ = compiled_from({**whole_fixture, **changed})
        if "**" not in globs:
            failures.append(f"compiles-from: {label} was derived as {globs}, not "
                            f"as the whole tree")

    # every-build-script-of-the-workspace-is-read, and
    # workspace-compiles-is-keyed-on-what-it-compiles. The same over this tree:
    # no member's build script is one the derivation cannot read, which would
    # select the gate for every change and key it on the whole tree; every Rust
    # source of every member, and its manifest, is the gate's trigger and its
    # key; so is one witness of each kind the fixture above holds; and a file
    # no compile reads does not select it.
    cases += 1
    members = [posixpath.dirname(m) for m in cargo_workspace_manifests(repo_root)
               if m != "Cargo.toml"]
    scripted = [m for m in members if cargo_build_targets(repo_root, m)[0]]
    if len(members) < 30 or len(scripted) < 8:
        failures.append(
            f"workspace-compiles: {len(members)} member(s) and {len(scripted)} "
            f"build script(s) were read, and there were 43 and 11 when this "
            f"case was written; the readers it rests on read less")
    for member in scripted:
        if "**" in build_script_reads(repo_root, member)[0]:
            failures.append(
                f"workspace-compiles: what the build script of {member} reads "
                f"cannot be derived from its text and what that names, so a "
                f"compile of the workspace is read as reading the whole tree; "
                f"name the trees and files it reads by literal paths")
    everything = sorted(tracked_paths(repo_root))
    compile_gate = "workspace-compiles"
    compile_selects = {p for pattern in triggers_of_inputs[compile_gate]
                       for p in paths_given(everything, pattern)}
    compile_inputs = unit_inputs({compile_gate} | transitive_deps(compile_gate),
                                 None, triggers_of_inputs, reads_of_inputs)
    if compile_inputs is None:
        failures.append(f"workspace-compiles: the unit of {compile_gate} is "
                        f"keyed on the whole tree, and its entry keys it on its "
                        f"triggers")
    compile_keyed = {p for pattern in compile_inputs or ["**"]
                     if not pattern.endswith("/")
                     for p in paths_given(everything, pattern)}
    member_files = [p for member in members
                    for p in [f"{member}/Cargo.toml"]
                    + trigger_globs.crate_sources(repo_root, member)]
    for path in member_files + [
            "Cargo.toml", "Cargo.lock", "rust-toolchain.toml",
            "scripts/lib/rust_warnings.sh", "scripts/lib/workspace_features.sh",
            "scripts/gates/workspace-compiles.sh",
            "SCE_ERROR_CONTRACT.md", "tests/forge/expected/views/codec_tlv_entry.rs",
            "tools/codegen/trees/mesh-rust.toml",
            "tests/mesh/wss_loopback/server.scxml",
            "tests/w3c/conformance/fixtures.json",
            "tests/forge/conformance/fixtures.json",
            "tests/forge/conformance/numerical_reference.json"]:
        for held, how in ((compile_selects, "selected by"),
                          (compile_keyed, "keyed on")):
            if path not in held:
                failures.append(
                    f"workspace-compiles: {compile_gate} is not {how} {path}, "
                    f"which a compile of every target of the workspace reads")
    for path in ("docs/adr/0196-a-landing-judges-the-checks-that-finish-in-two-"
                 "minutes-and-hosted-ci-audits-every-gate-that-builds.md",
                 "README.md", "backends/rust/formal-spec/compare.rs",
                 "backends/go/runtime/go.mod", "CMakeLists.txt",
                 "tests/w3c/aot_tests/Test144.h"):
        if path not in everything:
            failures.append(f"workspace-compiles: {path} is no tracked file, so "
                            f"the check that {compile_gate} does not read it "
                            f"reads nothing")
        elif path in compile_selects:
            failures.append(
                f"workspace-compiles: {path} selects {compile_gate}, and no "
                f"compile of the workspace reads it")

    # the-embed-stamp's-gate-is-keyed-on-what-its-program-reads.
    # `embed-manifest-stamp` is keyed on what `scripts/embed_manifest.py`
    # says a run of it reads (`reads_declared_by`, the program's `reads()`).
    # Held here against what the program does: the inputs its own `inputs`
    # names in this tree, each of which a check hashes, and the stamp it
    # compares them with, are every one given by the unit's inputs. So a
    # prefix `inputs` starts to ask git for, or an input `is_input` starts
    # to admit, that `reads()` does not name fails here, before a landing
    # runs the unit in a copy without it. The program is one of its own
    # inputs, which is the floor: a reading that lost it read nothing.
    cases += 1
    stamp_gate = "embed-manifest-stamp"
    stamp_program = GATES[stamp_gate].get("reads_declared_by")
    stamp_loaded = (loaded_program(repo_root, stamp_program)
                    if stamp_program else None)
    stamp_inputs = unit_inputs({stamp_gate} | transitive_deps(stamp_gate),
                               None, triggers_of_inputs, reads_of_inputs)
    if stamp_loaded is None or stamp_inputs is None:
        failures.append(
            f"embed-stamp: {stamp_gate} names {stamp_program!r} for what its "
            f"run reads, and it "
            + ("could not be loaded" if stamp_loaded is None
               else "is keyed on the whole tree"))
    else:
        stamp_module = stamp_loaded[0]
        stamp_files = [glob_to_regex(p) for p in stamp_inputs
                       if not p.endswith("/")]
        try:
            judged = sorted({path.split("#", 1)[0] for path in
                             stamp_module.inputs(stamp_module.Snapshot())})
        except (Exception, SystemExit) as err:
            failures.append(f"embed-stamp: {stamp_program} could not name its "
                            f"inputs in this tree: {err}")
            judged = []
        if stamp_program not in judged:
            failures.append(
                f"embed-stamp: {stamp_program} names {len(judged)} input(s) "
                f"and is not one of them, so the check that the gate's key "
                f"holds them read nothing")
        for path in judged + [stamp_module.STAMP, stamp_module.MANIFEST]:
            if not any(r.match(path) for r in stamp_files):
                failures.append(
                    f"embed-stamp: a check of the tree reads {path}, and the "
                    f"inputs of {stamp_gate}'s unit hold no pattern for it; "
                    f"name it in `reads()` of {stamp_program}")
        stamp_script = gate_script(repo_root, stamp_gate)
        if stamp_program not in named_files_in(
                stamp_script.read_text(encoding="utf-8")
                if stamp_script.is_file() else "", {stamp_program}):
            failures.append(
                f"embed-stamp: scripts/gates/{stamp_gate}.sh does not run "
                f"{stamp_program}, the program its entry says its reads are "
                f"those of")

    # the-embed-filter-reads-a-dump-whole-or-not-at-all. What it is given is
    # said above `embed_dump_failures`.
    cases += 1
    failures.extend(embed_dump_failures(repo_root))

    # the-embed-manifest-is-kept-only-where-a-scan-would-agree. What this
    # holds, and in what tree, is said above `embed_manifest_failures`.
    cases += 1
    failures.extend(embed_manifest_failures(repo_root))

    # The trees and triggers the two checks below read, as they stand.
    tracked_now = tracked_paths(repo_root)
    triggers_now = gate_triggers(repo_root)

    # every-enrolled-tree-triggers-the-gate-that-judges-it. `spec-snapshot`'s
    # tooling suite judges the citations of every path a ledger enrols, so a
    # change to any tracked file under one must select it. Asked of the
    # tracked files rather than of the globs, so a directory that lost its
    # `/**`, a file that gained one, or a config the glob stopped matching
    # each fail here.
    cases += 1
    configs = sorted(repo_root.glob(GATES["spec-snapshot"]["enrolled_by"]))
    reader_path = (repo_root / "tools" / "mnemosyne-adoption"
                   / "migrate_citations.py")
    if len(configs) < 5 or not reader_path.is_file():
        failures.append(
            f"enrolment: {len(configs)} ledger config(s) matched "
            f"{GATES['spec-snapshot']['enrolled_by']!r} and the reader is "
            f"{'present' if reader_path.is_file() else 'missing'}; there were "
            f"five when spec-snapshot's trigger was derived from them")
    else:
        reader_spec = importlib.util.spec_from_file_location(
            "_sce_enrolment_self_test", reader_path)
        reader = importlib.util.module_from_spec(reader_spec)
        reader_spec.loader.exec_module(reader)
        snapshot_regexes = [glob_to_regex(g)
                            for g in triggers_now["spec-snapshot"]]
        if "**" in triggers_now["spec-snapshot"]:
            failures.append(
                "enrolment: spec-snapshot's trigger fell back to the "
                "catch-all, so its enrolled trees were not read")
        judged = 0
        for config in configs:
            enrolled = [Path(p).relative_to(reader.REPO_ROOT).as_posix()
                        for p in reader.paths_from_toml(str(config))]
            ledger_dir = config.parent.relative_to(repo_root).as_posix()
            for rel in enrolled + [ledger_dir]:
                under = [p for p in tracked_now
                         if p == rel or p.startswith(rel.rstrip("/") + "/")]
                judged += len(under)
                missing = [p for p in under
                           if not any(r.match(p) for r in snapshot_regexes)]
                if missing:
                    failures.append(
                        f"enrolment: {config.relative_to(repo_root)} enrols "
                        f"{rel!r}, and {missing[:3]} reach no trigger of "
                        f"spec-snapshot, which judges their citations")
        if judged == 0:
            failures.append(
                "enrolment: the ledgers enrol no tracked file, so the check "
                "that spec-snapshot is triggered by them reads nothing")
    # A set that cannot be read is the catch-all, never an empty trigger.
    cases += 1
    if enrolled_globs(repo_root, "docs/no-such-ledger/*/mnemosyne.toml") \
            is not None:
        failures.append(
            "enrolment: a ledger glob matching no config yielded globs; the "
            "trigger has to fall back to the catch-all instead")

    # the-mesh-catalog's-witnesses-trigger-its-guard. `spec-snapshot` checks
    # the mesh verifies-catalog against the `SCE-VERIFIES:` markers in the
    # files `TEST_TREES` names in its generator, so each of those files is a
    # reason to run it. The tuple is that list's one home; read here rather
    # than restated, so a witness added there and not to the workflow's
    # `paths:` fails this instead of leaving a catalog edit unguarded, the
    # state bx-fleet check learn found on 2026-11-09 (five of them missing).
    cases += 1
    generator = (repo_root / "tools" / "mnemosyne-adoption"
                 / "gen_mesh_verifies_catalog.py")
    witness_globs: list[str] = []
    if generator.is_file():
        tree = ast.parse(generator.read_text(encoding="utf-8"))
        for node in tree.body:
            if (isinstance(node, ast.Assign)
                    and any(isinstance(t, ast.Name) and t.id == "TEST_TREES"
                            for t in node.targets)
                    and isinstance(node.value, (ast.Tuple, ast.List))):
                witness_globs = [e.value for e in node.value.elts
                                 if isinstance(e, ast.Constant)
                                 and isinstance(e.value, str)]
    if not witness_globs:
        failures.append(
            "spec-snapshot: no TEST_TREES tuple was read from "
            "tools/mnemosyne-adoption/gen_mesh_verifies_catalog.py, so the "
            "check that its witnesses trigger the gate reads nothing")
    snapshot_trigger = [glob_to_regex(g) for g in
                        triggers_now.get("spec-snapshot", [])]
    for witness in witness_globs:
        regex = glob_to_regex(witness)
        unguarded = [p for p in tracked_now if regex.match(p)
                     and not any(t.match(p) for t in snapshot_trigger)]
        if unguarded:
            failures.append(
                f"spec-snapshot: TEST_TREES names {witness!r}, and "
                f"{unguarded[:3]} reach no trigger of the gate; add it to "
                f"spec-snapshot-drift.yml's `paths:`")

    # the-spec-snapshot-key-holds-what-its-programs-read. `spec-snapshot` is
    # keyed on its triggers (the ledgers' own directories and the trees they
    # enrol among them, the two cases above) and on the directories its
    # catalog generators list (`lists`). Each program its script runs by path
    # is run here under `RUN_TRACER`, and every file it opens and every
    # directory it lists is held to the inputs of the unit. Python's audit hook
    # sees no `stat`, so the files a catalog names, whose existence
    # `gen_verifies_catalog.py` asks (the W3C tests' headers), are held from
    # the entries the program builds. Its tooling suite reads the ledgers'
    # directories, the trees they enrol and the files the workflow names, which
    # the triggers hold; the copy bx runs the unit in is where a read beside
    # them shows.
    cases += 1
    snapshot_gate = "spec-snapshot"
    snapshot_inputs = unit_inputs({snapshot_gate} | transitive_deps(snapshot_gate),
                                  None, triggers_of_inputs, reads_of_inputs)
    snapshot_sh = gate_script(repo_root, snapshot_gate)
    snapshot_programs = python_programs_in(
        snapshot_sh.read_text(encoding="utf-8") if snapshot_sh.is_file() else "")
    if snapshot_inputs is None:
        failures.append(f"{snapshot_gate}: its unit is keyed on the whole tree, "
                        f"and its entry keys it on its triggers")
    elif len(snapshot_programs) < 3:
        failures.append(f"{snapshot_gate}: {len(snapshot_programs)} program(s) "
                        f"were read from its script, which runs four by path")
    else:
        held_files = [glob_to_regex(p) for p in snapshot_inputs
                      if not p.endswith("/")]
        held_trees = [glob_to_regex(p) for p in snapshot_inputs
                      if p.endswith("/**")]
        held_lists = {p for p in snapshot_inputs if p.endswith("/")}

        def snapshot_lists(folder):
            return (f"{folder}/" if folder != "." else "./") in held_lists or \
                any(t.match(f"{folder}/x") for t in held_trees)

        named_entries = 0
        for program, args in snapshot_programs:
            _, program_reads = traced_reads(repo_root, repo_root / program, args)
            if not any(kind == "open" and path != program
                       for kind, path in program_reads):
                failures.append(f"{snapshot_gate}: a run of {program} "
                                f"{' '.join(args)} opened nothing of the tree, "
                                f"so the check of what it reads read nothing")
            for kind, path in program_reads:
                if kind == "open" and not any(r.match(path) for r in held_files):
                    failures.append(
                        f"{snapshot_gate}: a run of {program} opens {path}, "
                        f"which no input of its unit gives; add it to the "
                        f"gate's trigger")
                elif kind == "list" and not snapshot_lists(path):
                    failures.append(
                        f"{snapshot_gate}: a run of {program} lists {path}/, "
                        f"which no input of its unit gives; add it to the "
                        f"entry's `lists`")
            loaded = loaded_program(repo_root, program)
            builder = getattr(loaded[0], "build_entries", None) if loaded else None
            if builder is None:
                continue
            try:
                entries = builder(str(repo_root))[0]
            except (Exception, SystemExit) as err:
                failures.append(f"{snapshot_gate}: {program} could not build its "
                                f"catalog's entries here: {err}")
                continue
            named_entries += len(entries)
            unheld = [entry["file"] for entry in entries
                      if not any(r.match(entry["file"]) for r in held_files)]
            if unheld:
                failures.append(
                    f"{snapshot_gate}: the catalog {program} builds names "
                    f"{unheld[0]} ({len(unheld)} such file(s)), which no input "
                    f"of its unit gives, and the catalog changes with whether "
                    f"it is there; add it to the gate's trigger")
        if named_entries == 0:
            failures.append(f"{snapshot_gate}: no catalog of its programs named "
                            f"a file, so the check of the files they name read "
                            f"nothing")

    # the-plan-is-the-selection. The push used to run exactly the gates
    # `select` chose; it now hands bx the units `plan_units` makes of that
    # choice. Each path set below must come back as units that cover every
    # selected gate, name no gate the selection left out, and never make a
    # unit of a gate another unit already runs. A plan that drifted from the
    # selection would be the push verifying something else than it says.

    def figure_in_unit(gate: str, slug: str, key: str):
        """`key` of `slug` in a unit of `gate`: its own, or the one it has
        where `gate` is given what that figure is of."""
        value = GATES[slug][key]
        for action in GATES[gate].get("uses", {}):
            value = GATES[slug].get("uses", {}).get(action, {}).get(key, value)
        return value

    for label, selection, landing in (
            ("rust-source", select(repo_root, ["sce-build/src/mesh/deploy.rs"])[0], False),
            ("rust-source-landing", select(repo_root, ["sce-build/src/mesh/deploy.rs"])[0],
             True),
            ("docs-only", select(repo_root, ["README.md"])[0], False),
            ("go-backend", select(repo_root, ["backends/go/forge-runtime/go.mod"])[0], False),
            ("unclassified", select(repo_root, ["some_new_top_level_dir/x.txt"])[0], False),
            ("every-gate", list(GATES), False),
            ("every-gate-landing", list(GATES), True),
    ):
        cases += 1
        head = "0" * 40
        counts = {s: shard_count(repo_root, s) for s in selection}
        units = plan_units(set(selection), rust="1.0.0", head=head,
                           landing=landing, shards=counts,
                           triggers=triggers_of_inputs, reads=reads_of_inputs)
        names = [u["name"] for u in units]
        parts: dict[str, list[int]] = {}
        if len(names) != len(set(names)):
            failures.append(f"plan[{label}]: a unit is named twice: {names}")
        covered: set[str] = set()
        for unit in units:
            gate = unit_gate(unit["name"])
            closure = {gate} | transitive_deps(gate)
            covered |= closure
            shard = SHARD_UNIT.match(unit["name"])
            if shard:
                parts.setdefault(gate, []).append(int(shard.group("k")))
            if gate not in selection:
                failures.append(
                    f"plan[{label}]: unit {unit['name']} is not in the "
                    f"selection {sorted(selection)}")
            reads_head = any("HEAD" in GATES[s]["commits"] for s in closure)
            want = (["bash", "scripts/gate", "--rust", "1.0.0", "--unit"]
                    + (["--landing"] if landing else [])
                    + (["--at", head] if reads_head else [])
                    + (["--shard", f"{shard.group('k')}/{shard.group('n')}"]
                       if shard else []) + [gate])
            if unit["argv"] != want:
                failures.append(
                    f"plan[{label}]: unit {unit['name']} runs {unit['argv']}, "
                    f"not the runner on its own slug at the planned release "
                    f"(as a landing's when it is one, and at HEAD's id when "
                    f"it reads HEAD): {want}")
            can_skip = any(GATES[s].get("kept_only_from_a_landing") for s in closure)
            if can_skip and not landing and unit["cache"]:
                failures.append(
                    f"plan[{label}]: unit {unit['name']} runs a gate that can "
                    f"skip and keeps its verdict outside a landing, where the "
                    f"pass could be a skip")
            for key in UNIT_REQUIRES_KEYS:
                wanted = sorted({item for s in closure
                                 for item in GATES[s].get(key, [])})
                if unit.get(key, []) != wanted:
                    failures.append(
                        f"plan[{label}]: unit {unit['name']} asks bx for "
                        f"{key}={unit.get(key, [])}, and what it runs requires "
                        f"{wanted}")
            peak = max(figure_in_unit(gate, s, "peak_gb") for s in closure)
            if any(GATES[s].get("container") for s in closure):
                peak = max(peak, IMAGE_BUILD_PEAK_GB)
            if unit.get("mem_gb") != float(peak):
                failures.append(
                    f"plan[{label}]: unit {unit['name']} asks for "
                    f"{unit.get('mem_gb')} GiB, and the largest peak of what "
                    f"it runs, a build of its image counted, is {peak}")
            cores = max(figure_in_unit(gate, s, "parallelism") for s in closure)
            if unit.get("parallelism") != float(cores):
                failures.append(
                    f"plan[{label}]: unit {unit['name']} asks for "
                    f"parallelism {unit.get('parallelism')}, and the most of "
                    f"what it runs is {cores}")
            if unit.get("uses", []) != sorted(GATES[gate].get("uses", {})):
                failures.append(
                    f"plan[{label}]: unit {unit['name']} asks to be given "
                    f"{unit.get('uses', [])}, and its gate uses "
                    f"{sorted(GATES[gate].get('uses', {}))}")
            if unit["exclusive"] != [UNIT_EXCLUSIVE]:
                failures.append(
                    f"plan[{label}]: unit {unit['name']} may share a checkout "
                    f"with another unit ({unit['exclusive']})")
            others = {unit_gate(n) for n in names} - {gate}
            if others & transitive_deps(gate):
                failures.append(
                    f"plan[{label}]: unit {unit['name']} runs "
                    f"{sorted(others & transitive_deps(gate))}, which "
                    f"are units of their own as well")
        # A gate in shards is every one of its parts, each once.
        for gate in selection:
            want = list(range(1, counts[gate] + 1)) if counts[gate] > 1 else []
            if sorted(parts.get(gate, [])) != want:
                failures.append(
                    f"plan[{label}]: {gate} is planned in parts "
                    f"{sorted(parts.get(gate, []))}, not 1..{counts[gate]}")
        missing = set(selection) - covered
        if missing:
            failures.append(
                f"plan[{label}]: selected and run by no unit: {sorted(missing)}")
        if selection and not units:
            failures.append(f"plan[{label}]: a selection of "
                            f"{len(selection)} gate(s) planned no unit")

    # a-unit-that-builds-the-generator-asks-for-its-peak. A unit's reservation
    # is the peak of everything it runs, so a gate whose closure builds the
    # generator (`builds: ["sce-codegen"]`) asks bx for at least what that
    # build takes, whatever its own script takes. A gate that builds it
    # declares `PEAK_GENERATOR_BUILD` at least, and every unit of the plan of
    # every gate asks for the figure of each such build it runs, which is the
    # one it declares for a unit given the generator (`uses`) where the unit
    # is. In landing item 974 the units of `formal-isolation` and
    # `formal-parse` asked for 5 while the cold build of the generator in their
    # image took about ten.
    cases += 1
    generator_builders = {slug for slug, spec in GATES.items()
                          if "sce-codegen" in (spec.get("builds") or [])}
    if "codegen-build" not in generator_builders:
        failures.append(
            f"generator-peak: the gates that build sce-codegen read as "
            f"{sorted(generator_builders)}, without `codegen-build`")
    for slug in sorted(generator_builders):
        if GATES[slug]["peak_gb"] < PEAK_GENERATOR_BUILD:
            failures.append(
                f"generator-peak: {slug} builds sce-codegen and declares "
                f"peak_gb={GATES[slug]['peak_gb']}, under the "
                f"{PEAK_GENERATOR_BUILD} GiB a cold build of it takes "
                f"(PEAK_GENERATOR_BUILD in gate_table.py)")
    inheriting = {slug for slug in GATES
                  if generator_builders & ({slug} | transitive_deps(slug))}
    covered_by_plan: set[str] = set()
    for unit in plan_units(set(GATES), rust="1.0.0",
                           triggers=triggers_of_inputs, reads=reads_of_inputs):
        gate = unit_gate(unit["name"])
        closure = {gate} | transitive_deps(gate)
        covered_by_plan |= closure
        for builder in sorted(closure & generator_builders):
            wanted = figure_in_unit(gate, builder, "peak_gb")
            if unit.get("mem_gb", 0.0) < wanted:
                failures.append(
                    f"generator-peak: unit {unit['name']} runs {builder}, a "
                    f"build of sce-codegen of {wanted} GiB, "
                    f"and asks bx for {unit.get('mem_gb')}")
    if len(inheriting) < 10 or inheriting - covered_by_plan:
        failures.append(
            f"generator-peak: {len(inheriting)} gate(s) run a build of "
            f"sce-codegen, and the plan of every gate runs none of "
            f"{sorted(inheriting - covered_by_plan)}; the case reads too little")

    # a-sharded-gate-is-split-the-way-its-lane-splits-it. A gate that declares
    # `shard_env` reads it in its script and has a lane that sets it per job
    # with a count above one; otherwise the plan would run it whole while the
    # entry says it is split, or split it on a variable the script ignores and
    # run the whole suite N times.
    cases += 1
    sharded = 0
    for slug, spec in sorted(GATES.items()):
        env = spec.get("shard_env")
        if not env:
            continue
        sharded += 1
        if shard_count(repo_root, slug) < 2:
            failures.append(
                f"shards: {slug} reads its shard from {env}, and no workflow "
                f"it mirrors sets {env}: ${{{{ matrix.shard }}}}/N with N above 1")
        script = gate_script(repo_root, slug)
        if not script.is_file() or env not in script_code(script):
            failures.append(
                f"shards: {slug} declares shard_env {env}, which "
                f"scripts/gates/{slug}.sh does not read")
    if sharded < 1:
        failures.append("shards: no gate declares shard_env; the case read "
                        "nothing")

    # a-kept-verdict-needs-a-release-a-clean-tree-and-a-kept-closure. Driven
    # from a fixture so that it keeps measuring whatever the live table
    # says: `child` keeps its verdict and runs `parent`, which does not.
    cases += 1
    fixture = {
        "parent": {"cost_s": 2, "cache": False, "inputs": None,
                   "no_cache_reason": "x" * 40, "commits": [], "peak_gb": 5,
                   "parallelism": 1},
        "child": {"cost_s": 3, "deps": ["parent"], "cache": True,
                  "inputs": None, "commits": [], "peak_gb": 1, "parallelism": 1},
        "alone": {"cost_s": 1, "cache": True, "inputs": ["docs/**"],
                  "commits": [], "peak_gb": 1, "parallelism": 1},
        "at-head": {"cost_s": 1, "cache": True, "inputs": None,
                    "commits": ["HEAD"], "peak_gb": 1, "parallelism": 1},
        "emulated": {"cost_s": 1, "cache": True, "inputs": None,
                     "commits": [], "peak_gb": 1, "parallelism": 1,
                     "packages": ["qemu-system-arm"]},
        "over-emulated": {"cost_s": 1, "deps": ["emulated"], "cache": True,
                          "inputs": None, "commits": [], "peak_gb": 1,
                          "parallelism": 1,
                          "packages": ["binutils", "qemu-system-arm"]},
        "on-changes": {"cost_s": 1, "cache": True, "inputs": None,
                       "commits": ["CHANGES"], "peak_gb": 1, "parallelism": 1},
        "after-changes": {"cost_s": 1, "deps": ["on-changes"],
                          "cache": True, "inputs": None, "commits": [],
                          "peak_gb": 1, "parallelism": 1},
        "by-triggers": {"cost_s": 1, "cache": True,
                        "inputs": INPUTS_ARE_TRIGGERS, "commits": [],
                        "peak_gb": 1, "parallelism": 1},
    }
    # a-gate-keyed-on-its-triggers-is-keyed-on-what-selects-it: its unit's key
    # is its trigger globs, given once per plan, and the runner's inputs.
    cases += 1
    by_triggers = plan_units({"by-triggers"}, rust="1.0.0", table=fixture,
                             triggers={"by-triggers": ["docs/b/**", "docs/a.md",
                                                       "docs/b/**"]})[0]
    if by_triggers.get("inputs") != sorted(
            {"docs/a.md", "docs/b/**", "scripts/gates/by-triggers.sh",
             gate_table.entry_input("by-triggers"), *RUNNER_INPUTS}):
        failures.append(
            f"plan-fixture: `by-triggers` is keyed on its triggers, its "
            f"script, its entry and the runner's inputs, and was planned as "
            f"{by_triggers}")
    try:
        plan_units({"by-triggers"}, rust="1.0.0", table=fixture)
        failures.append("plan-fixture: a gate keyed on its triggers was planned "
                        "with no triggers given, so its key named nothing")
    except ValueError:
        pass
    # a-gate-keyed-on-its-triggers-is-keyed-on-what-its-build-reads: a gate
    # that names a build is keyed on what the build reads without selecting
    # it (`gate_reads`) as well, and is refused a plan that was not given it.
    cases += 1
    building = {"building": dict(fixture["by-triggers"], builds=["sce-codegen"])}
    built_unit = plan_units({"building"}, rust="1.0.0", table=building,
                            triggers={"building": ["sce-build/src/**"]},
                            reads={"building": ["sce-revision/src/lib.rs",
                                                "sce-specs/tests/"]})[0]
    if built_unit.get("inputs") != sorted(
            {"sce-build/src/**", "sce-revision/src/lib.rs", "sce-specs/tests/",
             "scripts/gates/building.sh", gate_table.entry_input("building"),
             *RUNNER_INPUTS}):
        failures.append(
            f"plan-fixture: `building` is keyed on its triggers, what its build "
            f"reads beside them, its script, its entry and the runner's inputs, "
            f"and was planned as {built_unit}")
    try:
        plan_units({"building"}, rust="1.0.0", table=building,
                   triggers={"building": ["sce-build/src/**"]})
        failures.append("plan-fixture: a gate keyed on its triggers that names "
                        "a build was planned with no reads given, so its key "
                        "missed what cargo reads to load the workspace")
    except ValueError:
        pass
    # So is one that names any other thing its reads are derived from.
    if set(gate_table.NAMES_READS) != {"builds", *READS_DERIVED_FROM}:
        failures.append(
            f"plan-fixture: gate_table.py refuses a key with no reads to a gate "
            f"that names {sorted(gate_table.NAMES_READS)}, and trigger_globs.py "
            f"derives reads from {sorted(READS_DERIVED_FROM)} and `builds`")
    for name in READS_DERIVED_FROM:
        try:
            plan_units({"building"}, rust="1.0.0", table={"building": dict(
                fixture["by-triggers"], **{name: "a/file"})},
                       triggers={"building": ["sce-build/src/**"]})
            failures.append(f"plan-fixture: a gate keyed on its triggers that "
                            f"names `{name}` was planned with no reads given, "
                            f"so its key missed what they read")
        except ValueError:
            pass
    by_name = {u["name"]: u for u in plan_units(
        {"parent", "child", "alone"}, rust="1.0.0", table=fixture)}
    if set(by_name) != {"child", "alone"}:
        failures.append(
            f"plan-fixture: units {sorted(by_name)}; `parent` is run by "
            f"`child`'s unit and is no unit of its own")
    elif by_name["child"]["cache"] is not False:
        failures.append(
            "plan-fixture: `child` runs `parent`, whose verdict is not kept, "
            "and its own unit kept a verdict anyway")
    elif by_name["alone"]["cache"] is not True \
            or by_name["alone"].get("inputs") != sorted(
                {"docs/**", "scripts/gates/alone.sh",
                 gate_table.entry_input("alone"), *RUNNER_INPUTS}):
        failures.append(
            f"plan-fixture: `alone` keeps its verdict over its own inputs, "
            f"its script's, its entry's and the runner's, and was planned as "
            f"{by_name['alone']}")
    elif by_name["child"].get("secs") != 5.0:
        failures.append(
            f"plan-fixture: `child` runs 3s of its own and 2s of `parent`, "
            f"and was planned at {by_name['child'].get('secs')}s")
    elif by_name["child"].get("mem_gb") != 5.0:
        failures.append(
            f"plan-fixture: `child` peaks at 1 GiB and runs `parent`, which "
            f"peaks at 5, and asked for {by_name['child'].get('mem_gb')}")
    # A unit that reads HEAD carries its id and keeps its pass only then.
    cases += 1
    commit = "a" * 40
    with_head = plan_units({"at-head"}, rust="1.0.0", table=fixture,
                           head=commit)
    without = plan_units({"at-head"}, rust="1.0.0", table=fixture, head=None)
    if with_head[0]["argv"] != ["bash", "scripts/gate", "--rust", "1.0.0", "--unit",
                                "--at", commit, "at-head"] \
            or with_head[0]["cache"] is not True:
        failures.append(
            f"plan-fixture: a gate that reads HEAD was planned as "
            f"{with_head[0]}, not at HEAD's id with its pass kept")
    if with_head[0].get("commit") is not True \
            or with_head[0].get("unmeasured_status") != [3]:
        failures.append(
            f"plan-fixture: a gate that reads HEAD was planned as {with_head[0]}; "
            f"bx keys it by the commit and reads a run at another commit as "
            f"not measured only when it says `commit` and `unmeasured_status`")
    if "commit" in without[0]:
        failures.append(
            f"plan-fixture: with no HEAD id, a gate that reads HEAD was planned "
            f"as {without[0]}; it names no commit to be keyed by")
    # every-unit-names-could-not-run-as-its-machine's. The runner ends 3 for
    # a machine that cannot run a gate whatever the gate reads (the Rust
    # release, docker, the gate image, a tool of the gate's own), so every unit
    # says so: one that reads no commit, one with nothing kept, a landing's, a
    # gate in an image and each part of a gate in shards alike. Measured in
    # the judgment of landing item 828: `embed-manifest-failfast`, which reads
    # no commit, ended 3 where its image could not be built and was counted as
    # a failure.
    cases += 1
    could_not_run = [
        ("a gate that reads no commit", plan_units({"alone"}, rust="1.0.0",
                                                   table=fixture)),
        ("a gate that reads HEAD with no id", without),
        ("a unit with no Rust release named", plan_units({"alone"}, table=fixture)),
        ("a landing's unit", plan_units({"child"}, rust="1.0.0", table=fixture,
                                         landing=True)),
        ("a gate in an image", plan_units(
            {"boxed"}, rust="1.0.0",
            table={"boxed": dict(fixture["alone"], container="x/Containerfile",
                                 needs=["docker"])})),
        ("a gate in shards", plan_units(
            {"parted"}, rust="1.0.0", table={"parted": dict(fixture["alone"])},
            shards={"parted": 2})),
    ]
    for label, planned in could_not_run:
        if not planned or any(u.get("unmeasured_status") != [UNIT_COULD_NOT_RUN]
                              for u in planned):
            failures.append(
                f"plan-fixture: {label} was planned as {planned}; every unit "
                f"is the runner, which ends {UNIT_COULD_NOT_RUN} where the "
                f"machine cannot run the gate, and a unit that does not name "
                f"that status has it counted as a failure")
    if "--at" in without[0]["argv"] or without[0]["cache"] is not False:
        failures.append(
            f"plan-fixture: with no HEAD id to carry, a gate that reads HEAD "
            f"was planned as {without[0]}; it keeps nothing and names no id")
    if "--at" in plan_units({"alone"}, rust="1.0.0", table=fixture,
                            head=commit)[0]["argv"]:
        failures.append(
            "plan-fixture: a gate that reads no commit carried HEAD's id, "
            "which would make its key a commit's for nothing")
    # A unit requires every package of what it runs, once each, and a unit
    # whose gates require none carries no `packages` key.
    cases += 1
    emulated = plan_units({"emulated", "over-emulated"}, rust="1.0.0", table=fixture)
    if [(u["name"], u.get("packages")) for u in emulated] \
            != [("over-emulated", ["binutils", "qemu-system-arm"])]:
        failures.append(
            f"plan-fixture: `over-emulated` runs `emulated`, and its unit should "
            f"require binutils and qemu-system-arm once each; planned as "
            f"{[(u['name'], u.get('packages')) for u in emulated]}")
    if "packages" in plan_units({"alone"}, rust="1.0.0", table=fixture)[0]:
        failures.append(
            "plan-fixture: a unit whose gates require no package carried a "
            "`packages` key")
    # A unit that reads the change set carries every range the push handed
    # the plan, through a gate it depends on as well, and keeps its pass only
    # then; a gate that reads none carries none. Measured 2026-11-20: the
    # landing unit of `mutation-rounds` carried no range and its gate chose
    # 578 casefiles from a build machine's upstream where the push chose 14.
    cases += 1
    ranges = ("b" * 40 + ".." + "c" * 40, "d" * 40 + ".." + "e" * 40)
    carried = ["--change-set", ranges[0], "--change-set", ranges[1]]
    for slug in ("on-changes", "after-changes"):
        planned = plan_units({slug}, rust="1.0.0", table=fixture,
                             landing=True, changes=ranges)[0]
        if planned["argv"] != ["bash", "scripts/gate", "--rust", "1.0.0", "--unit",
                               "--landing", *carried, slug] \
                or planned["cache"] is not True:
            failures.append(
                f"plan-fixture: `{slug}` runs a gate that reads the change set "
                f"and was planned as {planned}, not with both ranges and its "
                f"pass kept")
        if planned.get("commit") is not True \
                or planned.get("unmeasured_status") != [3]:
            failures.append(
                f"plan-fixture: `{slug}` reads the commits of its ranges and was "
                f"planned as {planned}; without `commit` bx runs it in a copy "
                f"of the files alone, whose history holds no range")
        bare = plan_units({slug}, rust="1.0.0", table=fixture)[0]
        if "--change-set" in bare["argv"] or bare["cache"] is not False:
            failures.append(
                f"plan-fixture: with no range to carry, `{slug}` was planned "
                f"as {bare}; it keeps nothing and names no range")
    if "--change-set" in plan_units({"alone"}, rust="1.0.0", table=fixture,
                                    changes=ranges)[0]["argv"]:
        failures.append(
            "plan-fixture: a gate that reads no change set carried the push's "
            "ranges, which would make its key a push's for nothing")
    # a-plan-names-commits-never-refs ("A plan names commits, never refs"). A
    # range asked for by names is in every argv as the ids the names have where
    # the plan is made, so two plans asked by the same names at two values of a
    # ref carry two ranges, which are two keys. An end that names no commit
    # there, a word that is no range, and an argv handed a name are refused.
    # On a repository made here, whose `upstream` moves between two plans,
    # with none of the caller's git variables (a hook's name its repository);
    # and once through the command line, over this checkout's HEAD.
    cases += 1
    with tempfile.TemporaryDirectory() as scratch, fixture_git_environment():
        history = Path(scratch)

        def history_git(*words):
            return fixture_git(history, *words)

        history_git("init", "-q")
        empty_tree = history_git("write-tree")
        first, second, topic = (history_git("commit-tree", empty_tree, "-m", name)
                                for name in ("first", "second", "topic"))
        history_git("update-ref", "refs/heads/topic", topic)
        asked_at = []
        for upstream in (first, second):
            history_git("update-ref", "refs/heads/upstream", upstream)
            try:
                planned = plan_units(
                    {"on-changes"}, rust="1.0.0", table=fixture, landing=True,
                    changes=plan_ranges(history, ("upstream..topic",)))[0]
            except ValueError as exc:
                planned = {"argv": [str(exc)]}
            asked_at.append(planned["argv"])
            if f"{upstream}..{topic}" not in planned["argv"] \
                    or planned.get("cache") is not True:
                failures.append(
                    f"plan-names-commits: `upstream..topic` with upstream at "
                    f"{upstream} was planned as {planned}, not kept under the "
                    f"two commits' ids")
        if asked_at[0] == asked_at[1]:
            failures.append(
                f"plan-names-commits: `upstream..topic` was planned as "
                f"{asked_at[0]} at two values of upstream, so a pass kept for "
                f"one would be handed back for the other")
        for asked, said in (("upstream..nowhere", "nowhere^{commit}"),
                            ("upstream..topic^{tree}", "tree"),
                            ("0" * 40 + "..topic", "0" * 40),
                            ("upstream...topic", "<base>..<tip>"),
                            ("upstream..", "<base>..<tip>"),
                            ("..topic", "<base>..<tip>"),
                            ("upstream..topic..first", "<base>..<tip>"),
                            ("upstream", "<base>..<tip>")):
            try:
                failures.append(f"plan-names-commits: {asked!r} was resolved to "
                                f"{plan_ranges(history, (asked,))}")
            except ValueError as exc:
                if said not in str(exc):
                    failures.append(f"plan-names-commits: {asked!r} was refused "
                                    f"by {str(exc)!r}, which does not say {said!r}")
    for label, handed in (("a range", {"changes": ("origin/main..HEAD",)}),
                          ("HEAD", {"head": "HEAD"})):
        try:
            failures.append(
                f"plan-names-commits: {label} handed over by name was planned as "
                f"{plan_units({'on-changes', 'at-head'}, rust='1.0.0', table=fixture, **handed)}")
        except ValueError:
            pass
    here = head_commit(repo_root)
    status, named_text, named_err = cli(
        "--plan", "--rust", "1.0.0", "--landing", "--changed-in", "HEAD..HEAD",
        "--changed", "docs/formal/InboxService.tla")
    named_ranges = {argv[at + 1] for argv in (json.loads(ln).get("argv", [])
                                              for ln in named_text.splitlines())
                    for at, word in enumerate(argv) if word == "--change-set"}
    if (status, named_ranges) != ((0, {f"{here}..{here}"}) if here else (2, set())):
        failures.append(
            f"plan-names-commits: --plan --changed-in HEAD..HEAD ended {status} "
            f"with the ranges {sorted(named_ranges)} at HEAD {here}: "
            f"{named_err.strip()}")
    for rust, clean, why in ((None, True, "no Rust release was named"),
                             ("1.0.0", False, "the tree differs from HEAD")):
        cases += 1
        if any(u["cache"] for u in plan_units({"alone"}, rust=rust,
                                              tree_is_head=clean,
                                              table=fixture)):
            failures.append(
                f"plan-fixture: a unit kept its verdict when {why}")
    # a-pass-that-could-be-a-skip-is-kept-only-from-a-landing. A gate that
    # skips where a tool is missing keeps its pass only from a unit that runs
    # with `--landing`, where the skip ends 3; and a unit asks bx for what the
    # gates it runs require, and for the most cores among them, through what
    # they depend on.
    cases += 1
    skip_fixture = {
        "prereq": {"cost_s": 1, "cache": True, "inputs": None, "commits": [],
                   "peak_gb": 1, "parallelism": 4,
                   "packages": ["pkg-b"]},
        "skipper": {"cost_s": 1, "cache": True, "inputs": None, "commits": [],
                    "peak_gb": 1, "parallelism": 1, "deps": ["prereq"],
                    "kept_only_from_a_landing": "x" * 40,
                    "needs": ["tool-a"], "packages": ["pkg-a"]},
    }
    branch_unit = plan_units({"skipper"}, rust="1.0.0", table=skip_fixture)[0]
    landing_unit = plan_units({"skipper"}, rust="1.0.0", table=skip_fixture,
                              landing=True)[0]
    if branch_unit["cache"] is not False or "--landing" in branch_unit["argv"]:
        failures.append(
            f"plan-fixture: a gate that can skip was planned outside a landing "
            f"as {branch_unit}; its pass could be a skip and is not kept")
    if landing_unit["cache"] is not True \
            or landing_unit["argv"] != ["bash", "scripts/gate", "--rust",
                                        "1.0.0", "--unit", "--landing", "skipper"]:
        failures.append(
            f"plan-fixture: a landing's unit of a gate that can skip was "
            f"planned as {landing_unit}, not with --landing and its pass kept")
    if landing_unit.get("needs") != ["tool-a"] \
            or landing_unit.get("packages") != ["pkg-a", "pkg-b"]:
        failures.append(
            f"plan-fixture: a unit asks bx for needs={landing_unit.get('needs')} "
            f"packages={landing_unit.get('packages')}, not the union of what "
            f"it runs requires")
    if landing_unit.get("parallelism") != 4.0:
        failures.append(
            f"plan-fixture: a unit asks bx for parallelism "
            f"{landing_unit.get('parallelism')}, not the most among what it "
            f"runs (4, a dependency's)")

    # every-skip-and-requirement-is-declared-in-its-shape. A gate that can skip
    # names what it skips without, and claims `cache: True` (its pass is kept
    # only from a landing, which `plan_units` decides); `needs` is a list of
    # names, as `packages` is held to be above.
    cases += 1
    for slug, spec in sorted(GATES.items()):
        why = spec.get("kept_only_from_a_landing")
        if why is not None:
            if not isinstance(why, str) or len(why.strip()) < 30:
                failures.append(
                    f"skip: {slug} declares kept_only_from_a_landing={why!r}; it "
                    f"says what the verdict rests on outside a landing")
            if spec.get("cache") is not True:
                failures.append(
                    f"skip: {slug} can skip and is `cache: False`; a landing "
                    f"closes the skip, so say what else keeps the pass from "
                    f"being kept, or claim it")
        if "needs" in spec:
            names = spec["needs"]
            if not isinstance(names, list) or not names \
                    or not all(isinstance(n, str) and n.strip() for n in names):
                failures.append(
                    f"needs: {slug} declares needs={names!r}; it is a "
                    f"non-empty list of names")

    cases += 1
    unpinned = plan_units({"alone"}, rust=None, table=fixture)
    if unpinned and "--rust" in unpinned[0]["argv"]:
        failures.append(
            "plan-fixture: a plan that named no release still put --rust in "
            "a unit's argv")

    # an-empty-selection-is-said. bx refuses a plan that lists no unit, so a
    # change that selects nothing is answered by one unit whose result is
    # already a pass, and that is the only shape it takes.
    cases += 1
    empty = nothing_to_verify("nothing")
    if plan_units(set()) or set(empty) != {"name", "result"} \
            or empty["result"].get("exit") != 0:
        failures.append(
            f"plan-empty: an empty selection is planned as {plan_units(set())} "
            f"and said as {empty}")

    # a-gate-ends-early-in-one-of-two-ways ("A gate that ends early says which
    # of two ends it is"). Two readings: every script the rule reads, as it is,
    # and shapes of the case's own, each with what is wrong in it, so the rule
    # refuses the class and not the one gate that broke it. Red when a script
    # ends with a bare `exit 0`, when it calls judged what a tool, a host or an
    # unset variable kept from it, or when the reader passes a shape over.
    cases += 1
    ends_read = scripts_with_gate_ends(repo_root)
    ends_said = 0
    for path in ends_read:
        text = (repo_root / path).read_text(encoding="utf-8")
        failures.extend(f"gate-ends: {f}" for f in gate_end_failures(path, text))
        ends_said += len(re.findall(r"\bsce_gate_judged ", script_code(repo_root / path)))
    unread = {f"scripts/gates/{gate_script(repo_root, slug).name}" for slug in GATES} \
        - set(ends_read)
    if unread or ends_said < 10 \
            or "scripts/test_emit_manifest_fail_fast.sh" not in ends_read:
        failures.append(f"gate-ends: {len(ends_read)} script(s) were read, without "
                        f"{sorted(unread)}, and {ends_said} say what they judged; "
                        f"the rule reads fewer scripts than the gates are")
    for label, text, wanted in (
            ("the two right ends",
             'if (( ${#tests[@]} == 0 )); then\n'
             '    sce_gate_judged "shard $SHARD holds no test"\nfi\n'
             'if [[ "$(uname -s)" != Linux ]]; then\n'
             '    sce_gate_skip "this host is $(uname -s)"\nfi\n', []),
            ("a requirement alone, and in a function",
             "sce_gate_requires_tool node emsdk\n"
             "part() {\n    sce_gate_requires_tool emcc emsdk\n    build\n}\n"
             "part\n", []),
            ("a part this run was asked for",
             'if [[ -n "${SCE_PROBE_SHARD:-}" ]]; then\n'
             '    sce_gate_judged "the shard is judged"\nfi\n', []),
            ("a variable the script sets, empty",
             'FOUND="$(git diff --name-only)"\n'
             '[[ -n "$FOUND" ]] || sce_gate_judged "nothing changed"\n', []),
            ("a tool that is here ends a helper",
             "tool() {\n    if command -v llvm-size >/dev/null 2>&1; then\n"
             "        command -v llvm-size\n        return\n    fi\n"
             "    sce_gate_fail none\n}\n", []),
            ("a helper told nothing",
             'hold() {\n    [[ -n "${TOLERANCE:-}" ]] || return 0\n    run\n}\n', []),
            ("an exit that is a failure", "(( bad == 0 )) || exit 1\n", []),
            ("words that end nothing",
             "# exit 0\necho 'exit 0' \"then exit 0 || uname\"\n"
             "cat <<EOF\nexit 0\nEOF\nawk '{ exit }' file\n", []),
            ("a bare exit 0", 'echo "skipped"\nexit 0\n',
             ["probe:2: `exit 0` says neither"]),
            ("an exit with no status", "true\nexit\n", ["`exit` says neither"]),
            ("a status a variable holds", 'exit "$status"\n', ["says neither"]),
            ("an exit after a test",
             '[[ -n "${SCE_FLEET_CACHE:-}" ]] || { echo skipped; exit 0; }\n',
             ["`exit 0` says neither"]),
            ("an exit in an arm of a case",
             'case "$1" in\n    a | b) exit 0 ;;\n    *) run ;;\nesac\n',
             ["probe:2: `exit 0` says neither"]),
            ("a requirement with a way out of its own",
             "sce_gate_requires_tool node emsdk || exit 0\n",
             ["its status decides nothing", "`exit 0` says neither"]),
            ("a requirement asked in an if",
             "if ! sce_gate_requires_tool node emsdk; then\n    build\nfi\n",
             ["its status decides nothing"]),
            ("a requirement in a substitution",
             'found="$(sce_gate_requires_tool node emsdk)"\n',
             ["inside a substitution"]),
            ("a skip in a subshell", "( cd part && sce_gate_skip none )\n",
             ["sce_gate_skip in a subshell or a pipeline"]),
            ("a skip in a pipeline", "sce_gate_skip none | cat\n",
             ["sce_gate_skip in a subshell or a pipeline"]),
            ("a tool that is not here, judged",
             "command -v node >/dev/null 2>&1 \\\n"
             '    || sce_gate_judged "there is no node"\n',
             ["because a tool is not here"]),
            ("a tool that is not here, in a block",
             'if ! command -v node >/dev/null; then\n    if (( LOUD )); then\n'
             '        sce_gate_judged "there is no node"\n    fi\nfi\n',
             ["probe:3: `sce_gate_judged` is reached because a tool"]),
            ("a tool that is not here, in the else",
             "if command -v node; then\n    run\nelse\n"
             '    sce_gate_judged "there is no node"\nfi\n',
             ["because a tool is not here"]),
            ("a tool that is not here ends a part",
             "part() {\n    command -v node >/dev/null || return 0\n    run\n}\n",
             ["probe:2: `return` is reached because a tool"]),
            ("a host, judged",
             'if [[ "$(uname -s)" != Linux ]]; then\n'
             '    sce_gate_judged "this is no Linux"\nfi\n', ["because of the host"]),
            ("a host in a case",
             'case "$OSTYPE" in\n    linux*) ;;\n'
             '    *) sce_gate_judged "this is no Linux" ;;\nesac\n',
             ["because of the host"]),
            ("an unset variable, judged",
             'if [[ -z "${SCE_FLEET_CACHE:-}" ]]; then\n'
             '    sce_gate_judged "no cache is named"\nfi\n',
             ["because SCE_FLEET_CACHE is not set"]),
            ("an unset variable, on one line",
             '[[ -n "$SCE_FLEET_CACHE" ]] || sce_gate_judged "no cache is named"\n',
             ["because SCE_FLEET_CACHE is not set"]),
            ("a variable that defaults to itself",
             'SCE_FLEET_CACHE="${SCE_FLEET_CACHE:-}"\n'
             '[[ -n "$SCE_FLEET_CACHE" ]] || sce_gate_judged "no cache is named"\n',
             ["because SCE_FLEET_CACHE is not set"]),
            ("a quote that does not close", "echo 'said\n", ["cannot be read"]),
            ("a block that does not close", "if true; then\n    run\n",
             ["cannot be read"]),
            ("a backquote", "echo `uname`\n", ["cannot be read"])):
        found = gate_end_failures("probe", text)
        if len(found) != len(wanted) \
                or any(w not in f for w, f in zip(wanted, found)):
            failures.append(f"gate-ends: {label} gave {found}, not {wanted}")

    # a-gate-with-nothing-to-judge-is-no-unit-and-no-pass ("A gate with nothing
    # to judge"). Four readings: the declarations of the table, and of tables
    # of the case's own that break each rule; what `--all`, a change and a
    # landing select, given the subject and not; a plan of the gate by name;
    # and the gate library's own words, by which such a gate skips. Red when a
    # selection holds the gate without its subject or drops it in silence, when
    # its unit is not given the variable, when a plan of it by name passes or
    # waits for a machine, or when the library lets it go on.
    cases += 1

    def subject_script_of(slug):
        path = gate_script(repo_root, slug)
        return script_code(path) if path.is_file() else ""

    failures.extend(f"nothing-to-judge: {f}"
                    for f in subject_failures(GATES, subject_script_of))
    subject_words = "which names the thing this gate judges, on a machine that has it"
    subject_gate = {"nothing_to_judge_without": {"PROBE_THING": subject_words},
                    "caller_env": ["PROBE_THING", "PROBE_PART"]}
    ranges_gate = {"nothing_to_judge_without": {RANGES_VARIABLE: subject_words},
                   "commits": ["CHANGES"]}
    for label, spec, others, wanted in (
            ("a subject the caller gives", subject_gate, {}, []),
            ("the commits of a change", ranges_gate, {}, []),
            ("a gate that always judges", {}, {}, []),
            ("no words", {**subject_gate, "nothing_to_judge_without":
                          {"PROBE_THING": "which is"}}, {}, ["maps each variable"]),
            ("a name that is no variable",
             {"nothing_to_judge_without": {"probe": subject_words}}, {},
             ["maps each variable"]),
            ("a unit that is not given the name",
             {"nothing_to_judge_without": {"PROBE_THING": subject_words}}, {},
             ["its caller_env does not name it"]),
            ("commits no unit is handed",
             {"nothing_to_judge_without": {RANGES_VARIABLE: subject_words}}, {},
             ["does not declare commits=['CHANGES']"]),
            ("an image not handed the name", {**subject_gate, "container": "c",
                                              "container_env": ["PROBE_THING"]},
             {}, ["not handed ['PROBE_PART']"]),
            ("a caller_env that is no list of names", {"caller_env": "PROBE"}, {},
             ["non-empty list of variables"]),
            ("another gate's dependency", subject_gate,
             {"near": {"deps": ["probe"]}, "far": {"deps": ["near"]}},
             ["['far', 'near'] depend on probe"]),
            ("a discharge", {**subject_gate, "discharges_obligations": True}, {},
             ["would stand undischarged"]),
            ("an action's oracles", {**subject_gate, "oracles_written_by": "act"},
             {}, ["judges what an action writes or checks"])):
        table = {"probe": spec, **others}
        found = subject_failures(
            table, lambda slug, table=table: "sce_gate_requires_subject"
            if "nothing_to_judge_without" in table[slug] else "", {})
        if len(found) != len(wanted) \
                or any(w not in f for w, f in zip(wanted, found)):
            failures.append(f"nothing-to-judge: {label} gave {found}, not {wanted}")
    for label, table, code, pairs, wanted in (
            ("a script that does not ask", {"probe": subject_gate}, "true", {},
             "never calls sce_gate_requires_subject"),
            ("a script that asks for nothing declared", {"probe": {}},
             "sce_gate_requires_subject", {}, "declares no nothing_to_judge_without"),
            ("an action's check", {"probe": subject_gate},
             "sce_gate_requires_subject", {"act": "probe"},
             "judges what an action writes or checks")):
        found = subject_failures(table, lambda _slug, code=code: code, pairs)
        if len(found) != 1 or wanted not in found[0]:
            failures.append(f"nothing-to-judge: {label} gave {found}, not one "
                            f"that says {wanted!r}")

    # The live table's own gates, asked as the hook, a hand and bx ask.
    of_commits = {s for s in GATES if RANGES_VARIABLE
                  in GATES[s].get("nothing_to_judge_without", {})}
    if not unsupplied or not of_commits:
        failures.append("nothing-to-judge: no gate has nothing to judge without "
                        "a variable of its caller or without the commits of a "
                        "change, so what follows reads nothing; pick others")
    caller_names = sorted(gate_table.caller_subjects(GATES))
    told = [word for name in caller_names for word in ("--given", name)]
    commits = ("--changed-in", "HEAD..HEAD")

    def planned_gates(text):
        units = {}
        for unit in (json.loads(ln) for ln in text.splitlines() if ln.strip()):
            units[unit_gate(unit["name"])] = unit
        return units

    every = ("--plan", "--rust", "1.0.0", "--all")
    for label, argv, values, held, left in (
            ("a plan given nothing", every, {}, set(), unsupplied | of_commits),
            ("a plan told of the names", (*every, *told), {}, unsupplied,
             of_commits),
            ("a plan whose environment sets the names", every,
             dict.fromkeys(caller_names, "x"), unsupplied, of_commits),
            ("a plan whose environment sets them to nothing", every,
             dict.fromkeys(caller_names, ""), set(), unsupplied | of_commits),
            ("a plan of a range", (*every, *commits), {}, of_commits, unsupplied),
            ("a plan whose environment alone names a range", every,
             {RANGES_VARIABLE: "a..b"}, set(), unsupplied | of_commits),
            ("a landing handed no range", (*every, "--landing"), {}, of_commits,
             unsupplied),
            ("a run given nothing", ("--all",), {}, set(),
             unsupplied | of_commits),
            ("a run whose environment sets the names", ("--all",),
             dict.fromkeys(caller_names, "x"), unsupplied, of_commits),
            ("a run of a range", ("--all",), {RANGES_VARIABLE: "a..b"},
             of_commits, unsupplied)):
        with environment(gate_table.subject_names(GATES), values):
            status, text, err = cli(*argv)
        units = planned_gates(text) if "--plan" in argv else \
            dict.fromkeys(text.split(), {})
        said = {s for s in GATES
                if f"it has nothing to judge: {s}: it was given no " in err}
        if status != 0 or not held <= set(units) or left & set(units) \
                or said != left:
            failures.append(
                f"nothing-to-judge: {label} ended {status}, holding "
                f"{sorted((held | left) & set(units))} and naming {sorted(said)} "
                f"as left out; it holds {sorted(held)} and names {sorted(left)}")
        for slug in unsupplied & set(units) if "--plan" in argv else ():
            if units[slug].get("env") != sorted(GATES[slug]["caller_env"]) \
                    or "argv" not in units[slug]:
                failures.append(
                    f"nothing-to-judge: {label} plans {slug} as {units[slug]}, "
                    f"without the variables of its caller by name")
    for slug in sorted(unsupplied | of_commits):
        status, text, _ = cli("--plan", "--rust", "1.0.0", "--named", slug)
        units = [json.loads(ln) for ln in text.splitlines() if ln.strip()]
        known = units[0].get("result", {}) if units else {}
        if status != 0 or [u["name"] for u in units] != [slug] \
                or known.get("exit") != KNOWN_UNMEASURED \
                or known.get("unmeasured") is not True \
                or "it was given no " not in known.get("note", ""):
            failures.append(f"nothing-to-judge: a plan of {slug} by name ended "
                            f"{status} with {units}, not one unit that is not "
                            f"measured and says why")
    for name in ("PROBE_THING", RANGES_VARIABLE):
        status, text, err = cli(*every, "--given", name)
        if status != 2 or text.strip() or name not in err:
            failures.append(f"nothing-to-judge: --given {name} ended {status} and "
                            f"planned {len(text.splitlines())} unit(s); it is no "
                            f"variable a caller gives a gate to judge")

    def asked_table(*argv):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            status = gate_table.main(list(argv))
        return status, out.getvalue().split("\n")[:-1]

    for values, wanted in (({}, []), (dict.fromkeys(caller_names, "x"), caller_names),
                           (dict.fromkeys(caller_names, ""), []),
                           ({RANGES_VARIABLE: "a..b"}, [])):
        with environment(gate_table.subject_names(GATES), values):
            answer = asked_table("given")
        if answer != (0, wanted):
            failures.append(f"nothing-to-judge: gate_table.py given answers "
                            f"{answer} where {sorted(values)} are set to "
                            f"{sorted(set(values.values()))}, not {wanted}")
    subject_probe = ('source scripts/gates/lib.sh; SCE_GATE_SLUG="$1"; '
                     'sce_gate_requires_subject; exit 9')
    for slug in sorted(unsupplied | of_commits):
        name = next(iter(GATES[slug]["nothing_to_judge_without"]))
        for values, wanted in (({}, 0), ({"SCE_GATE_LANDING": "1"},
                                         UNIT_COULD_NOT_RUN), ({name: "x"}, 9)):
            with environment({*gate_table.subject_names(GATES),
                              "SCE_GATE_LANDING"}, values):
                ran = subprocess.run(["bash", "-c", subject_probe, "bash", slug],
                                     cwd=repo_root, capture_output=True,
                                     text=True, check=False)
            if ran.returncode != wanted or (
                    wanted != 9 and f"it was given no {name}" not in ran.stderr):
                failures.append(
                    f"nothing-to-judge: the gate library, for {slug} given "
                    f"{values}, ended {ran.returncode}, not {wanted}: "
                    f"{ran.stderr.strip()}")

    # a-lane-that-judges-commits-has-commits-or-is-red. The lane of a gate with
    # nothing to judge without the commits of a change hands it some or fails
    # ("A gate with nothing to judge"). Two readings: the lines of every
    # workflow that run such a gate, and lines of the case's own; and the step
    # that resolves a lane's range, run as it stands in the workflow over a
    # repository made here, with a `gh` that gives the listing's answer, for
    # each event and each way its base can be missing. Red when a call hands the
    # gate no commits or can be passed over, when a run that found no commit
    # ends 0, or when the step takes a word of the event as shell.
    cases += 1
    lanes = workflow_texts(repo_root)
    found, calls = commitless_lane_failures(lanes, GATES)
    failures.extend(f"lane-commits: {f}" for f in found)
    if calls < len(of_commits):
        failures.append(f"lane-commits: the workflows run the gates of commits "
                        f"{sorted(of_commits)} on {calls} line(s), so the scan "
                        f"reads less than one lane of each")
    for label, step, wanted in (
            ("a gate handed commits",
             ['run: scripts/gate probe --change-set "$RANGE"'], []),
            ("a gate named alone", ["run: scripts/gate probe"], ["no commits"]),
            ("an option with no commits after it",
             ["run: scripts/gate probe --change-set"], ["no commits"]),
            ("a step that may be passed over",
             ["if: steps.range.outputs.range != ''",
              'run: scripts/gate probe --change-set "$RANGE"'], ["an `if:`"]),
            ("another gate", ["run: scripts/gate other"], []),
            ("a comment", ["# scripts/gate probe skips", "run: true"], [])):
        found, _ = commitless_lane_failures(
            {"lane.yml": ["      - name: a step", *(f"        {s}" for s in step)]},
            {"probe": ranges_gate, "other": {}})
        if len(found) != len(wanted) \
                or any(w not in f for w, f in zip(wanted, found)):
            failures.append(f"lane-commits: {label} gave {found}, not {wanted}")

    with tempfile.TemporaryDirectory() as scratch, fixture_git_environment():
        history, tools = Path(scratch, "history"), Path(scratch, "bin")
        history.mkdir()
        tools.mkdir()
        listing = tools / "gh"
        listing.write_text('#!/bin/sh\nprintf \'%s\' "$PROBE_LISTING"\n'
                           'exit "$PROBE_GH_ENDS"\n', encoding="utf-8")
        listing.chmod(0o755)
        fixture_git(history, "init", "-q")
        empty_tree = fixture_git(history, "write-tree")
        root = fixture_git(history, "commit-tree", empty_tree, "-m", "root")
        middle = fixture_git(history, "commit-tree", empty_tree, "-p", root,
                             "-m", "middle")
        tip = fixture_git(history, "commit-tree", empty_tree, "-p", middle,
                          "-m", "tip")
        fixture_git(history, "update-ref", "refs/heads/lane", tip)
        taken = Path(scratch, "taken")
        event = {"GH_TOKEN": "none", "REPOSITORY": "owner/name", "BRANCH": "lane",
                 "TIP": tip, "EVENT": "", "PUSHED_FROM": "",
                 "PULL_REQUEST_BASE": "", "DISPATCHED_BASE": ""}
        no_range, no_commit = "No range to judge", "No commit to judge"
        asked = (
            ("a push after a verdict", {"EVENT": "push", "PROBE_LISTING": root,
                                        "PUSHED_FROM": middle}, root, None),
            ("a push with no verdict before it",
             {"EVENT": "push", "PUSHED_FROM": middle}, middle, None),
            ("a push of a new branch",
             {"EVENT": "push", "PUSHED_FROM": "0" * 40}, None, no_range),
            ("a push from a commit the clone lacks",
             {"EVENT": "push", "PUSHED_FROM": "f" * 40}, None, no_range),
            ("a push whose listing failed",
             {"EVENT": "push", "PUSHED_FROM": middle, "PROBE_GH_ENDS": "4"},
             None, ""),
            ("a push of the commit already judged",
             {"EVENT": "push", "PROBE_LISTING": tip}, None, no_commit),
            ("a pull request",
             {"EVENT": "pull_request", "PULL_REQUEST_BASE": root}, root, None),
            ("a pull request that names no base", {"EVENT": "pull_request"}, None,
             no_range),
            ("a dispatch by a commit's id",
             {"EVENT": "workflow_dispatch", "DISPATCHED_BASE": middle}, middle,
             None),
            ("a dispatch by a name",
             {"EVENT": "workflow_dispatch", "DISPATCHED_BASE": "lane~2"}, root,
             None),
            ("a dispatch that names no base", {"EVENT": "workflow_dispatch"},
             None, no_range),
            ("a dispatch by an option",
             {"EVENT": "workflow_dispatch", "DISPATCHED_BASE": "--all"}, None,
             no_range),
            ("a dispatch by a word of shell",
             {"EVENT": "workflow_dispatch",
              "DISPATCHED_BASE": f"$(touch {taken})'; touch {taken}; '"}, None,
             no_range),
            ("a dispatch from its own tip",
             {"EVENT": "workflow_dispatch", "DISPATCHED_BASE": "lane"}, None,
             no_commit),
            ("an event the lane does not know",
             {"EVENT": "schedule", "PUSHED_FROM": middle}, None, no_range))
        for rel in sorted({f".github/workflows/{name}" for slug in of_commits
                           for name in GATES[slug].get("workflows", [])}):
            try:
                variables, script = step_script(lanes.get(rel, []),
                                                "Resolve the range")
            except ValueError as exc:
                failures.append(f"lane-commits: {rel}: {exc}, so nothing says "
                                f"which commits it judges")
                continue
            if variables != set(event) or "${{" in script:
                failures.append(
                    f"lane-commits: {rel} resolves its range from "
                    f"{sorted(variables)}, and this case gives {sorted(event)}; "
                    f"its script reads an event through `env` alone")
                continue
            for label, values, base, said in asked:
                resolved = Path(scratch, "resolved")
                resolved.write_text("", encoding="utf-8")
                ran = subprocess.run(
                    ["bash", "-e", "-c", script], cwd=history, check=False,
                    capture_output=True, text=True,
                    env={**os.environ, **event, "PROBE_LISTING": "",
                         "PROBE_GH_ENDS": "0", **values,
                         "GITHUB_OUTPUT": str(resolved),
                         "PATH": f"{tools}{os.pathsep}{os.environ['PATH']}"})
                wrote = resolved.read_text(encoding="utf-8")
                right = (ran.returncode == 0 and wrote == f"range={base}..{tip}\n"
                         if said is None else
                         ran.returncode != 0 and not wrote and said in ran.stdout)
                if not right or taken.exists():
                    failures.append(
                        f"lane-commits: {rel}, for {label}, ended "
                        f"{ran.returncode} and resolved {wrote.strip()!r}, not "
                        + (f"{base}..{tip}" if said is None else
                           f"red with no range, saying {said!r}")
                        + f": {(ran.stdout + ran.stderr).strip()}")

    # a-tip-brings-the-formal-modules-its-semantics-writes. What the hook asks
    # of the tip of each ref it publishes (formal-modules-gate.sh), run over
    # repositories made here of the semantics this checkout lists and of modules
    # of the case's own, so what it answers of the checkout's modules is not
    # read. Red when a module another semantics wrote is passed, whichever
    # listed module moved; when one the commit's semantics wrote, or a person
    # did, is refused; when a commit with no docs/formal is; when a list that
    # cannot be read passes; or when the refusal leaves out what to run or how
    # the modules are committed.
    cases += 1
    semantics = "sce-build/src/formal/semantics.rs"
    list_text = (repo_root / semantics).read_text(encoding="utf-8")
    listed_modules = re.findall(r'^    "(\w+)" => "([\w./-]+)",$', list_text, re.M)
    own_semantics = {path: (repo_root / path).read_bytes() for _, path in listed_modules}
    own_digest = hashlib.sha256(b"".join(
        name.encode() + b"\0" + own_semantics[path] + b"\0"
        for name, path in listed_modules)).hexdigest()
    if len(listed_modules) < 2:
        failures.append(f"formal-modules: {semantics} lists {listed_modules}, so the "
                        f"case moves no module of the semantics")

    def generated_module(name: str, digest: str) -> bytes:
        named = f"\\* sce-semantics-sha256: {digest}\n" if digest else ""
        return (f"---- MODULE {name} ----\n\\* m.scxml, written by `sce-codegen\n"
                f"\\* model`: regenerate it, never edit it.\n{named}"
                f"EXTENDS AppendixD\n====\n").encode()

    by_hand = (b"---- MODULE Hand ----\n\\* A model a person wrote.\nEXTENDS Naturals\n"
               b"\\* sce-semantics-sha256: 0\n====\n")
    current_tip = {semantics: list_text.encode(), **own_semantics,
                   "docs/formal/Hand.tla": by_hand,
                   "docs/formal/M.tla": generated_module("M", own_digest)}
    without_list = list_text.replace("semantics_modules! {\n", "other_modules! {\n")
    how = ("bx --action regen-trees", "- Spec: <why>", "formal isolation")
    stale_module = ("docs/formal/M.tla names " + own_digest[:12], *how)
    unread = ("could not be", "is not pushed")
    with tempfile.TemporaryDirectory() as scratch, fixture_git_environment():
        for at, (label, tip_files, said) in enumerate((
                ("a commit with no docs/formal", {"notes.txt": b"a change\n"}, ()),
                ("modules the commit's semantics wrote", current_tip, ()),
                *((f"{path} moved without its modules",
                   {**current_tip, path: own_semantics[path] + b"\\* moved\n"},
                   stale_module) for _, path in listed_modules),
                ("a generated module that names no semantics",
                 {**current_tip, "docs/formal/N.tla": generated_module("N", "")},
                 ("docs/formal/N.tla names no semantics", *how)),
                ("a list that cannot be read",
                 {**current_tip, semantics: without_list.encode()}, unread),
                ("a listed module the commit lacks",
                 {path: held for path, held in current_tip.items()
                  if path != listed_modules[-1][1]}, unread))):
            tip = Path(scratch, str(at))
            for rel, held in tip_files.items():
                (tip / rel).parent.mkdir(parents=True, exist_ok=True)
                (tip / rel).write_bytes(held)
            fixture_git(tip, "init", "-q")
            fixture_git(tip, "add", "-A")
            fixture_git(tip, "commit", "-q", "-m", "a tip")
            ran = subprocess.run(
                ["bash", "-c", 'set -euo pipefail; source "$1"; '
                               'formal_modules_gate_commit "$2" refs/bx-land/main/items/1',
                 "bash", str(repo_root / "tools/git-hooks/formal-modules-gate.sh"),
                 fixture_git(tip, "rev-parse", "HEAD")],
                cwd=tip, check=False, capture_output=True, text=True)
            right = (ran.returncode == 1 and all(word in ran.stderr for word in said)
                     and "docs/formal/Hand.tla" not in ran.stderr
                     if said else ran.returncode == 0 and not ran.stderr)
            if not right:
                failures.append(
                    f"formal-modules: {label} ended {ran.returncode}, not "
                    + (f"1 saying {said}" if said else "0 saying nothing")
                    + f": {ran.stderr.strip()}")

    # every-rust-toolchain-is-declared-pinned-and-named-by-its-units. The
    # tables, the pins, the packages' rust-version lines and the units that
    # need each table, held to one another (see "The Rust toolchains bx.toml
    # declares" above).
    cases += 1
    failures.extend(f"rust-toolchains: {f}" for f in rust_toolchain_failures(repo_root))

    # the-go-release-is-declared-pinned-and-named-by-its-units. The table, the
    # go.mod lines, the install's digest, the runs that choose the release and
    # the units that start go, held to one another (see "The Go release bx.toml
    # declares" above).
    cases += 1
    failures.extend(f"go-toolchain: {f}" for f in go_toolchain_failures(repo_root))

    # a-go-is-chosen-without-starting-it. The runner chooses the Go of every
    # gate, and a go it started for that would write the account's telemetry
    # counters in every unit, whose pass bx then keeps for none of them ("A GO
    # IS CHOSEN WITHOUT STARTING IT" in scripts/lib/go_toolchain.sh). Each go
    # here is a stub that says it was started. The declared release is chosen
    # where the tree at its place states it, and not where that tree states
    # another, states none, or is not there; then the go on PATH runs, named
    # with the release its own tree states.
    cases += 1
    go_release = re.search(r"^go (\S+)$", (repo_root / GO_VERSION_FILE).read_text(
        encoding="utf-8"), re.M).group(1)
    for label, at_place, on_path, status, said in (
            ("the declared tree", f"go{go_release}\ntime 2024-08-07T19:21:44Z\n",
             "go0.0.1\n", 0, f"probe: go{go_release} from "),
            ("a VERSION with no line end", f"go{go_release}", "go0.0.1\n", 0,
             f"probe: go{go_release} from "),
            ("a tree of another release", f"go{go_release}1\n", "go0.0.1\n", 1,
             "(go 0.0.1), the go on PATH"),
            ("a tree that states no release", None, "go0.0.1\n", 1,
             "(go 0.0.1), the go on PATH"),
            ("no tree, and a go of no stated release", "", None, 1,
             "(go of a release its tree does not state), the go on PATH")):
        with tempfile.TemporaryDirectory() as scratch:
            home, own = Path(scratch, "home"), Path(scratch, "own")
            started = Path(scratch, "started")
            place = home / ".local/share/go" / go_release
            for tree, version in ((place, at_place), (own, on_path)):
                if version == "":
                    continue
                (tree / "bin").mkdir(parents=True)
                (tree / "bin/go").write_text(
                    f'#!/bin/sh\necho started >>"{started}"\n', encoding="utf-8")
                (tree / "bin/go").chmod(0o755)
                if version is not None:
                    (tree / "VERSION").write_text(version, encoding="utf-8")
            # On PATH by a link, as a distribution puts it.
            linked = Path(scratch, "linked")
            linked.mkdir()
            (linked / "go").symlink_to(own / "bin/go")
            env = {key: value for key, value in os.environ.items()
                   if key not in ("GOTOOLCHAIN", "GOROOT")}
            env.update(HOME=str(home),
                       PATH=f"{linked}{os.pathsep}{os.environ['PATH']}")
            ran = subprocess.run(
                ["bash", "-c", 'set -euo pipefail; source "$1"; rc=0; '
                               'sce_go_select probe || rc=$?; '
                               'printf "%s %s\\n" "$rc" "$(command -v go)"',
                 "bash", str(repo_root / GO_TOOLCHAIN_LIB)],
                env=env, check=False, capture_output=True, text=True)
            chosen = place / "bin/go" if status == 0 else linked / "go"
            if ran.returncode != 0 or ran.stdout != f"{status} {chosen}\n" \
                    or said not in ran.stderr or started.exists():
                failures.append(
                    f"go-toolchain-chosen: {label}: ended {ran.returncode} with "
                    f"{ran.stdout.strip()!r}, not '{status} {chosen}'"
                    f"{', and started a go' if started.exists() else ''}: "
                    f"{ran.stderr.strip()}")

    # the-go-check-refuses-a-drifted-declaration. Its silence above is a reading
    # only if it refuses a table that misses a unit, names one for nothing, or
    # reads another file, and the absence of the table; and only if the scan
    # finds the gates whose scripts run go.
    cases += 1
    go_tables = bx_tool_tables(repo_root)
    go_names = [n for n, s in go_tables.items()
                if GO_TOOLCHAIN_INSTALL in s.get("install", "")]

    def go_drifted(edit):
        return {n: (edit(dict(s)) if n in go_names else s)
                for n, s in go_tables.items()}

    for label, edit_spec, want_refused in (
            ("as declared", lambda s: s, False),
            ("without w3c-go",
             lambda s: {**s, "needed_by": [e for e in s.get("needed_by", [])
                                           if e != "w3c-go"]}, True),
            ("naming clippy", lambda s: {**s, "needed_by": s.get("needed_by", [])
                                         + ["clippy"]}, True),
            ("without the CBOR pin's run",
             lambda s: {**s, "needed_by": [e for e in s.get("needed_by", [])
                                           if "capture_cbor_pin" not in e]}, True),
            ("reading another go.mod",
             lambda s: {**s, "version_file": "backends/go/runtime/go.mod"}, True)):
        refused = bool(go_toolchain_failures(repo_root, tables=go_drifted(edit_spec)))
        if refused != want_refused:
            failures.append(f"go-toolchain-refuses: the table {label} was "
                            f"{'refused' if refused else 'passed'}")
    go_commands = bx_action_runs(repo_root, "commands")
    unchosen = {name: (run.replace("sce_go_select verify || true; ", "")
                       if name in GO_COMMANDS else run)
                for name, run in go_commands.items()}
    if unchosen == go_commands \
            or not go_toolchain_failures(repo_root, commands=unchosen):
        failures.append("go-toolchain-refuses: a [commands.verify] that does not "
                        "choose the declared Go on its line was passed")
    absent = {n: s for n, s in go_tables.items() if n not in go_names}
    if not go_toolchain_failures(repo_root, tables=absent):
        failures.append("go-toolchain-refuses: no Go table was passed")
    setup_go_fixture = [
        "    - name: Setup Go",
        "      uses: actions/setup-go@" + "e" * 40 + " # v7.0.0",
        "      with:",
        f"        go-version-file: {GO_VERSION_FILE}",
        "    - name: Setup Go",
        "      uses: actions/setup-go@" + "e" * 40 + " # v7.0.0",
        "      with:",
        "        go-version: '1.23'",
        "    - name: Setup Go",
        "      uses: actions/setup-go@" + "e" * 40 + " # v7.0.0",
        "    - name: Next",
        "      run: echo uses: actions/setup-go@v5",
    ]
    flagged = [re.match(r"f:(\d+) ", f).group(1)
               for f in setup_go_failures(setup_go_fixture, "f")]
    if flagged != ["6", "10"]:
        failures.append(f"go-toolchain-refuses: of the fixture's setup-go steps, "
                        f"lines 6 and 10 read no go-version-file, line 2 does and "
                        f"line 12 is a command, not a step; the reader flagged "
                        f"{flagged}")
    scanned = go_gates_by_scan(repo_root)
    if not {"forge-go", "w3c-go"} <= scanned:
        failures.append(f"go-toolchain-refuses: the scan for go commands found "
                        f"{sorted(scanned)}, not forge-go and w3c-go, whose scripts "
                        f"run `go test`")

    # a-formal-judge-that-judged-nothing-is-read-in-one-place. Every gate that
    # runs a judge, and the shapes the check must refuse: a judge whose status
    # no helper reads, and an arm of the gate's own for one of the statuses.
    cases += 1
    formal_gates = []
    for slug in sorted(GATES):
        path = gate_script(repo_root, slug)
        if not path.is_file():
            continue
        code = script_code(path)
        if FORMAL_JUDGE.search(code):
            formal_gates.append(slug)
        failures.extend(f"formal-judge-status: {f}"
                        for f in formal_judge_status_failures(code, f"scripts/gates/{slug}.sh"))
    if not {"formal-symbolic", "formal-traces", "formal-models"} <= set(formal_gates):
        failures.append(f"formal-judge-status: the scan for formal judges found "
                        f"{formal_gates}, not the gates that run them")
    judged = 'target/debug/sce-codegen formal models || status=$?\n'
    installed = ('target/debug/sce-codegen formal install --tool java || install=$?\n'
                 'case "$install" in\n    0) ;;\n    15) sce_gate_cannot_run "x" ;;\nesac\n')
    helper = 'sce_gate_judge_ran "$status" "x"\n'
    for label, code, want_refused in (
            ("read by the helper", installed + judged + helper, False),
            ("read by nothing", installed + judged, True),
            ("read by an arm beside the helper",
             judged + helper + 'case "$status" in\n    15) exit 3 ;;\nesac\n', True),
            ("read by an arm of several",
             judged + helper + 'case "$status" in\n    15|16) exit 3 ;;\nesac\n', True),
            ("of a judge that runs no tool",
             'target/debug/sce-codegen formal isolation a..b || status=$?\n', False)):
        if bool(formal_judge_status_failures(code, "f")) != want_refused:
            failures.append(f"formal-judge-status: a status {label} was "
                            f"{'passed' if want_refused else 'refused'}")

    # the-arm-compiler-is-declared-pinned-and-run-by-its-gate. The table, the
    # install's digests, the gate's PATH, the gate's image and the budget, held
    # to one another (see "The ARM compiler bx.toml declares" above).
    cases += 1
    failures.extend(f"arm-toolchain: {f}" for f in arm_toolchain_failures(repo_root))

    # a-gate-image-holds-the-pins-its-gate-reads. A gate reads a tool's release
    # from the line of an install script that pins it (`X_REV="..."` in
    # `scripts/install_<tool>.sh`), and in an image the tool is the image's,
    # named there by version (ADR 0145, D3). The pin then has two homes, and a
    # release moved in one alone would be a gate that looks for one build and
    # runs another; the image's copy is held to the script's here. Derived from
    # the gate's own code, so a gate that starts reading a pin tomorrow is held
    # without an edit here.
    cases += 1
    pins_held = 0
    for slug, spec in sorted(GATES.items()):
        containerfile = spec.get("container")
        script = gate_script(repo_root, slug)
        if not isinstance(containerfile, str) or not script.is_file() \
                or not (repo_root / containerfile).is_file():
            continue
        code = script_code(script)
        image_code = script_code(repo_root / containerfile)
        for install in sorted(set(re.findall(r"scripts/install_\w+\.sh", code))):
            install_path = repo_root / install
            if not install_path.is_file():
                continue
            pins = re.findall(r'^([A-Z][A-Z0-9_]*_REV)="([^"]+)"$',
                              install_path.read_text(encoding="utf-8"), re.M)
            for var, value in pins:
                if var not in code:
                    continue
                pins_held += 1
                if value not in image_code:
                    failures.append(
                        f"image-pins: {slug} reads {var}={value} from {install} "
                        f"and runs in the image {containerfile} builds, which "
                        f"names no {value}: the gate would look for one release "
                        f"and run whatever the image installed")
    if pins_held == 0:
        failures.append(
            "image-pins: no gate in an image reads a pin from an install script, "
            "so this case read nothing; c11-mcu reads ARM_GNU_TOOLCHAIN_REV")

    # the-arm-check-refuses-a-drifted-declaration. Its silence above is a
    # reading only if it refuses a table needed by more than the gate, one that
    # checks a version any build prints, one that reads no release, and the
    # absence of the table.
    cases += 1
    arm_tables = bx_tool_tables(repo_root)
    arm_names = [n for n, s in arm_tables.items()
                 if ARM_TOOLCHAIN_INSTALL in s.get("install", "")]

    def arm_drifted(edit):
        return {n: (edit(dict(s)) if n in arm_names else s)
                for n, s in arm_tables.items()}

    for label, edit_spec, want_refused in (
            ("as declared", lambda s: s, False),
            ("needed by every gate", lambda s: {**s, "needed_by": ["scripts/gate"]}, True),
            ("checking the version any build prints",
             lambda s: {**s, "check": "13.2.1"}, True),
            ("reading another line",
             lambda s: {**s, "version_pattern": '^GO_REV="([0-9.]+)"'}, True)):
        refused = bool(arm_toolchain_failures(repo_root, tables=arm_drifted(edit_spec)))
        if refused != want_refused:
            failures.append(f"arm-toolchain-refuses: the table {label} was "
                            f"{'refused' if refused else 'passed'}")
    if not arm_toolchain_failures(
            repo_root, tables={n: s for n, s in arm_tables.items() if n not in arm_names}):
        failures.append("arm-toolchain-refuses: no ARM compiler table was passed")

    # a-link-to-the-distribution-is-not-a-tool. No tool table installs by
    # linking a file under /usr (bx RFC 0009, section 4.8): its bytes are apt's.
    # The fixture shows the reader refuses the shape the ARM tools had until
    # 2026-11-21 and passes a pinned install, so its silence on bx.toml is a
    # reading.
    cases += 1
    failures.extend(f"distribution-link: {f}"
                    for f in distribution_link_failures(bx_tool_tables(repo_root)))
    linked = distribution_link_failures({
        "linked": {"install": "mkdir -p {prefix}/bin && ln -s /usr/bin/qemu-system-arm "
                              "{prefix}/bin/qemu-system-arm"},
        "pinned": {"install": "ARM_GNU_TOOLCHAIN_ROOT={prefix} bash "
                              "scripts/install_arm_gnu_toolchain.sh"},
    })
    if len(linked) != 1 or "[platform.linux.tools.linked]" not in linked[0]:
        failures.append(f"distribution-link: of a table linking /usr/bin and a pinned "
                        f"one, the reader refused {linked}")

    # the-release-rustups-proxy-finds-is-installed-once. The check of the table
    # linked into rustup's home answers for the tree above; here it is shown
    # to refuse a table that drifted from rust-toolchain.toml or that only some
    # runs need, and the absence of the table, so its silence above is a reading.
    cases += 1
    proxy_tables = {name: spec for name, spec in bx_tool_tables(repo_root).items()
                    if spec.get("prefix_link") == RUSTUP_PROXY_PLACE}
    proxy_head = RUST_INSTALL_HEAD
    pinned_now = rust_toolchain_file(repo_root)
    for label, edit_spec, want_refused in (
            ("as declared", lambda s: s, False),
            ("a target rust-toolchain.toml does not list",
             lambda s: {**s, "install": s.get("install", "") + " -t aarch64-unknown-none"},
             True),
            ("needed by some runs only", lambda s: {**s, "needed_by": ["scripts/gate"]},
             True)):
        drifted = {name: edit_spec(dict(spec)) for name, spec in proxy_tables.items()}
        refused = bool(rustup_proxy_failures(repo_root, drifted, pinned_now, proxy_head))
        if refused != want_refused:
            failures.append(
                f"rustup-proxy-release: the table {label} was "
                f"{'refused' if refused else 'passed'}")
    if not rustup_proxy_failures(repo_root, {}, pinned_now, proxy_head):
        failures.append("rustup-proxy-release: no table linked into rustup's home "
                        "was passed")

    # every-lane-installs-the-pinned-rust. No lane or script installs or
    # names a Rust channel that moves (see "The Rust a lane installs" above).
    cases += 1
    failures.extend(f"every-lane-installs-the-pinned-rust: {f}"
                    for f in moving_rust_failures(repo_root))
    for key, want in (
            ("x-${{ hashFiles('Cargo.lock', 'sce-build/**/*.rs') }}", ["sce-build/**/*.rs"]),
            ("x-${{ hashFiles('sce-build/src/**') }}", ["sce-build/src/**"]),
            ("x-${{ hashFiles('rust-toolchain.toml') }}-${{ hashFiles('Cargo.lock', 'sce-build/Cargo.toml') }}", [])):
        if key_hashed_sources(key) != want:
            failures.append(f"every-lane-installs-the-pinned-rust: the sources {key!r} "
                            f"hashes read as {key_hashed_sources(key)!r}, not {want!r}")

    # every-lane-keys-its-own-gradle-cache. No two workflows save a Gradle
    # cache under one key (`shared_gradle_cache_keys`). The fixture holds the
    # reader to a shared key it refuses and a shared restore prefix it leaves.
    cases += 1
    gradle_step = lambda key, home="~": [
        "    - name: Cache Gradle",
        "      uses: actions/cache@" + "e" * 40,
        "      with:",
        "        path: |",
        f"          {home}/.gradle/caches",
        f"        key: {key}",
        "        restore-keys: |",
        "          Linux-gradle-",
    ]
    shared, seen = shared_gradle_cache_keys({
        "a.yml": gradle_step("Linux-gradle-h"), "b.yml": gradle_step("Linux-gradle-h")})
    if seen != 2 or len(shared) != 1:
        failures.append(f"every-lane-keys-its-own-gradle-cache: two lanes saving "
                        f"under one key gave {shared!r} from {seen} step(s)")
    apart, _ = shared_gradle_cache_keys({
        "a.yml": gradle_step("Linux-gradle-a-h"), "b.yml": gradle_step("Linux-gradle-b-h")})
    if apart:
        failures.append(f"every-lane-keys-its-own-gradle-cache: two lanes with keys "
                        f"of their own were refused: {apart!r}")
    # The Gradle home of an image a gate runs in is read as one too: a lane
    # that keeps it under another lane's key is the same sharing.
    image_home = "~/.cache/sce-gate-containers/x/home"
    imaged, imaged_seen = shared_gradle_cache_keys({
        "a.yml": gradle_step("Linux-gradle-h", image_home),
        "b.yml": gradle_step("Linux-gradle-h")})
    if imaged_seen != 2 or len(imaged) != 1:
        failures.append(f"every-lane-keys-its-own-gradle-cache: an image's Gradle "
                        f"home under another lane's key gave {imaged!r} from "
                        f"{imaged_seen} step(s)")
    failures.extend(f"every-lane-keys-its-own-gradle-cache: {f}"
                    for f in gradle_cache_failures(repo_root))

    # a-cache-keyed-by-the-run-is-refused. No cache is saved under a key new
    # on every run, and no family keep-one-cache keeps begins another
    # (`per_run_cache_failures`). The fixture holds the reader to each refusal.
    cases += 1
    def cache_job(key, prefix=None):
        lines = ["    - name: Restore",
                 "      uses: actions/cache/restore@" + "e" * 40,
                 "      with:",
                 "        path: ~/.local/thing",
                 f"        key: {key}"]
        if prefix is not None:
            lines += ["    - name: Keep",
                      "      uses: ./.github/actions/keep-one-cache",
                      "      with:",
                      f"        prefix: {prefix}",
                      "        keep: x"]
        return lines
    sha = "${{ github.sha }}"
    content = "${{ hashFiles('a') }}"
    for label, workflows, want in (
            ("keyed by what it holds and kept", {"a.yml": cache_job(f"L-a-{content}", "L-a-")}, 0),
            ("keyed by the run, though kept", {"a.yml": cache_job(f"L-a-{sha}", "L-a-")}, 1),
            ("keyed by the run", {"a.yml": cache_job(f"L-a-{sha}")}, 1),
            ("a family that begins another",
             {"a.yml": cache_job(f"L-{content}", "L-"),
              "b.yml": cache_job(f"L-b-{content}", "L-b-")}, 1)):
        got, _ = per_run_cache_failures(workflows)
        if len(got) != want:
            failures.append(f"a-cache-keyed-by-the-run-is-refused: {label} gave "
                            f"{len(got)} refusal(s), not {want}: {got!r}")
    failures.extend(f"a-cache-keyed-by-the-run-is-refused: {f}"
                    for f in per_run_cache_sweep(repo_root))

    # compile-cache-is-content-addressed. No cache step saves compile output, no
    # lane compiles through a cache past ./.github/actions/compile-cache, and a
    # job that uses it prints what it answered (see "The compile cache"
    # above). The fixture holds the reader to each refusal and to each shape it
    # leaves alone, so the sweep's silence is a reading.
    cases += 1
    def cached(*paths, action="actions/cache"):
        return (["jobs:", "  a:", "    steps:", "    - name: Cache",
                 f"      uses: {action}@" + "e" * 40, "      with:", "        path: |"]
                + [f"          {p}" for p in paths] + ["        key: k"])
    def compiled(*report):
        return (["jobs:", "  a:", "    steps:",
                 "    - name: Compile through the shared compile cache",
                 "      id: compile-cache",
                 "      uses: ./.github/actions/compile-cache",
                 "    - name: Build",
                 "      run: cargo build"] + list(report))
    reported = ["    - name: Report what the compile cache answered",
                "      if: always() && steps.compile-cache.outcome == 'success'",
                "      run: sccache --show-stats"]
    for label, lines, want in (
            ("cargo's registry download",
             cached("~/.cargo/registry/index", "~/.cargo/registry/cache", "~/.cargo/git/db"), 0),
            ("configure state of a CMake tree",
             cached("build/CMakeCache.txt", "build/CMakeFiles", "build_python/_deps"), 0),
            ("a Rust target", cached("~/.cargo/registry", "target"), 1),
            ("an image's Rust target", cached("~/.cache/sce-gate-containers/x/target"), 1),
            ("Swatinem/rust-cache", cached(action="Swatinem/rust-cache"), 1),
            ("a ccache directory", cached("~/.ccache"), 1),
            ("an sccache directory", cached("${{ runner.temp }}/sccache"), 1),
            ("a whole CMake build tree", cached("build_wasm"), 1),
            ("sccache installed past the action",
             ["      - uses: mozilla-actions/sccache-action@" + "e" * 40 + " # v0.0.11"], 1),
            ("ccache installed", ["          sudo apt-get install -y cmake ccache ninja-build"], 1),
            ("ccache in prose", ["      # ccache and ~/.ccache are what this replaced"], 0),
            ("the action, reported", compiled(*reported), 0),
            ("the action, never reported", compiled(), 1),
            ("the action, reported only on success",
             compiled(*[line for line in reported if "if:" not in line]), 1)):
        got, _ = compile_cache_failures({"a.yml": lines})
        if len(got) != want:
            failures.append(f"compile-cache-is-content-addressed: {label} gave "
                            f"{len(got)} refusal(s), not {want}: {got!r}")
    _, users = compile_cache_failures({"a.yml": compiled(*reported),
                                       "b.yml": compiled(*reported)})
    if users != 2:
        failures.append(f"compile-cache-is-content-addressed: two jobs that use the "
                        f"action read as {users}")
    failures.extend(f"compile-cache-is-content-addressed: {f}"
                    for f in compile_cache_sweep(repo_root))

    # every-action-is-named-by-its-commit. No workflow or action runs an
    # action from outside the repository by a tag or a branch (see "The
    # actions a lane runs" above). The fixture holds the line reader to each
    # shape it refuses and each it leaves alone, so a reader that stopped
    # matching cannot pass the sweep below by finding nothing.
    cases += 1
    pin, image_digest = "c" * 40, "d" * 64
    fixture_lines = [
        "      - uses: actions/checkout@v6",
        "        uses: actions/cache@main",
        "    uses: org/repo/.github/workflows/build.yml@v1",
        "      - uses: docker://alpine:3.20",
        f"      - uses: actions/checkout@{pin}",
        '      - uses: "actions/checkout@v6"',
        f"      - uses: actions/checkout@{pin} # v6.1.0",
        f"        uses: actions/cache/save@{pin}  # v5.1.0",
        "      - uses: ./.github/actions/install-rust",
        "      # uses: actions/checkout@v6",
        f"      - uses: docker://alpine@sha256:{image_digest}",
        "        run: echo uses: actions/checkout@v6",
    ]
    refused = [number for number, _ in unpinned_uses(fixture_lines)]
    if refused != [1, 2, 3, 4, 5, 6]:
        failures.append(
            f"every-action-is-named-by-its-commit: the fixture's lines 1-6 name "
            f"an action or an image by a name that moves, or pin one with no "
            f"release beside it, and 7-12 do not; the reader refused {refused}")
    failures.extend(f"every-action-is-named-by-its-commit: {f}"
                    for f in unpinned_action_failures(repo_root))

    # every-workspace-member-inherits-the-workspace-lints. The cfgs a build may
    # set, and the other lint settings of the workspace, reach a member only
    # through the table it inherits.
    cases += 1
    failures.extend(f"every-workspace-member-inherits-the-workspace-lints: {f}"
                    for f in workspace_lint_failures(repo_root))

    # no-crate-a-dependent-compiles-denies-warnings. Warnings are errors in the
    # checks' builds, never in a dependent's (scripts/lib/rust_warnings.sh).
    cases += 1
    fixture_roots = [
        "#![deny(warnings)]",
        "#![forbid(\n    unused,\n    warnings,\n)]",
        "  #![deny(missing_docs, warnings)]",
        "#![deny(clippy::panic)]",
        "//! `#![deny(warnings)]` is refused",
        "#![deny(unsafe_op_in_unsafe_fn)]",
        "#![forbid(unsafe_code)]",
    ]
    caught = [i for i, text in enumerate(fixture_roots) if denies_warnings_in_source(text)]
    if caught != [0, 1, 2]:
        failures.append(
            f"no-crate-a-dependent-compiles-denies-warnings: the fixture's roots 0-2 "
            f"deny the warnings group and 3-6 do not; the reader caught {caught}")
    fixture_levels = ['warnings = "deny"',
                      'warnings = { level = "forbid", priority = -1 }',
                      'warnings = "warn"',
                      'unexpected_cfgs = { level = "deny" }']
    caught = [i for i, line in enumerate(fixture_levels) if WARNINGS_DENIAL_LEVEL.search(line)]
    if caught != [0, 1]:
        failures.append(
            f"no-crate-a-dependent-compiles-denies-warnings: the fixture's lines 0-1 "
            f"deny the warnings group and 2-3 do not; the reader caught {caught}")
    failures.extend(f"no-crate-a-dependent-compiles-denies-warnings: {f}"
                    for f in warnings_denial_failures(repo_root))

    # every-ignored-test-is-named, its readers of the tests compiled or
    # registered only under a condition (`conditional_test_failures`,
    # `option_guarded_test_failures`), whose refusals over the tree the case of
    # that name above reports with the rest of `ignored_test_failures`.
    cases += 1
    # The reader of the conditions a GoogleTest test is compiled under, over each
    # shape it reads: the shape of 2026-12-09 (`#ifdef` with a case in its
    # `#else`), an include guard, a test outside every condition, nesting, an
    # `#if` expression with `defined`, an `#elif` chain, a disjunction, `#if 0`
    # and a directive in a comment.
    fixture_conditions = "\n".join([
        "#ifndef SUITE_H",
        "#define SUITE_H",
        "TEST(Plain, Case) {}",
        "#ifdef SCE_THREAD_SAFE",
        "TEST_F(Queue, Races) {}",
        "#else",
        "TEST_F(Queue, Skips) {}",
        "#endif",
        "#if defined(A) && !defined(B)  // a comment",
        "#ifndef __EMSCRIPTEN__",
        "    TEST(Nested, Case) {}",
        "#endif",
        "#endif",
        "#if defined(R)",
        "TEST(Chain, First) {}",
        "#elif !defined(C)",
        "TEST(Chain, Second) {}",
        "#else",
        "TEST(Chain, Third) {}",
        "#endif",
        "#if defined(X) || defined(Y)",
        "#ifdef Z",
        "TEST(Either, Case) {}",
        "#endif",
        "#else",
        "TEST(Neither, Case) {}",
        "#endif",
        "#if 0",
        "TEST(Never, Case) {}",
        "#endif",
        "// #ifdef COMMENTED",
        "TEST(AfterComment, Case) {}",
        "#endif",
    ])
    read = conditional_tests_in(fixture_conditions)
    expected = [
        ("Queue.Races", "SCE_THREAD_SAFE", 5),
        ("Queue.Skips", "!SCE_THREAD_SAFE", 7),
        ("Nested.Case", "A && !B && !__EMSCRIPTEN__", 11),
        ("Chain.First", "R", 15),
        ("Chain.Second", "!R && !C", 17),
        ("Chain.Third", "!R && C", 19),
        ("Either.Case", "(X || Y) && Z", 23),
        ("Neither.Case", "!(X || Y)", 26),
        ("Never.Case", "0", 29),
    ]
    if read != expected:
        failures.append(
            f"every-ignored-test-is-named: the fixture's source compiles "
            f"{expected} under conditions, and the reader read {read}")
    # The rule over a table that lost the shape of 2026-12-09: a test compiled
    # under a condition no entry names is refused, and so is an entry whose
    # witness the tree does not hold.
    unnamed = [f for f in conditional_test_failures(repo_root, {})
               if "and no gate has that name" in f]
    if len(unnamed) < len({slug for witnesses in CONDITIONAL_TESTS.values()
                           for slug, _, _ in witnesses}):
        failures.append(
            f"every-ignored-test-is-named: over a table of no gates, the "
            f"rule refused {len(unnamed)} witness(es) and should refuse every one")
    # The reader of the test registrations a CMake option that defaults OFF
    # guards, over each shape it reads: an `if` naming the option, `NOT` and
    # an `else` that need it off, an earlier branch of an `elseif` chain, a
    # registering function, an option of another default, a registration
    # inside a function's body, and an `include()` of a file that registers.
    fixture_cmake = {
        "CMakeLists.txt": "\n".join([
            'option(SCE_OFF "a doc (with words)" OFF)',
            "option(SCE_BARE",
            '    "declared over lines, with no default")',
            'option(SCE_ON "on" ON)',
            "function(register_pair NAME)",
            "    add_test(NAME ${NAME} COMMAND true)",
            "endfunction()",
            "if(SCE_OFF)",
            "    add_test(NAME under_off COMMAND true)  # if(SCE_BARE) in a comment",
            "else()",
            "    add_test(NAME under_else COMMAND true)",
            "endif()",
            "if(NOT SCE_OFF AND SCE_ON)",
            "    add_test(NAME under_not COMMAND true)",
            "elseif(SCE_BARE)",
            "    register_pair(through_function)",
            "endif()",
            "if(SCE_ON)",
            "    add_test(NAME under_on COMMAND true)",
            "endif()",
            "if(SCE_BARE AND NOT EMSCRIPTEN)",
            "    include(${CMAKE_CURRENT_SOURCE_DIR}/sub/registers.cmake)",
            "    include(sub/defines_only.cmake)",
            "endif()",
        ]),
        "sub/registers.cmake": "add_test(NAME included COMMAND true)",
        "sub/defines_only.cmake": "\n".join([
            "function(later)",
            "    if(SCE_OFF)",
            "        add_test(NAME in_a_body COMMAND true)",
            "    endif()",
            "endfunction()",
        ]),
    }
    fixture_off, fixture_guarded = option_guarded_tests_in(fixture_cmake)
    expected_guarded = [
        ("SCE_OFF", "CMakeLists.txt", 9, "add_test(under_off)"),
        ("SCE_BARE", "CMakeLists.txt", 16, "register_pair(through_function)"),
        ("SCE_BARE", "CMakeLists.txt", 22,
         "include(${CMAKE_CURRENT_SOURCE_DIR}/sub/registers.cmake)"),
    ]
    if sorted(fixture_off) != ["SCE_BARE", "SCE_OFF"] or fixture_guarded != expected_guarded:
        failures.append(
            f"every-ignored-test-is-named: the fixture's CMake declares "
            f"SCE_BARE and SCE_OFF off and guards {expected_guarded}, and the reader "
            f"read {sorted(fixture_off)} and {fixture_guarded}")

    # a-skip-names-what-the-run-lacks. A skip is a tool, a platform or a
    # declaration the test reads, never the subject failing to prepare.
    cases += 1
    fixture_texts = {
        "t/a.cpp": "\n".join([
            "    if (!runner.loadSCXML(path)) {",
            '        GTEST_SKIP() << "Test " << id << " failed to load SCXML";',
            "    }",
            "    if (!runner.initialize()) {",
            '        GTEST_SKIP() << "Test " << id << " failed to initialize";',
            "    }",
            "    if (isNonDeterministic(id)) {",
            '        GTEST_SKIP() << "its run is not the same run twice";',
            "    }",
        ]),
        "t/b.swift": "\n".join([
            "        guard case .ok(let handle) = result else {",
            '            throw XCTSkip("the insert was refused: " + String(describing: result))',
            "        }",
        ]),
        "t/c.py": "\n".join([
            '@unittest.skipUnless(MESH_MD.exists(), "SCE_MESH.md missing")',
            "class A(unittest.TestCase):",
            "    @unittest.skipUnless(",
            "        MNEMOSYNE_CLI and SNAPSHOT.exists(), skip_reason()",
            "    )",
            '    @unittest.skipUnless(_default_codegen().exists(), "the generator is not built")',
            "    def test_x(self):",
        ]),
        "t/d.rs": "\n".join([
            '        eprintln!("SKIP: cmake not on PATH");',
            '    eprintln!("oracle: {} documents ({} skipped)", a, b);',
            '#[ignore = "needs a Zenoh router"]',
            '    // eprintln!("skipped: a comment is not a skip")',
        ]),
        "t/e.go": '\t\tt.Skipf("the SCQ row is absent on this GOARCH: %s", id)',
        "u/f.kt": "import org.junit.Assume.assumeTrue",
    }
    fixture_conditions = {
        "t/": (("tool", "platform", "declared"), "the fixture's"),
        "t/gone.cpp": (("tool",), "a source that holds no skip"),
        "t/e.go": (("weather",), " "),
    }
    found = skip_condition_failures(repo_root, conditions=fixture_conditions,
                                    texts=fixture_texts)
    wanted = ["t/a.cpp:2:", "t/a.cpp:5:", "t/b.swift:2:", "t/c.py:1:", "t/c.py:3:",
              "u/f.kt:1:", "SKIP_CONDITIONS lists t/gone.cpp",
              "SKIP_CONDITIONS gives t/e.go the kinds", "SKIP_CONDITIONS gives t/e.go no reason"]
    missed = [w for w in wanted if not any(f.startswith(w) for f in found)]
    if missed or len(found) != len(wanted):
        failures.append(
            f"a-skip-names-what-the-run-lacks: the fixture's refusals are {wanted}; "
            f"the reader missed {missed} and gave {found}")
    failures.extend(f"a-skip-names-what-the-run-lacks: {f}"
                    for f in skip_condition_failures(repo_root))

    # a-check-is-judged-by-a-gate-and-not-derived ("An action that checks"
    # above). Over the tree, after the reader of `[land]` is shown to read the
    # derive bx.toml declares, and then over a table of its own: the pairing as
    # declared passes, and each way it can break is refused for that alone.
    cases += 1
    derived = bx_land_derive(repo_root)
    if not set(GENERATOR_BOOTSTRAP.values()) <= set(derived):
        failures.append(
            f"a-check-is-judged-by-a-gate-and-not-derived: [land] derive of "
            f"bx.toml was read as {derived}, without the action that writes the "
            f"tree the generator is compiled from; the reader of [land] reads "
            f"nothing")
    failures.extend(f"a-check-is-judged-by-a-gate-and-not-derived: {f}"
                    for f in check_action_failures(repo_root))
    probe_tables = {"probe-check": {"run": "scripts/probe.sh",
                                    "inputs": ["probe/**", "probe.txt"],
                                    "outputs": ["probe/pin.json"]}}
    probe_gates = {"probe-gate": {"workflows": ["probe.yml"]}}
    probe_paths = ["probe/**", "probe.txt", "scripts/gate"]
    for label, overrides, wanted in (
            ("as declared", {}, None),
            ("derived", {"derive": ["regen-x", "probe-check"]}, "[land] derive names"),
            ("a lane that misses an input",
             {"paths_of": lambda name: ["probe/**"]}, "'probe.txt'"),
            ("an unfiltered lane", {"paths_of": lambda name: ["**"]}, None),
            ("a script that runs another command",
             {"script_of": lambda slug: "scripts/other.sh\n"}, "does not run"),
            ("a gate that is not there", {"gates": {}}, "which is no gate"),
            ("a gate with no workflow",
             {"gates": {"probe-gate": {"workflows": []}}}, "names no workflow"),
            ("an action that is not declared", {"tables": {}},
             "declares no [actions.probe-check]")):
        given = {"pairs": {"probe-check": "probe-gate"}, "tables": probe_tables,
                 "derive": ["regen-x"], "gates": probe_gates,
                 "script_of": lambda slug: "scripts/probe.sh \\\n    || fail\n",
                 "paths_of": lambda name: probe_paths}
        given.update(overrides)
        found = check_action_failures(repo_root, **given)
        if wanted is None and found:
            failures.append(f"a-check-is-judged-by-a-gate-and-not-derived: the "
                            f"pairing {label} was refused: {found}")
        elif wanted is not None and (len(found) != 1 or wanted not in found[0]):
            failures.append(f"a-check-is-judged-by-a-gate-and-not-derived: the "
                            f"pairing {label} gave {found}, not one refusal "
                            f"naming {wanted!r}")

    # a-gate-judges-the-oracles-an-action-writes ("The oracles an action
    # writes, judged by a gate" above). Over the tree, after the trigger is shown
    # to be what bx.toml declares for the action and the whole tree for one it
    # does not, and then over tables of its own: the pairing as declared passes,
    # and each way it can break is refused for that alone.
    cases += 1
    goldens = bx_action_tables(repo_root).get("regen-forge-goldens")
    goldens_trigger = trigger_globs.triggers_of(
        repo_root, {"oracles_written_by": "regen-forge-goldens"})
    if not goldens or goldens_trigger != list(dict.fromkeys(
            goldens["inputs"] + goldens["outputs"])):
        failures.append(
            f"a-gate-judges-the-oracles-an-action-writes: the trigger of a gate "
            f"that judges regen-forge-goldens read as {goldens_trigger[:4]}..., "
            f"not the action's inputs and outputs")
    if trigger_globs.triggers_of(
            repo_root, {"oracles_written_by": "no-such-action"}) != ["**"]:
        failures.append(
            "a-gate-judges-the-oracles-an-action-writes: a gate that judges an "
            "action bx.toml does not declare was not given the whole tree")
    goldens_listed = trigger_globs.oracle_listings(
        repo_root, "regen-forge-goldens")
    unlisted = [p for p in ("backends/go/forge-runtime/codec/",
                            "backends/go/forge-runtime/optional/")
                if p not in goldens_listed
                or p not in (reads_of_inputs["forge-goldens"] or [])]
    if unlisted or trigger_globs.oracle_listings(repo_root, "no-such-action"):
        failures.append(
            f"a-gate-judges-the-oracles-an-action-writes: the key of "
            f"forge-goldens holds no listing of {unlisted}, a Go package its "
            f"test builds (`oracle_listings`), so a run in a copy of its "
            f"inputs reads outside them and is no verdict")
    if GATES.get("forge-goldens", {}).get("oracles_written_by") \
            != "regen-forge-goldens":
        failures.append(
            "a-gate-judges-the-oracles-an-action-writes: no gate judges the "
            "goldens regen-forge-goldens writes")
    failures.extend(f"a-gate-judges-the-oracles-an-action-writes: {f}"
                    for f in oracle_gate_failures(repo_root))
    oracle_tables = {"probe-oracles": {"run": "scripts/probe.sh",
                                       "inputs": ["probe/**"],
                                       "outputs": ["probe/expected/**"]}}
    oracle_gates = {"probe-gate": {"oracles_written_by": "probe-oracles",
                                   "cache": True, "inputs": "triggers"}}
    for label, overrides, wanted in (
            ("as declared", {}, None),
            ("derived", {"derive": ["probe-oracles"]}, "[land] derive names"),
            ("ci_only", {"gates": {"probe-gate": dict(
                oracle_gates["probe-gate"], ci_only="slow")}}, "`ci_only`"),
            ("unkept", {"gates": {"probe-gate": dict(
                oracle_gates["probe-gate"], cache=False)}}, "keeps no pass"),
            ("a trigger that misses an output",
             {"triggers": lambda slug: ["probe/**"]}, "'probe/expected/**'"),
            ("a script that writes the oracles",
             {"script_of": lambda slug: "env UPDATE_GOLDEN=1 cargo test -p "
                                        "sce-build --test probe_test\n"},
             "names UPDATE_GOLDEN"),
            ("a script that runs another test",
             {"script_of": lambda slug: "cargo test -p sce-build --test "
                                        "other_test\n"}, "runs no test"),
            ("an action with no outputs", {"tables": {"probe-oracles": dict(
                oracle_tables["probe-oracles"], outputs=[])}},
             "declares no inputs or no outputs"),
            ("an action that is not declared", {"tables": {}},
             "declares no [actions.probe-oracles]")):
        given = {"gates": oracle_gates, "tables": oracle_tables, "derive": [],
                 "script_of": lambda slug: "cargo test -p sce-build --test "
                                           "probe_test\n",
                 "run_text_of": lambda run: "    UPDATE_GOLDEN=1 cargo test "
                                            "-p sce-build --test probe_test\n",
                 "triggers": lambda slug: ["probe/**", "probe/expected/**", "x"]}
        given.update(overrides)
        found = oracle_gate_failures(repo_root, **given)
        if wanted is None and found:
            failures.append(f"a-gate-judges-the-oracles-an-action-writes: the "
                            f"pairing {label} was refused: {found}")
        elif wanted is not None and (len(found) != 1 or wanted not in found[0]):
            failures.append(f"a-gate-judges-the-oracles-an-action-writes: the "
                            f"pairing {label} gave {found}, not one refusal "
                            f"naming {wanted!r}")

    # a-gate-judged-over-the-ceiling-says-why ("A gate the landing judges over
    # the ceiling" above). Every such gate is one a landing judges, keeps its
    # pass, is keyed, and says the owner's reason; the budget holds every other
    # gate a push can select, and none of these.
    cases += 1
    for slug, spec in sorted(GATES.items()):
        why = spec.get("judged_over_ceiling")
        if why is None:
            continue
        if not isinstance(why, str) or len(why.strip()) < 30:
            failures.append(f"over-ceiling: {slug} declares judged_over_ceiling="
                            f"{why!r}; it says the owner's reason")
        if spec.get("ci_only"):
            failures.append(f"over-ceiling: {slug} is judged over the ceiling "
                            f"and `ci_only`, which no landing judges")
        if spec.get("cache") is not True or gate_inputs(
                slug, triggers=triggers_of_inputs,
                reads=reads_of_inputs) is None:
            failures.append(f"over-ceiling: {slug} is judged over the ceiling "
                            f"and keeps no pass keyed on what it reads, so "
                            f"every landing pays it")
    ceiling_fixture = {"a": {}, "b": {"ci_only": "x"},
                       "c": {"judged_over_ceiling": "y"}}
    if held_to_ceiling(ceiling_fixture) != {"a"}:
        failures.append(f"over-ceiling: the budget was read as holding "
                        f"{sorted(held_to_ceiling(ceiling_fixture))} of a table "
                        f"where it holds a alone")

    # the-generator-is-built-once-for-a-landing ("The generator is built once for
    # a landing" above). Over the tree first: the action that makes it, the runs
    # that are given it, where it is put and what its build opens. Then over
    # tables of its own, where each run left out, each place bx refuses, each
    # file left out of the inputs and each one too many is refused for that
    # alone; and the plan of a
    # table whose one gate is given the generator and whose other is not.
    cases += 1
    once = "the-generator-is-built-once-for-a-landing"
    place = generator_place(repo_root)

    def generator_script(slug: str) -> str:
        script = gate_script(repo_root, slug)
        return gate_script_code(script) if script.is_file() else ""

    compiling = generator_builds(repo_root)
    trees, unread = tagged_build_trees(repo_root)
    failures.extend(f"{once}: {f}" for f in (
        uses_failures(GATES, action_tables, generator_script)
        + generator_use_failures(
            repo_root, place, action_tables, bx_land_derive(repo_root), GATES,
            lambda slug: runs_the_generator(repo_root, slug, built=compiling),
            generator_script)
        + product_place_failures(repo_root, place, trees)
        + [f"no line of scripts/gates gives {name} a value as text, so the "
           f"directory it tags as a cache is not known" for name in sorted(unread)]
        + (generator_product_input_failures(
            repo_root, action_tables[GENERATOR_PRODUCT])
           + generator_bootstrap_failures(
               action_tables[GENERATOR_PRODUCT], bx_critical(repo_root))
           if GENERATOR_PRODUCT in action_tables else [])))
    if not {"target", "build", "build_wasm"} <= trees:
        failures.append(f"{once}: the directories a gate tags as a cache read as "
                        f"{sorted(trees)}, without the main CMake tree, an "
                        f"emscripten one or cargo's; the reader is broken")
    given = {GENERATOR_PRODUCT: {}}
    regen = "scripts/regen_all_committed_trees.sh"
    made = {"run": "scripts/build_codegen_product.sh", "inputs": [], "outputs": [],
            "products": ["probe/gen"]}
    reader = {"run": f"{regen} runtime-go", "inputs": ["stdlib/**", "probe/gen"],
              "outputs": []}
    alone = {**reader, "inputs": ["stdlib/**"]}
    plain = {"run": "python3 tests/forge/conformance/gen_cases.py", "inputs": [],
             "outputs": []}
    uses_scripts = {
        "asks": "if sce_gate_uses sce-codegen; then",
        "obtains": 'codegen="$(sce_gate_codegen)"',
        "own-tree": "sce_main_build_dir",
        "by-path": "target/debug/sce-codegen formal models"}
    for label, tables, table, wanted in (
            ("an action and a gate given it", {"a": reader, "b": plain},
             {"obtains": {"uses": given}}, []),
            ("a hosted gate that builds its own", {"a": reader},
             {"obtains": {"ci_only": "x"}}, []),
            ("a gate that runs no generator", {"a": reader}, {"elsewhere": {}}, []),
            ("an action left out", {"a": reader, "b": alone}, {},
             ["[actions.b], which [land] derive names"]),
            ("a gate left out", {"a": reader}, {"obtains": {}},
             ["a landing plans obtains"]),
            ("a gate that configures the CMake tree", {"a": reader},
             {"own-tree": {"uses": given}}, ["(sce_main_build_dir)"]),
            ("a gate that names cargo's file", {"a": reader},
             {"by-path": {"uses": given}}, ["(target/debug/sce-codegen)"]),
            ("a product made elsewhere",
             {"a": reader, GENERATOR_PRODUCT: {**made, "products": ["probe/x"]}}, {},
             ["makes ['probe/x']"]),
            ("no action that makes it", {GENERATOR_PRODUCT: plain}, {},
             ["makes []"])):
        found = generator_use_failures(
            repo_root, "probe/gen", {GENERATOR_PRODUCT: made, **tables},
            [name for name in tables if name != GENERATOR_PRODUCT], table,
            uses_scripts.__contains__, lambda slug: uses_scripts.get(slug, ""))
        if len(found) != len(wanted) or any(w not in f for w, f in zip(wanted, found)):
            failures.append(f"{once}: {label} gave {found}, not {wanted}")
    lighter = {"cost_s": 9, "peak_gb": 4, "parallelism": 2}
    for label, slug, entry, wanted in (
            ("smaller figures of a script that asks", "asks",
             {**lighter, "uses": {GENERATOR_PRODUCT: {"peak_gb": 1}}}, []),
            ("no figure of a script that does not", "obtains",
             {**lighter, "uses": given}, []),
            ("no uses at all", "obtains", lighter, []),
            ("an action that makes nothing", "obtains",
             {**lighter, "uses": {"b": {}}}, ["uses b, which is no action"]),
            ("a figure that is not asked", "asks",
             {**lighter, "uses": {GENERATOR_PRODUCT: {"needs": 1}}},
             ["says needs of a unit"]),
            ("a figure that is no smaller", "asks",
             {**lighter, "uses": {GENERATOR_PRODUCT: {"peak_gb": 4}}},
             ["has peak_gb=4, which is not under its own 4"]),
            ("figures of a script that does not ask", "obtains",
             {**lighter, "uses": {GENERATOR_PRODUCT: {"cost_s": 1}}},
             ["never asks"]),
            ("a script that asks with no figure", "asks",
             {**lighter, "uses": given}, ["gives no figure"]),
            ("a script that asks and an entry that does not say", "asks", lighter,
             []),
            ("names with no figures", "asks",
             {**lighter, "uses": [GENERATOR_PRODUCT]}, ["it maps each action"])):
        found = uses_failures({slug: entry}, {GENERATOR_PRODUCT: made, "b": plain},
                              lambda slug: uses_scripts.get(slug, ""))
        if len(found) != len(wanted) or any(w not in f for w, f in zip(wanted, found)):
            failures.append(f"{once}: {label} gave {found}, not {wanted}")
    for label, where, wanted in (
            ("the place it has", place, []),
            ("a place under a CMake tree", "build/tools/sce-codegen",
             ["lies under build/"]),
            ("a place under cargo's", "target/given/sce-codegen",
             ["lies under target/"]),
            ("a place git would show", "probe-given/sce-codegen",
             ["git does not ignore probe-given/sce-codegen"]),
            ("a place beside the sources", "scripts/sce-codegen",
             ["git does not ignore", "git tracks "])):
        found = product_place_failures(repo_root, where, trees)
        if len(found) != len(wanted) or any(w not in f for w, f in zip(wanted, found)):
            failures.append(f"{once}: {label} gave {found}, not {wanted}")
    opened = generator_product_reads(repo_root, made["run"])
    for needed in ("scripts/build_codegen_product.sh", GENERATOR_LOCATOR,
                   "scripts/lib/reproducible_paths.sh", "rust-toolchain.toml",
                   "Cargo.lock", "sce-build/src/lib.rs", "sce-build/build.rs",
                   "backends/rust/tests/src/lib.rs", "tests/server/Cargo.toml",
                   "backends/rust/mesh/examples/mesh_probe.rs"):
        if needed not in opened:
            failures.append(f"{once}: what a build of the generator opens was "
                            f"read without {needed}")
    if any(f.startswith("backends/rust/runtime/generated/") for f in opened):
        failures.append(f"{once}: the generator's bootstrap was read as an input "
                        f"of its build, which would order it after the action "
                        f"that writes it")
    for label, inputs, wanted in (
            ("inputs that name every file", opened, []),
            ("inputs without one", [f for f in opened if f != "Cargo.lock"],
             ["leave out 1 file(s) its build opens: Cargo.lock"]),
            ("inputs with one the build does not open", opened + ["README.md"],
             ["name 1 file(s) its build does not open, each of which moves its "
              "key: README.md"]),
            ("a pattern wider than what the build opens",
             opened + ["sce-build/tests/*.rs"], ["its build does not open"])):
        found = generator_product_input_failures(repo_root, {**made, "inputs": inputs})
        if len(found) != len(wanted) or any(w not in f for w, f in zip(wanted, found)):
            failures.append(f"{once}: {label} gave {found}, not {wanted}")
    starts_from = list(GENERATOR_BOOTSTRAP)
    for label, bootstrap, critical, wanted in (
            ("the bootstrap, and critical names the key", starts_from,
             ["actions.*.products", BOOTSTRAP_KEY], []),
            ("no bootstrap", [], [BOOTSTRAP_KEY], ["has the bootstrap []"]),
            ("a bootstrap its readers do not write", [*starts_from, "stdlib/**"],
             [BOOTSTRAP_KEY], ["has the bootstrap ["]),
            ("a bootstrap an older release passes over", starts_from,
             ["actions.*.products"], ["does not name actions.*.bootstrap"])):
        found = generator_bootstrap_failures({**made, "bootstrap": bootstrap}, critical)
        if len(found) != len(wanted) or any(w not in f for w, f in zip(wanted, found)):
            failures.append(f"{once}: {label} gave {found}, not {wanted}")
    planned = {unit["name"]: unit for unit in plan_units(
        {"given", "builds"}, rust="1.0.0", table={
            "maker": {"cost_s": 25, "cache": True, "inputs": ["docs/**"],
                      "commits": [], "peak_gb": 12, "parallelism": 8,
                      "uses": {GENERATOR_PRODUCT: {"cost_s": 1, "peak_gb": 1,
                                                   "parallelism": 1}}},
            "given": {"cost_s": 3, "cache": True, "inputs": ["docs/**"],
                      "commits": [], "peak_gb": 2, "parallelism": 1,
                      "deps": ["maker"], "uses": given},
            "builds": {"cost_s": 3, "cache": True, "inputs": ["docs/**"],
                       "commits": [], "peak_gb": 2, "parallelism": 1,
                       "deps": ["maker"]}})}
    asked = {name: (unit.get("uses"), unit.get("secs"), unit["mem_gb"],
                    unit["parallelism"]) for name, unit in planned.items()}
    if asked != {"given": ([GENERATOR_PRODUCT], 4.0, 2.0, 1.0),
                 "builds": (None, 28.0, 12.0, 8.0)}:
        failures.append(f"{once}: a gate that is given the generator and one that "
                        f"is not, both after the gate that builds it, were "
                        f"planned as {asked}")

    # the-generators-bytes-are-compared-once ("The generator is built once for a
    # landing" above). Two readings. Over the tree, and over an action, an entry
    # and a lane of its own that break the rule one at a time: bx compares two
    # copies of the product or the gate does. Then the gate's own script, run in
    # a repository made here whose build of the product is a stand-in of a few
    # lines: it passes two builds that wrote the same bytes, fails two that wrote
    # their checkout's path or their Cargo home's, gives no verdict where the
    # dependencies could not be fetched, hands neither build what could carry the
    # other's objects or name this run's repository, and leaves nothing behind.
    cases += 1
    compared = "the-generators-bytes-are-compared-once"
    live_gate = GATES.get(GENERATOR_REPRODUCTION)
    failures.extend(f"{compared}: {f}" for f in product_comparison_failures(
        action_tables.get(GENERATOR_PRODUCT, {}), live_gate,
        generator_script(GENERATOR_REPRODUCTION),
        {rel: lines for rel, lines in lanes.items()
         if Path(rel).name in (live_gate or {}).get("workflows", [])}))
    one_run = {**made, "reproducible": False}
    nightly_lane = {"lane.yml": ["on:", "  schedule:", "    - cron: '1 2 * * *'"]}
    for label, action, gate, script, workflows, wanted in (
            ("one run and a gate", one_run, {"ci_only": "x"}, made["run"],
             nightly_lane, []),
            ("two runs and no gate", {**made, "reproducible": True}, None, "", {},
             []),
            ("one run and no gate", one_run, None, "", {},
             ["nothing compares two builds"]),
            ("nothing said and a gate", made, {"ci_only": "x"}, made["run"],
             nightly_lane, ["compares them too"]),
            ("a gate of a landing", one_run, {}, made["run"], nightly_lane,
             ["is not `ci_only`"]),
            ("a gate of another build", one_run, {"ci_only": "x"}, "cargo build",
             nightly_lane, ["does not run scripts/build_codegen_product.sh"]),
            ("a lane with no schedule", one_run, {"ci_only": "x"}, made["run"],
             {"lane.yml": ["on:", "  push:", "  # - cron: a comment"]},
             ["runs on a schedule"]),
            ("a lane with the compile cache", one_run, {"ci_only": "x"},
             made["run"], {"lane.yml": [
                 *nightly_lane["lane.yml"],
                 "        uses: ./.github/actions/compile-cache"]},
             ["lane.yml:4 compiles through"])):
        found = product_comparison_failures(action, gate, script, workflows)
        if len(found) != len(wanted) or any(w not in f for w, f in zip(wanted, found)):
            failures.append(f"{compared}: {label} gave {found}, not {wanted}")

    gate_path = gate_script(repo_root, GENERATOR_REPRODUCTION)
    with tempfile.TemporaryDirectory() as scratch, fixture_git_environment():
        scratch = os.path.realpath(scratch)
        built_in, tools, left = (Path(scratch, name)
                                 for name in ("tree", "bin", "left"))
        for made_here in (built_in, tools, left):
            made_here.mkdir()
        gate_rel = gate_path.relative_to(repo_root).as_posix()
        for rel in ("scripts/gates/lib.sh", gate_rel, GENERATOR_LOCATOR,
                    "scripts/lib/reproducible_paths.sh",
                    "scripts/lib/rust_warnings.sh", "scripts/lib/cachedir_tag.sh"):
            (built_in / rel).parent.mkdir(parents=True, exist_ok=True)
            if (repo_root / rel).is_file():
                shutil.copyfile(repo_root / rel, built_in / rel)
        saw = Path(scratch, "saw")
        (built_in / made["run"]).write_text(
            '#!/bin/sh\n'
            'printf "%s\\n" "$(git rev-parse --show-toplevel)|$CARGO_HOME'
            '|${CARGO_NET_OFFLINE-unset}|${RUSTC_WRAPPER-unset}'
            '|${RUSTC_WORKSPACE_WRAPPER-unset}'
            '|${CARGO_TARGET_DIR-unset}${RUSTFLAGS-unset}'
            '${CARGO_BUILD_RUSTFLAGS-unset}${SCE_CARGO_HOME_MAPPED-unset}'
            '${HOST_CFLAGS-unset}" >>"$PROBE_SAW"\n'
            f'mkdir -p {posixpath.dirname(place)}\n'
            'case "$PROBE_BUILD" in\n'
            f'    same) echo program >{place} ;;\n'
            f'    path) pwd >{place} ;;\n'
            f'    home) echo "$CARGO_HOME" >{place} ;;\n'
            '    none) ;;\n'
            '    *) exit 1 ;;\n'
            'esac\n', encoding="utf-8")
        for name, answer in (("cargo", 'exit "$PROBE_FETCH"'),
                             ("rustc", 'printf "%s\\n" "$PROBE_HOST"')):
            (tools / name).write_text(f"#!/bin/sh\n{answer}\n", encoding="utf-8")
            (tools / name).chmod(0o755)
        fixture_git(built_in, "init", "-q")
        fixture_git(built_in, "add", "-A")
        fixture_git(built_in, "commit", "-q", "-m", "a tree")
        for label, values, wanted, said, builds in (
                ("two builds that agree", {}, 0, "both builds are one file", 2),
                ("builds that hold their checkout's path", {"PROBE_BUILD": "path"},
                 1, "are two files", 2),
                ("builds that hold their Cargo home", {"PROBE_BUILD": "home"}, 1,
                 "are two files", 2),
                ("a build that fails", {"PROBE_BUILD": "fails"}, 1,
                 "failed in a checkout of HEAD", 1),
                ("a build that leaves no program", {"PROBE_BUILD": "none"}, 1,
                 "ended with no program", 1),
                ("a registry that does not answer", {"PROBE_FETCH": "101"},
                 UNIT_COULD_NOT_RUN, "could not fetch", 0),
                ("a compiler that names no host", {"PROBE_HOST": "rustc 1.0.0"},
                 UNIT_COULD_NOT_RUN, "names no host", 0)):
            saw.write_text("", encoding="utf-8")
            ran = subprocess.run(
                ["bash", gate_rel], cwd=built_in, check=False,
                capture_output=True, text=True,
                env={**{name: value for name, value in os.environ.items()
                        if not name.startswith("SCE_")},
                     "GIT_DIR": str(built_in / ".git"),
                     "CARGO_HOME": f"{scratch}/callers", "RUSTC_WRAPPER": "sccache",
                     "RUSTC_WORKSPACE_WRAPPER": "sccache",
                     "CARGO_TARGET_DIR": f"{scratch}/shared", "RUSTFLAGS": "-g",
                     "TMPDIR": str(left), "PROBE_SAW": str(saw),
                     "PROBE_BUILD": "same", "PROBE_FETCH": "0",
                     "PROBE_HOST": "host: probe-host", **values,
                     "PATH": f"{tools}{os.pathsep}{os.environ['PATH']}"})
            told = [line.split("|") for line in
                    saw.read_text(encoding="utf-8").splitlines()]
            if ran.returncode != wanted or said not in ran.stderr \
                    or len(told) != builds:
                failures.append(
                    f"{compared}: {gate_rel}, for {label}, ended {ran.returncode} "
                    f"after {len(told)} build(s), not {wanted} after {builds} "
                    f"saying {said!r}: {ran.stderr.strip()}")
            given_to = [column for line in told for column in line[2:]]
            if given_to != ["true", "", "", "unset" * 5] * len(told):
                failures.append(
                    f"{compared}: {gate_rel}, for {label}, ran its builds with "
                    f"{given_to}: each reads no network, has no compiler wrapper "
                    f"and is given no setting of a Rust build")
            if len(told) == 2:
                (first, first_home, *_), (second, second_home, *_) = told
                if len(first) == len(second) or len(first_home) == len(second_home) \
                        or {first, second} & {str(built_in)} \
                        or f"{scratch}/callers" in (first_home, second_home):
                    failures.append(
                        f"{compared}: {gate_rel} built {first} with {first_home} "
                        f"and {second} with {second_home}: two checkouts and two "
                        f"homes of its own, at paths of two lengths")
            still = fixture_git(built_in, "worktree", "list", "--porcelain")
            if still.count("worktree ") != 1 or any(left.iterdir()):
                failures.append(
                    f"{compared}: {gate_rel}, for {label}, left "
                    f"{sorted(p.name for p in left.iterdir())} and the checkouts "
                    f"{still.split()}")

    if failures:
        return print_self_test_failures(failures)
    print(f"gate_registry self-test: {cases} cases OK", file=sys.stderr)
    return 0


def print_plan(args, repo_root: Path, environ=None) -> int:
    """`--plan`: the units of the selection, one JSON object a line.

    What a plan is FOR is said in `plan_units`. Here is only how the three
    selections reach it, each through the function that already answers it
    for the runner: `select` for a change, the whole table for `--all`, and
    the named gates with their dependencies. The set's own command (`--all`
    alone) given bx's plan parameters in `environ` (`os.environ` unless
    given) is a landing's dry plan, and plans what a landing can run ("A
    landing's dry plan"). The reason goes to stderr, where
    bx shows a plan command's own words; stdout carries nothing but units.

    A refusal exits 2 and prints no unit: bx runs no part of a plan whose
    command failed, which is the right answer to a selection that could not
    be made.
    """
    if args.rust is not None and not RUST_RELEASE.match(args.rust):
        print(f"gate_registry: --rust takes a release such as 1.91.0, got "
              f"{args.rust!r}", file=sys.stderr)
        return 2
    picked = [bool(args.all), bool(args.named),
              args.changed is not None or args.changed_from is not None]
    if sum(picked) != 1:
        print("gate_registry: --plan takes exactly one selection: --all, "
              "--named, or a change (--changed / --changed-from)",
              file=sys.stderr)
        return 2
    if args.landing and args.named:
        print("gate_registry: --landing selects for an update to main, and "
              "named gates are not a selection; pass --all or a change",
              file=sys.stderr)
        return 2
    if args.pre_land and (args.all or args.named or args.landing):
        print("gate_registry: --pre-land is the set a session runs before it "
              "submits a change, selected by that change and planned as a "
              "landing's; it takes a change and neither --all, --named nor "
              "--landing", file=sys.stderr)
        return 2
    try:
        params = land_plan_params(os.environ if environ is None else environ)
    except ValueError as exc:
        print(f"gate_registry: {exc}", file=sys.stderr)
        return 2
    landing = bool(args.landing)
    try:
        changes = plan_ranges(repo_root, args.changed_in or ())
    except ValueError as exc:
        print(f"gate_registry: --changed-in {exc}", file=sys.stderr)
        return 2
    told = args.given or []
    unknown_names = sorted(set(told) - gate_table.caller_subjects(GATES))
    if unknown_names:
        print(f"gate_registry: --given takes a variable some gate has nothing to "
              f"judge without and its unit is given (nothing_to_judge_without "
              f"and caller_env in its entry), which {' and '.join(unknown_names)} "
              f"is not; the commits of a change are given with --changed-in",
              file=sys.stderr)
        return 2
    # What a landing leaves to hosted CI, named on stderr below so the
    # judgment says which gates it did not measure.
    audited: list[str] = []
    if args.all and params is not None and not landing and not changes:
        base, tip = params
        asked, left = set(GATES), left_to_ci(GATES)
        landing = True
        changes = (f"{base}..{tip}",)
        reason = (f"every gate a landing can select, as a landing's "
                  f"({base[:12]}..{tip[:12]}, bx's plan parameters)")
    elif args.all:
        asked, left, reason, audited = every_gate(repo_root, args.landing)
    elif args.named:
        unknown = sorted(set(args.named) - set(GATES))
        if unknown:
            print("gate_registry: unknown slug(s): " + ", ".join(unknown),
                  file=sys.stderr)
            return 2
        asked, left = set(args.named), set()
        reason = "the named gate(s): " + " ".join(args.named)
    else:
        if args.changed is not None:
            changed = list(args.changed)
        else:
            text = sys.stdin.read() if str(args.changed_from) == "-" \
                else args.changed_from.read_text(encoding="utf-8")
            changed = [ln.strip() for ln in text.splitlines() if ln.strip()]
        if args.pre_land:
            asked, left, reason, audited = pre_land_selection(repo_root, changed)
            landing = True
        else:
            asked, reason = triggered(repo_root, changed)
            left = left_to_ci(asked)
        if args.landing:
            audited = ci_owed(repo_root, changed)
            reason += ", as a landing's (--landing)"

    selected, lacking, unneeded = settle(
        asked, left, given_subjects(changes, landing, told, environ),
        by_name=bool(args.named))
    if lacking and not args.named:
        reason += (f", less {' '.join(run_order(lacking))}, which has nothing to "
                   f"judge here")
    tree_is_head = tracked_tree_is_head(repo_root)
    head = head_commit(repo_root)
    units = plan_units(selected, rust=args.rust, tree_is_head=tree_is_head,
                       head=head, landing=landing, changes=changes,
                       shards={s: shard_count(repo_root, s) for s in selected},
                       triggers=gate_triggers(repo_root),
                       reads=gate_reads(repo_root))
    print(f"  selection: {reason}", file=sys.stderr)
    name_audited(repo_root, audited)
    name_lacking(lacking)
    # A plan of named gates was asked for nothing else.
    name_unneeded({} if args.named else unneeded)
    untold = sorted(gate_table.caller_subjects({s: GATES[s] for s in lacking})
                    - set(told))
    if untold:
        print(f"  a plan bx runs sees no variable of its caller; one that is set "
              f"is said with --given ({', '.join(untold)})", file=sys.stderr)
    if head is None:
        print("  git names no HEAD commit, so no unit that reads it keeps a "
              "verdict", file=sys.stderr)
    if args.rust is None:
        print("  no Rust release was named, so no unit's verdict is kept",
              file=sys.stderr)
    if not tree_is_head:
        print("  the tracked tree differs from HEAD, so no unit's verdict is "
              "kept", file=sys.stderr)
    # A gate the plan was asked for by name is answered, though not as a pass.
    if args.named:
        units += [nothing_to_judge(slug, lacking[slug])
                  for slug in run_order(lacking)]
    if not units:
        units = [nothing_to_verify(reason)]
    for unit in units:
        print(json.dumps(unit, sort_keys=True))
    return 0


def every_gate(repo_root: Path, landing: bool):
    """`(asked, left, reason, audited)`: what `--all` asks for, for a plan and
    for a run in place alike. As a landing's it is every gate the fleet can run:
    `left` are the ones it leaves to hosted CI (`drop_hosted_only`), which
    `audited` names in order."""
    if not landing:
        return set(GATES), set(), "every gate (--all)", []
    audited = hosted_only(repo_root, set(GATES))
    return (set(GATES), set(audited),
            "every gate the fleet can run (--all --landing)", audited)


def pre_land_selection(repo_root: Path, changed: list[str]):
    """`(asked, left, reason, audited)`: what `--plan --pre-land` plans for
    `changed` ("The set a session runs before it lands" above).

    Every gate the change reaches, `ci_only` ones included, less the ones a run
    on the fleet cannot take: those whose platform the fleet lacks and those
    whose cost the change sets (`drop_hosted_only`). `left` are these, which
    `audited` names, as a landing names what it leaves to hosted CI."""
    asked, reason = triggered(repo_root, changed)
    audited = hosted_only(repo_root, with_needs(asked))
    left = set(audited)
    beyond = sorted(s for s in settle(asked, left).selected
                    if GATES[s].get("ci_only"))
    reason += (", before landing (--pre-land): what a landing judges and "
               + (f"the ci_only gate(s) it reaches, {' '.join(beyond)}"
                  if beyond else "no ci_only gate, as it reaches none")
               + ", each planned as a landing's")
    return asked, left, reason, audited


def build_parser() -> argparse.ArgumentParser:
    """The command line, built once for `main` and for the self-test, which
    asks the registry what the hook asks it, in process."""
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--repo-root", default=".", type=Path)
    ap.add_argument("--changed-from", type=Path,
                    help="file with one changed path per line ('-' for stdin)")
    ap.add_argument("--changed", nargs="*", default=None)
    ap.add_argument("--changed-in", action="append", metavar="BASE..TIP",
                    help="with --plan: a range the change set was read from, "
                         "carried, by the ids its ends have here, in the argv "
                         "of every unit whose gate reads the change set "
                         "(`commits: [\"CHANGES\"]`)")
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--list", action="store_true",
                    help="print every gate in run order")
    ap.add_argument("--explain", action="store_true",
                    help="also print the selection reason to stderr")
    ap.add_argument("--ci-owed", action="store_true",
                    help="print the gates this change reaches that only CI "
                         "runs, one 'slug workflow' pair per line, instead "
                         "of the gates the push runs")
    ap.add_argument("--ci-unowed", action="store_true",
                    help="print the gates this change reaches that NEITHER "
                         "the push nor CI will run, one 'slug workflow' pair "
                         "per line — the residue of --ci-owed, and the only "
                         "place a path filter that removes coverage is said "
                         "out loud")
    ap.add_argument("--mapping", action="store_true",
                    help="print the table as JSON, so a consumer reads the "
                         "registry instead of parsing this file's source")
    ap.add_argument("--order-drift", nargs="*", metavar="SLUG=SECONDS",
                    help="compare a run's timings against the declared costs "
                         "and report when they would have ordered the gates "
                         "differently")
    ap.add_argument("--plan", action="store_true",
                    help="print the bx check units (one JSON object a line) "
                         "that verify the selection: the change's gates "
                         "(--changed / --changed-from), every gate (--all) or "
                         "the named gates and their dependencies (--named)")
    ap.add_argument("--landing", action="store_true",
                    help="as the judgment of an update to main: a change "
                         "selects what any push selects, every unit of a plan "
                         "counts no skip as a pass, and the gates left to "
                         "hosted CI's audit are named; with --plan --all, "
                         "every gate the fleet can run")
    ap.add_argument("--pre-land", action="store_true",
                    help="with --plan and a change: the set a session runs "
                         "before it submits the change to the landing queue, "
                         "every gate the change reaches, ci_only included, "
                         "that the fleet can run, each unit planned as a "
                         "landing's so the queue keeps what passed")
    ap.add_argument("--all", action="store_true",
                    help="every gate, ci_only included, instead of a change's")
    ap.add_argument("--given", action="append", metavar="NAME",
                    help="with --plan: a variable that names what some gate "
                         "judges (nothing_to_judge_without) is set where the "
                         "plan was asked for; its value is not said, and bx "
                         "gives it to the unit")
    ap.add_argument("--named", nargs="+", metavar="SLUG",
                    help="with --plan: these gates and what they depend on")
    ap.add_argument("--rust", metavar="RELEASE",
                    help="with --plan: the Rust release every unit runs, as "
                         "`rustc --version` prints it (1.91.0); without it no "
                         "unit's verdict is kept")
    return ap


def run_cli(ap: argparse.ArgumentParser, args) -> int:
    """What the command line asked for, answered; `ap` reports a misuse."""
    repo_root = args.repo_root.resolve()

    if args.self_test:
        # The cases ask for plans as a push and a run by hand do, so the
        # parameters of a landing's dry plan, when the self-test runs inside
        # one, are not theirs; the case that plans as a dry plan sets them.
        # Neither is what this environment gives some gate to judge.
        with plan_params({}), \
                environment(gate_table.subject_names(GATES), {}):
            return self_test(repo_root)

    if args.mapping:
        # A reader that scrapes this file's source picks up the self-test's
        # synthetic tables along with the real one — measured, three fixture
        # gates and four more. Emitting the table is the answer.
        json.dump(mapping_table(), sys.stdout, indent=1, sort_keys=True,
                  default=str)
        sys.stdout.write("\n")
        return 0

    if args.order_drift is not None:
        measured = {}
        for pair in args.order_drift:
            slug, _, secs = pair.partition("=")
            if slug in GATES:
                measured[slug] = float(secs)
        # The verdict half, printed before the report half because it is the
        # one that stops the run. A breach is a claim about the TABLE, so it
        # is worth failing for; the ordering report below is a claim about
        # this machine, so it is not.
        breach = budget_breach(measured)
        if breach is not None:
            print(f"\ngate: this run puts the push budget at {breach['total']}s, "
                  f"over the {PUSH_BUDGET_S}s ceiling.", file=sys.stderr)
            print(f"  This machine ran at {breach['pace']}x the pace cost_s was "
                  f"measured at, and that has been divided out — what is left "
                  f"is the table being wrong, not the machine being slow.",
                  file=sys.stderr)
            for slug, declared, actual in breach["grown"]:
                print(f"    {slug:<26} declared {declared:>5}s  is really "
                      f"{actual:>5}s", file=sys.stderr)
            print("  Re-measure with `scripts/gate --measure --all`, write the "
                  "numbers into cost_s, and move the most expensive gate to "
                  "`ci_only` until the rest fit.\n", file=sys.stderr)

        drift = order_drift(measured)
        if drift is None:
            return 1 if breach is not None else 0
        for line in drift_report_lines(drift):
            print(line, file=sys.stderr)
        return 1 if breach is not None else 0

    if args.list:
        for slug in run_order(GATES.keys()):
            cost = GATES[slug].get("cost_s")
            cost_s = f"{cost:>7.1f}s" if cost is not None else "      ?"
            print(f"{cost_s}  {slug:<26} {GATES[slug].get('summary', '')}")
        return 0

    if args.plan:
        return print_plan(args, repo_root)
    if args.named or args.rust is not None or args.changed_in \
            or args.pre_land or args.given:
        ap.error("--named, --rust, --changed-in, --pre-land and --given belong "
                 "to --plan")
        return 2

    if args.all:
        if args.changed is not None or args.changed_from or args.ci_owed \
                or args.ci_unowed:
            ap.error("--all selects every gate and takes no change")
            return 2
        asked, left, reason, audited = every_gate(repo_root, args.landing)
        return print_selection(repo_root, asked, left, reason, audited,
                               args.explain, args.landing)

    if args.changed is not None:
        changed = list(args.changed)
    elif args.changed_from:
        text = sys.stdin.read() if str(args.changed_from) == "-" \
            else args.changed_from.read_text(encoding="utf-8")
        changed = [ln.strip() for ln in text.splitlines() if ln.strip()]
    else:
        ap.error("one of --changed / --changed-from / --all / --self-test / "
                 "--list is required")
        return 2

    if args.ci_owed:
        for slug in ci_owed(repo_root, changed):
            workflows = ",".join(GATES[slug].get("workflows") or ["?"])
            print(f"{slug} {workflows}")
        return 0

    if args.ci_unowed:
        for slug in ci_unowed(repo_root, changed):
            workflows = ",".join(GATES[slug].get("workflows") or ["?"])
            print(f"{slug} {workflows}")
        return 0

    asked, reason = triggered(repo_root, changed)
    if args.landing:
        reason += ", as a landing's (--landing)"
    return print_selection(
        repo_root, asked, left_to_ci(asked), reason,
        ci_owed(repo_root, changed) if args.landing and args.explain else [],
        args.explain, args.landing)


def print_selection(repo_root: Path, asked, left, reason: str, audited,
                    explain: bool, landing: bool) -> int:
    """The gates a run in place runs of the ones `asked` for, less the ones
    `left` to hosted CI (`settle`), a slug a line in run order, with the reason
    and what is left to hosted CI on stderr when `explain` asks. A gate that
    has nothing to judge here, and a prerequisite no gate here runs, is named
    there whether it asks or not, since the list alone would not say it was
    left out. The commits of the change are the runner's to hand on
    (`RANGES_VARIABLE`)."""
    selected, lacking, unneeded = settle(asked, left, given_subjects(
        os.environ.get(RANGES_VARIABLE, "").split(), landing))
    if explain:
        print(f"  selection: {reason}", file=sys.stderr)
        name_audited(repo_root, audited)
    name_lacking(lacking)
    name_unneeded(unneeded)
    for slug in run_order(selected):
        print(slug)
    return 0


def main() -> int:
    ap = build_parser()
    return run_cli(ap, ap.parse_args())


if __name__ == "__main__":
    sys.exit(main())
