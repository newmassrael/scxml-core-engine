# ADR 0176 — The repository a consumer pins holds no submodule, and the C++ build fetches its third-party sources by hash

- Status: Accepted (2026-12-01). Proposed that day under the owner's standing rule (the most long-term correct,
  textbook structure, cost ignored; decided, not asked), and accepted when the owner decided it and ordered the work
  started. Order steps 2 to 4 are built and landed with a6e0760b854 (2026-12-02). Raised by a downstream consumer on
  2026-12-01. Revised the same day after a review of every reader of `third_party/` (section "Review"): the record is
  data every build system reads, sources live in a content-addressed store that a gate's container mounts, and
  committed upstream code is held to its release.
- Date: 2026-12-01
- Related: ADR 0145 (a gate's inputs come from an image addressed by its content, never fetched at job time),
  ADR 0097 (generated code is a build output, not committed), ADR 0023 (a repository that takes SCE as a submodule).

## Context

SCE holds four git submodules, all under `third_party/`: `cpp-httplib`, `pugixml`, `quickjs` and `spdlog`. Two
more upstream trees are committed as files: `lua` (Lua 5.4.6, its `src/` less the two programs, with a
`CMakeLists.txt` SCE wrote) and `nlohmann_json` (the single header of release 3.11.3, byte for byte).

QuickJS-ng holds a submodule of its own, `test262` (the ECMAScript conformance suite, tens of thousands of files),
marked `shallow = true` and `update = none`. `git submodule update --recursive` honours both and never checks it out.

A package manager that pins SCE by git checks out every submodule recursively, with history, and reads neither
setting: cargo has no switch for it, and SwiftPM does the same. A consumer that depends on SCE's Rust crates through
git (directly, or through a crate that takes SCE as a submodule) measured 20 GB and 25 minutes for one fetch, nearly
all of it `test262`, and now builds from a snapshot in its own gate. No Rust crate reads any of the four
submodules; the C++ build, the Kotlin JNI builds, the Bazel rule, the embed packager, the licence bundle and a few
`sce-build` tests that compile C++ do.

The defect is SCE's: the tree a consumer pins carries sources that no build of that consumer reads, and the way they
are carried makes the consumer's tool fetch them and everything they in turn hold.

## Review

The first draft of this record (a CMake file of `FetchContent_Declare` calls, a cache for offline builds) was held
against every reader of `third_party/` on main. Four of its choices did not survive:

- **The record was CMake.** Bazel (`scripts/sce_repo.bzl`), Gradle, the embed packager, the licence gates and the
  Rust tests read the same sources, and a CMake file is a record only CMake can read. Each would have spelled the
  paths, versions and hashes again.
- **The cache was an optimisation, kept per build.** A source has to be one thing every reader on a machine reads,
  named by its hash, so a miss is a fetch of the same bytes and never of others; a cache beside each build tree is
  neither shared nor what a gate's container sees.
- **Each build directory extracted its own copy.** Five build trees and the tests would each unpack the same archive,
  and the tests, which run no configure, had no copy to find.
- **`lua` was kept because SCE wrote its `CMakeLists.txt`.** That is not a reason upstream code sits in the
  history. The reason it must is SwiftPM: `backends/swift/runtime` builds Lua's C sources from the tree, and a Swift
  package can run no fetch. A committed upstream copy then needs what the fetched ones get, a record of what it is
  and a check that it is that; `lua.h` and `luaconf.h` carry a QNX `__SRCVERSION` trailer the release does not.

## Decision

### D1. SCE holds no git submodule

`.gitmodules` and the four gitlinks are removed. A checkout of any SCE revision, by git, cargo, SwiftPM or a
consumer's submodule, is SCE's own committed files and nothing else.

### D2. One record, as data, names every upstream source

`third_party/dependencies.json` is the one record of every upstream source any SCE build reads. Each entry names the
dependency, its upstream version, the URLs of one archive (tried in order, so a mirror can lead), the archive's
SHA-256, the directory the archive wraps its tree in, and the licence files inside it. An entry's `form` is
`fetched` or `committed`; a committed entry also names the directory of the tree that holds the copy.

Every reader takes the record as data: CMake with `string(JSON)`, Bazel with `json.decode`, the Python gates
with `json`, and no reader spells a version, URL or hash of its own. A version bump is one edit of one entry.

The archive is the upstream release asset where the project publishes one (`nlohmann_json`'s `json.tar.xz`,
Lua's `lua-5.4.6.tar.gz`), else GitHub's archive of the pinned commit. GitHub has committed to keeping those bytes stable; should they change, the hash refuses
them, and a mirror URL put ahead of upstream serves the bytes the store already holds. An archive
of a commit holds none of that project's submodules, so `test262` is fetched by no one.

### D3. Sources live in one content-addressed store

`cmake/SCEThirdParty.cmake` is the one implementation of fetching. `sce_third_party_populate(<name>)` makes sure
the store holds the archive, under its SHA-256, and its tree, unpacked once into a directory named by that hash, and
answers the tree's path. The store is `SCE_THIRD_PARTY_STORE` (by default `$XDG_CACHE_HOME/sce/third-party`). A
download is checked against the hash before it is kept, and an archive is unpacked beside its place and renamed into
it, so a directory in the store, once there, is whole and never changes, and every build tree, worktree and test on
a machine shares it (as Go's module cache is shared).

The same file runs in script mode (`cmake -P cmake/SCEThirdParty.cmake`) to populate every entry or one, and to
print a tree's path, for a reader that runs no configure.

With `SCE_THIRD_PARTY_OFFLINE` set, nothing is downloaded: an archive the store does not hold is an error that
names the dependency, its version and its hash.

### D4. The C++ build takes a source as a FetchContent declaration of the store's tree

`sce_third_party(<name>)` populates the store and declares `FetchContent_Declare(<name> SOURCE_DIR <tree>)`. A
project that adds SCE below its own and has declared the same name first keeps its own declaration, so one copy of a
dependency serves both; a package manager's dependency provider, and `FETCHCONTENT_SOURCE_DIR_<NAME>`, are honoured
as CMake defines them. A dependency built with its own `CMakeLists.txt` is added with the vendored-flags wrapper of
`cmake/SCEVendoredSubdirectory.cmake`, as now.

### D5. A gate reads the store, and the store is no part of an image

ADR 0145 removed job-time installs because an unpinned package archive could decide a verdict. A source fetched by
its SHA-256 cannot: the network can decide whether a gate runs, never what it reads, as with Cargo's registry, which
gates already read from the machine. So the runner mounts the machine's store into a gate's container at its own
path, beside that registry, and hands `SCE_THIRD_PARTY_STORE` in; every gate and checkout on a machine shares one
copy, and a lane that sets `SCE_THIRD_PARTY_OFFLINE` keeps it set inside.

The store is not baked into the gate images. An image is a toolchain, addressed by its Containerfile (ADR 0145, D2);
holding the sources too would make every dependency bump a new toolchain image, and the host image compiles GenMC
from source (measured 2026-12-01: a rebuild ran past a unit's 30-minute quiet limit). Sources and toolchains change
for different reasons and are kept apart.

The Bazel rule takes an archive from the same store when `SCE_THIRD_PARTY_STORE` names one. A lane no image serves
(the Windows build) restores the store keyed by the record's digest, fills it in one step, and builds offline after.

### D6. Committed upstream code is held to its release

`lua` stays committed because SwiftPM builds it from the tree. Its entry is `committed`: it names the release
archive and hash like a fetched one, and a test holds each committed file equal to the file of that name in the
release's tree. The QNX trailers are removed. `nlohmann_json`, which only the C++ builds read, becomes `fetched`.

### D7. Every reader goes through the record

- The C++ build (`sce/CMakeLists.txt`, `tests/CMakeLists.txt`, `backends/c/tests`, the C++ forge-runtime
  conformance tree) and the Kotlin JNI builds call `sce_third_party`; Gradle passes no source path.
- The Bazel rule downloads each entry with `ctx.download_and_extract` and its hash, into Bazel's own repository
  cache.
- The embed packager and its manifest copy and pin the store's trees by the record; the licence bundle and its
  gates read each entry's licence files from it.
- The `sce-build` tests that compile C++ ask the script mode for a tree's path.
- The submodule preflight (`scripts/lib/require_submodules.sh`, `submodule_needs` in the gate table) and
  `bx.toml`'s `tracked+submodules` go: nothing is left for them to check or send.

## Alternatives considered

- **Leave the submodules, and let each consumer snapshot.** Every consumer pays the fetch or repeats the workaround,
  and the next nested submodule upstream adds reaches all of them again. Refused.
- **Point `third_party/quickjs` at a fork without `test262`.** SCE then maintains a fork, and the other three
  submodules still reach every consumer that builds no C++. Refused.
- **Commit every upstream source as files.** It stops the recursion, but upstream code enters SCE's history, a
  version bump is a diff of a whole project, and the sources reach every consumer that builds none of them. Kept only
  where a package manager that runs no fetch must find the files (D6).
- **`FetchContent` with a URL in each build tree, and a cache beside it.** Each tree unpacks its own copy, and a
  reader without a configure has none. Refused for D3.
- **The store inside each gate image.** Tried first: a bump of any dependency became a rebuild of the toolchain image,
  GenMC's compile included, which ran past a unit's quiet limit. Refused for D5.
- **A C++ package manager (vcpkg, Conan) or Nix.** Each pins and hashes as D2 and D3 do, and Nix also seals the
  build. Each is a second build system every lane, image and consumer would have to carry, for five dependencies.
  D4 keeps CMake's dependency-provider seam, so a consumer that uses one can supply SCE's dependencies through it.
- **Publish the Rust crates to a registry, or move them to a repository of their own.** A registry package holds only
  its crate's files and is the textbook way for a Rust consumer to depend on a library, but the owner chose a git pin
  for consumers, and a split repository loses the single commit that changes a generator, its runtime and every lane
  together. Neither is decided here. D1 makes the git pin clean, which a later registry would keep.

## Order of work

1. This record, Proposed, then Accepted (2026-12-01).
2. `third_party/dependencies.json` and `cmake/SCEThirdParty.cmake` (D2 to D4), with a test of the script mode and
   of an offline miss; the C++ builds, the Kotlin JNI builds, the Bazel rule, the embed packager and manifest, the
   licence bundle and gates, and the `sce-build` tests read through it (D7).
3. The runner mounts the store into a gate's container (D5); the workflows stop checking out submodules.
4. The gitlinks, `.gitmodules`, the submodule preflight and `tracked+submodules` removed (D1); `nlohmann_json`'s
   committed copy removed; `lua` restored to its release and held to it by a test (D6).
