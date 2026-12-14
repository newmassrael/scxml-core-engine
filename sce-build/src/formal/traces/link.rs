// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The judge of a link table's run (docs/adr/0111, D1, as amended 2026-12-06):
//! the steps of a machine's tables of link instances a run trace says among
//! its `handles`, judged a behaviour of the model of the link,
//! `docs/formal/LinkChannel.tla`, as a door's run is judged one of the door's
//! ([`super::door`]).
//!
//! Each step is the action of the model its op names: `start-dial` is
//! `StartDial`, `complete-dial` `CompleteDial` of its dial and the instance it
//! enters, `end-dial` `EndDial` with how the dial ended, `host-open`
//! `HostOpen`, `host-accept` `HostAccept` of the instance it enters and the
//! listener it came in on, `claim` `Claim`, `unclaim` `Unclaim`,
//! `machine-close` `MachineClose` with how the machine asked (D3, as amended
//! 2026-12-14) and `host-close` `HostClose` with its cause. A step of a door's tables, which
//! the link's model has no action of, is a step where the model stays as it
//! was.
//!
//! The model numbers its dials `1..D` and its instances `1..N` and has no
//! tables, slots or generations; the judge numbers them itself, in the order
//! the run makes them. Each `start-dial` is the next dial of the model, which
//! each later step that names its id names until the id is started again, and
//! each `complete-dial`, `host-open` or `host-accept` the next instance, which
//! each later step that names its handle names. The model numbers its
//! listeners `1..P` and knows no link: the declaration gives the listeners the
//! link of each table names (its `listeners`), and the judge numbers them in
//! the order it gives them, table by table. It holds each step to what a table
//! gives: a step names a table the declaration names, an instance enters a
//! slot no open instance holds at a generation past each one the slot held in
//! the run, every other step of an instance names the handle the slot's last
//! entry made, and the host enters an instance of a table whose link names its
//! listeners by an accept on one of them, and of a table whose link names none
//! by an open. A step that breaks these refuses the run there with no checker.
//! It gives the model the dials and the instances the run has as `D` and `N`,
//! and the listeners the declaration names as `P`, in place of the
//! configuration's, so a run of any length is judged under the configuration's
//! other constants, as a recorded run is given `MaxOutside`.
//! TLC alone judges the trace module, each state held to the invariants the
//! declaration names; every op the run holds has an altered run, which must be
//! refused at the step altered.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use super::door::{
    check_handles, door_config, handles_problems, AlteredDoor, Handles, HandlesModel, OTHER,
};
use super::{beside, cursor, tla_string, with_constant, Checkers, Judged, Tally};
use crate::formal::models::{constants_of, Report};
use crate::formal::FormalError;
use crate::run_trace::{DoorStep, LinkOp, RunTrace, LINK_OPS};

const LINK_KEYS: &[&str] = &[
    "trace",
    "module",
    "config",
    "tables",
    "listeners",
    "invariants",
    "altered",
    "refused_at",
    // The obligations an accepted run discharges, read by
    // `crate::formal::discharges`.
    "discharges",
];

const LINK_MODEL: HandlesModel<'static> = HandlesModel {
    keys: LINK_KEYS,
    ops: LINK_OPS,
    what: "link table",
};

/// The constant of the link's model that gives its instances, `1..N`.
pub const INSTANCES: &str = "N";

/// The constant of the link's model that gives its dials, `1..D`.
pub const DIALS: &str = "D";

/// The constant of the link's model that gives its listeners, `1..P`.
pub const LISTENERS: &str = "P";

/// The suffix of the name of a link table's trace module, after the model's.
pub const LINK_SUFFIX: &str = "Table";

/// One run of a machine's link tables, the model of the link it is a
/// behaviour of, and its altered runs; or, for a run declared to be no
/// behaviour of the model, the step it is refused at.
#[derive(Debug, Clone, Deserialize)]
pub struct LinkDecl {
    /// The run trace's file, whose `handles` are judged.
    pub trace: String,
    /// The model of the link, beside the manifest.
    pub module: String,
    /// A configuration of that module whose constants the run is judged
    /// under, `N` and `D` aside.
    pub config: String,
    /// The link tables whose steps the model judges, each as the alias of the
    /// document's `<sce:import kind="link">` names it.
    pub tables: Vec<String>,
    /// The listeners the link of a table names (`<sce:listener name>`), by the
    /// table's alias and in the order the link declares them: the host enters
    /// an instance of a table named here by its accept on one of them, and of
    /// a table not named here by its own open.
    #[serde(default)]
    pub listeners: BTreeMap<String, Vec<String>>,
    /// The invariants of the configuration each state of the run is held to.
    #[serde(default)]
    pub invariants: Vec<String>,
    #[serde(default)]
    pub altered: Vec<AlteredDoor>,
    /// The place in the run's `handles`, from 0, of the step no behaviour of
    /// the model explains, for a run declared to be refused there.
    #[serde(default)]
    pub refused_at: Option<usize>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

impl LinkDecl {
    fn handles(&self) -> Handles<'_> {
        Handles {
            trace: &self.trace,
            module: &self.module,
            config: &self.config,
            invariants: &self.invariants,
            altered: &self.altered,
            refused_at: self.refused_at,
            other: &self.other,
        }
    }

    /// The listener of the model `name` of `table` is: the model numbers its
    /// listeners from 1, the judge in the order the declaration gives them,
    /// table by table. `None` for a name the table's link does not declare.
    fn listener_of(&self, table: &str, name: &str) -> Option<u32> {
        let declared = self
            .listeners
            .iter()
            .flat_map(|(alias, names)| names.iter().map(move |named| (alias, named)));
        (1u32..)
            .zip(declared)
            .find(|(_, (alias, named))| alias.as_str() == table && named.as_str() == name)
            .map(|(at, _)| at)
    }

    /// The listeners the declaration names, of every table.
    fn listener_count(&self) -> usize {
        self.listeners.values().map(Vec::len).sum()
    }
}

/// What is wrong with a link table's declaration, each as one line.
pub fn link_problems(dir: &Path, decl: &LinkDecl) -> Vec<String> {
    let mut problems = handles_problems(dir, &decl.handles(), &LINK_MODEL);
    let config_text = std::fs::read_to_string(beside(dir, &decl.config)).unwrap_or_default();
    let constants = constants_of(&config_text);
    for (name, given) in [
        (INSTANCES, "the instances the run has"),
        (DIALS, "the dials the run has"),
        (LISTENERS, "the listeners the declaration names"),
    ] {
        if !constants.contains_key(name) {
            problems.push(format!(
                "{} gives no {name}, which the judge gives {given}",
                decl.config
            ));
        }
    }
    if decl.tables.is_empty() {
        problems.push("names no link table, so no step of the run is judged".to_string());
    }
    let mut named = BTreeSet::new();
    for table in &decl.tables {
        if !named.insert(table) {
            problems.push(format!("names the link table {table} twice"));
        }
    }
    for (table, names) in &decl.listeners {
        if !decl.tables.contains(table) {
            problems.push(format!(
                "gives the listeners of {table}, which is none of the link tables it names"
            ));
        }
        if names.is_empty() {
            problems.push(format!(
                "gives {table} no listener: a table whose link names none is left out"
            ));
        }
        let mut listed = BTreeSet::new();
        for name in names {
            if !listed.insert(name) {
                problems.push(format!("names the listener {name} of {table} twice"));
            }
        }
    }
    problems
}

/// A step of a link table's run as its trace module holds it: the op, the
/// model's dial it names (0 for none), the model's instance it names (0 for
/// none), how a dial ended or why its host closed an instance (`""` for
/// neither), and the model's listener an accept names (0 for none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRow {
    pub op: &'static str,
    pub dial: u32,
    pub instance: u32,
    pub how: &'static str,
    pub listener: u32,
}

impl LinkRow {
    /// The row of a step that is no action of the link's model.
    fn other() -> Self {
        Self {
            op: OTHER,
            dial: 0,
            instance: 0,
            how: "",
            listener: 0,
        }
    }

    /// The row as a record of the trace module's `TraceSteps`.
    fn tla(&self) -> String {
        format!(
            "[op |-> {}, d |-> {}, i |-> {}, how |-> {}, l |-> {}]",
            tla_string(self.op),
            self.dial,
            self.instance,
            tla_string(self.how),
            self.listener
        )
    }
}

/// The rows of a link table's run, with the dials and the instances it has
/// and the listeners its declaration names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRows {
    pub rows: Vec<LinkRow>,
    pub dials: u32,
    pub instances: u32,
    pub listeners: usize,
}

/// The last entry of a slot of a link table in a run: the model's instance it
/// made, its generation, and whether it is open.
struct Entry {
    instance: u32,
    generation: u64,
    open: bool,
}

/// The steps of `trace`'s link tables as its trace module holds them, with
/// the dials and the instances the run has; or the place of the first step
/// the judge cannot write as the model's, and why.
pub fn link_rows(trace: &RunTrace, decl: &LinkDecl) -> Result<LinkRows, (usize, String)> {
    let mut dials: BTreeMap<&str, u32> = BTreeMap::new();
    let mut slots: BTreeMap<(&str, u32), Entry> = BTreeMap::new();
    let mut started = 0u32;
    let mut entered = 0u32;
    let mut rows = Vec::with_capacity(trace.handles.len());
    for (at, told) in trace.handles.iter().enumerate() {
        let refused = |why: String| (at, why);
        let DoorStep::Link { table, op } = &told.step else {
            rows.push(LinkRow::other());
            continue;
        };
        if !decl.tables.contains(table) {
            return Err(refused(format!(
                "its table {table} is none of the link tables the declaration names ({})",
                decl.tables.join(", ")
            )));
        }
        let dial = match (op, op.dial()) {
            (_, None) => 0,
            (LinkOp::StartDial { .. }, Some(id)) => {
                started += 1;
                dials.insert(id, started);
                started
            }
            (_, Some(id)) => *dials
                .get(id)
                .ok_or_else(|| refused(format!("it names the dial {id}, which no step started")))?,
        };
        // What a table gives of its listeners, which the model has none of:
        // the host accepts an instance of a link that names its listeners on
        // one of them, and opens an instance of a link that names none.
        let listener = match (op, decl.listeners.get(table)) {
            (LinkOp::HostAccept { listener, .. }, Some(names)) => {
                decl.listener_of(table, listener).ok_or_else(|| {
                    refused(format!(
                        "it accepts an instance of {table} on {listener}, and its link names {}",
                        names.join(", ")
                    ))
                })?
            }
            (LinkOp::HostAccept { listener, .. }, None) => {
                return Err(refused(format!(
                    "it accepts an instance of {table} on {listener}, and the declaration \
                     gives {table} no listener"
                )));
            }
            (LinkOp::HostOpen { .. }, Some(names)) => {
                return Err(refused(format!(
                    "it opens an instance of {table} on no listener, and its link names {}",
                    names.join(", ")
                )));
            }
            _ => 0,
        };
        let instance = match (op, op.handle()) {
            (_, None) => 0,
            (
                LinkOp::CompleteDial { .. } | LinkOp::HostOpen { .. } | LinkOp::HostAccept { .. },
                Some(handle),
            ) => {
                let key = (table.as_str(), handle.slot);
                if let Some(last) = slots.get(&key) {
                    if last.open {
                        return Err(refused(format!(
                            "it enters slot {} of {table}, which the instance entered at \
                             generation {} holds open",
                            handle.slot, last.generation
                        )));
                    }
                    if handle.generation <= last.generation {
                        return Err(refused(format!(
                            "it enters slot {} of {table} at generation {}, and the slot held \
                             generation {} before",
                            handle.slot, handle.generation, last.generation
                        )));
                    }
                }
                entered += 1;
                slots.insert(
                    key,
                    Entry {
                        instance: entered,
                        generation: handle.generation,
                        open: true,
                    },
                );
                entered
            }
            (_, Some(handle)) => {
                let Some(last) = slots
                    .get_mut(&(table.as_str(), handle.slot))
                    .filter(|last| last.generation == handle.generation)
                else {
                    return Err(refused(format!(
                        "it names slot {} of {table} at generation {}, which no entry of that \
                         slot made last",
                        handle.slot, handle.generation
                    )));
                };
                if matches!(op, LinkOp::Unclaim { .. } | LinkOp::HostClose { .. }) {
                    last.open = false;
                }
                last.instance
            }
        };
        let how = match op {
            LinkOp::EndDial { ended, .. } => ended.as_str(),
            LinkOp::HostClose { cause, .. } => cause.as_str(),
            LinkOp::MachineClose { reason, .. } => reason.as_str(),
            _ => "",
        };
        rows.push(LinkRow {
            op: op.name(),
            dial,
            instance,
            how,
            listener,
        });
    }
    Ok(LinkRows {
        rows,
        dials: started,
        instances: entered,
        listeners: decl.listener_count(),
    })
}

/// The trace module of a link table's run over `module`, the model of the
/// link: each of `rows` the action of the model its op names at its dial, its
/// instance and its listener, and a cursor that moves on with each.
pub fn link_module(module: &str, rows: &[LinkRow]) -> String {
    let rows: Vec<String> = rows.iter().map(LinkRow::tla).collect();
    cursor::module(&cursor::TraceModule {
        name: &format!("{module}{LINK_SUFFIX}"),
        about: &format!(
            "A run of a machine's link tables as a behaviour {module} must have\n\
             (docs/adr/0111, D1), written by sce-codegen formal traces and not kept:\n\
             each step is the action of the model its op names, at the dial and the\n\
             instance the judge numbered in the order the run made them and the\n\
             listener it numbered in the order the declaration gives them."
        ),
        extends: module,
        given: &[],
        rows: &rows,
        step: &link_step(),
        init: "Init",
        hidden: None,
        within: None,
    })
}

/// The definition of `TraceStep` of a link table's trace module: the action
/// of the model each op names at its dial, its instance and its listener, and
/// a step of the door's tables, where the link stays as it was.
fn link_step() -> String {
    format!(
        r#"TraceStep(r) ==
    \/ /\ r.op = "start-dial"
       /\ StartDial(r.d)
    \/ /\ r.op = "complete-dial"
       /\ CompleteDial(r.d, r.i)
    \/ /\ r.op = "end-dial"
       /\ EndDial(r.d, r.how)
    \/ /\ r.op = "host-open"
       /\ HostOpen(r.i)
    \/ /\ r.op = "host-accept"
       /\ HostAccept(r.i, r.l)
    \/ /\ r.op = "claim"
       /\ Claim(r.i)
    \/ /\ r.op = "unclaim"
       /\ Unclaim(r.i)
    \/ /\ r.op = "machine-close"
       /\ MachineClose(r.i, r.how)
    \/ /\ r.op = "host-close"
       /\ HostClose(r.i, r.how)
    \/ /\ r.op = "{OTHER}"
       /\ UNCHANGED vars"#
    )
}

/// The configuration a link table's trace module is checked under: the
/// model's own (`config_text`) with `D`, `N` and `P` given the dials, the
/// instances and the listeners of `rows`, as a door's is written
/// ([`door_config`]).
pub fn link_config(config_text: &str, invariants: &[String], rows: &LinkRows) -> String {
    let given = with_constant(config_text, DIALS, &rows.dials.to_string());
    let given = with_constant(&given, INSTANCES, &rows.instances.to_string());
    let given = with_constant(&given, LISTENERS, &rows.listeners.to_string());
    door_config(&given, invariants)
}

/// The verdict on `trace`, a run `decl` declares or an alteration of it,
/// under the configuration whose text is `config_text`, what was printed of
/// it, and whether a checker judged it: a step the judge cannot write as the
/// model's refuses the run there with no checker.
fn judge_link(
    checkers: Checkers<'_>,
    decl: &LinkDecl,
    config_text: &str,
    trace: &RunTrace,
) -> Result<(Judged, String, bool), FormalError> {
    let rows = match link_rows(trace, decl) {
        Ok(rows) => rows,
        Err((at, why)) => return Ok((Judged::RefusedAt(at), why, false)),
    };
    cursor::judge(
        checkers,
        &format!("{}{LINK_SUFFIX}", decl.module),
        &link_module(&decl.module, &rows.rows),
        &link_config(config_text, &decl.invariants, &rows),
        &[],
    )
}

/// Judge one link table's run and its altered runs, or the run declared to
/// be refused.
pub(super) fn check_link(
    checkers: Checkers<'_>,
    decl: &LinkDecl,
    manifest: &str,
    report: &mut Report<'_>,
    tally: &mut Tally,
) -> Result<(), FormalError> {
    let judge =
        |config_text: &str, trace: &RunTrace| judge_link(checkers, decl, config_text, trace);
    check_handles(
        checkers,
        &decl.handles(),
        LINK_MODEL.what,
        manifest,
        report,
        tally,
        &judge,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A run of two link tables: a dial of `dialed` that fails, the host's own
    /// open of an instance of it, claimed, a second dial completed and its
    /// instance not claimed, a dial of `datagram` completed and claimed, a
    /// door's step among them, and the host's close of the first instance.
    const RUN: &str = r#"{
  "version": 3,
  "lane": "rust",
  "steps": [],
  "handles": [
    {"after": 0, "op": "start-dial", "table": "dialed", "dial": "dial"},
    {"after": 0, "op": "end-dial", "table": "dialed", "dial": "dial", "ended": "failed"},
    {"after": 0, "op": "host-open", "table": "dialed", "handle": {"slot": 0, "generation": 0}},
    {"after": 0, "op": "claim", "table": "dialed", "handle": {"slot": 0, "generation": 0}},
    {"after": 0, "op": "start-dial", "table": "dialed", "dial": "dial"},
    {"after": 0, "op": "complete-dial", "table": "dialed", "dial": "dial", "handle": {"slot": 1, "generation": 0}},
    {"after": 0, "op": "unclaim", "table": "dialed", "handle": {"slot": 1, "generation": 0}},
    {"after": 0, "op": "run-end"},
    {"after": 0, "op": "start-dial", "table": "datagram", "dial": "first"},
    {"after": 0, "op": "complete-dial", "table": "datagram", "dial": "first", "handle": {"slot": 0, "generation": 0}},
    {"after": 0, "op": "claim", "table": "datagram", "handle": {"slot": 0, "generation": 0}},
    {"after": 0, "op": "host-close", "table": "dialed", "handle": {"slot": 0, "generation": 0}, "cause": "peer"}
  ]
}
"#;

    const CONFIG: &str = "SPECIFICATION Spec\nCONSTANTS\n    N = 1\n    S = 2\n    D = 2\n    P = 0\nINVARIANTS\n    DialAddsOnce\n    OpenIsHeld\n";

    /// A run of two link tables, one whose link names its listeners: the
    /// host's accept of an instance of `served` on each of two of them, the
    /// first claimed, a dial of it started, and the host's own open of an
    /// instance of `dialed`, whose link names none.
    const SERVED: &str = r#"{
  "version": 3,
  "lane": "rust",
  "steps": [],
  "handles": [
    {"after": 0, "op": "host-accept", "table": "served", "handle": {"slot": 0, "generation": 0}, "listener": "legacy"},
    {"after": 0, "op": "claim", "table": "served", "handle": {"slot": 0, "generation": 0}},
    {"after": 0, "op": "host-accept", "table": "served", "handle": {"slot": 1, "generation": 0}, "listener": "current"},
    {"after": 0, "op": "start-dial", "table": "served", "dial": "reach"},
    {"after": 0, "op": "host-open", "table": "dialed", "handle": {"slot": 0, "generation": 0}}
  ]
}
"#;

    /// The declaration of [`SERVED`]: the listeners of `served`, and of a
    /// table the run has no step of, whose listener the model numbers first.
    fn served_decl() -> LinkDecl {
        serde_json::from_value(json!({
            "trace": "traces/S.rust.json", "module": "L", "config": "L.cfg",
            "tables": ["served", "dialed", "also"],
            "listeners": {"served": ["current", "legacy"], "also": ["only"]},
        }))
        .expect("a declaration")
    }

    /// The rows of [`SERVED`] as `edit` leaves it.
    fn served_rows(edit: impl FnOnce(&mut Value)) -> Result<LinkRows, (usize, String)> {
        let mut document: Value = serde_json::from_str(SERVED).expect("JSON");
        edit(&mut document);
        let trace = RunTrace::from_json(&document.to_string()).expect("a run");
        link_rows(&trace, &served_decl())
    }

    fn decl() -> LinkDecl {
        serde_json::from_value(json!({
            "trace": "traces/L.rust.json", "module": "L", "config": "L.cfg",
            "tables": ["dialed", "datagram"],
        }))
        .expect("a declaration")
    }

    /// The rows of [`RUN`] as `edit` leaves it.
    fn rows_of(edit: impl FnOnce(&mut Value)) -> Result<LinkRows, (usize, String)> {
        let mut document: Value = serde_json::from_str(RUN).expect("JSON");
        edit(&mut document);
        let trace = RunTrace::from_json(&document.to_string()).expect("a run");
        link_rows(&trace, &decl())
    }

    fn row(op: &'static str, dial: u32, instance: u32, how: &'static str) -> LinkRow {
        LinkRow {
            op,
            dial,
            instance,
            how,
            listener: 0,
        }
    }

    /// The row of the host's accept of `instance` on `listener`.
    fn accepted(instance: u32, listener: u32) -> LinkRow {
        LinkRow {
            listener,
            ..row("host-accept", 0, instance, "")
        }
    }

    /// docs/adr/0111, D1: each step of a link table is the action its op
    /// names, at the dial and the instance the judge numbers in the order the
    /// run makes them. Turns red if a dial started again is not a new dial of
    /// the model, a completion does not name the dial its id last started, an
    /// instance of another table or slot is not a new one, a door's step moves
    /// the model, or the trace module and its configuration lose an action, the
    /// dials and instances the run has, or the cursor.
    #[test]
    fn each_step_of_a_link_table_is_the_action_its_op_names_at_its_dial_and_instance() {
        let rows = rows_of(|_| {}).expect("a run the judge writes");
        assert_eq!(rows.dials, 3);
        assert_eq!(rows.instances, 3);
        assert_eq!(rows.listeners, 0);
        assert_eq!(
            rows.rows,
            [
                row("start-dial", 1, 0, ""),
                row("end-dial", 1, 0, "failed"),
                row("host-open", 0, 1, ""),
                row("claim", 0, 1, ""),
                row("start-dial", 2, 0, ""),
                row("complete-dial", 2, 2, ""),
                row("unclaim", 0, 2, ""),
                row(OTHER, 0, 0, ""),
                row("start-dial", 3, 0, ""),
                row("complete-dial", 3, 3, ""),
                row("claim", 0, 3, ""),
                row("host-close", 0, 1, "peer"),
            ]
        );
        let module = link_module("L", &rows.rows);
        for said in [
            "---- MODULE LTable ----",
            "EXTENDS L",
            r#"[op |-> "complete-dial", d |-> 2, i |-> 2, how |-> "", l |-> 0]"#,
            r#"[op |-> "host-close", d |-> 0, i |-> 1, how |-> "peer", l |-> 0]"#,
            "/\\ CompleteDial(r.d, r.i)",
            "/\\ EndDial(r.d, r.how)",
            "/\\ HostClose(r.i, r.how)",
            "/\\ UNCHANGED vars",
            "TraceUnfinished == traceCursor <= Len(TraceSteps)",
        ] {
            assert!(module.contains(said), "{said:?} in\n{module}");
        }
        assert_eq!(
            link_config(CONFIG, &["OpenIsHeld".to_string()], &rows),
            "CONSTANTS\n    N = 3\n    S = 2\n    D = 3\n    P = 0\nINIT TraceInit\n\
             NEXT TraceNext\nINVARIANTS\n    OpenIsHeld\n    TraceUnfinished\n\
             CHECK_DEADLOCK FALSE\n"
        );
    }

    /// docs/adr/0111, D1, as amended 2026-12-08: the host's accept of an
    /// instance is the model's `HostAccept` at the listener the declaration
    /// numbers its name, table by table, and the model is given every
    /// listener the declaration names. Turns red if an accept is written as
    /// an open, enters no new instance, loses its listener or takes the
    /// number of another table's, if a row of another op names a listener, or
    /// if the trace module loses the action or the configuration its `P`.
    #[test]
    fn an_accept_is_the_models_at_the_listener_the_declaration_numbers() {
        let rows = served_rows(|_| {}).expect("a run the judge writes");
        assert_eq!(rows.dials, 1);
        assert_eq!(rows.instances, 3);
        assert_eq!(rows.listeners, 3);
        assert_eq!(
            rows.rows,
            [
                accepted(1, 3),
                row("claim", 0, 1, ""),
                accepted(2, 2),
                row("start-dial", 1, 0, ""),
                row("host-open", 0, 3, ""),
            ]
        );
        let module = link_module("L", &rows.rows);
        for said in [
            r#"[op |-> "host-accept", d |-> 0, i |-> 1, how |-> "", l |-> 3]"#,
            r#"[op |-> "host-accept", d |-> 0, i |-> 2, how |-> "", l |-> 2]"#,
            r#"[op |-> "host-open", d |-> 0, i |-> 3, how |-> "", l |-> 0]"#,
            "/\\ HostAccept(r.i, r.l)",
            "/\\ HostOpen(r.i)",
        ] {
            assert!(module.contains(said), "{said:?} in\n{module}");
        }
        assert_eq!(
            link_config(CONFIG, &[], &rows),
            "CONSTANTS\n    N = 3\n    S = 2\n    D = 1\n    P = 3\nINIT TraceInit\n\
             NEXT TraceNext\nINVARIANTS\n    TraceUnfinished\nCHECK_DEADLOCK FALSE\n"
        );
    }

    /// What a table gives of its listeners, which the model has none of.
    /// Turns red if the host may accept an instance on a listener its table's
    /// link does not name, accept one of a table whose link names none, or
    /// open one of a table whose link names its listeners on none; each
    /// refuses the run at that step.
    #[test]
    fn a_listener_the_table_cannot_have_is_refused_there_with_no_checker() {
        fn refused(edit: &dyn Fn(&mut Value), at: usize, phrase: &str) {
            let (found, why) = served_rows(|document| edit(document)).expect_err("refused");
            assert_eq!(found, at, "{why}");
            assert!(why.contains(phrase), "{phrase:?} in {why:?}");
        }
        refused(
            &|d| d["handles"][2]["listener"] = json!("only"),
            2,
            "it accepts an instance of served on only, and its link names current, legacy",
        );
        refused(
            &|d| d["handles"][0]["table"] = json!("dialed"),
            0,
            "it accepts an instance of dialed on legacy, and the declaration gives dialed no \
             listener",
        );
        refused(
            &|d| d["handles"][4]["table"] = json!("served"),
            4,
            "it opens an instance of served on no listener, and its link names current, legacy",
        );
    }

    /// What a table gives, which the model has none of. Turns red if a step
    /// may name a table the declaration does not, a dial no step started, a
    /// handle no entry made last, or enter a slot an open instance holds or at
    /// a generation the slot held; each refuses the run at that step.
    #[test]
    fn a_step_the_link_table_cannot_have_is_refused_there_with_no_checker() {
        fn refused(edit: &dyn Fn(&mut Value), at: usize, phrase: &str) {
            let (found, why) = rows_of(|document| edit(document)).expect_err("refused");
            assert_eq!(found, at, "{why}");
            assert!(why.contains(phrase), "{phrase:?} in {why:?}");
        }
        refused(
            &|d| d["handles"][0]["table"] = json!("query"),
            0,
            "its table query is none of the link tables the declaration names (dialed, datagram)",
        );
        refused(
            &|d| d["handles"][1]["dial"] = json!("other"),
            1,
            "it names the dial other, which no step started",
        );
        refused(
            &|d| d["handles"][3]["handle"]["generation"] = json!(1),
            3,
            "which no entry of that slot made last",
        );
        refused(
            &|d| d["handles"][5]["handle"]["slot"] = json!(0),
            5,
            "it enters slot 0 of dialed, which the instance entered at generation 0 holds open",
        );
        refused(
            &|d| {
                let handles = d["handles"].as_array_mut().expect("a list");
                handles.push(json!({"after": 0, "op": "host-open", "table": "dialed",
                    "handle": {"slot": 1, "generation": 0}}));
            },
            12,
            "it enters slot 1 of dialed at generation 0, and the slot held generation 0 before",
        );
    }

    /// The declaration's checks, judged here with no TLC.
    struct Fixture {
        dir: crate::formal::WorkDir,
    }

    impl Fixture {
        fn new() -> Self {
            let fixture = Self {
                dir: crate::formal::WorkDir::new("test-links").expect("a working directory"),
            };
            fixture.put("L.tla", "");
            fixture.put("L.cfg", CONFIG);
            std::fs::create_dir_all(fixture.dir.path().join("traces")).expect("a directory");
            fixture.put("traces/L.rust.json", RUN);
            fixture
        }

        fn put(&self, name: &str, text: &str) {
            std::fs::write(self.dir.path().join(name), text).expect("written");
        }

        fn manifest(&self) -> Value {
            json!({"v": 1, "links": [{
                "trace": "traces/L.rust.json", "module": "L", "config": "L.cfg",
                "tables": ["dialed", "datagram"], "invariants": ["OpenIsHeld"],
                "altered": [
                    {"step": 0, "op": "start-dial", "field": "table", "value": "query"},
                    {"step": 1, "op": "end-dial", "field": "dial", "value": "other"},
                    {"step": 2, "op": "host-open", "field": "op", "value": "claim"},
                    {"step": 3, "op": "claim", "field": "op", "value": "host-open"},
                    {"step": 5, "op": "complete-dial", "field": "handle",
                     "value": {"slot": 0, "generation": 0}},
                    {"step": 6, "op": "unclaim", "field": "op", "value": "host-open"},
                    {"step": 11, "op": "host-close", "field": "handle",
                     "value": {"slot": 0, "generation": 1}},
                ],
            }]})
        }

        fn declared(&self, manifest: &Value) -> Vec<String> {
            crate::formal::traces::declared(
                &serde_json::from_value(manifest.clone()).expect("a manifest"),
                self.dir.path(),
            )
        }

        fn one_problem(&self, manifest: &Value, phrase: &str) {
            let problems = self.declared(manifest);
            assert!(
                problems.len() == 1 && problems[0].contains(phrase),
                "expected one problem saying {phrase:?}, got {problems:?}"
            );
        }
    }

    /// docs/adr/0111, D1; docs/adr/0115, D4. Turns red if a link table's run
    /// may leave an op with no altered run, be held to an invariant its
    /// configuration does not list, be judged under a configuration that
    /// gives no instances, dials or listeners to replace, name no table or
    /// one twice, give the listeners of a table it does not name, give a
    /// table none or one twice, or be declared twice under one configuration.
    #[test]
    fn a_link_tables_run_is_declared_with_an_altered_run_of_each_op_and_its_tables() {
        let fixture = Fixture::new();
        let manifest = fixture.manifest();
        assert_eq!(fixture.declared(&manifest), Vec::<String>::new());
        let mut wrong = manifest.clone();
        wrong["links"][0]["altered"]
            .as_array_mut()
            .expect("a list")
            .pop();
        fixture.one_problem(&wrong, "no altered run of a host-close step");
        let mut wrong = manifest.clone();
        wrong["links"][0]["note"] = json!("x");
        fixture.one_problem(&wrong, "unknown keys ['note']");
        let mut wrong = manifest.clone();
        wrong["links"][0]["invariants"] = json!(["Missing"]);
        fixture.one_problem(&wrong, "L.cfg lists no invariant Missing");
        let mut wrong = manifest.clone();
        wrong["links"][0]["tables"] = json!(["dialed", "dialed"]);
        fixture.one_problem(&wrong, "names the link table dialed twice");
        let mut wrong = manifest.clone();
        wrong["links"][0]["tables"] = json!([]);
        fixture.one_problem(&wrong, "names no link table");
        let mut refused = manifest.clone();
        refused["links"][0] = json!({
            "trace": "traces/L.rust.json", "module": "L", "config": "L.cfg",
            "tables": ["dialed", "datagram"], "refused_at": 12,
        });
        fixture.one_problem(
            &refused,
            "refused_at 12 names no step of the link table: the run has 12",
        );
        let mut twice = manifest.clone();
        let again = twice["links"][0].clone();
        twice["links"].as_array_mut().expect("a list").push(again);
        fixture.one_problem(&twice, "declared twice under L.cfg");
        let mut wrong = manifest.clone();
        wrong["links"][0]["listeners"] = json!({"served": ["current"]});
        fixture.one_problem(
            &wrong,
            "gives the listeners of served, which is none of the link tables it names",
        );
        let mut wrong = manifest.clone();
        wrong["links"][0]["listeners"] = json!({"datagram": []});
        fixture.one_problem(&wrong, "gives datagram no listener");
        let mut wrong = manifest.clone();
        wrong["links"][0]["listeners"] = json!({"datagram": ["current", "current"]});
        fixture.one_problem(&wrong, "names the listener current of datagram twice");
        fixture.put(
            "L.cfg",
            "CONSTANTS\n    N = 1\n    P = 0\nINVARIANTS\n    OpenIsHeld\n",
        );
        fixture.one_problem(
            &manifest,
            "L.cfg gives no D, which the judge gives the dials the run has",
        );
        fixture.put(
            "L.cfg",
            "CONSTANTS\n    N = 1\n    D = 1\nINVARIANTS\n    OpenIsHeld\n",
        );
        fixture.one_problem(
            &manifest,
            "L.cfg gives no P, which the judge gives the listeners the declaration names",
        );
    }

    /// Turns red if an altered step of a link table is not read back with its
    /// one change, or an op is given another that says other fields.
    #[test]
    fn an_altered_step_of_a_link_table_changes_one_field_its_op_says() {
        let altered = |value: Value| -> Result<RunTrace, String> {
            super::super::door::altered_door_run(
                RUN,
                &serde_json::from_value(value).expect("an alteration"),
            )
        };
        let opened =
            altered(json!({"step": 3, "op": "claim", "field": "op", "value": "host-open"}))
                .expect("an altered run");
        assert_eq!(opened.handles[3].step.op(), "host-open");
        let wrong =
            altered(json!({"step": 0, "op": "start-dial", "field": "op", "value": "end-dial"}))
                .expect_err("refused");
        assert!(
            wrong.contains("which says other fields than a start-dial step"),
            "{wrong}"
        );
        let wrong =
            altered(json!({"step": 1, "op": "end-dial", "field": "cause", "value": "peer"}))
                .expect_err("refused");
        assert!(
            wrong.contains("a end-dial step does not say `cause`"),
            "{wrong}"
        );
    }
}
