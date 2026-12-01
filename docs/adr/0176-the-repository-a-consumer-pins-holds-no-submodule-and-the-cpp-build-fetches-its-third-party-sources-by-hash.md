# ADR 0176 — The repository a consumer pins holds no submodule, and the C++ build fetches its third-party sources by hash

- Status: Proposed (2026-12-01) under the owner's standing rule (the most long-term correct, textbook structure, cost
  ignored; decided, not asked). Raised by a downstream consumer on 2026-12-01.
- Date: 2026-12-01
- Related: ADR 0097 (generated code is a build output, not committed), ADR 0145 (gates run in pulled images), ADR 0023
  (a repository that takes SCE as a submodule at one revision).

## Context

SCE holds four git submodules, all under `third_party/`: `cpp-httplib`, `pugixml`, `quickjs` and `spdlog`. Two
more third-party trees, `lua` and `nlohmann_json`, are committed files.

Only the C++ build reads the submodules. `CMakeLists.txt` adds them with `sce_add_vendored_subdirectory`
(`cmake/SCEVendoredSubdirectory.cmake`) and reads `third_party/cpp-httplib/cmake`. The licence bundle ships their
`LICENSE` files, and a few `sce-build` tests compile C++ against `third_party/spdlog/include` and
`third_party/pugixml/src`. No Rust crate's sources or `build.rs` reads any of them.

QuickJS-ng holds a submodule of its own, `test262` (the ECMAScript conformance suite, tens of thousands of files),
marked `shallow = true` and `update = none`. `git submodule update --recursive` honours both and never checks it out.

A Rust consumer that depends on SCE through git, directly or through a crate that takes SCE as a submodule, is fetched
by cargo, and cargo checks out every submodule recursively, with their history. It has no setting to stop that, and
it does not read `update = none`. The consumer that raised this measured 20 GB and 25 minutes for one fetch, nearly
all of it `test262`. It now builds from a snapshot in its own gate, and every other consumer would have to do the same.

The defect is SCE's: the tree a consumer pins carries sources that no build of that consumer reads, and the way they
are carried (a submodule) makes the consumer's tool fetch them, and what they hold, whether or not it builds C++.

## Decision

### D1. SCE holds no git submodule

`.gitmodules` is removed, and with it the four gitlinks. A checkout of any SCE revision, by git, by cargo or by a
consumer's submodule, is SCE's own committed files and nothing else.

### D2. The C++ build fetches each third-party source by a pinned archive and its hash

One file, `cmake/SCEThirdParty.cmake`, is the record of every third-party source the C++ build takes from upstream:
for each, its name, the upstream revision, the URL of that revision's source archive and the archive's SHA-256. The
C++ build declares each with `FetchContent_Declare(<name> URL <archive> URL_HASH SHA256=<hash>)` and adds it with
`sce_add_vendored_subdirectory` as now, so its warning flags stay its authors'.

- An archive of a revision carries none of that project's submodules, so `test262` is never fetched by anyone.
- A changed or substituted archive fails the hash, and the build stops naming the dependency.
- A revision bump is one edit of that file: revision, URL and hash, reviewed as one line each.
- The three sites that read `third_party/<name>` today (the C++ build, the licence bundle and the `sce-build` tests
  that compile C++) read the fetched source directory instead. The tests take it from one helper that reads the same
  record, so no test spells a third-party path of its own.

### D3. A build that cannot reach the network builds from a cache of the same archives

`FETCHCONTENT_FULLY_DISCONNECTED` builds take the archives from a source cache keyed by their hashes. The build
hosts and the images of ADR 0145 carry the cache filled from `cmake/SCEThirdParty.cmake`, and CI restores it keyed by
that file's digest. A missing archive in a disconnected build is a configure error that names the dependency and the
hash, never a fallback to another copy.

### D4. Third-party trees SCE does not build itself follow the same record

`nlohmann_json` is upstream code committed as files. It moves to `cmake/SCEThirdParty.cmake` like the four
submodules, so every upstream source is pinned and checked one way. `lua` stays committed: SCE wrote its
`CMakeLists.txt` and builds it with SCE's own flags (`cmake/SCEVendoredSubdirectory.cmake`), so it is SCE's build of
those sources, not a vendored project.

## Alternatives considered

- **Leave the submodules, and let each consumer snapshot.** Every consumer pays the fetch or repeats the workaround,
  and the next nested submodule upstream adds reaches all of them again. Refused.
- **Point `third_party/quickjs` at a fork without `test262`.** It removes the largest cost, but SCE then maintains a
  fork to follow upstream, and the other three submodules still reach every Rust consumer that builds no C++.
  Refused.
- **Commit the upstream sources as files, as `nlohmann_json` is now.** It stops the recursion, but upstream code
  then enters SCE's history: a version bump is a diff of the whole project, and the sources still reach every
  consumer that builds no C++. Refused; D4 moves `nlohmann_json` the other way.
- **Publish the Rust crates to a registry, or move them to a repository of their own.** A registry package holds only
  its crate's files and is the textbook way for a Rust consumer to depend on a library, but the owner chose a git pin
  for consumers, and a split repository loses the single commit that changes a generator, its runtime and every lane
  together. Neither is decided here. D1 makes the git pin clean, which a later registry would keep.

## Order of work

1. This record, Proposed.
2. `cmake/SCEThirdParty.cmake` with the four submodules and `nlohmann_json`; the C++ build, the licence bundle and
   the `sce-build` tests read the fetched directories; the gitlinks and `.gitmodules` removed in the same commit.
3. The source cache: the build hosts and the ADR 0145 images carry it, CI restores it, and a disconnected configure
   with a missing archive fails naming it. A test runs a disconnected configure against the filled cache.
4. The tools that sync submodules (`bx` tree sync, `bx-wt new`, the CI `submodules:` settings and the preflight that
   `sce-build/tests/hook_ci_parity.rs` checks) drop that step, each in its own repository.
