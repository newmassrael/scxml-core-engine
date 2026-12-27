# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The verdict of a deployment's seams as actions, and the deployment that holds it
# (docs/adr/0238, D3 and order step 4).
#
# `sce_seam_body` proves one body: a cheap action writes the manifest of that
# implementation alone (`formal seams --alone`), and the one that proves it reads that
# text, the files of the body's unit and the tools of its lane. An edit of another
# entry moves the manifest, and ends at a text that did not change.
#
# `sce_seam_verdict` is the verdict of the whole manifest: what each body's target
# reached, and a run over the declaration and the premises (`--apart`), which needs no
# tool. That run refuses a manifest one of whose bodies has no target, and a premise
# the manifest's `assumed` does not name (`--refuse-premises`).
#
# `sce_deployment` is the program a deployment starts, with the verdict in its
# validation output group: a build of it runs the verdict and fails with it, and a
# verdict that moves recompiles nothing.
#
# A judgement reads one directory as its root. An action makes it of its declared
# files, each at its path in the repository that holds it, whether the file is written
# or generated; so a manifest names the C headers of this repository by their path in
# it, beside the files of its own.

# What every run of the generator is given, as sce_tree.bzl gives a generation.
_ENVIRONMENT = {
    "SCE_RUN_TIME_FILES": "compiled-in",
    "SCE_WORKSPACE_ROOT": ".",
}

# The megabytes of data a checker and each process it starts may use, which is what
# the action asks of the machine too: a run told `auto` would take the whole machine
# for its own while others run beside it.
_MEGABYTES = 8192

SceSeamBodyInfo = provider(
    doc = "The verdict of one body of a seams manifest.",
    fields = {
        "manifest": "The manifest that declares the body.",
        "unit": "The name of the body's unit, as `formal seams --list-units` prints it.",
        "verdict": "What the judge said of the body, written only where it holds.",
    },
)

SceSeamVerdictInfo = provider(
    doc = "The verdict of a whole seams manifest.",
    fields = {
        "verdicts": "A depset of what the judge said of each body and of the declaration.",
    },
)

# Makes the root of a judgement and runs the judge over it. Arguments: the judge, the
# list of the files (one a line, where it is and where it goes, a tab between), the
# file of the verdict, then the judge's own. What a judge that refuses said is shown.
_JUDGE = """set -eu
judge="$1"
placed="$2"
verdict="$3"
shift 3
root="$(mktemp -d "${TMPDIR:-/tmp}/sce-seams.XXXXXX")"
trap 'rm -rf "$root"' EXIT
tab="$(printf '\\t')"
while IFS="$tab" read -r from to; do
    mkdir -p "$root/$(dirname "$to")"
    cp "$from" "$root/$to"
done < "$placed"
status=0
"$judge" formal seams --root "$root" "$@" > "$verdict" || status=$?
if [ "$status" -ne 0 ]; then
    cat "$verdict" >&2
fi
exit "$status"
"""

def _placed(file):
    """Where the root of a judgement holds `file`: at its path in its repository."""
    path = file.short_path
    if path.startswith("../"):
        # `../<repository>/<path>`, of a file of another repository than the main one.
        return path.split("/", 2)[2]
    return path

def _judge(ctx, manifest, files, arguments, verdict, mnemonic, message, tools = [], resource_set = None):
    """Declares the run of the judge over `files` that writes `verdict`."""
    places = {}
    for file in files:
        place = _placed(file)
        if place in places and places[place] != file:
            fail("%s: %s and %s both stand at %s of the judge's root" % (
                ctx.label,
                places[place].path,
                file.path,
                place,
            ))
        places[place] = file
    listed = ctx.actions.declare_file(verdict.basename + ".files", sibling = verdict)
    ctx.actions.write(
        output = listed,
        content = "".join(["%s\t%s\n" % (file.path, place) for place, file in places.items()]),
    )
    ctx.actions.run_shell(
        command = _JUDGE,
        arguments = [
            ctx.executable._generator.path,
            listed.path,
            verdict.path,
            "--manifest",
            manifest.path,
        ] + arguments,
        inputs = depset([manifest, listed] + files, transitive = tools),
        tools = [ctx.attr._generator[DefaultInfo].files_to_run],
        outputs = [verdict],
        env = _ENVIRONMENT,
        use_default_shell_env = True,
        mnemonic = mnemonic,
        progress_message = message,
        resource_set = resource_set,
    )

def _of_a_proof(_os, _inputs):
    """What a proof takes of the machine it runs on: one core, and the memory it may use."""
    return {"cpu": 1, "memory": _MEGABYTES}

def _sce_seam_body_impl(ctx):
    lanes = {"c11": ctx.attr._c11, "rust": ctx.attr._rust}
    lane = ctx.attr.unit.partition("/")[0]
    if lane not in lanes:
        fail("%s: the unit %s is of no lane a body is proved in (%s)" % (
            ctx.label,
            ctx.attr.unit,
            ", ".join(sorted(lanes)),
        ))

    alone = ctx.actions.declare_file(ctx.label.name + ".manifest.json")
    ctx.actions.run_shell(
        command = '"$1" formal seams --manifest "$2" --alone "$3" > "$4"',
        arguments = [
            ctx.executable._generator.path,
            ctx.file.manifest.path,
            ctx.attr.unit,
            alone.path,
        ],
        inputs = [ctx.file.manifest],
        tools = [ctx.attr._generator[DefaultInfo].files_to_run],
        outputs = [alone],
        env = _ENVIRONMENT,
        use_default_shell_env = True,
        mnemonic = "SceSeamEntry",
        progress_message = "Reading the entry of " + ctx.attr.unit,
    )

    verdict = ctx.actions.declare_file(ctx.label.name + ".verdict")
    _judge(
        ctx,
        manifest = alone,
        files = ctx.files.files,
        arguments = [
            "--tools",
            ctx.file._pins.dirname,
            "--memory",
            str(_MEGABYTES),
        ],
        verdict = verdict,
        mnemonic = "SceSeamProof",
        message = "Proving " + ctx.attr.unit,
        tools = [depset([ctx.file._pins]), lanes[lane][DefaultInfo].files],
        resource_set = _of_a_proof,
    )
    return [
        DefaultInfo(files = depset([verdict])),
        SceSeamBodyInfo(
            manifest = ctx.file.manifest,
            unit = ctx.attr.unit,
            verdict = verdict,
        ),
    ]

_GENERATOR = {
    "_generator": attr.label(
        default = Label("//sce-build:sce-codegen"),
        executable = True,
        cfg = "exec",
    ),
}

sce_seam_body = rule(
    implementation = _sce_seam_body_impl,
    doc = "The verdict of one body a seams manifest declares, proved over the files named here and no other.",
    attrs = dict(_GENERATOR, **{
        "files": attr.label_list(
            doc = "Every file a judgement of the body reads, as `formal seams --list-units` names them.",
            allow_files = True,
            mandatory = True,
        ),
        "manifest": attr.label(
            doc = "The seams manifest that declares the body.",
            allow_single_file = [".json"],
            mandatory = True,
        ),
        "unit": attr.string(
            doc = "The name of the body's unit, as `formal seams --list-units` prints it.",
            mandatory = True,
        ),
        "_c11": attr.label(default = Label("@sce_seam_tools//:c11")),
        "_pins": attr.label(
            default = Label("@sce_seam_tools//:pins"),
            allow_single_file = True,
        ),
        "_rust": attr.label(default = Label("@sce_seam_tools//:rust")),
    }),
)

def _sce_seam_verdict_impl(ctx):
    arguments = ["--refuse-premises"]
    verdicts = []
    for target in ctx.attr.bodies:
        body = target[SceSeamBodyInfo]
        if body.manifest != ctx.file.manifest:
            fail("%s: %s is judged as %s declares it, and this verdict is of %s" % (
                ctx.label,
                target.label,
                body.manifest.short_path,
                ctx.file.manifest.short_path,
            ))
        arguments += ["--apart", body.unit]
        verdicts.append(body.verdict)
    declaration = ctx.actions.declare_file(ctx.label.name + ".declaration")
    _judge(
        ctx,
        manifest = ctx.file.manifest,
        files = ctx.files.files,
        arguments = arguments,
        verdict = declaration,
        mnemonic = "SceSeamDeclaration",
        message = "Judging the declaration of " + ctx.file.manifest.short_path,
    )
    held = depset(verdicts + [declaration])
    return [
        DefaultInfo(files = held),
        SceSeamVerdictInfo(verdicts = held),
    ]

sce_seam_verdict = rule(
    implementation = _sce_seam_verdict_impl,
    doc = "The verdict of a seams manifest: of each of its bodies, of its declaration and of its premises.",
    attrs = dict(_GENERATOR, **{
        "bodies": attr.label_list(
            doc = "The sce_seam_body of each implementation of the manifest; one left out is refused.",
            mandatory = True,
            allow_empty = False,
            providers = [SceSeamBodyInfo],
        ),
        "files": attr.label_list(
            doc = "Every file the declaration is judged over, as its unit in `formal seams --list-units` names them, but the manifest.",
            allow_files = True,
            mandatory = True,
        ),
        "manifest": attr.label(
            doc = "The seams manifest.",
            allow_single_file = [".json"],
            mandatory = True,
        ),
    }),
)

def _sce_deployment_impl(ctx):
    started = ctx.actions.declare_file(ctx.label.name)
    ctx.actions.symlink(
        output = started,
        target_file = ctx.executable.program,
        is_executable = True,
    )
    return [
        DefaultInfo(
            executable = started,
            files = depset([started]),
            runfiles = ctx.runfiles().merge(ctx.attr.program[DefaultInfo].default_runfiles),
        ),
        OutputGroupInfo(_validation = ctx.attr.verdict[SceSeamVerdictInfo].verdicts),
    ]

sce_deployment = rule(
    implementation = _sce_deployment_impl,
    doc = "The program of a deployment, whose build holds the verdict of its seams.",
    executable = True,
    attrs = {
        "program": attr.label(
            doc = "The program the deployment starts.",
            executable = True,
            cfg = "target",
            mandatory = True,
        ),
        "verdict": attr.label(
            doc = "The sce_seam_verdict of the manifest that declares the bodies the program runs.",
            mandatory = True,
            providers = [SceSeamVerdictInfo],
        ),
    },
)
