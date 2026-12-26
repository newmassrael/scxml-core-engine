# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The generations of a declared tree under Bazel (docs/adr/0237, D2 and step b).
#
# `sce_generation` is one generation: the generator run on one document, in an
# action whose inputs are that document, the inputs the declaration adds, and the
# generator, and whose outputs are the files the declaration names. Nothing else
# reaches the action: the templates and the schemas are compiled into the binary
# (`SCE_RUN_TIME_FILES=compiled-in`, docs/adr/0097, the amendment of 2026-11-29),
# and an `sce:std/...` import is read from the copy the binary carries. An action
# keyed on its inputs is cut off where its output is the same bytes, so a generator
# change that moves no byte of a file runs nothing downstream of it.
#
# The generator writes into a directory of the action's own and the declared files
# are copied out of it, as `materialize` places what `keep` keeps: a file the
# generator writes beside them (a source map) is not an output, and two actions
# that place into one directory never write into one directory.
#
# `sce_trees` declares every tree it is given: one `sce_generation` per document
# of each generation, its outputs under `<name>/<place>`, the index of a directory
# where the tree has one, and, for a tree the checkout commits, one test per file
# that holds it to the committed file at `<place>/<file>`. A declaration is the data
# a file of tools/bazel/trees holds, which
# sce-build/tests/the_bazel_trial_declares_what_the_generator_writes.rs holds to
# the tree's manifest under tools/codegen/trees.
#
# A generation's output names are a function of its document's name (`{stem}`, or
# `{pascal}` where a file is named for the type it holds; docs/adr/0237 Q3,
# applicative): they are declared before anything runs.

load("@bazel_skylib//rules:diff_test.bzl", "diff_test")
load("@bazel_skylib//rules:write_file.bzl", "write_file")

# The argument the document's path is given as.
_SOURCE = "{src}"

# The argument the generator's output directory is given as, spelled as
# `sce_build::action::generation::OUTPUT_PLACEHOLDER` spells it.
_OUTPUT = "{out}"

# The parts of an output's name, and of the place it goes, that its document's name
# is given as: the name as it is, and each of its words capitalized and joined.
_STEM = "{stem}"
_PASCAL = "{pascal}"

# What every run is given, as `base_environment` of
# sce-build/crates/facade/action/generation.rs gives a run whose generator reads the
# run-time files it compiles in.
_BASE_ENVIRONMENT = {
    "SCE_RUN_TIME_FILES": "compiled-in",
    "SCE_WORKSPACE_ROOT": ".",
}

# Runs the generator into a directory of its own and copies out the files the
# rule declares. Arguments: the generator, the directory of the outputs, the
# number of output names, the names, then the generator's arguments, where an
# argument that is the output placeholder is replaced by the directory.
_RUN = """set -eu
generator="$1"
destination="$2"
count="$3"
shift 3
names=""
i=0
while [ "$i" -lt "$count" ]; do
    names="$names $1"
    shift
    i=$((i + 1))
done
scratch="$(mktemp -d "${TMPDIR:-/tmp}/sce-generation.XXXXXX")"
trap 'rm -rf "$scratch"' EXIT
total=$#
i=0
while [ "$i" -lt "$total" ]; do
    argument="$1"
    shift
    if [ "$argument" = "{out}" ]; then
        set -- "$@" "$scratch"
    else
        set -- "$@" "$argument"
    fi
    i=$((i + 1))
done
"$generator" "$@"
for name in $names; do
    if [ ! -f "$scratch/$name" ]; then
        echo "sce_generation: the generator wrote no $name, which the declaration names; it wrote:" >&2
        ls -A "$scratch" >&2
        exit 1
    fi
    cp "$scratch/$name" "$destination/$name"
done
"""

def _sce_generation_impl(ctx):
    document = ctx.file.document
    outputs = ctx.outputs.outs
    if not outputs:
        fail("%s: a generation declares at least one output" % ctx.label)
    destination = outputs[0].dirname
    for output in outputs:
        if output.dirname != destination:
            fail("%s: every output of a generation is in one directory, and %s is not in %s" % (
                ctx.label,
                output.short_path,
                destination,
            ))
    arguments = []
    for argument in ctx.attr.arguments:
        if argument == _OUTPUT:
            arguments.append(argument)
        elif _OUTPUT in argument:
            fail("%s: %s is given as an argument of its own, and %r holds it" % (ctx.label, _OUTPUT, argument))
        else:
            arguments.append(argument.replace(_SOURCE, document.path))
    if _OUTPUT not in arguments:
        fail("%s: a generation is given its output directory as %s" % (ctx.label, _OUTPUT))

    args = ctx.actions.args()
    args.add(ctx.executable._generator)
    args.add(destination)
    args.add(str(len(outputs)))
    args.add_all([output.basename for output in outputs])
    args.add_all(arguments)

    environment = dict(_BASE_ENVIRONMENT)
    environment.update(ctx.attr.environment)

    ctx.actions.run_shell(
        command = _RUN,
        arguments = [args],
        inputs = [document] + ctx.files.inputs,
        tools = [ctx.attr._generator[DefaultInfo].files_to_run],
        outputs = outputs,
        env = environment,
        use_default_shell_env = True,
        mnemonic = "SceGeneration",
        progress_message = "Generating %{output} from " + document.short_path,
    )
    return [DefaultInfo(files = depset(outputs))]

sce_generation = rule(
    implementation = _sce_generation_impl,
    doc = "One generation: the generator run on one document, with declared outputs.",
    attrs = {
        "arguments": attr.string_list(
            doc = "The generator's arguments; {src} is the document's path, {out} the output directory.",
            mandatory = True,
        ),
        "document": attr.label(
            doc = "The document the generation reads.",
            allow_single_file = [".scxml"],
            mandatory = True,
        ),
        "environment": attr.string_dict(
            doc = "What the generation's run is given beside the base environment.",
        ),
        "inputs": attr.label_list(
            doc = "Files the run reads beside its document.",
            allow_files = True,
        ),
        "outs": attr.output_list(
            doc = "The files the generation writes, each in one directory.",
            mandatory = True,
        ),
        "_generator": attr.label(
            default = Label("//sce-build:sce-codegen"),
            executable = True,
            cfg = "exec",
        ),
    },
)

def _stem(path):
    name = path.rpartition("/")[2]
    if not name.endswith(".scxml"):
        fail("a document of a tree is an .scxml file, and %s is not" % path)
    return name[:-len(".scxml")]

def _named(text, stem):
    """`text` with the name of a document filled in."""
    pascal = "".join([word[:1].upper() + word[1:] for word in stem.split("_")])
    return text.replace(_STEM, stem).replace(_PASCAL, pascal)

def _label_part(text):
    return "".join([c if c.isalnum() or c == "_" else "_" for c in text.elems()])

def _held_to_the_committed_file(name, target, place, file):
    """Declares the test that `file` of the tree `name`, which `target` writes, is the committed one."""
    test = "%s_%s" % (target, _label_part(file))
    diff_test(
        name = test,
        file1 = ":%s/%s/%s" % (name, place, file),
        file2 = ":%s/%s" % (place, file),
    )
    return ":" + test

def _sce_tree(name, tree):
    """Declares the files of `tree` as `name`, and answers the tests that hold them to the committed ones."""
    generated = []
    tests = []
    for index, generation in enumerate(tree["generations"]):
        for document in native.glob(generation["documents"], allow_empty = False):
            stem = _stem(document)
            target = "%s_%d_%s" % (name, index, _label_part(stem))
            place = _named(generation["place"], stem)
            files = [_named(output, stem) for output in generation["outputs"]]
            sce_generation(
                name = target,
                document = document,
                arguments = generation["arguments"],
                environment = generation.get("environment", {}),
                inputs = generation.get("inputs", []),
                outs = ["%s/%s/%s" % (name, place, file) for file in files],
            )
            generated.append(":" + target)
            if tree["committed"]:
                tests.extend([_held_to_the_committed_file(name, target, place, file) for file in files])
    for index, declared in enumerate(tree.get("indexes", [])):
        target = "%s_index_%d" % (name, index)
        write_file(
            name = target,
            out = "%s/%s/%s" % (name, declared["directory"], declared["file"]),
            content = declared["header"].split("\n"),
            newline = "unix",
        )
        generated.append(":" + target)
        if tree["committed"]:
            tests.append(_held_to_the_committed_file(name, target, declared["directory"], declared["file"]))
    native.filegroup(
        name = name,
        srcs = generated,
    )
    return tests

def sce_trees(trees):
    """Declares every tree of `trees`, each the data of a file of tools/bazel/trees.

    A tree is the target of its name with `_` for `-`, and each of its files is at
    `<target>/<place>/<file>` in this package's output tree. `<target>_is_the_committed_tree`
    holds a committed tree to the checkout, and `every_tree_is_the_committed_tree`
    each of them.

    Args:
        trees: the declarations, each with `tree` (its name), `committed` and
            `generations`, each with `documents` (glob patterns), `arguments`,
            `place` and `outputs` (names, `{stem}` or `{pascal}` the document's
            name, which `place` may hold as well), and optionally `environment` and
            `inputs`; and optionally `indexes`, each the `file` of a `directory`
            that holds `header`.
    """
    if native.package_name() != "":
        fail("sce_trees reads its documents from the root of the module, so it is called in //:BUILD.bazel")
    held = []
    for tree in trees:
        name = tree["tree"].replace("-", "_")
        tests = _sce_tree(name, tree)
        if tree["committed"]:
            suite = name + "_is_the_committed_tree"
            native.test_suite(
                name = suite,
                tests = tests,
            )
            held.append(":" + suite)
    native.test_suite(
        name = "every_tree_is_the_committed_tree",
        tests = held,
    )
