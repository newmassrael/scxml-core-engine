// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `check` must be askable for the interpretation `generate` will be
// given, and must reach the same verdict under it.
//
// `cli_orchestrate_check_parity.rs` pins the document-set half of this:
// a flag `check` accepts on that route must exist on `orchestrate`. This
// file pins the single-document half, which is the other direction — a
// flag `generate` reads INTO the model every backend renders must exist
// on `check`, or `check` answers about a document nobody builds.
//
// The defect that produced this file, measured on
// `examples/ai_loop/ai_loop.scxml` (nine `<send type="x-sce-host">`
// sites, built with `--host-processor x-sce-host` by three CMake
// targets):
//
//     check    -l {rust,cpp,c11,kotlin,go,python}        -> ok, all six
//     generate -l {c11,kotlin,go,python} --host-processor -> exit 7
//
// `--host-processor` and `--host-invoker` existed on `generate` and not
// on `check`, so the interpretation the build uses was unspellable to
// the command whose whole contract is "reaches the same verdict
// `generate` would". `check` reported six backends able to lower a
// document four of them refuse. Not a disagreement about a document — a
// verdict that was unreachable, the same shape the sibling gate found
// going the other way.
//
// The gate is asked of the binary, not of the source: clap's own help
// enumerates the flags, so a flag added to `generate` and forgotten here
// fails the classification test rather than passing silently. And the
// `Emission` classification is not taken on trust — every flag claiming
// it is probed, and a flag that moves a verdict while claiming to touch
// only what is written fails.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::emitting;
use sce_build::forge::model::ForgeKind;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Scoped scratch directory under `target/`; removed on drop.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(label: &str) -> Self {
        let dir = common::scratch::directory(label);
        Self(dir)
    }
    fn path(&self) -> String {
        self.0.to_str().expect("utf-8 scratch path").to_string()
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str]) -> Run {
    let out = Command::new(sce_codegen_bin())
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("sce-codegen runs");
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// Long flags a subcommand declares, read off its own help.
fn long_flags(subcommand: &str) -> Vec<String> {
    long_flags_of(&[subcommand])
}

/// Long flags the command `command` names declares, a subcommand of a
/// subcommand by each word, read off its own help.
fn long_flags_of(command: &[&str]) -> Vec<String> {
    let subcommand = command.join(" ");
    let mut arguments = command.to_vec();
    arguments.push("--help");
    let out = run(&arguments);
    assert!(
        out.code == 0 && out.stdout.len() > 200,
        "`{subcommand} --help` did not render (exit {})",
        out.code,
    );
    let re = regex::Regex::new(r"(?m)^\s+(?:-\w,\s+)?(--[a-z0-9-]+)").expect("flag pattern");
    let mut flags: Vec<String> = re
        .captures_iter(&out.stdout)
        .map(|c| c[1].to_string())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    flags.sort();
    flags
}

/// What a `generate` flag reaches.
#[derive(PartialEq, Eq, Debug)]
enum Reach {
    /// Read into the model or the compile options every backend renders
    /// from: it can change whether a backend accepts the document, so
    /// `check` must be able to be told it.
    Verdict,
    /// Changes only what is WRITTEN — a path, a name, a formatting pass.
    /// `check` writes nothing by construction, so it needs no
    /// counterpart. Held to account by `an_emission_flag_does_not_move_a_verdict`.
    Emission,
    /// Meaningful only alongside `--deploy`, and on `check` a `--deploy`
    /// run is routed to the document-set path whose reference producer
    /// is `orchestrate` — which carries neither flag. The pair is
    /// consistent there, and the sibling gate is the one that watches
    /// that route.
    DeployRoute,
    /// Makes the run compare what it would write with the files on disk
    /// instead of writing them. It reaches the disk and never the document,
    /// and `check` writes nothing, so it has nothing to compare and needs no
    /// counterpart. Not `Emission`: its exit status is SUPPOSED to depend on
    /// what is on disk, so the probe that holds Emission still — two runs
    /// into two fresh directories — would fail it for doing its job. Held to
    /// account by `a_comparison_flag_moves_the_verdict_only_by_the_disk`
    /// instead: over the tree the same generation just wrote, it exits as
    /// that generation did.
    Comparison,
}

struct FlagFacts {
    flag: &'static str,
    reach: Reach,
    /// Arguments that exercise this flag, for the `Emission` probe.
    ///
    /// Three tokens are substituted by the probe, so a flag that needs a path
    /// can be exercised without a static one that would write into the tree:
    /// `{probe_dir}` becomes the run's scratch directory (which exists),
    /// `{probe_file}` a path inside it, and `{fixture_dir}` the directory
    /// the probed document lives in — a root no other test writes under. A
    /// flag needing a file to READ names a real one instead — `run` works
    /// from the repo root.
    ///
    /// `None` skips the probe and must say why in `why`. Only `--help` may
    /// do so, and `an_emission_flag_does_not_move_a_verdict` pins that list
    /// to exactly `--help` so a later flag cannot join it silently.
    probe: Option<&'static [&'static str]>,
    /// Backend the probe runs against — a prefix flag only reaches its
    /// own language's emitter.
    probe_lang: &'static str,
    why: &'static str,
}

const fn f(
    flag: &'static str,
    reach: Reach,
    probe: Option<&'static [&'static str]>,
    probe_lang: &'static str,
    why: &'static str,
) -> FlagFacts {
    FlagFacts {
        flag,
        reach,
        probe,
        probe_lang,
        why,
    }
}

/// Every long flag `generate` declares, and what it reaches.
///
/// `--help` is listed too: clap renders it like any other flag and the
/// coverage assertion compares whole sets, so leaving it out would make
/// the set comparison fail for a flag nobody wrote.
const GENERATE_FLAGS: &[FlagFacts] = &[
    f(
        "--as-child",
        Reach::Emission,
        Some(&["--as-child", "--parent-stem", "p"]),
        "rust",
        "names the artifact's role in an emitted file set (a synth-invoke \
         child of `--parent-stem`); the one model bit it sets widens what is \
         emitted and refuses nothing",
    ),
    f(
        "--assert-unchanged",
        Reach::Comparison,
        Some(&["--assert-unchanged"]),
        "rust",
        "compares what the run would write with the files on disk and writes \
         nothing — the §6.2.6 drift check done on content",
    ),
    f(
        "--c-symbol-prefix",
        Reach::Emission,
        Some(&["--c-symbol-prefix", "acme_"]),
        "c11",
        "prefixes emitted C symbols",
    ),
    f(
        "--children",
        Reach::Emission,
        Some(&["--children"]),
        "rust",
        "generates, in the same run, the child documents the run writes; each \
         is judged by the `generate` of its own document, so the parent's \
         verdict is the one `check` reaches",
    ),
    f(
        "--const-fold-budget",
        Reach::Verdict,
        None,
        "rust",
        "a `<sce:fold>` exceeding the budget is refused — the sibling gate \
         measures exactly that on `algorithm_crc16_table.scxml`",
    ),
    f(
        "--cpp-namespace-prefix",
        Reach::Emission,
        Some(&["--cpp-namespace-prefix", "acme"]),
        "cpp",
        "prefixes the emitted C++ namespace",
    ),
    f(
        "--cross-lowering",
        Reach::Emission,
        Some(&["--cross-lowering", "table"]),
        "rust",
        "chooses whether a Rust codec's crossing of an arm a build leaves out is \
         printed or its program's words (docs/adr/0072, amendment of 2026-12-15, \
         section H); either reads past every frame alike, so what is written \
         changes and what is accepted does not, and it is ignored for other \
         languages, so `check` needs no counterpart",
    ),
    f(
        "--deploy",
        Reach::Verdict,
        None,
        "rust",
        "the deploy topology decides whether a machine's transports resolve; \
         present on `check`, where it also selects the producer being \
         mirrored",
    ),
    f(
        "--emit",
        Reach::Emission,
        Some(&["--emit", "include"]),
        "rust",
        "the form the files are written in (docs/adr/0111, D6): the include \
         form leaves out a unit's tests unless `--test-vectors` asks for them \
         and writes a declaration beside each unit, and what is accepted does \
         not change, so `check` needs no counterpart",
    ),
    f(
        "--emit-ast",
        Reach::Emission,
        Some(&["--emit-ast", "{probe_file}"]),
        "rust",
        "writes the analyzed model to a FILE — `{probe_file}`, not \
         `{probe_dir}`, and the first draft of this probe got that wrong. \
         Handed a directory the command exits 20 (\"Is a directory\"), which \
         the probe reported as the flag moving a verdict. The binding is \
         called `emit_ast_dir` in `sce_codegen.rs`, so the name is what misled \
         it. `codegen_ast_envelope` measures what lands there; this measures \
         that asking for the emit does not move the verdict",
    ),
    f(
        "--error-format",
        Reach::Verdict,
        None,
        "rust",
        "selects how a diagnostic is rendered, not whether there is one; on \
         `check` regardless, since a consumer parsing one command's JSON \
         parses the other's",
    ),
    f(
        "--extern",
        Reach::Verdict,
        None,
        "rust",
        "names where an imported document's unit lives (docs/adr/0174): a \
         path the backend cannot spell, a document no importer names so and a \
         name no document of the run imports are refused, so the same \
         document is accepted or not by it; present on `check`",
    ),
    f(
        "--features",
        Reach::Verdict,
        None,
        "rust",
        "selects the variant of a gated statechart the run reads (ADR 0057 \
         §6): a selection the model does not admit is refused, and a gated \
         document is refused without one, so the same document is accepted or \
         not by it",
    ),
    f(
        "--format-style",
        Reach::Emission,
        Some(&["--format-style", ".clang-format"]),
        "cpp",
        "points at a style file for the C++ post-pass. The probe names this \
         repository's own `.clang-format` — `run` sets the working directory \
         to the repo root, so a real style file is already on disk and the \
         probe needs no fixture of its own",
    ),
    f(
        "--go-module-prefix",
        Reach::Verdict,
        None,
        "go",
        "a Go `<sce:import>` without it is refused — measured by \
         `cli_orchestrate_check_parity`",
    ),
    f(
        "--help",
        Reach::Emission,
        None,
        "rust",
        "clap's own; prints and exits, reads no document",
    ),
    f(
        "--host-invoker",
        Reach::Verdict,
        None,
        "rust",
        "claims `<invoke type>` sites for the host and is refused by a backend \
         with no invoker registry",
    ),
    f(
        "--host-processor",
        Reach::Verdict,
        None,
        "rust",
        "claims `<send type>` sites for the host and is refused by a backend \
         with no `<send>` dispatch registry — measured below",
    ),
    f(
        "--include-dir",
        Reach::Verdict,
        None,
        "rust",
        "resolves `<xi:include>` / `<sce:use>` fragments by name; one that \
         resolves nowhere is a parse refusal",
    ),
    f(
        "--inline-encode",
        Reach::Emission,
        Some(&["--inline-encode"]),
        "rust",
        "marks the functions that write each Rust codec inline (docs/adr/0061); \
         what is written changes and what is accepted does not, and it is \
         ignored for other languages, so `check` needs no counterpart",
    ),
    f(
        "--inline-decode",
        Reach::Emission,
        Some(&["--inline-decode"]),
        "rust",
        "marks the functions that read each Rust codec body inline instead of out \
         of line (docs/adr/0136); what is written changes and what is accepted \
         does not, and it is ignored for other languages, so `check` needs no \
         counterpart",
    ),
    // The probe names a codec of the set it generates, and that set holds one
    // only where a codec document is named beside the probed statechart, which
    // imports none: the flag is a set's (`--with-imports`), and a name of no
    // codec of the set is refused by design (docs/adr/0139). The codec is
    // generated as `--with-imports` generates it alone, so the verdict held
    // still is the statechart's and the codec's together.
    f(
        "--inline-decode-for",
        Reach::Emission,
        Some(&[
            "--with-imports",
            "--inline-decode-for",
            "codec_simple_frame",
            "tests/forge/resources/codec_simple_frame.scxml",
        ]),
        "rust",
        "prints the bodies the hot path of a Rust set reads in forms held in place, \
         which their hot sites call (docs/adr/0139, docs/adr/0140); what is written \
         changes and what is accepted does not, and it is ignored for other \
         languages, so `check` needs no counterpart. A name that is no codec of the \
         set, or names two, is refused before anything is written, which is a \
         refusal of the build's argument, not of a document",
    ),
    // The probe names the chain of a codec generated with its view, which
    // alone walks one, and a list of hot roots that names no codec
    // (docs/adr/0225, D7).
    f(
        "--inline-chain",
        Reach::Emission,
        Some(&[
            "--with-imports",
            "--views",
            "--inline-decode-for",
            "--inline-chain",
            "codec_walks_one_h.extensions",
            "tests/forge/resources/codec_walks_one_h.scxml",
        ]),
        "rust",
        "reads the last entry of a chain a Rust set names at its site before the \
         one walk its set shares (docs/adr/0225, D7); what is written \
         changes and what is accepted does not, and it is ignored for other \
         languages, so `check` needs no counterpart. A name that is no chain of a \
         codec's view is refused before anything is written, as a name of the hot \
         roots is",
    ),
    // The probe gives the list of hot roots naming no codec, which is a list
    // too, and keeps the one codec of the set printed (docs/adr/0180, D1).
    f(
        "--printed",
        Reach::Emission,
        Some(&[
            "--with-imports",
            "--inline-decode-for",
            "--printed",
            "codec_simple_frame",
            "tests/forge/resources/codec_simple_frame.scxml",
        ]),
        "rust",
        "keeps the codecs a Rust set names printed off its hot path rather than \
         tables of their values' layouts (docs/adr/0180, D1); what is written \
         changes and what is accepted does not, and it is ignored for other \
         languages, so `check` needs no counterpart. A name that is no codec of the \
         set, or names two, is refused before anything is written, as a name of the \
         hot roots is",
    ),
    f(
        "--cold-codecs",
        Reach::Emission,
        Some(&[
            "--with-imports",
            "--inline-decode-for=",
            "--cold-codecs",
            "smaller",
            "tests/forge/resources/codec_simple_frame.scxml",
        ]),
        "rust",
        "chooses the form of a Rust set's codecs off its hot path: tables, printed, \
         or the smaller by the size model (docs/adr/0180, D1; docs/adr/0203); what \
         is written changes and what is accepted does not, and it is ignored for \
         other languages, so `check` needs no counterpart",
    ),
    f(
        "--limit",
        Reach::Verdict,
        None,
        "rust",
        "moves every bound that carries the name it is given, so a list the \
         machine holds can come out smaller than what an algorithm it calls \
         returns, which is a refusal; global, so `check` carries it too — \
         measured by `a_limit_moves_every_bound_that_names_it`",
    ),
    f(
        "--limits",
        Reach::Verdict,
        None,
        "rust",
        "names the file a build writes its limits in once, each read as \
         `--limit` gives one and so moving a verdict as it does; global, so \
         `check` carries it too — measured by \
         `every_command_reads_the_limits_one_file_holds`",
    ),
    f(
        "--type-arg",
        Reach::Verdict,
        None,
        "rust",
        "binds a type parameter of the generic document read, refused where \
         no parameter takes it (docs/adr/0166, D6); global, so `check` \
         carries it too — measured by \
         `a_document_declares_its_parameters_and_an_import_passes_their_arguments`",
    ),
    f(
        "--bound-arg",
        Reach::Verdict,
        None,
        "rust",
        "binds a bound parameter of the generic document read, as \
         `--type-arg` binds a type parameter (docs/adr/0166, D6)",
    ),
    f(
        "--algorithm-arg",
        Reach::Verdict,
        None,
        "rust",
        "binds an algorithm parameter of the generic document read, as \
         `--type-arg` binds a type parameter (docs/adr/0166, D6)",
    ),
    // ⚠ Rooted at the fixture's own directory, not `.`: the source hash
    // covers every `*.scxml` under the root, and at the repository root
    // that set includes the documents other tests write while this one
    // runs — under a parallel runner the hash saw the set change mid-read
    // and failed the probe (measured 2026-09-21 with cargo-nextest).
    f(
        "--input-root",
        Reach::Emission,
        Some(&["--input-root", "{fixture_dir}"]),
        "rust",
        "roots the §synth-6.2.6 source-hash the emitted file carries",
    ),
    f(
        "--kotlin-package-prefix",
        Reach::Emission,
        Some(&["--kotlin-package-prefix", "acme"]),
        "kotlin",
        "prefixes the emitted Kotlin package",
    ),
    f(
        "--language",
        Reach::Verdict,
        None,
        "rust",
        "names the backend whose verdict is being asked for",
    ),
    f(
        "--lint",
        Reach::Verdict,
        None,
        "rust",
        "the design-time lints reject legal SCXML — `cli_lint_parity` measures \
         that the two commands run the same call",
    ),
    f(
        "--no-format",
        Reach::Emission,
        Some(&["--no-format"]),
        "cpp",
        "disables the clang-format post-pass on already-emitted C++",
    ),
    f(
        "--no-std",
        Reach::Verdict,
        None,
        "rust",
        "validates the document against the `no_std` runtime variant, which \
         refuses constructs the std one accepts",
    ),
    f(
        "--output-dir",
        Reach::Emission,
        Some(&[]),
        "rust",
        "where artifacts are written; `check` writes nothing, which is its \
         contract rather than a gap. The probe adds no argument BECAUSE the \
         comparison already varies exactly this flag: the harness spells \
         `--output-dir` for both runs and hands them different directories, \
         so equal exit codes are the Emission claim for this flag and nothing \
         else",
    ),
    f(
        "--owned-origin",
        Reach::Emission,
        Some(&["--owned-origin"]),
        "rust",
        "adds the origin-aware owned projection to the Rust output; what is \
         accepted is unchanged, since a parent whose element was not generated \
         the same way fails in the host compiler, not in the generator",
    ),
    f(
        "--parent-stem",
        Reach::Emission,
        Some(&["--as-child", "--parent-stem", "p"]),
        "rust",
        "names the parent an emitted child file belongs to",
    ),
    f(
        "--partition",
        Reach::DeployRoute,
        None,
        "rust",
        "selects one partition of a deploy topology",
    ),
    f(
        "--plan",
        Reach::Emission,
        Some(&["--plan"]),
        "rust",
        "runs the generation in memory and prints the paths it would write \
         instead of writing them; the run is refused exactly where the plain \
         one is, so `check` needs no counterpart",
    ),
    f(
        "--plan-children",
        Reach::Emission,
        Some(&["--plan", "--plan-children"]),
        "rust",
        "adds to a plan the files the generation of each child document the \
         run writes would produce; it reads the document no differently, so \
         `check` needs no counterpart",
    ),
    f(
        "--plan-machines",
        Reach::Emission,
        Some(&["--plan", "--plan-machines"]),
        "rust",
        "adds to a plan the machine name of each planned generation's \
         statechart, the name the parse already gave the model; it reads the \
         document no differently, so `check` needs no counterpart",
    ),
    f(
        "--reads",
        Reach::Emission,
        Some(&["--plan", "--reads", "{probe_file}"]),
        "rust",
        "writes beside a run the list of the files it read, which a build \
         keeps to tell when a plan is still current and an action cache keys \
         a generation on; it reads the document no differently, so `check` \
         needs no counterpart",
    ),
    f(
        "--platform-class",
        Reach::Verdict,
        None,
        "rust",
        "names the `platform.class` of the machine the document is generated \
         for where no deployment places it, and a `segmented` queue is refused \
         on `mcu` (`queue/segmented-needs-alloc`) and lowered on `ap`, so the \
         same document is accepted by one class and refused by the other — \
         measured by `check_and_generate_agree_about_a_platform_class`",
    ),
    f(
        "--plan-requires",
        Reach::Emission,
        Some(&["--plan", "--plan-requires"]),
        "rust",
        "adds to a plan what the machines of each planned generation need \
         linked, as the backend decided while rendering them; it reads the \
         document no differently, so `check` needs no counterpart",
    ),
    f(
        "--profile",
        Reach::Verdict,
        None,
        "rust",
        "holds the design to the owner's authoring profile, and a design that \
         departs from it is REFUSED as a `profile/*` record: it moves whether \
         the document is accepted, so `check --profile` exists and reaches the \
         same verdict. The unit that judges a design under a profile is shared \
         by both subcommands (`judge_under_profile`), and \
         `an_authoring_profile_holds_a_design_to_what_its_owner_asked` runs it \
         through `check`, `generate` and `orchestrate`",
    ),
    f(
        "--script-engine",
        Reach::Verdict,
        None,
        "rust",
        "names the language the generated machine hands its script engine, and \
         a backend that cannot emit for it REFUSES — `rust` asked for \
         `ecmascript` has no source-emitting template arm, and `cpp` asked for \
         `lua` is refused while any site still hands the engine the author's \
         text. It also moves the manifest's `script_engine_language`, which is \
         what a host reads to know which engine to supply",
    ),
    f(
        "--source-root",
        Reach::Emission,
        Some(&["--source-root", "."]),
        "rust",
        "roots the `// From:` provenance line; on `check` anyway as a global",
    ),
    f(
        "--strict-unresolved",
        Reach::Verdict,
        None,
        "rust",
        "turns an `<sce:unresolved>` placeholder into a refusal",
    ),
    f(
        "--target-machine",
        Reach::Verdict,
        None,
        "rust",
        "the machine of `--deploy` a queue document is resolved against: its \
         deploy keys and the target's atomics (`platform.atomic_rmw_width`), \
         which decide whether the C11 backend can build the queue at all, and \
         the deploy key of a broadcast log's retention; \
         present on `check` and `orchestrate`, on whose document-set route the \
         same resolution runs",
    ),
    f(
        "--test-vectors",
        Reach::Emission,
        Some(&["--emit", "include", "--test-vectors"]),
        "rust",
        "keeps in the include form the tests a unit's `<sce:test-vector>` rows \
         write, each declared for a test build beside its unit \
         (docs/adr/0111, D6); the rows are judged whether the tests are \
         written or not, so what is accepted does not change and `check` \
         needs no counterpart",
    ),
    f(
        "--timings",
        Reach::Emission,
        Some(&["--timings", "{probe_file}"]),
        "rust",
        "writes where the generation's time went into the file it names and \
         nothing else (sce_build::timings): the generated files, the manifest \
         and the exit status are the same with it or without it",
    ),
    f(
        "--transition-tables",
        Reach::Emission,
        Some(&["--transition-tables"]),
        "rust",
        "prints what a configured Rust statechart selects and does as tables it walks \
         (docs/adr/0168); what is written changes and what is accepted does not, and \
         it is ignored for other languages, so `check` needs no counterpart",
    ),
    f(
        "--transport-only",
        Reach::DeployRoute,
        None,
        "rust",
        "emits a deploy topology's transport layer without its machine",
    ),
    f(
        "--views",
        Reach::Emission,
        Some(&["--views"]),
        "rust",
        "adds a `{Codec}View` to each Rust codec (docs/adr/0049); what is \
         accepted is unchanged, since a view of a parent whose element was not \
         generated the same way fails in the host compiler, not in the generator",
    ),
    f(
        "--with-imports",
        Reach::Emission,
        Some(&["--with-imports"]),
        "rust",
        "generates, beside the document, every document it reaches through its \
         imports and candidates, each as `generate` generates it alone and so \
         with the verdict `check` gives that document; the named document's \
         own verdict does not move, and a document with no reference is \
         generated alone",
    ),
    f(
        "--workspace-root",
        Reach::Emission,
        Some(&["--workspace-root", "."]),
        "rust",
        "global, for `verify-generator`, which judges the binary against the \
         checkout it names; `generate` reads nothing through it. It pinned the \
         root of the header's `template-hash` until that was retired, and \
         never the template tree, which `SCE_TEMPLATE_DIR` and the build's \
         own location resolve. The probe names the repository root — `run` \
         works from there",
    ),
    f(
        "--write-deps",
        Reach::Emission,
        Some(&["--write-deps", "{probe_file}"]),
        "rust",
        "writes a CMake depfile. `codegen_depfile_content` measures the \
         file's content; this measures that asking for it does not move the \
         verdict",
    ),
];

/// The canonical §scxml-6.2.5 host-served fixture: one `<send
/// type="x-sce-host">` with a `<param>`, one ordinary `<send>` beside it
/// as the false-positive guard.
const HOST_FIXTURE: &str =
    "sce-build/tests/fixtures/host_processor/statechart_host_processor.scxml";
const DECLARED_TYPE: &str = "x-sce-host";

/// Every backend `generate` and `check` both route to, as `--language` names
/// it. A backend that emits nothing yet is served by `check` alone, which
/// refuses it, so there is no `generate` verdict to compare it with
/// (`a_backend_with_no_emitter_is_refused`).
fn backends() -> impl Iterator<Item = &'static str> {
    emitting(ForgeKind::Statechart).map(|language| language.canonical_name())
}

/// Enough flags must reach the comparison for a clean result to mean
/// anything. Measured when this gate was written: `generate` declares 27
/// long flags, 11 of them verdict-bearing.
const MIN_GENERATE_FLAGS: usize = 20;
const MIN_VERDICT_FLAGS: usize = 8;

#[test]
fn every_generate_flag_is_classified() {
    let declared = long_flags("generate");
    assert!(
        declared.len() >= MIN_GENERATE_FLAGS,
        "read only {} long flag(s) off `generate --help` (floor {}); the help \
         scraper is broken, not the CLI — a clean result would prove nothing",
        declared.len(),
        MIN_GENERATE_FLAGS,
    );

    let classified: std::collections::BTreeSet<&str> =
        GENERATE_FLAGS.iter().map(|f| f.flag).collect();
    let declared_set: std::collections::BTreeSet<&str> =
        declared.iter().map(String::as_str).collect();

    let unclassified: Vec<&&str> = declared_set.difference(&classified).collect();
    assert!(
        unclassified.is_empty(),
        "`generate` declares {unclassified:?}, which this file does not \
         classify. Decide what the flag reaches: `Verdict` if it is read into \
         the model or the compile options a backend renders from — then it \
         must exist on `check` — `Emission` if it only changes what is \
         written, `DeployRoute` if it is meaningful only under `--deploy`.",
    );

    let stale: Vec<&&str> = classified.difference(&declared_set).collect();
    assert!(
        stale.is_empty(),
        "this file classifies {stale:?}, which `generate` no longer declares; \
         a removed flag leaves a rule nothing enforces",
    );
}

#[test]
fn check_carries_every_verdict_bearing_generate_flag() {
    let check_flags = long_flags("check");
    let verdict_bearing: Vec<&FlagFacts> = GENERATE_FLAGS
        .iter()
        .filter(|f| f.reach == Reach::Verdict)
        .collect();
    assert!(
        verdict_bearing.len() >= MIN_VERDICT_FLAGS,
        "only {} flag(s) classified verdict-bearing (floor {}); the table has \
         been emptied rather than the CLI made consistent",
        verdict_bearing.len(),
        MIN_VERDICT_FLAGS,
    );

    let missing: Vec<String> = verdict_bearing
        .iter()
        .filter(|f| !check_flags.iter().any(|c| c == f.flag))
        .map(|f| format!("{} ({})", f.flag, f.why))
        .collect();
    assert!(
        missing.is_empty(),
        "`generate` reads these into the model every backend renders from, \
         and `check` cannot be told any of them:\n  {}\n`check`'s contract is \
         that it reaches the verdict `generate` would; a verdict it cannot be \
         asked for is one it cannot reach.\ncheck flags: {check_flags:?}",
        missing.join("\n  "),
    );
}

/// What the model of a statechart is of, said of a flag of `generate` that
/// moves a verdict.
#[derive(PartialEq, Eq, Debug)]
enum ModelReach {
    /// It moves what the statechart is, and the model is of the machine as
    /// built (docs/adr/0156, D17): every command that reads a statechart for
    /// its model takes it, by the flag or in the declaration
    /// [`MODEL_READERS`] names.
    Statechart,
    /// It moves which lane takes the document, what a gate the build adds
    /// says of it, the instance of a generic document, or which part of a
    /// deployment is generated: nothing a model of one statechart is of. The
    /// entry says which.
    Build,
}

/// Every flag of `generate` that moves a verdict ([`Reach::Verdict`] and
/// [`Reach::DeployRoute`]), and what the model is of it.
const MODEL_FLAGS: &[(&str, ModelReach, &str)] = &[
    (
        "--const-fold-budget",
        ModelReach::Build,
        "the budget of the generator's own folding: past it the build is \
         refused, and the document is what it was",
    ),
    (
        "--deploy",
        ModelReach::Statechart,
        "the deployment that places the machine: its mutations of the model \
         are the build's, the capacity its scheduler gives the event queue of \
         a document that declares none among them, and the model is of the \
         machine `generate --deploy` renders. A judgement of a deployment is \
         of its own documents, which name the deployment themselves \
         (docs/adr/0214, D6 to D8), and refuses the flag",
    ),
    (
        "--error-format",
        ModelReach::Statechart,
        "the form a refusal is written in, the command line's for every command",
    ),
    (
        "--extern",
        ModelReach::Build,
        "where a lane finds an imported document's unit",
    ),
    (
        "--features",
        ModelReach::Statechart,
        "the variant of a statechart written against a feature model",
    ),
    (
        "--go-module-prefix",
        ModelReach::Build,
        "the Go lane's module path",
    ),
    (
        "--host-invoker",
        ModelReach::Statechart,
        "the invoke types the host serves, declared to the statechart every \
         lane is generated from",
    ),
    (
        "--host-processor",
        ModelReach::Statechart,
        "the Event I/O Processor types the host serves, declared as the invoke \
         types are",
    ),
    (
        "--include-dir",
        ModelReach::Statechart,
        "where a fragment the statechart splices is found",
    ),
    (
        "--limit",
        ModelReach::Statechart,
        "the number of a bound a name carries, the command line's for every \
         command (docs/adr/0050)",
    ),
    (
        "--limits",
        ModelReach::Statechart,
        "the file the build writes those numbers in once, the command line's \
         for every command (docs/adr/0050, the amendment of 2026-12-08)",
    ),
    (
        "--type-arg",
        ModelReach::Build,
        "names the instance of a generic document; a statechart declares no \
         parameter, and every command but `generate` and `lower-algorithm` \
         refuses the flag",
    ),
    ("--bound-arg", ModelReach::Build, "as `--type-arg`"),
    ("--algorithm-arg", ModelReach::Build, "as `--type-arg`"),
    (
        "--language",
        ModelReach::Build,
        "the lane; the model is of the statechart every lane is generated from",
    ),
    (
        "--lint",
        ModelReach::Build,
        "a gate the build adds over the design: it refuses the build and moves \
         nothing of the machine, and `check` is the command told it",
    ),
    (
        "--no-std",
        ModelReach::Build,
        "what the Rust lane's unit may link",
    ),
    (
        "--partition",
        ModelReach::Build,
        "names the partition whose part of the machine is generated, one \
         process's share of a `<parallel>` the deployment spreads over \
         several; the model is of the machine in one session, read with no \
         partition named",
    ),
    (
        "--platform-class",
        ModelReach::Build,
        "where a lane keeps the machine's collections",
    ),
    ("--profile", ModelReach::Build, "as `--lint`"),
    (
        "--script-engine",
        ModelReach::Build,
        "the engine a lane evaluates a scripted data model with",
    ),
    ("--strict-unresolved", ModelReach::Build, "as `--lint`"),
    (
        "--target-machine",
        ModelReach::Build,
        "the machine of the deployment a queue document is resolved against; \
         a statechart is placed by its own name or by its `source:`",
    ),
    (
        "--transport-only",
        ModelReach::Build,
        "writes the deployment's transport without the machine, and the model \
         is of the machine",
    ),
];

/// Each command that reads a statechart for its model, by its words, and the
/// flags of [`ModelReach::Statechart`] it takes in a declaration instead of on
/// its command line: the properties judges read the variant in their
/// exploration (`<sce:machine features>`), and the quantities judge in its
/// manifest (`features`).
const MODEL_READERS: &[(&[&str], &[&str])] = &[
    (&["model"], &[]),
    (&["formal", "obligations"], &[]),
    (&["formal", "discharges"], &[]),
    (&["formal", "grandfather"], &[]),
    (&["formal", "judge"], &[]),
    (&["formal", "discharge"], &[]),
    (&["formal", "recompute"], &[]),
    (&["formal", "costs"], &[]),
    (&["formal", "properties"], &["--features"]),
    (&["formal", "paths"], &["--features"]),
    (&["formal", "quantities"], &["--features"]),
];

/// A flag that moves a verdict of `generate` is decided for the model too, so
/// one added to `generate` cannot be left a thing only the generator is told.
#[test]
fn every_verdict_bearing_generate_flag_is_decided_for_the_model() {
    let moves: std::collections::BTreeSet<&str> = GENERATE_FLAGS
        .iter()
        .filter(|f| matches!(f.reach, Reach::Verdict | Reach::DeployRoute))
        .map(|f| f.flag)
        .collect();
    let decided: std::collections::BTreeSet<&str> =
        MODEL_FLAGS.iter().map(|(flag, _, _)| *flag).collect();
    assert_eq!(
        decided.len(),
        MODEL_FLAGS.len(),
        "a flag is decided for the model twice"
    );
    let undecided: Vec<&&str> = moves.difference(&decided).collect();
    assert!(
        undecided.is_empty(),
        "`generate` reads {undecided:?} into a verdict, and this file does not \
         say what the model is of it. `Statechart` if it moves what the \
         statechart every lane is generated from is: then `model` and each \
         formal judge that reads a statechart must take it. `Build` if it \
         moves only which lane takes the document or what the build adds.",
    );
    let stale: Vec<&&str> = decided.difference(&moves).collect();
    assert!(
        stale.is_empty(),
        "this file decides {stale:?} for the model, which moves no verdict of \
         `generate` any more",
    );
    for (flag, _, why) in MODEL_FLAGS {
        assert!(!why.trim().is_empty(), "{flag} is decided with no reason");
    }
}

/// Enough inputs must reach the comparison for a clean result to mean
/// anything: the limits and their file, the features, the fragment path, the
/// two host declarations, the deployment and the form of a refusal.
const MIN_STATECHART_FLAGS: usize = 8;

/// A command that reads a statechart for its model is told everything that
/// moves what the statechart is, or it answers about a machine nobody
/// builds: the defect this file was written for, between `generate` and the
/// judges of the model.
#[test]
fn a_command_that_models_a_statechart_takes_every_input_that_moves_it() {
    let of_the_statechart: Vec<&str> = MODEL_FLAGS
        .iter()
        .filter(|(_, reach, _)| *reach == ModelReach::Statechart)
        .map(|(flag, _, _)| *flag)
        .collect();
    assert!(
        of_the_statechart.len() >= MIN_STATECHART_FLAGS,
        "only {} flag(s) decided to move the statechart (floor {}); the table \
         has been emptied rather than the commands made alike",
        of_the_statechart.len(),
        MIN_STATECHART_FLAGS,
    );
    for (command, declared) in MODEL_READERS {
        let flags = long_flags_of(command);
        let stale: Vec<&&str> = declared
            .iter()
            .filter(|flag| flags.iter().any(|f| f == *flag))
            .collect();
        assert!(
            stale.is_empty(),
            "`{}` takes {stale:?} on its command line, and this file says its \
             declaration names it",
            command.join(" "),
        );
        let missing: Vec<&&str> = of_the_statechart
            .iter()
            .filter(|flag| !declared.contains(flag) && !flags.iter().any(|f| f == *flag))
            .collect();
        assert!(
            missing.is_empty(),
            "`{}` reads a statechart for its model and cannot be told \
             {missing:?}, which `generate` reads into the statechart every \
             lane is generated from.\nflags: {flags:?}",
            command.join(" "),
        );
    }
}

/// `formal seams` reads the statecharts its manifest names too, for the
/// premises no seam covers and for no model (docs/adr/0170, the amendment of
/// order step 6, item 10). A premise is an element the statechart holds, so
/// of what moves the statechart the judge is told where a fragment is
/// searched, and a premise a spliced fragment holds is listed as one written
/// in place is. The types a host serves move no premise (a host-run
/// `<invoke>` of another type than `sce:seam` is listed, declared or not),
/// and a statechart written against a feature model is read as written, each
/// variant's premises among them.
#[test]
fn the_judge_of_seams_is_told_where_a_fragment_is_searched() {
    let flags = long_flags_of(&["formal", "seams"]);
    assert!(
        flags.iter().any(|flag| flag == "--include-dir"),
        "`formal seams` reads each statechart its manifest names and cannot be \
         told `--include-dir`, where the build searches a fragment the \
         statechart splices.\nflags: {flags:?}",
    );
}

/// An `Emission` classification is a claim that the flag cannot move a
/// verdict. Every flag making it is asked to prove it.
#[test]
fn an_emission_flag_does_not_move_a_verdict() {
    // The one Emission flag allowed to skip this probe, pinned as a list so a
    // new `None` is a failure rather than a quiet subtraction from coverage.
    // `--help` is clap's own: it prints and exits without reading a document,
    // so there is no verdict to hold still. It gets its own probe instead —
    // `the_help_flag_reads_no_document_and_writes_nothing`.
    let unprobed: Vec<&str> = GENERATE_FLAGS
        .iter()
        .filter(|f| f.reach == Reach::Emission && f.probe.is_none())
        .map(|f| f.flag)
        .collect();
    assert_eq!(
        unprobed,
        ["--help"],
        "⚠ every Emission flag but `--help` must carry a probe. An Emission \
         classification is a CLAIM that the flag cannot move a verdict, and an \
         unprobed claim is the gap this test exists to close."
    );

    let mut probed = 0;
    for facts in GENERATE_FLAGS.iter().filter(|f| f.reach == Reach::Emission) {
        let Some(extra) = facts.probe else { continue };
        let base_out = ScratchDir::new("emit-base");
        let flag_out = ScratchDir::new("emit-flag");
        let base_dir = base_out.path();
        let flag_dir = flag_out.path();
        // Substituted rather than static: a flag that must be handed a path
        // would otherwise have to name one in the tree, and writing into the
        // tree to measure it is what kept these five unprobed.
        let probe_file = format!("{flag_dir}/probe.out");
        let fixture_dir = std::path::Path::new(HOST_FIXTURE)
            .parent()
            .and_then(|p| p.to_str())
            .expect("the host fixture has a directory");
        let substituted: Vec<String> = extra
            .iter()
            .map(|arg| {
                arg.replace("{probe_dir}", &flag_dir)
                    .replace("{probe_file}", &probe_file)
                    .replace("{fixture_dir}", fixture_dir)
            })
            .collect();

        // The long form on purpose: spelling `-o` here would leave
        // `--output-dir` — an Emission flag in its own right — exercised by
        // nothing, which is how it came to be classified on trust.
        let baseline = run(&[
            "generate",
            HOST_FIXTURE,
            "-l",
            facts.probe_lang,
            "--output-dir",
            &base_dir,
        ]);
        let mut with: Vec<&str> = vec![
            "generate",
            HOST_FIXTURE,
            "-l",
            facts.probe_lang,
            "--output-dir",
            &flag_dir,
        ];
        with.extend(substituted.iter().map(String::as_str));
        let flagged = run(&with);

        assert_eq!(
            baseline.code, 0,
            "the probe's baseline `generate -l {}` already fails, so the \
             comparison below measures nothing: {}",
            facts.probe_lang, baseline.stderr,
        );
        assert_eq!(
            flagged.code, baseline.code,
            "`{}` is classified Emission ({}) but moved the verdict from {} \
             to {}: {}\nReclassify it Verdict and give `check` a counterpart, \
             or fix the flag.",
            facts.flag, facts.why, baseline.code, flagged.code, flagged.stderr,
        );
        probed += 1;
    }
    // Tied to the table rather than to a constant. A floor of "at least five"
    // was what let five more sit unprobed underneath it: the number was
    // satisfied while the coverage was not. Every Emission flag but the one
    // pinned exception must have been probed by the loop above.
    let emission = GENERATE_FLAGS
        .iter()
        .filter(|f| f.reach == Reach::Emission)
        .count();
    assert_eq!(
        probed,
        emission - 1,
        "{probed} of {emission} emission flag(s) were probed (one exception is \
         allowed, and it is `--help`); the rest are being taken on trust"
    );
    assert!(
        emission > 1,
        "the flag table came back with {emission} emission flag(s); the \
         comparison above would hold vacuously"
    );
}

/// A `Comparison` flag's claim: it moves the exit status only through what is
/// on disk, never through the document. Measured on the one tree where the
/// disk has nothing to say — the tree the same generation just wrote — where
/// the comparing run must exit exactly as the writing run did.
#[test]
fn a_comparison_flag_moves_the_verdict_only_by_the_disk() {
    let run_at_root = |args: &[&str]| {
        let out = Command::new(sce_codegen_bin())
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("sce-codegen runs");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let mut probed = 0;
    for facts in GENERATE_FLAGS
        .iter()
        .filter(|f| f.reach == Reach::Comparison)
    {
        let extra = facts
            .probe
            .unwrap_or_else(|| panic!("`{}` is a Comparison flag with no probe", facts.flag));
        let out = ScratchDir::new("compare");
        let dir = out.path();
        let base: [&str; 6] = [
            "generate",
            HOST_FIXTURE,
            "-l",
            facts.probe_lang,
            "--output-dir",
            &dir,
        ];
        let (written, written_err) = run_at_root(&base);
        assert_eq!(
            written, 0,
            "the probe's writing run fails, so the comparison below measures \
             nothing: {written_err}"
        );
        let mut with: Vec<&str> = base.to_vec();
        with.extend(extra.iter().copied());
        let (compared, compared_err) = run_at_root(&with);
        assert_eq!(
            compared, written,
            "`{}` ({}) exited {compared} over the tree the same generation just \
             wrote, where it must exit as that generation did: {compared_err}",
            facts.flag, facts.why,
        );
        probed += 1;
    }
    assert!(
        probed >= 1,
        "no Comparison flag was probed, so the claim above held vacuously"
    );
}

/// `--help` is the one Emission flag with no verdict to hold still, so its
/// claim is measured differently rather than not at all.
///
/// The claim an `Emission` classification makes is "changes only what is
/// WRITTEN". For `--help` the honest reading is stronger — it writes nothing
/// and reads nothing — and both halves are checkable:
///
///   * it succeeds with NO document argument, which every other `generate`
///     invocation requires. That is what "reads no document" means
///     operationally, and it is why the verdict comparison cannot be used
///     here: there is no document for a verdict to be about.
///   * handed an output directory as well, it leaves it empty.
///
/// The second half is the one that would catch a real regression: a `--help`
/// that fell through to the codegen path would still exit 0 and still print
/// usage, and only the untouched directory says it stopped.
#[test]
fn the_help_flag_reads_no_document_and_writes_nothing() {
    let out_dir = ScratchDir::new("help-probe");
    let dir = out_dir.path();

    let helped = run(&["generate", "--help", "--output-dir", &dir]);
    assert_eq!(
        helped.code, 0,
        "`generate --help` must succeed with no document argument — that is \
         what makes it the one Emission flag no verdict comparison can reach: \
         {}",
        helped.stderr
    );
    assert!(
        helped.stdout.contains("--output-dir"),
        "`generate --help` did not render its own flag list, so this probe is \
         measuring something other than help output:\n{}",
        helped.stdout
    );

    let written: Vec<String> = std::fs::read_dir(&dir)
        .expect("read the scratch dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        written.is_empty(),
        "⚠ `generate --help` wrote {} entr(ies) into the output directory: \
         {written:?}. Help is classified Emission on the grounds that it \
         prints and exits; writing artifacts means it reached the codegen \
         path, and the classification is wrong.",
        written.len()
    );
}

/// The manifest field for a declared type, read off either command's
/// stdout.
fn manifest_host_facts(stdout: &str) -> (bool, usize, Vec<String>) {
    let line = stdout
        .lines()
        .find(|l| l.starts_with('{'))
        .unwrap_or_else(|| panic!("no manifest line in stdout:\n{stdout}"));
    let v: serde_json::Value = serde_json::from_str(line).expect("manifest is JSON");
    let needs = v["needs_host_processor"].as_bool().unwrap_or(false);
    let causes = v["host_processor_causes"]
        .as_array()
        .map(|a| a.len())
        .unwrap_or(0);
    let types = v["host_processor_types"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|t| t.as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default();
    (needs, causes, types)
}

#[test]
fn check_and_generate_agree_about_a_host_declaration() {
    let mut refused_with_declaration = 0;
    let mut refused_without = 0;

    for backend in backends() {
        for declared in [false, true] {
            let out = ScratchDir::new("host-decl");
            let dir = out.path();
            let mut gen: Vec<&str> = vec![
                "generate",
                HOST_FIXTURE,
                "-l",
                backend,
                "-o",
                &dir,
                "--error-format",
                "json",
            ];
            let mut chk: Vec<&str> = vec![
                "check",
                HOST_FIXTURE,
                "-l",
                backend,
                "--error-format",
                "json",
            ];
            if declared {
                for a in ["--host-processor", DECLARED_TYPE] {
                    gen.push(a);
                    chk.push(a);
                }
            }
            let g = run(&gen);
            let c = run(&chk);

            assert_eq!(
                c.code,
                g.code,
                "`check -l {backend}`{} exits {} where `generate` exits {}. \
                 The two commands read one document differently.\ncheck: \
                 {}\ngenerate: {}",
                if declared { " --host-processor" } else { "" },
                c.code,
                g.code,
                c.stderr,
                g.stderr,
            );
            if g.code != 0 {
                assert_eq!(
                    c.stderr.trim(),
                    g.stderr.trim(),
                    "both refused `-l {backend}` but with different \
                     diagnostics; a consumer switching commands would read a \
                     different reason for one document",
                );
                if declared {
                    refused_with_declaration += 1;
                } else {
                    refused_without += 1;
                }
                continue;
            }

            // Accepted by both: the declaration has to have reached the
            // analyzer identically too, or the manifests disagree about
            // what the host owes this build.
            let (gn, gc, gt) = manifest_host_facts(&g.stdout);
            let (cn, cc, ct) = manifest_host_facts(&c.stdout);
            assert_eq!(
                (gn, gc, &gt),
                (cn, cc, &ct),
                "`-l {backend}`{}: manifests disagree — generate says \
                 needs={gn} causes={gc} types={gt:?}, check says needs={cn} \
                 causes={cc} types={ct:?}",
                if declared { " --host-processor" } else { "" },
            );
            if declared {
                assert_eq!(
                    ct,
                    vec![DECLARED_TYPE.to_string()],
                    "`-l {backend}` was given the declaration and neither \
                     command echoed it",
                );
                assert!(
                    !cn && cc == 0,
                    "`-l {backend}` was given the declaration and the \
                     `<send type>` is still reported as one nobody performs \
                     (needs={cn} causes={cc})",
                );
            } else {
                assert!(
                    cn && cc >= 1,
                    "`-l {backend}` without the declaration reports no \
                     unserved `<send type>`, so the fixture no longer carries \
                     one and the declaration below moves nothing",
                );
            }
        }
    }

    assert_eq!(
        refused_without, 0,
        "a backend refused the fixture with no declaration at all; the \
         document is being refused for something other than the host seam \
         and the comparison above is measuring that instead",
    );
    // Non-vacuity: the declaration has to reach the BACKEND, not only
    // the analyzer. While any backend lacks a host-processor registry
    // that shows as a refusal, and the refusal has to be the same one
    // from both commands — which is the exact divergence this file was
    // written for. When every backend has a registry this drops to zero;
    // by then the manifest agreement above and the per-backend dispatch
    // channels are what hold the seam.
    assert!(
        refused_with_declaration > 0 || backends().count() == count_backends_with_registry(),
        "no backend refused the declaration, and not every backend has a \
         registry either — the flag stopped reaching the backends",
    );
}

/// How many backends currently lower a host-served `<send>`. Read from
/// the binary rather than written down: the number is the thing that
/// changes as coverage lands, and a constant here would have to be
/// edited in lockstep with it.
fn count_backends_with_registry() -> usize {
    let out = ScratchDir::new("registry-count");
    let dir = out.path();
    backends()
        .filter(|b| {
            run(&[
                "generate",
                HOST_FIXTURE,
                "-l",
                b,
                "-o",
                &dir,
                "--host-processor",
                DECLARED_TYPE,
            ])
            .code
                == 0
        })
        .count()
}

/// A queue whose segments come from an allocator: the storage a machine of
/// `platform.class` `mcu`, which has none, is refused. The Go conformance
/// tree generates it alone with a module prefix (its `generate.sh`), so the
/// run with no class is known to pass on Go.
const SEGMENTED_QUEUE: &str = "tests/forge/resources/queue_conformance_segmented.scxml";
const GO_MODULE_PREFIX: &str = "example.com/generated";

/// `--platform-class` moves a verdict, so `check` carries it: a `segmented`
/// queue is refused on `mcu` and lowered on `ap` and with no class. Each
/// backend that writes a queue is asked by both commands under each class, and
/// they must exit alike and refuse alike, on `mcu` by
/// `queue/segmented-needs-alloc`.
#[test]
fn check_and_generate_agree_about_a_platform_class() {
    let mut go_accepted: Vec<Option<&str>> = Vec::new();
    for backend in emitting(ForgeKind::Queue).map(|language| language.canonical_name()) {
        for class in [None, Some("ap"), Some("mcu")] {
            let out = ScratchDir::new("platform-class");
            let dir = out.path();
            let mut gen: Vec<&str> = vec![
                "generate",
                SEGMENTED_QUEUE,
                "-l",
                backend,
                "-o",
                &dir,
                "--go-module-prefix",
                GO_MODULE_PREFIX,
                "--error-format",
                "json",
            ];
            let mut chk: Vec<&str> = vec![
                "check",
                SEGMENTED_QUEUE,
                "-l",
                backend,
                "--go-module-prefix",
                GO_MODULE_PREFIX,
                "--error-format",
                "json",
            ];
            if let Some(class) = class {
                for a in ["--platform-class", class] {
                    gen.push(a);
                    chk.push(a);
                }
            }
            let g = run(&gen);
            let c = run(&chk);
            let asked = format!(
                "-l {backend} --platform-class {}",
                class.unwrap_or("(none)")
            );

            assert_eq!(
                c.code, g.code,
                "`check {asked}` exits {} where `generate` exits {}: the two \
                 commands judge the document for different classes.\ncheck: \
                 {}\ngenerate: {}",
                c.code, g.code, c.stderr, g.stderr,
            );
            if g.code != 0 {
                assert_eq!(
                    c.stderr.trim(),
                    g.stderr.trim(),
                    "both refused `{asked}` but with different diagnostics",
                );
            }
            if class == Some("mcu") {
                assert!(
                    g.code != 0
                        && g.stderr
                            .contains("\"code\":\"queue/segmented-needs-alloc\""),
                    "`generate {asked}` must refuse the segmented queue as \
                     `queue/segmented-needs-alloc`, exit {}: {}",
                    g.code,
                    g.stderr,
                );
            } else if backend == "go" {
                assert_eq!(
                    g.code, 0,
                    "`generate {asked}` refuses the queue, so the refusal on \
                     `mcu` is not shown to be the class's doing: {}",
                    g.stderr,
                );
                go_accepted.push(class);
            }
        }
    }
    assert_eq!(
        go_accepted,
        [None, Some("ap")],
        "Go writes no queue any more, so no backend shows the document \
         accepted under the classes that do not refuse it",
    );
}
