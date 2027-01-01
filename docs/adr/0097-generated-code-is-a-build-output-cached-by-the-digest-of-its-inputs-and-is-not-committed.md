# ADR 0097 — Generated code is a build output, cached by the digest of its inputs, and is not committed

- Status: Accepted (2026-11-09, owner), with the recommended answer to each of the eight open questions; see
  "Answers (2026-11-09)". The decision reached the implementing session through the session that drafted this ADR.
  Decided under the owner's standing rule: the most long-term correct structure, textbook in its foundations, less
  network, cost ignored. Numbered 0097 because 0094 and 0096 are taken on branches.
- Date: 2026-11-09
- Amends:
  - SCE Protocol-Synthesis RFC §synth-6.2.6 (`docs/spec/synth/rfc-sce-protocol-synthesis.md:4170-4190`): its
    sentence "CI regenerates and diffs" becomes "CI generates twice and compares" (section 5); the header and the
    `manual edits to out/ are forbidden` policy are unchanged;
  - the sourcemap paragraph of the same RFC (`rfc-sce-protocol-synthesis.md:3263-3268`), which says the sourcemap
    "is checked into version control": it travels with its generated library, in a build directory or a released
    package, and is checked into version control only by a consumer that commits its own generated code;
  - `docs/SCE_INTEGRATION_FIXTURE_LAYOUT.md` "Axis 1 — Committed generated tree vs build-time generation"
    (`:1184-1209`): every backend moves to the build-time column;
  - `docs/SCE_CODEGEN_DETERMINISM.md` §8 and §9 (`:309-345`, `:411-414`): the committed Rust trees stop being the one
    committed form that is not the generator's own bytes, because there is no committed form.
- Scope: every tree a step of `scripts/regen_all_committed_trees.sh` owns (`scripts/lib/sce_generated_tree.sh:136-248`),
  the `[actions.regen-*]` of `bx.toml` (`:418-1224`), the `regen-reproduces` gate and workflow, the drift tests that
  read committed trees, the build files of each language lane, and a release pipeline that does not exist yet.
- Related:
  - ADR 0094 (Accepted 2026-11-08, landed after this one; its amendment of 2026-11-16 judges it against this
    ADR): a generated file's `source-hash` covers the closure of the documents it is
    generated from. Its per-file closure is the input set of the per-generation action of section 2 here; the two
    are complementary and neither needs the other to land first;
  - ADR 0078 (a consumer follows SCE one landing at a time): its consumer-guide gate reads the diff of generated
    code (ADR 0078 lines 73-92), which section 6 keeps readable;
  - ARCHITECTURE.md "Build-Time Plans" (`ARCHITECTURE.md:338-380`): the C++ and C11 routes already generate at build
    time with a plan, a depfile and a cached answer per input state. This ADR makes that the rule for every language.

## Context

### What was measured on 2026-11-09

- **One branch, one regeneration, 974 files.** Commit `3dbf701062` ("chore: Regenerate the trees for the door and
  the list's change") changes 974 files, +14,398 / -62,120 lines (`git show --stat 3dbf701062`): 324 under
  `backends/go`, 276 under `backends/swift`, 188 under `backends/kotlin`, 184 under `backends/rust`, 2 under
  `sce-specs/src`. Its own bullets name the authored change it carries: "The C11 slot and composed lowering, ADR 0085
  4a-4c on every lane" and "The send's run-time count check and the payload scope fix". Not one of the 974 files is
  that change; each is a consequence of it.
- **Every rebase across a generator change conflicted on generated files** and was resolved by a full regeneration of
  about one hour, since a conflict in a generated file can only be resolved by generating it again from the merged
  inputs. The regeneration script itself records "A run of this script has been measured at three hours"
  (`scripts/regen_all_committed_trees.sh:43-47`); split into bx actions it took "341 s on a build machine with
  nothing left to change, 956-1971 s with changes, against 40-60 min on this machine under load"
  (`bx.toml:430-432`).
- **Every bx tree send carried those files** to each build machine, at about 250 KB/s over the private network that joins them.

Measured from the tree at `a9253db549` for this ADR:

- 3,592 tracked files carry a generated header (`source-hash:` or a sourcemap's `"source_hash"`), 25% of the 14,084
  tracked files, and 76 MB of the 221 MB the tracked files (submodules excluded) hold on disk. By tree: 1,248 in
  `backends/rust/tests`, 1,047 in `backends/kotlin/tests`, 808 in `backends/swift/tests`, 388 in `backends/go/tests`,
  26 in `backends/rust/mesh`, 26 in `backends/kotlin/mesh`, 25 in `backends/swift/mesh`, 12 in `sce/src/mesh`, 5 in
  `backends/go/forge-runtime/round_trip`, and one or two in each of `backends/swift/mesh-wss`,
  `backends/kotlin/method-size` and the two `sce-specs` machines.
- From 2026-10-10 to 2026-11-09, `main` took 3,224 non-merge commits with 78,075 file changes and 2,181,255 added
  lines. 54,477 of those file changes (70%) and 1,092,398 of those added lines (50%) fell in the eight directories
  that hold the large generated test trees (Rust `src/generated`, `src/integration`, `tests`; Kotlin
  `com/sce/generated`, `com/sce/integration`; Go `integration`; Swift `StaticDatamodelMachines`,
  `IntegrationMachines`). Those directories
  also hold a few hand-written files, so the numbers are an upper bound; the generated files are nearly all of them.
- 96 files under `sce-build/tests`, `tools/git-hooks` and `scripts/gates` name a committed generated tree by path,
  and 61 of the 525 mutation casefiles under `sce-build/tests/mutations` mutate a committed generated file directly
  (`mutation_targets backends/go/tests/integration/static_datamodel/static_bytes/static_bytes_sm.go`, for one).

### How the trees are made and kept honest today

- **Seventeen steps.** `scripts/regen_all_committed_trees.sh --list` prints the steps `sce_regen_steps` names
  (`scripts/lib/sce_generated_tree.sh:136-155`): `rust-tests`, `kotlin-tests`, `kotlin-method-size`, `go-w3c`,
  `go-integration`, `python-w3c`, `python-integration`, `swift-tests`, `go-round-trip`, `mesh-rust`, `mesh-cpp`,
  `mesh-kotlin`, `mesh-swift`, `mesh-swift-wss`, `specs`, `forge-goldens`, `embed-manifest`. Each owns the trees
  `sce_generated_trees` lists for it (`:177-248`). `go-w3c`, `python-w3c` and `python-integration` write trees that
  are gitignored already; `forge-goldens` and `embed-manifest` own no tree.
- **Seventeen bx actions.** Each step is `[actions.regen-<step>]` in `bx.toml`, with globs for inputs and outputs
  (`bx.toml:503-550` for `rust-tests`, whose inputs are the generator's whole source, every template, the standard
  library, every fixture directory and the regeneration scripts). None is cached: "NO `cache = true` YET, on any of
  them" (`bx.toml:494-502`), and the landing queue's `derive = ["regen"]` "waits for regen to be split into actions bx
  caches; until then each candidate would pay a full regeneration" (`bx.toml:1262-1263`).
- **Per-document scripts.** `scripts/regen_static_datamodel_{rust,go,kotlin,swift}.sh` and some twenty others
  generate one fixture family each and are called by the steps (`scripts/regen_all_committed_trees.sh:77-342`).
- **The header.** Every generated file opens with `SCE-GENERATED — DO NOT EDIT` and `source-hash: <sha256 of sorted
  input SCXML + deploy.yaml>` (`sce-build/src/forge/drift.rs:4-20`, `HEADER_BANNER` at `:63`). The header deliberately
  carries no template hash, generator identity or timestamp, because each re-stamped every committed tree with no byte
  of output changed (`drift.rs:22-36`). So the header cannot see a template or generator change.
- **The content check.** `scripts/gates/regen-reproduces.sh` runs the whole procedure in a worktree of HEAD, after
  deleting a sample of generated files so the run must produce them, and fails on any difference or any committed file
  no longer produced (`regen-reproduces.sh:9-26`, `:70-113`, `:131-151`). Its workflow has no `paths:` filter, because
  its input set is "very nearly the repository" (`.github/workflows/regen-reproduces.yml:19-45`). The registry calls it
  "the one reader of the content axis" (`tools/git-hooks/gate_registry.py:1117-1144`). The per-tree tests
  `b9_drift_detection::verify_passes_on_real_committed_*` recompute each tree's `source-hash`
  (`sce-build/tests/b9_drift_detection.rs:478-752`).
- **The embed manifest.** `embed/MANIFEST.json` and its stamp `embed/MANIFEST.inputs` are the public C++ header
  surface, emitted by clang and committed (`docs/EMBED_MANIFEST.md:1-8`, `:35-45`; the step at
  `scripts/regen_all_committed_trees.sh:426-453`).

### What already generates at build time

The repository already holds every shape this ADR asks for, each in one place:

- **CMake**, for C++ and C11: every generation is a custom command with a plan, a depfile and an answer kept per input
  state (`ARCHITECTURE.md:338-380`); "build-time backends rely on CMake to regenerate on every build, so the build
  process itself is the §6.2.6 freshness invariant" (`docs/SCE_INTEGRATION_FIXTURE_LAYOUT.md:1198-1199`).
- **Cargo build scripts**: `backends/rust/feature-conformance/build.rs` (also `deploy-conformance`,
  `forge-conformance`, `world`) runs the generator in-process into `OUT_DIR`, with `sce-build` as a
  build-dependency (`backends/rust/feature-conformance/build.rs:1-24`, `Cargo.toml:35-36`).
- **Gradle**: `generateScxml` is a task with declared inputs and outputs that runs before `compileKotlin`
  (`backends/kotlin/tests/build.gradle.kts:135-173`); it writes into the committed tree today.
- **Gitignored trees regenerated by their lane**: the Go and Python W3C trees, the Python integration modules, the
  Swift W3C machines, the Swift ECMA-262 machines and the Swift feature-conformance sources (`.gitignore:189-235`).
  The Swift entry states the reason this ADR generalises: "the lane regenerates both before it runs them, so a
  template edit does not rewrite a file per document in git" (`.gitignore:203-205`).
- **A prebuilt generator**: "In CI the conformance jobs download a pre-built artifact into `target/debug` and have no
  Rust toolchain" (`build.gradle.kts:17-19`).

### Why the trees are committed: the reasons the tree states

Searched in ARCHITECTURE.md, `docs/adr/`, `docs/`, the build files and the scripts. The reasons stated:

1. **Builds without the generator.** "Generated files are kept in git so builds work without sce-codegen."
   (`backends/kotlin/tests/build.gradle.kts:51`, quoted again at `.gitignore:190-192` as the reason the Kotlin and
   Rust trees are tracked.)
2. **A C++ consumer without a Rust toolchain.** "The tree is committed rather than generated at build time so a C++
   consumer of the runtime needs no Rust toolchain" (`sce/src/mesh/generate_envelope.sh:18-20`); the same at
   `sce/CMakeLists.txt:130-132` and `sce-build/tests/b9_drift_detection.rs:637-640`.
3. **The embed package**: "No Rust toolchain, no Git, no network required to build from the embed package."
   (`scripts/package_embed.sh:7-8`); its audience is consumers with "no Rust toolchain, no git, no network at
   consumer build time — only a C++17 compiler" (`ARCHITECTURE.md:251`). The embed package does not, however, ship
   the generator, and a consumer that generates puts `sce-codegen` on `PATH` (`ARCHITECTURE.md:292`); it ships no
   committed generated tree either. Its manifest is committed "so that consumers receive the manifest with the
   vendored copy and so CI can drift-guard both against the checked-in versions" (`docs/EMBED_MANIFEST.md:35-38`).
4. **Review of generated output.** Stated as the reason the committed Rust trees are rustfmt's output: without it "a
   reviewer could not tell whitespace churn from a real emitter change"
   (`scripts/regen_all_committed_trees.sh:165-175`); and for derived schemas, "The reviewer inspects the regenerated schema and commits alongside the type change that
   triggered it" (`SCE_FORGE.md:2751`). ADR 0078's gate reads a change to a generated codec golden as a change a
   consumer must be told about (ADR 0078 lines 73-92).
5. **The Mesh libraries as packages**: the Swift Mesh package holds "the standard Mesh documents generated from
   `sce:std/mesh` (Sources/SceMesh/Generated, committed, regenerated by generate.sh and held to its sources by
   sce-build's drift test)" (`backends/swift/mesh/Package.swift:7-9`). It states the fact, not a reason.

What the tree does **not** state, though the request for this ADR named each as a possible reason:

- No document says that a downstream consumer vendors SCE's committed generated trees. The consumer of ADR 0078 "pins
  SCE at a commit and regenerates its codecs from it" (ADR 0078 line 16), and the determinism guide is written "For
  consumers who commit generated code, pin `sce-codegen` as a build dependency"
  (`docs/SCE_CODEGEN_DETERMINISM.md:3`): consumers commit their own generated code, made by the generator, not SCE's
  trees.
- No document says CI needs the committed trees because it has no generator. CI's lanes either build the generator
  (`regen-reproduces.yml:104-107`) or download it (`build.gradle.kts:17-19`).
- No document says Swift, Kotlin or Go must build from committed sources. Each of them already builds some generated
  tree that is not committed (the gitignored trees above).

So the consumers that depend on committed generated code, named by role:

- **The Mesh library consumers** (Rust `sce-rust-mesh`, `publish = false`, `backends/rust/mesh/Cargo.toml:15`; the
  Kotlin Mesh module; the Swift `SceMesh` package; the C++ `sce_mesh_common` target, `sce/CMakeLists.txt:124-160`)
  that take a library by a commit pin and compile its generated part as it stands in the repository.
- **The embed vendor consumer**, which receives `embed/MANIFEST.json` with the vendored copy; it compiles no committed
  generated tree.
- **The codec consumer of ADR 0078**, which runs the generator itself and reads SCE's goldens and migration guide.
- **SCE's own test lanes**, which compile the large test trees; they are by count nearly all of the 3,592 files.

### What is wrong

Committing the output of a deterministic function of committed inputs stores the same information twice and makes the
second copy a source of work:

- every change of the function (a template, the generator) rewrites hundreds of files that carry no authored change;
- two branches that change the function conflict in files nobody wrote, and the only resolution is to run the function
  again on the merged inputs;
- the authored change is hidden among its consequences (the 974 files of `3dbf701062` are all consequences of the
  change its bullets name, and none of them is that change);
- the copy can disagree with the function, so a gate (`regen-reproduces`) exists to regenerate everything and compare,
  at 117 s of CI per push in the registry's figure and up to an hour on a loaded machine;
- the copy is carried everywhere the repository goes: every clone, every bundle, every send to a build machine.

ADR 0094 removes one cause of the rewrite (a fixture edit re-stamping every file of a directory). It cannot remove the
others, because a template or generator change does change the bytes of every file it reaches.

## The textbook structure

Build systems that generate sources at scale treat a generator like a compiler (Bazel and the Remote Execution API,
Buck2, Pants, Gradle's build cache, CMake custom commands, Cargo build scripts):

- A generation is a **declared build action**: a command, the inputs it may read, the outputs it writes, the tool and
  its version. Its **action key** is a digest over all of them (REAPI: the digest of the `Action`, which names the
  `Command` and the Merkle root of the input tree).
- The outputs are stored in a **content-addressed store** (CAS) and the key maps to their digests in an **action
  cache**. A key seen before is never executed again; any machine that shares the cache gets the outputs by digest.
- Every consumer of the outputs, a compile step or a test, **depends on the action**, never on a checked-in copy.
  Freshness is a property of the graph, not of a gate.
- A cache is only sound if the action is **hermetic and deterministic**: it reads only declared inputs, and the same
  inputs give the same bytes. That is checked by running an action in a sandbox and, for determinism, twice.
- Review sees the **authored change**; tools render the generated change from the graph when a reader wants it.
- **Distribution** is a separate step: a release builds packages from the graph and publishes them with their
  provenance (the digests they were made from), the way a library built from interface definitions ships its
  generated code in the package it publishes.

What may still be committed is what is not a build intermediate: test oracles, and snapshots of a published contract
that exist so that a change to the contract is seen in review (an API dump, a schema).

## Decision

### 1. A generated tree is a build output and is not committed

Every tree a regeneration step owns today (`sce_generated_trees`, every step but `forge-goldens` and
`embed-manifest`; the trees of `go-w3c`, `python-w3c` and `python-integration` are gitignored already) leaves version
control. Its files, its sourcemaps, its synthesized-child stubs and the module indexes the regeneration scripts write
are outputs of build actions, written into a build directory of the language that compiles them, and gitignored.
Hand-written files beside them (the Rust harness and `src/integration/mod.rs`, the Go `*_test.go`, the Kotlin W3C base
classes, the other files of `backends/rust/tests/tests` that are not one of the 202 generated `test_*.rs`) stay
committed where they are.

### 2. One declared action per generation

- **The unit is one generator invocation**, one `(document or document set, language, flags)`: the unit
  `sce-codegen --plan` already describes and CMake already declares one command for (`ARCHITECTURE.md:340-347`). A tree
  is a named set of actions plus the build directory they are materialized into. Fine actions are what make a cache
  useful: a fixture edit reruns one document's actions, a Kotlin template edit reruns the Kotlin actions only.
- **One manifest declares them**, a repository file read by every route below (name and schema are landing 0's work;
  question 2). It replaces the step functions of `scripts/regen_all_committed_trees.sh`, the per-document regen
  scripts and the input globs of `bx.toml`'s regen actions, which are derived from it, never written beside it.
- **Inputs.** An action's inputs are:
  - the generator, identified by the digest of its source closure (`sce-build/**`, `Cargo.lock`, the toolchain
    version, the enabled features) rather than of its binary (question 1);
  - the templates its language reads, the standard library documents and schemas the generator compiles in or reads;
  - the input closure of the document: the documents it imports, starts or reads and their `deploy.yaml`, which ADR
    0094 defines and which `--reads` (named `--plan-reads` until landing 0 let a real run state it too) and the
    depfile already list (`ARCHITECTURE.md:370-376`);
  - `unicode/pin.toml`, the versions of the Unicode and CLDR data the generator checks a catalog and a regular
    expression against (amended by ADR 0158, D6): an input of the action that builds the generator and of each that
    generates, so the cache key digests it;
  - the flags, the language, and the formatter when one runs (clang-format major 19 for C++,
    `docs/SCE_CODEGEN_DETERMINISM.md:361-372`).
  The input set of a document is computed by the generator's plan, not written as globs: a glob list "enumerates the
  trees that exist today and by construction cannot name the one whose arrival it exists to catch"
  (`regen-reproduces.yml:26-28`). A computed input set is sound only if it is complete, so the action runs sandboxed
  and a read outside its declared set fails the action (bx's traced run, RFC 0003 section 9 as `bx.toml:494-496`
  describes it, is that check).
- **Outputs** are the files the plan names. An action writes nothing else; a file the generator no longer writes is
  simply absent from the next materialization, so the stash-and-settle machinery that removes stale committed files
  (`scripts/lib/sce_generated_tree.sh:19-35`, `:258-338`) has nothing left to do for these trees.
- **Rustfmt is no longer part of the output.** The committed Rust trees are formatted after generation so that
  `fmt-check` passes over the workspace (`scripts/regen_all_committed_trees.sh:165-182`). A file in a build directory is
  not under `fmt-check`, so the Rust output becomes the generator's own bytes, as every other language's already is
  (`docs/SCE_CODEGEN_DETERMINISM.md:411-414`).

### 3. A content-addressed action cache, local and fleet

- **Two tables**: the action cache, from action key to the list of `(path, digest)` it produced; and the CAS, from
  digest to bytes. The layout is REAPI's, so any compliant server can hold the fleet copy (question 3).
- **Local**: under the user's cache directory, shared by every checkout and worktree of the machine, so a worktree
  made for a branch gets every output its base already produced without generating.
- **Fleet**: on the build machines, written only by CI and by the build machines' own runs, read by everyone. A
  developer machine never writes to it, so a local defect cannot poison another machine.
- **A miss** runs the action (in-process for Rust, through `sce-codegen` otherwise), checks it, stores it locally,
  and uploads it when the caller may write.
- **A hit** needs no generator: the key is computed from input digests, and the generator is identified by its
  source digest. A Kotlin-only or Swift-only contributor with a warm fleet cache builds without ever building the
  generator.

### 4. Every language build obtains its generated sources from the action

One entry point materializes a tree into a directory: `sce_build::action::materialize(tree, into)` for a build script,
and `sce-codegen materialize <tree> --into <dir>` for everything else. No build file holds generation logic of its
own; each calls this and declares the result as its sources.

| Language | Hook | Build directory | Precedent in the tree |
|---|---|---|---|
| Rust | `build.rs`, `sce-build` as a build-dependency | `OUT_DIR`, each file wrapped in a `pub mod` and `include!`d | `backends/rust/feature-conformance/build.rs:22-24` |
| Kotlin | a Gradle task with declared inputs and outputs, `@CacheableTask`, its output added as a `srcDir` | `build/generated/sce/<tree>` | `backends/kotlin/tests/build.gradle.kts:135-173` |
| Go | `go generate` before `go test`, the directive calling `sce-codegen materialize` | a gitignored directory inside the module, since Go imports only from the module | `.gitignore:189-195` (the Go W3C tree) |
| Swift | a SwiftPM build tool plugin running a binary target of `sce-codegen`; until that binary is published, the lane's pre-step | the plugin work directory | `backends/swift/tests/Package.swift:8-12` (the W3C machines) |
| C++, C11 | `sce_codegen_generation`, a custom command with a depfile | the CMake binary directory | `ARCHITECTURE.md:338-380` |
| Python | a build backend hook for a package that ships generated modules; the lane's pre-step for tests | the wheel's build directory; the gitignored test tree | `.gitignore:218-235` |

Two shapes change with the move and are named here so they are not discovered late:

- **Rust test targets.** The 202 generated `backends/rust/tests/tests/test_*.rs` are each a Cargo test target, and
  Cargo discovers a target only as a file in `tests/`. They become modules of one target that includes them from
  `OUT_DIR`, so `cargo test -p sce-rust-tests --test test_144` becomes a filter on that target. Every gate, workflow
  and casefile that names a per-test target is re-aimed in the same landing.
- **Mutation casefiles.** The 61 casefiles that mutate a committed generated file name it by its repository path. The
  mutation runner materializes the tree first and resolves a target relative to the tree, so a casefile names
  `<tree>:<path>` (question 7).

### 5. The drift check becomes a determinism check

With nothing committed there is nothing to drift: a build compiles exactly what the action produces from the inputs
of its commit. What can still go wrong is an action that is not a function of its declared inputs, and the cache
would spread that. So:

- the gate `generated-deterministic` replaces `regen-reproduces`. For every action whose key the change moves (and a
  rotating sample of the others), it runs the action twice, in two clean sandboxes with different paths, and on two
  machines when the fleet is reachable, and fails if the outputs differ in any byte; and it fails if a fleet entry for
  the same key holds different bytes;
- the `b9_drift_detection::verify_passes_on_real_committed_*` tests read the materialized trees: the `source-hash` each
  file carries still matches its inputs, which is the §synth-6.2.6 contract a consumer relies on;
- `--assert-unchanged` and `verify` stay as they are, for consumers that commit their own generated code
  (`docs/SCE_CODEGEN_DETERMINISM.md:309-345`).

### 6. Review sees the generated diff when it wants it

- A CI job `generated-diff` materializes every tree at the change's merge base and at its head (cache hits, except
  where the change moved a key), and publishes the difference as a build artifact (a patch, per tree) and a short
  comment on the change: per tree, the files changed and the lines added and removed, then the first hunks of each
  tree.
- The landing queue renders the same diff for each item, beside its verdict.
- `sce-codegen materialize --diff <base> <head> [tree...]` renders it locally.
- ADR 0078's consumer-guide gate reads the rendered diff of the Mesh library trees where it read `git diff`; for the
  goldens it reads `git diff`, since the goldens stay committed (section 8).

### 7. Consumers get generated code from released packages

- A **release pipeline** builds, from one commit of `main`, the packages a consumer takes, with their generated code
  materialized inside them: the Rust Mesh crate in a Cargo registry, the Kotlin Mesh module as a Maven publication
  (the shape `backends/kotlin/rhino` and `spring-boot-starter` already publish), the Swift Mesh package, the C++ Mesh
  envelope in a source package of the embed kind, and the embed package itself.
- Each package carries **`generated-provenance.json`**: for each tree, the action keys, the digests of their inputs
  (the generator's source closure, the templates, the documents' closures) and the digest of the output tree. Anyone
  with the commit can rebuild the tree and compare digests.
- For Go and SwiftPM, which resolve source by a VCS tag, the pipeline writes a **release commit**: a child of the
  `main` commit that adds the materialized trees, tagged, on a release ref, never merged back (question 4).
- A consumer that **pins a commit** keeps working: the Rust crate builds its generated part in its build script with
  `sce-build` as a build-dependency, and the other languages call the generator, which the consumer then needs. The
  consumer that cannot take a toolchain takes a release. This removes reason 2 of "Context" for every consumer that
  takes a release, and keeps it as a cost for one that takes a commit (question 6).

### 8. What stays committed, and the line

A file is committed when a person or a test reads it as **the statement** of what must be true; it is a build output
when a compiler or interpreter reads it as **source** of a target. Applied:

| Stays committed | Why |
|---|---|
| `tests/forge/expected/*` (1,019 files, 8.3 MB) | Test oracles: `forge_conformance` compares fresh generation against them, and ADR 0078's gate reads a changed public item in them as a consumer-visible change. Changing one is a deliberate act (`UPDATE_GOLDEN=1`), reviewed as such, and the landing queue derives none of them (amendment of 2026-12-17). |
| `embed/MANIFEST.json`, `embed/MANIFEST.inputs` | A snapshot of a published contract (the public C++ header surface), committed so that a change to the surface shows in review and reaches the vendoring consumer (`docs/EMBED_MANIFEST.md:1-8`, `:35-38`); the textbook API dump. Its stamp records what it was emitted from and is judged with it. |
| `schemas/`, `apis/`, `tests/forge/conformance/fixtures.schema.json` and every wire-contract file of `SCE_WIRE_CONTRACTS.md` | Contracts a reader outside the code reads by path, versioned with their status. |
| Hand-written oracles and scenarios (`tests/forge/conformance/numerical_reference.json`, the replay scenarios, the fixtures) | Inputs, not outputs. |
| Hand-written files beside a generated tree | Not generated. |

| Leaves | Why |
|---|---|
| Every tree of the steps `rust-tests`, `kotlin-tests`, `kotlin-method-size`, `go-integration`, `swift-tests`, `go-round-trip`, `mesh-rust`, `mesh-cpp`, `mesh-kotlin`, `mesh-swift`, `mesh-swift-wss`, `specs`, `runtime-kotlin`, `runtime-go`, `runtime-python`, `runtime-swift`, `runtime-c`, and the tree `runtime-cpp` of the step `embed-manifest` (and `go-w3c`, `python-w3c`, `python-integration`, gitignored already) | Read by a compiler as source. |
| The sourcemaps, payload schema instances, transition tables and stubs inside those trees | Outputs of the same actions. Their schemas stay committed (row above). |

A file that is both, an oracle and compiled, is committed as the oracle; the compiled copy comes from the action. A
golden that no test reads is neither and is deleted, as the sixteen `inline_*` goldens were
(`scripts/regen_all_committed_trees.sh:416-420`).

## Migration in landings

One family at a time, Rust first as the reference. Each landing keeps every lane green and names its rollback. A
landing is judged by the lanes it touches running the same tests with the same counts before and after.

0. **The action layer; nothing moves.** The manifest of section 2, `materialize` and the local cache, the
   `generated-deterministic` gate run beside `regen-reproduces`, and the `generated-diff` job. One bridge test: for
   every tree, the materialized output equals the committed tree byte for byte, which is `regen-reproduces` expressed
   through the actions and proves the manifest declares what the scripts do. The fleet cache is set up and CI writes
   to it. *Rollback*: revert; nothing reads the layer yet.
1. **The Rust test trees** (`rust-tests`: `src/generated`, `src/integration`, `tests/test_*.rs`, 1,248 files). The
   crate gets a `build.rs`; the W3C tests become one target; the trees are deleted and gitignored; the step and its bx
   action are removed; the gates, workflows, drift tests and casefiles that name the Rust trees are re-aimed. *Green*:
   the Rust lane's test count is unchanged. *Rollback*: revert the landing. Landing 0's bridge test proved the action
   produces the deleted tree, so the revert restores current bytes, or bytes one `materialize --into` away when a
   generator change landed after it.
2. **The Kotlin test trees** (`kotlin-tests`, `kotlin-method-size`). `generateScxml` writes into `build/generated` and
   becomes cacheable. *Rollback*: revert.
3. **The Go trees** (`go-integration`, `go-round-trip`), as the Go W3C tree already is. *Rollback*: revert.
4. **The Swift test trees** (`swift-tests`), by the lane's pre-step first, as the W3C machines are, then by the build
   tool plugin once a `sce-codegen` binary target exists. *Rollback*: revert.
5. **The specs machines** (`specs`), by the Rust pattern of landing 1. *Rollback*: revert.
6. **The release pipeline** of section 7, with provenance, before any consumer-facing tree moves. A section of
   `docs/SCE_CODEC_CONSUMER_MIGRATION.md` tells the Mesh consumers how to move from a commit pin to a release or to a
   commit pin with the generator (ADR 0078 section 1). *Rollback*: the pipeline publishes nothing a consumer already
   takes.
7. **The Mesh libraries** (`mesh-rust`, `mesh-kotlin`, `mesh-swift`, `mesh-swift-wss`, `mesh-cpp`), **and the engine
   runtimes' trees** (`runtime-kotlin`, `runtime-go`, `runtime-python`, `runtime-swift`, `runtime-cpp`, `runtime-c`;
   amendments of 2026-11-17),
   each by its language's hook of section 4. The Rust crate by
   `build.rs`, Kotlin by its Gradle task, Swift by its plugin, the C++ envelope by `sce_codegen_generation` in
   `sce/CMakeLists.txt`. The consumer-guide gate reads the rendered diff. *Rollback*: revert; consumers on a release
   are not affected, consumers on a commit pin are told in the migration guide.
8. **Retirement.** `regen-reproduces` and its workflow, the `[actions.regen-*]` whose steps are gone, the stash and
   settle of `sce_generated_tree.sh` for those trees, `[land] derive = ["regen"]`. What remains of
   `scripts/regen_all_committed_trees.sh` regenerates the goldens and the embed manifest only, and is renamed for it.

## Consequences

Better:

- A change's diff is its authored change. Measured, that removes most of `main`'s file changes of the last month (70%
  of them fell in the generated test trees).
- A rebase across a generator change no longer conflicts on generated files and needs no regeneration: the build
  regenerates what the merged inputs require, from cache where it can.
- A bx send and every clone carry 3,592 fewer files and 76 MB less in the tree; the history stops growing by the
  generated churn.
- The landing queue judges a candidate without a full regeneration (`bx.toml:1262-1263`).
- `regen-reproduces` (117 s per push, `gate_registry.py:1135`, up to an hour under load) gives way to a determinism
  check whose work is proportional to the keys a change moves.
- A stale generated file cannot exist, so the class of defect `sce_generated_tree.sh:9-18` records (files the
  generator no longer writes, left committed for days) is gone rather than gated.
- The Rust output is the generator's own bytes, as every other language's is.

Worse, and what pays for each:

- **The first build needs the generator, or a cache hit.** A cold Rust build compiles `sce-build` as a
  build-dependency, minutes on a laptop. A Kotlin, Swift or Go build needs `sce-codegen` on the machine; with a warm
  fleet cache it needs none, since the key is computed from digests (section 3).
- **Toolchain bootstrap.** A contributor to one language lane can no longer build that lane from a checkout with
  only that language's toolchain and a cold cache. The release pipeline publishes a prebuilt `sce-codegen` per
  platform, which the locators already resolve (`gradle/sce-codegen.gradle.kts`, `cmake/SCEFindCodegen.cmake`,
  `scripts/lib/sce_codegen.sh`).
- **Offline builds.** A machine that has built once builds offline from its local cache. A fresh clone offline,
  with no generator and no cache, cannot build the generated lanes; before this decision it could build the
  committed ones.
- **IDE indexing.** Until the first build, an IDE sees unresolved references to generated types. rust-analyzer runs
  build scripts, IntelliJ indexes a Gradle `srcDir` after its task runs, SourceKit-LSP sees plugin outputs after a
  build, and a Go IDE sees the gitignored directory after `go generate`. Each needs one build first.
- **Reading generated code.** It is no longer on the forge's web view or under `git grep`. It is in the
  `generated-diff` artifact, in a build directory, or one `materialize --into` away. History before the move keeps it.
- **A cache is a trust surface.** A wrong entry would spread to every machine. The fleet cache is written only by CI
  and the build machines, the determinism gate compares entries with fresh runs, and `generated-provenance.json`
  lets a consumer check a package against a rebuild.
- **A commit-pinned consumer needs the generator** for the languages other than Rust, where it did not before
  (section 7, question 6).
- **The migration touches 96 tests, gates and casefiles that name the trees by path**, and the names of the Rust W3C
  test targets.

## Alternatives rejected

1. **Keep committing, but compress.** Git already stores blobs compressed and deltified in packs; the cost is not
   bytes at rest. A compressed tree still changes on every generator change, still conflicts on every rebase across
   one (now in an opaque blob that cannot be merged at all), still needs the full regeneration to resolve, still hides
   the authored change, and review loses the text it had. It treats the size and none of the causes.
2. **Commit only a manifest of output hashes.** One file per tree instead of hundreds, so a rebase conflicts in one
   file instead of 974. But the manifest still moves on every generator change, its conflict is still resolved only
   by regenerating, the author still regenerates before every commit to update it, a build still needs the generator
   to produce the bytes the manifest describes, and a consumer gets nothing it can compile. It is the action cache of
   section 3 committed into the repository, keyed by commit instead of by input digest, without the cache.
3. **Git LFS.** It moves the bytes to a second store and keeps them committed: every regeneration still rewrites the
   pointers, rebases still conflict on them and still need a regeneration, review sees pointer diffs instead of code,
   every clone and every build machine needs LFS and its server, the forge's LFS bandwidth is metered, and a consumer
   pinning a commit needs LFS too. It is designed for large binary assets that are inputs, not for outputs of a
   function of the repository.
4. **A separate repository of generated code.** The two repositories must move in lockstep, so every change becomes
   two commits and a pin, and the pin conflicts on every rebase across a generator change. Atomicity of a change is
   lost, every regeneration still happens on the author's side, and the generated code is still committed, only
   elsewhere. The release commits of section 7 differ: they are written only by the release pipeline, from an output
   it has verified, and nothing is ever developed on them.
5. **Keep committing, and let the landing queue regenerate.** `[land] derive = ["regen"]` would make the integrator
   regenerate each candidate on `main` after the rebase. It removes the author's rebase regeneration, but branches
   still conflict with each other before landing, still carry generated diffs for review and tests, every send and
   clone still carries the trees, and `main` gains a regeneration commit written by a tool for every landing that
   touches the generator. It moves the work and keeps all of it.

## Open questions for the owner

Each has a recommendation; the sections are written to it. The owner accepted each recommendation; see "Answers
(2026-11-09)".

1. **How the generator is identified in an action key.** Recommended: by the digest of its source closure
   (`sce-build/**`, `Cargo.lock`, the rustc version, the features), so that a cache hit needs no generator built and
   a key does not depend on rustc producing identical binaries on every host. The alternative, the binary's digest,
   is exact but makes every host's build its own key unless the generator's build is itself reproducible.
2. **Where the action manifest lives.** Recommended: a repository file the generator reads (`sce-build` owns its
   schema), from which `bx.toml`'s actions and every build hook are derived, so that a laptop builds without bx and the
   fleet runs the same actions. The alternative keeps `bx.toml` as the source and makes bx a dependency of every build.
3. **What serves the fleet cache.** Recommended: an REAPI-compatible cache server on the build machines, with the
   layout of section 3, used by both `materialize` and bx, so that a standard server can replace either side. The
   alternative is bx's own action cache alone, which ties every language build to bx's protocol.
4. **How Go and SwiftPM consumers get a release.** Recommended: release commits on a release ref, tagged, written only
   by the pipeline (section 7), since both resolve source by tag; a Swift package registry later if one is adopted.
   The alternative is a Go module proxy and a Swift package registry from the start.
5. **The forge goldens.** Recommended: keep the 1,019 committed, as oracles (section 8). Revisit only if their
   regeneration becomes the next measured cost, by narrowing them to the public items ADR 0078's gate reads.
6. **A commit-pinned Mesh consumer.** Recommended: support both routes, a release for a consumer without a toolchain
   and a commit pin that runs the generator (in-process for Rust), and say so in the migration guide before landing 7.
   The alternative, releases only, would drop the commit pin ADR 0078's consumer uses.
7. **Mutation casefiles that mutate generated output.** Recommended: keep them, naming the target as `<tree>:<path>`,
   which the runner resolves after materializing; mutating the generated output is what proves a test reads it. The
   alternative re-aims each to the template line that writes it, which tests the template and loses the direct check.
8. **The order.** Recommended: Rust test trees first (largest, no consumer), the Mesh libraries last, after the
   release pipeline. The alternative, the Mesh libraries first, would meet the consumer cost before the reference
   pattern is proven.

## Answers (2026-11-09)

The owner accepted the recommended answer to every question. Restated as decisions:

1. **The generator is identified in an action key by the digest of its source closure**: the files
   `sce-build/src/generator_witness.rs` already names (`WITNESS_FILES` and `WITNESS_TREES`: `Cargo.lock`,
   `sce-build/Cargo.toml`, `sce-build/build.rs`, `sce-build/src`, `stdlib`), with the rustc version and the enabled
   features beside them. Not by its binary.
2. **The action manifest is a repository file the generator reads**, whose schema `sce-build` owns. `bx.toml`'s
   regeneration actions and every language build hook are derived from it, never written beside it.
3. **The fleet cache is REAPI-compatible, on the build machines, and used by both `materialize` and bx.** bx RFC 0049
   (proposed 2026-11-09: a content leaves the workstation once and machines take it from their site) makes each
   site's REAPI CAS, the one bx already runs for RFC 0001 and RFC 0044, the one store every send goes through. The
   action cache of section 3 is the REAPI Action Cache beside that CAS, so the fleet holds one cache, not two: an
   action key is an REAPI `Action` digest, an entry is an REAPI `ActionResult`, and bx and `materialize` read and
   write the same entries. Settled with bx on 2026-11-09 and written as RFC 0049 section 4.11: the entries live under
   the project's own instance, named in the site registry (`$(bx-paths sites)`), so sources and generated outputs
   share one content store; only the site's build machines and the landing integrator write, through the worker port
   (a machine certificate where the site runs a CA), and a workstation only reads; a workstation outside the site
   reads through the ssh forward `bx-fleet site-tunnel <site>` opens, never through bx's upload relay. The client is a
   plain REAPI v2 client with SHA-256 digests and no dependency on bx.
4. **Go and SwiftPM releases come from tagged release refs written only by the release pipeline** (section 7).
5. **The 1,019 forge goldens stay committed as oracles** (section 8).
6. **A commit-pinned Mesh consumer stays supported**, by running the generator (in-process for Rust); the migration
   guide says so before landing 7.
7. **Mutation casefiles that mutate generated output stay**, naming their target as `<tree>:<path>`, which the runner
   resolves after materializing the tree.
8. **The order is that of "Migration in landings"**: the Rust test trees first, the Mesh libraries last, after the
   release pipeline.

## Amendment of 2026-11-16: the Kotlin W3C tree is a module of its own

Decided under the owner's standing rule, without a question to the owner. The Kotlin W3C suite left
`:sce-kotlin-tests` for a module of its own, so that no compilation unit holds both the W3C machines and the
integration machines (`backends/kotlin/w3c/build.gradle.kts` gives the measured compile heaps). What that changes
here:

- **The tree `kotlin-w3c` is the module's two generated directories, whole**
  (`tools/codegen/trees/kotlin-w3c.toml`): `backends/kotlin/w3c/src/main/kotlin/com/sce/generated` and
  `backends/kotlin/w3c/src/test/kotlin/com/sce/w3c`, which nothing else writes into. The tree no longer shares
  `com/sce/generated` with the static datamodel's algorithms, which stay in `:sce-kotlin-tests`.
- **The files the generator compiles in are outside every tree.** `W3CTestBase`, `VirtualDrive`, `W3CHttpTestBase`
  and `W3CHttpTestServer` are `:sce-kotlin-test-harness`'s (`backends/kotlin/test-harness`), which both suites depend
  on; `WITNESS_FILES` and every `[actions.regen-*]` name them there.
- **Landing 2 hooks two build files**, one per tree: `:sce-kotlin-w3c`'s `generateScxml` becomes the cacheable task
  of `kotlin-w3c`, and `:sce-kotlin-tests` gets the task of `kotlin-integration` and of the static datamodel.
  Until that landing the step `kotlin-tests` keeps writing both modules' trees, since the step is what landing 2
  retires.
- **The overlay of the conformance lane is shaped like the repository**: `-Psce.generated.overlay` names one tree, a
  `materialize --script-engine <language>` of each Kotlin tree into it, and each suite module replaces its own part
  (`gradle/sce-kotlin-suite.gradle.kts`, `scripts/gates/w3c-kotlin.sh`).

## Amendment (2026-11-17): the Rust runtime's engine tree is the generator's bootstrap

Decided under the owner's standing rule (the most long-term correct structure, without asking).

**What was wrong.** ADR 0106 (#111) declared the tree `runtime-rust` (`tools/codegen/trees/runtime-rust.toml`): every
document of `stdlib/engine` generated for Rust into the runtime crate, the reasons an engine raises `error.*` for. Its
two files were written by hand with the commit that declared it, and no step of `scripts/regen_all_committed_trees.sh`,
no `[actions.regen-*]` of `bx.toml` and no entry of `sce_regen_steps` wrote it. So `bx --actions` never regenerated
it, and a template or generator change left it stale until the bridge test of landing 0 read it.

**Why it is not a build-script tree.** Section 4 makes a Rust tree the output of its crate's `build.rs`, with
`sce-build` as a build-dependency, as landing 1 does for the Rust test trees. The runtime crate cannot: `sce-build`
depends on `sce-rust-runtime` (the TTCN-3 export runs the runtime's Appendix D core, the trace check reads with its
reader, `sce-build/Cargo.toml` `[dependencies]`), so a build-dependency of the runtime on `sce-build` is a cycle Cargo
refuses. The cycle is not an accident of the manifests: the generator is compiled from this tree, so no action whose
tool is that generator can be the only source of it. That is a bootstrap, and its textbook answer is the one a
self-hosting compiler gives its generated sources: the stage-0 copy is committed, the build of the tool uses it, and a
regeneration writes the next copy, which is held to be a fixed point. A second reason points the same way: the runtime
is the crate a bare-metal consumer builds alone for its target (ADR 0053), and a build-dependency would make every such
build compile the generator.

**Decision.**

1. Section 8 gains a row: *a generated tree the generator is itself compiled from stays committed*, as its bootstrap.
   It is still declared, still materialized by its actions, and still judged by them: the bridge test
   (`a_declared_tree_reproduces_its_committed_tree`) and `regen-reproduces` compare it byte for byte, and
   `b9_drift_detection::verify_passes_on_real_committed_runtime_rust_tree` holds its `source-hash`. Today it is the
   Rust runtime's tree alone. A runtime tree of another language (the Kotlin, Python, Go, C++, C11 and Swift engines
   ADR 0106 leaves for later) is not compiled into the generator and follows sections 1 to 4.
2. It is written by a step of its own, `runtime-rust`, the first of `sce_regen_steps`, which is
   `sce-codegen materialize runtime-rust --replace`, and by the action `[actions.regen-runtime-rust]`, whose output is
   the tree. First, because a later step that builds the generator, or a `regen-reproduces` run that began by deleting
   a sample of generated files, needs it in place before anything compiles. The step sets nothing aside before it
   runs (`sce_generated_trees` names no tree for it): a stash taken before the generator is resolved would take away
   a module the generator's build compiles whenever the binary is stale. `materialize --replace` removes what no
   action writes any more, after the generator has run.
3. The tree moves from `backends/rust/runtime/src/generated` (with its index `src/generated.rs`) to
   `backends/rust/runtime/generated`, its index `generated/mod.rs`, which `lib.rs` names by `#[path]`. bx judges two
   patterns by their components (`a_regeneration_removes_what_it_no_longer_writes`, `may_overlap`), and every action
   that builds the generator read `backends/rust/runtime/**`, which would put each of them in the chain of the action
   that writes the tree: one machine, nothing kept. No pattern can name the crate's hand-written `src/*.rs` without
   also naming `src/generated.rs`, so the two are made two directories, and every such action reads
   `backends/rust/runtime/src/**` instead.
4. The generated directory is compiled into every generator but is not an input of the other actions. Its bytes are a
   function of what each of them declares already (`stdlib/**`, `sce-build/**`, `tools/codegen/**`), and no byte any
   other step writes depends on them. A traced run (`bx-fleet action learn`) will report the read; it is this
   bootstrap read, recorded here, and not an input left out.
5. Every declared tree is an output of a regen action. `every_declared_tree_is_an_output_of_a_regen_action` holds each
   committed generated file under a manifest's roots, and each index file a manifest writes, to the outputs of the
   actions of `bx.toml`, so a tree declared without a step that writes it fails there and not when it goes stale.

**What it costs.** A change that adds an engine reason and names it in the runtime's hand-written code is made in that
order: the document first, regenerated with the generator of the tree before it, then the code that names the new
reason, since a generator whose runtime names a reason its committed tree lacks does not compile. The tree leaves
version control only if the generator stops depending on the runtime crate; that is no landing of this ADR.

## Amendment (2026-11-17): the other runtimes' engine trees

Decided under the owner's standing rule (the most long-term correct structure, without asking).

**What was wrong.** ADR 0106 (#111) declared four more trees, `runtime-kotlin`, `runtime-go`, `runtime-python` and
`runtime-swift`: the documents of `stdlib/engine` generated into the engine runtime of each language. As
`runtime-rust` had been, they were declared with no step of `scripts/regen_all_committed_trees.sh`, no
`[actions.regen-*]` of `bx.toml` and no entry of `sce_regen_steps` writing them, so
`every_declared_tree_is_an_output_of_a_regen_action` failed on the first file of each that was committed, and none
was. The Python tree also held a hand-written `__init__.py` inside the directory its action would write.

**Committed now, or materialized by the build.** Committed now, each regenerated by a step of its own. The reason is
which family a runtime tree is in, not which language. Sections 1 to 4 move a tree out of version control into its
language's build; the landings order that by family, and the trees a consumer takes (the Mesh libraries) move in
landing 7, after the release pipeline of landing 6, because a consumer that pins a commit (a Go module or a SwiftPM
package resolved by a VCS tag, a Kotlin or Python package built from a checkout) takes the generated sources from the
commit until a release carries them (section 7). An engine runtime is such a library: every generated machine of its
language depends on it, and a consumer builds it without the generator. So its engine tree is consumer-facing, in the
family of landing 7, and it leaves version control with that landing for its language, by the hook section 4 names
(Gradle task, `go generate`, SwiftPM plugin, Python build backend hook), materialized into the package as section 7
says. Until then it is a committed tree like the Mesh library of the same language, and nothing about it is
special: no generator is compiled from it, so none of the bootstrap of the previous amendment applies.

**Decision.**

1. Section 8's "Leaves" row gains the four trees, in landing 7's family ("the runtime and Mesh libraries").
2. Each is a step of its own, `runtime-kotlin`, `runtime-go`, `runtime-python`, `runtime-swift`, right after
   `runtime-rust` in `sce_regen_steps`; each step is one `sce-codegen materialize <tree> --replace`, and each is the
   action `[actions.regen-runtime-<language>]`, whose output is the tree's root and whose inputs are the generator's
   block. Unlike `runtime-rust`, each tree is named by `sce_generated_trees`, so it is set aside before its step and
   settled after it, as every other committed tree is.
3. The Python package's `__init__.py` becomes the tree's index (an `[[index]]` with no entry line: a module of the
   package is imported by its own name), so the directory holds nothing written by hand and the whole of it is the
   action's output.
4. Every action that builds the generator read `backends/python/runtime/**`, for the one file the generator compiles
   in (`sce_runtime/policy.py`). That pattern meets the new output, which would put every such action in the chain of
   `regen-runtime-python`. The inputs name the runtime's hand-written parts instead (`pyproject.toml`,
   `sce_runtime/*.py`, `sce_runtime/scripting/**`, `sce_runtime/testprofile/**`), as the Rust runtime's inputs name
   `src/**`.
5. `b9_drift_detection::verify_passes_on_real_committed_runtime_engine_trees` holds each tree's `source-hash`, beside
   the Rust runtime's.

**What it costs.** Four more steps and actions, each a generator run over one document. A new hand-written subpackage
of the Python runtime is outside the actions' inputs until it is named there; the generator compiles in none of it
today.

## Amendment (2026-11-17): the C++ engines' tree

Decided under the owner's standing rule (the most long-term correct structure, without asking).

**What was wrong.** ADR 0106 (#111) moves the C++ AOT engine and the Interpreter to the same vocabulary, so the C++
engines need `sce:std/engine/error_reason.scxml` generated for C++ as the other runtimes have it. Both engines are
header surfaces a consumer compiles (every generated machine includes the static engine; the Interpreter's raiser
interface is public), so the tree is a public header directory, and the embed package, which a consumer builds with
only a C++17 compiler, has to carry it.

**Decision.**

1. The tree `runtime-cpp` (`tools/codegen/trees/runtime-cpp.toml`) is written into `sce/include/generated`, named in
   `SCE_BASE_INCLUDE_DIRS`, so the static engine and the Interpreter include it as `generated/error_reason.h` from the
   include directory they already use, and the embed package and its manifest carry it. `common/ErrorData.h` names its
   enum `SCE::Common::ErrorReason` and builds the record both engines raise.
2. It is written by the step that emits the embed manifest, `embed-manifest`, before the emit, and not by a step of
   its own: the manifest is read from the public headers, this tree among them, and a step reads nothing another step
   writes. `[actions.regen-embed-manifest]` therefore reads the generator's block and has `sce/include/generated/**`
   among its outputs, and `sce_generated_trees embed-manifest` names the tree, so it is set aside and settled as every
   other tree is.
3. Every other regen action read `sce/include/**` and so would read that output. Each names the hand-written parts of
   `sce/include` instead (its top-level headers and each of its directories), as the Python runtime's inputs name its
   hand-written parts. A new directory of `sce/include` is outside those inputs until it is named there.
4. It stays committed, as the other runtimes' trees do, until landing 7 moves it into the C++ build
   (`sce_codegen_generation`) and the embed package carries it as the release pipeline's output (section 7).
   `b9_drift_detection::verify_passes_on_real_committed_runtime_engine_trees` holds its `source-hash`. Since it is an
   embed input, it is committed with the manifest emitted from it.

**What it costs.** The embed manifest's action now builds the generator, and a regeneration of the tree is a change
of the public header surface, reviewed in the manifest's diff like any other.

## Amendment (2026-11-17): the C11 engine's tree

Decided under the owner's standing rule (the most long-term correct structure, without asking).

**What was wrong.** ADR 0106 (#111) moves the C11 engine to the same vocabulary, so `sce:std/engine/error_reason.scxml`
is generated for C as the other runtimes have it. A generated C11 machine includes the runtime's headers from one
directory, `backends/c/runtime/include`, which every consumer names (the CMake target `sce_c_runtime`, a build that
compiles a machine by hand, each test that compiles one), and the machine's raise helper names the enum's type, so the
tree has to be reachable from that directory.

**Decision.**

1. The tree `runtime-c` (`tools/codegen/trees/runtime-c.toml`) is written into
   `backends/c/runtime/include/sce/generated`, included as `sce/generated/error_reason.h` by the hand-written
   `sce/error_data.h`, which every machine header includes. A second include directory was weighed and refused: every
   consumer of a machine would have to name it, and one that did not would fail to compile a machine it compiled
   before. The prefix `sce/generated/` keeps it apart from the C++ engines' `generated/error_reason.h`, which a C++
   program that also compiles a C11 machine has on its include path.
2. It is a step of its own, `runtime-c`, after `runtime-swift` in `sce_regen_steps`, one `sce-codegen materialize
   runtime-c --replace`, and the action `[actions.regen-runtime-c]`, whose output is the tree and whose inputs are the
   generator's block. `sce_generated_trees runtime-c` names it, so it is set aside and settled as the other runtimes'
   trees are.
3. `[actions.regen-forge-goldens]` read `backends/c/**`, which would read that output and put the action in the chain
   of `regen-runtime-c`. It names the C backend's hand-written parts instead: the runtime's headers by `sce/*.h` and
   `sce/test/**`, its other directories, the forge runtime, the host features and the tests, as the other runtimes'
   readers name theirs. A new directory of `backends/c` is outside those inputs until it is named there. The goldens'
   C drivers read the tree through a machine's header; its bytes are a function of what the action reads already, as
   the Rust runtime's tree is for every action that builds the generator.
4. It stays committed, as the other runtimes' trees do, until landing 7 moves it into the C build;
   `b9_drift_detection::verify_passes_on_real_committed_runtime_engine_trees` holds its `source-hash`.

**What it costs.** One more step and action, a generator run over one document. The runtime's public include
directory now holds a generated directory beside the hand-written headers, and a reader of it has to name the
hand-written ones.

## Amendment (2026-11-16): every test tree is declared

Decided under the owner's standing rule (the most long-term correct structure, without asking), and
recorded here because each changes what a manifest is.

1. **A static datamodel tree is the import closure of its machines.** The Rust, Go, Kotlin and Python
   static datamodel trees (`tools/codegen/trees/<language>-static-datamodel.toml`) are one
   `generate --with-imports` per machine: the machines are every `datamodel="sce-static"` statechart of
   the fixture directory (and, for Go and Python, of `tests/integration`) that the backend does not
   refuse by name (`skip_unsupported`), and what each imports, to any depth, is the generator's walk
   (`sce_build::import_closure`), not a list. The hand lists of the retired scripts became roots only
   where no machine reaches a document: the test profile's templates, components and suites, the
   scenario's standard statechart, and four standard rules Rust holds to its compiler. A document a
   hybrid `<invoke>` declares in `sce:candidates` is no member of its own (`except`): it is generated
   as the child of the machine that starts it, in that machine's action, as the walk generates it.
   The trees now also hold the event schemas a machine imports directly, which the scripts left out;
   the closure is what a build of the design needs, and the first regeneration shows them.
2. **Swift lowers the model in part, so its static tree is a sweep, not a closure.** A machine is
   generated alone, since a unit it imports that Swift does not lower yet would take the machine out
   with it, and the units are swept for what they are (`each` over files, paths under `stdlib` and the
   fixture catalog, holding any of the kinds Swift writes as a file). The broadcast logs, bounded
   collections and queues are document sets compiled together (`set`). A Swift forge unit is placed
   at the root of the run (`forge_unit_dir`), beside the module that calls it, which a
   `--with-imports` run of the test profile needs.
3. **One mechanism for every integration tree.** The Swift and Python integration trees are declared
   (`swift-integration.toml`, `python-integration.toml`, `--children`), `generate-integration` is
   removed, and with it its `--script-engine` and the shell shim that carried the selection to the
   per-stem scripts. A script-engine variant is `materialize <tree> --script-engine <language>` only,
   judged per generation by the generator (`Language::supports_script_engine_target`);
   the w3c-kotlin gate writes its overlay from the Kotlin trees that way, and the producer loop that
   found trees by what scripts wrote, with `SCE_KOTLIN_GENERATED_ROOT`, is gone.
4. **A tree that is not committed says so** (`committed = false`): the Python trees are build outputs
   written by the lane that runs them. The bridge test skips them; the determinism test holds them.
5. **A manifest's vocabulary grew by what the scripts did and nothing more**: `paths` (members by
   path, below an optional `under`), `catalog` (the documents a fixture catalog lists), `containing`
   as any of several texts, `set` (documents one generation compiles together), and `except` read as
   a pattern, so a tree whose root is a wildcard leaves out what another tree owns beneath it. An index
   names the modules a materialization placed, not what a directory holds, so a file an older copy
   left is no module of the new tree.
6. **The generated diff is a script, and a lane of its own** (section 6). Each side of the diff is
   materialized by the generator of its own commit, since an action is keyed by its generator and
   the binary refuses a checkout it was not built from; a subcommand of one binary cannot be the
   generator of another commit, so `materialize --diff` became `scripts/generated_diff.sh <base>
   <head> [tree...]`, which builds the base's generator in a worktree and reuses the checkout's for a
   head the checkout holds. `generated-diff.yml` runs it for every change to `main`: a pull request
   against its base, a push from the head of the last run that published, so a replaced run's
   commits fall inside the next diff. It publishes the patches as an artifact and the summary as the
   run's summary, not as a comment, which a run for a fork has no right to write. It is a
   publication and reaches no verdict, so no gate mirrors it.
7. **The determinism check stays a test until the fleet cache exists** (section 5). What
   `generated-deterministic` would run on one machine, every declared tree materialized twice from
   empty caches into two paths and compared, is
   `a_declared_tree_reproduces_its_committed_tree::every_declared_tree_is_the_same_from_two_runs`,
   run by the workspace suite on every change. A gate that ran it again would be a second copy of
   one check; the gate's own content is the comparison across machines and against a fleet entry of
   the same key, and it lands with the fleet cache it reads.
8. **Landing 1 needs the generator in process first.** A build script cannot run `sce-codegen`:
   Cargo builds no binary of another package for a build script on a stable toolchain, and a nested
   `cargo build` from one contends for the lock of the build that runs it. The command
   implementations (`generate`, `generate-w3c`, `--with-imports`, `--children`) live in the binary
   (`sce-build/src/bin/sce_codegen.rs`), and `action::Generator` runs that binary as a process. So
   the commands move into the library first, behind one entry point a `Generator` calls in process
   with the same arguments and the same read set, and the binary becomes a thin parser over it; the
   test crate's `build.rs` then calls `action::materialize` as section 4 has it.
9. **The commands are the library's, and a build script runs as its own generator** (amends
   item 8, decided 2026-11-16 under the owner's standing rule). Every command of `sce-codegen`,
   its argument parser with them, is the module `sce_build::cli` (`sce-build/src/cli/mod.rs`,
   with the `cli` feature), and the binary is `sce_build::cli::main()` and nothing else. A
   generation still runs as a process, not as a call: an action is a command run in a working
   directory with a declared environment (REAPI's `Command`, section 2), and the generator reads
   its documents relative to that directory, takes its template tree and root from that
   environment, keeps its run state (the read set it lists, the output mode, the error format) for
   the life of the process and leaves through the exit statuses of `SCE_ERROR_CONTRACT.md`. A
   call in process would have to emulate each of them for every caller, and would let one
   generation's state reach the next. What the build script lacked was not the call but the
   program, and with the commands in the library it has one: it links `sce-build` with `cli` as a
   build-dependency and is the program each of its generations runs
   (`sce_build::action::build_script`), started as `sce-codegen` would be, and it knows it was so
   started by the first argument every run is given (`--reads`, `generation::READS_FLAG`), which
   Cargo never passes a build script. `sce-codegen materialize` already ran its own executable as
   the generator; a build script now does what it does. The arguments, the read set and the exit
   statuses are those of `sce-codegen`, since the same code reads them.
10. **A build script watches what decided its trees.** It names to Cargo each tree's manifest,
    every file a generation read (`generation::Produced::reads`), the nearest existing directory
    of each file a generation looked for and did not find, and each directory whose listing
    decided a tree's members (`tree::ExpandedTree::listed`: a pattern's directory before its
    first wildcard, a catalog), so that a fixture added to a set, or a template changed, reruns
    the build that compiles it. The checkout's root is never watched, since Cargo reads a watched
    directory whole and the build's own output is in it. The generator's own sources are watched
    by Cargo already: a change to them rebuilds the build-dependency and so the script.
11. **The trees land in `OUT_DIR/sce-trees` at the paths they have under the root**, so that a
    tree manifest declares one placement for every route, and the crate declares the modules from
    what was placed: `#[path]` cannot take `env!("OUT_DIR")`, so the build script writes the
    declarations (`#[path = "<absolute path>"] pub mod <name>;`) into `OUT_DIR`, and the crate
    `include!`s them where it declared the committed modules by hand (`src/lib.rs`'s
    `generated`, `src/integration/mod.rs`'s one module per directory, and `tests/w3c.rs`, the one
    target the 202 W3C tests become, a module each). A tree a build script materializes is
    `committed = false` and declares no `[[format]]`: its bytes are the generator's own (section
    2).

Item 8's first half is done (items 9 and 10: `sce_build::cli`, `sce_build::action::build_script`).

12. **Landing 1, the Rust test trees, is done as item 11 has it** (2026-11-16). `sce-rust-tests`
    and `sce-rust-scenarios` take `sce-build` with `cli` as a build-dependency and materialize
    their trees into `OUT_DIR/sce-trees`; the declarations are derived from what was placed
    (`Materialized::modules_in`, `write_module_declarations`), so the `rust-modrs-drift` gate,
    whose check they make true by construction, is retired with its registry entry. The scenario
    crate needs the generator too, so it declares Rust 1.87, `sce-build`'s, where it declared
    1.85: a build compiles its build-dependencies. The three manifests say `committed = false`
    and declare no `[[format]]`, the 1,376 committed files are deleted and ignored, and the
    `rust-tests` step and its action are gone. A W3C test is a module of the target `w3c`
    (`cargo test -p sce-rust-tests --test w3c test_144::`).
13. **A suite reads a tree the checkout does not hold where the generator under test writes it.**
    The tests that read the committed Rust trees (the `verify` sweeps, the sourcemap and marker
    sweeps, the static datamodel placement check, the default-emission comparison) read
    `sce-codegen materialize <tree> --into <dir> --replace`, run once per tree and test binary
    into Cargo's scratch directory (`sce-build/tests/common/materialized.rs`), through the
    machine's action cache, which answers only for the generator the binary was built from.
14. **A casefile names a file of such a tree as `<tree>:<path>`** (answer 7), resolved by
    `scripts/mutate` before anything reads the targets: in a cargo round, to the copy under
    `<OUT_DIR>/sce-trees/<path>` of every package of the selector's build that holds it (the
    copies the round compiles); for another runner, to `<path>` in the checkout, where
    `scripts/materialize.sh` and the lanes write a tree; under `--check`, to a materialization
    in the check's own scratch. A casefile that declared generated files only so a template
    mutation reached them through `mutation_regen` declares neither now: the build script reruns
    on the template, and again on its restore. A round runs a test binary whole, so a casefile
    on the target `w3c` runs every W3C case and needs the BasicHTTP server
    (`mutation_needs http-fixture`), not a filter the runner would not pass on.
15. **What reaches such a target in a change set** is what the tree is made of, since no change
    set holds the file: the tree's manifest, the generator outside its tests, the templates, the
    standard library, `Cargo.lock`, and any statechart or deploy file, since which documents a
    generation reads is known only by running it (`scripts/gates/mutation-rounds.sh`). Wider
    than the file, never narrower.

16. **Provenance is a record of the actions, written where the tree is** (2026-11-17, section 7).
    `materialize` reports each action it was made by (`materialize::ActionRecord`: a generation by
    its arguments or a format pass by its tool and directory, the action key, the REAPI Merkle root
    of what it read and of what it wrote) and the digest of every file a generation read.
    `sce_build::action::provenance` turns that into `generated-provenance.json`
    (`sce.generated-provenance/1`): the generator as a key names it (source digest, compiler,
    operating system, features, profile), and per tree its actions, its inputs, the files it
    holds and `output_tree`, the Merkle root of the files as written, taken from the disk after
    the format passes. Every digest is written `<sha256 hex>/<size>` and every root is a REAPI
    `Directory` digest, so a server computes the same values. One file holds the trees of one
    package, and is refused a tree of another generator: a package made by two is the release
    of no one commit. `sce-codegen materialize --provenance <file>` records a tree in a file
    beside the trees recorded before; a build script writes the file of its trees whole into
    `OUT_DIR/sce-trees`. Two generations that read one file with different bytes refuse the
    materialization (`MaterializeError::InputMoved`), since its provenance could name only one.
17. **A release is declared, and made from the commit it releases** (landing 6). The packages
    are `tools/codegen/release.toml` (a package is a directory and the trees whose every root
    lies under it, each tree in one package), read by `scripts/release.py` and nothing else.
    A tag `v<major>.<minor>.<patch>` that names a commit of `main` and the workspace's version
    starts `release.yml`, which builds the generator of that commit and runs the script: a
    worktree of the commit, each package's trees materialized into it with their provenance, a
    reproducible archive per package (sorted entries, no owner, dated at the commit, gzip
    undated), and the release commit, a child of the released commit that adds every package's
    directory, written with the pipeline's identity and dated at the commit so a second run of
    one release writes the same commit, tagged `release/v<version>` and `<dir>/v<version>` for
    each Go module whose path is this repository's (none today: the Go modules are named under
    paths of their own). The lane pushes those tags and publishes the archives and
    `release.json` as the tag's release; the release commit is never merged back. SwiftPM
    resolves a package by URL only from a repository whose root holds `Package.swift`, so a
    Swift consumer takes the release commit as a submodule and names the package by path, as
    it names a commit today; a Swift package registry (answer 4) is what would change that.
    `docs/SCE_CODEC_CONSUMER_MIGRATION.md` says this to the Mesh consumers before landing 7.
    The Cargo and Maven publications of section 7 are not made by this lane: `sce-rust-mesh`
    is `publish = false` and depends by path on crates no registry holds, so its publication
    is the publication of that whole chain, and each needs a registry account the repository
    does not have.
18. **The fleet's client is SCE's and optional; the comparison is the gate** (section 5). With
    the `remote-cache` feature, `action::store::RemoteStore` is a `ContentStore` over a site's
    REAPI instance (`SCE_FLEET_CACHE`, `SCE_FLEET_INSTANCE`): `FindMissingBlobs`, the batch
    reads and writes, `ByteStream` for a blob above 3 MiB, `GetActionResult` and
    `UpdateActionResult`, through `tonic::client::Grpc` with the method paths of the protos and
    the messages of `action::reapi`, so no protoc and no generated stubs. A default build links
    no network crate. It is opened read only, and a write to it is refused before it reaches
    the server: a workstation reads the fleet, and only the site's build machines and the
    integrator write (answer 3). `action::determinism::compare` holds one result against the
    fleet's result for the same key (the files, their bytes and modes, the exit code), and
    `sce-codegen fleet-compare <tree>... --generator <path>` runs every action of the trees
    from an empty cache with the generator as keys name it (default features and `cli`; the
    comparer carries `remote-cache` besides, which no key names) and exits 1 on an entry that
    differs. `scripts/gates/generated-deterministic.sh` is that command over every declared
    tree, registered with no workflow (no hosted runner reaches a site). Until
    `SCE_FLEET_CACHE` names an instance it has nothing to judge, so no plan holds it and each
    plan says so (`nothing_to_judge_without` of its registry entry). Until 2026-12-24 every
    landing planned it with the memory of a generator build, and it ended 0 having skipped.

Still owed: the fleet cache itself, which is bx's (RFC 0049 section 4.11); with it, the
`generated-deterministic` gate runs where a site is reachable, `regen-reproduces` retires
(landing 8), and `materialize` can read through the fleet behind its local store. The Mesh
libraries (landing 7) follow the release pipeline. The publication of the Rust crates and the
Kotlin module to a registry, and of a prebuilt `sce-codegen` per platform (Consequences), waits on
an owner's registry accounts and on publishing the Rust runtime chain the Mesh crate depends on.

## Amendment (2026-11-29): a generator serving a checkout that is not its own

**The defect.** Section 7 and answer 6 promise that a consumer that pins SCE by a commit builds the generated part of
its Rust crate in its build script, with `sce-build` as a build-dependency. That route did not work. A crate outside
this repository that took `sce-build` (feature `cli`) as a git build-dependency, declared its trees in its own
`tools/codegen/trees/<tree>.toml` and called `sce_build::action::build_script::serve_generator_runs()` and then
`materialize_trees(&["<tree>"])` stopped at `cannot read witness member <checkout>/sce-build/Cargo.toml`. The action
layer took the checkout it generates for to be the generator's own source tree:

- the generator was named by the digest of the checkout's witness (`GeneratorIdentity::of_checkout`), and compared
  with the digest the binary carries, so a checkout without the witness could not name its generator at all;
- every run was given `SCE_TEMPLATE_DIR=tools/codegen/templates` and `SCE_WORKSPACE_ROOT=.`, relative to a checkout
  that holds no templates, and a run that reads outside its checkout is refused (`GenerationError::ReadOutside`);
- the forge schema was found by searching for an SCE tree from where the run starts
  (`xsd_validator::find_schema_path`), so a consumer's run either skipped validation or read a tree its key does not
  name;
- `sce-codegen materialize` and `fleet-compare` found their checkout by its template tree.

**Decision.** A generator is named by the generator that runs, and its run-time files belong to the generator unless
the checkout is the generator's own source tree. That is how a hermetic build names a tool: REAPI and Bazel name a
tool by the digest of the tool and its runfiles, and Nix names a builder by its own hash, never by the tree it is
asked about.

1. **One constructor decides from the checkout.** `Generator::for_checkout` (through `GeneratorIdentity::of_checkout`)
   is the one way the action layer makes the generator of a checkout: the build script's `materialize_trees`,
   `sce-codegen materialize` and `fleet-compare` call it, and none of them decides on its own.
   - **Self-hosted**: the checkout holds the generator's sources (`generator_witness::holds_generator_sources`: its
     `sce-build/Cargo.toml` or `sce-build/build.rs` is there; one that holds them and whose witness cannot be read
     is refused for the member it lacks). Nothing changes: the generator is named by the digest of the checkout's
     witness, a binary built from other sources is refused (`StaleGenerator`), and its runs read the templates from
     the checkout as inputs of each generation. The new platform property `sce.generator.run-time` says so with the
     fixed value `input-root`.
   - **Serving**: any other checkout. The generator is named by the source digest it carries
     (`GENERATOR_SOURCE_DIGEST`), and one that carries none (`unavailable`: a build that could not read its source
     closure) is refused (`IdentityError::Unwitnessed`), since every such build would share one key. Its run-time
     files, the template tree and the schemas a run reads (`generator_witness::RUN_TIME_TREE`, `RUN_TIME_SCHEMAS`),
     are the copies compiled into it, named by the digest `build.rs` takes of what it embeds
     (`generator_witness::run_time_digest_hex`, carried as `GENERATOR_RUN_TIME_DIGEST`): the value of
     `sce.generator.run-time`, and `generator.run_time` of `generated-provenance.json`. `build.rs` watches each
     template and schema, so the value describes the copies the binary holds.
2. **A serving run reads the copies compiled in, never the disk.** It is given `SCE_RUN_TIME_FILES=compiled-in` in
   place of `SCE_TEMPLATE_DIR`, and `SCE_WORKSPACE_ROOT=.` as before, which a serving checkout satisfies: nothing a
   generation runs asks that root for templates. `sce_build::run_time_files` holds the one decision, read once per
   run, and every read of the template tree goes through it: `generator::template_scope` (what `load_templates`
   registers and what a depfile names; a compiled-in template is no prerequisite, the program is), the forge
   templates (`template_registry::scope_of`, the one compiled-in scope the WASM build, the forge loader and the
   statechart loader share), the mesh templates, and the conformance fragments. The compiled-in tree is addressed by
   the path it has in the generator's sources, so a template directory is spelled one way whichever copy a run
   reads, and which copy it is read from is the run's, never the path's. A run told to read the copies and also
   given `SCE_TEMPLATE_DIR` or `SCE_SCHEMAS_DIR` is refused rather than given either. The schemas are compiled in
   too. libxml2 resolves an `xs:import` against the location of the importing schema, and a schema parsed from memory
   has none, so the forge schema would look for its extension schema in the working directory, the consumer's
   checkout. So the compiled-in schemas are placed, whole and once, in a directory of the system's temporary
   directory named by the run-time digest that is taken only when it holds exactly those bytes, and libxml2 reads
   them there (`run_time_files::compiled_in_schema_root`), the shape the formatter's default style already has.
3. **Every read of the SCE tree a generation can make.** `document_files_pass_through_confine.rs` lists every place
   the generator opens a file of its own installation (`Why::Installation`). A generation reaches the template base
   (`locate_template_base`), the template loader, the mesh templates, the conformance fragments and the forge
   schema, and each is routed through `run_time_files`. A consumer's generation cannot reach the others: the witness
   walk is read by `verify-generator` and by a self-hosted identity; `find_project_root` serves `generate-w3c`, a
   command over this repository's own W3C suite; `locate_workspace_root` serves `verify-generator`, `materialize`
   and `fleet-compare`, which are no generations (and the last two now find their checkout by
   `tools/codegen/trees`); the formatter and the toolchain are tools outside the SCE tree, which a key names by
   their version; the standard library and the kind examples were compiled in and witnessed already.

**Alternatives rejected.**

- *A path to the generator's tree in the run's environment* (the SCE checkout Cargo fetched, named by
  `SCE_TEMPLATE_DIR` or a search from the build script's package): it names a location. A key that names it splits
  the cache by machine and by Cargo's checkout directory, and a key that does not is silent about bytes the run
  read.
- *Copying the templates and schemas into the consumer's checkout before the runs*: it writes into a tree the
  generator does not own, leaves files there for the consumer's version control to see, and makes every action read
  copies that look like the consumer's own inputs.

**What a consumer does.** Nothing new: the route of section 7 and the migration guide is the route that now works.
The build script calls `serve_generator_runs()` first and `materialize_trees(&["<tree>"])` over its own
`tools/codegen/trees`, and `sce-codegen materialize <tree> --into <dir>` works from the same checkout. A
`generated-provenance.json` written there names the generator by `generator.source` and its compiled-in files by
`generator.run_time`.

Still owed: a self-hosted run reads the forge schemas from the checkout without naming them as inputs, as it did
before this amendment; an edit to a schema there reaches no key until the generator is rebuilt from it. Held by
`a_checkout_without_the_generators_sources_is_served_by_the_linked_generator`, the unit tests of
`action::identity`, `action::generation` and `run_time_files`, and
`generator_witness::tests::the_run_time_digest_names_the_templates_and_schemas_a_run_reads`.

## Amendment (2026-12-16): the landing queue derives what is still committed

Until every tree is a build output, the trees still committed are derived by the landing queue, not by the author.
`bx.toml` `[land] derive` names every action that writes a tree, and the integrator runs on each candidate the actions
whose inputs or outputs it changes (bx RFC 0024, sections 4.5 and 4.5d), then commits what they changed. A branch is
submitted with its authored change alone. Measured the same day: one regeneration before landing took 1 h 46 min on a
stack, and a one-header fix waited 66 minutes for all 28 actions. A generated file stops being a conflict between two
items, since the integrator writes it again on the candidate, which was the cost section "What was measured" names
first. What this amendment does not change: a generator change still reaches nearly every action, since each reads
`sce-build/**`; `cache = true` per action, once `bx-fleet action learn` agrees with its inputs, makes an untouched
action free, and committing no tree at all remains this ADR's decision.

The derive leaves out the one action that is a check. `capture-cbor-pin` (ADR 0101, Landing order step 0) builds the
seven backends' CBOR drivers and holds every case `tests/forge/cbor_pin/captured.json` pins; it rewrites no pinned
case and writes the file only for a case `cases.json` gains, which is an author's act. In the derive it was 14 and 32
minutes of 68 and 78 minute derives measured the same day, on every candidate whose change reached its inputs, to
commit nothing. A check belongs to verification, not to the step that gates every landing: the gate `cbor-pin` runs
the same script and fails when the run fails or changes the pin, and `.github/workflows/cbor-pin.yml` runs it after
landing on every push to main that changes an input of the action (`ci_only`, as a check of that cost is). The author
who adds a case runs `bx --action capture-cbor-pin` and commits the pin it writes. The registry's `CHECK_ACTIONS`
holds the pairing: the action stays out of `derive`, the gate's script runs it, and the lane starts on every input it
declares.

## Amendment (2026-12-16): the Swift test trees are written by a SwiftPM build tool plugin

Landing 4 is taken whole, and not by the pre-step first. The four trees the Swift test package compiles
(`swift-statecharts`, `swift-static-datamodel`, `swift-ecmascript`, `swift-integration`) are no longer committed: the
package's build tool plugin `MaterializeTree` (`backends/swift/tests/Plugins/MaterializeTree`) writes each at the
start of every build, as `build.rs` writes the Rust trees (landing 1). Measured the same day: `regen-swift-tests` took
18 and 27 minutes of a 68 to 78 minute landing derive, for 1148 committed files.

- **Why a plugin and not the lane's pre-step.** A pre-step is a command each caller has to remember: a person running
  `swift test` in the package, a mutation round, a gate. SwiftPM runs a build tool plugin's commands on every build of
  every target that applies it, so no build compiles a tree its generator did not write for this checkout, which is
  the property section 4 asks of each language's mechanism. The pre-step was the fallback for a missing
  `sce-codegen` binary target; the plugin does not need one, since a prebuild command may run any executable that
  exists before the build starts, and the generator is built by Cargo before any lane reaches SwiftPM.
- **Why a prebuild command and not a build command.** A build command declares its outputs before it runs, and a
  tree's files are known only by expanding it: its sweeps over the fixtures, the standard library and the conformance
  catalog, less each document the generator refuses by name. A prebuild command declares a directory, and SwiftPM
  compiles the Swift files the command leaves in it. It runs on every build; an action whose inputs did not move is
  answered by the action cache without running the generator, so an unchanged tree costs one key computation per
  action.
- **The generator.** The plugin runs the `sce-codegen` that `SCE_CODEGEN` names, which `scripts/test_swift_backend.sh`
  and the Swift mutation runner set to what `scripts/lib/sce_codegen.sh` resolves for the checkout, else
  `target/debug/sce-codegen` of the checkout, and fails naming the Cargo command to build it otherwise.
  `materialize` refuses a generator built from other sources than the checkout's, so a stale one stops the build
  instead of writing another commit's tree. The templates are read from the checkout at run time and are inputs of the
  actions that render them, so a template change reaches the next build with no regeneration declared: the Swift
  mutation casefiles no longer name the generated files as targets or carry a `mutation_regen`, and
  `mutation_check_template_bridge` no longer asks one of a Swift round.
- **The cache.** On Linux the command reads the machine's action cache (`SCE_ACTION_CACHE`, `XDG_CACHE_HOME`, `HOME`,
  forwarded by the plugin). On macOS SwiftPM runs the command in a sandbox that writes only the plugin's work
  directory, so the cache is a directory of it there.
- **Where the roots are.** Each manifest's roots moved to `backends/swift/tests/Generated/<the target's directory>`
  and say `committed = false`. A target compiles every Swift file under its own directory, so a root left there would
  make the copy `scripts/materialize.sh <tree>` writes into the checkout a second definition of every type beside the
  plugin's. Under `Generated/` the copy is compiled by nothing, and git ignores it. Each target that held only
  generated files keeps one hand-written file that says so, since SwiftPM refuses a target with no sources of its own.
- **What else moved.** The numerical conformance harness finds the oracle by walking up from its own file to the
  directory that holds `tests/forge/conformance/numerical_reference.json`, since its depth below the checkout is the
  build's and no longer a constant. `forge-swift` reads the count of the suite it holds the run to out of a scratch
  materialization of `swift-static-datamodel`, which the cache answers. The `swift-tests` step, the action
  `regen-swift-tests` and its place in `[land] derive` are gone, and
  `a_regeneration_removes_what_it_no_longer_writes` holds that no regeneration writes into the package, that the
  package commits no generated file, and that the plugin's table of targets and trees and the four manifests agree.
- **How it is verified.** `scripts/gate swift-backend` (its `tests` part) and `scripts/gate forge-swift` build and run
  the package in the swift image (ADR 0145) on a Linux machine with a rootless Docker; nothing else compiles the
  plugin.

*Rollback*: revert, which restores the committed trees, the step and the action.

## Amendment (2026-12-17): a cached action's outputs name only what its generator writes

bx restores a cached action's result by replacing every file its `outputs` cover and removing each one the run did not
write (bx RFC 0003, `--isolate`). Three actions wrote into directories that also hold files written by hand and stayed
uncached for it: `regen-kotlin-tests` (`package-info.kt`), `regen-go-integration` (122 `*_test.go` and `doc.go`)
and `regen-python-integration` (the tests, the `__init__.py` markers and two helper modules).

- **An output is a manifest's `place` and `keep`.** Each output of the three is a `place` of its trees joined to a
  `keep` pattern of that generation (`*/*_sm.go`, `*/*_transition_function/*.go`, `static_datamodel/*/*.go`,
  `*/*Sm.kt`, ...), so it matches what `materialize` writes and no file beside it. All three now say `cache = true`.
- **The Python static datamodel has a directory of its own.** It is one package whose modules are named after their
  documents, and it shared its directory with `__init__.py` and the `test_*.py` that import it: no pattern tells the
  two apart. Its generations are placed in `static_datamodel/generated`, a namespace package that holds the generated
  modules alone, and the tests import `integration.static_datamodel.generated.<module>`. The tree's root stays the
  directory, so `materialize --replace` removes a module the earlier layout left beside the tests.
- **What holds it.** `a_regeneration_removes_what_it_no_longer_writes`: `no_cached_action_covers_a_file_written_by_hand`
  judges every committed file under an output of a cached action that meets a tree, generated by its first line or an
  `[[index]]` rule's file, and `every_generated_file_of_a_step_is_an_output_of_its_action` still holds each generated
  file inside its step's outputs.

*Rollback*: revert, which takes `cache = true` off the three actions with their outputs and puts the Python modules back
beside the tests.

## Amendment (2026-12-17): the Kotlin and Go test trees are build outputs

Landings 2 and 3 are taken. The trees of the Kotlin test modules (`kotlin-w3c`, `kotlin-integration`,
`kotlin-static-datamodel`, `kotlin-method-size`) and of the Go test module and forge runtime (`go-integration`,
`go-static-datamodel`, `go-round-trip`) are no longer committed: 1263 Kotlin files, 611 Go integration files and the
five round-trip packages. Their regen actions (`regen-kotlin-tests`, `regen-kotlin-method-size`,
`regen-go-integration`, `regen-go-round-trip`), their steps and their places in `[land] derive` are gone; each tree's
manifest says `committed = false`, and git ignores what it writes.

- **Kotlin: each module's build writes its trees in place.** A module names its trees (`extra["sceTrees"]`) and applies
  `gradle/sce-generated-trees.gradle.kts`, which registers one task per tree that runs `sce-codegen materialize <tree>
  --into <checkout> --replace` before the module compiles. This departs from the table of section 4, which asks for a
  `@CacheableTask` writing into `build/generated/sce/<tree>`, for two reasons. A tree's inputs are known only by
  expanding its manifest (its sweeps over the fixtures, less what the generator refuses by name), so they cannot be
  declared to Gradle before the run; the action cache keys each generation by what it reads instead, as the Swift
  plugin's prebuild command does. And the trees are placed where their manifests place them, inside the modules'
  source directories, so every reader that names a generated file by its path (the drift tests, the mutation
  casefiles, the layout document) names one file whichever way the tree was written. The tasks write nothing in a run
  given `-Psce.generated.overlay` (the overlay of another script-engine language) or `-Psce.trees.materialize=false`.
- **Go: `go generate` runs a script beside the package.** `backends/go/tests/integration/doc.go` and
  `backends/go/forge-runtime/round_trip/doc.go` carry `//go:generate ./generate.sh`, and each `generate.sh`
  materializes the package's trees with `--replace`, which leaves the tests written by hand beside the machines where
  they are. The gates `w3c-go` and `forge-go` run the script before `go test`, as the Go row of section 4 and the
  conformance harness of the forge runtime already did. Git ignores the machines (`*/*_sm.go`), the packages of a
  transition function and the static datamodel's packages, and no file the packages commit.
- **Mutation rounds.** A casefile names a generated file as `<tree>:<path>`, and a set of them as a pattern over the
  tree (`mutation_targets_glob '<tree>:<pattern>'`), which the round expands once it has written the tree. A Gradle
  round lets its first invocation write the trees and passes `-Psce.trees.materialize=false` to every later one
  (`MUTATION_GRADLE_TREES_WRITTEN`), so a case that edits a generated file, or a regeneration it declares, is compiled
  as the case left it. A Go round runs the module's `go:generate` scripts once before it compiles, and a case that
  mutates a template carries its own `mutation_regen`.
- **The floors.** Tests that held a scan to a count of committed generated files are held to what stays instead: the
  scans of every committed generated file are held to the bootstrap tree `runtime-rust` (amendment of 2026-11-17), and
  the scan of a step's trees to every committed file carrying the banner in them, since the counts fall as each tree
  leaves. The drift tests verify each tree on its materialization (`common::materialized`).
- **What holds it.** `a_regeneration_removes_what_it_no_longer_writes`: the Kotlin modules and the Go packages commit
  no generated file, no regeneration writes into them, and every tree with a root in one is a tree its build or its
  script writes, `committed = false`, with its machines ignored by git.
- **What remains.** The trees still committed are the engine runtimes' (`runtime-*`, `link-runtime`,
  `seam-conformance`), the Mesh libraries', the specs machines' and the formal models, which landings 5 and 7 take
  through a build script or a release; `runtime-rust` stays as the generator's bootstrap.

*Rollback*: revert, which restores the committed trees, the steps and the actions.

## Amendment (2026-12-17): the landing queue derives no test oracle

`regen-forge-goldens` leaves `[land] derive`. The goldens of `tests/forge/expected` stay committed as section 8 decides:
they are the oracles `forge_conformance` judges the generator by, and a change to one is a deliberate act, reviewed as
such. A queue that writes them on the candidate makes that act nobody's: a generator change lands with goldens no
review read, and the test that should have failed on the author's machine compares the generator with its own output.
The textbook golden test has the oracle change in the same commit as the code that moves it, and the test fail on
every oracle the code no longer writes; that is what this restores. Measured on 2026-12-16, the step took 374 seconds of
every landing whose change reached the generator.

- **How an author writes them.** `UPDATE_GOLDEN=1 cargo test -p sce-build --features cli --test forge_conformance`
  writes every golden a test reads; on a build machine `bx --action regen-forge-goldens` runs the same test through
  the step of `scripts/regen_all_committed_trees.sh` and brings back what it writes. The author reads the diff of
  `tests/forge/expected/` and commits it with the change. A mismatch names this in its failure message.
- **What stays.** The action stays declared, so that the goldens have a way to be written on a build machine, and
  `regen-reproduces` still runs the step. Unlike `capture-cbor-pin` it is not a check paired with a gate: the check is
  `forge_conformance` itself, which the workspace tests run on every change that reaches it.
- **What holds it.** `a_regeneration_removes_what_it_no_longer_writes`: `the_landing_queue_derives_no_test_oracle`
  refuses a `[land] derive` that names an action with an output in the goldens, and a bx.toml in which no action writes
  them.
- **Why the embed manifest stays derived.** `embed/MANIFEST.json` is an oracle by section 8 too, the API dump of the
  public C++ headers, and by the same reasoning its author would write it. It stays in the derive for now: only clang-19
  through `bx --action regen-embed-manifest` writes it, an action a change's author cannot always run, so taking it out
  would send every public header change through whoever can; it costs about two minutes of a derive. The tree
  `runtime-cpp` it writes first stays committed with it: it is one header, the manifest reads it whether it is
  committed or not, and the embed package carries it to a consumer (landing 7). Revisited with ADR 0237 step (b), where
  the manifest becomes a Bazel action an author runs like any other.

*Rollback*: revert, which puts the action back into the derive.

## Amendment (2026-12-17): the landing queue derives only what is committed

`regen-go-w3c`, `regen-python-w3c` and `regen-python-integration` leave `[land] derive`. Their trees are ignored by
git (section 8, "gitignored already"), and the lanes that compile them write them for themselves, so on a candidate
they wrote files the integrator then had nothing to commit for, on every landing their inputs reached, which is every
generator change. They stay declared, with their steps, as a refresh of a checkout's own copies.
`a_regeneration_removes_what_it_no_longer_writes`: `the_landing_queue_derives_only_what_is_committed` holds that every
action the derive names has an output under some tracked file, so a tree that becomes a build output takes its action
out of the derive in the same change.

*Rollback*: revert.

## Amendment (2026-12-17): the landing queue compiles the generator once

Fifteen of the actions of `[land] derive` become one. Measured on landing item 920 the same day: the derive took 4319 s
of wall time for 2676 s of work over 16 actions. Ten of the actions compiled the same `sce-codegen` first, 2m49s to
3m59s each, about 31 minutes in all, because each landed in a slot that held no generator; where the generator was built
already the same kind of action took 4.7 to 16 s (`regen-runtime-go` 6.3, `-python` 5.0, `-swift` 4.9,
`regen-link-runtime` 4.7, `regen-mesh-kotlin` 16.2). All of them were called by the same cause, since each reads the
generator's sources. The split of 2026-11-07 bought parallel runs of work that takes seconds, and paid for each with a
compile that takes minutes.

- **The decision.** The steps whose work is "have the generator, then write a tree with it" are run by one action,
  `regen-trees`: the engine trees (`runtime-kotlin`, `-go`, `-python`, `-swift`, `-c`, `-rust`), `link-runtime`,
  `seam-conformance`, the five Mesh trees, `specs` and `formal-models`. Its run is
  `scripts/regen_all_committed_trees.sh` given their names, which resolves the generator once a run; its inputs and its
  outputs are the unions of theirs. The steps stay apart in the script, each owning its trees, and the run line is the
  one list of which steps share an action.
- **`runtime-rust` runs last.** It writes the tree the generator is compiled from, and `materialize` refuses a generator
  built from other sources than the checkout's, so a step after it would stop, or compile the generator again, on every
  landing that moves that tree. Last, every step runs on the generator the checkout came with, as each did in an action
  of its own. The script also resolves the generator again after that step, so a run in any other order is right and
  only slower; before, a run of every step whose `runtime-rust` tree moved stopped at the next step.
- **What stays apart.** `regen-embed-manifest` runs the generator too. It reads C++ sources and headers no other step
  reads, so joined, an edit of one `.cpp` would run every step; it reads a file it writes (`embed/MANIFEST.json`), which
  no step of a shared action may; and its clang pass over every public header takes about two minutes, which
  `regen-mesh-https-corpora` would wait for and now does not. Its second compile runs beside the first on another
  machine. `regen-mesh-https-corpora` runs no generator and reads what `mesh-rust` and `runtime-rust` write, so it
  depends on `regen-trees`. `conformance-cases` runs no generator. The forge goldens and the trees git ignores are
  derived by no landing and keep their actions.
- **What it costs.** A landing that changes one step's own document alone runs the others' seconds beside the compile it
  waited for already. The name of the step `formal-models` is also a gate's, so the tools whose `needed_by` names the
  gate (TLC, Apalache, the JDK, Storm, cosign) are required of `regen-trees`, as they were of `regen-formal-models`.
- **When it splits again.** The steps share one prerequisite that bx cannot hand from one action of a set to another.
  When bx runs a product action (its RFC 0105) inside a set of actions, or ADR 0237 makes the generator a Bazel target,
  each step takes the generator as an input and the table splits, with the script unchanged.
- **What holds it.** The registry's self-test, case `the-derive-compiles-the-generator-once`: a second action of
  `[land] derive` that runs the generator is refused unless `DERIVE_APART` of `tools/git-hooks/gate_registry.py` says
  why it stays apart, and an entry there that excuses nothing is refused too. Without it the cost comes back unseen, since
  each tree still comes out right. `a_regeneration_removes_what_it_no_longer_writes` reads the steps of an action from
  its run line and holds the joined one to what the separate ones were held to: every generated file of a step's trees
  is an output, each output is exactly one step's, no two outputs can be one path, none can be an input, and `runtime-rust`
  is the last step of its action. A shard of `regen-reproduces` that runs some of the steps takes their outputs alone
  (`regen_outputs` of `scripts/lib/workspace_shards.py`).

Not measured when this was written: the derive with the joined action.

*Rollback*: revert, which gives each step its action back.

## Amendment (2026-12-17): the cases and the corpora are oracles too

`conformance-cases` and `regen-mesh-https-corpora` leave `[land] derive`, as `regen-forge-goldens` did and for the
same reason: what each writes is a statement a test judges code by, and section 8 gives such a file to its author.

- **The conformance cases.** `tests/forge/conformance/numerical_reference.json`, `graph_cases.json`,
  `view_cases.json` and `view_page_cases.json` are what independent Python models answer, and every backend is held to
  them. They are not the generator's output at all: the model is the second reading of the specification the backends
  are compared with, so a case that moves says that the specification was read differently, which is the change a
  review exists for. A run takes longer than an hour on a workstation, so it was also the longest action a landing
  could be made to wait for. The author runs `python3 tests/forge/conformance/gen_cases.py`, or `bx --action
  conformance-cases`, and the gate `forge-python` holds the committed files to the models with `--check`.
- **The HTTPS corpora.** `tests/mesh_corpora/https_client_core_corpus.json` and `https_fresh_step_corpus.json` record
  what the Rust core does, and the C++ core is held to them (ADR 0181, D6 and D7). A queue that writes them makes a
  regression of the Rust core the new expectation of both. The author runs the core's own tests with
  `UPDATE_GOLDEN=1`, or `bx --action regen-mesh-https-corpora`; the same tests without it fail on a corpus the core no
  longer writes, and say so.
- **What holds it.** `the_landing_queue_derives_no_test_oracle` reads every oracle an action writes: each is written by
  a declared action and by none the derive names.

*Rollback*: revert, which puts both actions back into the derive.

## Amendment (2026-12-17): the Mesh libraries' trees are build outputs

Landing 7 is begun, after the release pipeline of landing 6 that carries these trees to a consumer without the
generator. Measured as steps of their own on 2026-11-23, the Mesh trees were the longest of the derive after the
goldens: `mesh-swift-wss` 204 s, `mesh-swift` 194 s, `mesh-rust` 133 s, `mesh-kotlin` 81 s, `mesh-cpp` 72 s.

- **A library is written where it is compiled, and a release carries it there.** The tree of a library package keeps
  its place among the package's sources, and git ignores it. A checkout of a commit holds it once the build or the
  consumer has written it (`scripts/materialize.sh <tree>`, or `sce-codegen materialize <tree> --into <checkout>`); a
  release archive and a release commit hold it already (`tools/codegen/release.toml`), at the same paths, with its
  provenance. One place for both means one package definition, whichever way a consumer takes the library.
- **Swift: no build tool plugin in a library.** The Swift row of section 4 asks for a plugin, and the test package has
  one (amendment of 2026-12-16). A plugin of a library runs in every consumer's build: it would ask each for the
  generator, where section 7 promises that a release needs none, and Xcode asks each to trust it. So the trees
  `mesh-swift` and `mesh-swift-wss` are written before the packages are built: by `scripts/test_swift_backend.sh` in
  the lane, which already wrote them first, and by a consumer of a commit as `docs/SCE_CODEC_CONSUMER_MIGRATION.md`
  told it before this landing. The packages' own `generate.sh` scripts, a second spelling of the manifests, are gone.
- **Rust: the crate's build script, as question 6 decided.** `sce-rust-mesh` takes `sce-build` with `cli` as a
  build-dependency and writes the tree `mesh-rust` into `OUT_DIR` (`backends/rust/mesh/build.rs`), so no lane and no
  consumer of a commit writes anything first. The crate, and the relay and trust crates that depend on it, now need the
  generator's Rust, 1.88, where they declared 1.87. The tree's index files are gone from its manifest: the crate
  declares the modules of what the build placed and would read none. A release commit builds the crate the same way,
  from the documents beside it; the files a release carries for it are what a registry publication will compile once the
  crates the Mesh crate depends on are published (item 17). An edited standard document reaches the crate by its build,
  so the two mutation casefiles of the causal rules declare no regeneration, and `regen-mesh-https-corpora`, which
  compiles the crate, reads what the generator compiles in.
- **Kotlin: the module's build, with the script of the test modules.** `backends/kotlin/mesh` names the tree
  `mesh-kotlin` and applies `gradle/sce-generated-trees.gradle.kts`, which writes it into the module's sources before
  each task that reads them. The script held its writes for every module of a run given `-Psce.generated.overlay`; it
  now holds them only for a module the overlay carries a part for, since a library has no part in one. It also holds
  them for a module that carries `generated-provenance.json`: that is a release's module, which compiles the trees it
  came with and needs no generator (section 7).
- **C++: the library's CMake file.** `sce/CMakeLists.txt` declares one `sce_codegen_generation` per document into its
  build tree. The documents are the manifest's, read from it, so the build and the tree a release carries cannot hold
  different sets. Reason 2 of "Context", a C++ consumer without a Rust toolchain, no longer speaks for a committed
  copy: a configure of this repository already refuses without `sce-codegen`, and the embed package holds no Mesh
  source. A released `sce` holds `generated-provenance.json`, and compiles the headers it came with.
- **What holds it.** `a_tree_that_is_not_committed_is_in_no_commit` reads every manifest that says `committed = false`:
  no file the generator wrote is tracked under its roots, and git ignores what each of its generations and index rules
  writes. It names no tree, so each tree that leaves the repository next is held by it. The drift tests read the trees
  where their actions write them (`b9_drift_detection`).

*Rollback*: revert, which restores the committed trees, the steps, the actions and their places in the derive.

## Amendment (2026-12-17): the specs machines are written by the crate's build script

Landing 5. The tree `specs`, the two machines `sce-specs` judges a generation request and an import proposal by, is
written into `OUT_DIR` by `sce-specs/build.rs`, as the Rust test trees are by theirs (landing 1), and each record's
module includes the declaration of its own machine. Its step cost a landing 73 seconds (2026-11-23), and its action ran
whenever the generator moved. The crate already needed a newer Rust than the generator (1.89), so no declaration
moves. An application that links the crate by a commit compiles the generator for its host.

*Rollback*: revert.

## Amendment (2026-12-17): what the landing queue still derives, and what moves each

With the Mesh libraries and the specs machines out, `[land] derive` names two actions: `regen-trees`, which runs nine
steps (the amendment "the landing queue compiles the generator once"), and `regen-embed-manifest`. Section 8 is
unchanged: the engine runtimes' trees leave. This records why they do not leave with the Mesh libraries, and what has to
come first, so that the next landing starts from the condition and not from the list. The measured cost of what is left
is `regen-embed-manifest`, 122 seconds, and one second or less for each runtime; `link-runtime`, `seam-conformance` and
`formal-models` have no measurement of their own (`REGEN_SECONDS` of `scripts/lib/workspace_shards.py`). Beside that a
landing pays the generator's compile, once for the nine steps, whether they are nine or one.

| Step | Why it is still derived | What moves it |
|---|---|---|
| `runtime-rust` | The generator compiles it: its bootstrap (amendment of 2026-11-17). It stays committed for good. | Nothing. |
| `runtime-kotlin`, `-go`, `-python`, `-swift`, `-c` | An engine runtime is what every generated machine of its language is built on, so a consumer that takes no Mesh library takes it. No package of `tools/codegen/release.toml` carries one: section 7 has a tree leave a commit once a release carries it. | A release package for each runtime, then the language's hook of section 4. |
| `runtime-c`, besides | The Bazel trial compares its action's output with the committed bytes (`//:runtime_c_is_the_committed_tree`, ADR 0237). | The step of ADR 0237 that takes the C11 build over. |
| `link-runtime` | The same as an engine runtime: a library a generated link is built on, which firmware compiles with Rust 1.85. A build script would ask it for the generator and for Rust 1.88. | A release package, as above. |
| `seam-conformance` | The interfaces `docs/formal/seams.json` names for the proofs of the bodies. The provers compile the crate and read the C11 header where the manifest names them, so a build script would put the generator into what Kani builds. | `sce-codegen formal seams` writing the interface it proves against. |
| `formal-models` | Modules of `docs/formal` that the hand-written modules and configurations beside them name, and that `docs/formal/models.json` names for the model checkers. The queue writes one only where no check changes with it (amendment of 2026-12-25). | `sce-codegen formal models` writing the module it judges. |
| `embed-manifest`, an action of its own | The amendment "the landing queue derives no test oracle" says. | ADR 0237, step (b). |

The tests decide the order as much as the packages do. The suites of `sce-build` read the runtimes where they lie:
`backends/c/runtime` is named in 73 of their files, and the Kotlin, Go and Python runtimes in about thirty to
forty-five each. Every lane of a language builds its runtime first. A reader that compiles against a runtime has to
write its tree before, or it fails on a missing file that has nothing to do with what it tests. That is the larger part
of the work, and it buys a landing a second or less for each tree.

## Amendment (2026-12-24): the embed manifest is scanned for only when something a scan reads has moved

In landing 1023 the action `regen-embed-manifest` took 695 s: 468 s building the generator, 6 s writing the C++
engines' standard engine tree, and 221 s having clang parse 225 public headers, four at a time, to write a manifest
that differed in nothing. Every candidate that reaches the generator pays the scan, since the generator writes one of
those headers, and most leave that header as it was. This amendment is about the 221 s.

- **The decision.** After the generator has written the tree, the step asks whether a scan would read anything the
  committed manifest was not made from, and where it would not, keeps the committed manifest and its stamp and prints
  why. The stamp, `embed/MANIFEST.inputs`, records what makes that answer sound: beside each header and tool by its
  content and each dependency by its archive, the manifest those gave, and for each clang that gave it a digest of all
  that clang read. `docs/EMBED_MANIFEST.md`, "Regenerating", has the lines.
- **What the stamp left out.** It named the headers and the tools, and not the clang, the directories it searches or
  the system headers it opens, so a comparison of it alone would have kept a manifest this machine's compiler does not
  write. It did not name the headers of the C runtime's engine either, which the package carries for ADR 0224 and 0242:
  `package_embed.sh` copied them by commands of its own, beside the list the stamp is made from, and `bx.toml` did
  not name them, so an edit of one moved neither the action nor the gate. `scripts/embed_manifest.py` now copies the
  package's headers itself, and a stamp is refused for a package whose headers are not that list's, byte for byte.
- **The digest is of what clang says it read, not of a list of what it should.** The driver's command, the preprocessed
  text of each header with its macros, and the bytes of each system file that text came from. A list of toolchain
  packages would have to be kept true by hand; this is taken from the compiler, and a header that appears where an
  `__has_include` or the search order finds it moves it. For the 225 headers it cost 24 s of processor time on a
  workstation.
- **More than one clang.** The manifest has been committed from two releases of clang-19. The stamp keeps a digest for
  each clang that gave the committed manifest from these inputs, so machines that differ do not scan in turns, and
  starts again when an input or the manifest moves. A digest is evidence of a scan that ran: a machine that reads
  anything else scans.
- **What it does not cover**, by choice: the compiler is told apart by the version it prints, with its distribution's
  package revision, and not by the bytes of its libraries; and the shell that runs the emitter is not recorded.
- **What still scans.** Whatever is not known to be unmoved: a stamp that is missing, cut short, of a merge or of the
  form before this one, a manifest changed by hand, a clang that fails. A gate that judges the committed manifest never
  asks. `embed-vendor` runs the emitter itself, and `regen-reproduces` runs the step with
  `SCE_EMBED_MANIFEST_SCAN=1`, since the short way would compare the committed file with itself.
- **A scan that does run is shorter.** Four at a time was a bound on memory: the filter loaded a header's whole dump,
  932 MB of text and 3.1 GB of memory for the largest. It reads one declaration at a time and parses the few that name
  a packaged header, in a tenth of the memory, so the emitter parses as many headers at once as bx granted the action
  cores (`scripts/lib/sce_build_jobs.sh`).
- **Not taken: a scan of only the headers whose own inputs moved.** A public header is read by three of the 225 at the
  median and by 70 at most, so this would shorten a scan further. It needs what each header gave the manifest kept
  beside what it read, since the manifest holds only their union: one more committed file. It waits for a measurement
  of the scan on the cores the action is granted. Taken a day later (amendment of 2026-12-25).
- **What holds it.** `the-embed-manifest-is-kept-only-where-a-scan-would-agree` of the registry's self-test moves each
  thing a scan reads, one at a time, in a small tree with a stand-in for clang, and requires a scan that names it; it
  holds the step to its order, the two gates to a scan, and the action's inputs to every file the package carries.

*Rollback*: revert the step's question, which scans on every run again; the stamp's new lines are then read by the gate
`embed-manifest-stamp` alone.

## Amendment (2026-12-25): a branch brings the formal modules whose checks its change moves

The amendment of 2026-12-16 submits a branch with its authored change alone. For the generated modules of `docs/formal`
that is right only where a module's checks stay as they were. Item 1024 changed the semantics they extend and left them
to the queue, whose one derived commit so changed what twelve of them promise, beside other files and with no reason;
`formal-isolation` refused it 33 minutes into the judgment (ADR 0115, D11). A formal check is a statement an author
answers for, as the oracles above are, and a queue can write the statement but not the reason.

- **The decision.** The queue derives a generated formal module only where no check changes with it. A branch whose
  change moves one brings the modules itself, written by `bx --action regen-trees`, in two commits: one of the modules
  whose checks stay, and one of those whose `Ref`, `Promise` or `Agrees` changes, with documents beside them at most and
  the reason in a bullet `- Spec: <why>`. Where every module changes only the line that names its semantics, one commit
  holds them all.
- **What holds it.** At the submission, `pre-push` refuses a tip whose generated modules name another semantics than
  its own (`tools/git-hooks/formal-modules-gate.sh`), which asks for all of them, so the queue is left none to write for
  a change of the semantics. After it, the gate `formal-isolation` judges the derived commit as any other. What the
  first cannot see, a change of the generator's templates, and how an author sees it before the queue does, is ADR
  0115's to say (D11, "Amended 2026-12-25").
- **Why the step stays in the derive.** `formal-models` is not taken out as the oracles were. Two items can each be
  whole and make a stale tree together, one with a new document's module and one with a new semantics, and only the
  queue holds that tree. It writes the module there, and the gate judges what it wrote.

*Rollback*: revert the check in `pre-push`, which leaves the gate to refuse such a commit in the queue, as before.

## Amendment (2026-12-25): a landing scans the public headers whose scan would read something else

The amendment of 2026-12-24 runs no scan where nothing a scan reads has moved, and every scan where anything has. Item
1027 took 2,017 s, of which the derive took 1,338 s and `regen-embed-manifest` 937 s. Emitting the manifest was 556 s
of that: 225 headers parsed one at a time, because two of them had moved. Item 1025 paid 515 s the same way. Thirteen of
the 225 read either of the two headers item 1027 moved. This amendment is about the other 212.

- **The decision.** The step asks clang what a scan of each header would read, and scans the headers for which no
  recorded scan read the same. What the others declare is taken from the committed manifest, where the stamp proves that
  it is what their scans gave. The manifest written is byte for byte that of a scan of every header.
- **What one scan reads is what clang says it reads.** For each header: its preprocessed text with the macros, and the
  bytes of every file that text came from, the package's, the dependencies' and the system's alike; and, common to all,
  the driver's command, the Python, the archives of the dependencies and the three tools that make declarations of it,
  the emitter, the filter and `scripts/embed_manifest.py`. One digest of all of it is the header's *reading*. So a
  header is scanned again where a file it opens moved, where it opens another set of files, or where it is new; and
  another clang, flag, filter, emitter or dependency tree has every header scanned. The other tools the stamp names
  (`package_embed.sh`, `sce_base_sources.cmake` and the two that find a dependency's tree) decide what lies there to
  be read, which the readings show, so an edit of one scans nothing by itself.
- **What a header not scanned declares is proved, not attributed.** The manifest is a union and does not say which scan
  gave a line. That a scan gives everything the manifest holds of the files it opened was so of each of 125 headers
  sampled, the ten that open most among them, and it need not be. A file can declare more where its includer defined a
  macro first. A struct whose constructor is `= default` is recorded with `noexcept` by the scans that use one and
  without it by the others, since clang works that out at the first use. Then the union holds a line that other
  includers never gave. So the stamp keeps beside each reading the digest of what that scan gave. A header is left out
  of the scan only where the manifest's lines of the files it opens have that digest. The union of what is proved and
  what is scanned is therefore that of all the scans, and a declaration that no scan gives any more, of a header that
  went away or of a macro that did, is in no part of it.
- **What that costs where it fails.** A header whose lines cannot be proved is scanned on every run, and the plan names
  it: slower, and never wrong. The remedy is in the header the variants are of, by saying `noexcept` where it is
  `= default`, and the manifest shows which, since it holds the struct twice. It holds none twice today.
- **Why a digest and not the lists.** The lists of what each scan gave would answer without the proof. They are the
  union over again for each header, up to 395 of the 961 symbols for one, and an index into the manifest moves with
  every symbol before it. The digest moves only with what the header itself reads and declares.
- **clang is asked about every header, every time.** It costs 19 s of processor time for the 225 on a workstation, 0.08
  s a header, where a scan takes about 2.5 s a header: three percent. A closure kept from the last run would save that
  and miss what moved no file in it, a header that appears where an `__has_include` or the search order finds it before
  the one recorded. It is asked before the scan, so a file that moves under the scan is recorded as it was, and the
  next run scans for it.
- **What it should cost.** The thirteen headers of item 1027 are 13% of the scan, estimated from the size of their
  preprocessed text, which followed the time of 26 scans with a correlation of 0.97. By the same estimate
  the readers of one header are 2% of a scan at the median and 56% at most (`core/EventOrigin.h`, which 70 headers
  read). Not measured when this was written: a landing with it. The landing of this change scans every header once,
  since the stamp before it proves nothing.
- **What has every header scanned.** A stamp that is missing, cut short, of a merge, or of the form before this one; a
  manifest that is not the one its stamp was written with; a package whose headers are not this tree's; and
  `SCE_EMBED_MANIFEST_SCAN`. A header clang cannot preprocess is scanned, which is where the emitter refuses it.
- **Alone, each header still compiles.** The emitter stops at a header that does not, or that resolves through
  `/usr/local/include`, and writes no stamp, so a recorded scan passed both. One that would read the same bytes from the
  same paths passes both again.
- **What the whole scan still judges.** Two lanes, on pushes to main and after the landing, as before.
  `regen-reproduces` runs the step with `SCE_EMBED_MANIFEST_SCAN=1` on every push; `embed-vendor` runs the emitter with
  no plan, once for the drift and once for the lag, where its paths moved. The first now judges the stamp's proofs too:
  where its scan read what a recorded one read and gave something else, it writes that, and the lane is red.
- **The stamp as a committed file.** One line for a header and a scan known of it, in the order of the headers: 225
  lines and 36 KB beside the 20 KB of the inputs. A landing rewrites the lines of the headers it scanned. The queue
  writes the file, so a branch does not carry it; two that did would meet in the line of a header both moved, and in the
  manifest's. Machines whose clang, system headers or Python differ each have a line of their own. Where a file
  of the repository a header opens has moved, the others' lines of that header go, and of no other, so machines that
  take turns scan again only what moved. A header keeps four lines at most and then starts again, so upgrades of the
  machines do not add up. A line says what a scan that read this gave, which stays true, so one that no machine reads
  any more can cost only its place.
- **What holds it.** `the-embed-manifest-is-kept-only-where-a-scan-would-agree` of the registry's self-test moves each
  thing a scan reads, one at a time, in a small tree with a stand-in for clang. It holds the headers scanned to exactly
  those that read it, and the bytes to those of a scan of every header, and it runs the emitter both ways.

What the amendment of 2026-12-24 chose not to cover stays so: the clang is known by the version it prints, and the shell
that runs the emitter is not recorded.

*Rollback*: revert, and the next landing scans every header, since a stamp of this form is none to the program before
it. For one run, `SCE_EMBED_MANIFEST_SCAN=1` does the same without a revert.

## Amendment (2026-12-24): the generator is built once for a landing

A landing ran `sce-codegen` in the two actions of `[land] derive` and in the units of the gates that run the program
(`formal-isolation`, and `generated-deterministic` where a cache is given), whose dependency `codegen-build` compiles
it. Each compiled it in the slot or the image it landed in unless that held one already. The amendment "the landing queue compiles the generator once" joined fifteen actions into one for
that reason, and left two compiles in the derive and one more in the image of `formal-isolation`, which ran out of
memory over it in landing item 974. bx has since gained actions that make a file for the runs that name it (its RFC
0105), so the generator is built once and handed to each.

- **The decision.** `[actions.sce-codegen]` of `bx.toml` builds the generator (`scripts/build_codegen_product.sh`) and
  declares it as its product, `bin/sce-codegen`. `regen-trees` and `regen-embed-manifest` name that file among their
  inputs. A gate says in its entry which such actions its unit is given (`uses`), the plan hands that to bx, and the
  runner tells the unit's scripts. `scripts/lib/sce_codegen.sh` looks in that place first and takes what it finds only
  where `verify-generator` answers that it was built from the tree it runs on. A run by hand and a hosted lane find
  nothing there and build as they did.
- **What a run does with a wrong one.** An action goes on to a build of its own: it comes out right and late. A unit
  does not. It was placed for the memory of a run that compiles nothing, so `codegen-build` ends as "could not run"
  there, which is no verdict about the tree.
- **Why `bin/`.** bx refuses a product under a directory that holds a `CACHEDIR.TAG` (RFC 0105, 4.3), since it links
  such a directory into the copies it makes and judges nothing in it. `build/` is one: the gates tag the main CMake
  tree. So is cargo's `target/`. `bin/` is ignored by git, holds nothing tracked, and no build writes there.
- **What its bytes rest on.** The script maps Cargo's home, builds with `--locked` and without incremental state,
  strips the debug information, which is where the checkout's path was, and refuses a binary that names either path.
  The generator carries no commit and no time.
- **One build, `reproducible = false`.** By default bx makes a product in two copies, one after the other, and keeps
  it only where both gave the same bytes (RFC 0105, 4.4), in a landing as anywhere. A landing that has to make the
  generator would then wait for two compiles in a row, where before this change the derive had two side by side and
  the image a third, and the product is there to take compiles out of a landing. That a session can build it first is
  an instruction and no structure. So the action says `false`: bx makes it in one traced run, and every account of the
  product says that it was one.
- **What `false` gives up.** No verdict. A run that is given the product is keyed on the bytes it got, so its verdict
  is about those bytes; a second build could say that two are different and not which is right. What it gives up is
  time: where bx no longer holds the product's bytes and builds it again to other ones, every run keyed on the first
  starts again. And it gives up knowing: bx then compares what a sampled run read and no longer the bytes, and reports
  other bytes without holding anything up for them (RFC 0105, 4.12).
- **So the bytes are compared off the landing's path.** The gate `codegen-reproduces` builds the product from one
  commit in two checkouts at two paths, each with a Cargo home of its own, and compares the two files byte for byte.
  It runs on hosted CI alone (`ci_only`), every night and on a change to how the generator is built, and not inside
  the product: there the second build is the cost this change removes, paid by whoever waits for the landing, for an
  answer that changes no verdict of it. A night is soon enough for a red that costs time. It compiles through no
  shared cache, which would hand the second build the first one's objects. What it cannot see is a difference between
  two machines, since both builds run in one image; that is left to bx's report.
- **A session can make it first.** A landing takes a product a session built, if the session built it as the product:
  `bx --product sce-codegen`, or `bx --actions`. A cargo build inside a run leaves nothing behind. For now the session
  names the commit (`--at <commit>`), since bx does not check yet that no file of a working tree changed between the
  making of the key and the sending. The key is the content of the inputs, the command and the tools, so another
  landing in between that changes a source of the generator means one more build.
- **Its inputs are what the build reads, and no file more.** A file too many gives the product another key whenever it
  moves, and a session's build is then of no use to the landing. So the inputs name what the build compiles in and
  what cargo reads to load the workspace, and none of the tests of `sce-build`. The self-test holds them both ways, to
  every file the build reads and to no other. Of the 400 commits of main before this change, 169 moved one of them,
  and the one that moved most often is a source of the generator (33).
- **Its bootstrap.** The generator is compiled from `backends/rust/runtime/generated`, which `regen-trees` writes with
  the generator. Named as an input it would order the action after the one that reads its product. bx declares such
  files as the action's `bootstrap` (its RFC 0105, 34): read as the tree holds them, part of the key, and no order.
  `critical` names the key, so a release of bx that does not know it refuses `bx.toml` where it would otherwise build
  without the files; every machine and every client has the release that knows it before this lands.
- **A landing that changes the bootstrap builds the generator again.** Where the derive's run leaves
  `backends/rust/runtime/generated` changed, bx builds the generator from what was written and runs its readers once
  more, until a run changes nothing there. The landing's units are then given the last one, the generator of the tree
  they judge. A third run that still changes it is refused: such a generator does not reproduce itself. 13 commits of
  main changed that tree between 2026-11-17 and 2026-12-25.
- **The steps stay one action.** They were joined for the compile, and that reason is gone, but it does not argue for
  splitting them either. A runtime's step takes a second or less, and an action of its own took 4.7 to 16 s with the
  generator built already; the rest is what any action costs, and apart it is paid nine times. Since every step reads
  the generator, a landing that calls one calls them all. A split pays once a step can be skipped for what it has
  kept. `runtime-rust` stays last: it writes the tree the generator is compiled from, and a step after it would find
  the given one to be of other sources.
- **What still stands in the way of `cache = true` on the readers.** A cached action runs in a copy of its declared
  inputs alone. The compile that failed there is gone. `verify-generator` is what is left: it hashes every file the
  generator is compiled from, so each reader would have to declare them all, the bootstrap too, which puts
  `regen-embed-manifest` in the chain of `regen-trees`, and bx caches no chain. Beside it, the inputs of `regen-trees`
  name whole directories (`sce-build/**`, `tests/fixtures/**`), so nearly every landing that calls it would miss, and
  no traced run has checked them. The first asks for a way to know the generator of a tree without its sources, the
  second for narrower inputs.
- **What still compiles it.** `forge-goldens` tests the crate itself: its `cargo test` links the library with the
  features the dev-dependencies add, so a program made elsewhere serves none of it, and its unit compiles as before.
  `workspace-compiles` is a `cargo check` of every target of the workspace, the generator's among them, and needs no
  program. The comparer of `generated-deterministic` has a feature of its own (`remote-cache`) and is still built
  there. The actions no landing runs build their own; each would read the product by one line in its inputs.
- **What judges the build.** `codegen-build` stands aside in a landing no gate needs it in (ADR 0196, the amendments of
  2026-12-25 and 2026-12-26). That the program compiles with its own features is judged by this action.
- **What holds it.** The registry's self-test, case `the-generator-is-built-once-for-a-landing`, which takes the place
  of `the-derive-compiles-the-generator-once` and of `DERIVE_APART`. It refuses an action of the derive that runs the
  generator and does not read the product, a gate a landing plans whose unit runs the generator and is not given it, a
  gate that is given it and takes the one in `target/`, a place bx would refuse, a file the build reads that the
  action does not name, and a file the action names that the build does not read. `every_step_is_run_by_one_bx_action`
  holds the action to making a product and writing no tree. The case `the-generators-bytes-are-compared-once` holds
  the key `reproducible` and the gate to each other, so that one of bx and the gate compares the bytes and never
  neither or both, and runs the gate's script over a stand-in build that writes its checkout's path or its Cargo
  home's.

Not measured when this was written: whether two builds give the same bytes, which the first run of
`codegen-reproduces` says, how long the product takes, and what memory a unit takes that is given it (`codegen-build`
declares 1 GiB there, `formal-isolation` asks for its image's build).

*Rollback*: revert. The locator still looks in `bin/` first, finds nothing, and every run builds its own.

## Amendment (2026-12-26): a blob is stored without waiting for the disk

The build script of `sce-rust-tests` runs 450 generations into an empty cache. Measured 2026-12-26 on a shared
machine, with the generator's dependencies compiled at level 1, writing its three trees took 347 s, and 130 s of them
went to recording what the runs wrote, with 4 s of processor time: the store forced each file to the disk before it gave
the file its name, one after another. An action stores a blob for each file it wrote and each directory of its input
root, beside its command and its read set.

- **A blob is not forced to the disk.** Its name is the digest of its bytes, and a read compares the two, so a crash of
  the machine that leaves the name over other bytes leaves nothing a build can be made from.
- **A torn blob costs one run and no more.** The read that meets it removes it, a write of the same blob replaces it
  whether or not a read met it first, and an action whose recorded result names it is produced again. The store
  answers whether it holds a blob by the blob's length alone, so a blob torn to its own length is met where it is read:
  `materialize` ended the build there, and now produces the action.
- **A result is still forced to the disk before its name.** It is named by its action, so nothing judges its bytes, and
  an empty file decodes as the result of an action that wrote nothing.
- **What holds it.** `a_torn_blob_is_a_miss_and_is_found_once_written_again` and
  `a_write_replaces_a_torn_blob_no_read_has_met` in `sce-build/src/action/store.rs`,
  `a_result_whose_blob_is_torn_is_produced_again` in `sce-build/src/action/materialize.rs`.

Measured with both amendments of this day, the three trees one action after another on a shared machine of 8 processors
with the dependencies at level 0: recording took 28 s, and 118 s on that machine before them.

*Rollback*: revert.

## Amendment (2026-12-26): the generator reads its own text while it is built

A generation is a process of its own, so whatever the generator works out before it reads a document is worked out once
for each file of a tree. Measured 2026-12-26 with the generator's dependencies compiled at level 1: a generation of
`rust-integration` took 319 ms of processor time and one of `rust-static-datamodel` 333 ms, and 84 % and 66 % of it
went into reading the generator's own templates. They were read for the names they write into a generated type, which a
variable of the document may not take in any of the seven languages, and each template a generation loads was read again
to encode the values it writes.

- **The names are read when the generator is built.** They are a function of the templates and of four runtime sources,
  which are all compiled in, so the core's build script, `sce-build/src/build.rs`, reads them and compiles the names
  in. It reads them by the code the library reads a rendered file by: `language.rs`, `template_lexing.rs` and
  `template_names.rs` name nothing else of the crate, and the build script compiles them by their paths. A runtime
  source is read from the copy of a member of the generator's witness, so an edit of one builds the generator again as
  an edit of a template does.
- **A template is read once when it is loaded.** The pass that encodes a value written into a comment and the pass that
  encodes one written into a literal choose their places from one reading. The reading asks its rules only at a
  character one of them can open with.
- **The encoded templates are not compiled in.** A second copy of each template for each language that loads it would
  add 6.6 MB to every binary that links the generator, the browser's among them.
- **What holds it.** `the_names_the_build_wrote_are_those_the_templates_hold` in `sce-build/src/reader_names.rs` reads
  the names again and compares; `one_reading_encodes_what_the_two_passes_encode` in `sce-build/src/literal_text.rs` and
  `a_character_nothing_opens_with_is_passed_over_and_no_other` in `sce-build/src/template_lexing.rs` compare the one
  reading with the two passes and the skip with a reading of every character, over every template.

Measured on a shared machine of 8 processors, the three trees of `sce-rust-tests` one action after another into an empty
cache, with the dependencies at level 0: 132 s, and 505 s before this amendment and the one above it. A generation of
`rust-integration` took 153 ms of processor time and 784 ms before, one of `rust-static-datamodel` 201 ms and 759 ms
before. The reading adds 0.5 s to the generator's build script.

*Rollback*: revert.

## Amendment (2026-12-26): the actions of a tree run side by side

A tree's actions ran one after another in the process that materializes it, so a build script that writes a tree of
three hundred documents held one processor for as long as they took together, however many the build had. Measured
2026-12-26 on a machine other builds shared, with the generator's dependencies compiled at level 1: the runs of the 155
actions of `rust-integration` took 57 s one after another and 9.9 s eight at a time, and those of the 294 of
`rust-static-datamodel` 150 s and 28.4 s.

- **An action is still a process of its own**, looked up and keyed as before. `materialize` starts them in the order
  of the manifest, as many at once as it has slots for (`sce-build/src/action/jobs.rs`).
- **The slots are the build's own.** Cargo names its jobserver to every build script, GNU make to a recipe, and a
  scheduler of builds to a run it started. Beside the slot a process holds by running, one more action runs for each
  token taken there. A token is asked for while an action waits and given back as the action that ran on it ends, before
  the next is started, so a compiler of the same build that waits for one comes to its turn between two actions. No
  width is fixed when the tree begins: a machine that grants a build one processor at the start and more while it runs
  gives them to the tree as it gives them to the compilers beside it.
- **Where no jobserver is named**, `sce-codegen materialize --jobs <N>` runs N at a time, and one where it is not given.
  The program does not count the machine's processors: whose they are is what its caller knows
  (`scripts/lib/sce_build_jobs.sh`). The scripts and gates that write a tree pass that count, the regeneration of the
  committed trees no more than the memory of its action holds. A build that starts the generator from a tool of its own
  passes on what it was told: Gradle `-Psce.trees.jobs=<N>`, the Swift plugin `SCE_BUILD_JOBS`.
- **Memory is not a bound of its own.** A generation holds less than 100 MB, and a token admits a compiler, which holds
  more.
- **Nothing depends on which action ended first.** Every action is obtained before any file is placed, so each reads the
  checkout as it stood before the tree. What is placed, the provenance, the count of hits and runs and the members that
  were declined follow the manifest. Of several refused actions the first of the manifest is named, by its own message:
  after a refusal no further action is started, and those the manifest names before it were started before it.
- **No action reads what its own tree writes.** A tree with one that does, or that looks for a file the tree writes, is
  refused, naming the action, the file and the action that writes it (`MaterializeError::ReadsItself`). Run in turn,
  it read what an earlier action had just placed where the tree was written into the checkout, and an older copy or
  nothing anywhere else. None of the 3,023 read sets a machine of this repository had recorded names a file a tree
  declared here writes.
- **What holds it.** The tests of `sce-build/src/action/jobs.rs`, and in `sce-build/src/action/materialize.rs`
  `a_tree_is_the_same_however_many_of_its_actions_run_at_once`,
  `the_first_refused_generation_of_the_manifest_is_named` and `a_generation_that_reads_its_own_tree_is_refused`.

Still one after another: the trees of one build script or script, the format passes, which run over what was placed, a
tree that is one action (`rust-w3c`), and what a build of Gradle or SwiftPM writes that was told no count.

Not measured when this was written: the build scripts whole, before and after.

*Rollback*: revert.

## Amendment (2026-12-26): a result is stored behind the digest of its bytes

A result was still forced to the disk before it was named (the amendment of this day on blobs), two of them for each
action. Measured 2026-12-26 on a machine other builds shared, over the 294 actions of `rust-static-datamodel`: the
forced writes took 23 of the 136 s the tree took one action after another, and 29 s over the threads that made it in
34 s side by side.

- **An entry says whether it is whole.** A result is written behind a line that holds the digest of its bytes. A reader
  takes an entry whose line and bytes disagree for absent and removes it, and the action runs again. So nothing the
  store writes waits for the disk, and a crash of the machine costs a run for each entry it tore and no more.
- **The table has another name**, `results` where it was `ac`. The checkouts of a machine share the store, and the
  key of a format pass names the formatter and not the generator, so an older generator would look up what a newer one
  wrote. Neither reads the other's, and what stood in `ac` is made again once.
- **An entry two readers meet torn is removed once.** Actions run side by side now, and so do build scripts: that the
  other removed it first is no error.
- **The tag that names the store a cache** is judged by its first line, no longer by its being there.
- **What holds it.** `a_torn_result_is_a_miss_and_is_found_once_recorded_again`,
  `a_torn_entry_another_removed_first_is_no_error` and `the_root_is_tagged_as_a_cache_with_its_first_entry` in
  `sce-build/src/action/store.rs`.

*Rollback*: revert. The older generator reads `ac` again and makes again what is not there.

## Amendment (2026-12-26): no step of the regeneration has the name of a gate whose tools it does not start

The step that writes the models of documents was called `formal-models`, as the gate that runs TLC over them is. The
amendment "the landing queue compiles the generator once" said what follows and took it as the cost: bx gives a run to a
machine only where every tool is that a word of the action's name or run line names by its `needed_by` (bx RFC 0004,
section 9), so `regen-trees` asked for TLC, Apalache, the JDK, Storm and cosign. The step starts none of them. It calls
`sce-codegen model` and `sce-codegen contract-module`.

What that costs was seen on 2026-12-26. A landing moved the store keys of the first four, and its derive had no machine
until the tools had been installed again. Every landing that moves a key of a formal tool would have waited so, for
tools its derive does not run.

- **The step is `document-models`.** The records above and those of other decisions call it by the name it had when they
  were written, and `replaces` of `[actions.regen-trees]` still names `regen-formal-models`, an action of the past.
- **A tool a run is given is one it starts.** `RUN_TOOLS` of `tools/git-hooks/gate_registry.py` says of each action and
  each named command of `bx.toml` which declared tools it starts, and how. A run whose words name another tool is
  refused, and so are a step of the regeneration whose name would, and a reason nothing names. The words are read as bx
  reads them.
- **What the rule finds beside this one** is meant, and each has its reason: Go for `regen-forge-goldens`, for
  `capture-cbor-pin` and for `[commands.verify]`, and Swift for `capture-cbor-pin`.
- **What holds it.** The registry's self-test, case `a-run-is-given-only-the-tools-it-starts`.

*Rollback*: revert. The derive asks for the five tools again.

## Amendment (2026-12-26): what a build script generates runs side by side, whatever makes it

The amendment of this day on the actions of a tree left two things one after another: the trees of one build script, and
what a build script generates in its own process. The build script of `sce-forge-conformance` is the second: 1,341
generations of the conformance catalog, one after another on one thread. In a landing of 2026-12-26 it ended the command
that builds what the workspace's own code needs, 233 s of it with nothing beside it to run.

- **The actions of all the trees of one script are one list** (`obtain_all` in
  `sce-build/crates/commands/src/action/materialize.rs`), started in the order the script names the trees. A tree that is one
  action (`rust-w3c`) has the next one's beside it. Nothing is placed before the last action of the last tree has ended.
  Then each tree is placed and cleared of what it no longer writes, in turn (`place`), since two trees may write into
  one directory.
- **A script that generates in its own process takes the same slots** (`Jobs::in_order`), and its runs are threads. The
  script of `sce-forge-conformance` says first what is to be generated, in the order it generated it before. A run
  answers with the files it made and the paths it read, and neither writes a file nor prints an instruction to Cargo.
  Those are folded in the order of the list after the last run, so none of them depends on which run ended first.
- **A thread is kept for the items after its first.** The generator holds by the thread what it has read: the compiled
  schema of a document, and the facts of the documents it imports. The stack of a thread is the one the generator
  states for all it does (docs/adr/0245, the amendment of 2026-12-27).
- **A run that panics is a refusal like any other.** Of a refusal and a panic the first in the order of the list is the
  one the build ends with, by its own message.
- **On a small machine.** A script has one slot by running and asks for one more at a time, never in place of its own.
  Where no token comes it works its list off one item after another, as before this amendment. Of two slots Cargo has
  two jobs at most, and what its scripts run is counted among them. A token goes back between two items, so a compiler
  that waits for one has its turn. A thread that waits for a run of the generator takes no slot beside that run's.
- **What holds it.** In `sce-build/crates/commands/src/action/jobs.rs` `a_panic_comes_in_the_order_of_the_items`,
  `a_thread_is_kept_for_the_items_after_its_first` and `a_jobserver_that_gives_nothing_leaves_the_process_its_own_slot`;
  in `materialize.rs` beside it `the_actions_of_several_trees_are_one_list`.

Still one after another: in the script of `sce-forge-conformance` the reading of which documents call a body, about 2 s
of processor time, and the writing of the files; the format passes, which run over what was placed; and the build script
of `sce-rust-world`, which generates by the calls a consumer's build script makes, and those print to Cargo as they
return.

Measured 2026-12-26 on a machine other builds shared, given one slot: the 1,525 files the script of
`sce-forge-conformance` writes are byte for byte those it wrote before, and it takes the processor time it took, 126 s
and 127 s. So what it gains is what the slots beside its own give it. What a test that writes trees and starts the
generator gains by the amendments of this day together: the tests of
`a_static_datamodel_holds_every_variable_to_a_type` took 2,210 s and used one processor of the twelve they were given,
and take 467 s on two.

*Rollback*: revert. The bytes are the same.

## Amendment (2026-12-26): a tree is written by one crate

`rust-static-datamodel` was written by the build scripts of two crates, `sce-rust-tests` and `sce-rust-scenarios`, each
into its own `OUT_DIR`, and compiled by each. The second generation was meant to be answered by the action cache. Two
scripts of one build run beside each other, so each found the cache as empty as the other did and ran the 294 actions
itself. Nothing answers the second compile at all: a check of every target compiled the machines of the tree four times,
in each library and in its unit tests.

- **One crate has a tree written**, and compiles it. Another that wants the modules depends on that crate and names them
  there. The machines of `rust-static-datamodel` are those of `sce-rust-scenarios`, which the wasm32 lane builds and
  which depends on nothing of an operating system. The tests of `sce-rust-tests` that run them stand where they stood.
- **The runner programs are a package**, `sce-rust-suite-runners` (`backends/rust/suite-runners`): one program for each
  generated test suite, and the two tests that start them. cargo tells a test the path of a program of its own package
  alone, so the tests are where the programs are. Neither crate could hold them: one would link the machines of the W3C
  suite into each, and the other would build eight programs for wasm32.
- **What the machines run at in a test** is level 0, the level `sce-rust-scenarios` states for the stack its machines
  are held to (docs/adr/0175, D7).
- **What holds it.** The registry's self-test, case `a-tree-is-written-by-one-crate`, refuses a tree that the build
  scripts of two crates of the checkout have written, naming the tree and the crates.
- **A package with no library is loaded where files alone are given.** The action that makes the generator runs in a
  copy of its inputs, and cargo refuses to load a workspace with a package it finds no target of. Its inputs name one
  program of such a package, and `cargo_lone_targets` of `tools/git-hooks/trigger_globs.py` says which, held to
  `bx.toml` by the case `the-generator-is-built-once-for-a-landing`.

Measured before it, on 2026-12-26 in the compile of the workspace a landing waits for: the build script of
`sce-rust-tests`, which writes two other trees too, took 147 CPU seconds, and that of `sce-rust-scenarios`, which writes
this one alone, 235. One of the two generations is gone from each such compile, and one of the two compiles of its
machines.

*Rollback*: revert. The tree is generated and compiled by both crates again.

## Amendment (2026-12-27): a key names every file, feature and variable its run has

The store of this ADR is about to be read by runs that did not write it: a landing's judgement would take what a run
of an unlanded branch recorded. That is right only where the key holds all that decided the result. Read against the
code, the key left out three things.

- **The schemas.** A run on a checkout of the generator's sources searched for `schemas/sce-forge.xsd` and listed it
  nowhere, the debt the amendment of 2026-11-29 names. An edit of a schema that refuses a document was answered by the
  result of the run that accepted it. Such a run is now told where the schemas are (`SCE_SCHEMAS_DIR`, beside
  `SCE_TEMPLATE_DIR`), and each schema it validated a document against is among the files it read, in its list of reads
  and in its depfile. A run told of a directory that holds no schema is refused, where it used to search elsewhere.
- **The features.** `sce.generator.features` was a constant. A generator built without `xsd` accepts what the schema
  refuses, and one built without `swift-reader` refuses what the other writes, and each recorded under the name of the
  build that has both. The generator now says of itself what it is built with (`sce_build::GENERATOR_FEATURES`), by the
  same name as before for the build every route of the repository makes.
- **The profile** was a constant too. It is `debug` where the generator asserts and `release` where it does not.

**What a key then holds**, for a run on a checkout of the generator's sources:

- the digest of the generator's sources, its features and its profile, the compiler and the operating system;
- the command and every variable the run is given. It is given no other but `PATH` and `SCE_TOOL_<NAME>`, which decide
  which binary a tool's name means, and the version of each tool the run used is in the key;
- the bytes of each file it read, and the path of each file it looked for and did not find.

So a branch writes under the digest of its own generator and of its own files, and what it recorded answers a landing
only where both are the landing's.

**What was recorded before** is not found under a new key. The generator's sources moved with this amendment, and their
digest is in every key, of a run on a checkout of the sources and of one on another checkout. The command moved beside
it, by the variable that names the schemas.

**What holds it.** `every_declared_tree_is_the_same_from_two_runs` ran each action twice on the checkout, where a file
the key leaves out is there both times. The second run now has a directory that holds the files its key names and no
other, and a copy of the generator outside the checkout, so a search finds nothing either. The files it writes and its
key have to be those of the first. It covers every generation of every manifest in `tools/codegen/trees`, committed or
not, read from the directory and not from a list, but the members a backend declines by name, which write nothing. It
does not cover a format pass, whose inputs are the files it is given, nor what a build script generates in its own
process, which the store holds nothing of. Beside it `a_depfile_names_the_schemas_the_document_was_validated_against`,
`a_named_directory_without_the_forge_schema_is_refused` and
`every_feature_of_the_generator_is_judged_for_its_name`. What no such run can show is a file that was looked for, was
absent and is not listed: the run in the smaller directory misses it as the first did. That a run lists it is still
held by its own word.

The second run found four more things on its first pass, each repaired with this amendment:

- the template of a host's peer table, which lies outside the directory of its language's loader and was in no list of
  reads: every template a run reads from the checkout is now listed where it is read;
- the document a conformance fixture names by a path outside `tests/forge/resources`, with what it imports;
- the sourcemap of an instance, which named its generic by the absolute path of the checkout (ADR 0166, item 34);
- the project files of a W3C suite that stands alone, which name the checkout they build against. They are for a caller
  who asks for such a suite, and no tree keeps them, so the comparison is of the files the tree keeps, and a recorded
  result holds the others as one checkout wrote them.

*Rollback*: revert. The keys of the results are the older ones again.

## Amendment (2026-12-27): the store is held to a size, and the runs of a machine share it

The local store grew with every version of the generator and of a document, and nothing took an entry away: one
machine's held 1.1 GB in 67,205 files after four weeks, 22,646 of them of a table no generator reads any more. And a
run of `bx` saw none of it: its home is its own, so each run on a build machine made every tree again. The amendment
above says why one run may read what another wrote. This one bounds the store and shares it.

- **The bound** is 2 GiB (`BOUND` in `sce-build/crates/commands/src/action/store.rs`). A write of a result, at most once an
  hour, removes the entries used longest ago until the rest is within it. The date of an entry's file says when it was
  used: it is set when the entry is written, and again when one is found whose date is older than ten minutes.
- **An entry used within the hour stays**, whatever the size. A run finds a result and then reads its blobs, or writes
  the blobs and then the result that names them, and loses neither in between.
- **Entries are judged one by one.** A result whose blob is gone was a miss before this too, and the action runs again.
  What a writer that died left staged, and what a table of an older generator holds, are entries like the others.
- **The runs of a machine share `.cache/sce`** (`[view] shared` of `bx.toml`), which says there who writes it and why
  a landing may read it. The other store under it is the one of upstream sources (docs/adr/0176).

**What it does not do.** It is one machine's store. A run on another machine fills that machine's, and the store of the
fleet (`RemoteStore`) stays what it was. A generator of before this amendment reads the store and dates nothing, so
what it alone uses is swept as if unused, and it makes that again.

**What holds it.** `a_store_past_its_size_loses_the_entries_used_longest_ago`,
`an_entry_in_use_is_kept_whatever_the_size`, `an_entry_found_is_dated_as_used` and
`the_record_of_a_result_sweeps_a_store_when_it_is_due` in `store.rs`.

*Rollback*: take `.cache/sce` out of `shared`, and each run has a store of its own again; revert, and the store grows.

## Amendment (2026-12-28): the goldens are compared by a package of their own

The goldens of `tests/forge/expected` are oracles as section 8 decides, and what compares them is `forge_goldens` of the
package `sce-forge-goldens`, where it was `forge_conformance` of `sce-build` (docs/adr/0196, the amendment of the same
day, has the reasons and the figures). An author writes them with `UPDATE_GOLDEN=1 cargo test --profile dev -p
sce-forge-goldens --test forge_goldens`, or on a build machine with `bx --action regen-forge-goldens`, whose step runs
that. The action's inputs are what the generator is compiled from, the documents and the test: it reads no runtime, so
the `backends/c` directories the amendment of 2026-11-17 named one by one for it are out of its list.

A golden no row of the test names was refreshed by nothing and failed nothing; it fails the test now.

*Rollback*: revert. The goldens are compared by `forge_conformance` again, beside the cases that compile them.

## Amendment (2026-12-31): the values a template encodes are found while the generator is built

The amendment of 2026-12-26 left each run the reading that finds which values of a template are written into a comment
or a literal. A generation is a process of its own, so each paid it again. Measured 2026-12-31 on the script of
`sce-rust-scenarios`, 303 generations: one document in a process of its own took 170 ms of processor time and 128 of
them went into that reading, of the 17 templates the document renders. A run reads a template when a render first names
it, so there was no template left that a run read and did not ask for.

- **The routes are compiled in, and the encoded text is not.** `sce-build/crates/emit/build.rs` reads every template in
  each syntax a loader reads it in, and writes beside the registry the places it found, as bytes of the text, with the
  filter of each. A run cuts the text at those bytes. The reason the encoded text stays out is the one the amendment of
  2026-12-26 gives: a second copy of the tree in every binary that links the generator.
- **There is one reading.** The build script compiles `template_lexing.rs`, `comment_text.rs`, `literal_text.rs` and
  `language.rs` of the core by their paths, so what it writes is what a run would find. The two guards among them say
  what they refuse as a text, and the door that registers them as filters makes it the template engine's error.
- **A text is known by itself and not by its name.** A run reads the templates of the checkout, where one may have been
  edited since the generator was built. Its text then equals none compiled in, and it is read as before.
- **A refused template is refused by the run that loads it.** One that writes a value into a raw literal has no routes
  for that syntax, so the run reads it and names the template and its lines.
- **What holds it.** `the_routes_the_build_wrote_are_those_a_reading_finds` in `template_registry.rs` of the emitter
  reads every template in the scope of every backend again and compares;
  `a_template_the_generator_was_not_built_with_is_read_as_it_stands` in its `generator.rs` holds the other way.

Measured the same way after it: that document takes 60 ms of processor time, 1 of them for the cuts, and the 303
generations take 63 s of it where they took 100 s, into files of the same names and sizes. The machine was shared at
both readings. No golden of `tests/forge/expected` moved.

*Rollback*: revert, and each run reads its templates again.

## References

- `scripts/regen_all_committed_trees.sh`, `scripts/lib/sce_generated_tree.sh`, `bx.toml` `[actions.regen-*]` and
  `[land]`.
- `backends/swift/tests/Plugins/MaterializeTree/MaterializeTree.swift`, `backends/swift/tests/Package.swift`.
- `scripts/gates/regen-reproduces.sh`, `.github/workflows/regen-reproduces.yml`, `tools/git-hooks/gate_registry.py`
  (`regen-reproduces`), `sce-build/tests/b9_drift_detection.rs`.
- `sce-build/src/forge/drift.rs`, `docs/SCE_CODEGEN_DETERMINISM.md`, SCE Protocol-Synthesis RFC §synth-6.2.6.
- `docs/EMBED_MANIFEST.md`, `ARCHITECTURE.md` "Distribution Models" and "Build-Time Plans",
  `docs/SCE_INTEGRATION_FIXTURE_LAYOUT.md` "Two architectural axes".
- ADR 0078, ADR 0094 (Proposed).
- Bazel Remote Execution API (the `Action`, `ActionResult`, Action Cache and CAS); Gradle build cache; Cargo build
  scripts; SwiftPM build tool plugins; `go generate`.
