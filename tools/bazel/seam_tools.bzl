# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# What the judge of seams runs and reads beside the tree, as repositories
# (docs/adr/0238, D3 and order step 3), so that a verdict is an action whose every
# input is declared:
#
# `sce_seam_tools` holds Kani, Verus and CBMC and the Rust releases the first two run
# on, laid out under `.local` as an account's are under its home. It installs none of
# them itself. Each is put there by the one installer of the formal judges
# (tools/formal/install_tool.sh, which `sce-codegen formal install` carries),
# which fetches what tools/formal/toolchain.json pins, admits it by the
# digest there and runs the tool's own procedure over it, and each release by the one
# installer of Rust (scripts/install_rust.sh). A change of an installer, or of a
# procedure one of them runs (`runs`), makes the repository again. The repository is
# the home they are given, so the link by which Kani finds its Rust leads into the
# repository.
#
# `sce_seam_packages` holds the archive of each package of crates.io a Cargo.lock
# holds, admitted by the checksum the lock gives it: one file a package, as the
# registry serves it. The judge unpacks the ones a body is built from
# (`formal seams --crates`). The repositories crate_universe makes of the same lock
# are not what a judgement reads: cargo resolves a body for every platform and reads
# the manifest of each package it resolves, and those are made for the platforms this
# module builds for, each unpacked beside a BUILD file.
#
# An action gives the judge `--tools` the directory of `@sce_seam_tools//:pins` and
# `--crates` the directory of any archive. It takes the tools of the lane its body is
# in, `@sce_seam_tools//:rust` or `:c11` (`lanes`), so a proof of a C11 body reads no
# Rust release (tools/bazel/seam_verdict.bzl).
#
# What is installed, where and by what arguments is the JSON below, which
# sce-build/tests/the_seam_tools_repository_is_made_by_the_one_installer.rs reads as
# it is and holds to the judge: the tools it runs, and the places it looks in.

SEAM_TOOLS = json.decode("""
{
    "pins": "//:tools/formal/toolchain.json",
    "kept": ".local",
    "releases": {
        "of": ["kani", "verus"],
        "script": "//:scripts/install_rust.sh",
        "runs": [],
        "place": "rust/{toolchain}",
        "arguments": ["{toolchain}", "{place}"],
        "environment": {"CARGO_HOME": "{scratch}/cargo", "RUSTUP_HOME": "{scratch}/rustup"}
    },
    "tools": {
        "of": ["kani", "verus", "cbmc"],
        "script": "//:tools/formal/install_tool.sh",
        "runs": ["//:tools/formal/install/{tool}.sh"],
        "place": "{tool}/{version}",
        "arguments": ["{tool}", "{place}", "{scratch}"],
        "environment": {"HOME": "{home}"}
    },
    "lanes": {
        "c11": ["cbmc"],
        "rust": ["kani", "verus"]
    }
}
""")

# The file beside the tools that says which they are: the pins they were installed
# by. Its directory is the one the judge is given.
_PINS = "pins.json"

# Where crates.io serves the archive of a release, as its index's `config.json` says.
_ARCHIVE = "https://static.crates.io/crates/{name}/{version}/download"

# A release of Rust is some hundred megabytes, unpacked file by file.
_TIMEOUT_SECONDS = 3600

def _filled(text, values):
    """`text` with each `{name}` of `values` given its value."""
    for name, value in values.items():
        text = text.replace("{" + name + "}", value)
    return text

def _run(rctx, what, command, environment = {}):
    """Runs `command`, which does `what`, and answers what it printed."""
    result = rctx.execute(command, environment = environment, timeout = _TIMEOUT_SECONDS)
    if result.return_code != 0:
        fail("%s: %s ended %d:\n%s%s" % (
            rctx.name,
            what,
            result.return_code,
            result.stdout,
            result.stderr,
        ))
    return result.stdout

def _watched(rctx, label):
    """The file `label` names, whose change makes the repository again."""
    path = rctx.path(Label(label))
    rctx.watch(path)
    return path

def _values(name, pin):
    """What the texts of SEAM_TOOLS name of the pin `name`."""
    values = {"tool": name}
    values.update(pin)
    return values

def _placed(kind, name, pin):
    """Where the repository keeps what `kind`, a kind of SEAM_TOOLS, installs for the pin `name`."""
    return "%s/%s" % (SEAM_TOOLS["kept"], _filled(SEAM_TOOLS[kind]["place"], _values(name, pin)))

def _install(rctx, kind, name, pin):
    """Runs the installer of `kind`, a kind of SEAM_TOOLS, for the pin `name`."""
    declared = SEAM_TOOLS[kind]
    values = _values(name, pin)
    script = _watched(rctx, declared["script"])
    for run in declared["runs"]:
        _watched(rctx, _filled(run, values))
    place = rctx.path(_placed(kind, name, pin))
    if place.exists:
        # Two tools may run on one release.
        return
    scratch = str(rctx.path("scratch"))
    values.update({
        "home": str(rctx.path(".")),
        "place": str(place),
        "scratch": scratch,
    })
    _run(rctx, "making " + str(place), ["mkdir", "-p", str(place), scratch])
    _run(
        rctx,
        "installing %s of %s" % (kind, name),
        ["bash", str(script)] +
        [_filled(argument, values) for argument in declared["arguments"]],
        {variable: _filled(value, values) for variable, value in declared["environment"].items()},
    )
    rctx.delete("scratch")

def _lane(name, pins):
    """The target of the tools a proof in the lane `name` runs, with the Rust releases they run on."""
    patterns = []
    for tool in SEAM_TOOLS["lanes"][name]:
        for kind in ["tools", "releases"]:
            if tool not in SEAM_TOOLS[kind]["of"]:
                continue
            pattern = _placed(kind, tool, pins[tool]) + "/**"
            if pattern not in patterns:
                patterns.append(pattern)
    return """
filegroup(
    name = "%s",
    srcs = glob(%s),
)
""" % (name, json.encode(patterns))

def _sce_seam_tools_impl(rctx):
    if not (rctx.os.name.lower().startswith("linux") and rctx.os.arch in ["amd64", "x86_64"]):
        fail("%s: the tools are pinned for Linux on x64, and this is %s on %s" % (
            rctx.name,
            rctx.os.name,
            rctx.os.arch,
        ))
    pins = json.decode(rctx.read(Label(SEAM_TOOLS["pins"])))
    for name in SEAM_TOOLS["releases"]["of"]:
        _install(rctx, "releases", name, pins[name])
    for name in SEAM_TOOLS["tools"]["of"]:
        _install(rctx, "tools", name, pins[name])
    kept = SEAM_TOOLS["kept"]
    rctx.file(
        "%s/%s" % (kept, _PINS),
        json.encode_indent({name: pins[name] for name in SEAM_TOOLS["tools"]["of"]}) + "\n",
        executable = False,
    )

    # A build file among the tools would make a package of its directory, whose files
    # the glob below then leaves out without a word.
    hidden = _run(
        rctx,
        "looking for build files",
        ["find", kept, "(", "-name", "BUILD", "-o", "-name", "BUILD.bazel", ")", "-print"],
    )
    if hidden:
        fail("%s: the tools hold build files, whose directories no glob reads:\n%s" % (rctx.name, hidden))
    rctx.file("BUILD.bazel", """\
# Written by sce_seam_tools (tools/bazel/seam_tools.bzl).
package(default_visibility = ["//visibility:public"])

# The pins the tools were installed by, in the directory they are in.
filegroup(
    name = "pins",
    srcs = ["%s/%s"],
)

# Every file of the tools of each lane and of the Rust releases they run on.
""" % (kept, _PINS) + "".join([_lane(name, pins) for name in SEAM_TOOLS["lanes"]]))

sce_seam_tools = repository_rule(
    implementation = _sce_seam_tools_impl,
    doc = "Kani, Verus, CBMC and the Rust releases they run on, as " +
          "tools/formal/toolchain.json pins them, put there by the installer of the " +
          "formal judges.",
)

def _sce_seam_packages_impl(rctx):
    locked = _run(rctx, "reading %s" % rctx.attr.lock, [
        "bash",
        str(rctx.path(Label("//tools/bazel:locked_packages.sh"))),
        str(rctx.path(rctx.attr.lock)),
    ])
    pending = []
    for line in locked.splitlines():
        name, version, sha256 = line.split(" ")
        pending.append(rctx.download(
            url = _filled(_ARCHIVE, {"name": name, "version": version}),
            output = "%s-%s.crate" % (name, version),
            sha256 = sha256,
            block = False,
        ))
    for download in pending:
        download.wait()
    rctx.file("BUILD.bazel", """\
# Written by sce_seam_packages (tools/bazel/seam_tools.bzl).
package(default_visibility = ["//visibility:public"])

exports_files(glob(["*.crate"], allow_empty = True))

# The archive of every package of crates.io the lock holds.
filegroup(
    name = "packages",
    srcs = glob(["*.crate"], allow_empty = True),
)
""")

sce_seam_packages = repository_rule(
    implementation = _sce_seam_packages_impl,
    attrs = {
        "lock": attr.label(
            allow_single_file = True,
            doc = "The Cargo.lock of the workspace the bodies are built in.",
            mandatory = True,
        ),
    },
    doc = "The archive of each package of crates.io a Cargo.lock holds, admitted by its checksum there.",
)
