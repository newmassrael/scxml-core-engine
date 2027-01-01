# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Rust lane of a build of this module and of one that takes it (docs/adr/0238, D2
# and D5, order step 5): a document's generation as a library, the body of a seam as
# one, and the program that puts them together.
#
# `sce_generated_library` generates one document and compiles what the generator writes
# as a crate of the target's name. A seam's crate is its interface: the operations'
# trait, the checked caller and the world's trait. A statechart's is its machine. What a
# crate depends on is derived: the runtimes, and the crates of the documents `imports`
# names. A generated unit names one it imports as its sibling (`super::dispenser`), so
# the crate gives the unit as a module of its root, and beside it the modules of every
# crate it imports: each unit is compiled once, and its types are one crate's.
#
# `sce_body_library` compiles the body of a seam. Its source names the interface as a
# module of its own crate (`crate::generated::dispenser`), as the judge of seams reads
# it, and the build writes that module as the interface crate's.
#
# `sce_program` compiles a program over machines and bodies.
#
# Each is a symbolic macro, so a target it makes is visible to the macros of this package
# and to no other target, one written by hand in the same BUILD file included. A library
# is therefore named where one of these macros takes it, and has no other user: a
# machine's by the program that runs it, a body's by the program it is part of, and an
# interface's by these and by the documents that import it. No `visibility` widens that.
# A document whose import has no library here is refused: its generation is not given the
# document it imports.
#
# A label a BUILD file gives a macro is seen from that file, which no target of a macro is
# visible to. So each library has an alias beside it, which the macros name in its place:
# a label a macro derives is seen from this file.

load("@rules_rust//rust:defs.bzl", "rust_binary", "rust_library")
load(":sce_tree.bzl", "sce_generation")

# The edition the generator writes Rust in, which is the one of this repository's crates.
_EDITION = "2021"

# The crates a generated unit may name (docs/SCE_SEAMS.md, section 4.1), which every
# crate here is given; the bounded types of a seam are the forge runtime's `portable`.
# sce-build/tests/a_rust_library_of_a_document_is_what_the_generator_writes.rs holds the
# units of the consumer smoke to them.
_RUNTIMES = [
    Label("//backends/rust/forge-runtime:sce_forge_runtime"),
    Label("//backends/rust/runtime:sce_rust_runtime"),
]

# The generator's arguments, over what sce_tree.bzl gives a run.
_ARGUMENTS = ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"]

# What the file of a statechart's machine is named with after the document's stem.
_MACHINE = "_sm"

# The targets a library is made with, by what each adds to the library's name.
_GENERATION = "_generation"
_ROOT = "_root"
_CRATE = "_crate"

SceUnitsInfo = provider(
    doc = "The generated units a crate gives as modules of its root.",
    fields = {
        "crate": "The name of the crate.",
        "units": "A depset of the units, each its `module` and the `library` that compiles it.",
    },
)

def _modules(ctx, imports):
    """The units the crates `imports` give, each by its module, with the crate it is taken from."""
    crates = {}
    modules = {}
    for target in imports:
        given = target[SceUnitsInfo]
        if given.crate in crates:
            fail("%s: %s and %s are both the crate %s" % (ctx.label, crates[given.crate], target.label, given.crate))
        crates[given.crate] = target.label
        for unit in given.units.to_list():
            held = modules.setdefault(unit.module, struct(crate = given.crate, library = unit.library))
            if held.library != unit.library:
                fail("%s: the unit %s is compiled by %s and by %s" % (
                    ctx.label,
                    unit.module,
                    held.library,
                    unit.library,
                ))
    return modules

def _sce_unit_root_impl(ctx):
    modules = _modules(ctx, ctx.attr.imports)
    if ctx.attr.module in modules:
        fail("%s: %s is the unit %s already" % (ctx.label, modules[ctx.attr.module].library, ctx.attr.module))
    ctx.actions.write(
        output = ctx.outputs.out,
        content = "".join(
            ["//! The unit `%s`, and the units it imports.\n\npub mod %s;\n" % (ctx.attr.module, ctx.attr.module)] +
            ["pub use ::%s::*;\n" % target[SceUnitsInfo].crate for target in ctx.attr.imports],
        ),
    )
    return [
        DefaultInfo(files = depset([ctx.outputs.out])),
        SceUnitsInfo(
            crate = ctx.attr.crate,
            units = depset(
                [struct(module = ctx.attr.module, library = str(ctx.label))],
                transitive = [target[SceUnitsInfo].units for target in ctx.attr.imports],
            ),
        ),
    ]

_sce_unit_root = rule(
    implementation = _sce_unit_root_impl,
    doc = "The root of a generated unit's crate.",
    attrs = {
        "crate": attr.string(
            doc = "The name of the crate.",
            mandatory = True,
        ),
        "imports": attr.label_list(
            doc = "The roots of the crates of the documents the unit's imports.",
            providers = [SceUnitsInfo],
        ),
        "module": attr.string(
            doc = "The module the unit is, by the name of its file.",
            mandatory = True,
        ),
        "out": attr.output(
            doc = "The root, beside the unit.",
            mandatory = True,
        ),
    },
)

def _sce_interface_modules_impl(ctx):
    files = []
    for module, unit in _modules(ctx, ctx.attr.interfaces).items():
        file = ctx.actions.declare_file("%s/%s.rs" % (ctx.attr.directory, module))
        ctx.actions.write(
            output = file,
            content = "pub use ::%s::%s::*;\n" % (unit.crate, module),
        )
        files.append(file)
    return [DefaultInfo(files = depset(files))]

_sce_interface_modules = rule(
    implementation = _sce_interface_modules_impl,
    doc = "The modules a body's crate names the units of its interfaces by.",
    attrs = {
        "directory": attr.string(
            doc = "The directory of the package the modules stand in.",
            mandatory = True,
        ),
        "interfaces": attr.label_list(
            doc = "The roots of the interfaces' crates.",
            providers = [SceUnitsInfo],
            mandatory = True,
        ),
    },
)

def _beside(label, suffix):
    """The target `sce_generated_library` makes beside the library `label`."""
    return label.same_package_label(label.name + suffix)

def _stem(label):
    name = label.name.rpartition("/")[2]
    if not name.endswith(".scxml"):
        fail("a document is an .scxml file, and %s is not" % label)
    return name[:-len(".scxml")]

def _sce_crate_alias(name):
    """The alias of the library `name` that the macros of this file name it by."""
    native.alias(
        name = name + _CRATE,
        actual = ":" + name,
        visibility = ["//visibility:private"],
    )

def _sce_generated_library_impl(name, visibility, document, statechart, unit, imports, limits):  # buildifier: disable=unused-variable
    if (document == None) == (statechart == None):
        fail("%s: a library is generated from one `document` or from one `statechart`" % name)
    read = document or statechart
    module = unit or _stem(read) + (_MACHINE if statechart else "")
    sce_generation(
        name = name + _GENERATION,
        outs = ["%s_src/%s.rs" % (name, module)],
        arguments = _ARGUMENTS,
        document = read,
        imports = [_beside(library, _GENERATION) for library in imports],
        limits = limits,
        visibility = ["//visibility:private"],
    )
    _sce_unit_root(
        name = name + _ROOT,
        out = "%s_src/lib.rs" % name,
        crate = name,
        imports = [_beside(library, _ROOT) for library in imports],
        module = module,
        visibility = ["//visibility:private"],
    )
    rust_library(
        name = name,
        srcs = [
            ":" + name + _GENERATION,
            ":" + name + _ROOT,
        ],
        crate_name = name,
        crate_root = ":" + name + _ROOT,
        edition = _EDITION,
        visibility = ["//visibility:private"],
        deps = _RUNTIMES + [_beside(library, _CRATE) for library in imports],
    )
    _sce_crate_alias(name)

sce_generated_library = macro(
    implementation = _sce_generated_library_impl,
    doc = """The library of one generated document, a crate of the target's name.

`document` is a seam, or a document a seam or a statechart imports (a record, an
enumeration, an event's schema), and its unit is the module of the document's name.
`statechart` is a statechart, and its unit is the module of the document's name and
`_sm`. The crate gives beside its own unit the units of every library it imports.

The library is visible to the macros of this package alone, whatever `visibility` says.""",
    attrs = {
        "document": attr.label(
            doc = "The document, where it is no statechart.",
            configurable = False,
        ),
        "imports": attr.label_list(
            doc = "The sce_generated_library of each document this one imports.",
            configurable = False,
        ),
        "limits": attr.string_dict(
            doc = """The number of each named bound the document is generated with, by its name.
A library that imports this one is generated with them too, and one that gives a bound
another number is refused.""",
            configurable = False,
        ),
        "statechart": attr.label(
            doc = "The document, where it is a statechart.",
            configurable = False,
        ),
        "unit": attr.string(
            doc = "The name of the unit's module, where the document's own name is not its file's.",
            configurable = False,
        ),
    },
)

def _sce_body_library_impl(name, visibility, srcs, crate_root, interfaces, generated):  # buildifier: disable=unused-variable
    _sce_interface_modules(
        name = name + "_interfaces",
        directory = generated,
        interfaces = [_beside(library, _ROOT) for library in interfaces],
        visibility = ["//visibility:private"],
    )
    rust_library(
        name = name,
        srcs = srcs + [":" + name + "_interfaces"],
        crate_name = name,
        crate_root = crate_root,
        edition = _EDITION,
        # What a body holds for its proof alone is under this name.
        rustc_flags = ["--check-cfg=cfg(kani)"],
        visibility = ["//visibility:private"],
        deps = _RUNTIMES + [_beside(library, _CRATE) for library in interfaces],
    )
    _sce_crate_alias(name)

sce_body_library = macro(
    implementation = _sce_body_library_impl,
    doc = """The library of the body of a seam, a crate of the target's name.

Its source is what the judge of seams proves (sce_seam_body of seam_verdict.bzl): it names
the unit of each interface as a module of its own crate, at the file the judge is given
the generated unit at. The build writes that file here, as the interface's crate, so the
body and the machine that calls it hold one interface's types.

The library is visible to the macros of this package alone, whatever `visibility` says.""",
    attrs = {
        "crate_root": attr.label(
            doc = "The root of the crate, one of `srcs`.",
            mandatory = True,
        ),
        "generated": attr.string(
            doc = "The directory of the package the crate names the interfaces' units in, such as `src/generated`.",
            configurable = False,
            mandatory = True,
        ),
        "interfaces": attr.label_list(
            doc = "The sce_generated_library of each seam the crate holds a body of.",
            allow_empty = False,
            configurable = False,
            mandatory = True,
        ),
        "srcs": attr.label_list(
            doc = "The crate's sources, without the interfaces' units.",
            mandatory = True,
        ),
    },
)

def _sce_program_impl(name, visibility, srcs, crate_root, machines, bodies, interfaces, deps):
    rust_binary(
        name = name,
        srcs = srcs,
        crate_root = crate_root,
        edition = _EDITION,
        visibility = visibility,
        deps = _RUNTIMES + [_beside(library, _CRATE) for library in machines + bodies + interfaces] + deps,
    )

sce_program = macro(
    implementation = _sce_program_impl,
    doc = """A program over generated machines and the bodies of their seams.

It is the one place a machine and a body meet. What is deployed is an sce_deployment of it
(seam_verdict.bzl), whose build holds the verdict of those bodies.""",
    attrs = {
        "bodies": attr.label_list(
            doc = "The sce_body_library of each body the program runs.",
            configurable = False,
        ),
        "crate_root": attr.label(
            doc = "The root of the program, one of `srcs`.",
            mandatory = True,
        ),
        "deps": attr.label_list(
            doc = "The other crates the program's own source names.",
        ),
        "interfaces": attr.label_list(
            doc = "The sce_generated_library of each seam whose caller or world the program gives.",
            configurable = False,
        ),
        "machines": attr.label_list(
            doc = "The sce_generated_library of each statechart the program runs.",
            configurable = False,
        ),
        "srcs": attr.label_list(
            doc = "The program's own sources.",
            mandatory = True,
        ),
    },
)
