"""Bazel repository rule for consuming the SCE C++ runtime and the C runtimes.

Provides @sce//:sce_core (header-only) and @sce//:sce_base (compiled), and
the Mesh https binding's reference adapters (docs/adr/0107, D2):
@sce//:mesh_https_curl when the `curl` attribute names the consumer's libcurl,
and @sce//:mesh_https_winhttp when the repository is fetched on Windows.

It also provides the header tiers generated C11 includes, each a target of
its own with the name and the boundary of its CMake target:
@sce//:sce_c_runtime (the C11 runtime's `sce/*.h`, SCE::sce_c_runtime),
@sce//:sce_forge_runtime_c (the C forge runtime's `sce/c/forge/*.h`,
SCE::forge_runtime_c) and @sce//:sce_seam_runtime_c (the standard seams'
`seams/generated/*.h`, SCE::seam_runtime_c). Each is a cc_library a
consumer names among the deps of its own: the C forge runtime's headers have
names of their own beside the C++ forge runtime's `sce/forge/*.h`
(@sce//forge_runtime:sce_forge_runtime, which sce_core brings), so one target
may read both. Generated C11 is compiled by sce_generated_library of
@sce//:sce_codegen.bzl, which takes the runtimes it includes as implementation
dependencies. A C library compiles as C11 (`-std=c11`: a Bazel target states
its own standard).

sce_base_sources.cmake is the single source of truth for the file list.
This rule parses it and generates BUILD.bazel files automatically, into the
repository it creates and never into the checkout.

The upstream sources sce_core is built against (nlohmann_json, pugixml) are
named by the checkout's third_party/dependencies.json (docs/adr/0176): the rule
fetches each one's archive from the URLs of its entry, checked against the
entry's SHA-256, with ctx.download_and_extract, so Bazel's repository cache
keeps it by that hash and a later fetch offline is served from the cache (or
from a --distdir holding the archive). The archive's type is given from the
name its URLs give it, since the store holds an archive under its hash alone.

The generated BUILD files load the C++ rules from `@rules_cc`, which Bazel 9
requires (it removed the native `cc_library`) and Bazel 7 and 8 accept, so the
consumer's workspace must provide `rules_cc`.

Usage with Bzlmod (Bazel 7 and later; the only mode Bazel 9 runs), in the
consumer's MODULE.bazel:

    bazel_dep(name = "rules_cc", version = "0.2.27")

    sce_local_repository = use_repo_rule("//path/to:sce_repo.bzl", "sce_local_repository")

    sce_local_repository(
        name = "sce",
        path = "/path/to/scxml-core-engine",
    )

Usage in a WORKSPACE (Bazel 7 and 8 with --enable_workspace), where
`rules_cc` must be declared too:

    load("//path/to/sce_repo.bzl", "sce_local_repository")

    sce_local_repository(
        name = "sce",
        path = "/path/to/scxml-core-engine",
    )

Either form also takes the checkout from an environment variable:

    sce_local_repository(
        name = "sce",
        environ = "MY_SCE_ROOT",
    )

The COSE operations of the C++ reference host (docs/adr/0107, D7) are built on
libsodium, which SCE finds and never vendors: a consumer that wants them names
the libsodium it already builds or imports, and the repository then provides
@sce//:sce_host_cose, which links it and states SCE_HOST_COSE=1 to what links
it, as the CMake target SCE::host_cose does (cmake/SCEHostCose.cmake):

    sce_local_repository(
        name = "sce",
        path = "/path/to/scxml-core-engine",
        sodium = "@libsodium//:sodium",
    )

Without `sodium` there is no such target, and the header that calls libsodium
(host/SodiumCoseCrypto.h) is in no target either.

sce_base is compiled with the options of the compiler the consumer's toolchain
selects (rules_cc's `cc/compiler` settings): GCC and Clang force-include with
`-include`; MSVC and clang-cl with `/FI`, at the C++17 their default C++14 is
below, and read the sources as UTF-8.

Generating from SCE documents (docs/adr/0111, the amendment of 2026-12-08).
`sce_codegen_plan`, the second rule of this file, asks the sce-codegen program
what the generations of a set of documents write, and holds the answer in a
repository of its own. The consumer names the program it built or installed as
a file, and the documents as files of its workspace:

    sce_codegen_plan = use_repo_rule("//path/to:sce_repo.bzl", "sce_codegen_plan")

    sce_codegen_plan(
        name = "kiosk_seams",
        codegen = "@sce_codegen//:sce-codegen",
        documents = ["//kiosk:dispenser.scxml"],
        language = "c11",
        limits = ["label_max=16"],
    )

and a BUILD file compiles what the plan names with sce_generated_library of
@sce//:sce_codegen.bzl, whose docstring says what a cc target is given for
each language. The call names documents, never generated files.

The program is held to the checkout @sce was made from, which
sce_local_repository records in the repository: when that checkout holds the
generator's sources, a program that was not built from them is refused before
any plan is asked (`sce-codegen verify-generator`), and the plan is asked again
when one of those sources changes. An @sce made another way (a packaged tree
under local_path_override or archive_override, a registry module) holds no
record; its own tree is held so when it holds those sources, and otherwise the
program is taken at its answers, as an installed SCE's CMake module takes it.
A consumer whose SCE repository has another name than `sce` names its root
build file in `sce`.
"""

_CC_LOAD = 'load("@rules_cc//cc:defs.bzl", "cc_library")\n'

def _parse_cmake_sources(content, variable):
    """Extract file paths from a CMake set(<variable> ...) block."""
    sources = []
    in_block = False
    for line in content.split("\n"):
        stripped = line.strip()
        if stripped.startswith("set(" + variable):
            in_block = True
            continue
        if in_block:
            if stripped == ")":
                break
            if stripped.startswith("#") or stripped == "":
                continue
            sources.append(stripped)
    return sources

_NLOHMANN_BUILD = '''\
# Auto-generated by sce_local_repository.
cc_library(
    name = "nlohmann_json",
    hdrs = ["single_include/nlohmann/json.hpp"],
    includes = ["single_include"],
    visibility = ["//sce:__pkg__"],
)
'''

_PUGIXML_BUILD = '''\
# Auto-generated by sce_local_repository.
cc_library(
    name = "pugixml",
    srcs = ["src/pugixml.cpp"],
    hdrs = [
        "src/pugiconfig.hpp",
        "src/pugixml.hpp",
    ],
    includes = ["src"],
    visibility = ["//sce:__pkg__"],
)
'''

# The upstream sources sce_core is built against, each fetched into the package
# third_party/<name> of this repository by the entry of that name in
# third_party/dependencies.json, and the BUILD file that package gets.
_THIRD_PARTY = {
    "nlohmann_json": _NLOHMANN_BUILD,
    "pugixml": _PUGIXML_BUILD,
}

# The archive types an entry's archive may have, as ctx.download_and_extract
# names them in its `type`, a compound suffix before the last part of it. An
# archive taken from the store is a file named by its hash alone, with no
# suffix Bazel could read the type from, so the type is always given, read from
# the name the entry's URLs give the archive.
_ARCHIVE_TYPES = ("tar.gz", "tar.xz", "tar.bz2", "tar.zst", "tgz", "txz", "tbz", "tzst", "tar", "zip")

# The files that make a directory the root of a repository to Bazel. An
# upstream archive may carry them at its root, which is the root of a package
# here, so they are removed from an extracted tree.
_REPOSITORY_BOUNDARY_FILES = ("MODULE.bazel", "REPO.bazel", "WORKSPACE", "WORKSPACE.bazel")

# The Forge C++ runtime, which the C++ sce-codegen writes includes
# (<sce/forge/algorithm.h>, <sce/forge/span.h>, ...). Its own package, so the
# rule writes a BUILD file of its own rather than one inside the symlinked
# source tree (which would land in the consumer's checkout).
_FORGE_RUNTIME_BUILD = '''\
# Auto-generated by sce_local_repository.
cc_library(
    name = "sce_forge_runtime",
    hdrs = glob(["include/sce/forge/*.h"]),
    includes = ["include"],
    visibility = ["//visibility:public"],
)
'''

# The C runtimes generated C11 includes, each a package of its own whose
# include root holds its headers alone, as the CMake build has them
# (backends/c/runtime/CMakeLists.txt, backends/c/forge-runtime/CMakeLists.txt)
# and an install lays them out under include/sce-c (docs/adr/0111, the
# amendments of 2026-12-07): a target that includes a header of a runtime it
# does not depend on fails to compile, rather than reading it through another
# runtime's root. Their headers are read through `strip_include_prefix`, as a
# project's own and not as a system's, so the warnings a consumer compiles
# with judge them (the C lanes hold them to -Wall -Wextra -Wpedantic -Werror).
#
# Each package's cc_library is seen by the runtime above it and by the root
# package alone. What a consumer names is the root's alias of the same name as
# CMake's target (_ROOT_BUILD), so a runtime has the one name in both builds.
#
# The C11 runtime's header tier, `sce/*.h`: contracts with no source behind
# them (CMake's sce_c_runtime). sce_core depends on it too: a generated C++
# machine's policy holds the one engine's rows, declared by
# `sce/engine/tables.h` (docs/adr/0064, decision 8), as CMake's sce_core names
# the same root.
_C_RUNTIME_BUILD = '''\
# Auto-generated by sce_local_repository.
cc_library(
    name = "headers",
    hdrs = glob(["include/**/*.h"]),
    strip_include_prefix = "include",
    visibility = [
        "//:__pkg__",
        "//forge_runtime_c:__pkg__",
        "//sce:__pkg__",
    ],
)
'''

# The C forge runtime, `sce/c/forge/*.h` and the table one of them includes
# (`queue_scq_width.inc`), whose headers include the tier above (CMake's
# sce_forge_runtime_c).
_FORGE_RUNTIME_C_BUILD = '''\
# Auto-generated by sce_local_repository.
cc_library(
    name = "headers",
    hdrs = glob([
        "include/**/*.h",
        "include/**/*.inc",
    ]),
    strip_include_prefix = "include",
    deps = ["//c_runtime:headers"],
    visibility = [
        "//:__pkg__",
        "//seam_runtime_c:__pkg__",
    ],
)
'''

# The C seam runtime: the C11 headers of the standard seams,
# `seams/generated/*.h`, whose byte strings are the C forge runtime's (CMake's
# sce_seam_runtime_c). The bodies beside them in the checkout are not part of
# it: a deployment links the body of a seam it runs.
_SEAM_RUNTIME_C_BUILD = '''\
# Auto-generated by sce_local_repository.
cc_library(
    name = "headers",
    hdrs = glob(["include/seams/generated/*.h"]),
    strip_include_prefix = "include",
    deps = ["//forge_runtime_c:headers"],
    visibility = ["//:__pkg__"],
)
'''

# The header of the COSE operations that calls libsodium. It belongs to
# sce_host_cose, which links the libsodium the consumer names, and to no target
# when none is named: in sce_core it would be a header that includes <sodium.h>
# with nothing to find it.
_SODIUM_HEADER = "include/host/SodiumCoseCrypto.h"

# sce_base's own compile options, in the spelling of the compiler that builds it:
# the force-included headers (`-include` for GCC and Clang, `/FI` for MSVC and
# clang-cl, whose command line is cl's), and for those two the C++17 the sources
# are written in (their default is C++14) and the UTF-8 they are written in
# (cl reads a source in the system's code page otherwise).
_SCE_BASE_COPTS = '''select({
        "@rules_cc//cc/compiler:msvc-cl": _MSVC_COPTS,
        "@rules_cc//cc/compiler:clang-cl": _MSVC_COPTS,
        "//conditions:default": [
            "-include common/ExternTemplates.h",
            "-include common/DisableStdOut.h",
        ],
    })'''

_SCE_BUILD_TEMPLATE = '''\
# Auto-generated by sce_local_repository.
# Source list parsed from sce_base_sources.cmake (SSOT).

_MSVC_COPTS = [
    "/std:c++17",
    "/utf-8",
    "/FIcommon/ExternTemplates.h",
    "/FIcommon/DisableStdOut.h",
]

cc_library(
    name = "sce_core",
    hdrs = glob(["include/**/*.h"], exclude = ["{sodium_header}"]),
    includes = ["include"],
    deps = [
        "//c_runtime:headers",
        "//forge_runtime:sce_forge_runtime",
        "//third_party/nlohmann_json",
        "//third_party/pugixml",
    ],
    visibility = ["//visibility:public"],
)

cc_library(
    name = "sce_base",
    srcs = {srcs},
    copts = {copts},
    deps = [":sce_core"],
    visibility = ["//visibility:public"],
)
'''

_SCE_HOST_COSE_BUILD = '''
cc_library(
    name = "sce_host_cose",
    hdrs = ["{sodium_header}"],
    includes = ["include"],
    defines = ["SCE_HOST_COSE=1"],
    deps = [
        ":sce_core",
        "{sodium}",
    ],
    visibility = ["//visibility:public"],
)
'''

_ROOT_BUILD = '''\
# Auto-generated by sce_local_repository.
alias(
    name = "sce_core",
    actual = "//sce:sce_core",
    visibility = ["//visibility:public"],
)

alias(
    name = "sce_base",
    actual = "//sce:sce_base",
    visibility = ["//visibility:public"],
)

alias(
    name = "sce_c_runtime",
    actual = "//c_runtime:headers",
    visibility = ["//visibility:public"],
)

alias(
    name = "sce_forge_runtime_c",
    actual = "//forge_runtime_c:headers",
    visibility = ["//visibility:public"],
)

alias(
    name = "sce_seam_runtime_c",
    actual = "//seam_runtime_c:headers",
    visibility = ["//visibility:public"],
)
'''

# The reference adapters of the Mesh https binding's port (docs/adr/0107, D2;
# sce/include/mesh/transports/HttpsTransport.h), each a target of its own and
# each optional, as cmake/SCEMeshHttps.cmake makes them, and built only by a
# consumer that depends on one. The libcurl one exists when the consumer
# passes its libcurl as the `curl` label (SCE vendors none); the WinHTTP one
# exists when the repository is fetched on Windows. Neither links the other,
# and the rest of SCE links neither.
_MESH_HTTPS_PORT_HDRS = '''\
        "include/mesh/transports/HttpsTransport.h",
'''

_MESH_HTTPS_CURL_BUILD = '''\
cc_library(
    name = "mesh_https_curl",
    srcs = ["src/mesh/https/CurlHttpsTransport.cpp"],
    hdrs = [
{port_hdrs}        "include/mesh/transports/https/CurlHttpsTransport.h",
    ],
    includes = ["include"],
    defines = ["SCE_MESH_HTTPS_CURL=1"],
    deps = ["{curl}"],
    visibility = ["//visibility:public"],
)
'''

_MESH_HTTPS_WINHTTP_BUILD = '''\
cc_library(
    name = "mesh_https_winhttp",
    srcs = ["src/mesh/https/WinHttpHttpsTransport.cpp"],
    hdrs = [
{port_hdrs}        "include/mesh/transports/https/WinHttpHttpsTransport.h",
    ],
    includes = ["include"],
    defines = ["SCE_MESH_HTTPS_WINHTTP=1"],
    linkopts = ["winhttp.lib", "crypt32.lib"],
    visibility = ["//visibility:public"],
)
'''

_MESH_HTTPS_ALIAS = '''\

alias(
    name = "{name}",
    actual = "//sce:{name}",
    visibility = ["//visibility:public"],
)
'''

_ROOT_HOST_COSE_BUILD = '''
alias(
    name = "sce_host_cose",
    actual = "//sce:sce_host_cose",
    visibility = ["//visibility:public"],
)
'''

# Directories to skip when symlinking the SCE source tree.
_SKIP_DIRS = (
    "embed", "build", "build_debug", "build_debug_qjs", "build_python",
    "build_wasm", "target", "Testing",
    ".git", ".github", ".gradle", ".kotlin", ".pytest_cache", ".serena",
    ".claude",
)

# The file of this repository that records the checkout it was made from, for
# sce_codegen_plan, which holds the generator a plan is asked of to that
# checkout's sources (docs/adr/0111, the amendment of 2026-12-09).
_CHECKOUT_RECORD = "sce_checkout.txt"

# Entries of the checkout this repository holds of its own rather than as
# symlinks: the files the rule writes, and the directories it writes BUILD
# files into (a symlink to the checkout's directory would carry the write into
# the checkout).
_OWN_ENTRIES = ("BUILD.bazel", "WORKSPACE", "sce", "third_party", _CHECKOUT_RECORD)

# The checkout's own Bazel module (docs/adr/0237, step b): its module file and
# lock, its settings, and the convenience links a build of it leaves at its root
# (`bazel-<name>`). They belong to the checkout's build of itself and not to the
# repository a consumer fetches, and a link would bring that build's output tree
# into it.
_ROOT_MODULE_ENTRIES = (
    ".bazelignore",
    ".bazelrc",
    ".bazelrc.user",
    ".bazelversion",
    "MODULE.bazel",
    "MODULE.bazel.lock",
)
_ROOT_MODULE_LINK_PREFIX = "bazel-"

def _third_party_record(ctx, root):
    """The entries of the checkout's third_party/dependencies.json, by name."""
    path = root.get_child("third_party").get_child("dependencies.json")
    if not path.exists:
        fail("sce_local_repository: no third_party/dependencies.json in " + str(root))
    record = json.decode(ctx.read(path))
    return {entry["name"]: entry for entry in record["dependencies"]}

def _archive_type(name, entry):
    """The archive type of dependency `name`, read from its URLs' archive names."""
    found = {}
    for url in entry["urls"]:
        archive = url.split("/")[-1]
        for archive_type in _ARCHIVE_TYPES:
            if archive.endswith("." + archive_type):
                found[archive_type] = True
                break
    if len(found) != 1:
        fail("sce_local_repository: the URLs of '%s' in third_party/dependencies.json " % name +
             "name no one archive type of %s: %s" % (", ".join(_ARCHIVE_TYPES), entry["urls"]))
    return found.keys()[0]

def _fetch_third_party(ctx, record, name, output):
    """Fetches the archive of dependency `name` and extracts its tree to `output`."""
    entry = record.get(name)
    if entry == None:
        fail("sce_local_repository: third_party/dependencies.json names no " +
             "dependency '%s'" % name)
    # The store cmake/SCEThirdParty.cmake fills is the one cache of these
    # archives (docs/adr/0176, D3): an archive it holds is taken from it, by
    # the same hash, and SCE_THIRD_PARTY_OFFLINE forbids any other source.
    urls = entry["urls"]
    store = ctx.os.environ.get("SCE_THIRD_PARTY_STORE", "")
    held = ctx.path(store + "/archives/" + entry["sha256"]) if store else None
    if held and held.exists:
        # A POSIX path starts with its own slash; a Windows one (D:/...) needs
        # the third.
        held_path = str(held)
        urls = ["file://" + held_path if held_path.startswith("/") else "file:///" + held_path]
    elif ctx.os.environ.get("SCE_THIRD_PARTY_OFFLINE", ""):
        fail("sce_local_repository: the store '%s' holds no archive of %s %s " % (
            store,
            name,
            entry["version"],
        ) + "(sha256 %s), and SCE_THIRD_PARTY_OFFLINE forbids a download" % entry["sha256"])
    # Positional, as url, output, sha256, type and the prefix to strip: Bazel
    # has renamed the last one's keyword, and not its place.
    ctx.download_and_extract(
        urls,
        output,
        entry["sha256"],
        _archive_type(name, entry),
        entry["root"],
    )
    for boundary in _REPOSITORY_BOUNDARY_FILES:
        ctx.delete(output + "/" + boundary)

def _sce_local_repository_impl(ctx):
    # Resolve SCE root: explicit path > environment variable.
    sce_root = ""
    if ctx.attr.path:
        sce_root = ctx.attr.path
    elif ctx.attr.environ:
        sce_root = ctx.os.environ.get(ctx.attr.environ, "")

    if not sce_root:
        fail(
            "sce_local_repository: SCE root not found.\n" +
            "Set the 'path' attribute or the '{}' environment variable.".format(
                ctx.attr.environ or "SCE_ROOT",
            ),
        )

    root = ctx.path(sce_root)
    if not root.exists:
        fail("sce_local_repository: path does not exist: " + sce_root)

    # The checkout, as its real path, for the plan rule to hold a generator to.
    ctx.file(_CHECKOUT_RECORD, str(root.realpath) + "\n")

    # Symlink SCE source tree, skipping build artifacts and the entries this
    # repository holds of its own.
    for entry in root.readdir():
        name = entry.basename
        if name in _SKIP_DIRS or name in _OWN_ENTRIES or name in _ROOT_MODULE_ENTRIES:
            continue
        if name.startswith(_ROOT_MODULE_LINK_PREFIX):
            continue
        ctx.symlink(entry, name)

    # sce/ is a directory of this repository with the checkout's entries
    # symlinked into it, so its BUILD.bazel is written here.
    for entry in root.get_child("sce").readdir():
        if entry.basename != "BUILD.bazel":
            ctx.symlink(entry, "sce/" + entry.basename)

    # Parse cmake SSOT and generate BUILD files.
    cmake_content = ctx.read(
        root.get_child("sce").get_child("sce_base_sources.cmake"),
    )
    srcs = _parse_cmake_sources(cmake_content, "SCE_BASE_SOURCES")
    srcs_str = "[\n" + "".join(
        ["        \"%s\",\n" % s for s in srcs],
    ) + "    ]"

    ctx.symlink(
        root.get_child("backends").get_child("cpp").get_child("forge-runtime").get_child("include"),
        "forge_runtime/include",
    )
    sce_build = _SCE_BUILD_TEMPLATE.format(
        srcs = srcs_str,
        copts = _SCE_BASE_COPTS,
        sodium_header = _SODIUM_HEADER,
    )
    root_build = _ROOT_BUILD
    if ctx.attr.sodium:
        # The label as Bazel resolved it where the rule was called, in its
        # canonical form, so it names the same target from inside this
        # repository whatever this repository's own mapping of names is.
        sce_build += _SCE_HOST_COSE_BUILD.format(
            sodium_header = _SODIUM_HEADER,
            sodium = str(ctx.attr.sodium),
        )
        root_build += _ROOT_HOST_COSE_BUILD

    ctx.file("forge_runtime/BUILD.bazel", _CC_LOAD + _FORGE_RUNTIME_BUILD)

    # The rules that generate from a plan and compile what is generated, at
    # the root of this repository, where a consumer's BUILD file loads them
    # (@sce//:sce_codegen.bzl) and they name this repository's targets.
    ctx.symlink(root.get_child("scripts").get_child("sce_codegen.bzl"), "sce_codegen.bzl")

    # The C runtimes, each under an include root of its own. The standard
    # seams' headers are named `seams/generated/<seam>.h` from the directory
    # that holds `seams` in the checkout, so that directory alone is placed
    # under the root here, without the bodies beside it.
    c_backend = root.get_child("backends").get_child("c")
    ctx.symlink(c_backend.get_child("runtime").get_child("include"), "c_runtime/include")
    ctx.file("c_runtime/BUILD.bazel", _CC_LOAD + _C_RUNTIME_BUILD)
    ctx.symlink(
        c_backend.get_child("forge-runtime").get_child("include"),
        "forge_runtime_c/include",
    )
    ctx.file("forge_runtime_c/BUILD.bazel", _CC_LOAD + _FORGE_RUNTIME_C_BUILD)
    ctx.symlink(
        c_backend.get_child("runtime").get_child("seams").get_child("generated"),
        "seam_runtime_c/include/seams/generated",
    )
    ctx.file("seam_runtime_c/BUILD.bazel", _CC_LOAD + _SEAM_RUNTIME_C_BUILD)

    # The Mesh https adapters (docs/adr/0107, D2), each where its platform
    # stack is there to link.
    if ctx.attr.curl:
        sce_build += "\n" + _MESH_HTTPS_CURL_BUILD.format(
            port_hdrs = _MESH_HTTPS_PORT_HDRS,
            curl = ctx.attr.curl,
        )
        root_build += _MESH_HTTPS_ALIAS.format(name = "mesh_https_curl")
    if ctx.os.name.lower().startswith("windows"):
        sce_build += "\n" + _MESH_HTTPS_WINHTTP_BUILD.format(port_hdrs = _MESH_HTTPS_PORT_HDRS)
        root_build += _MESH_HTTPS_ALIAS.format(name = "mesh_https_winhttp")

    ctx.file("BUILD.bazel", root_build)
    ctx.file("sce/BUILD.bazel", _CC_LOAD + sce_build)

    # The upstream sources, fetched by the record (docs/adr/0176); each
    # package's BUILD file replaces any the archive carries.
    record = _third_party_record(ctx, root)
    for name, build in _THIRD_PARTY.items():
        package = "third_party/" + name
        _fetch_third_party(ctx, record, name, package)
        ctx.file(package + "/BUILD.bazel", _CC_LOAD + build)
    ctx.file("WORKSPACE", "workspace(name = \"sce\")\n")

sce_local_repository = repository_rule(
    implementation = _sce_local_repository_impl,
    attrs = {
        "path": attr.string(doc = "Absolute path to scxml-core-engine checkout."),
        "environ": attr.string(
            default = "SCE_ROOT",
            doc = "Environment variable holding the SCE checkout path.",
        ),
        "curl": attr.string(
            default = "",
            doc = "The consumer's libcurl, as a label (`@curl//:curl`); when given, " +
                  "@sce//:mesh_https_curl is defined on it. SCE vendors no libcurl.",
        ),
        "sodium": attr.label(
            doc = "The consumer's libsodium (a cc_library or cc_import target). When " +
                  "given, the repository provides sce_host_cose, the C++ reference " +
                  "host's COSE operations, linked against it.",
        ),
    },
    environ = ["SCE_ROOT", "SCE_THIRD_PARTY_STORE", "SCE_THIRD_PARTY_OFFLINE"],
    local = True,
    doc = "Exposes the SCE C++ runtime (sce_core + sce_base, and sce_host_cose when " +
          "a libsodium is named) and the C runtimes (sce_c_runtime, " +
          "sce_forge_runtime_c, sce_seam_runtime_c) as a Bazel repository.",
)

# ── The plan of a generation ────────────────────────────────────────────────
#
# The files a generation writes are the generator's to name: a document can
# write more than the file named after it, and a list of them kept in a build
# description is a second copy that falls behind the document. A CMake build
# asks the generator for a plan when it is configured (cmake/SCECodegenPlan.cmake)
# and declares its outputs from the answer. Bazel declares an action's outputs
# when it analyses a package, which runs no program, so the plan is asked where
# Bazel does run one before that, the fetch of a repository, and its answer is
# the data a BUILD file loads (docs/adr/0111, the amendment of 2026-12-08).

# The environment every run of the generator is given, a plan and the
# generation it plans alike: the generator reads the templates and the schemas
# compiled into it, so the program is the one input that names them and a run
# reads nothing of a checkout (docs/adr/0097, the amendment of 2026-11-29).
_GENERATOR_ENVIRONMENT = {"SCE_RUN_TIME_FILES": "compiled-in"}

# The places a generation's arguments keep for what only the run knows, which
# the action of scripts/sce_codegen.bzl fills as the plan does here: the
# directory the run writes into, and each of its documents.
_OUT_PLACE = "{out}"
_DOCUMENT_PLACE = "{document:%d}"

# The source map every generation writes into its output directory, to the one
# name, so no generation can own it (cmake/SCECodegenPlan.cmake leaves it out
# of a plan's answer for the same reason).
_SOURCE_MAP = "sce_sourcemap.json"

# The languages a cc target compiles.
_PLANNED_LANGUAGES = ("c11", "cpp")

def _generation_arguments(count, with_imports, language, limits):
    """The arguments of one generation after the program, in their one spelling.

    A plan is asked with them and the generation is run with them, so the run
    a plan answers for is the run the build makes. Formatting is left out of
    both (`--no-format`): it changes bytes and never which files, and a
    formatter on the machine is no input an action names.
    """
    arguments = ["generate"]
    if with_imports:
        arguments.append("--with-imports")
    arguments += [_DOCUMENT_PLACE % index for index in range(count)]
    arguments += ["-l", language, "-o", _OUT_PLACE, "--no-format"]
    for limit in limits:
        arguments += ["--limit", limit]
    return arguments

def _lines(text):
    return [line for line in text.replace("\r\n", "\n").split("\n") if line]

def _ask_plan(ctx, codegen, arguments, documents, index):
    """Asks the generator what one generation writes, needs linked and read.

    Returns the names of its files, the machine name it states, what it states
    its machines require, and the paths of the file that lists what it read.
    """
    out = str(ctx.path("planned")).replace("\\", "/")
    reads = ctx.path("reads_%d" % index)
    filled = []
    for argument in arguments:
        if argument == _OUT_PLACE:
            filled.append(out)
        else:
            filled.append(argument)
    for at, document in enumerate(documents):
        filled = [str(document) if argument == _DOCUMENT_PLACE % at else argument for argument in filled]
    run = " ".join([str(document) for document in documents])
    result = ctx.execute(
        [str(codegen), "--plan", "--plan-requires", "--plan-machines", "--reads", str(reads)] + filled,
        environment = _GENERATOR_ENVIRONMENT,
    )
    if result.return_code != 0:
        fail("sce_codegen_plan: sce-codegen --plan generate failed for %s, so the outputs of its " % run +
             "generation cannot be declared. A sce-codegen older than --plan-machines or --reads " +
             "answers with a usage error.\n%s" % result.stderr)

    files = []
    machine = ""
    requires = []
    for line in _lines(result.stdout):
        if line.startswith("\t"):
            # A line that begins with a tab names no file: it states the
            # machine the run writes or what its machines need linked, and
            # the generation it states it of, empty for the run's own.
            fields = line.split("\t")
            if len(fields) != 4 or fields[1] not in ("machine", "requires") or fields[2] or not fields[3]:
                fail("sce_codegen_plan: sce-codegen --plan generate for %s answers a line this " % run +
                     "rule cannot read: %r" % line)
            if fields[1] == "machine":
                machine = fields[3]
            else:
                requires.append(fields[3])
            continue
        path = line.replace("\\", "/")
        if "\t" in path or not path.startswith(out + "/") or "/" in path[len(out) + 1:]:
            fail("sce_codegen_plan: sce-codegen --plan generate for %s names %r, which is no " % (run, line) +
                 "file directly in the output directory %s" % out)
        name = path[len(out) + 1:]
        if name == _SOURCE_MAP:
            continue
        if name.endswith(".scxml"):
            fail("sce_codegen_plan: the generation of %s writes the child document %s, which a " % (run, name) +
                 "generation of its own is run on. This rule plans no child generation yet " +
                 "(docs/adr/0111, the amendment of 2026-12-08): build such a document with CMake")
        files.append(name)
    if not files:
        fail("sce_codegen_plan: sce-codegen --plan generate for %s names no file the run writes" % run)
    return struct(files = files, machine = machine, requires = requires, reads = reads)

# The files that say a directory is a checkout of the generator's sources: the
# workspace's lock and the generator's own package, as sce-codegen-build reads
# its checkout by (`source_checkout`) and verify-generator reads them among the
# witness set. A tree without them (a packaged one) holds nothing to compare a
# generator to, and a plan asked there judges it by what it answers alone, as
# an installed SCE's CMake module and a registry copy of sce-codegen-build do.
_GENERATOR_SOURCE_MARKERS = ("Cargo.lock", "sce-build/Cargo.toml")

def _hold_to_checkout(ctx, codegen):
    """Refuses a generator that was not built from the checkout @sce was made from.

    The code a generator writes is written for the runtimes of the checkout it
    was built from, and a plan's generations are compiled against @sce's, so a
    generator built from other sources writes code the runtimes beside it were
    not written for. The program answers the question itself
    (`sce-codegen verify-generator --root <checkout>`), with the function its
    own build stamped its digest with, so this rule holds no copy of it. Any
    answer but yes is a refusal. A yes lists the sources the digest was taken
    over, and each is watched, so the plan is asked again, and the generator
    judged again, when one changes.
    """
    # The SCE repository, by the build file at its root, which every shape of it
    # has: sce_local_repository writes one, and a module (a packaged tree under
    # local_path_override or archive_override, or one from a registry) carries
    # the one its targets are declared in. Starlark has no way to recover from a
    # label that names no file, so the rule names none that can be absent, and
    # what may be absent is asked of as a path.
    repository = ctx.path(ctx.attr.sce).dirname
    record = repository.get_child(_CHECKOUT_RECORD)
    if record.exists:
        # Made by sce_local_repository: the checkout it links.
        checkout = ctx.path(ctx.read(record).strip())
    else:
        # Made otherwise: the repository's own tree, which is a checkout only
        # when it holds the generator's sources.
        checkout = repository
    for marker in _GENERATOR_SOURCE_MARKERS:
        if not ctx.path(str(checkout) + "/" + marker).exists:
            return
    result = ctx.execute([str(codegen), "verify-generator", "--root", str(checkout), "--list-sources"])
    if result.return_code != 0:
        fail("sce_codegen_plan: %s is not the generator of %s, " % (codegen, checkout) +
             "the checkout @sce was made from: the code it would write is not the code that " +
             "checkout's runtimes are written for, so no plan is asked of it. It answered:\n%s\n" % result.stderr +
             "Build the generator of that checkout (`cargo build --bin sce-codegen --features cli " +
             "-p sce-build` in it) and name that build in `codegen`.")
    if hasattr(ctx, "watch"):
        for line in _lines(result.stdout):
            ctx.watch(ctx.path(line))

def _sce_codegen_plan_impl(ctx):
    if ctx.attr.language not in _PLANNED_LANGUAGES:
        fail("sce_codegen_plan: language %s is compiled by no cc target; a plan generates " % ctx.attr.language +
             "%s, and another language's build generates its own" % " or ".join(_PLANNED_LANGUAGES))
    if not ctx.attr.documents:
        fail("sce_codegen_plan: documents is required")
    codegen = ctx.path(ctx.attr.codegen)
    _hold_to_checkout(ctx, codegen)
    documents = [ctx.path(document) for document in ctx.attr.documents]
    imports = [ctx.path(document) for document in ctx.attr.imports]

    # One generation for the set with what it imports, or one for each
    # document, as sce_add_forge runs them.
    if ctx.attr.with_imports:
        runs = [list(range(len(documents)))]
    else:
        runs = [[at] for at in range(len(documents))]

    # What a generation reads beside its documents has to be named to Bazel
    # before it runs: an action is given the files it declares, where a CMake
    # command learns them from the depfile of the run. The generator's own
    # list of what a plan read (`--reads`) holds the declaration to it. Every
    # file the list names is watched, a path the run looked for and did not
    # find among them (`?<path>`), so the plan is asked again when one changes
    # or appears. A path under the directory Bazel keeps repositories in is
    # not: Bazel refuses to watch one there (this repository's own working
    # directory, and since Bazel 9 any repository's), and a file of another
    # repository that is named by its label is watched as the label is read.
    declared = {str(path.realpath): True for path in documents + imports + [codegen]}
    workspace = str(ctx.workspace_root.realpath) + "/"
    repositories = str(ctx.path(".").dirname) + "/"
    generations = []
    undeclared = {}
    for index, run in enumerate(runs):
        arguments = _generation_arguments(
            len(run),
            ctx.attr.with_imports,
            ctx.attr.language,
            ctx.attr.limits,
        )
        answer = _ask_plan(ctx, codegen, arguments, [documents[at] for at in run], index)
        generations.append({
            "documents": [str(ctx.attr.documents[at]) for at in run],
            "arguments": arguments,
            "files": answer.files,
            "machine": answer.machine,
            "requires": answer.requires,
        })
        if not answer.reads.exists:
            continue
        for line in _lines(ctx.read(answer.reads)):
            # A tool the run shaped its output with is no file.
            if line.startswith("!"):
                continue
            sought = line.startswith("?")
            path = ctx.path(line[1:] if sought else line)
            if hasattr(ctx, "watch") and not str(path).startswith(repositories):
                ctx.watch(path)
            if sought or not path.exists:
                continue
            real = str(path.realpath)
            if real.startswith(workspace) and real not in declared:
                undeclared[real] = True
    if undeclared:
        fail("sce_codegen_plan: the generations of this plan read files of the workspace that " +
             "neither `documents` nor `imports` names, so their actions would run without them: " +
             ", ".join(sorted(undeclared.keys())))

    plan = {
        "codegen": str(ctx.attr.codegen),
        "language": ctx.attr.language,
        "environment": _GENERATOR_ENVIRONMENT,
        "imports": [str(document) for document in ctx.attr.imports],
        "generations": generations,
    }
    ctx.file("plan.bzl", "\n".join([
        '"""The plan of the generations this repository was declared for, as sce-codegen answered it."""',
        "",
        "PLAN = " + repr(plan),
        "",
    ]))
    ctx.file("BUILD.bazel", "# Auto-generated by sce_codegen_plan: the package plan.bzl is loaded from.\n")
    ctx.file("WORKSPACE", "")

sce_codegen_plan = repository_rule(
    implementation = _sce_codegen_plan_impl,
    attrs = {
        "codegen": attr.label(
            mandatory = True,
            allow_single_file = True,
            doc = "The sce-codegen program, as a file: the one the generations are run with.",
        ),
        "documents": attr.label_list(
            mandatory = True,
            allow_files = True,
            doc = "The documents to generate, each a source file: a forge document of any " +
                  "kind, or a statechart that starts no child.",
        ),
        "language": attr.string(
            mandatory = True,
            doc = "c11 or cpp, the languages a cc target compiles.",
        ),
        "with_imports": attr.bool(
            default = False,
            doc = "Generate the documents and every document they import as one run " +
                  "(`generate --with-imports`). Without it each document is a generation " +
                  "of its own and what it imports is left to another plan.",
        ),
        "limits": attr.string_list(
            doc = "The number a deployment gives each bound a type names, one `name=N` " +
                  "per name (`--limit name=N`), given to every generation of the plan.",
        ),
        "imports": attr.label_list(
            allow_files = True,
            doc = "Every other file the generations read: what the documents import and " +
                  "include. The plan refuses a file of the workspace it read that is " +
                  "named neither here nor in `documents`.",
        ),
        "sce": attr.label(
            default = "@sce//:BUILD.bazel",
            doc = "The build file at the root of the SCE repository the plan's generations " +
                  "are compiled against, by which the plan finds that repository; named " +
                  "only when it is not `@sce//:BUILD.bazel`. When the checkout the " +
                  "repository was made from (its record, which sce_local_repository " +
                  "writes) or the repository's own tree holds the generator's sources, the " +
                  "plan refuses a `codegen` that was not built from them; otherwise it " +
                  "takes the program at its answers.",
        ),
    },
    # A plan is the generator's answer in the environment it is asked in, and
    # is asked again when a variable the generator reads changes.
    environ = ["SCE_FILE_ROOT", "SCE_SCHEMAS_DIR", "SCE_TEMPLATE_DIR", "SCE_WORKSPACE_ROOT"],
    local = True,
    doc = "Asks sce-codegen what the generations of a set of documents write " +
          "(`sce-codegen --plan generate`), and holds the answer as the PLAN of the " +
          "repository's plan.bzl, which sce_generated_library of @sce//:sce_codegen.bzl " +
          "declares the generations from.",
)
