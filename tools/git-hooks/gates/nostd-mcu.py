# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `nostd-mcu`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
{
    "workflows": ["sce-rust-runtime-no-std.yml"],
    "runner_workflow": True,
    "deps": ["codegen-build"],
    # 9s, timed alone on a warm tree on 2026-09-02 and no longer a
    # normalised figure. Nine consecutive runs read 22 22 13 7 7 6 9 9 7:
    # the first three were still filling caches, and the settled band is
    # 6-9s. 9 is the worse of the last pair, which is the rule the budget
    # header sets ("the WORSE of two `--measure` runs") so that the
    # ceiling holds on unlucky pushes rather than lucky ones.
    # 32s where the landing queue judges it: the median of its last ten
    # landing runs in the integrator's timings.tsv (2026-11-28), the seat the
    # budget bounds ("The push budget" in gate_registry.py). It read
    # 9s warm on a developer's tree.
    # 221s on 2026-12-24, by the same rule: the last ten runs of its unit in
    # bx's timings.tsv read 20 192 214 227 188 212 420 349 457 608. The probes
    # it builds grew with the codecs and the compiled machines it measures.
    "ci_only": "221s where the landing queue judges it, over the landing's "
               "ceiling (docs/adr/0196). sce-rust-runtime-no-std.yml runs it "
               "on every push of main that changes what it builds.",
    "cost_s": 221,
    "summary": "no_std MCU build + clippy + probes; std runtime without http-send",
    "cache": True,
    # Keyed on its triggers, which are its workflow's filter, and on what its
    # dependency `codegen-build` reads (the workspace's load among it). Read
    # off the script and the crates it compiles (2026-12-09): the runtime,
    # the JSON text writer and the forge runtime with their path
    # dependencies, the probes and the fixtures it generates them from, the
    # committed codecs and algorithm `codec_frame_probe.sh` copies, the documents of
    # the message it generates and weighs and what prints them, `tools/mcu_stack/`,
    # and the shared tables and schemas the runtime's tests read, which the
    # filter names one by one. It runs on the machine, under bx's trace, so a
    # read outside these is "could not measure" and runs again in the whole
    # tree, never a pass kept for a file the key left out. The landing of
    # 2026-12-17 found two: `clippy.toml`, the configuration its clippy of
    # `sce-json-text` and of `sce-forge-runtime` reads, neither crate having
    # one of its own, and `tests/send_target/session_target_cases.json`, which a
    # test of the runtime opens by the crate's directory. Both are in the filter
    # now, and `a-narrowed-gate's-key-holds-what-its-cargo-commands-read` in the
    # self-test holds the key to what each cargo command of the script reads.
    "inputs": INPUTS_ARE_TRIGGERS,
    "commits": [],
    # Read off a run (PEAK_MEASURED in gate_registry.py): 13.81 GiB.
    "peak_gb": 14,
    "parallelism": PARALLELISM_COMPILE,
}
