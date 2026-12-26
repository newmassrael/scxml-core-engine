// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a construct requires (docs/adr/0169, D3): the table of the
//! constructs whose correctness rests on a property beyond the generic
//! obligations of D2, each with that property, the record that decides it,
//! what discharges it, and whether this generator derives its obligations.
//! [`ROWS`] is the table as data: `docs/SCE_ACCEPTED_SUBSET.md` prints it
//! ([`appendix`]) and the obligation manifest derives from it
//! ([`super::obligations`]).
//!
//! A row whose construct names its property itself is derived. A binding of
//! a deployment that declares `delivery: causal`, `ordering: required` or
//! `receipt: durable` names the connector whose promise the machines it
//! joins rely on, and the obligation is the connector's: that the module of
//! its mechanism refines its promise module, as TLC checks at each
//! configuration [`Connector::runs`] names (docs/adr/0156, D8: a machine is
//! checked against the promises of its connectors, and each connector keeps
//! its own). A machine of a deployment that keeps its sessions under its
//! key's lease (a keyed pool, `sessions:`) names the connector that writes
//! them under the lease's fence, `CheckpointWrite.tla` refining
//! `CheckpointService.tla`: the row of a lease or a fence.
//!
//! No obligation is stated over a promise the generator does not hold: a
//! declaration no row holds ([`named`], [`pooled`]), and a connector whose
//! promise module, or a module a run reads, is not held under the name it
//! gives, whose module does not instantiate its promise, or whose run does
//! not check the refinement ([`kept`]), refuse the deployment that names
//! them. The row of a view whose rows have an audience is derived of the
//! statement a properties document makes of it: of each `<data>` of a
//! statechart that holds a view with a viewer, each `<sce:noninterference
//! view>` of that view is an invariant of the machine's self-composed model
//! under the statement's specification, as TLC checks it (docs/adr/0151, D7
//! and step 4 of its order). The row of a machine that
//! publishes a value computed from a filtered table is derived of the
//! statement of the machine: of each statechart that binds a filtered table
//! (a table a view reads through `<sce:visible>`, whose rows reach a viewer
//! only as that view's value for the viewer, docs/adr/0151, D9 and D10), each
//! `<sce:noninterference/>` a properties document of it states is an
//! invariant of its self-composed model, as TLC checks it: the certification
//! of D10 proves it for every size, and the model checks it per document
//! (docs/adr/0151, open question 6). A row whose property a document must
//! declare in a form of its own, or whose construct the generator does not
//! read yet, waits for what
//! [`Derived::Waits`] names: it derives nothing and refuses nothing until
//! then, so the manifest lists its kind as not wholly derived.

use super::{iteration, models, toolchain};

/// One row of the table.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    /// The construct a document uses.
    pub construct: &'static str,
    /// The property the construct requires.
    pub property: &'static str,
    /// The record that decides the construct and its property.
    pub record: &'static str,
    /// What discharges the property, as the record names it.
    pub discharged_by: &'static str,
    /// Whether the generator derives the obligations of the row.
    pub derived: Derived,
}

impl Row {
    /// The declarations of a binding the row reads, each naming a connector;
    /// none where the row derives none of a binding.
    pub fn declared(&self) -> &'static [Declared] {
        match self.derived {
            Derived::Binding(declared) => declared,
            Derived::Pool(_)
            | Derived::ViewStatement
            | Derived::MachineStatement
            | Derived::Waits(_) => &[],
        }
    }

    /// The connector a keyed pool names where the row is of one.
    pub fn pooled(&self) -> Option<&'static Connector> {
        match self.derived {
            Derived::Pool(connector) => Some(connector),
            Derived::Binding(_)
            | Derived::ViewStatement
            | Derived::MachineStatement
            | Derived::Waits(_) => None,
        }
    }
}

/// Whether the obligations of a row are derived.
#[derive(Debug, Clone, Copy)]
pub enum Derived {
    /// Of each binding of a deployment that declares one of these, the
    /// promise of the connector it names.
    Binding(&'static [Declared]),
    /// Of each machine of a deployment that keeps its sessions under its
    /// key's lease and the lease's fence (a keyed pool, `sessions:`,
    /// docs/adr/0107), the promise of the connector that writes them, at
    /// every run of the connector.
    Pool(&'static Connector),
    /// Of each `<data>` of a statechart that holds a view with a viewer, each
    /// `<sce:noninterference view>` a properties document of the machine
    /// states of that view: its invariant on the machine's self-composed
    /// model (docs/adr/0151, D7 and step 4 of its order).
    ViewStatement,
    /// Of each statechart that binds a filtered table, each
    /// `<sce:noninterference/>` a properties document of the machine states:
    /// its invariant on the machine's self-composed model (docs/adr/0151, D7
    /// and D10, and step 7 of its order).
    MachineStatement,
    /// Not derived: what the row waits for.
    Waits(&'static str),
}

/// What a binding declares, and the connector whose promise the declaration
/// names.
#[derive(Debug, Clone, Copy)]
pub struct Declared {
    /// The key of the binding, as a deployment writes it.
    pub key: &'static str,
    /// The value of the key that names the connector.
    pub value: &'static str,
    pub connector: &'static Connector,
}

/// A connector of the runtime, by the module of its mechanism and the
/// promise module that mechanism refines (docs/adr/0115, D1 and D2).
#[derive(Debug, Clone, Copy)]
pub struct Connector {
    /// The name of the module of the mechanism.
    pub module: &'static str,
    /// Its text.
    pub text: &'static str,
    /// The name of the promise module it refines, its `Refines` property.
    pub promise: &'static str,
    /// Its text.
    pub promise_text: &'static str,
    /// Every other module a run reads: those the two instantiate or extend,
    /// and those below them, but the standard modules TLC holds itself or
    /// is given from the pinned Apalache
    /// ([`toolchain::APALACHE_LIBRARY`]).
    pub reads: &'static [Module],
    /// The configurations TLC checks the refinement at.
    pub runs: &'static [Run],
}

impl Connector {
    /// The text of every module a run reads that the connector holds: its
    /// module, its promise module and each of [`Self::reads`].
    fn texts(&self) -> impl Iterator<Item = &'static str> {
        [self.text, self.promise_text]
            .into_iter()
            .chain(self.reads.iter().map(|read| read.text))
    }

    /// Whether a run reads a standard module of the pinned Apalache's
    /// ([`toolchain::APALACHE_LIBRARY`]), which TLC does not hold: every
    /// judge gives TLC those modules from the pinned Apalache
    /// (`tlc::Admitted`), so the discharge then runs on that pin too.
    pub fn reads_apalache(&self) -> bool {
        self.texts().any(models::extends_apalache)
    }
}

/// A module a connector's run reads beside its two own.
#[derive(Debug, Clone, Copy)]
pub struct Module {
    /// The module's name.
    pub name: &'static str,
    /// Its text.
    pub text: &'static str,
}

/// One configuration of TLC that discharges a connector's promise.
#[derive(Debug, Clone, Copy)]
pub struct Run {
    /// The configuration's file name, beside the module.
    pub config: &'static str,
    /// Its text.
    pub text: &'static str,
    /// The bindings it is of.
    pub when: When,
}

/// The bindings a run is of, by the receipt they declare: a connector whose
/// mechanism changes with a durable receipt is checked at the configuration
/// of the receipt the binding declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// Every binding that names the connector.
    Always,
    /// A binding that declares `receipt: durable` as well.
    Durable,
    /// A binding that does not.
    NotDurable,
}

impl When {
    /// Whether a binding whose receipt is durable where `durable` is set
    /// takes the run.
    pub fn admits(self, durable: bool) -> bool {
        match self {
            When::Always => true,
            When::Durable => durable,
            When::NotDurable => !durable,
        }
    }
}

/// The causal layer of docs/adr/0085: each change delivered once, after
/// every change its maker had delivered, and kept until the group's cut is
/// past it.
pub const CAUSAL_LAYER: Connector = Connector {
    module: "CausalLayer",
    text: checkout_file!("docs/formal/CausalLayer.tla"),
    promise: "CausalGroup",
    promise_text: checkout_file!("docs/formal/CausalGroup.tla"),
    reads: &[],
    runs: &[
        Run {
            config: "CausalLayer.cfg",
            text: checkout_file!("docs/formal/CausalLayer.cfg"),
            when: When::Always,
        },
        Run {
            config: "CausalLayer_live.cfg",
            text: checkout_file!("docs/formal/CausalLayer_live.cfg"),
            when: When::Always,
        },
    ],
};

/// The ordering buffer of the receive half (SCE_MESH.md section 10.6): one
/// sender's stream released in the order sent. A durable stream's gaps never
/// time out, so its configurations are those of a durable receipt.
pub const ORDERING_BUFFER: Connector = Connector {
    module: "OrderingBuffer",
    text: checkout_file!("docs/formal/OrderingBuffer.tla"),
    promise: "OrderService",
    promise_text: checkout_file!("docs/formal/OrderService.tla"),
    reads: &[],
    runs: &[
        Run {
            config: "OrderingBuffer.cfg",
            text: checkout_file!("docs/formal/OrderingBuffer.cfg"),
            when: When::NotDurable,
        },
        Run {
            config: "OrderingBuffer_live.cfg",
            text: checkout_file!("docs/formal/OrderingBuffer_live.cfg"),
            when: When::NotDurable,
        },
        Run {
            config: "OrderingBuffer_durable.cfg",
            text: checkout_file!("docs/formal/OrderingBuffer_durable.cfg"),
            when: When::Durable,
        },
        Run {
            config: "OrderingBuffer_live_durable.cfg",
            text: checkout_file!("docs/formal/OrderingBuffer_live_durable.cfg"),
            when: When::Durable,
        },
    ],
};

/// The durable receipt of docs/adr/0045: nothing the receiver was sent is
/// lost across a crash and a restore of either side.
pub const DURABLE_RECEIPT: Connector = Connector {
    module: "DurableReceipt",
    text: checkout_file!("docs/formal/DurableReceipt.tla"),
    promise: "ReceiptService",
    promise_text: checkout_file!("docs/formal/ReceiptService.tla"),
    reads: &[],
    runs: &[
        Run {
            config: "DurableReceipt.cfg",
            text: checkout_file!("docs/formal/DurableReceipt.cfg"),
            when: When::Always,
        },
        Run {
            config: "DurableReceipt_window.cfg",
            text: checkout_file!("docs/formal/DurableReceipt_window.cfg"),
            when: When::Always,
        },
        Run {
            config: "DurableReceipt_live.cfg",
            text: checkout_file!("docs/formal/DurableReceipt_live.cfg"),
            when: When::Always,
        },
    ],
};

/// The write of a keyed pool's session (docs/adr/0115, D12, over
/// docs/adr/0113 and docs/adr/0114; docs/adr/0107): a session runs in a
/// transaction of the process that holds its key's lease, and the store
/// judges the write that keeps its state, its journal's entry, its
/// completion record and its answer whole by the lease's fence.
pub const CHECKPOINT_WRITE: Connector = Connector {
    module: "CheckpointWrite",
    text: checkout_file!("docs/formal/CheckpointWrite.tla"),
    promise: "CheckpointService",
    promise_text: checkout_file!("docs/formal/CheckpointService.tla"),
    reads: &[
        Module {
            name: "OpenInstances",
            text: checkout_file!("docs/formal/OpenInstances.tla"),
        },
        Module {
            name: "EventJournal",
            text: checkout_file!("docs/formal/EventJournal.tla"),
        },
        // EventJournal builds its journal's sequence by `SeqOf`, which TLC
        // reads in the text of `Iteration` the checkers read.
        Module {
            name: iteration::MODULE,
            text: iteration::CHECKED,
        },
        Module {
            name: "AtMostOnceService",
            text: checkout_file!("docs/formal/AtMostOnceService.tla"),
        },
        Module {
            name: "JournalService",
            text: checkout_file!("docs/formal/JournalService.tla"),
        },
    ],
    runs: &[
        Run {
            config: "CheckpointWrite.cfg",
            text: checkout_file!("docs/formal/CheckpointWrite.cfg"),
            when: When::Always,
        },
        Run {
            config: "CheckpointWrite_two_requests.cfg",
            text: checkout_file!("docs/formal/CheckpointWrite_two_requests.cfg"),
            when: When::Always,
        },
        Run {
            config: "CheckpointWrite_live.cfg",
            text: checkout_file!("docs/formal/CheckpointWrite_live.cfg"),
            when: When::Always,
        },
    ],
};

/// The table of docs/adr/0169, D3, in its order.
pub const ROWS: [Row; 12] = [
    Row {
        construct: "a view whose rows have an audience (who may read, ADR 0151 D5)",
        property: "`<sce:noninterference view=\"...\"/>`: what a viewer sees depends only on \
                   rows the viewer may read",
        record: "ADR 0151 D7",
        discharged_by: "TLC on the self-composed model",
        derived: Derived::ViewStatement,
    },
    Row {
        construct: "a machine that publishes a value computed from a filtered table",
        property: "`<sce:noninterference/>` of the machine",
        record: "ADR 0151 D10",
        discharged_by: "TLC on the self-composed model",
        derived: Derived::MachineStatement,
    },
    Row {
        construct: "a published value a client may subscribe to",
        property: "the refinement of `ValueService.tla` by the server's subscription protocol: \
                   no change after a cursor is skipped, one slow client delays none",
        record: "ADR 0152 D10",
        discharged_by: "TLC (`Subscriptions.tla`), traces",
        derived: Derived::Waits(
            "for `subscribable:` in a deployment (ADR 0152 D1), whose promise, \
             `Subscriptions.tla` refining `ValueService.tla`, it then names",
        ),
    },
    Row {
        construct: "a protocol: a document that implements a connector or a service another \
                    machine relies on",
        property: "a promise module and the refinement mapping to it",
        record: "ADR 0115 D1 and D2, ADR 0156 D6",
        discharged_by: "TLC, Apalache, TLAPS",
        derived: Derived::Waits(
            "for a form in which a deployment says that a machine serves another under a \
             promise; the refinement a properties document declares (ADR 0156 D6) is its \
             discharge",
        ),
    },
    Row {
        construct: "replicated state (a shared list, a `broadcast-log`, a merge of \
                    `stdlib/merge/`)",
        property: "convergence: two replicas that delivered the same changes hold the same value \
                   (strong eventual consistency, Shapiro et al. 2011; Gomes et al. 2017)",
        record: "ADR 0046, ADR 0062",
        discharged_by: "TLC (`SharedListConvergence.tla` the pattern)",
        derived: Derived::Waits(
            "for a model of a document's replicated state, which no generator writes yet",
        ),
    },
    Row {
        construct: "a causal route",
        property: "causal delivery (a change is delivered after every change it depends on, \
                   Lamport 1978; Birman, Schiper and Stephenson 1991) and the stability of the \
                   cut (it is at most every member's delivered vector)",
        record: "ADR 0085",
        discharged_by: "TLC",
        derived: Derived::Binding(&[Declared {
            key: "delivery",
            value: "causal",
            connector: &CAUSAL_LAYER,
        }]),
    },
    Row {
        construct: "a `queue` shared by more than one party",
        property: "its rows linearizable to the bounded FIFO with its declared full policy \
                   (Herlihy and Wing 1990)",
        record: "ADR 0157 D1 and D5",
        discharged_by: "GenMC, TLC",
        derived: Derived::Waits(
            "for a model of a queue's rows under its full policy (ADR 0157 D5)",
        ),
    },
    Row {
        construct: "a blob held by grants",
        property: "a blob a fact or a state reaches is never collected",
        record: "ADR 0153 D4",
        discharged_by: "TLC",
        derived: Derived::Waits(
            "for the blob and its grants (ADR 0153), which the tree does not read yet",
        ),
    },
    Row {
        construct: "an outbound exchange retried by its invocation's key",
        property: "at most one effect per key (`AtMostOnceService.tla`)",
        record: "ADR 0150",
        discharged_by: "TLC",
        derived: Derived::Waits(
            "for the outbound exchange (ADR 0150), which the tree does not read yet",
        ),
    },
    Row {
        construct: "a lease or a fence",
        property: "at most one holder acts under a fence at a time",
        record: "ADR 0115 (`CheckpointWrite.tla`)",
        discharged_by: "TLC",
        derived: Derived::Pool(&CHECKPOINT_WRITE),
    },
    Row {
        construct: "a binding that declares `ordering:`, `delivery:` or `receipt:`",
        property: "the connector's promise it names (`OrderingBuffer.tla`, `DurableReceipt.tla`)",
        record: "ADR 0156 D8",
        discharged_by: "TLC, composition",
        derived: Derived::Binding(&[
            Declared {
                key: "ordering",
                value: "required",
                connector: &ORDERING_BUFFER,
            },
            Declared {
                key: "receipt",
                value: "durable",
                connector: &DURABLE_RECEIPT,
            },
        ]),
    },
    Row {
        construct: "a seam (a host operation, a host invocation, a link's driver)",
        property: "its contract: type, range, failures and eventual return (D10)",
        record: "ADR 0156 D7, D10 here",
        discharged_by: "Kani, CBMC, Verus; the boundary validator (D12)",
        derived: Derived::Waits(
            "for order step 10 (D10), which refuses a seam whose contract is not declared",
        ),
    },
];

/// The words that open a section of a configuration of TLC.
const SECTIONS: [&str; 18] = [
    "SPECIFICATION",
    "INIT",
    "NEXT",
    "CONSTANT",
    "CONSTANTS",
    "INVARIANT",
    "INVARIANTS",
    "PROPERTY",
    "PROPERTIES",
    "CHECK_DEADLOCK",
    "SYMMETRY",
    "VIEW",
    "CONSTRAINT",
    "CONSTRAINTS",
    "ACTION_CONSTRAINT",
    "ACTION_CONSTRAINTS",
    "ALIAS",
    "POSTCONDITION",
];

/// What a run of TLC under the configuration `text` checks, as one
/// statement: its specification implies each invariant always and each
/// property, in the order written. None where the configuration names no
/// specification or checks nothing.
pub fn statement(text: &str) -> Option<String> {
    let mut specification = None;
    let mut checked = Vec::new();
    let mut section = "";
    for line in text.lines() {
        let line = line.split("\\*").next().unwrap_or_default();
        for word in line.split_whitespace() {
            if SECTIONS.contains(&word) {
                section = word;
                continue;
            }
            match section {
                "SPECIFICATION" => specification = Some(word),
                "INVARIANT" | "INVARIANTS" => checked.push(format!("[]{word}")),
                "PROPERTY" | "PROPERTIES" => checked.push(word.to_string()),
                _ => {}
            }
        }
    }
    let specification = specification?;
    if checked.is_empty() {
        return None;
    }
    Some(format!("{specification} => {}", checked.join(" /\\ ")))
}

/// Whether `text` holds the word `keyword` followed by the word `name`: the
/// head of a module (`MODULE`), or an instance of one (`INSTANCE`).
fn names(text: &str, keyword: &str, name: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    words
        .windows(2)
        .any(|pair| pair[0] == keyword && pair[1] == name)
}

/// The standard modules TLC holds itself, which a module may extend or
/// instantiate with no file of its own beside it. Apalache's
/// ([`toolchain::APALACHE_LIBRARY`]) are no module of TLC's: a run that reads
/// one is given it from the pinned Apalache ([`Connector::reads_apalache`]).
pub(crate) const TLC_MODULES: [&str; 10] = [
    "Bags",
    "FiniteSets",
    "Integers",
    "Naturals",
    "Randomization",
    "RealTime",
    "Reals",
    "Sequences",
    "TLC",
    "TLCExt",
];

/// The modules `text` instantiates or extends, in the order written.
fn used(text: &str) -> Vec<&str> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut used = Vec::new();
    for (at, word) in words.iter().enumerate() {
        match *word {
            "INSTANCE" => used.extend(words.get(at + 1).copied()),
            "EXTENDS" => {
                for name in &words[at + 1..] {
                    used.push(name.trim_end_matches(','));
                    if !name.ends_with(',') {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    used
}

/// A run of a connector, with what it checks.
#[derive(Debug, Clone)]
pub struct Stated {
    pub run: &'static Run,
    /// The run's [`statement`].
    pub statement: String,
}

/// The runs of `connector`, each with what it checks, where the connector
/// keeps the promise it names as the generator holds it: its module is the
/// one it names, the promise module it names is held under that name, its
/// module instantiates that promise, a binding of either receipt has a run,
/// and every run is a configuration of the module that checks the
/// refinement. Otherwise what fails: an obligation stated over it would
/// claim a promise its discharge never checks.
pub fn kept(connector: &Connector) -> Result<Vec<Stated>, String> {
    let Connector {
        module, promise, ..
    } = *connector;
    if !names(connector.text, "MODULE", module) {
        return Err(format!(
            "the connector {module} is held with no module of that name"
        ));
    }
    if !names(connector.promise_text, "MODULE", promise) {
        return Err(format!(
            "the connector {module} names the promise {promise}, whose module the generator \
             does not hold"
        ));
    }
    if !names(connector.text, "INSTANCE", promise) {
        return Err(format!(
            "the connector {module} names the promise {promise}, which its module does not \
             instantiate"
        ));
    }
    for read in connector.reads {
        if !names(read.text, "MODULE", read.name) {
            return Err(format!(
                "the connector {module} holds {} with no module of that name",
                read.name
            ));
        }
    }
    let held = |name: &str| {
        name == module
            || name == promise
            || TLC_MODULES.contains(&name)
            || toolchain::APALACHE_LIBRARY.contains(&name)
            || connector.reads.iter().any(|read| read.name == name)
    };
    for text in connector.texts() {
        if let Some(missing) = used(text).into_iter().find(|&name| !held(name)) {
            return Err(format!(
                "the connector {module} reads the module {missing}, which the generator does \
                 not hold"
            ));
        }
    }
    for durable in [false, true] {
        if !connector.runs.iter().any(|run| run.when.admits(durable)) {
            let receipt = if durable { "durable" } else { "not durable" };
            return Err(format!(
                "the connector {module} has no configuration for a binding whose receipt is \
                 {receipt}"
            ));
        }
    }
    connector
        .runs
        .iter()
        .map(|run| {
            if !run.config.starts_with(module) {
                return Err(format!("{} is no configuration of {module}", run.config));
            }
            let statement = statement(run.text).ok_or_else(|| {
                format!("{} names no specification or checks nothing", run.config)
            })?;
            if statement
                .split(" /\\ ")
                .any(|part| part.ends_with("Refines"))
            {
                Ok(Stated { run, statement })
            } else {
                Err(format!(
                    "{} does not check that {module} refines {promise}: {statement}",
                    run.config
                ))
            }
        })
        .collect()
}

/// The declarations of `rows` that a binding which declares `said` (each
/// `key: value` it writes that may name a connector) makes, in the order of
/// the rows; or the first of `said` no row holds, which names a promise the
/// table does not know.
pub fn named(rows: &[Row], said: &[(&str, &str)]) -> Result<Vec<&'static Declared>, String> {
    let held: Vec<&'static Declared> = rows
        .iter()
        .flat_map(Row::declared)
        .filter(|declared| said.contains(&(declared.key, declared.value)))
        .collect();
    match said.iter().find(|&&(key, value)| {
        !held
            .iter()
            .any(|declared| declared.key == key && declared.value == value)
    }) {
        Some((key, value)) => Err(format!(
            "declares `{key}: {value}`, which names a promise no row of the table of \
             docs/adr/0169, D3, holds"
        )),
        None => Ok(held),
    }
}

/// The connectors of `rows` a machine names that keeps its sessions under
/// its key's lease (`sessions:`), in the order of the rows; or, where no row
/// holds one, that the declaration names a promise the table does not know.
pub fn pooled(rows: &[Row]) -> Result<Vec<&'static Connector>, String> {
    let held: Vec<&'static Connector> = rows.iter().filter_map(Row::pooled).collect();
    if held.is_empty() {
        Err(
            "declares `sessions:`, which names a promise no row of the table of \
             docs/adr/0169, D3, holds"
                .to_string(),
        )
    } else {
        Ok(held)
    }
}

/// What the table says of the row [`Derived::ViewStatement`] derives.
pub const VIEW_STATEMENT: &str = "derived of each view with a viewer a statechart holds: each \
     `<sce:noninterference view>` a properties document of the machine states of it, the \
     invariant `ViewNoninterference_<id>` of the machine's self-composed model";

/// What the table says of the row [`Derived::MachineStatement`] derives.
pub const MACHINE_STATEMENT: &str =
    "derived of each statechart that binds a filtered table, whose rows reach a viewer only as a \
     view's value for that viewer: each `<sce:noninterference/>` a properties document of the \
     machine states, the invariant `MachineNoninterference` of the machine's self-composed model";

/// The head of the table `docs/SCE_ACCEPTED_SUBSET.md` prints.
pub const APPENDIX_HEAD: [&str; 2] = [
    "| Construct | Property the document must declare | Record | Discharged by | Derived |",
    "|---|---|---|---|---|",
];

/// The table as `docs/SCE_ACCEPTED_SUBSET.md` prints it, one line per row
/// after its head.
pub fn appendix() -> Vec<String> {
    let mut lines: Vec<String> = APPENDIX_HEAD.iter().map(|line| line.to_string()).collect();
    for row in &ROWS {
        let derived = match row.derived {
            Derived::Binding(declared) => {
                let named: Vec<String> = declared
                    .iter()
                    .map(|declared| {
                        format!(
                            "`{}: {}`, `{}.tla` refining `{}.tla`",
                            declared.key,
                            declared.value,
                            declared.connector.module,
                            declared.connector.promise
                        )
                    })
                    .collect();
                format!(
                    "derived of each binding of a deployment that declares {}",
                    named.join("; ")
                )
            }
            Derived::Pool(connector) => format!(
                "derived of each machine of a deployment that declares `sessions:`, `{}.tla` \
                 refining `{}.tla`",
                connector.module, connector.promise
            ),
            Derived::ViewStatement => VIEW_STATEMENT.to_string(),
            Derived::MachineStatement => MACHINE_STATEMENT.to_string(),
            Derived::Waits(why) => format!("waits {why}"),
        };
        lines.push(format!(
            "| {} | {} | {} | {} | {derived} |",
            row.construct, row.property, row.record, row.discharged_by
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every connector a row names.
    fn connectors() -> Vec<&'static Connector> {
        ROWS.iter()
            .flat_map(Row::declared)
            .map(|declared| declared.connector)
            .chain(ROWS.iter().filter_map(Row::pooled))
            .collect()
    }

    /// The pool's write held with none of the modules its runs read beside
    /// its own two.
    const NO_READS: Connector = Connector {
        reads: &[],
        ..CHECKPOINT_WRITE
    };

    /// The pool's write holding a module it reads under another name.
    const MISNAMED_READ: Connector = Connector {
        reads: &[Module {
            name: "OpenInstances",
            text: "---- MODULE EventJournal ----\n====\n",
        }],
        ..CHECKPOINT_WRITE
    };

    /// The durable receipt held with a promise module of another name.
    const ANOTHER_PROMISE: Connector = Connector {
        promise_text: "---- MODULE OtherService ----\n====\n",
        ..DURABLE_RECEIPT
    };

    /// The durable receipt held with a module that instantiates no promise.
    const NO_INSTANCE: Connector = Connector {
        text: "---- MODULE DurableReceipt ----\n====\n",
        ..DURABLE_RECEIPT
    };

    /// The durable receipt named for a module it is not held as.
    const ANOTHER_MODULE: Connector = Connector {
        module: "Durable",
        ..DURABLE_RECEIPT
    };

    /// The durable receipt with a run that checks no refinement.
    const NO_REFINEMENT: Connector = Connector {
        runs: &[Run {
            config: "DurableReceipt.cfg",
            text: "SPECIFICATION Spec\nINVARIANT NoLoss\n",
            when: When::Always,
        }],
        ..DURABLE_RECEIPT
    };

    /// The durable receipt with no run for a binding of a durable receipt.
    const NO_DURABLE_RUN: Connector = Connector {
        runs: &[Run {
            config: "DurableReceipt.cfg",
            text: "SPECIFICATION Spec\nPROPERTY Refines\n",
            when: When::NotDurable,
        }],
        ..DURABLE_RECEIPT
    };

    /// The durable receipt with a run of another module's configuration.
    const ANOTHER_CONFIG: Connector = Connector {
        runs: &[Run {
            config: "OrderingBuffer.cfg",
            text: "SPECIFICATION Spec\nPROPERTY Refines\n",
            when: When::Always,
        }],
        ..DURABLE_RECEIPT
    };

    /// Turns red if a configuration is read for another statement than the
    /// one TLC checks: an invariant not held always, a property dropped, or
    /// the specification of another section.
    #[test]
    fn a_configuration_states_its_specification_and_what_it_checks() {
        assert_eq!(
            statement(ORDERING_BUFFER.runs[0].text).as_deref(),
            Some("Spec => []InOrder /\\ []LostUnseen /\\ []Accounted /\\ Refines")
        );
        assert_eq!(
            statement(ORDERING_BUFFER.runs[1].text).as_deref(),
            Some("LiveSpec => Refines /\\ Released")
        );
        assert_eq!(
            statement(CAUSAL_LAYER.runs[0].text).as_deref(),
            Some("Spec => Refines")
        );
        assert_eq!(
            statement(CHECKPOINT_WRITE.runs[0].text).as_deref(),
            Some(
                "Spec => []AtMostOnce /\\ []Answered /\\ []AppendOnce /\\ []NothingLost /\\ \
                 Refines /\\ TakenWhenDue"
            )
        );
        assert_eq!(
            statement("\\* a comment SPECIFICATION Hidden\nSPECIFICATION Spec\n"),
            None,
            "a configuration that checks nothing states nothing"
        );
        assert_eq!(statement("INVARIANTS\n    TypeOK\n"), None);
    }

    /// Turns red if a connector's run states nothing, does not check the
    /// refinement of its promise, or is not a configuration of its module;
    /// or if a connector of a durable receipt leaves a binding with no run.
    #[test]
    fn every_run_of_a_connector_checks_that_it_refines_its_promise() {
        let connectors = connectors();
        assert_eq!(
            connectors.len(),
            4,
            "the causal layer, the ordering buffer, the receipt and the pool's write"
        );
        for connector in ROWS.iter().filter_map(Row::pooled) {
            assert!(
                connector.runs.iter().all(|run| run.when == When::Always),
                "a pool declares no receipt, so every run of {} is of it",
                connector.module
            );
        }
        for connector in connectors {
            let stated = kept(connector).unwrap_or_else(|problem| panic!("{problem}"));
            assert_eq!(stated.len(), connector.runs.len(), "{}", connector.module);
            for (stated, run) in stated.iter().zip(connector.runs) {
                assert_eq!(stated.run.config, run.config);
                assert_eq!(Some(&stated.statement), statement(run.text).as_ref());
            }
        }
    }

    /// Turns red if a connector is kept whose promise module, or a module its
    /// runs read, the generator does not hold under the name it gives, whose
    /// module instantiates no promise of that name or is not the one it
    /// names, whose run checks no refinement or is another module's, or
    /// which leaves a binding of a durable receipt with no run: each check of
    /// [`kept`].
    #[test]
    fn a_connector_that_does_not_keep_the_promise_it_names_is_refused() {
        let cases: [(&Connector, &str); 8] = [
            (
                &NO_READS,
                "the connector CheckpointWrite reads the module OpenInstances, which the \
                 generator does not hold",
            ),
            (
                &MISNAMED_READ,
                "the connector CheckpointWrite holds OpenInstances with no module of that name",
            ),
            (
                &ANOTHER_PROMISE,
                "the connector DurableReceipt names the promise ReceiptService, whose module \
                 the generator does not hold",
            ),
            (
                &NO_INSTANCE,
                "the connector DurableReceipt names the promise ReceiptService, which its \
                 module does not instantiate",
            ),
            (
                &ANOTHER_MODULE,
                "the connector Durable is held with no module of that name",
            ),
            (
                &NO_REFINEMENT,
                "DurableReceipt.cfg does not check that DurableReceipt refines \
                 ReceiptService: Spec => []NoLoss",
            ),
            (
                &NO_DURABLE_RUN,
                "the connector DurableReceipt has no configuration for a binding whose \
                 receipt is durable",
            ),
            (
                &ANOTHER_CONFIG,
                "OrderingBuffer.cfg is no configuration of DurableReceipt",
            ),
        ];
        for (connector, refused) in cases {
            assert_eq!(kept(connector).err().as_deref(), Some(refused));
        }
    }

    /// Turns red if a declaration no row holds derives nothing in silence,
    /// or the declarations a row holds are not given in the order of its
    /// row.
    #[test]
    fn a_declaration_no_row_holds_names_a_promise_the_table_does_not_know() {
        let modules = |said: &[(&str, &str)]| {
            named(&ROWS, said).map(|declared| {
                declared
                    .iter()
                    .map(|declared| declared.connector.module)
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(
            modules(&[("receipt", "durable"), ("ordering", "required")]),
            Ok(vec!["OrderingBuffer", "DurableReceipt"])
        );
        assert_eq!(modules(&[("delivery", "causal")]), Ok(vec!["CausalLayer"]));
        assert_eq!(modules(&[]), Ok(Vec::new()));
        assert_eq!(
            pooled(&ROWS).map(|held| held.iter().map(|held| held.module).collect::<Vec<_>>()),
            Ok(vec!["CheckpointWrite"])
        );
        assert_eq!(
            pooled(&ROWS[..9]).map(|held| held.len()),
            Err(
                "declares `sessions:`, which names a promise no row of the table of \
                 docs/adr/0169, D3, holds"
                    .to_string()
            )
        );
        let without_the_bindings = &ROWS[..10];
        assert!(without_the_bindings.iter().all(|row| row
            .declared()
            .iter()
            .all(|declared| declared.key != "receipt")));
        assert_eq!(
            named(without_the_bindings, &[("receipt", "durable")]).map(|declared| declared.len()),
            Err(
                "declares `receipt: durable`, which names a promise no row of the table of \
                 docs/adr/0169, D3, holds"
                    .to_string()
            )
        );
    }

    /// Turns red if `docs/SCE_ACCEPTED_SUBSET.md` does not print the table as
    /// the generator holds it, row for row.
    #[test]
    fn the_accepted_subset_prints_the_table() {
        let doc = include_str!("../../../../../docs/SCE_ACCEPTED_SUBSET.md");
        let table = appendix().join("\n");
        assert!(
            doc.contains(&table),
            "docs/SCE_ACCEPTED_SUBSET.md does not print the table of docs/adr/0169, D3, as \
             sce-build/crates/formal/src/formal/requires.rs holds it; print it as:\n{table}"
        );
        assert_eq!(appendix().len(), APPENDIX_HEAD.len() + ROWS.len());
    }
}
