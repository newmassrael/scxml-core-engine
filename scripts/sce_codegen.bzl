"""Bazel rules that generate code from SCE documents and compile it.

The Bazel form of cmake/SCECodegen.cmake's sce_add_forge and
sce_add_state_machine (docs/adr/0111, D6 and the amendment of 2026-12-08).
Loaded from the repository sce_local_repository creates, which places this
file at its root:

    load("@sce//:sce_codegen.bzl", "sce_generated_library")
    load("@kiosk_seams//:plan.bzl", "PLAN")

    sce_generated_library(
        name = "kiosk_seams",
        srcs = ["dispenser_body.c"],
        hdrs = ["dispenser_body.h"],
        copts = ["-std=c11"],
        plan = PLAN,
    )

The files a generation writes are the generator's to name. A plan is its
answer, asked when the repository `sce_codegen_plan` declares is fetched
(scripts/sce_repo.bzl): the documents, the language and the limits are
written there once, and a BUILD file names the plan and never a generated
file. Each generation of a plan is one action, which runs the generator with
the arguments and the environment the plan was asked with and declares the
files the plan names, all in the directory `<name>_generated` of the package.

What a cc target is given depends on the language, as what generated code
includes does:

  c11  The generated headers and sources are the library's own: compiled
       with it, found on an include path its dependents are not given, and
       the C runtimes generated C11 includes (@sce//:sce_forge_runtime_c,
       @sce//:sce_seam_runtime_c) are implementation dependencies of it, as
       sce_add_forge links them PRIVATE. What depends on the library sees the
       headers `hdrs` names, and a C runtime's include root only where it
       names that runtime itself. Bazel 7
       reads `implementation_deps` under --experimental_cc_implementation_deps.
  cpp  The generated headers are the library's public headers, on an include
       path its dependents are given, as a C++ machine's header is included
       by the program that runs it. The runtime they include comes from the
       tier `deps` names (@sce//:sce_base, @sce//:sce_core).

The C runtimes are cc targets of the repository like any other
(scripts/sce_repo.bzl). The C forge runtime's headers are `sce/c/forge/*.h`
and the C++ forge runtime's `sce/forge/*.h` (docs/adr/0111, the amendment of
2026-12-09 on order step 4), so one target may read both, and C written by
hand against a runtime (the body of a standard seam) is a cc_library that
names the runtimes it includes among its deps or implementation_deps.
"""

load("@rules_cc//cc:defs.bzl", "cc_library")

# The C runtimes generated C11 includes: the C forge runtime and the C seam
# runtime, each of which brings the header tier below it.
_C11_RUNTIMES = [
    Label("//:sce_forge_runtime_c"),
    Label("//:sce_seam_runtime_c"),
]

# The places a plan leaves in a generation's arguments for what only an action
# knows (scripts/sce_repo.bzl writes them): the directory the action writes
# into, and each document as the action is handed it.
_OUT = "{out}"
_DOCUMENT_OPEN = "{document:"
_DOCUMENT_CLOSE = "}"

def _filled(argument, documents, out_dir, label):
    """One argument of a plan's generation, as the action that runs it gives it."""
    if argument == _OUT:
        return out_dir
    if argument.startswith(_DOCUMENT_OPEN) and argument.endswith(_DOCUMENT_CLOSE):
        index = int(argument[len(_DOCUMENT_OPEN):-len(_DOCUMENT_CLOSE)])
        if index >= len(documents):
            fail("%s: the plan's arguments name document %d of %d" % (label, index, len(documents)))
        return documents[index].path
    return argument

def _sce_codegen_generation_impl(ctx):
    if not ctx.attr.files:
        fail("%s declares no file its generation writes: a plan names at least one" % ctx.label)
    documents = ctx.files.documents
    outputs = [
        ctx.actions.declare_file(ctx.attr.out_dir + "/" + name)
        for name in ctx.attr.files
    ]

    # Every file of a plan lands directly in the output directory, so the
    # first one's directory is the directory.
    out_dir = outputs[0].dirname
    ctx.actions.run(
        executable = ctx.executable.codegen,
        arguments = [
            _filled(argument, documents, out_dir, ctx.label)
            for argument in ctx.attr.arguments
        ],
        inputs = documents + ctx.files.imports,
        outputs = outputs,
        env = ctx.attr.environment,
        mnemonic = "SceCodegen",
        progress_message = "SCE: generating %s" % ", ".join([document.short_path for document in documents]),
    )
    return [DefaultInfo(files = depset(outputs))]

sce_codegen_generation = rule(
    implementation = _sce_codegen_generation_impl,
    attrs = {
        "documents": attr.label_list(
            mandatory = True,
            allow_files = True,
            doc = "The documents the generation is run on, in the order its plan names them.",
        ),
        "imports": attr.label_list(
            allow_files = True,
            doc = "Every other file the generation reads: what its documents import and " +
                  "include. An action is given the files it names and no others.",
        ),
        "arguments": attr.string_list(
            mandatory = True,
            doc = "The generator's arguments after the program, as the plan was asked with " +
                  "them, with its places for the output directory and each document.",
        ),
        "environment": attr.string_dict(
            doc = "The environment the plan was asked in, which the generation runs in.",
        ),
        "out_dir": attr.string(
            mandatory = True,
            doc = "The directory of the package the files are written into.",
        ),
        "files": attr.string_list(
            mandatory = True,
            doc = "The names of the files the generation writes, as its plan answered them.",
        ),
        "codegen": attr.label(
            mandatory = True,
            executable = True,
            cfg = "exec",
            allow_single_file = True,
            doc = "The sce-codegen program.",
        ),
    },
    doc = "Runs one generation of a plan and declares the files the plan names for it. " +
          "sce_generated_library declares one for each generation of its plan.",
)

def _declare_generations(name, plan, out_dir, testonly, tags):
    """Declares the generations of `plan` and returns their labels.

    A file two generations of a plan would write has the first as its one
    producer, and a generation whose first file another already writes is
    that one's and declares nothing, as a claim of the CMake module has it.
    """
    claimed = {}
    labels = []
    for index, generation in enumerate(plan["generations"]):
        if generation["files"][0] in claimed:
            continue
        files = [file for file in generation["files"] if file not in claimed]
        for file in files:
            claimed[file] = True
        target = "%s_generation_%d" % (name, index)
        sce_codegen_generation(
            name = target,
            documents = generation["documents"],
            imports = plan["imports"],
            arguments = generation["arguments"],
            environment = plan["environment"],
            out_dir = out_dir,
            files = files,
            codegen = plan["codegen"],
            testonly = testonly,
            tags = tags,
            visibility = ["//visibility:private"],
        )
        labels.append(":" + target)
    return labels

def sce_generated_library(
        name,
        plan,
        srcs = [],
        hdrs = [],
        deps = [],
        implementation_deps = [],
        copts = [],
        includes = [],
        **kwargs):
    """A cc_library that compiles what the generations of a plan write.

    Args:
      name: The library. Its generations are `<name>_generation_<n>`, and
        their files are written into `<name>_generated`.
      plan: The PLAN of a repository sce_codegen_plan declares.
      srcs: The library's own sources, which include the generated headers
        by their names.
      hdrs: The library's own public headers.
      deps: What the library depends on. For C++ it names the SCE tier the
        generated headers include.
      implementation_deps: What only the library's own compilation depends on.
      copts: The library's compile options. C11 is compiled with a C standard
        the consumer states here (`-std=c11`).
      includes: Include directories the library gives its dependents.
      **kwargs: Every other attribute of cc_library.
    """
    language = plan["language"]
    out_dir = name + "_generated"
    generated = _declare_generations(
        name,
        plan,
        out_dir,
        kwargs.get("testonly", False),
        kwargs.get("tags", []),
    )
    if language == "c11":
        # What the machines of a generation need linked beside them is a
        # compiled tier of the C runtime, which this repository does not build.
        for generation in plan["generations"]:
            if generation["requires"]:
                fail("sce_generated_library: %s compiles the generation of %s, whose machines " % (
                    name,
                    ", ".join(generation["documents"]),
                ) + "require %s: the compiled tiers of the C runtime that implement them " % (
                    ", ".join(generation["requires"])
                ) + "are no Bazel target yet (docs/adr/0111, the amendment of 2026-12-08)")

        # Where the generated files are, from the directory an action runs in:
        # an include path of this library alone, which a copt is and
        # `includes` is not.
        label = native.package_relative_label(":" + name)
        generated_dir = "/".join([part for part in [label.workspace_root, label.package, out_dir] if part])
        cc_library(
            name = name,
            srcs = srcs + generated,
            hdrs = hdrs,
            copts = ["-I$(BINDIR)/" + generated_dir] + copts,
            implementation_deps = implementation_deps + _C11_RUNTIMES,
            includes = includes,
            deps = deps,
            **kwargs
        )
    elif language == "cpp":
        cc_library(
            name = name,
            srcs = srcs,
            hdrs = hdrs + generated,
            copts = copts,
            implementation_deps = implementation_deps,
            includes = includes + [out_dir],
            deps = deps,
            **kwargs
        )
    else:
        fail("sce_generated_library: %s names a plan of %s, which no cc target " % (name, language) +
             "compiles: a plan generates c11 or cpp, and another language's build generates its own")
