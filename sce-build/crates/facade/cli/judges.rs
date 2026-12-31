// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The commands of the formal judges, `sce-gen-formal`: `formal` and each judge
//! under it, `model`, which writes what a judge reads of a statechart, and
//! `contract-module`, which writes what it reads of a seam.

use std::collections::BTreeSet;

use super::*;

/// What the build that generates a statechart is given beside the document
/// and moves what the statechart is, given alike to each command that reads
/// one for its model: `model`, and the `formal` judges that read a document
/// (`properties`, `paths`, `quantities`, `obligations`). A model is of the
/// machine as built (docs/adr/0156, D17), so a deployment that generates under
/// one of these gives each of those commands the same one, and gives each the
/// deployment itself where it places the machine (`--deploy`); the limits of
/// the build are the command line's (`--limits`, the file a build writes them
/// in once, and `--limit`), and the features the model's own flag or its
/// declaration's.
///
/// One struct, so the commands cannot take different lists
/// (`sce-build/tests/cli_check_generate_parity.rs` holds the list to the
/// flags of `generate` that move a verdict).
#[derive(clap::Args, Clone, Debug, Default)]
pub(super) struct ReadingArgs {
    /// Directories searched, in the order given, to resolve
    /// `<xi:include href="...">` and `<sce:use template="...">` fragments by
    /// name, after the including file's own directory: the same semantics as
    /// `generate --include-dir`. Repeatable.
    #[arg(short = 'I', long = "include-dir", value_name = "DIR")]
    include_dir: Vec<PathBuf>,
    /// Declare an Event I/O Processor `type` the host of the build serves, as
    /// `generate --host-processor` takes it. Repeatable. A `sce-static`
    /// document's `<send>` of the type is an output of the model by that
    /// processor (docs/adr/0214, D2); a `<send>` of a type no processor of
    /// the build serves is refused, naming the type.
    #[arg(long = "host-processor", value_name = "TYPE")]
    host_processor: Vec<String>,
    /// Declare an `<invoke type="...">` the host of the build can run, as
    /// `generate --host-invoker` takes it. Repeatable. An `<invoke>` of
    /// another type than `sce:seam` has no translation, declared or not, and
    /// is refused by name.
    #[arg(long = "host-invoker", value_name = "TYPE")]
    host_invoker: Vec<String>,
    /// The deployment that places the machine, as `generate --deploy` takes
    /// it: the model is of the machine generated under it, so a document that
    /// declares no `sce:capacity` is modelled at the capacity the
    /// deployment's scheduler gives its event queue
    /// (`scheduler.default_event_queue_capacity`) and not at the runtime's.
    /// A document the deployment places no machine on is refused, as
    /// `generate --deploy` refuses it. No partition is named: the model is
    /// of the machine in one session. A judgement of a deployment names its
    /// deployment in its own documents and refuses the flag.
    #[arg(long = "deploy", value_name = "PATH")]
    deploy: Option<PathBuf>,
}

impl ReadingArgs {
    /// How the command reads each statechart, the host's declaration held to
    /// the rule `generate` holds it to: a reserved type is refused here, as
    /// the argument it is.
    pub(super) fn reading(&self) -> crate::formal::document_model::Reading<'_> {
        let host = crate::host_processor_analyzer::HostDeclaration::checked(
            &self.host_processor,
            &self.host_invoker,
        )
        .unwrap_or_else(|refused| cli_exit(refused.into()));
        crate::formal::document_model::Reading {
            // The variant is the command's own flag's or its declaration's,
            // and the processors beside the command line's are the ones a
            // document that names the build declares.
            features: None,
            include_dirs: &self.include_dir,
            host,
            host_processors: &[],
            deployment: self.deploy.as_deref(),
        }
    }
}

/// The limits a set of documents' obligations are derived at
/// (docs/adr/0169, D5), as every command that derives the obligation
/// manifest takes them (`formal obligations`, `formal discharges`): one
/// struct, so the commands derive one manifest of one command line.
#[derive(clap::Args, Clone, Debug, Default)]
pub(super) struct ObligationLimitsArgs {
    /// An event that may come from outside, one flag per event, as
    /// `sce-codegen model --outside` takes it.
    #[arg(long)]
    outside: Vec<String>,
    /// The variant these features denote, as `sce-codegen model
    /// --features` takes them: comma-separated, `--features` alone for
    /// the variant with no feature on.
    #[arg(long, value_delimiter = ',', num_args = 0.., value_name = "FEATURE")]
    features: Option<Vec<String>>,
    /// The slots the flat module holds the external queue in, as
    /// `sce-codegen model --queue-slots` takes them.
    #[arg(long, value_name = "SLOTS")]
    queue_slots: Option<usize>,
    /// The slots the flat module holds the delayed sends in, as
    /// `sce-codegen model --delayed-slots` takes them.
    #[arg(long, value_name = "SLOTS")]
    delayed_slots: Option<usize>,
}

// ── Subcommand: formal ─────────────────────────────────────────
//
// The judges of ADR 0115's levels, as one command (docs/adr/0146). The
// library is `crate::formal`; this is its command line and its exit.

/// The judges of `sce-codegen formal`.
#[derive(Subcommand, Debug)]
pub(super) enum FormalCommand {
    /// Check every TLA+ model a models manifest declares, with the pinned TLC
    /// (docs/adr/0115, D5 and D9).
    ///
    /// The modules and configurations are the ones beside the manifest. A run
    /// that holds must explore exactly the distinct states it records, and one
    /// a symbolic run names, searched by one worker, the depth it records; a
    /// run that takes a part out must find the violation it names; a promise,
    /// a progress and what must stay possible are each judged with a run that
    /// shows they can fail. The candidate invariants a model names are judged
    /// by Houdini with the pinned Apalache: the largest inductive subset of
    /// them must be the one the manifest records, and each run with a
    /// candidate taken out must take another with it (docs/adr/0156, D9).
    ///
    /// A module another models manifest declares may be imported (`imports`,
    /// docs/adr/0220): it is read from beside that manifest, given every run
    /// of this one, and judged by that manifest, never here. The report says
    /// what each judgement assumes of it, at the digest of what was read,
    /// which the manifest records.
    ///
    /// Each unit (a run, an inductive run, a Houdini entry, a symbolic run)
    /// is judged over the files it reads alone, and the declaration of the
    /// manifest over every file beside it, every judgement (docs/adr/0226):
    /// `--list` prints each unit with what it reads and the key of that, and
    /// `--unit` judges the units it names, so a lane judges again only the
    /// units whose key moved.
    Models {
        /// The models manifest (`schemas/sce-formal-models.v1.schema.json`).
        #[arg(long)]
        manifest: PathBuf,
        /// Check one module's runs.
        #[arg(long)]
        only: Option<String>,
        /// `k/N`: check the k-th of N parts of the runs, spread by their
        /// recorded weight (ADR 0120, D3), of the units `--units` takes.
        #[arg(long, value_parser = crate::formal::shards::spec)]
        shard: Option<(usize, usize)>,
        /// Which units to check: `all`; `runs`, the runs TLC searches, the
        /// inductive runs and the Houdini entries; `symbolic`, the symbolic runs alone, each
        /// bounded by the depth its run records (docs/adr/0156, D17); or
        /// `parse`, no run, every module the runs read read by SANY alone. A
        /// symbolic run costs what the solver takes at its bound, not what
        /// its run's count of states says, so a lane checks it apart.
        #[arg(long, value_enum, default_value_t = FormalUnits::All)]
        units: FormalUnits,
        /// The processors the judge is given, a count or `auto` (every one
        /// this process may run on): TLC's `-workers` and the processors its
        /// virtual machine sees, one run at a time.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlc::workers_spec)]
        workers: std::num::NonZeroUsize,
        /// The memory the judge is given, megabytes or `auto` (what this
        /// process may use: its cgroup's limit, else the memory available):
        /// TLC's heap and the store off it, and Apalache's heap, one run at a
        /// time, but for the checks of a round of Houdini, among which it is
        /// divided.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlc::memory_spec)]
        memory: crate::formal::tlc::Memory,
        /// The checks of a round of Houdini made at once, each a run of
        /// Apalache, a count or `auto` (as many as `--workers` gives
        /// processors, and the memory for each); `--memory` is divided among
        /// them.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlaps::jobs_spec)]
        jobs: crate::formal::tlaps::Jobs,
        /// Write the counts of distinct states TLC found into the manifest, the
        /// depth of the search of each run a symbolic run names, and the
        /// largest inductive subset Houdini finds of each entry and of each of
        /// its runs without a candidate, and the digest of what each import
        /// takes (docs/adr/0220, D3), after a change that moves one on
        /// purpose; read the diff.
        #[arg(long)]
        record: bool,
        /// Judge this unit of the ones `--units` takes, by its name as
        /// `--list` prints it (`<module>/<unit>`), and the declaration; given
        /// again, each one named (docs/adr/0226). Takes no `--shard` or
        /// `--only`.
        #[arg(long = "unit", value_name = "MODULE/UNIT")]
        unit: Vec<String>,
        /// Judge nothing: list the units of the judgement `--units` takes,
        /// one JSON line each, the declaration first, each with every file
        /// the judge reads when it judges it and the key of that
        /// (`schemas/sce-formal-unit-list.v1.schema.json`, docs/adr/0226).
        /// The answer is of the judge's inputs, not of files a run writes, so
        /// it is no `--plan`. Takes no `--shard`, `--only`, `--unit` or
        /// `--record`.
        #[arg(long)]
        list: bool,
        /// Read each run from the runs a lane keeps under this directory,
        /// where one before it answered (docs/adr/0250), and judge the answer
        /// anew. A unit that asks for a run nothing answers is left as
        /// missing and is not judged, and the rest are; `--kept-at` makes such
        /// a run. The directory is laid out as scripts/lib/kept_runs.py of
        /// SCE's repository lays it out. Takes no `--record` or `--list`, and
        /// no `--units parse`.
        #[arg(long, value_name = "DIR")]
        kept: Option<PathBuf>,
        /// Make each run `--kept` holds no answer of and keep it there, as made
        /// at this run of the lane, at this commit, on this day (YYYY-MM-DD).
        #[arg(long, value_name = "RUN,COMMIT,DAY", requires = "kept",
              value_parser = crate::formal::kept_runs::made_at_spec)]
        kept_at: Option<crate::formal::kept_runs::MadeAt>,
    },
    /// Prove every theorem a models manifest declares, with the pinned TLAPS
    /// (docs/adr/0179, D4 and D5).
    ///
    /// Each theorem's proof is printed from its declaration, one module per
    /// action, beside the modules of the manifest's directory. A module that
    /// takes a formula on trust is refused before tlapm runs; every
    /// obligation of every module must then be proved, the count proved must
    /// be the one recorded, and the run with the declared part taken out of
    /// the invariant must leave an obligation unproved. A theorem the
    /// manifest owes, written and never proved whole, is read by SANY and
    /// proved only where `--only` names it (docs/adr/0179, "Amended
    /// 2026-12-14"). A line on the standard error tells each run of tlapm as
    /// it starts and as it ends.
    Theorems {
        /// The models manifest (`schemas/sce-formal-models.v1.schema.json`).
        #[arg(long)]
        manifest: PathBuf,
        /// Prove one model's theorems, by the model's module, or one theorem,
        /// by its own, a theorem the manifest owes among them.
        #[arg(long)]
        only: Option<String>,
        /// The tlapm processes run at once, a count or `auto` (as many as
        /// there are processors, and memory for each); the processors are
        /// divided among them as threads.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlaps::jobs_spec)]
        jobs: crate::formal::tlaps::Jobs,
        /// The megabytes of data each tlapm process and each back end it
        /// starts may use, or `auto` (what this process may use, divided
        /// among the processes run at once).
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlaps::memory_spec)]
        memory: crate::formal::tlaps::ProcessMemory,
        /// Write the counts of proved obligations into the manifest, after a
        /// change that moves a count on purpose, and take out the `owed` of a
        /// theorem a run proved whole; read the diff.
        #[arg(long)]
        record: bool,
        /// Write each theorem's skeleton into this directory, and the run
        /// without its part into a directory beside them, each staged with the
        /// modules tlapm reads as the judge stages a run, and prove nothing.
        #[arg(long, value_name = "DIR", conflicts_with = "record")]
        emit_skeleton: Option<PathBuf>,
        /// The seconds a tlapm process may run before the judge ends it (14400
        /// where none is named): a guard against a run that never ends, far
        /// past what a proof takes, since z3 is bounded by its count of work
        /// and no clock decides an obligation. A run it ends is undecided
        /// (`formal/tool-undecided`), never a failure of a proof
        /// (docs/adr/0217, D3).
        #[arg(long, value_name = "SECONDS", value_parser = crate::formal::tlaps::guard_spec)]
        guard: Option<std::time::Duration>,
    },
    /// Verify every Rust file a proofs manifest declares, with the pinned Verus
    /// (docs/adr/0115, D10 and D13).
    ///
    /// Each file must verify whole, with the number of functions it records
    /// and nothing taken on trust; each mutant, a change that breaks what a
    /// user relies on, must be refused. Paths are read from the root of the
    /// Git work tree that holds the manifest, and every file of it that
    /// carries a contract must be declared.
    Proofs {
        /// The proofs manifest (`schemas/sce-formal-proofs.v1.schema.json`).
        #[arg(long)]
        manifest: PathBuf,
    },
    /// Prove every implementation of a seam a seams manifest declares, with the
    /// pinned Kani for a Rust body and the pinned CBMC for a C11 one
    /// (docs/adr/0170, D4 to D6, and the amendment of order step 4).
    ///
    /// Each body is read against the completeness condition before any harness
    /// runs, a Rust body in its crate as the Rust release Kani runs on expands
    /// it, a C11 body in the goto program CBMC checks; a body it
    /// refuses is `formal/seam-harness-incomplete` (exit 1). The generated
    /// harness of the init and of each operation must then hold, every cover
    /// must be satisfied, and each mutant must be refused, by the condition, by
    /// a harness or by a cover (`formal/verdict`, exit 1). The body of a pure
    /// seam, one of no state and no world, must also meet the Verus
    /// specification written from the seam's contracts, with the pinned Verus,
    /// and each mutant the condition admits must be refused by it too (the
    /// amendment in order step 7); Verus judges no C11 body. Every path of the
    /// manifest is read from the root `--root` names, a tree of files, of Git or
    /// not (docs/adr/0238, D3), and each implementation is judged in a directory
    /// that holds the files `--list-units` names for it and nothing else.
    Seams {
        /// The seams manifest (`schemas/sce-formal-seams.v1.schema.json`).
        #[arg(long)]
        manifest: PathBuf,
        /// The directory every path of the manifest is read from; the one the
        /// judge is run in where it is not given.
        #[arg(long, value_name = "DIR", default_value = ".")]
        root: PathBuf,
        /// Directories searched, in the order given, to resolve the
        /// `<xi:include href="...">` and `<sce:use template="...">` fragments
        /// of a statechart the manifest names, after the statechart's own
        /// directory: the same semantics as `generate --include-dir`, so a
        /// premise a fragment holds is listed. Repeatable. The types a host
        /// serves are not asked for: a host-run `<invoke>` of another type
        /// than `sce:seam` is a premise whether the build declares it or not.
        #[arg(short = 'I', long = "include-dir", value_name = "DIR")]
        include_dir: Vec<PathBuf>,
        /// Write every seam document under the root, one line each, with each
        /// implementation the manifest names of it (`<document> rust <crate>
        /// <type> <checkers>` or `<document> c11 <file> <prefix> <checkers>`, the
        /// checkers `kani`, `kani,verus` or `cbmc`), and judge nothing.
        #[arg(long)]
        list: bool,
        /// Write the units of the judgement, one JSON object per line
        /// (`schemas/sce-formal-unit-list.v1.schema.json`), and judge nothing:
        /// the declaration, then each implementation, each with every file the
        /// judge reads when it judges it and the key of those (docs/adr/0238,
        /// D3). No tool is admitted.
        #[arg(long, conflicts_with = "list")]
        list_units: bool,
        /// The megabytes of data Kani or CBMC and each process it starts may
        /// use, or `auto` (what this process may use).
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlaps::memory_spec)]
        memory: crate::formal::tlaps::ProcessMemory,
        /// Refuse the judgement, before any tool is admitted, while a premise
        /// no seam judges is named by no entry of the manifest's `assumed`:
        /// `formal/premise-unjudged` (exit 1). The build of a deployment runs
        /// the judge with it (docs/adr/0238, D3); without it each such premise
        /// is listed and judges nothing.
        #[arg(long, conflicts_with_all = ["list", "list_units"])]
        refuse_premises: bool,
        /// Write the manifest of one implementation alone, named as
        /// `--list-units` names it, and judge nothing (docs/adr/0238, order step
        /// 4): what a build gives the run that proves that body, so an edit of
        /// another entry is no input of it. The tree is not read.
        #[arg(
            long,
            value_name = "UNIT",
            conflicts_with_all = ["list", "list_units", "refuse_premises", "apart", "tools", "crates"]
        )]
        alone: Option<String>,
        /// Judge the declaration and its premises alone: the implementation of
        /// this name, as `--list-units` names it, is judged by a run of its own
        /// over what `--alone` writes. Given once for each implementation of the
        /// manifest; one left out, or a name of none, is `formal/declaration`.
        /// No tool is admitted, and no file a body is built from is read but
        /// those the declaration's unit names.
        #[arg(
            long,
            value_name = "UNIT",
            conflicts_with_all = ["list", "list_units", "tools", "crates"]
        )]
        apart: Vec<String>,
        /// The directory of the tools the run declares as its inputs
        /// (docs/adr/0238, D3), laid out as the account's `~/.local` is:
        /// `kani/<version>`, `verus/<version>` and `cbmc/<version>` as the
        /// installer puts each there, and the Rust releases Kani and Verus run
        /// on at `rust/<release>`. The judge then looks nowhere else for a
        /// tool, gives each run of one none of its own environment, reaches no
        /// registry and reads no discharge kept on the machine: what a build's
        /// action runs. Without it the tools are the account's.
        #[arg(long, value_name = "DIR", conflicts_with_all = ["list", "list_units"])]
        tools: Option<PathBuf>,
        /// The directory of the archives of the packages of crates.io the bodies
        /// are built from, which the run declares as its inputs with `--tools`:
        /// each `<name>-<version>.crate`, the file the registry serves and cargo
        /// keeps under `registry/cache`, admitted by the checksum the
        /// workspace's `Cargo.lock` holds of it. `--list-units` names each unit's.
        #[arg(long, value_name = "DIR", requires = "tools")]
        crates: Option<PathBuf>,
        /// `k/N`: judge the k-th of N parts of the implementations, spread by
        /// the `weight` the manifest gives each (ADR 0120, D3), a body and its
        /// mutants in one part; the declaration of the whole manifest and its
        /// premises are judged in every part, and a tool is asked for only
        /// where a body of the part needs it.
        #[arg(
            long,
            value_parser = crate::formal::shards::spec,
            conflicts_with_all = ["list", "list_units", "alone", "apart"]
        )]
        shard: Option<(usize, usize)>,
    },
    /// Judge every recorded run of the code a traces manifest declares a
    /// behaviour of the model it names, with the pinned TLC (docs/adr/0115, D4
    /// and D8).
    ///
    /// Each run is a file of the run trace format a lane's trace port wrote; the
    /// models and their configurations are the ones beside the manifest. A run
    /// must be accepted, and each altered run, one field of one step changed,
    /// must be refused at the step that was altered; the manifest declares an
    /// altered run for every kind of step a run holds.
    Traces {
        /// The traces manifest (`schemas/sce-formal-traces.v1.schema.json`).
        #[arg(long)]
        manifest: PathBuf,
        /// `k/N`: judge the k-th of N parts of the runs (ADR 0120, D3), a
        /// unit of the parts every run of one model under one of its
        /// configurations, every lane's run of a document in one part; the
        /// declaration of the whole manifest is checked in every part.
        #[arg(long, value_parser = crate::formal::shards::spec)]
        shard: Option<(usize, usize)>,
        /// The processors the judge is given, a count or `auto` (every one
        /// this process may run on): TLC's `-workers` and the processors its
        /// virtual machine sees, one run at a time.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlc::workers_spec)]
        workers: std::num::NonZeroUsize,
        /// The memory the judge is given, megabytes or `auto` (what this
        /// process may use: its cgroup's limit, else the memory available):
        /// TLC's heap and the store off it, and Apalache's heap, one run at a
        /// time.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlc::memory_spec)]
        memory: crate::formal::tlc::Memory,
    },
    /// Judge the schedules a simulation host wrote, the door of each run a
    /// behaviour of the promise it is held to, `docs/formal/InboxService.tla`
    /// (docs/adr/0178, D7 and A12).
    ///
    /// Each schedule (`schemas/sce-sim-schedule.v1.schema.json`) is read
    /// through the mapping compiled into the judge
    /// (`docs/formal/sim_schedule_inbox_service.json`) as an inbox history, and
    /// judged as `check-inbox-history` judges one: as a whole run where the run
    /// ended quiescent, and as the start of a run where it was cut short. Every
    /// schedule is judged and a line printed for each. A schedule that cannot
    /// be read so, or ran a deployment the deployments file does not list, is
    /// `formal/declaration` (exit 1); one whose door is not a behaviour of the
    /// promise is `formal/schedule-not-a-behaviour` (exit 1), a defect of the
    /// host, the generated world or the runtime. No tool is run.
    Schedules {
        /// The deployments the schedules ran, in the form of the hosts'
        /// conformance kit (`tests/forge/conformance/sim_host/kit.json`): its
        /// `deployments`, each with its `id`, the `capacity` of its
        /// machines' inboxes and its `actors` in the order the host numbers
        /// them, each a `machine` or a `poster` with the `inputs` it posts.
        #[arg(long)]
        deployments: PathBuf,
        /// The schedules to judge.
        #[arg(required = true)]
        schedules: Vec<PathBuf>,
    },
    /// Judge the properties of one machine with the pinned TLC (docs/adr/0115,
    /// D15): every guarantee of a properties document over the machine's model,
    /// within the exploration of the same machine.
    ///
    /// A guarantee holds of the whole space, holds within the bounds the
    /// exploration names and the search reached, is violated by a run, is
    /// vacuous (it holds though a part of it is made stronger), or is not
    /// judged; and every macrostep of the machine must end. Where the
    /// properties assume `<sce:arrival when="settled"/>`, the environment
    /// waits for the machine to settle, the exploration names no count of
    /// arrivals, the capacities of the queues bound the search, and the
    /// machine must settle again. A construct with
    /// no translation is `formal/no-translation` (exit 7); an assumption about
    /// the machine itself, a guarantee that reads nothing of it and a vacuous
    /// one are `formal/property-refused` (exit 1); a violation, or a guarantee
    /// not judged, is `formal/verdict` (exit 1).
    ///
    /// The two documents may be of a deployment of machines in place of one
    /// machine (`<sce:deployment src>`, docs/adr/0214, D6 to D8). Each
    /// guarantee is then judged over the product of the machines the
    /// exploration names as members, each the model it is judged alone as,
    /// wired as the deployment binds them; a verdict that holds names the
    /// counts the search reached, the most events to each member and the
    /// most a wire holds. A guarantee of progress (`<sce:recurs>`,
    /// `<sce:leads-to>`) is judged with what each binding promises its wire
    /// and no more, which the report names (`progress is judged with: ...`):
    /// a wire whose binding declares no `receipt: durable` may hold or drop
    /// an event for ever. That every macrostep ends is each machine's
    /// own judgement and is not judged of a product, and `--record`,
    /// `--recorded`, `--scenarios` and `--coverage`, which are of one
    /// machine's judgement, are refused (`formal/declaration`).
    ///
    /// With `--deploy` the machine is judged as that deployment places it:
    /// at the capacity its scheduler gives the event queue of a document that
    /// declares none, which a step that would pass violates. A record names
    /// no deployment, so `--record` and `--recorded` are refused beside it
    /// (`formal/declaration`), and so is the flag where the documents are of
    /// a deployment of machines, which they name themselves.
    Properties {
        /// The properties document (`sce:kind="properties"`).
        #[arg(long)]
        properties: PathBuf,
        /// The exploration document (`sce:kind="exploration"`) of the same
        /// machine, or of the same deployment.
        #[arg(long)]
        exploration: PathBuf,
        /// The processors the judge is given, a count or `auto` (every one
        /// this process may run on): TLC's `-workers` and the processors its
        /// virtual machine sees, one run at a time.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlc::workers_spec)]
        workers: std::num::NonZeroUsize,
        /// The memory the judge is given, megabytes or `auto` (what this
        /// process may use: its cgroup's limit, else the memory available):
        /// TLC's heap and the store off it, one run at a time.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlc::memory_spec)]
        memory: crate::formal::tlc::Memory,
        /// The searches a judgement plans that are made at the same time,
        /// each a TLC of its own: the graph of the machine's states, and
        /// each temporal property alone (docs/adr/0115, D15, "Searches made at
        /// once"). `--workers` and `--memory` are divided among them, never
        /// given to each; one, where none is named, makes them one after
        /// another, each given the whole. What is said, and in what order,
        /// is the same however many are made at once.
        #[arg(long, default_value = "1")]
        jobs: std::num::NonZeroUsize,
        /// Write the judgement, with the digests of what it judged, to this
        /// file (`schemas/sce-formal-verdicts.v1.schema.json`).
        #[arg(long, conflicts_with = "recorded")]
        record: Option<PathBuf>,
        /// Report the judgement recorded in this file instead of judging. A
        /// judgement of other documents or of another judge is none, and is
        /// refused naming each digest that moved (`formal/declaration`).
        #[arg(long)]
        recorded: Option<PathBuf>,
        /// Write the scenario of each violation and each witness, the run
        /// every lane replays, into this directory: `<req>.scenario.json`,
        /// and `macrosteps.scenario.json` for a macrostep that does not end,
        /// in the run trace form (docs/adr/0115, D15).
        #[arg(long)]
        scenarios: Option<PathBuf>,
        /// Also alter the machine in each way of a closed list and judge every
        /// guarantee that held over each altered machine: a guarantee no
        /// alteration breaks is `formal/property-refused` (exit 1), and an
        /// alteration no guarantee notices is listed.
        #[arg(long, conflicts_with = "recorded")]
        coverage: bool,
        /// Make no run: read every module the judgement would run TLC over
        /// with SANY alone, the modules it writes of the documents staged as
        /// each run stages them, each root a run names read in a process of
        /// its own and judged from SANY's report, since SANY ends 0 after a
        /// semantic error as well. A module SANY refuses is `formal/verdict`
        /// (exit 1); a document the judge refuses is refused as it is.
        #[arg(long, conflicts_with_all = ["record", "recorded", "scenarios", "coverage"])]
        parse: bool,
        /// Read the answer of each run of TLC from this machine's store of
        /// runs where it holds one under the run's key, and keep there each
        /// answer a run gives that is a function of its key: a run that holds,
        /// and a violation found with one worker (docs/adr/0230). The store
        /// is the discharge store's namespace of this machine
        /// (`SCE_DISCHARGE_CACHE`, else `~/.cache/sce-formal/discharge`),
        /// which no gate and no landing judge reads. The report says of each
        /// run whether it was judged or read, and under which key.
        #[arg(long, conflicts_with_all = ["recorded", "parse"])]
        stored: bool,
        /// Judge this unit, by its name as `--list` prints it
        /// (`<module>/<unit>`), and the declaration; given again, each one
        /// named (docs/adr/0230, D6). The machine's own unit is judged with any
        /// other. Of the judgement of one machine; takes no `--record`,
        /// `--recorded` or `--parse`.
        #[arg(long = "unit", value_name = "MODULE/UNIT")]
        unit: Vec<String>,
        /// Judge nothing: list the units of the judgement, one JSON line each,
        /// the declaration first, each with what the judge reads when it
        /// judges it and the key of that
        /// (`schemas/sce-formal-unit-list.v1.schema.json`, docs/adr/0230, D6).
        /// Of the judgement of one machine; takes no `--unit`, `--record`,
        /// `--recorded`, `--scenarios`, `--coverage`, `--parse` or `--stored`.
        #[arg(long)]
        list: bool,
        #[command(flatten)]
        reading: ReadingArgs,
    },
    /// Choose the paths of one machine's model as its tests, with the pinned
    /// TLC (docs/adr/0156, D16): every row of the machine's transition table a
    /// goal, and a shortest path from the model to each goal no path chosen
    /// already takes, within the exploration of the same machine and under
    /// the assumptions its properties document names.
    ///
    /// The suite is written into a directory: `suite.json`
    /// (`schemas/sce-formal-paths.v1.schema.json`) and each path as
    /// `<name>.scenario.json` in the run trace form, which every lane's
    /// harness replays as it replays a property's scenario. A row no path
    /// takes is named with the bound of the exploration that cut it, or as
    /// taken by no path of the whole space. A selection that comes back empty
    /// (a machine with no row, or no row a path within the exploration takes)
    /// is `formal/no-paths` (exit 1); a search TLC did not answer is
    /// `formal/verdict` (exit 1), and no suite is written. TLC runs with one
    /// worker, so each path is a shortest one and the same on every machine.
    Paths {
        /// The properties document (`sce:kind="properties"`) whose
        /// assumptions the paths are drawn under.
        #[arg(long)]
        properties: PathBuf,
        /// The exploration document (`sce:kind="exploration"`) of the same
        /// machine, whose bounds the paths are drawn within.
        #[arg(long)]
        exploration: PathBuf,
        /// The memory the judge is given, megabytes or `auto` (what this
        /// process may use: its cgroup's limit, else the memory available):
        /// TLC's heap and the store off it, one run at a time.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlc::memory_spec)]
        memory: crate::formal::tlc::Memory,
        /// The directory the suite is written into; a scenario a suite written
        /// there before chose, and this one does not, is removed.
        #[arg(long)]
        suite: PathBuf,
        #[command(flatten)]
        reading: ReadingArgs,
    },
    /// Hold every JANI model a quantities manifest declares to the TLA+ model
    /// of its document, with the pinned TLC and Storm (docs/adr/0119, D4).
    ///
    /// Each model must be what `sce-codegen model --jani` writes of its
    /// document; the state graph Storm builds of it must be the graph TLC
    /// writes of the module under the configuration's constants, state by
    /// state; and every recorded run the traces manifest declares of the module
    /// must be a path of it, each altered run refused where it was altered.
    Quantities {
        /// The quantities manifest (`schemas/sce-formal-quantities.v1.schema.json`).
        #[arg(long)]
        manifest: PathBuf,
        /// The processors the judge is given, a count or `auto` (every one
        /// this process may run on): TLC's `-workers` and the processors its
        /// virtual machine sees, one run at a time.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlc::workers_spec)]
        workers: std::num::NonZeroUsize,
        /// The memory the judge is given, megabytes or `auto` (what this
        /// process may use: its cgroup's limit, else the memory available):
        /// TLC's heap and the store off it, one run at a time.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlc::memory_spec)]
        memory: crate::formal::tlc::Memory,
        #[command(flatten)]
        reading: ReadingArgs,
    },
    /// Judge every commit of the ranges given: one that changes what a formal
    /// check says changes nothing else but documents, and names its reason in
    /// a bullet `- Spec: <why>` of its message (docs/adr/0115, D11).
    ///
    /// What a check says is read out of each commit's parent: a promise, a
    /// property a holding run checks and what only it is made of, the checks
    /// of a configuration, what the models, proofs and seams manifests declare,
    /// the contracts of a proved file, and a seam document an implementation is
    /// held to. A commit whose parent declares no check is not judged. Refused with `formal/isolation` (exit 1); a range git
    /// cannot read is no verdict (`cli/usage`, exit 20).
    ///
    /// Each range is also held to its base as a whole: a premise the seams
    /// manifest takes on trust (`assumed`) at its head and not where its
    /// commits leave the base is refused, naming it, as
    /// `formal/assumption-grew` (exit 1), since that list only shrinks
    /// (docs/adr/0238, D3).
    Isolation {
        /// The commits to judge, each `<base>..<head>`; a commit two ranges
        /// share is judged once.
        #[arg(required = true, value_parser = crate::formal::isolation::range_spec)]
        ranges: Vec<String>,
        /// The models manifest, by its path in the repository.
        #[arg(long, default_value = crate::formal::isolation::DEFAULT_MODELS)]
        models: String,
        /// The proofs manifest, by its path in the repository.
        #[arg(long, default_value = crate::formal::isolation::DEFAULT_PROOFS)]
        proofs: String,
        /// The seams manifest, by its path in the repository.
        #[arg(long, default_value = crate::formal::isolation::DEFAULT_SEAMS)]
        seams: String,
    },
    /// List the obligations the generator derives of each document, at the
    /// limits given (docs/adr/0169, D5, and its amendment of 2026-12-07).
    ///
    /// Of a statechart, every candidate invariant of its flat module in the
    /// initial states and in each action of its `Next` (docs/adr/0156, D4 and
    /// D9), each by its name, `<kind>:<document>:<node>:<invariant>:<case>`,
    /// stable while the document keeps the node, its statement, the dischargers
    /// that take it, the inputs it reads by their digests and its key, the
    /// digest of everything its discharge is a function of. Of a properties
    /// document, each invariant it states (docs/adr/0115, D16) under each
    /// exploration of its machine among the documents, discharged by TLC. Of
    /// the properties of a deployment given with an exploration that
    /// composes the same deployment, each discharge and each guarantee of several machines the
    /// module of the discharges states, a discharge that can stand by nothing
    /// as `FALSE` and why (docs/adr/0214, D15). Of a deployment (a `.yaml`
    /// file), the promise of each connector a binding names by
    /// `delivery: causal`, `ordering: required` or `receipt: durable`, at
    /// each configuration TLC checks it at (docs/adr/0169, D3). Of a tensor
    /// graph, the `well-formed` obligation of each operator and the `total`
    /// one of each that states a `REQUIRE` (docs/adr/0177, order step 6),
    /// each discharged as the document is read; a graph its check refuses
    /// leaves with its own diagnostic. Any other
    /// document of another kind is listed with its source hash, and derives
    /// none yet; the kinds of obligation not derived yet are listed apart. A
    /// person reads one line per obligation; with `--error-format=json` the manifest is one line
    /// of JSON (`schemas/sce-obligations.v1.schema.json`), a build output never
    /// committed. A document with no model is `formal/no-translation` (exit
    /// 7), and one its parser refuses leaves with its own diagnostic. No tool
    /// is run.
    Obligations {
        /// The documents and the deployments, each by its path.
        #[arg(required = true)]
        documents: Vec<PathBuf>,
        #[command(flatten)]
        limits: ObligationLimitsArgs,
        #[command(flatten)]
        reading: ReadingArgs,
    },
    /// List what a call of each algorithm and a macrostep of each statechart
    /// costs at most (docs/adr/0169, D2 item 5): its term over the bounds its
    /// document states, the term's value at the build's limits, and each
    /// budget it is held to, the document's or its kind's default and, under
    /// `--deploy`, the deployment's budget of a reaction. A macrostep is listed
    /// with the most microsteps the bound of its internal queue admits, or why
    /// it has no bound, and each transition with what it costs when it is
    /// tested and taken, by its state and its event. A person reads one line
    /// per cost; with `--error-format=json` the listing is one line of JSON
    /// (`schemas/sce-costs.v1.schema.json`), a build output never committed.
    /// A document its parser refuses leaves with its own diagnostic. Nothing
    /// is refused for a cost past its budget here: `generate` and `check`
    /// refuse it.
    Costs {
        /// The documents, each by its path.
        #[arg(required = true)]
        documents: Vec<PathBuf>,
        /// The variant each statechart is read as, as `sce-codegen model
        /// --features` takes them: comma-separated, `--features` alone for
        /// the variant with no feature on.
        #[arg(long, value_delimiter = ',', num_args = 0.., value_name = "FEATURE")]
        features: Option<Vec<String>>,
        #[command(flatten)]
        reading: ReadingArgs,
    },
    /// Judge a downstream repository against its allowlist (docs/adr/0169,
    /// D13 and D14, and the amendment of 2026-12-07), at the revision of SCE
    /// it pins.
    ///
    /// Every file Git tracks in the work tree that holds the manifest, and
    /// that is code, must be generated (a file of a tree of
    /// `tools/codegen/trees` whose bytes are what this generator writes), the
    /// body of an implementation the seams manifest it names declares (Rust,
    /// holding nothing but what implements the generator's signatures, and no
    /// `static`), or exempted with a reason. Anything else is
    /// `formal/allowlist` (exit 1): a generated file edited by hand, a body
    /// that declares or calls what the generator did not write, an exemption
    /// with no reason or that waives nothing, a file in a language the checker
    /// does not read, and, with `--base`, an exemption the base's list does
    /// not have. A manifest that is not one is `formal/declaration` (exit
    /// 1); a generator or a cache it cannot use is `formal/tool-unavailable`
    /// (exit 15).
    Allowlist {
        /// The allowlist manifest (`schemas/sce-formal-allowlist.v1.schema.json`).
        #[arg(long)]
        manifest: PathBuf,
        /// The revision the candidate is judged against: an exemption the
        /// manifest there does not have is refused, as the list only shrinks.
        #[arg(long, value_name = "REV")]
        base: Option<String>,
    },
    /// Hold the hand-written manifests to the obligations the generator
    /// derives of the documents, in both directions (docs/adr/0169, D5).
    ///
    /// An entry of the models, proofs or traces manifest that concludes (a
    /// run that is to hold, a proof, a recorded run that is to be accepted)
    /// names the obligations it discharges in `discharges`, by the names
    /// `formal obligations` gives them. Every obligation of a kind a person's
    /// proof or model discharges (a property a construct requires,
    /// docs/adr/0169 D3) is named by such an entry, and every name an entry
    /// gives is one; anything else is `formal/discharge-mismatch` (exit 1),
    /// naming each disagreement and, for an obligation no entry names, the
    /// line to write. A manifest that cannot be read, or whose `discharges`
    /// is no list of names, is `formal/declaration` (exit 1). Whether the
    /// proof or the run holds is its own judge's. No tool is run.
    Discharges {
        /// The documents, each by its path.
        #[arg(required = true)]
        documents: Vec<PathBuf>,
        /// The models manifest (`schemas/sce-formal-models.v1.schema.json`).
        #[arg(long)]
        models: Option<PathBuf>,
        /// The proofs manifest (`schemas/sce-formal-proofs.v1.schema.json`).
        #[arg(long)]
        proofs: Option<PathBuf>,
        /// The traces manifest (`schemas/sce-formal-traces.v1.schema.json`).
        #[arg(long)]
        traces: Option<PathBuf>,
        #[command(flatten)]
        limits: ObligationLimitsArgs,
        #[command(flatten)]
        reading: ReadingArgs,
    },
    /// Hold a grandfather list (`schemas/sce-formal-grandfathered.v1.schema.json`;
    /// docs/adr/0169, D9) to the obligations the generator derives of the
    /// documents: an entry whose obligation is derived no more, or is of
    /// another kind than it names, is refused as `formal/grandfather-stale`;
    /// with `--base` and `--base-obligations`, an entry the base's list does
    /// not have is refused as `formal/grandfather-grew`, but of a kind the
    /// base derives no obligation of. With `--store`, an entry whose
    /// obligation has a passing attested discharge there is stale too.
    ///
    /// With `--write`, the list is written instead, from the discharges in
    /// `--store` that an executor of `--executors` attests: every entry of the
    /// list (none where the file is not there yet) whose obligation is still
    /// derived and does not pass, and, of each kind the base derives no
    /// obligation of (`--base-obligations`), every obligation that fails, with
    /// what refutes it, in the order of their names. An obligation of such a
    /// kind with no verdict is `formal/obligation-undischarged` (exit 1) and
    /// nothing is written.
    Grandfather {
        /// The documents, each by its path.
        #[arg(required = true)]
        documents: Vec<PathBuf>,
        /// The list (this repository's is `docs/formal/grandfathered.json`).
        #[arg(long)]
        list: PathBuf,
        /// The base's list.
        #[arg(long, requires = "base_obligations")]
        base: Option<PathBuf>,
        /// The obligation manifest the base's generator writes of the
        /// documents (`sce-codegen formal obligations` at the base).
        #[arg(long)]
        base_obligations: Option<PathBuf>,
        /// Write the list from the discharges, rather than hold it to them.
        #[arg(long, requires = "store")]
        write: bool,
        /// The discharge cache whose integrator's namespace is read.
        #[arg(long)]
        store: Option<PathBuf>,
        /// The keys of the integrator's executors and what is revoked
        /// (`schemas/sce-formal-executors.v1.schema.json`), read with `--store`.
        #[arg(long, default_value = "docs/formal/executors.json")]
        executors: PathBuf,
        #[command(flatten)]
        limits: ObligationLimitsArgs,
        #[command(flatten)]
        reading: ReadingArgs,
    },
    /// Judge a candidate's obligations (docs/adr/0169, D7): each obligation
    /// the generator derives of the documents has a passing discharge under
    /// its key in the integrator's namespace of the discharge cache that an
    /// executor of `--executors` attests, or is refused as
    /// `formal/obligation-undischarged` (an obligation `--list` grandfathers is
    /// reported and does not block); with `--base-obligations`, the base's
    /// generator derives nothing the candidate's does not, or
    /// `formal/derivation-narrowed` unless every commit of `--range` that
    /// changes the deriver changes nothing else and gives its reason
    /// (`- Spec: <why>`); the hand-written manifests agree with the
    /// derivation (`formal/discharge-mismatch`); and the grandfather list
    /// only shrank. Every refusal is said, one diagnostic each.
    Judge {
        /// The documents, each by its path.
        #[arg(required = true)]
        documents: Vec<PathBuf>,
        /// The obligation manifest the base's generator writes of the same
        /// documents (`sce-codegen formal obligations` at the base).
        #[arg(long)]
        base_obligations: Option<PathBuf>,
        /// The commits from the base to the candidate, `<base>..<head>`, read
        /// in the work tree for a commit that narrows the derivation for a
        /// reason.
        #[arg(long, requires = "base_obligations")]
        range: Option<String>,
        /// A path of the deriver, or a directory of it, one flag per path
        /// (this repository's `sce-build/crates/formal/src/formal/obligations.rs` where none
        /// is given).
        #[arg(long, requires = "range")]
        deriver: Vec<String>,
        /// The models manifest (`schemas/sce-formal-models.v1.schema.json`).
        #[arg(long)]
        models: Option<PathBuf>,
        /// The proofs manifest (`schemas/sce-formal-proofs.v1.schema.json`).
        #[arg(long)]
        proofs: Option<PathBuf>,
        /// The traces manifest (`schemas/sce-formal-traces.v1.schema.json`).
        #[arg(long)]
        traces: Option<PathBuf>,
        /// The grandfather list (`schemas/sce-formal-grandfathered.v1.schema.json`).
        #[arg(long)]
        list: Option<PathBuf>,
        /// The base's grandfather list.
        #[arg(long, requires = "list")]
        base_list: Option<PathBuf>,
        /// The discharge cache whose integrator's namespace is read (the
        /// directory `SCE_DISCHARGE_CACHE` names, or
        /// `~/.cache/sce-formal/discharge`, where none is given).
        #[arg(long)]
        store: Option<PathBuf>,
        /// The keys of the integrator's executors and what is revoked
        /// (`schemas/sce-formal-executors.v1.schema.json`).
        #[arg(long, default_value = "docs/formal/executors.json")]
        executors: PathBuf,
        #[command(flatten)]
        limits: ObligationLimitsArgs,
        #[command(flatten)]
        reading: ReadingArgs,
    },
    /// Discharge the generator's inductive obligations of the documents by the
    /// pinned Apalache (docs/adr/0169, D2 and D6), and write the judgment of
    /// each that reaches a verdict
    /// (`schemas/sce-discharge-judgment.v1.schema.json`), in the order of the
    /// obligation manifest; `--obligation` chooses some. A person reads one
    /// line per obligation; under `--error-format=json` each judgment is one
    /// line of JSON on stdout. With `--store` and `--signing-key`, each
    /// judgment is signed by the executor `--executor` names and kept under its
    /// obligation's key in the integrator's namespace of the store, the
    /// records numbered from `--sequence`: what an executor of the integrator
    /// runs. A name that is no inductive obligation of the documents, or a
    /// signing key that is none, is `formal/declaration` (exit 1); no Apalache
    /// or no Java is `formal/tool-unavailable` (exit 15), and so is an
    /// obligation whose run reached no verdict, which keeps no record, once
    /// every other is written.
    Discharge {
        /// The documents, each by its path.
        #[arg(required = true)]
        documents: Vec<PathBuf>,
        /// An obligation to discharge, by the name `formal obligations` gives
        /// it, one flag per obligation; every inductive obligation where none
        /// is named.
        #[arg(long)]
        obligation: Vec<String>,
        /// The executor the judgments name and are signed by, by its key id
        /// in the executors file.
        #[arg(long)]
        executor: String,
        /// The executor's count of the records it signed before these: the
        /// first judgment written is numbered so, and each next one more.
        #[arg(long, default_value_t = 0)]
        sequence: u64,
        /// The discharge cache whose integrator's namespace the signed
        /// judgments are kept in.
        #[arg(long, requires = "signing_key")]
        store: Option<PathBuf>,
        /// The file of the executor's signing key: its Ed25519 seed, 32 bytes
        /// in lowercase hex.
        #[arg(long, requires = "store")]
        signing_key: Option<PathBuf>,
        /// The memory each run is given, megabytes or `auto` (what this
        /// process may use): Apalache's heap and its solver's, one run at a
        /// time.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlc::memory_spec)]
        memory: crate::formal::tlc::Memory,
        #[command(flatten)]
        limits: ObligationLimitsArgs,
        #[command(flatten)]
        reading: ReadingArgs,
    },
    /// Recompute the sample of the attested records of the documents'
    /// inductive obligations a judgment drawn from `--seed` reads
    /// (docs/adr/0169, D6, and its settlement 4): every record made by a
    /// tool whose digest no `--judged-tool` names, and one in `--rate` of
    /// the others, each drawn by the seed and the record's key, is discharged
    /// again by the pinned Apalache and its verdict held to the one the record
    /// states. The same records and seed recompute the same records, in the
    /// order of the obligation manifest. A person reads one line per record
    /// recomputed; under `--error-format=json` each is one line of JSON on
    /// stdout. A recomputation that disagrees voids its record,
    /// `formal/discharge-unattested` naming each (exit 1); no Apalache or no
    /// Java, where a record is drawn, is `formal/tool-unavailable` (exit 15),
    /// and so is a run that reaches no verdict, once every other is compared.
    Recompute {
        /// The documents, each by its path.
        #[arg(required = true)]
        documents: Vec<PathBuf>,
        /// The judgment's seed, whose bytes draw the sample.
        #[arg(long)]
        seed: String,
        /// One record in this many is recomputed, of a tool judged before.
        #[arg(long, default_value_t = crate::formal::attestation::SAMPLE_RATE)]
        rate: u32,
        /// The sha256 of a tool a judgment has judged before, one flag per
        /// tool: every record of any other is recomputed.
        #[arg(long)]
        judged_tool: Vec<String>,
        /// The discharge cache whose integrator's namespace is read (the
        /// directory `SCE_DISCHARGE_CACHE` names, or
        /// `~/.cache/sce-formal/discharge`, where none is given).
        #[arg(long)]
        store: Option<PathBuf>,
        /// The keys of the integrator's executors and what is revoked
        /// (`schemas/sce-formal-executors.v1.schema.json`).
        #[arg(long, default_value = "docs/formal/executors.json")]
        executors: PathBuf,
        /// The memory each run is given, megabytes or `auto` (what this
        /// process may use): Apalache's heap and its solver's, one run at a
        /// time.
        #[arg(long, default_value = "auto", value_parser = crate::formal::tlc::memory_spec)]
        memory: crate::formal::tlc::Memory,
        #[command(flatten)]
        limits: ObligationLimitsArgs,
        #[command(flatten)]
        reading: ReadingArgs,
    },
    /// Print the tools the judges run, as `tools/formal/toolchain.json`
    /// pins them (`schemas/sce-formal-toolchain.v1.schema.json`).
    Toolchain,
    /// Fetch each pinned tool, admit it by its digest and put it where the
    /// judges look, unless the one pinned is there. TLC and Apalache are
    /// installed with the Java runtime they run on; Storm's package is
    /// unpacked, and the system libraries it asks for are the image's. TLAPS
    /// is built from the source of the commit its pin names, with every input
    /// of its build admitted by a pin of its own; Kani
    /// runs on a Rust release `scripts/install_rust.sh` installs, and CBMC's
    /// package is unpacked as Storm's is.
    Install {
        /// Which tool.
        #[arg(long, value_enum, default_value = "all")]
        tool: FormalTool,
    },
}

/// The units of a models manifest `formal models --units` checks.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub(super) enum FormalUnits {
    /// Every run, inductive run and symbolic run.
    All,
    /// The runs TLC searches and the inductive runs Apalache checks.
    Runs,
    /// The symbolic runs alone (docs/adr/0156, D17).
    Symbolic,
    /// No run: every module the runs read, read by SANY alone, which a push
    /// judges in seconds.
    Parse,
}

impl From<FormalUnits> for crate::formal::models::Units {
    fn from(units: FormalUnits) -> Self {
        match units {
            FormalUnits::All => Self::All,
            FormalUnits::Runs => Self::Runs,
            FormalUnits::Symbolic => Self::Symbolic,
            FormalUnits::Parse => Self::Parse,
        }
    }
}

/// A tool `formal install` fetches.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub(super) enum FormalTool {
    All,
    Tlc,
    Verus,
    Apalache,
    /// The Java runtime TLC and Apalache run on, which installing either installs.
    Java,
    /// The probabilistic model checker of the level of quantity (docs/adr/0119).
    Storm,
    /// The TLA+ proof system, for the theorems of arithmetic whose size is
    /// essential (docs/adr/0146, D3).
    Tlaps,
    /// The model checker of Rust, for harnesses generated from the contracts of
    /// a seam (docs/adr/0146, D3).
    Kani,
    /// The model checker of C, for harnesses generated from the contracts of a
    /// C11 seam (docs/adr/0146, D3).
    Cbmc,
}

/// Run one judge of `sce-codegen formal`. See `Commands::Formal`.
pub(super) fn cmd_formal(judge: FormalCommand) {
    use crate::formal::{models, toolchain, FormalError};

    /// The generator every judge of this command is part of, by the digest of
    /// its sources: what a judge's own digest is of, and what a record, a
    /// list and a manifest name as their writer. No judge knows it by itself,
    /// so it is named here once and handed to each.
    const GENERATOR: &str = crate::PROGRAM_SOURCE_DIGEST;

    fn leave(err: FormalError) -> ! {
        current_error_format().emit_and_exit(&err, "")
    }

    /// The obligation manifest of `documents` at `limits`, read as
    /// `reading` says (docs/adr/0169, D5); a document its parser refuses
    /// leaves with its own diagnostic, and one with no model as
    /// `formal/no-translation`.
    fn derived(
        documents: &[PathBuf],
        limits: &ObligationLimitsArgs,
        reading: &ReadingArgs,
    ) -> crate::formal::obligations::Manifest {
        derived_written(documents, limits, reading).0
    }

    /// [`derived`], with the model of each statechart the obligations were
    /// derived from, which their discharger runs.
    fn derived_written(
        documents: &[PathBuf],
        limits: &ObligationLimitsArgs,
        reading: &ReadingArgs,
    ) -> (
        crate::formal::obligations::Manifest,
        Vec<crate::formal::obligations::Written>,
    ) {
        use crate::formal::{obligations, properties::Unread};
        let features = selected_features(limits.features.clone());
        let at = obligations::Limits {
            outside: &limits.outside,
            features: features.as_deref(),
            slots: crate::formal::document_model::Slots {
                events: limits.queue_slots,
                delayed: limits.delayed_slots,
            },
        };
        match obligations::derive_written(GENERATOR, documents, at, reading.reading()) {
            Ok(derived) => derived,
            Err(Unread::Document(refused)) => current_error_format().emit_and_exit(&*refused, ""),
            Err(Unread::Formal(err)) => leave(err),
        }
    }

    /// Run a judge with the one report every judge of `formal` is given:
    /// its lines leave by the error format asked for
    /// (`crate::formal::models::reported`, SCE_ERROR_CONTRACT.md §10.2).
    fn judged<T, E>(judge: impl FnOnce(&mut models::Report<'_>) -> Result<T, E>) -> Result<T, E> {
        let form = match current_error_format() {
            ErrorFormat::Human => models::ReportForm::Human,
            ErrorFormat::Json => models::ReportForm::Records,
        };
        models::reported(
            form,
            &mut |line: &str| out_line(line),
            &mut |line: &str| eprintln!("{line}"),
            judge,
        )
    }

    /// Leave through what SANY said of the modules a judgement of the
    /// properties `document` reads, each read alone by `read`
    /// (`formal properties --parse`): `formal/verdict` where it refused one,
    /// else after the line that it read every module.
    fn read_alone(
        document: &Path,
        read: impl FnOnce(&mut models::Report<'_>) -> Result<models::Parsed, FormalError>,
    ) {
        let reading = judged(|report| -> Result<(), FormalError> {
            let parsed = read(report)?;
            if let Some(err) = parsed.failure(&document.display().to_string()) {
                return Err(err);
            }
            (report.out)("SANY reads every module");
            Ok(())
        });
        if let Err(err) = reading {
            leave(err);
        }
    }

    /// Write what became of each run of TLC a judgement made with `store`,
    /// the store of runs, in the order the runs were numbered: judged, or
    /// read from the store under its key (docs/adr/0230, D7). A judgement
    /// made without one says nothing more.
    fn say_runs(
        store: Option<&crate::formal::run_store::RunStore>,
        report: &mut models::Report<'_>,
    ) {
        for line in store.map(|store| store.said()).unwrap_or_default() {
            (report.out)(&line);
        }
    }

    // Each run of TLC is shown as it starts and as its search goes on, on
    // stderr, where the human form shows what a long judgement does as it
    // goes; the form of records leaves stderr to records alone and stdout to
    // the answer (SCE_ERROR_CONTRACT.md §10.2).
    if matches!(current_error_format(), ErrorFormat::Human) {
        crate::formal::progress::show_with(|line| eprintln!("{line}"));
    }

    match judge {
        FormalCommand::Models {
            manifest,
            only,
            shard,
            units,
            workers,
            memory,
            jobs,
            record,
            unit,
            list,
            kept,
            kept_at,
        } => {
            if list && (shard.is_some() || only.is_some() || !unit.is_empty() || record) {
                cli_exit(CliError::Usage {
                    detail: "formal models: --list judges nothing and lists every unit --units \
                             takes; it takes no --shard, --only, --unit or --record"
                        .to_string(),
                });
            }
            if kept.is_some() && (list || record || matches!(units, FormalUnits::Parse)) {
                cli_exit(CliError::Usage {
                    detail: "formal models: --kept reads the answers of runs; it takes no --list \
                             or --record, and no --units parse"
                        .to_string(),
                });
            }
            if !unit.is_empty() && (shard.is_some() || only.is_some()) {
                cli_exit(CliError::Usage {
                    detail: "formal models: --unit names the units judged; it takes no --shard \
                             or --only"
                        .to_string(),
                });
            }
            if matches!(units, FormalUnits::Parse) && (list || !unit.is_empty()) {
                cli_exit(CliError::Usage {
                    detail: "formal models: --units parse reads every module and judges no \
                             unit; it takes no --list or --unit"
                        .to_string(),
                });
            }
            if list {
                if let Err(err) = judged(|report| {
                    crate::formal::units::list(GENERATOR, &manifest, units.into(), report)
                }) {
                    leave(err);
                }
                return;
            }
            if shard.is_some() && (only.is_some() || record) {
                cli_exit(CliError::Usage {
                    detail:
                        "formal models: --shard checks a part of every module's runs; it takes no \
                             --only or --record"
                            .to_string(),
                });
            }
            if matches!(units, FormalUnits::Parse) && (shard.is_some() || only.is_some() || record)
            {
                cli_exit(CliError::Usage {
                    detail: "formal models: --units parse reads every module and makes no run; it \
                             takes no --shard, --only or --record"
                        .to_string(),
                });
            }
            if record && matches!(units, FormalUnits::Symbolic) {
                cli_exit(CliError::Usage {
                    detail: "formal models: --record writes what TLC's searches measured, and \
                             --units symbolic runs none of them"
                        .to_string(),
                });
            }
            let kept = match kept
                .map(|dir| crate::formal::kept_runs::KeptRuns::at(&dir, kept_at))
                .transpose()
            {
                Ok(kept) => kept,
                Err(err) => leave(err),
            };
            let options = models::Options {
                only: only.as_deref(),
                shard,
                named: &unit,
                units: units.into(),
                resources: crate::formal::tlc::Resources { workers, memory },
                jobs,
                record,
                kept: kept.as_ref(),
            };
            if let Err(err) = judged(|report| models::check(&manifest, &options, report)) {
                leave(err);
            }
        }
        FormalCommand::Theorems {
            manifest,
            only,
            jobs,
            memory,
            record,
            emit_skeleton,
            guard,
        } => {
            use crate::formal::tlaps;
            let options = tlaps::Options {
                generator: GENERATOR,
                only: only.as_deref(),
                budget: tlaps::Budget::of(jobs, memory),
                record,
                emit_skeleton: emit_skeleton.as_deref(),
                guard: guard
                    .unwrap_or(std::time::Duration::from_secs(tlaps::DEFAULT_GUARD_SECONDS)),
            };
            if let Err(err) = judged(|report| tlaps::check(&manifest, &options, report)) {
                leave(err);
            }
        }
        FormalCommand::Proofs { manifest } => {
            if let Err(err) = judged(|report| crate::formal::proofs::check(&manifest, report)) {
                leave(err);
            }
        }
        FormalCommand::Seams {
            manifest,
            root,
            include_dir,
            list,
            list_units,
            memory,
            refuse_premises,
            alone,
            apart,
            tools,
            crates,
            shard,
        } => {
            use crate::formal::{seams, tlaps};
            if let Some(unit) = alone {
                match seams::alone(&manifest, &unit) {
                    Ok(text) => out_line(&text),
                    Err(err) => leave(err),
                }
            } else if list {
                match seams::list(&manifest, &root) {
                    Ok(lines) => {
                        for line in &lines {
                            out_line(line);
                        }
                    }
                    Err(err) => leave(err),
                }
            } else if list_units {
                if let Err(err) = judged(|report| {
                    seams::list_units(GENERATOR, &manifest, &root, &include_dir, report)
                }) {
                    leave(err);
                }
            } else {
                let options = seams::Options {
                    generator: GENERATOR,
                    root: &root,
                    megabytes: tlaps::Budget::of(
                        tlaps::Jobs::Count(std::num::NonZeroUsize::MIN),
                        memory,
                    )
                    .megabytes,
                    include_dirs: &include_dir,
                    refuse_premises,
                    apart: &apart,
                    tools: tools.as_deref(),
                    crates: crates.as_deref(),
                    shard,
                };
                if let Err(err) = judged(|report| seams::check(&manifest, &options, report)) {
                    leave(err);
                }
            }
        }
        FormalCommand::Traces {
            manifest,
            shard,
            workers,
            memory,
        } => {
            if let Err(err) = judged(|report| {
                crate::formal::traces::check(
                    &manifest,
                    crate::formal::tlc::Resources { workers, memory },
                    shard,
                    report,
                )
            }) {
                leave(err);
            }
        }
        FormalCommand::Schedules {
            deployments,
            schedules,
        } => {
            if let Err(err) =
                judged(|report| crate::formal::schedules::check(&deployments, &schedules, report))
            {
                leave(err);
            }
        }
        FormalCommand::Properties {
            properties,
            exploration,
            workers,
            memory,
            jobs,
            record,
            recorded,
            scenarios,
            coverage,
            parse,
            stored,
            unit,
            list,
            reading,
        } => {
            use crate::formal::run_store::RunStore;
            use crate::formal::units::{self as judged_units, Taken};
            use crate::formal::{properties as judged_properties, verdicts};
            // docs/adr/0230, D6: what `--list` and `--unit` take no part of is
            // refused before anything is read, as of `formal models`.
            if list
                && (!unit.is_empty()
                    || record.is_some()
                    || recorded.is_some()
                    || scenarios.is_some()
                    || coverage
                    || parse
                    || stored)
            {
                cli_exit(CliError::Usage {
                    detail: "formal properties: --list judges nothing and lists every unit of the \
                             judgement; it takes no --unit, --record, --recorded, --scenarios, \
                             --coverage, --parse or --stored"
                        .to_string(),
                });
            }
            if !unit.is_empty() && (record.is_some() || recorded.is_some() || parse) {
                cli_exit(CliError::Usage {
                    detail: "formal properties: --unit judges the units it names, and a record is \
                             of a whole judgement; it takes no --record, --recorded or --parse"
                        .to_string(),
                });
            }
            // docs/adr/0230, D5: the store of runs is read only where it is
            // asked for, which no gate and no landing judge does.
            let store = if stored {
                match RunStore::local(GENERATOR) {
                    Ok(store) => Some(store),
                    Err(err) => leave(err),
                }
            } else {
                None
            };
            let subject =
                match judged_properties::read_subject(&properties, &exploration, reading.reading())
                {
                    Ok(subject) => subject,
                    Err(judged_properties::Unread::Document(refused)) => {
                        current_error_format().emit_and_exit(&*refused, "")
                    }
                    Err(judged_properties::Unread::Formal(err)) => leave(err),
                };
            let documents = match subject {
                judged_properties::Subject::Machine(documents) => *documents,
                judged_properties::Subject::Deployment(documents) => {
                    // docs/adr/0214, D8: a judgement of a deployment is of
                    // the product of its machines. Its record, a scenario of
                    // it and its coverage are of one machine, and each asked
                    // of a deployment is refused by name.
                    let asked: Vec<&str> = [
                        ("--record", record.is_some()),
                        ("--recorded", recorded.is_some()),
                        ("--scenarios", scenarios.is_some()),
                        ("--coverage", coverage),
                        ("--list", list),
                        ("--unit", !unit.is_empty()),
                    ]
                    .into_iter()
                    .filter_map(|(option, asked)| asked.then_some(option))
                    .collect();
                    if !asked.is_empty() {
                        leave(FormalError::Declaration {
                            manifest: properties.display().to_string(),
                            problems: vec![format!(
                                "is of a deployment of machines, whose judgement is of their \
                                 product (docs/adr/0214, D8), and {} is of the judgement of one \
                                 machine",
                                asked.join(", ")
                            )],
                        });
                    }
                    if parse {
                        let resources = crate::formal::tlc::Resources { workers, memory };
                        // docs/adr/0214, D9: an exploration that writes
                        // <sce:composed/> searches no product, and reads the
                        // modules of each machine's own judgement.
                        read_alone(&properties, |report| {
                            if documents.exploration.model.composed {
                                verdicts::composition::parse(&documents, resources, report)
                            } else {
                                verdicts::deployment::parse(&documents, resources, report)
                            }
                        });
                        return;
                    }
                    let judging = judged(|report| -> Result<(), FormalError> {
                        let resources = crate::formal::tlc::Resources { workers, memory };
                        let shown = properties.display().to_string();
                        // docs/adr/0214, D9: an exploration that writes
                        // <sce:composed/> searches no product, and the
                        // machines' own judgements are composed.
                        let judged = if documents.exploration.model.composed {
                            verdicts::composition::judge(
                                GENERATOR,
                                &documents,
                                resources,
                                jobs,
                                store.as_ref(),
                                report,
                            )
                            .map(|judgement| judgement.failure(&shown))
                        } else {
                            verdicts::deployment::judge(
                                &documents,
                                resources,
                                jobs,
                                store.as_ref(),
                                report,
                            )
                            .map(|judgement| judgement.failure(&shown))
                        };
                        say_runs(store.as_ref(), report);
                        if let Some(err) = judged? {
                            return Err(err);
                        }
                        (report.out)("every property holds as judged");
                        Ok(())
                    });
                    if let Err(err) = judging {
                        leave(err);
                    }
                    return;
                }
            };
            // A record names the documents it judged, by their digests, and
            // no deployment: one made of a machine as its deployment places
            // it would be read back as the judgement of the machine as
            // written. Each is refused by name beside `--deploy`.
            if let Some(deployment) = &reading.deploy {
                let asked: Vec<&str> = [
                    ("--record", record.is_some()),
                    ("--recorded", recorded.is_some()),
                ]
                .into_iter()
                .filter_map(|(option, asked)| asked.then_some(option))
                .collect();
                if !asked.is_empty() {
                    leave(FormalError::Declaration {
                        manifest: properties.display().to_string(),
                        problems: vec![format!(
                            "is judged of its machine as the deployment {} places it (`--deploy`), \
                             and {} is of a record, which names the documents a judgement is of and \
                             no deployment",
                            deployment.display(),
                            asked.join(", ")
                        )],
                    });
                }
            }
            if parse {
                let resources = crate::formal::tlc::Resources { workers, memory };
                read_alone(&properties, |report| {
                    verdicts::parse(&documents, resources, report)
                });
                return;
            }
            if list {
                // The documents are written as every judgement of them writes
                // them, refused alike, and no tool is admitted.
                let listing = judged(|report| -> Result<(), FormalError> {
                    let written = judged_properties::write(&documents)?;
                    judged_units::properties_list(GENERATOR, &documents, &written, report)
                });
                if let Err(err) = listing {
                    leave(err);
                }
                return;
            }
            let judging = judged(|report| -> Result<(), FormalError> {
                let judgement = match &recorded {
                    Some(path) => {
                        let shown = path.display().to_string();
                        let text = std::fs::read_to_string(path).map_err(|e| {
                            FormalError::Declaration {
                                manifest: shown.clone(),
                                problems: vec![format!("cannot be read: {e}")],
                            }
                        })?;
                        let current = verdicts::Digests::of(GENERATOR, &documents);
                        let judgement =
                            verdicts::read_record(&text, &current).map_err(|problems| {
                                FormalError::Declaration {
                                    manifest: shown,
                                    problems,
                                }
                            })?;
                        verdicts::report(&judgement, report);
                        judgement
                    }
                    None => {
                        let written = judged_properties::write(&documents)?;
                        let written = if unit.is_empty() {
                            written
                        } else {
                            match judged_units::properties_taken(&documents, &written, &unit)? {
                                Taken::Declaration => {
                                    (report.out)(judged_units::PROPERTIES_DECLARED);
                                    return Ok(());
                                }
                                Taken::Module(taken) => *taken,
                            }
                        };
                        let judged = verdicts::judge_written(
                            GENERATOR,
                            &documents,
                            &written,
                            crate::formal::tlc::Resources { workers, memory },
                            verdicts::Asked {
                                coverage,
                                at_once: jobs,
                                stored: store.as_ref(),
                            },
                            report,
                        );
                        say_runs(store.as_ref(), report);
                        judged?
                    }
                };
                if let Some(dir) = &scenarios {
                    std::fs::create_dir_all(dir)
                        .and_then(|()| {
                            judgement
                                .scenarios()
                                .into_iter()
                                .try_for_each(|(name, run)| {
                                    std::fs::write(dir.join(name), run.to_json())
                                })
                        })
                        .map_err(|e| FormalError::ToolUnavailable {
                            tool: "the scenarios' directory".to_string(),
                            detail: format!("cannot write into {}: {e}", dir.display()),
                        })?;
                }
                if let Some(path) = &record {
                    std::fs::write(path, judgement.to_text()).map_err(|e| {
                        FormalError::ToolUnavailable {
                            tool: "the record's file".to_string(),
                            detail: format!("cannot write {}: {e}", path.display()),
                        }
                    })?;
                }
                if let Some(err) = judgement.failure(&properties.display().to_string()) {
                    return Err(err);
                }
                (report.out)("every property holds as judged");
                Ok(())
            });
            if let Err(err) = judging {
                leave(err);
            }
        }
        FormalCommand::Paths {
            properties,
            exploration,
            memory,
            suite,
            reading,
        } => {
            use crate::formal::{paths, properties as judged_properties};
            let documents =
                match judged_properties::read(&properties, &exploration, reading.reading()) {
                    Ok(documents) => documents,
                    Err(judged_properties::Unread::Document(refused)) => {
                        current_error_format().emit_and_exit(&*refused, "")
                    }
                    Err(judged_properties::Unread::Formal(err)) => leave(err),
                };
            let choosing = judged(|report| -> Result<(), FormalError> {
                let chosen = paths::choose(&documents, memory, report)?;
                paths::write_suite(&suite, &chosen)?;
                (report.out)(&chosen.suite.summary());
                Ok(())
            });
            if let Err(err) = choosing {
                leave(err);
            }
        }
        FormalCommand::Quantities {
            manifest,
            workers,
            memory,
            reading,
        } => {
            let reading = reading.reading();
            if let Err(err) = judged(|report| {
                crate::formal::quantities::check(
                    &manifest,
                    reading,
                    crate::formal::tlc::Resources { workers, memory },
                    report,
                )
            }) {
                leave(err);
            }
        }
        FormalCommand::Isolation {
            ranges,
            models: models_path,
            proofs: proofs_path,
            seams: seams_path,
        } => {
            use crate::formal::isolation;
            let declared = isolation::Declared {
                models: models_path,
                proofs: proofs_path,
                seams: seams_path,
            };
            match judged(|report| isolation::check(Path::new("."), &declared, &ranges, report)) {
                Ok(()) => {}
                Err(isolation::Failure::Refused(err)) => leave(err),
                Err(isolation::Failure::Unreadable(detail)) => cli_exit(CliError::Usage {
                    detail: format!("formal isolation: the range could not be read: {detail}"),
                }),
            }
        }
        FormalCommand::Obligations {
            documents,
            limits,
            reading,
        } => {
            use crate::formal::obligations;
            let manifest = derived(&documents, &limits, &reading);
            match current_error_format() {
                ErrorFormat::Human => {
                    for line in obligations::listing(&manifest) {
                        out_line(&line);
                    }
                }
                ErrorFormat::Json => out_line(
                    &serde_json::to_string(&manifest)
                        .expect("an obligation manifest is JSON: texts, numbers and lists"),
                ),
            }
        }
        FormalCommand::Costs {
            documents,
            features,
            reading,
        } => {
            use crate::formal::{costs, properties::Unread};
            let features = selected_features(features);
            let computed = costs::derive(
                GENERATOR,
                &documents,
                features.as_deref(),
                reading.reading(),
            );
            let listing = match computed {
                Ok(listing) => listing,
                Err(Unread::Document(refused)) => {
                    current_error_format().emit_and_exit(&*refused, "")
                }
                Err(Unread::Formal(err)) => leave(err),
            };
            match current_error_format() {
                ErrorFormat::Human => {
                    for line in costs::listing(&listing) {
                        out_line(&line);
                    }
                }
                ErrorFormat::Json => out_line(
                    &serde_json::to_string(&listing)
                        .expect("a cost listing is JSON: texts, numbers and lists"),
                ),
            }
        }
        FormalCommand::Allowlist { manifest, base } => {
            use crate::formal::allowlist;
            let options = allowlist::Options {
                base: base.as_deref(),
            };
            if let Err(err) = judged(|report| allowlist::check(&manifest, &options, report)) {
                leave(err);
            }
        }
        FormalCommand::Discharges {
            documents,
            models: models_path,
            proofs,
            traces,
            limits,
            reading,
        } => {
            use crate::formal::discharges;
            let manifest = derived(&documents, &limits, &reading);
            let manifests = discharges::Manifests {
                models: models_path.as_deref(),
                proofs: proofs.as_deref(),
                traces: traces.as_deref(),
            };
            let obligations = discharges::Derived::of(&manifest);
            if let Err(err) = judged(|report| discharges::check(&obligations, &manifests, report)) {
                leave(err);
            }
        }
        FormalCommand::Grandfather {
            documents,
            list,
            base,
            base_obligations,
            write,
            store,
            executors,
            limits,
            reading,
        } => {
            use crate::formal::attestation::{self, Held};
            use crate::formal::{derived as written, discharge, discharges, grandfather};
            let manifest = derived(&documents, &limits, &reading);
            let obligations = discharges::Derived::of(&manifest);
            let shown = list.display().to_string();
            let read_store = store.as_ref().map(|root| {
                let trust =
                    attestation::read_executors(&executors).unwrap_or_else(|err| leave(err));
                (discharge::Store::at(root), trust)
            });
            let base_manifest = base_obligations
                .as_deref()
                .map(written::read)
                .transpose()
                .unwrap_or_else(|err| leave(err));
            let base_kinds = base_manifest.as_ref().map(written::Read::kinds);
            if let (true, Some((store, trust))) = (write, &read_store) {
                let current = if list.exists() {
                    grandfather::read(&list).unwrap_or_else(|err| leave(err))
                } else {
                    grandfather::List::of(Vec::new())
                };
                let introduced = base_kinds
                    .as_ref()
                    .map(|kinds| grandfather::introduced(&obligations, kinds))
                    .unwrap_or_default();
                let concluded = |obligation: &discharges::Derived<'_>| -> grandfather::Concluded {
                    match attestation::held(store, obligation.key, trust) {
                        Held::Passes => Ok(None),
                        Held::Refuted(why) => Ok(Some(why)),
                        Held::Unjudged(why) => Err(why),
                        Held::Refused(err) => Err(format!("its record is refused: {err}")),
                    }
                };
                let rewritten = grandfather::written(
                    &current,
                    &obligations,
                    &introduced,
                    &store.root().display().to_string(),
                    &concluded,
                )
                .unwrap_or_else(|err| leave(err));
                if let Err(e) = std::fs::write(&list, rewritten.text()) {
                    leave(FormalError::Declaration {
                        manifest: shown,
                        problems: vec![format!("cannot be written: {e}")],
                    });
                }
                out_line(&format!(
                    "{shown}: {} obligation(s) grandfathered, of {} derived, written",
                    rewritten.grandfathered.len(),
                    obligations.len()
                ));
                return;
            }
            let candidate = grandfather::read(&list).unwrap_or_else(|err| leave(err));
            let base_list = base
                .as_deref()
                .map(grandfather::read)
                .transpose()
                .unwrap_or_else(|err| leave(err));
            let against = base_list
                .as_ref()
                .zip(base_kinds.as_ref())
                .map(|(list, kinds)| grandfather::Base { list, kinds });
            // An entry whose obligation has a passing attested discharge in
            // the store given is stale; with no store, none is read so.
            let passes = |name: &str| {
                read_store.as_ref().is_some_and(|(store, trust)| {
                    obligations
                        .iter()
                        .find(|obligation| obligation.name == name)
                        .is_some_and(|obligation| {
                            matches!(
                                attestation::held(store, obligation.key, trust),
                                Held::Passes
                            )
                        })
                })
            };
            if let Err(err) = judged(|report| {
                grandfather::judge(&shown, &candidate, against, &obligations, &passes, report)
            }) {
                leave(err);
            }
        }
        FormalCommand::Judge {
            documents,
            base_obligations,
            range,
            deriver,
            models: models_path,
            proofs,
            traces,
            list,
            base_list,
            store,
            executors,
            limits,
            reading,
        } => {
            use crate::formal::{
                attestation, derived as written, discharge, discharges, grandfather,
                judge as judgment,
            };
            let manifest = derived(&documents, &limits, &reading);
            let obligations = discharges::Derived::of(&manifest);
            let base = base_obligations
                .as_deref()
                .map(written::read)
                .transpose()
                .unwrap_or_else(|err| leave(err));
            let base_shown = base_obligations
                .as_ref()
                .map(|path| path.display().to_string());
            let reasoned = match &range {
                Some(range) => {
                    let deriver: Vec<String> = if deriver.is_empty() {
                        judgment::DERIVER
                            .iter()
                            .map(|path| path.to_string())
                            .collect()
                    } else {
                        deriver
                    };
                    judgment::reasoned_narrowing(Path::new("."), range, &deriver)
                        .unwrap_or_else(|err| leave(err))
                }
                None => None,
            };
            let candidate = list
                .as_deref()
                .map(grandfather::read)
                .transpose()
                .unwrap_or_else(|err| leave(err));
            let base_list = base_list
                .as_deref()
                .map(grandfather::read)
                .transpose()
                .unwrap_or_else(|err| leave(err));
            let list_shown = list.as_ref().map(|path| path.display().to_string());
            let store = match store {
                Some(root) => discharge::Store::at(root),
                None => discharge::Store::local().unwrap_or_else(|err| leave(err)),
            };
            let trust = attestation::read_executors(&executors).unwrap_or_else(|err| leave(err));
            let case = judgment::Case {
                derived: &obligations,
                base: base_shown.as_deref().zip(base.as_ref()),
                reasoned: reasoned.as_deref(),
                manifests: discharges::Manifests {
                    models: models_path.as_deref(),
                    proofs: proofs.as_deref(),
                    traces: traces.as_deref(),
                },
                lists: list_shown
                    .as_deref()
                    .zip(candidate.as_ref())
                    .map(|(shown, candidate)| judgment::Lists {
                        shown,
                        candidate,
                        base: base_list.as_ref(),
                    }),
                store: &store,
                trust: &trust,
            };
            if let Err(err) = judged(|report| judgment::judge(&case, report)) {
                leave(err);
            }
        }
        FormalCommand::Discharge {
            documents,
            obligation,
            executor,
            sequence,
            store,
            signing_key,
            memory,
            limits,
            reading,
        } => {
            use crate::formal::{apalache, attestation, discharge, discharger};
            let (manifest, written) = derived_written(&documents, &limits, &reading);
            let chosen = discharger::chosen(&manifest, &written, &obligation)
                .unwrap_or_else(|err| leave(err));
            let signer = store
                .as_ref()
                .zip(signing_key.as_deref())
                .map(|(root, key)| {
                    let pair = discharger::signing_key(key).unwrap_or_else(|err| leave(err));
                    (discharge::Store::at(root), pair)
                });
            let pins = toolchain::pinned();
            let tool =
                toolchain::admitted_apalache(&pins.apalache).unwrap_or_else(|err| leave(err));
            let java_home = toolchain::admitted_java(&pins.java).unwrap_or_else(|err| leave(err));
            let with = discharger::Discharging {
                tools: apalache::Tools {
                    tool: &tool,
                    java_home: &java_home,
                },
                memory,
                outside: &limits.outside,
            };
            let made_by = discharger::apalache_tool();
            let mut next = sequence;
            let mut unjudged = Vec::new();
            for one in &chosen {
                let name = &one.obligation.name;
                let ended = discharger::discharge(one, with).unwrap_or_else(|err| leave(err));
                let Some(judgment) = discharger::judgment(
                    GENERATOR,
                    name,
                    &one.obligation.key,
                    &ended,
                    &made_by,
                    &executor,
                    next,
                ) else {
                    let why = ended.why.unwrap_or_default();
                    if matches!(current_error_format(), ErrorFormat::Human) {
                        out_line(&format!("{name}: no verdict, no record: {why}"));
                    }
                    unjudged.push(format!("{name}: {why}"));
                    continue;
                };
                next += 1;
                let kept = signer.as_ref().map(|(store, pair)| {
                    let envelope = attestation::attest(&judgment, pair);
                    attestation::put(store, &one.obligation.key, &envelope).unwrap_or_else(
                        |detail| {
                            leave(FormalError::ToolUnavailable {
                                tool: "the discharge cache".to_string(),
                                detail,
                            })
                        },
                    )
                });
                match current_error_format() {
                    ErrorFormat::Human => {
                        out_line(&format!("{name}: {}", judgment.concluded()));
                        if let Some(at) = kept {
                            out_line(&format!("  kept at {}", at.display()));
                        }
                    }
                    ErrorFormat::Json => out_line(
                        &serde_json::to_string(&judgment)
                            .expect("a judgment is JSON: texts, numbers and maps"),
                    ),
                }
            }
            if !unjudged.is_empty() {
                leave(FormalError::ToolUnavailable {
                    tool: "Apalache".to_string(),
                    detail: format!(
                        "{} obligation(s) reached no verdict and keep no record: {}",
                        unjudged.len(),
                        unjudged.join("; ")
                    ),
                });
            }
        }
        FormalCommand::Recompute {
            documents,
            seed,
            rate,
            judged_tool,
            store,
            executors,
            memory,
            limits,
            reading,
        } => {
            use crate::formal::recompute::{self, Again, Recomputed};
            use crate::formal::{apalache, attestation, discharge, discharger};
            let (manifest, written) = derived_written(&documents, &limits, &reading);
            let chosen =
                discharger::chosen(&manifest, &written, &[]).unwrap_or_else(|err| leave(err));
            let store = match store {
                Some(root) => discharge::Store::at(root),
                None => discharge::Store::local().unwrap_or_else(|err| leave(err)),
            };
            let trust = attestation::read_executors(&executors).unwrap_or_else(|err| leave(err));
            // The records read, in the order of the obligation manifest: the
            // attested judgment under the key of each obligation a discharger
            // here runs. One void, absent or refused is the judge's to report,
            // and no recomputation's.
            let read: Vec<attestation::Judgment> = manifest
                .obligations
                .iter()
                .filter(|obligation| {
                    chosen
                        .iter()
                        .any(|one| one.obligation.key == obligation.key)
                })
                .filter_map(
                    |obligation| match attestation::find(&store, &obligation.key, &trust) {
                        Ok(Some(attestation::Found::Admitted(judgment))) => Some(*judgment),
                        Ok(Some(attestation::Found::Void(_)) | None) | Err(_) => None,
                    },
                )
                .collect();
            let judged: BTreeSet<&str> = judged_tool.iter().map(String::as_str).collect();
            let made_by = discharger::apalache_tool();
            // The pinned tools, admitted for the first record drawn: a sample
            // of none runs nothing and needs none.
            let mut tools: Option<(PathBuf, PathBuf)> = None;
            let recomputed =
                recompute::recompute(&read, &judged, seed.as_bytes(), rate, |judgment| {
                    let one = chosen
                        .iter()
                        .find(|one| one.obligation.key == judgment.key)
                        .expect("every record read is of an obligation chosen");
                    if judgment.discharger != discharger::DISCHARGER
                        || judgment.tool.sha256 != made_by.sha256
                    {
                        return Ok(Again::NoVerdict(format!(
                            "made by {} {} ({}), and this build runs {} {} ({})",
                            judgment.tool.name,
                            judgment.tool.version,
                            judgment.tool.sha256,
                            made_by.name,
                            made_by.version,
                            made_by.sha256
                        )));
                    }
                    let (tool, java_home) = match tools.take() {
                        Some(admitted) => admitted,
                        None => {
                            let pins = toolchain::pinned();
                            (
                                toolchain::admitted_apalache(&pins.apalache)?,
                                toolchain::admitted_java(&pins.java)?,
                            )
                        }
                    };
                    let with = discharger::Discharging {
                        tools: apalache::Tools {
                            tool: &tool,
                            java_home: &java_home,
                        },
                        memory,
                        outside: &limits.outside,
                    };
                    let ended = discharger::discharge(one, with);
                    tools = Some((tool, java_home));
                    let ended = ended?;
                    Ok(match ended.outcome.verdict() {
                        Some(verdict) => Again::Verdict(verdict),
                        None => Again::NoVerdict(ended.why.unwrap_or_default()),
                    })
                })
                .unwrap_or_else(|err| leave(err));
            let mut unjudged = Vec::new();
            for one in &recomputed {
                let name = &one.judgment.obligation;
                let recorded = recompute::shown(one.judgment.verdict);
                let (again, why) = match &one.recomputed {
                    Recomputed::Agrees => (Some(recorded), None),
                    Recomputed::Disagrees { again, .. } => (Some(recompute::shown(*again)), None),
                    Recomputed::NoVerdict(why) => {
                        unjudged.push(format!("{name}: {why}"));
                        (None, Some(why.as_str()))
                    }
                };
                match current_error_format() {
                    ErrorFormat::Human => out_line(&match &one.recomputed {
                        Recomputed::Agrees => format!("{name}: recorded {recorded}, agrees"),
                        Recomputed::Disagrees { again, .. } => format!(
                            "{name}: recorded {recorded}, recomputed {}: void",
                            recompute::shown(*again)
                        ),
                        Recomputed::NoVerdict(why) => {
                            format!("{name}: recorded {recorded}, no verdict again: {why}")
                        }
                    }),
                    ErrorFormat::Json => out_line(
                        &serde_json::json!({
                            "obligation": name,
                            "key": one.judgment.key,
                            "executor": one.judgment.executor,
                            "sequence": one.judgment.sequence,
                            "recorded": recorded,
                            "recomputed": again,
                            "agrees": one.recomputed == Recomputed::Agrees,
                            "why": why,
                        })
                        .to_string(),
                    ),
                }
            }
            if matches!(current_error_format(), ErrorFormat::Human) {
                out_line(&format!(
                    "{} of {} record(s) recomputed, drawn by the seed one in {rate}",
                    recomputed.len(),
                    read.len()
                ));
            }
            if let Some(err) = recompute::voided(&recomputed) {
                leave(err);
            }
            if !unjudged.is_empty() {
                leave(FormalError::ToolUnavailable {
                    tool: "Apalache".to_string(),
                    detail: format!(
                        "{} recomputation(s) reached no verdict: {}",
                        unjudged.len(),
                        unjudged.join("; ")
                    ),
                });
            }
        }
        FormalCommand::Toolchain => out_line(toolchain::TOOLCHAIN_JSON.trim_end()),
        FormalCommand::Install { tool } => {
            use crate::formal::tools::Tools;
            let pins = toolchain::pinned();
            let kept = Tools::of_the_account().unwrap_or_else(|err| leave(err));
            let said = |what: &str, installed: toolchain::Installed| match installed {
                toolchain::Installed::Present(at) => {
                    out_line(&format!("{what} is at {}", at.display()))
                }
                toolchain::Installed::Fetched(at) => {
                    out_line(&format!("{what} fetched, admitted, at {}", at.display()))
                }
            };
            if matches!(
                tool,
                FormalTool::All | FormalTool::Java | FormalTool::Tlc | FormalTool::Apalache
            ) {
                let place = toolchain::java_place(&pins.java).unwrap_or_else(|err| leave(err));
                match toolchain::install_java(&pins.java, &place) {
                    Ok(installed) => said(&format!("Java {}", pins.java.version), installed),
                    Err(err) => leave(err),
                }
            }
            if matches!(tool, FormalTool::All | FormalTool::Tlc) {
                let place = toolchain::tlc_home(&pins.tlc).unwrap_or_else(|err| leave(err));
                match toolchain::install_tlc(&pins.tlc_build(), &place) {
                    Ok(installed) => said(&format!("TLC {}", pins.tlc.version), installed),
                    Err(err) => leave(err),
                }
            }
            if matches!(tool, FormalTool::All | FormalTool::Verus) {
                match toolchain::install_verus(&pins.verus, &kept.verus(&pins.verus)) {
                    Ok(installed) => said(&format!("Verus {}", pins.verus.version), installed),
                    Err(err) => leave(err),
                }
            }
            if matches!(tool, FormalTool::All | FormalTool::Apalache) {
                let place =
                    toolchain::apalache_place(&pins.apalache).unwrap_or_else(|err| leave(err));
                match toolchain::install_apalache(&pins.apalache, &place) {
                    Ok(installed) => {
                        said(&format!("Apalache {}", pins.apalache.version), installed)
                    }
                    Err(err) => leave(err),
                }
            }
            if matches!(tool, FormalTool::All | FormalTool::Storm) {
                let place = toolchain::storm_place(&pins.storm).unwrap_or_else(|err| leave(err));
                match toolchain::install_storm(&pins.storm, &place) {
                    Ok(installed) => said(&format!("Storm {}", pins.storm.version), installed),
                    Err(err) => leave(err),
                }
            }
            if matches!(tool, FormalTool::All | FormalTool::Tlaps) {
                let place = toolchain::tlaps_place(&pins.tlaps).unwrap_or_else(|err| leave(err));
                match toolchain::install_tlaps(&pins.tlaps_build(), &place) {
                    Ok(installed) => said(&format!("TLAPS {}", pins.tlaps.version), installed),
                    Err(err) => leave(err),
                }
            }
            if matches!(tool, FormalTool::All | FormalTool::Kani) {
                match toolchain::install_kani(&pins.kani, &kept.kani(&pins.kani)) {
                    Ok(installed) => said(&format!("Kani {}", pins.kani.version), installed),
                    Err(err) => leave(err),
                }
            }
            if matches!(tool, FormalTool::All | FormalTool::Cbmc) {
                match toolchain::install_cbmc(&pins.cbmc, &kept.cbmc(&pins.cbmc)) {
                    Ok(installed) => said(&format!("CBMC {}", pins.cbmc.version), installed),
                    Err(err) => leave(err),
                }
            }
        }
    }
}

/// Which text of a document's model `sce-codegen model` writes.
pub(super) enum ModelText<'a> {
    /// The module over Appendix D.
    Module,
    /// The flat module the module extends (`--flat`).
    Flat,
    /// The timed module, which extends the module (`--timed`).
    Timed,
    /// The module of the assumptions the flat module extends
    /// (`--assumptions`).
    Assumptions,
    /// The Houdini entry of the flat module, as JSON (`--houdini`).
    Houdini,
    /// The self-composed module, which extends the module
    /// (`--self-composed`).
    SelfComposed,
    /// The second encoding, in the environment given (`--jani`).
    Jani(&'a crate::formal::document_jani::Environment),
}

/// Write the model of `model`, read from `scxml`, over Appendix D, its flat
/// module, its timed module, its assumptions module, the Houdini entry of its
/// flat module, or its second encoding, as `text` asks.
/// See `Commands::Model`.
pub(super) fn cmd_model(
    scxml: &str,
    model: &crate::model::SCXMLModel,
    options: crate::formal::document_model::Options<'_>,
    text: ModelText<'_>,
    error_format: ErrorFormat,
) {
    let written =
        match text {
            ModelText::Jani(environment) => {
                crate::formal::document_jani::write(model, scxml, options, environment)
                    .map(|written| written.text)
            }
            ModelText::Flat => crate::formal::document_model::write(model, scxml, options)
                .map(|written| written.flat),
            ModelText::Timed => crate::formal::document_model::write(model, scxml, options)
                .map(|written| written.timed),
            ModelText::Assumptions => crate::formal::document_model::write(model, scxml, options)
                .map(|written| written.assumptions),
            ModelText::Houdini => {
                crate::formal::document_model::write(model, scxml, options).map(|written| {
                    let entry = written.houdini_entry(options.w3c_verdict);
                    let mut json = serde_json::to_string_pretty(&entry)
                        .expect("an entry of names and lists is JSON");
                    json.push('\n');
                    json
                })
            }
            ModelText::Module => crate::formal::document_model::write(model, scxml, options)
                .map(|written| written.text),
            ModelText::SelfComposed => crate::formal::document_model::write(model, scxml, options)
                .and_then(|written| crate::formal::self_composed::write(&written, scxml))
                .map(|written| written.text),
        };
    match written {
        Ok(text) => out_bytes(text.as_bytes()),
        Err(err) => error_format.emit_and_exit(&err, ""),
    }
}

/// Write a seam's contract module, or the configuration of the run that
/// explores it. See `Commands::ContractModule`.
pub(super) fn cmd_contract_module(
    scxml_path: &str,
    config: bool,
    include_dirs: &[String],
    error_format: ErrorFormat,
) {
    let extra_dirs: Vec<PathBuf> = include_dirs.iter().map(PathBuf::from).collect();
    let written = crate::seam_contract_module_file(
        Path::new(scxml_path),
        &extra_dirs,
        &crate::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|err| error_format.emit_forge_and_exit(&err));
    match written {
        Some(module) if config => out_bytes(module.config.as_bytes()),
        Some(module) => out_bytes(module.text.as_bytes()),
        None => cli_exit(CliError::Usage {
            detail: format!(
                "contract-module writes the contract of a seam of an abstract state or a \
                 world state (docs/adr/0170, D4), and {scxml_path} is no such seam"
            ),
        }),
    }
}
