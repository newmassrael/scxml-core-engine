# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `embed-manifest-stamp`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# Whether embed/MANIFEST.json was emitted from the inputs it is committed
# with, against its stamp embed/MANIFEST.inputs (scripts/embed_manifest.py).
# `embed-vendor` checks the content and is CI-only at 311s, so until this
# gate a header edit reached the push and the CI run before anything said
# the manifest had not moved with it; five of eight manifest commits in
# October and November 2026 were repairs made after the fact. This one is
# a list of git object ids against another, under a second, so it runs at
# the push. The pre-commit hook runs the same comparison over the index;
# this is its backstop for a commit made with the hook skipped, asked of the
# tree a gate judges.
{
    "workflows": ["embed-vendor-smoke.yml"],
    "runner_workflow": True,
    # 2s where the landing queue judges it: the median of its last ten
    # landing runs in the integrator's timings.tsv (2026-11-28), the seat the
    # budget bounds ("The push budget" in gate_registry.py). It read
    # 0s warm on a developer's tree.
    "cost_s": 2,
    "summary": "embed manifest emitted from the inputs it is committed with",
    # Not in an image: it hashes files with git and python3 and installs
    # nothing, so an image adds docker to what it needs and nothing to what it
    # reads (ADR 0145, "A gate that needs no package"). In one it found no
    # commit in a bx copy of the tree on every build machine, and every
    # landing that selected it came back unmeasured (2026-11-28).
    # The program whose verdict this is, and whose `reads()` says what a run
    # of it reads: the headers and tools the manifest is made of, the
    # manifest, its stamp and the record third_party/dependencies.json.
    "reads_declared_by": "scripts/embed_manifest.py",
    # Asks the working tree (`check --tree`), the tree every gate judges,
    # and no commit. Until 2026-12-08 it asked HEAD (`check --rev HEAD`), so
    # its unit carried HEAD's id and was keyed on the whole tree: no pass
    # was kept from one landing to the next, whatever the landing changed.
    # The push hook refuses a tree that differs from HEAD, and a landing's
    # and a lane's checkout hold their commit, so the two readings judge the
    # same files wherever a verdict counts. Keyed on what that program says
    # it reads, with what Python lists to run it ("What a gate's program says
    # it reads" in trigger_globs.py), which is narrower than the trigger:
    # the workflow's filter also holds what the package and the smoke build
    # read. Not yet read off a `bx --checks prepush --learn` of this gate.
    "cache": True,
    "inputs": INPUTS_ARE_READS,
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
    "not_at_submission":
        "it compares the public headers with a manifest the queue writes on the "
        "candidate (regen-embed-manifest in bx.toml, [land] derive), so it would "
        "refuse every branch that commits a header and leaves the manifest to "
        "the queue, as it should",
    # What its unit does that could write, and why no other unit on the machine
    # sees it ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "scripts/embed_manifest.py": "`check` compares the tree with its stamp and "
                                     "writes nothing; the commands that write a "
                                     "manifest are others",
    },
}
