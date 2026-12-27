# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The generations of a declared tree under Bazel (docs/adr/0237, D2 and step b).
#
# `sce_generation` is one generation: the generator run on one document, in an
# action whose inputs are that document, the documents it imports
# (document_imports.bzl), the inputs and the tools the declaration adds, and the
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
# `sce_rustfmt` is the formatter pass of one file: rustfmt of the Rust release the
# module pins, run in an action whose inputs are the file and that release, over the
# file alone. It reads its standard input, so a file that names modules (an index) is
# formatted without them, and reads no configuration, as the repository holds none.
#
# `sce_trees` declares every tree it is given: one `sce_generation` per document
# of each generation, its outputs under `<name>/<place>`, the index of a directory
# where the tree has one, the formatter pass of each file in a directory the tree
# formats, and, for a tree the checkout commits, one test per file that holds it to
# the committed file at `<place>/<file>`. A file that is formatted is first written
# under `<name>_unformatted/<place>`. A declaration is the data a file of
# tools/bazel/trees holds, which
# sce-build/tests/the_bazel_trial_declares_what_the_generator_writes.rs holds to
# the tree's manifest under tools/codegen/trees.
#
# A generation's output names are a function of its document's name (`{stem}`, or
# `{pascal}` where a file is named for the type it holds; docs/adr/0237 Q3,
# applicative): they are declared before anything runs.

load("@bazel_skylib//rules:diff_test.bzl", "diff_test")
load("@bazel_skylib//rules:write_file.bzl", "write_file")
load(":document_imports.bzl", "DOCUMENT_IMPORTS")

# The argument the document's path is given as.
_SOURCE = "{src}"

# The argument the generator's output directory is given as, spelled as
# `sce_build::action::generation::OUTPUT_PLACEHOLDER` spells it.
_OUTPUT = "{out}"

# The parts of an output's name, and of the place it goes, that its document's name
# is given as: the name as it is, and each of its words capitalized and joined.
_STEM = "{stem}"
_PASCAL = "{pascal}"

# The part of an index's line that the name of a module is given as.
_MODULE = "{module}"

# What every run is given, as `base_environment` of
# sce-build/crates/facade/action/generation.rs gives a run whose generator reads the
# run-time files it compiles in.
_BASE_ENVIRONMENT = {
    "SCE_RUN_TIME_FILES": "compiled-in",
    "SCE_WORKSPACE_ROOT": ".",
}

# The tools a generation may run, each with the program and the variable the
# generator is told it by (`override_var_for` of
# sce-build/crates/toolchain/src/toolchain.rs), so that it looks for none on the
# machine. The path is from the directory the action runs in, where the generator
# runs it.
_TOOLS = {
    "clang-format": struct(program = "//tools/bazel:clang_format", variable = "SCE_TOOL_CLANG_FORMAT"),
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
    programs = []
    for tool, variable in ctx.attr.tools.items():
        program = tool.files.to_list()
        if len(program) != 1:
            fail("%s: the tool %s is one program, and %s is %d files" % (ctx.label, variable, tool.label, len(program)))
        environment[variable] = program[0].path
        programs.extend(program)

    ctx.actions.run_shell(
        command = _RUN,
        arguments = [args],
        inputs = [document] + ctx.files.inputs,
        tools = [ctx.attr._generator[DefaultInfo].files_to_run] + programs,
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
        "tools": attr.label_keyed_string_dict(
            doc = "The programs the generator runs, each by the variable it is told it by.",
            allow_files = True,
            cfg = "exec",
        ),
        "_generator": attr.label(
            default = Label("//sce-build:sce-codegen"),
            executable = True,
            cfg = "exec",
        ),
    },
)

_RUST_TOOLCHAIN = Label("@rules_rust//rust:toolchain_type")
_RUSTFMT_TOOLCHAIN = Label("@rules_rust//rust/rustfmt:toolchain_type")

# Formats one file. Arguments: rustfmt, the edition, the file, the formatted file.
# The empty configuration it is given is the one it would find: none is looked for in
# the directories above the action's, which are the machine's.
_RUSTFMT = """set -eu
"$1" --edition "$2" --quiet --config-path /dev/null < "$3" > "$4"
"""

def _sce_rustfmt_impl(ctx):
    formatter = ctx.toolchains[_RUSTFMT_TOOLCHAIN]
    edition = ctx.toolchains[_RUST_TOOLCHAIN].default_edition
    if not edition:
        fail("%s: the Rust toolchain of MODULE.bazel names no edition to format by" % ctx.label)
    ctx.actions.run_shell(
        command = _RUSTFMT,
        arguments = [formatter.rustfmt.path, edition, ctx.file.src.path, ctx.outputs.out.path],
        inputs = [ctx.file.src],
        tools = [formatter.all_files],
        outputs = [ctx.outputs.out],
        mnemonic = "SceRustfmt",
        progress_message = "Formatting %{output}",
        toolchain = _RUSTFMT_TOOLCHAIN,
    )
    return [DefaultInfo(files = depset([ctx.outputs.out]))]

sce_rustfmt = rule(
    implementation = _sce_rustfmt_impl,
    doc = "One Rust file formatted by the pinned release's rustfmt, in the module's edition.",
    attrs = {
        "out": attr.output(
            doc = "The formatted file.",
            mandatory = True,
        ),
        "src": attr.label(
            doc = "The file as it was written.",
            allow_single_file = [".rs"],
            mandatory = True,
        ),
    },
    toolchains = [
        _RUST_TOOLCHAIN,
        _RUSTFMT_TOOLCHAIN,
    ],
)

# The formatters a tree may be kept in, each with the files of a directory it formats.
_FORMATTED_BY = {
    "rustfmt": struct(rule = sce_rustfmt, suffix = ".rs"),
}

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

def _committed_label(tree, path):
    """The label of the committed file at `path`, of the package of the checkout that holds it."""
    holder = ""
    for package in tree.get("packages", []):
        if path.startswith(package + "/") and len(package) > len(holder):
            holder = package
    if not holder:
        return "//:" + path
    return "//%s:%s" % (holder, path[len(holder) + 1:])

def _held_to_the_committed_file(name, tree, target, path):
    """Declares the test that the file at `path` of the tree `name`, which `target` writes, is the committed one."""
    test = "%s_%s" % (target, _label_part(path.rpartition("/")[2]))
    diff_test(
        name = test,
        file1 = ":%s/%s" % (name, path),
        file2 = _committed_label(tree, path),
    )
    return ":" + test

def _is_named_by(pattern, name):
    """Whether `name` matches `pattern`, a name that may hold one `*`."""
    head, star, tail = pattern.partition("*")
    if "*" in tail:
        fail("a pattern of a tree holds at most one * in a name, and %s holds more" % pattern)
    if not star:
        return name == pattern
    return len(name) >= len(head) + len(tail) and name.startswith(head) and name.endswith(tail)

def _is_directory_of(pattern, directory):
    """Whether `directory` matches `pattern`, each of whose components may hold one `*`."""
    patterns = pattern.split("/")
    names = directory.split("/")
    return len(patterns) == len(names) and all([_is_named_by(patterns[i], names[i]) for i in range(len(names))])

def _formatter(tree, path):
    """The name of the formatter the file at `path` is kept in, or None."""
    for declared in tree.get("formats", []):
        if not path.endswith(_FORMATTED_BY[declared["tool"]].suffix):
            continue
        if any([_is_directory_of(pattern, path.rpartition("/")[0]) for pattern in declared["directories"]]):
            return declared["tool"]
    return None

def _written_at(name, tree, path):
    """Where what writes the file at `path` of the tree `name` writes it: beside the tree when it is formatted after."""
    return "%s/%s" % (name + "_unformatted" if _formatter(tree, path) else name, path)

def _finished(name, tree, target, paths):
    """Declares what stands between `target`, which writes the files at `paths`, and the tree.

    Answers the targets that give the files as the tree holds them, and the tests
    that hold them to the committed ones.
    """
    given = []
    for path in paths:
        tool = _formatter(tree, path)
        if tool:
            formatted = "%s_%s_%s" % (target, _label_part(path.rpartition("/")[2]), tool)
            _FORMATTED_BY[tool].rule(
                name = formatted,
                src = ":" + _written_at(name, tree, path),
                out = "%s/%s" % (name, path),
            )
            given.append(":" + formatted)
        elif ":" + target not in given:
            given.append(":" + target)
    tests = []
    if tree["committed"]:
        tests = [_held_to_the_committed_file(name, tree, target, path) for path in paths]
    return given, tests

def _index_text(declared, files):
    """The text of an index beside `files`: its header, and a line for each module of each of its entries."""
    modules = sorted([file for file in files if file != declared["file"]])
    if not modules:
        fail("%s/%s is the index of a directory the tree writes no file in" % (declared["directory"], declared["file"]))
    text = declared["header"]
    for entry in declared.get("entries", []):
        for module in modules:
            if _is_named_by(entry["files"], module):
                text += entry["line"].replace(_MODULE, module.rpartition(".")[0])
    return text

def _read_beside(generation, document):
    """The files the generation reads beside `document`: what its arguments name, and what the document imports."""
    patterns = generation.get("inputs", []) + DOCUMENT_IMPORTS.get(document, [])
    return native.glob(patterns, allow_empty = False) if patterns else []

def _sce_tree(name, tree):
    """Declares the files of `tree` as `name`, and answers the tests that hold them to the committed ones."""
    generated = []
    tests = []
    files_in = {}
    for index, generation in enumerate(tree["generations"]):
        for document in native.glob(generation["documents"], allow_empty = False):
            stem = _stem(document)
            target = "%s_%d_%s" % (name, index, _label_part(stem))
            place = _named(generation["place"], stem)
            paths = ["%s/%s" % (place, _named(output, stem)) for output in generation["outputs"]]
            sce_generation(
                name = target,
                document = document,
                arguments = generation["arguments"],
                environment = generation.get("environment", {}),
                inputs = _read_beside(generation, document),
                tools = {_TOOLS[tool].program: _TOOLS[tool].variable for tool in generation.get("tools", [])},
                outs = [_written_at(name, tree, path) for path in paths],
            )
            given, held = _finished(name, tree, target, paths)
            generated.extend(given)
            tests.extend(held)
            for path in paths:
                directory, _, file = path.rpartition("/")
                files_in.setdefault(directory, []).append(file)
    for index, declared in enumerate(tree.get("indexes", [])):
        target = "%s_index_%d" % (name, index)
        path = "%s/%s" % (declared["directory"], declared["file"])
        write_file(
            name = target,
            out = _written_at(name, tree, path),
            content = _index_text(declared, files_in.get(declared["directory"], [])).split("\n"),
            newline = "unix",
        )
        given, held = _finished(name, tree, target, [path])
        generated.extend(given)
        tests.extend(held)
    native.filegroup(
        name = name,
        srcs = generated,
    )
    return tests

def sce_trees(trees):
    """Declares every tree of `trees`, each the data of a file of tools/bazel/trees.

    A tree is the target of its name with `_` for `-`, and each of its files is at
    `<target>/<place>/<file>` in this package's output tree, and `every_tree` is all of
    them. `<target>_is_the_committed_tree` holds a committed tree to the checkout, and
    `every_tree_is_the_committed_tree` each of them.

    Args:
        trees: the declarations, each with `tree` (its name), `committed` and
            `generations`, each with `documents` (glob patterns), `arguments`,
            `place` and `outputs` (names, `{stem}` or `{pascal}` the document's
            name, which `place` may hold as well), and optionally `environment`,
            `inputs` (glob patterns of what its arguments name beside its document) and
            `tools` (the names of those the generator runs); and optionally
            `indexes`, each the `file` of a `directory` that holds `header` and,
            for each of its `entries`, the `line` of each module (`{module}` its
            name) whose file `files` matches; `formats`, each a `tool` and the
            `directories` (patterns) whose files it formats; and `packages`, the
            packages below the root that hold the committed files, each of which
            exports them.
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
    native.filegroup(
        name = "every_tree",
        srcs = [":" + tree["tree"].replace("-", "_") for tree in trees],
    )
    native.test_suite(
        name = "every_tree_is_the_committed_tree",
        tests = held,
    )
