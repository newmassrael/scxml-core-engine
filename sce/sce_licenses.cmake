# sce_licenses.cmake — SSOT for license-text distribution
#
# Single source of truth shared by:
#   - CMakeLists.txt install() rules (per-tier components)
#   - scripts/package_embed.sh (vendor embed payload)
#
# Both AGPL-3.0 section 4 and MIT (the licence used by every vendored
# third_party dep with a standalone LICENSE file) require the licence
# text to ride along with the distributed binary or source. Hardcoding
# the file list in either consumer drifts the moment a new third_party
# dep lands — mirror the established sce_base_sources.cmake /
# sce_codegen_assets.cmake pattern instead, so a single edit here is
# replayed by the find_package install rules and the embed packager.
#
# A dependency is written as a quoted string: it is a name in the record,
# not a CMake target (cmake_option_guard_scope reads a bare word as one).
#
# Path rule: an SCE file is relative to the SCE source root and is
# preserved verbatim under the install / embed root. A third-party
# dependency is named here by its entry in third_party/dependencies.json
# (docs/adr/0176), which lists its licence files; each is shipped as
# third_party/<dep>/<file> under the install / embed root.
#
# Embedded-notice deps (no separate file in what SCE takes of upstream):
#   - lua — MIT notice rides in third_party/lua/src/lua.h's copyright
#     comment block (always shipped with the lua54 sources). It
#     satisfies MIT §1 by the header itself being distributed; do not
#     fabricate a LICENSE file for it.

# SCE itself — the dual AGPL-3.0+exception / Commercial covenant. All
# six are always shipped: the linking-exception text and the commercial
# branch text are *both* load-bearing because the choice of branch
# belongs to the consumer, not the upstream.
set(SCE_LICENSE_FILES_SCE
    LICENSE
    LICENSE-AGPL-3.0.md
    LICENSE-EXCEPTION.md
    LICENSE-COMMERCIAL.md
    LICENSE-GENERATED.md
    LICENSE-THIRD-PARTY.md
)

# Third-party deps that link unconditionally into sce_base (Core tier).
# pugixml is statically linked into sce_base via XMLDOMWrapper, and
# nlohmann/json is compiled into it.
set(SCE_LICENSE_DEPS_THIRD_PARTY_CORE
    "nlohmann_json"
    "pugixml"
)

# Gated by SCE_HAS_SCRIPTING (Scripting tier). quickjs is the only
# scripting dep with a standalone LICENSE; lua54's MIT notice rides
# embedded in lua.h (see file header).
set(SCE_LICENSE_DEPS_THIRD_PARTY_SCRIPTING
    "quickjs"
)

# Gated by SCE_ENABLE_HTTP (Runtime tier). cpp-httplib is PUBLIC-linked
# into sce_runtime when HTTP is on.
set(SCE_LICENSE_DEPS_THIRD_PARTY_RUNTIME
    "cpp-httplib"
)

# Gated by SCE_USE_SPDLOG (Core tier — SpdlogBackend lives in sce_base).
# Mirrors the embed packager's --with-spdlog flag.
set(SCE_LICENSE_DEPS_THIRD_PARTY_SPDLOG
    "spdlog"
)
