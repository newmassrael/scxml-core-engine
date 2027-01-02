// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//
// Content witness binding the `sce-codegen` binary to the sources it was
// built from. The module's documentation lives on its `pub mod`
// declaration in `lib.rs`, because the build scripts of the generator's
// crates `include!` this file and an inner doc comment cannot survive that
// expansion.

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Individual files in the witness set, relative to the workspace root.
///
/// `build.rs` is here because it *is* generator behaviour: it hands the
/// compiler the name the judges' records carry, so editing it changes emitted
/// output without touching a single file under `src/`. The build script of the
/// core, which reads the names the templates write, stands in `src` beside
/// its manifest, as those of the other crates of the generator stand in
/// `crates`, the one that names what is generated among them: trees of
/// [`WITNESS_TREES`].
///
/// So are the manifests of the local packages the generator links (listed in
/// [`WITNESS_TREES`] by their sources): the features a manifest declares
/// decide which of those sources are compiled.
///
/// The rest are files outside this package that the generator compiles in,
/// so an edit to one changes what it emits: the harnesses and base classes
/// `w3c_suite.rs` writes beside the W3C machines, the runtimes' policy
/// sources whose names the build script reads (`template_names.rs`), the
/// script helpers a backend embeds, the SCXML content model
/// the Interpreter's parser reads as well (`crate::scxml_content_model`), the
/// modules and configurations of the connectors whose promises a binding or a
/// keyed pool of a deployment names (`sce_gen_formal::formal::requires`), the mapping a
/// simulation host's schedule is judged through (`sce_gen_formal::formal::schedules`),
/// the default formatting style, the pin of the Unicode and CLDR data a source hash covers
/// (`crate::forge::unicode_data`), and the pins of the tools the judges run with the
/// installer and the procedures that put each together
/// (`sce_gen_formal::formal::toolchain`), which stand in `tools/formal` because a
/// build machine keys an installed tool by the path of its procedure, and no crate's
/// place may be part of that. They are named one by one because the directories that
/// hold them hold much else the generator never reads;
/// `every_file_of_this_tree_the_binary_compiles_in_is_witnessed` reads the
/// compiler's own list of what the binary read and fails on a file missing
/// here. The Rust runtime's policy source and the checkers' text of the module
/// `Iteration` are named although each is in a witness tree, because this list
/// is also what the build script copies.
///
/// The build script of each library that compiles some of them in
/// ([`Library::files`]) copies its own into `$OUT_DIR/` [`OUT_DIR_TREE`],
/// and the library compiles one in from there (`checkout_file!` in `lib.rs`),
/// never by its place in the checkout. Cargo records a file outside the package by its
/// absolute path, so a file compiled in from the checkout ties the build to
/// where the checkout is: a copy of the same tree at another path, which is
/// where a landing judges a unit (bx RFC 0026), compiled the whole crate
/// again, 84s measured 2026-11-29. A file under the build directory is
/// recorded relative to it.
pub const WITNESS_FILES: &[&str] = &[
    "Cargo.lock",
    "sce-build/Cargo.toml",
    "sce-build/build.rs",
    "sce-build/crates/formal/src/formal/iteration/Iteration.tla",
    "backends/rust/runtime/Cargo.toml",
    "backends/rust/portable-bytes/Cargo.toml",
    "backends/rust/decimal/Cargo.toml",
    "backends/rust/regexp/Cargo.toml",
    "backends/rust/text/Cargo.toml",
    "backends/rust/json-text/Cargo.toml",
    "backends/rust/contract-observer/Cargo.toml",
    "backends/rust/view-reference/Cargo.toml",
    "backends/rust/tensor-graph-reference/Cargo.toml",
    "backends/rust/forge-runtime/Cargo.toml",
    "backends/rust/crypto/Cargo.toml",
    "backends/rust/session-store/Cargo.toml",
    "backends/rust/runtime-digest/Cargo.toml",
    "backends/rust/runtime-digest/build.rs",
    "sce-codegen-build/Cargo.toml",
    "backends/go/tests/go.sum",
    "backends/go/tests/harness/harness.go",
    "backends/kotlin/runtime/src/commonMain/kotlin/com/sce/runtime/StateMachineEngine.kt",
    "backends/kotlin/test-harness/src/main/kotlin/com/sce/http/W3CHttpTestServer.kt",
    "backends/kotlin/test-harness/src/main/kotlin/com/sce/w3c/VirtualDrive.kt",
    "backends/kotlin/test-harness/src/main/kotlin/com/sce/w3c/W3CHttpTestBase.kt",
    "backends/kotlin/test-harness/src/main/kotlin/com/sce/w3c/W3CTestBase.kt",
    "backends/python/runtime/sce_runtime/policy.py",
    "backends/python/tests/conftest.py",
    "backends/rust/runtime/src/policy.rs",
    "backends/rust/tests/src/harness.rs",
    "docs/formal/AppendixD.tla",
    "docs/formal/AppendixDTimed.tla",
    "docs/formal/AtMostOnceService.tla",
    "docs/formal/CausalGroup.tla",
    "docs/formal/CausalLayer.cfg",
    "docs/formal/CausalLayer.tla",
    "docs/formal/CausalLayer_live.cfg",
    "docs/formal/Checked.tla",
    "docs/formal/CheckpointService.tla",
    "docs/formal/CheckpointWrite.cfg",
    "docs/formal/CheckpointWrite.tla",
    "docs/formal/CheckpointWrite_live.cfg",
    "docs/formal/CheckpointWrite_two_requests.cfg",
    "docs/formal/Clock.tla",
    "docs/formal/Decimal.tla",
    "docs/formal/DocumentTables.tla",
    "docs/formal/DurableReceipt.cfg",
    "docs/formal/DurableReceipt.tla",
    "docs/formal/DurableReceipt_live.cfg",
    "docs/formal/DurableReceipt_window.cfg",
    "docs/formal/Effects.tla",
    "docs/formal/EventJournal.tla",
    "docs/formal/JournalService.tla",
    "docs/formal/LinkChannel.tla",
    "docs/formal/Map.tla",
    "docs/formal/OpenInstances.tla",
    "docs/formal/OrderService.tla",
    "docs/formal/OrderingBuffer.cfg",
    "docs/formal/OrderingBuffer.tla",
    "docs/formal/OrderingBuffer_durable.cfg",
    "docs/formal/OrderingBuffer_live.cfg",
    "docs/formal/OrderingBuffer_live_durable.cfg",
    "docs/formal/ReceiptService.tla",
    "docs/formal/Values.tla",
    "docs/formal/View.tla",
    "docs/formal/sim_schedule_inbox_service.json",
    "sce/include/scripting/ecma_semantics.lua",
    "sce/include/scripting/json_builtins.lua",
    "sce/include/static/StaticExecutionEngine.h",
    "sce/src/parsing/scxml_content_model.json",
    "tools/codegen/default.clang-format",
    "tools/formal/install/apalache.sh",
    "tools/formal/install/cbmc.sh",
    "tools/formal/install/java.sh",
    "tools/formal/install/kani.sh",
    "tools/formal/install/source_of_commit.sh",
    "tools/formal/install/storm.sh",
    "tools/formal/install/tlaps.sh",
    "tools/formal/install/tlapm-switch.export",
    "tools/formal/install/tlc.sh",
    "tools/formal/install/verus.sh",
    "tools/formal/install_tool.sh",
    "tools/formal/toolchain.json",
    "unicode/pin.toml",
];

/// Directories walked recursively, relative to the workspace root. Every
/// file contributes regardless of extension, so a data file added next to
/// the Rust sources cannot enter the binary through `include_str!` without
/// entering the witness too.
///
/// `sce-build/src` is the core of the generator, with its manifest and its
/// build script, and `sce-build/crates` the crates cut out of it, the command
/// line's among them (docs/adr/0245).
///
/// `stdlib` is here because it IS in the binary: an `sce:std/...` import is
/// resolved from the copy `src/build.rs` embeds, never from disk, so an edited
/// standard document changes what this generator emits. So are the kind
/// examples, which the generator compiles in as the example of each kind.
///
/// So are the sources of the local packages the generator links, the Rust
/// runtime and the byte storage it holds: the check of a recorded trace
/// (`ttcn3_export::trace_check`) and the macrostep core
/// (`ttcn3_export::macrostep`) run the runtime's own code, so an edit to it
/// changes what the generator answers. The runtime's `src` also holds the
/// policy source `reader_names.rs` includes. The decimal arithmetic is one of
/// them: the type of a decimal operation's result is computed with it
/// (`forge::decimal_result`). So are the regular expressions: a literal a
/// document writes is read, built and printed by them (`forge::regexp_literal`).
/// So is the JSON text writer the runtime's `json` module delegates its escapes
/// and its number text to, and the observer of a host's contract the runtime's
/// door reports to. So is the evaluator of a tensor graph: its checks and its
/// interval analysis decide which graph the generator admits, and its types
/// what the lowering of one prints (`forge::tensor_graph`). So is the Forge
/// runtime, which the runtime's generated units name their types through. So
/// are the cryptography an executor's signed discharge is verified by
/// (`formal::attestation`) and the session store whose records it seals. So is
/// the digest of the runtime's sources, which the runtime links where another
/// package of one cargo run asks it for a test component
/// (docs/adr/0247, D3). So is the build-script side of the command line, whose
/// account of a run (`sce_codegen_build::reads`) the generator writes.
pub const WITNESS_TREES: &[&str] = &[
    "sce-build/src",
    "sce-build/crates",
    "sce-build/kind-examples",
    "stdlib",
    "backends/rust/runtime/src",
    "backends/rust/runtime/generated",
    "backends/rust/portable-bytes/src",
    "backends/rust/decimal/src",
    "backends/rust/regexp/src",
    "backends/rust/text/src",
    "backends/rust/json-text/src",
    "backends/rust/contract-observer/src",
    "backends/rust/view-reference/src",
    "backends/rust/tensor-graph-reference/src",
    "backends/rust/forge-runtime/src",
    "backends/rust/crypto/src",
    "backends/rust/session-store/src",
    "backends/rust/runtime-digest/src",
    "sce-codegen-build/src",
];

/// What of the witness set one digest is taken over (docs/adr/0245, D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// All of it: the sources of the program `sce-codegen` with every command it
    /// runs. `sce_build::PROGRAM_SOURCE_DIGEST` is of it, which `verify-generator`
    /// answers by and what the judges write names.
    Program,
    /// The sources of the commands that generate, which `sce-gen-commands` is
    /// compiled from: the whole but for [`BESIDE_THE_GENERATION`] and what the
    /// judges compile in. `sce_build::GENERATOR_SOURCE_DIGEST` is of it, which a
    /// generated file's records and the key of the action that writes it name, so
    /// a change of a judge moves neither.
    Generation,
}

/// The members of the witness set that only a crate standing on `sce-gen-commands`
/// is compiled from: the package `sce-build` with the print diagram, the judges,
/// the TTCN-3 export and the runtime's crates these run. Each is a member as the
/// lists above name it, or a directory below one of [`WITNESS_TREES`]: a build
/// script that includes this file reads what it names, and a wider name would give
/// it a crate's tests and declarations for inputs. A crate named by neither this list nor a manifest of the
/// generation is taken for one of the generation, whose digest then moves more
/// often than it has to and never less
/// (`the_digest_of_the_generation_is_of_what_its_commands_are_compiled_from`).
pub const BESIDE_THE_GENERATION: &[&str] = &[
    "sce-build/Cargo.toml",
    "sce-build/build.rs",
    "sce-build/crates/diagram",
    "sce-build/crates/facade",
    "sce-build/crates/formal",
    "sce-build/crates/ttcn3",
    "sce-build/crates/ttcn3-names",
    "backends/rust/runtime/Cargo.toml",
    "backends/rust/runtime/src",
    "backends/rust/runtime/generated",
    "backends/rust/contract-observer/Cargo.toml",
    "backends/rust/contract-observer/src",
    "backends/rust/forge-runtime/Cargo.toml",
    "backends/rust/forge-runtime/src",
    "backends/rust/crypto/Cargo.toml",
    "backends/rust/crypto/src",
    "backends/rust/session-store/Cargo.toml",
    "backends/rust/session-store/src",
    "backends/rust/runtime-digest/Cargo.toml",
    "backends/rust/runtime-digest/build.rs",
    "backends/rust/runtime-digest/src",
];

impl Scope {
    /// Whether the member of the witness set at `relative`, its path from the
    /// workspace root, is one of this scope.
    ///
    /// A file the core or the emitter compiles in is of the generation wherever it
    /// stands: the core reads the names of the Rust runtime off a source of the
    /// runtime's crate, which it does not link.
    fn holds(self, relative: &Path) -> bool {
        match self {
            Scope::Program => true,
            Scope::Generation => {
                let named = WITNESS_FILES
                    .iter()
                    .find(|file| Path::new(file) == relative)
                    .and_then(|file| Library::that_compiles_in(file));
                match named {
                    Some(Library::Core | Library::Emitter) => true,
                    Some(Library::Judges) => false,
                    None => !BESIDE_THE_GENERATION
                        .iter()
                        .any(|beside| relative.starts_with(beside)),
                }
            }
        }
    }
}

/// A library of the generator that compiles files of the checkout in beside its
/// sources, each from the copy its own build script makes (docs/adr/0245, D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Library {
    /// `sce-build/src`.
    Core,
    /// `sce-build/crates/emit`.
    Emitter,
    /// `sce-build/crates/formal`.
    Judges,
}

/// The members of [`WITNESS_FILES`] the emitter writes out as they are, or into
/// what it prints: the script helpers of a backend that embeds Lua, the harnesses
/// a W3C suite of another repository is given, and the style of the formatter.
const COMPILED_IN_BY_THE_EMITTER: &[&str] = &[
    "backends/go/tests/go.sum",
    "backends/go/tests/harness/harness.go",
    "backends/kotlin/test-harness/src/main/kotlin/com/sce/http/W3CHttpTestServer.kt",
    "backends/kotlin/test-harness/src/main/kotlin/com/sce/w3c/VirtualDrive.kt",
    "backends/kotlin/test-harness/src/main/kotlin/com/sce/w3c/W3CHttpTestBase.kt",
    "backends/kotlin/test-harness/src/main/kotlin/com/sce/w3c/W3CTestBase.kt",
    "backends/python/tests/conftest.py",
    "backends/rust/tests/src/harness.rs",
    "sce/include/scripting/ecma_semantics.lua",
    "sce/include/scripting/json_builtins.lua",
    "tools/codegen/default.clang-format",
];

impl Library {
    /// The library that compiles `file` in, or `None` for the lock file, the
    /// manifests and the build script, which say what is compiled and how.
    ///
    /// What the judges compile in stands under a directory `formal`, and nothing
    /// else does: the modules and the configurations of `docs/formal` a judge lays
    /// out for a checker, the pins, the installer and the procedures of
    /// `tools/formal`, and their own module `Iteration`. What the core compiles in
    /// is the rest: the content model of the readers, the pin of the Unicode data, and
    /// the runtimes' sources its build script reads names off.
    pub fn that_compiles_in(file: &str) -> Option<Library> {
        if let Some("Cargo.lock" | "Cargo.toml" | "build.rs") = file.rsplit('/').next() {
            None
        } else if file.split('/').any(|directory| directory == "formal") {
            Some(Library::Judges)
        } else if COMPILED_IN_BY_THE_EMITTER.contains(&file) {
            Some(Library::Emitter)
        } else {
            Some(Library::Core)
        }
    }

    /// The members of [`WITNESS_FILES`] this library compiles in.
    ///
    /// Its build script copies, and so watches, these and not the whole list. Cargo
    /// compiles a crate again when its build script ran again, and a script that
    /// watched a file its own library does not compile in would compile it again
    /// for a change that is none of its own (docs/adr/0245, D5).
    pub fn files(self) -> impl Iterator<Item = &'static str> {
        WITNESS_FILES
            .iter()
            .copied()
            .filter(move |file| Library::that_compiles_in(file) == Some(self))
    }
}

/// The directory of the run-time files the binary compiles in without the
/// witness covering them, relative to the workspace root: the Jinja2 template
/// tree. [`RUN_TIME_SCHEMAS`] are the others.
///
/// A native `sce-codegen` run on a checkout of its own sources reads its
/// templates from that checkout (`SCE_TEMPLATE_DIR`,
/// `crate::locate_template_base`). So a template is an input of each
/// generation that renders it, named in that generation's depfile, and never
/// of the generator: folding the tree in here would make every template edit
/// demand a rebuild that changes nothing. The copy `crates/emit/build.rs` embeds serves a
/// run that has no such checkout: the WASM build, which has no filesystem, and
/// a run on a checkout that does not hold the generator's sources
/// (`crate::run_time_files`), whose actions name the copy by
/// [`run_time_digest_hex`] instead. Every other file of the checkout the
/// binary compiles in has to be a witness member
/// (`every_file_of_this_tree_the_binary_compiles_in_is_witnessed`).
pub const RUN_TIME_TREE: &str = "tools/codegen/templates";

/// The extension of the files of [`RUN_TIME_TREE`] a run reads, and the ones
/// `crates/emit/build.rs` embeds: a template.
pub const RUN_TIME_TEMPLATE_EXTENSION: &str = "jinja2";

/// The forge schema a run validates a document against
/// (`forge::xsd_validator`), relative to the workspace root.
pub const FORGE_SCHEMA: &str = "schemas/sce-forge.xsd";

/// The `sce:` extension schema [`FORGE_SCHEMA`] imports, beside it.
pub const FORGE_EXTENSION_SCHEMA: &str = "schemas/sce-forge-ext.xsd";

/// The schemas a run reads, relative to the workspace root: run-time files
/// as the template tree is, read from the checkout when it holds the
/// generator's sources and from the copies `src/build.rs` embeds otherwise, and
/// so no witness members either. Named one by one because `schemas` holds
/// much else no run reads.
pub const RUN_TIME_SCHEMAS: &[&str] = &[FORGE_SCHEMA, FORGE_EXTENSION_SCHEMA];

/// The directory of [`FORGE_SCHEMA`] and of the one it imports from beside it,
/// relative to the workspace root: what `SCE_SCHEMAS_DIR` names for a run on a
/// checkout of the generator's sources.
pub fn run_time_schema_directory() -> &'static str {
    FORGE_SCHEMA
        .rsplit_once('/')
        .map_or("", |(directory, _)| directory)
}

/// The witness members whose presence says that a checkout holds the
/// generator's sources: the manifest and the build script of the generator's
/// own package.
pub const SOURCE_MARKERS: &[&str] = &["sce-build/Cargo.toml", "sce-build/build.rs"];

/// Whether the checkout at `workspace_root` holds the generator's sources:
/// whether either of [`SOURCE_MARKERS`] is there. Either one is enough, so a
/// checkout that holds part of the sources is one that holds them, and its
/// missing members are refused by [`digest_hex`] rather than taken for a
/// checkout of some other project.
pub fn holds_generator_sources(workspace_root: &Path) -> bool {
    SOURCE_MARKERS
        .iter()
        .any(|marker| workspace_root.join(marker).is_file())
}

/// The directory of `$OUT_DIR` a build script copies the files of the
/// checkout its library compiles in to, each at its path from the workspace
/// root: [`Library::files`], and of the trees the kind examples, the standard
/// library and the run-time schemas for the core (`sce-build/src/build.rs`) and
/// the template tree for the emitter (`sce-build/crates/emit/build.rs`).
pub const OUT_DIR_TREE: &str = "tree";

/// Value `sce_build::GENERATOR_SOURCE_DIGEST` and
/// `sce_build::PROGRAM_SOURCE_DIGEST` carry when the build could
/// not read the witness set — a vendored crate or a release tarball with
/// no workspace `Cargo.lock` beside it. Distinct from any real digest, so
/// a consumer can tell "this binary cannot be checked" apart from "this
/// binary disagrees with the tree". Conflating those two is what
/// `gate_blamed_the_author_for_its_own_missing_tool` cost.
pub const DIGEST_UNAVAILABLE: &str = "unavailable";

/// Directory descents allowed before the walk gives up. The witness tree
/// is this repository's own source directory, so the bound exists only to
/// turn a symlink cycle into a named refusal instead of a hang.
const MAX_DESCENTS: usize = 10_000;

/// Why a witness could not be computed. Carries the offending path so the
/// caller reports which member of the set it failed on rather than
/// reporting the set.
#[derive(Debug)]
pub enum WitnessError {
    /// A member of the witness set could not be read.
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The walk exceeded [`MAX_DESCENTS`], which for a tree this shape
    /// means a symlink cycle.
    TooDeep { root: PathBuf },
}

impl std::fmt::Display for WitnessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WitnessError::Io { path, source } => {
                write!(f, "cannot read witness member {}: {source}", path.display())
            }
            WitnessError::TooDeep { root } => write!(
                f,
                "witness walk under {} exceeded {MAX_DESCENTS} directories — symlink cycle?",
                root.display()
            ),
        }
    }
}

impl std::error::Error for WitnessError {}

/// Every file in the witness set of `scope`, as paths under `workspace_root`,
/// sorted.
///
/// A build script that embeds a digest turns this into one
/// `cargo:rerun-if-changed` line per entry (`embed_source_digest` of
/// `build_support.rs`). Watching the set file-by-file is not optional: cargo watches a
/// *directory* by its mtime, which moves when a file is added or removed
/// and not when one is edited — so a directory watch would leave the
/// embedded digest describing a tree that had since changed, and the check
/// would then refuse a binary that was actually current.
pub fn witness_paths(workspace_root: &Path, scope: Scope) -> Result<Vec<PathBuf>, WitnessError> {
    Ok(collect(workspace_root, scope)?.into_keys().collect())
}

/// Hex-encoded sha256 over the contents of the witness set of `scope`.
pub fn digest_hex(workspace_root: &Path, scope: Scope) -> Result<String, WitnessError> {
    Ok(relative_digest_hex(
        workspace_root,
        collect(workspace_root, scope)?,
    ))
}

/// Hex-encoded sha256 over the generator's run-time files: every template of
/// [`RUN_TIME_TREE`] and each of [`RUN_TIME_SCHEMAS`], folded as the witness
/// is, by their paths relative to `workspace_root`.
///
/// It is the digest of the copies compiled in, the templates by
/// `crates/emit/build.rs`, which hands it to the compiler as
/// `SCE_GENERATOR_RUN_TIME_DIGEST`, and the schemas by `src/build.rs`: a run that
/// reads the embedded copies reads exactly these bytes, so an action of such a run names them by
/// this value, as it names the generator's sources by [`digest_hex`]. Its
/// schemas are placed on disk under [`run_time_schemas_digest_hex`].
pub fn run_time_digest_hex(workspace_root: &Path) -> Result<String, WitnessError> {
    let tree = workspace_root.join(RUN_TIME_TREE);
    let mut entries = BTreeMap::new();
    let mut budget = MAX_DESCENTS;
    let is_template = |path: &Path| {
        path.extension().and_then(|e| e.to_str()) == Some(RUN_TIME_TEMPLATE_EXTENSION)
    };
    walk(&tree, &tree, &is_template, &mut entries, &mut budget)?;
    entries.extend(run_time_schemas(workspace_root)?);
    Ok(relative_digest_hex(workspace_root, entries))
}

/// Hex-encoded sha256 over [`RUN_TIME_SCHEMAS`] alone, folded as
/// [`run_time_digest_hex`] folds them: what names the directory the embedded
/// copies are placed in for a validator that reads a schema by its path
/// (`crate::run_time_files::compiled_in_schema_root`). `src/build.rs` hands it to
/// the compiler as `SCE_RUN_TIME_SCHEMAS_DIGEST`, apart from the digest of all
/// run-time files, so that what validates a document asks nothing of a template.
pub fn run_time_schemas_digest_hex(workspace_root: &Path) -> Result<String, WitnessError> {
    Ok(relative_digest_hex(
        workspace_root,
        run_time_schemas(workspace_root)?,
    ))
}

/// The path and the hash of each of [`RUN_TIME_SCHEMAS`].
fn run_time_schemas(workspace_root: &Path) -> Result<BTreeMap<PathBuf, [u8; 32]>, WitnessError> {
    RUN_TIME_SCHEMAS
        .iter()
        .map(|file| {
            let path = workspace_root.join(file);
            hash_file(&path).map(|hash| (path, hash))
        })
        .collect()
}

/// The fold of `entries`, each keyed by its path relative to
/// `workspace_root`, so that the digest is a function of the files and not of
/// where they were checked out.
fn relative_digest_hex(workspace_root: &Path, entries: BTreeMap<PathBuf, [u8; 32]>) -> String {
    let relative: BTreeMap<PathBuf, [u8; 32]> = entries
        .into_iter()
        .map(|(path, hash)| {
            let key = path
                .strip_prefix(workspace_root)
                .unwrap_or(&path)
                .to_path_buf();
            (key, hash)
        })
        .collect();
    hex_encode(&hash_btreemap(&relative))
}

/// Absolute path → content hash for every member of the set of `scope`. A file
/// outside it is not read.
///
/// Keyed by the on-disk path so [`witness_paths`] can hand cargo something
/// it can watch; [`digest_hex`] re-keys by the workspace-relative path so
/// the digest is a function of the tree and not of where it was checked
/// out. A build machine holds this repository under a different prefix
/// than the machine that authored the change, and the two must agree.
fn collect(
    workspace_root: &Path,
    scope: Scope,
) -> Result<BTreeMap<PathBuf, [u8; 32]>, WitnessError> {
    let mut entries: BTreeMap<PathBuf, [u8; 32]> = BTreeMap::new();
    for file in WITNESS_FILES {
        if scope.holds(Path::new(file)) {
            let path = workspace_root.join(file);
            entries.insert(path.clone(), hash_file(&path)?);
        }
    }
    let of_scope = |path: &Path| {
        path.strip_prefix(workspace_root)
            .is_ok_and(|relative| scope.holds(relative))
    };
    for tree in WITNESS_TREES {
        if !scope.holds(Path::new(tree)) {
            continue;
        }
        let root = workspace_root.join(tree);
        let mut budget = MAX_DESCENTS;
        walk(&root, &root, &of_scope, &mut entries, &mut budget)?;
    }
    Ok(entries)
}

/// Hash into `out` each file under `current`, a directory of `root`, that `takes`
/// answers for.
fn walk(
    root: &Path,
    current: &Path,
    takes: &dyn Fn(&Path) -> bool,
    out: &mut BTreeMap<PathBuf, [u8; 32]>,
    budget: &mut usize,
) -> Result<(), WitnessError> {
    if *budget == 0 {
        return Err(WitnessError::TooDeep {
            root: root.to_path_buf(),
        });
    }
    *budget -= 1;
    let dir = fs::read_dir(current).map_err(|source| WitnessError::Io {
        path: current.to_path_buf(),
        source,
    })?;
    for entry in dir {
        let entry = entry.map_err(|source| WitnessError::Io {
            path: current.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|source| WitnessError::Io {
            path: path.clone(),
            source,
        })?;
        if kind.is_dir() {
            walk(root, &path, takes, out, budget)?;
        } else if takes(&path) {
            let hash = hash_file(&path)?;
            out.insert(path, hash);
        }
    }
    Ok(())
}

fn hash_file(path: &Path) -> Result<[u8; 32], WitnessError> {
    let bytes = fs::read(path).map_err(|source| WitnessError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(sha256_bytes(&bytes))
}

/// sha256 of a byte slice.
///
/// Lives here rather than in [`crate::forge::drift`] because `build.rs`
/// `include!`s this file and cannot reach the library — and the drift
/// module needs the identical fold, so stating it twice would put the
/// drift-header `source-hash` one careless edit away from silently
/// moving under every committed generated header.
pub fn sha256_bytes(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

/// Deterministic folding of the per-file hashes: emits a fixed-format
/// concatenation of `(len(path_bytes), path_bytes, hash_bytes)` for each
/// entry in BTreeMap order, then sha256s the result. Avoids a serde
/// crate dep and keeps the hash invariant under path-encoding (UTF-8
/// is required because BTreeMap iteration order is byte-stable on
/// `PathBuf`'s lossy str representation).
///
/// The length prefix is what makes the fold injective: without it
/// `{"ab" -> h}` and `{"a" -> ..., "b" -> ...}` could produce the same
/// byte stream.
pub(crate) fn hash_btreemap(entries: &BTreeMap<PathBuf, [u8; 32]>) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for (path, hash) in entries {
        let path_str = path.to_string_lossy();
        let path_bytes = path_str.as_bytes();
        let len = path_bytes.len() as u64;
        hasher.update(len.to_le_bytes());
        hasher.update(path_bytes);
        hasher.update(hash);
    }
    hasher.finalize().into()
}

pub fn hex_encode(bytes: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

// ── tests ─────────────────────────────────────────────────────────────
//
// `#[cfg(test)]` is stripped before name resolution in a build script, so
// this block is invisible to the `include!` in `build.rs` and may use the
// crate's dev-dependencies freely.
#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Minimal workspace carrying every named member of the witness set and
    /// one file in each of its trees.
    pub(crate) fn fake_workspace(dir: &Path) {
        for file in WITNESS_FILES {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, format!("// {file}\n")).unwrap();
        }
        fs::create_dir_all(dir.join("sce-build/src/forge")).unwrap();
        fs::write(dir.join("sce-build/src/lib.rs"), b"pub mod forge;\n").unwrap();
        fs::write(dir.join("sce-build/src/forge/mod.rs"), b"// forge\n").unwrap();
        fs::create_dir_all(dir.join("sce-build/kind-examples")).unwrap();
        fs::write(
            dir.join("sce-build/kind-examples/enum.scxml"),
            b"<scxml/>\n",
        )
        .unwrap();
        fs::create_dir_all(dir.join("stdlib/time")).unwrap();
        fs::write(dir.join("stdlib/time/a.scxml"), b"<scxml/>\n").unwrap();
        for file in a_file_of_each_tree() {
            let path = dir.join(&file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, format!("// {file}\n")).unwrap();
        }
    }

    /// One file in each of [`WITNESS_TREES`], read from the list itself so that a tree added to it
    /// is in the workspace these tests make.
    fn a_file_of_each_tree() -> impl Iterator<Item = String> {
        WITNESS_TREES
            .iter()
            .map(|tree| format!("{tree}/a_file_of_the_tree.rs"))
    }

    #[test]
    fn a_one_byte_source_edit_moves_the_digest() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        let before = digest_hex(tmp.path(), Scope::Program).unwrap();

        fs::write(tmp.path().join("sce-build/src/forge/mod.rs"), b"// forgE\n").unwrap();
        let after = digest_hex(tmp.path(), Scope::Program).unwrap();

        assert_ne!(
            before, after,
            "a changed generator source left the witness unmoved"
        );
    }

    /// The property the whole check rests on across a build machine: two
    /// checkouts of the same content at different prefixes must agree.
    ///
    /// The digest is keyed by the workspace-relative path for exactly this
    /// reason. Keyed by the absolute path it would differ between the
    /// authoring machine and the build machine on every run, which is the
    /// shape of false refusal that got the previous mtime-based attempt
    /// reverted — it too was "correct" locally and wrong across the
    /// transfer.
    #[test]
    fn the_digest_does_not_depend_on_where_the_tree_is_checked_out() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        fake_workspace(a.path());
        fake_workspace(b.path());

        assert_ne!(a.path(), b.path(), "the two checkouts must differ in path");
        assert_eq!(
            digest_hex(a.path(), Scope::Program).unwrap(),
            digest_hex(b.path(), Scope::Program).unwrap(),
            "the witness read the checkout location into the digest"
        );
    }

    /// Deletion, not edit: a source file that vanishes is the direction an
    /// edit-only probe cannot reach, and the fold's length prefix is what
    /// makes it distinguishable at all.
    #[test]
    fn removing_a_source_file_moves_the_digest() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        let before = digest_hex(tmp.path(), Scope::Program).unwrap();

        fs::remove_file(tmp.path().join("sce-build/src/forge/mod.rs")).unwrap();
        let after = digest_hex(tmp.path(), Scope::Program).unwrap();

        assert_ne!(before, after, "a deleted generator source left no trace");
    }

    #[test]
    fn adding_a_source_file_moves_the_digest() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        let before = digest_hex(tmp.path(), Scope::Program).unwrap();

        fs::write(tmp.path().join("sce-build/src/forge/new.rs"), b"").unwrap();
        let after = digest_hex(tmp.path(), Scope::Program).unwrap();

        assert_ne!(
            before, after,
            "an added generator source left the witness unmoved"
        );
    }

    /// The omission that keeps the check from refusing correct builds.
    ///
    /// Native `sce-codegen` reads the Jinja2 tree from disk per run, so an
    /// edited template is already in effect for the binary CMake invokes.
    /// Folding the template tree into this digest would demand a rebuild
    /// that changes nothing — a false refusal, and the exact reason the
    /// mtime attempt had to be reverted. A template edit is caught in the
    /// bytes it changes instead, by `--assert-unchanged`.
    #[test]
    fn editing_a_template_does_not_move_the_digest() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        let templates = tmp.path().join("tools/codegen/templates");
        fs::create_dir_all(&templates).unwrap();
        fs::write(templates.join("state_machine.jinja2"), b"{{ a }}").unwrap();
        let before = digest_hex(tmp.path(), Scope::Program).unwrap();

        fs::write(templates.join("state_machine.jinja2"), b"{{ b }}").unwrap();

        assert_eq!(
            before,
            digest_hex(tmp.path(), Scope::Program).unwrap(),
            "a template edit demanded a generator rebuild it does not need"
        );
    }

    /// A tree holding the run-time files beside the witness set: one template
    /// in each of two directories of the template tree, a file of it that is
    /// no template, and the schemas a run reads.
    fn run_time_files(dir: &Path) {
        let templates = dir.join(RUN_TIME_TREE);
        fs::create_dir_all(templates.join("rust")).unwrap();
        fs::write(templates.join("rust/state_machine.rs.jinja2"), b"{{ a }}").unwrap();
        fs::write(templates.join("license_header.jinja2"), b"// h").unwrap();
        fs::write(templates.join("README.md"), b"notes").unwrap();
        for schema in RUN_TIME_SCHEMAS {
            let path = dir.join(schema);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, format!("<!-- {schema} -->")).unwrap();
        }
    }

    /// What the witness leaves out the run-time digest names: an edited
    /// template or schema moves it, a file of the template tree that is no
    /// template (and so is not embedded) does not, and neither does where the
    /// tree is checked out.
    #[test]
    fn the_run_time_digest_names_the_templates_and_schemas_a_run_reads() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        run_time_files(a.path());
        run_time_files(b.path());
        let before = run_time_digest_hex(a.path()).unwrap();
        assert_eq!(
            before,
            run_time_digest_hex(b.path()).unwrap(),
            "the run-time digest read the checkout location"
        );
        let schemas = run_time_schemas_digest_hex(a.path()).unwrap();
        assert_eq!(schemas, run_time_schemas_digest_hex(b.path()).unwrap());

        fs::write(a.path().join(RUN_TIME_TREE).join("README.md"), b"more").unwrap();
        assert_eq!(
            before,
            run_time_digest_hex(a.path()).unwrap(),
            "a file no run reads moved the run-time digest"
        );

        let template = a
            .path()
            .join(RUN_TIME_TREE)
            .join("rust/state_machine.rs.jinja2");
        fs::write(&template, b"{{ b }}").unwrap();
        let after_template = run_time_digest_hex(a.path()).unwrap();
        assert_ne!(
            before, after_template,
            "an edited template left the run-time digest"
        );
        assert_eq!(
            schemas,
            run_time_schemas_digest_hex(a.path()).unwrap(),
            "an edited template moved the digest of the schemas"
        );

        fs::write(a.path().join(FORGE_EXTENSION_SCHEMA), b"<!-- edited -->").unwrap();
        assert_ne!(
            after_template,
            run_time_digest_hex(a.path()).unwrap(),
            "an edited schema left the run-time digest"
        );
        assert_ne!(
            schemas,
            run_time_schemas_digest_hex(a.path()).unwrap(),
            "an edited schema left the digest of the schemas"
        );
    }

    /// A checkout holds the generator's sources when it holds either marker,
    /// and one that holds neither (a consumer's) does not.
    #[test]
    fn a_checkout_holds_the_generators_sources_by_either_marker() {
        let consumer = tempfile::tempdir().unwrap();
        assert!(!holds_generator_sources(consumer.path()));
        for marker in SOURCE_MARKERS {
            let partial = tempfile::tempdir().unwrap();
            let path = partial.path().join(marker);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"").unwrap();
            assert!(holds_generator_sources(partial.path()), "{marker}");
        }
    }

    /// The core's own build script hands the compiler the digest of the
    /// run-time schemas and watches files of the tree, and nothing else: what
    /// `the_build_script_hands_the_compiler_only_what_the_tree_determines` of
    /// `tests/generator_source_witness.rs` asks of the script of `sce-build`.
    #[test]
    fn the_cores_build_script_hands_the_compiler_only_what_the_tree_determines() {
        let root = Path::new(crate::PACKAGE_DIR).join("..");
        let schemas = run_time_schemas_digest_hex(&root).expect("the schemas are readable");
        crate::test_build_instructions::BuildScript {
            out_dir: Path::new(env!("OUT_DIR")),
            package: &Path::new(crate::PACKAGE_DIR).join("src"),
            root: &root,
            derived: &[("SCE_RUN_TIME_SCHEMAS_DIGEST", &schemas)],
            inputs: &Library::Core
                .files()
                .chain(CORE_TREES.iter().copied())
                .chain(RUN_TIME_SCHEMAS.iter().copied())
                .chain([RUN_TIME_TREE])
                .collect::<Vec<_>>(),
        }
        .says_only_what_the_tree_determines();
    }

    /// The members of [`WITNESS_TREES`] the core compiles in beside its sources.
    const CORE_TREES: [&str; 2] = ["sce-build/kind-examples", "stdlib"];

    /// A build script copies, and so watches, what its library compiles in, and
    /// not the files that say what is compiled and how: each of the others is the
    /// one library's that names it.
    #[test]
    fn a_build_script_copies_no_manifest() {
        let copied: Vec<&str> = [Library::Core, Library::Emitter, Library::Judges]
            .into_iter()
            .flat_map(Library::files)
            .collect();
        for file in WITNESS_FILES {
            let says_how = ["Cargo.lock", "/Cargo.toml", "/build.rs"]
                .iter()
                .any(|end| file.ends_with(end));
            let times = copied.iter().filter(|copy| *copy == file).count();
            assert_eq!(times, usize::from(!says_how), "{file}");
        }
        for (file, library) in [
            ("docs/formal/AppendixD.tla", Library::Judges),
            ("sce/src/parsing/scxml_content_model.json", Library::Core),
        ] {
            assert_eq!(Library::that_compiles_in(file), Some(library), "{file}");
        }
        for file in COMPILED_IN_BY_THE_EMITTER {
            assert!(copied.contains(file), "{file} is no member of the witness");
        }
    }

    /// `build.rs` turns this list into the `cargo:rerun-if-changed` set. If
    /// it named fewer files than the digest folds, an edit to the
    /// difference would leave the embedded digest describing a tree that
    /// had moved — and the check would then refuse a current generator.
    #[test]
    fn every_file_the_digest_folds_is_a_file_the_build_watches() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());

        let watched = witness_paths(tmp.path(), Scope::Program).unwrap();
        let mut expected: Vec<PathBuf> = WITNESS_FILES
            .iter()
            .copied()
            .chain([
                "sce-build/src/lib.rs",
                "sce-build/src/forge/mod.rs",
                "sce-build/kind-examples/enum.scxml",
                "stdlib/time/a.scxml",
            ])
            .map(str::to_string)
            .chain(a_file_of_each_tree())
            .map(|p| tmp.path().join(p))
            .collect();
        expected.sort();

        assert_eq!(watched, expected);

        // Every watched path must move the digest when it changes —
        // the list is a claim about causation, not a directory listing.
        for path in &watched {
            let before = digest_hex(tmp.path(), Scope::Program).unwrap();
            let original = fs::read(path).unwrap();
            let mut edited = original.clone();
            edited.push(b'!');
            fs::write(path, &edited).unwrap();
            assert_ne!(
                before,
                digest_hex(tmp.path(), Scope::Program).unwrap(),
                "{} is watched but does not contribute to the digest",
                path.display()
            );
            fs::write(path, &original).unwrap();
        }
    }

    /// A judge's source, the module it compiles in and the crate a trace is
    /// checked by are the program's and none of the generation's; what the
    /// generation is compiled from moves both, the runtime's source the core
    /// reads names off among it.
    #[test]
    fn the_digest_of_the_generation_leaves_out_what_only_a_judge_is_made_of() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        let write = |file: &str, text: &str| {
            let path = tmp.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
        };
        let digests = || {
            [Scope::Program, Scope::Generation].map(|scope| digest_hex(tmp.path(), scope).unwrap())
        };
        for (file, of_the_generation) in [
            ("sce-build/crates/commands/src/cli/mod.rs", true),
            ("sce-build/crates/emit/src/lib.rs", true),
            ("sce-build/crates/one_added_later/src/lib.rs", true),
            ("sce-build/src/forge/mod.rs", true),
            ("stdlib/time/a.scxml", true),
            ("backends/rust/decimal/src/lib.rs", true),
            ("backends/rust/runtime/src/policy.rs", true),
            ("sce-codegen-build/src/lib.rs", true),
            ("sce-build/build.rs", false),
            ("sce-build/crates/facade/cli/judges.rs", false),
            ("sce-build/crates/formal/src/lib.rs", false),
            ("sce-build/crates/ttcn3-names/src/lib.rs", false),
            ("backends/rust/runtime/src/lib.rs", false),
            ("docs/formal/AppendixD.tla", false),
            ("tools/formal/toolchain.json", false),
            ("unicode/pin.toml", true),
        ] {
            write(file, "// before\n");
            let before = digests();
            write(file, "// after\n");
            let after = digests();
            assert_ne!(before[0], after[0], "{file} left the program's digest");
            assert_eq!(
                before[1] != after[1],
                of_the_generation,
                "{file} and the generation's digest"
            );
            let listed = witness_paths(tmp.path(), Scope::Generation)
                .unwrap()
                .contains(&tmp.path().join(file));
            assert_eq!(listed, of_the_generation, "{file} among what is watched");
        }
    }

    /// What stands beside the generation is named as the witness names it, or as a
    /// directory below one of its trees: a wider name is a directory of files the
    /// digest is not of, which every reader of a build script takes for its input.
    #[test]
    fn what_stands_beside_the_generation_is_named_as_a_member_is() {
        let wider: Vec<&str> = BESIDE_THE_GENERATION
            .iter()
            .filter(|beside| {
                !WITNESS_FILES.contains(beside)
                    && !WITNESS_TREES
                        .iter()
                        .any(|tree| Path::new(beside).starts_with(tree))
            })
            .copied()
            .collect();
        assert!(
            wider.is_empty(),
            "no member of the witness, and below none of its trees: {wider:?}"
        );
    }

    /// A standard document is resolved from the copy embedded in the
    /// binary, so an edit to one must demand a rebuild the way an edit to
    /// a generator source does.
    #[test]
    fn editing_a_standard_document_moves_the_digest() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        let before = digest_hex(tmp.path(), Scope::Program).unwrap();

        fs::write(tmp.path().join("stdlib/time/a.scxml"), b"<scxml />\n").unwrap();

        assert_ne!(
            before,
            digest_hex(tmp.path(), Scope::Program).unwrap(),
            "an edited standard document left the witness unmoved"
        );
    }

    #[test]
    fn a_missing_witness_member_is_named_rather_than_skipped() {
        let tmp = tempfile::tempdir().unwrap();
        fake_workspace(tmp.path());
        fs::remove_file(tmp.path().join("Cargo.lock")).unwrap();

        let err = digest_hex(tmp.path(), Scope::Program)
            .expect_err("a vanished member must not fold to a digest");
        assert!(
            err.to_string().contains("Cargo.lock"),
            "error names the set instead of the member: {err}"
        );
    }

    /// The fold is injective over its keys. Without the length prefix
    /// `{"ab" -> h}` and a two-entry map splitting the same bytes would
    /// hash alike, and a rename could pass unnoticed.
    #[test]
    fn the_fold_separates_a_key_from_its_split() {
        let one: BTreeMap<PathBuf, [u8; 32]> =
            [(PathBuf::from("ab"), [7u8; 32])].into_iter().collect();
        let two: BTreeMap<PathBuf, [u8; 32]> = [
            (PathBuf::from("a"), [7u8; 32]),
            (PathBuf::from("b"), [7u8; 32]),
        ]
        .into_iter()
        .collect();

        assert_ne!(hash_btreemap(&one), hash_btreemap(&two));
    }

    /// This repository's own tree is the input the check runs against in
    /// production; a digest that cannot be taken of it is a check that
    /// never runs.
    #[test]
    fn this_repository_yields_a_digest() {
        let root = Path::new(crate::PACKAGE_DIR).join("..");
        let digest = digest_hex(&root, Scope::Program)
            .expect("the workspace this crate lives in is the witness");
        assert_eq!(digest.len(), 64, "digest is not a sha256 hex string");
        assert_ne!(digest, DIGEST_UNAVAILABLE);
        assert_eq!(
            digest,
            digest_hex(&root, Scope::Program).unwrap(),
            "two reads of one unchanged tree disagreed"
        );
    }
}
