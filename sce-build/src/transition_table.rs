//! Requirement-closure RFC ② — the transition table, which is the
//! trace table.
//!
//! ```text
//!   source     | from      | event      | guard | after | to         | action
//!   -----------+-----------+------------+-------+-------+------------+---------------------
//!   REQ-042    | idle      | btn_press  | -     | -     | emergency  | -
//!   REQ-043    | emergency | (entry)    | -     | 3s    | -          | send event=drive_off
//!   (none)     | idle      | diag_req   | -     | -     | diagnostic | -
//! ```
//!
//! Two readings, and they are the point rather than a convenience
//! (RFC §6.2):
//!
//! - **Sort by `source`.** Every `(none)` row collects into one block:
//!   behaviour the specification never asked for. That is the fifth
//!   case of §5.3, and no id-based check can see it — `dangling`
//!   catches an invented *id*, this catches unannotated *behaviour*.
//! - **Compare `source` against the manifest.** A requirement with no
//!   row at all is `missing`.
//!
//! So the hand-built trace table of certified practice and a table
//! mechanically extracted from the SCXML are the same object.
//!
//! # ⚠ Why every requirement-bearing node gets a row, not just transitions
//!
//! RFC §6.2's worked example shows transitions and one `(entry)` row,
//! and says in the same breath that "a requirement with no row at all
//! is `missing`". Those two statements are not compatible as written.
//! `sce:req` is admissible on a `<state>`, an `<invoke>` and any
//! executable action — the Atomic A fixture puts one on a state — so a
//! table of transitions alone would show no row for a requirement that
//! is implemented, and the second reading would call it `missing`.
//!
//! The derivation is the load-bearing half, so the table widens to
//! match it: one row per node the shared traversal yields, with the
//! pseudo-events `(state)`, `(entry)`, `(exit)`, `(transition)`,
//! `(initial)`, `(history)` and `(invoke)` where there is no real event.
//! An action nested inside `<if>` / `<foreach>` gets its own row with its
//! block's pseudo-event; its `node_path` says how deep it is.
//!
//! That also makes §6.2's closing claim true rather than aspirational —
//! the classification and the table become two readings of ONE walk, so
//! a requirement's verdict and its row are answers about the same node.
//!
//! # What `after` means here
//!
//! Statechart notation writes `after(3s)` on a transition. This IR does
//! not: a delay lives on a `<send>` action (`delay` / `delayexpr`),
//! which is how SCXML expresses it. So `after` is populated on the
//! action row that actually carries the delay and is `-` on
//! transitions, rather than being synthesised onto a transition the IR
//! never gave one to.
//!
//! # A document written against a feature model
//!
//! The table of a gated document is the featured transition table of ADR
//! 0057 §7: a row of a node that is not present in every variant carries
//! `presence`, the node's effective condition in canonical form, and the
//! rows of a variant are the rows whose condition its configuration
//! satisfies, in order. Columns the node states of itself carry over to the
//! variant; those that count or summarise other nodes are the variant's own
//! (`docs/SCE_TRANSITION_TABLE.md`, "A document written against a feature
//! model"), and the variant's own table is one `--features` away.

use std::io::{self, Write};

use serde::Serialize;

use crate::model::{SCXMLModel, Transition};
use crate::requirements_report::{walk_nodes, ActionSite, NodeSubject};
use crate::transition_records::transition_records_by_path;

/// The literal printed in `source` for a node claiming no requirement.
///
/// A word rather than an empty cell, because the whole value of the
/// column is that these rows COLLECT: an empty string sorts with
/// whatever else is empty and reads as a rendering slip, while
/// `(none)` sorts as one block and reads as a finding.
pub const NO_SOURCE: &str = "(none)";

/// One row. Columns are RFC §6.2's, in its order.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TransitionRow {
    /// Requirement ids claimed by the node, space-joined, or
    /// [`NO_SOURCE`].
    pub source: String,
    /// Owning state.
    pub from: String,
    /// The event, or a pseudo-event in parentheses for a node that is
    /// not event-driven.
    pub event: String,
    pub guard: String,
    pub after: String,
    pub to: String,
    pub action: String,
    /// The same `node_path` the requirements report and the manifest
    /// classification print, so a row, a record and a verdict about one
    /// node can be lined up by a reader.
    pub node_path: String,
    /// What kind of node the row is, so a consumer does not recover it from
    /// the pseudo-event in `event` or the shape of `node_path`.
    pub kind: RowKind,
    /// Position of the transition within its state: the `N` of
    /// `states.<id>.transitions[N]`. Present on a `transition` row only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    /// The transition's target set, one id per token, as written. Present on
    /// a `transition` row only, and empty for a targetless transition. The
    /// `to` column joins these and may add `type=`; this does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targets: Option<Vec<String>>,
    /// The condition under which the node is present, when the document is
    /// written against a feature model and the node is not in every variant
    /// (ADR 0057 §7): its effective condition in canonical form, as the forge
    /// AST and the sourcemap name it. Absent on a node present in every
    /// variant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presence: Option<crate::presence_condition::CanonicalCondition>,
}

/// The kind of node a [`TransitionRow`] describes.
///
/// The names are the wire spellings. An action row takes the kind of the
/// site it sits in, nested actions included, for the reason its pseudo-event
/// does: it runs when that site runs.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RowKind {
    State,
    Transition,
    /// An action inside `<onentry>`.
    Entry,
    /// An action inside `<onexit>`.
    Exit,
    /// An action inside a `<transition>`.
    TransitionAction,
    /// An action inside the default transition of `<initial>`.
    Initial,
    /// An action inside the default transition of a `<history>`.
    History,
    Invoke,
    Data,
    /// A top-level `<script>`.
    Script,
}

impl TransitionRow {
    /// Whether this row claims no requirement — the `(none)` block.
    pub fn is_unclaimed(&self) -> bool {
        self.source == NO_SOURCE
    }
}

/// The literal printed in a column the row has no value for.
///
/// `pub` for the same reason [`NO_SOURCE`] is: a caller asking "does
/// this column ever carry anything" has to compare against the
/// producer's own sentinel. A test that spelled `"-"` itself would be
/// checking its own copy, and would keep passing if this one changed —
/// every cell would then differ from the test's literal and read as
/// filled, which is the wrong answer in the safe-looking direction.
pub const EMPTY_CELL: &str = "-";

fn or_dash(value: &str) -> String {
    if value.is_empty() {
        EMPTY_CELL.to_string()
    } else {
        value.to_string()
    }
}

/// The `to` cell of a transition: where it goes, and how it gets there when
/// that is not the default.
///
/// `type` decides whether a transition to a descendant of its source leaves
/// the source (`external`, the default) or does not (`internal`), and so
/// whether the source's `<onexit>` and `<onentry>` run again. A document
/// counting in that `<onentry>` counted 2 after one such transition when it
/// was `external` and 1 when it was `internal`, and this cell was the same
/// for both: the acceptance record's evidence is a digest of these cells, so
/// `acceptance-delta` called the requirement `unchanged`.
/// `an_attribute_that_changes_a_transition_changes_its_row` is what moves
/// every attribute of a transition and requires this row to move with it.
///
/// Written as `name=value`, as the `action` cell writes an attribute, and only
/// when it is not the default, so no row of a document that never wrote the
/// attribute changes and no record taken of one is disturbed.
fn where_the_transition_goes(transition: &Transition) -> String {
    let target = or_dash(&transition.target);
    match transition.transition_type.as_str() {
        "" | "external" => target,
        other => format!("{target} type={other}"),
    }
}

/// Every row of `model`, in document order.
///
/// Built over [`walk_nodes`] — the traversal the requirements report
/// and the manifest comparison also read. A table built from its own
/// walk could disagree with the classification about which nodes
/// exist, and then "a requirement with no row is missing" would be a
/// statement about two different documents.
pub fn transition_table(model: &SCXMLModel) -> Vec<TransitionRow> {
    // The transition rows read their index and target set from the one list
    // of a machine's transitions, not from the model a second time.
    let records = transition_records_by_path(model);
    walk_nodes(model)
        .into_iter()
        .map(|node| {
            let source = if node.record.requirement_ids.is_empty() {
                NO_SOURCE.to_string()
            } else {
                node.record.requirement_ids.join(" ")
            };
            let node_path = node.record.node_path.clone();
            let presence = node.subject.presence().cloned();
            match node.subject {
                NodeSubject::State(state) => TransitionRow {
                    kind: RowKind::State,
                    index: None,
                    targets: None,
                    presence,
                    source,
                    from: state.id.clone(),
                    event: "(state)".to_string(),
                    guard: EMPTY_CELL.to_string(),
                    after: EMPTY_CELL.to_string(),
                    // Where entering this state actually goes, which is
                    // the same question this column answers for a
                    // transition.
                    to: or_dash(&state.initial),
                    action: what_the_state_is(state),
                    node_path,
                },
                NodeSubject::Transition {
                    state, transition, ..
                } => TransitionRow {
                    kind: RowKind::Transition,
                    index: Some(records[&node_path].index),
                    targets: Some(records[&node_path].targets.clone()),
                    presence,
                    source,
                    from: state.id.clone(),
                    // An eventless transition is the SCXML spelling for
                    // "taken as soon as the guard allows", so it is not
                    // a missing value to be dashed out.
                    event: if transition.event.is_empty() {
                        "(eventless)".to_string()
                    } else {
                        transition.event.clone()
                    },
                    guard: or_dash(&transition.cond),
                    after: EMPTY_CELL.to_string(),
                    to: where_the_transition_goes(transition),
                    action: if transition.actions.is_empty() {
                        EMPTY_CELL.to_string()
                    } else {
                        transition
                            .actions
                            .iter()
                            .map(|a| a.action_type.as_str())
                            .collect::<Vec<_>>()
                            .join(" ")
                    },
                    node_path,
                },
                NodeSubject::Action {
                    state,
                    action,
                    site,
                } => TransitionRow {
                    kind: match site {
                        ActionSite::Entry => RowKind::Entry,
                        ActionSite::Exit => RowKind::Exit,
                        ActionSite::Transition { .. } => RowKind::TransitionAction,
                        ActionSite::Initial => RowKind::Initial,
                        ActionSite::HistoryDefault { .. } => RowKind::History,
                    },
                    index: None,
                    targets: None,
                    presence,
                    source,
                    from: state.id.clone(),
                    // Five sites, five pseudo-events. `(transition)`
                    // is not redundant with the transition's own row:
                    // that row summarises its actions in the `action`
                    // column to say what the transition DOES, while
                    // this row is the node an `sce:req` can hang on.
                    // The table's rule is one row per node that can
                    // carry a requirement — without this row, "a
                    // requirement with no row is missing" would call
                    // an annotated transition action missing.
                    event: match site {
                        ActionSite::Entry => "(entry)",
                        ActionSite::Exit => "(exit)",
                        ActionSite::Transition { .. } => "(transition)",
                        ActionSite::Initial => "(initial)",
                        ActionSite::HistoryDefault { .. } => "(history)",
                    }
                    .to_string(),
                    guard: or_dash(&action.cond),
                    after: delay_of(action),
                    to: or_dash(&action.target),
                    action: what_the_action_does(action),
                    node_path,
                },
                NodeSubject::Invoke { state, base, .. } => TransitionRow {
                    kind: RowKind::Invoke,
                    index: None,
                    targets: None,
                    presence,
                    source,
                    from: state.id.clone(),
                    event: "(invoke)".to_string(),
                    guard: EMPTY_CELL.to_string(),
                    after: EMPTY_CELL.to_string(),
                    to: EMPTY_CELL.to_string(),
                    action: or_dash(&base.invoke_id),
                    node_path,
                },
                // §scxml-5.8: the document runs this before entering any
                // state, so `from` names the document rather than a
                // state. `(global script)` is its pseudo-event for the
                // same reason `(invoke)` above is one — it is not
                // event-driven, and leaving the cell empty would read as
                // "an event nobody wrote" instead of "not that kind of
                // row". The action cell goes through the one renderer,
                // so this row moves when the script does.
                NodeSubject::GlobalScript { action, .. } => TransitionRow {
                    kind: RowKind::Script,
                    index: None,
                    targets: None,
                    presence,
                    source,
                    from: "<scxml>".to_string(),
                    event: "(global script)".to_string(),
                    guard: EMPTY_CELL.to_string(),
                    after: EMPTY_CELL.to_string(),
                    to: EMPTY_CELL.to_string(),
                    action: what_the_action_does(action),
                    node_path,
                },
                // §scxml-5.2: a `<data>` is not event-driven either, so it
                // takes a pseudo-event for the reason `(global script)`
                // does. `from` is where it is declared, and the action
                // cell is the value it starts from — the thing a
                // requirement on it is usually about.
                NodeSubject::Variable {
                    state, variable, ..
                } => TransitionRow {
                    kind: RowKind::Data,
                    index: None,
                    targets: None,
                    presence,
                    source,
                    from: state.map_or_else(|| "<scxml>".to_string(), |s| s.id.clone()),
                    event: "(data)".to_string(),
                    guard: EMPTY_CELL.to_string(),
                    after: EMPTY_CELL.to_string(),
                    to: EMPTY_CELL.to_string(),
                    action: if variable.expr.is_empty() {
                        or_dash(&variable.id)
                    } else {
                        format!("{} = {}", variable.id, variable.expr)
                    },
                    node_path,
                },
            }
        })
        .collect()
}

/// The delay an action carries, in the author's own spelling.
///
/// `delay` verbatim before `delayexpr` before the resolved
/// `delay_us`: the table is read beside a specification that says
/// "3 s", and printing `3000000` would make the reader do arithmetic to
/// check a sentence. `delay_us` is the fallback precisely because it
/// is the one form the author did not write, and it is printed as the
/// CSS2 time in milliseconds it is, a fraction of one exact.
fn delay_of(action: &crate::model::Action) -> String {
    if !action.delay.is_empty() {
        action.delay.clone()
    } else if !action.delayexpr.is_empty() {
        action.delayexpr.clone()
    } else if action.delay_us > 0 {
        let (whole, part) = (action.delay_us / 1000, action.delay_us % 1000);
        if part == 0 {
            format!("{whole}ms")
        } else {
            let fraction = format!("{part:03}");
            format!("{whole}.{}ms", fraction.trim_end_matches('0'))
        }
    } else {
        EMPTY_CELL.to_string()
    }
}

/// What a state IS, for the reason `what_the_action_does` exists.
///
/// ⚠ Named, not placed. This line said "its sibling ABOVE" while that
/// sibling sat below, because the two functions were reordered and a
/// positional reference cannot be reordered with them. A name survives
/// the move; a direction is wrong the moment anything shifts.
///
/// A state's row carried its NAME and nothing else, so every structural
/// attribute an author writes was off the page: which child a compound
/// state enters, whether it is `<parallel>`, whether it is `<final>`,
/// and which history it restores. Change any of them and the machine
/// enters somewhere else, while the row stayed byte-identical — the
/// same shape the action cell had, found the same way, by
/// `an_acceptance_report_moves_when_a_requirement_is_violated` reporting
/// that a requirement cited on a state had nothing on the page that a
/// violation could move.
///
/// `initial` is left to the `to` column, which now carries it: a state's
/// initial child is where entering it actually goes.
pub(crate) fn what_the_state_is(state: &crate::model::State) -> String {
    let mut parts = vec![if state.is_parallel {
        "parallel".to_string()
    } else if state.is_final {
        "final".to_string()
    } else {
        "state".to_string()
    }];
    if !state.initial_children.is_empty() {
        parts.push(format!("enters({})", state.initial_children.join(" ")));
    }
    if !state.initial_history_id.is_empty() {
        parts.push(format!("history={}", state.initial_history_id));
    }
    if !state.initial_history_default_target.is_empty() {
        parts.push(format!(
            "history_default={}",
            state.initial_history_default_target
        ));
    }
    parts.join(" ")
}

/// What an action does, in the attribute names its author wrote.
///
/// ⭐ One rendering, because two readers need the same answer: this table,
/// and the acceptance report's per-requirement fragment (RFC §7a), which
/// has to move under every mutation of what a requirement depends on. The
/// fragment is a SELECTION of these rows rather than a second rendering —
/// `acceptance_report::render` prints the rows its `node_path`s name — so
/// a renderer added there would be free to print less, and the two would
/// then disagree about what one node does.
///
/// The cell used to be the action's kind alone — `send`, `cancel` — and
/// that hid exactly what a timer is made of: the event a `<send>` raises
/// and the `sendid` a `<cancel>` names. Rename either and the transition
/// waiting for the timer never fires, while the table stayed
/// byte-identical. `an_attribute_that_changes_an_action_changes_its_row`
/// mutates every attribute inside executable content and requires this
/// cell to move whenever the parsed action does.
///
/// Every field is printed as `name=value` in the SCXML attribute's own
/// spelling, empty ones omitted, in a fixed order. Three are left to the
/// columns that already carry them rather than printed twice: `target`
/// (`to`), `delay` / `delayexpr` (`after`) and `cond` (`guard`).
///
/// ⚠ Nested actions are not rendered here — each has a row of its own,
/// and its `node_path` says which branch or body it sits in.
pub(crate) fn what_the_action_does(action: &crate::model::Action) -> String {
    let mut parts = vec![action.action_type.clone()];
    let targets = action.targets.join(" ");
    let types = action.types.join(" ");
    let fields: [(&str, &str); 24] = [
        ("name", action.native_action_name.as_str()),
        ("event", action.event.as_str()),
        ("eventexpr", action.eventexpr.as_str()),
        ("id", action.id.as_str()),
        ("idlocation", action.idlocation.as_str()),
        ("sendid", action.sendid.as_str()),
        ("sendidexpr", action.sendidexpr.as_str()),
        ("targetexpr", action.targetexpr.as_str()),
        ("targets", targets.as_str()),
        ("answers", action.answers.as_str()),
        ("origin", action.observed_origin.as_str()),
        ("version", action.observed_version.as_str()),
        ("type", action.send_type.as_str()),
        ("typeexpr", action.typeexpr.as_str()),
        ("types", types.as_str()),
        ("namelist", action.namelist.as_str()),
        ("location", action.location.as_str()),
        ("expr", action.expr.as_str()),
        ("label", action.label.as_str()),
        ("array", action.array.as_str()),
        ("item", action.item.as_str()),
        ("index", action.index.as_str()),
        ("contentexpr", action.contentexpr.as_str()),
        ("content", action.content.as_str()),
    ];
    for (name, value) in fields {
        if !value.is_empty() {
            parts.push(format!("{name}={value}"));
        }
    }
    // `<param>` on a `<send>`, `<sce:arg>` on an `<sce:action>`: both
    // parse into `params`, and each pair is part of what the action sends.
    for param in &action.params {
        let mut pair = vec![format!("name={}", param.name)];
        if !param.expr.is_empty() {
            pair.push(format!("expr={}", param.expr));
        }
        if !param.location.is_empty() {
            pair.push(format!("location={}", param.location));
        }
        parts.push(format!("param({})", pair.join(" ")));
    }
    // An `<if>`'s own `cond` is in the guard column; its `<elseif>`
    // conditions decide which nested row runs and have no column. They
    // come from `Action::nested_blocks`, which carries the cond guarding
    // each block — a block with none is not an `<elseif>`.
    for block in action.nested_blocks() {
        if let Some(cond) = block.cond {
            parts.push(format!("elseif({cond})"));
        }
    }
    parts.join(" ")
}

/// Requirement ids the manifest declares that no row claims.
///
/// This is `missing` derived from the table rather than from the
/// classifier, and the two must agree — RFC §6.2's claim that ① and ②
/// are two readings of one export is exactly that agreement, and
/// `transition_table_closure.rs` asserts it rather than assuming it.
///
/// ⚠ `declared` is the ids of the entries for which
/// [`crate::requirement_manifest::RequirementEntry::is_settled_by_annotation`]
/// holds, not of every entry, and the caller does that filtering
/// because only the caller holds the manifest. The agreement above is a
/// statement about one question — *is there a node carrying this id* —
/// and two kinds of entry may not be asked it.
/// [`crate::requirement_manifest::Modality::ShallNot`] entries are met
/// by an absence: passing them in reports a prohibition as `missing`
/// however well it is implemented, which is the false alarm
/// [`crate::requirement_manifest::Outcome::NeedsScenario`] exists to
/// stop. Entries disposed elsewhere
/// ([`crate::requirement_manifest::Disposition`]) are met in another
/// document or the deployment: passing them in reports a delegation as
/// dropped. Either way the two readings would disagree, and the
/// disagreement would be read as drift in the export rather than as the
/// confusion it is.
pub fn requirements_without_a_row<'a>(
    rows: &[TransitionRow],
    declared: impl Iterator<Item = &'a str>,
) -> Vec<String> {
    let claimed: std::collections::BTreeSet<&str> = rows
        .iter()
        .filter(|row| !row.is_unclaimed())
        .flat_map(|row| row.source.split(' '))
        .collect();
    declared
        .filter(|id| !claimed.contains(id))
        .map(str::to_string)
        .collect()
}

/// The stability status of `schemas/sce-transition-table.v1.schema.json`,
/// held to the schema file's own header by `schema_file_declares_status`.
/// `SCE_WIRE_CONTRACTS.md` requires one commit to move both.
pub const TRANSITION_TABLE_SCHEMA_STATUS: &str = "pre-release";

/// The version of the stream's shape, which the header record states.
pub const TRANSITION_TABLE_VERSION: u32 = 1;

/// What the `record` field of the header says. A row has no such field.
pub const HEADER_RECORD_KIND: &str = "header";

/// The optional first line of the stream.
///
/// It lets a consumer that keeps the export apart from the build check it
/// against the machine it compiled: `source_hash` is the §synth-6.2.6 digest
/// a generated file of the same invocation embeds, and `generator` the digest of
/// the sources of the generator that wrote it. The generator stamp rides here and
/// on no row, because a stamp on every row would change every line of an export
/// that is diffed across generator changes.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TransitionTableHeader {
    record: &'static str,
    v: u32,
    generator: &'static str,
    machine: String,
    source_hash: String,
}

impl TransitionTableHeader {
    /// `generator` is the digest of the writer's own sources; `machine` is
    /// the model's own name; `source_hash` is the 64 hex characters of the
    /// digest the caller computed for the document set.
    pub fn new(generator: &'static str, machine: &str, source_hash: String) -> Self {
        Self {
            record: HEADER_RECORD_KIND,
            v: TRANSITION_TABLE_VERSION,
            generator,
            machine: machine.to_string(),
            source_hash,
        }
    }
}

/// Emit the table as NDJSON, one record per row, led by `header` when given.
///
/// NDJSON rather than a rendered grid, for the reason §6.1 gives for
/// having a table at all: it must stay usable at 200 states, and it
/// must be **diffable**. A fixed-width grid re-flows every row when one
/// state is renamed, which makes the diff useless exactly when the
/// document is changing. Rendering for human reading belongs to the
/// acceptance report (§7a), which composes this.
pub fn emit_transition_table_ndjson<W: Write + ?Sized>(
    model: &SCXMLModel,
    header: Option<&TransitionTableHeader>,
    writer: &mut W,
) -> io::Result<()> {
    if let Some(header) = header {
        let line = serde_json::to_string(header)
            .expect("TransitionTableHeader serialises; every field is an owned String");
        writeln!(writer, "{line}")?;
    }
    for row in transition_table(model) {
        let line = serde_json::to_string(&row)
            .expect("TransitionRow serialises; every field is an owned String");
        writeln!(writer, "{line}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::SCXMLParser;
    use crate::transition_records::transition_records;

    const DOC: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                              xmlns:sce="http://sce.dev/ext"
                              version="1.0" initial="idle" datamodel="null">
        <state id="idle" sce:req="REQ-S">
            <onentry sce:req="REQ-E"><raise event="e"/></onentry>
            <transition event="go" target="busy" sce:req="12"/>
            <transition event="a b" target="busy done"/>
        </state>
        <state id="busy">
            <transition event="stop"/>
        </state>
        <final id="done"/>
    </scxml>"#;

    fn model() -> SCXMLModel {
        SCXMLParser::new()
            .parse_string(DOC, "transition_table")
            .expect("parse")
    }

    #[test]
    fn a_transition_row_carries_the_index_and_targets_of_its_record() {
        let model = model();
        let records = transition_records(&model);
        let rows: Vec<TransitionRow> = transition_table(&model)
            .into_iter()
            .filter(|row| row.kind == RowKind::Transition)
            .collect();
        assert_eq!(rows.len(), records.len());
        for (row, record) in rows.iter().zip(&records) {
            assert_eq!(row.node_path, record.node_path);
            assert_eq!(row.index, Some(record.index));
            assert_eq!(row.targets.as_ref(), Some(&record.targets));
            assert_eq!(row.from, record.from);
        }
    }

    #[test]
    fn only_a_transition_row_carries_an_index_or_targets() {
        for row in transition_table(&model()) {
            let is_transition = row.kind == RowKind::Transition;
            assert_eq!(row.index.is_some(), is_transition, "{}", row.node_path);
            assert_eq!(row.targets.is_some(), is_transition, "{}", row.node_path);
        }
    }

    #[test]
    fn every_node_of_the_walk_has_its_kind() {
        let kinds: Vec<(String, RowKind)> = transition_table(&model())
            .into_iter()
            .map(|row| (row.node_path, row.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                ("states.idle".to_string(), RowKind::State),
                (
                    "states.idle.transitions[0]".to_string(),
                    RowKind::Transition
                ),
                (
                    "states.idle.transitions[1]".to_string(),
                    RowKind::Transition
                ),
                (
                    "states.idle.on_entry_blocks[0][0]".to_string(),
                    RowKind::Entry
                ),
                ("states.busy".to_string(), RowKind::State),
                (
                    "states.busy.transitions[0]".to_string(),
                    RowKind::Transition
                ),
                ("states.done".to_string(), RowKind::State),
            ]
        );
    }

    const SCHEMA: &str = include_str!("../../schemas/sce-transition-table.v1.schema.json");

    /// A document with a node of every kind a row can describe.
    const EVERY_KIND: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                              xmlns:sce="http://sce.dev/ext"
                              version="1.0" initial="idle" datamodel="ecmascript">
        <datamodel><data id="count" expr="0" sce:req="REQ-D"/></datamodel>
        <script sce:req="REQ-G">count = 1;</script>
        <state id="idle">
            <onentry><log expr="'in'"/></onentry>
            <onexit><log expr="'out'"/></onexit>
            <initial><transition target="inner"><log expr="'init'"/></transition></initial>
            <history id="h"><transition target="inner"><log expr="'hist'"/></transition></history>
            <invoke type="scxml" src="child.scxml" sce:req="REQ-I"/>
            <state id="inner">
                <transition event="go" target="done" sce:req="12">
                    <log expr="'go'"/>
                </transition>
            </state>
        </state>
        <final id="done"/>
    </scxml>"#;

    fn schema() -> serde_json::Value {
        serde_json::from_str(SCHEMA).expect("transition table schema is JSON")
    }

    fn violations(instance: &serde_json::Value) -> Vec<String> {
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("transition table schema compiles");
        let outcome = validator.validate(instance);
        match outcome {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        }
    }

    fn stream_of(scxml: &str, header: Option<&TransitionTableHeader>) -> Vec<serde_json::Value> {
        let model = SCXMLParser::new()
            .parse_string(scxml, "transition_table")
            .expect("parse");
        let mut buf = Vec::new();
        emit_transition_table_ndjson(&model, header, &mut buf).unwrap();
        String::from_utf8(buf)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a line is JSON"))
            .collect()
    }

    /// The generator the header of these tests is written by.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn a_header() -> TransitionTableHeader {
        TransitionTableHeader::new(WRITER, "machine", "0".repeat(64))
    }

    /// The stream of the product-line fixture every lane reads, a document
    /// written against a feature model, as written (ADR 0057 §7).
    fn featured_stream() -> Vec<serde_json::Value> {
        let path = format!("{}/../tests/product_line/session.scxml", crate::PACKAGE_DIR);
        let model = SCXMLParser::new().parse_file(&path).expect("parse");
        let mut buf = Vec::new();
        emit_transition_table_ndjson(&model, None, &mut buf).unwrap();
        String::from_utf8(buf)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a line is JSON"))
            .collect()
    }

    #[test]
    fn a_row_of_a_gated_node_carries_its_condition_and_no_other_row_does() {
        let presence: Vec<(String, serde_json::Value)> = featured_stream()
            .into_iter()
            .map(|row| {
                (
                    row["node_path"].as_str().unwrap().to_string(),
                    row.get("presence").cloned().unwrap_or_default(),
                )
            })
            .collect();
        let of = |path: &str| {
            presence
                .iter()
                .find(|(p, _)| p == path)
                .unwrap_or_else(|| panic!("no row {path}: {presence:?}"))
                .1
                .clone()
        };
        let unicast = serde_json::json!([["session-unicast"]]);
        let accept = serde_json::json!([["session-unicast-accept"]]);
        assert_eq!(of("states.probe"), unicast);
        assert_eq!(of("states.probe.transitions[0]"), unicast, "inside a gate");
        assert_eq!(of("states.idle"), serde_json::Value::Null);
        assert_eq!(of("states.idle.transitions[0]"), accept);
        assert_eq!(
            of("states.idle.on_entry_blocks[0][0]"),
            serde_json::Value::Null
        );
        assert_eq!(of("states.idle.on_entry_blocks[0][1]"), unicast);
        for row in featured_stream() {
            assert_eq!(violations(&row), Vec::<String>::new(), "{row}");
        }
        for row in stream_of(EVERY_KIND, None) {
            assert!(row.get("presence").is_none(), "{row}");
        }
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(TRANSITION_TABLE_SCHEMA_STATUS),
            "schemas/sce-transition-table.v1.schema.json x-sce-schema-status disagrees with \
             TRANSITION_TABLE_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }

    #[test]
    fn schema_version_and_record_match_the_producer() {
        let header = &schema()["definitions"]["header"]["properties"];
        assert_eq!(
            header["v"]["const"].as_u64(),
            Some(u64::from(TRANSITION_TABLE_VERSION))
        );
        assert_eq!(header["record"]["const"].as_str(), Some(HEADER_RECORD_KIND));
    }

    #[test]
    fn every_stream_the_product_writes_validates_against_the_wire_schema() {
        let header = a_header();
        for (scxml, header) in [
            (DOC, None),
            (DOC, Some(&header)),
            (EVERY_KIND, None),
            (EVERY_KIND, Some(&header)),
        ] {
            for record in stream_of(scxml, header) {
                assert_eq!(violations(&record), Vec::<String>::new(), "{record}");
            }
        }
    }

    #[test]
    fn the_document_with_every_kind_shows_every_kind() {
        let kinds: std::collections::BTreeSet<String> = stream_of(EVERY_KIND, None)
            .iter()
            .map(|row| row["kind"].as_str().expect("a row has a kind").to_string())
            .collect();
        let schema = schema();
        let declared: std::collections::BTreeSet<String> = schema["definitions"]["row"]
            ["properties"]["kind"]["enum"]
            .as_array()
            .expect("kind is an enum")
            .iter()
            .map(|k| k.as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            kinds, declared,
            "the sweep above is only as wide as the kinds this document reaches"
        );
    }

    #[test]
    fn the_header_leads_the_stream_only_when_asked_for() {
        let without = stream_of(DOC, None);
        assert!(without.iter().all(|r| r.get("record").is_none()));
        let header = a_header();
        let with = stream_of(DOC, Some(&header));
        assert_eq!(with.len(), without.len() + 1);
        assert_eq!(with[0]["record"], "header");
        assert_eq!(with[0]["generator"], WRITER);
        assert_eq!(with[0]["machine"], "machine");
        assert_eq!(&with[1..], &without[..], "the rows do not move");
    }

    #[test]
    fn the_wire_schema_rejects_what_the_producer_does_not_write() {
        let transition_row = stream_of(DOC, None)
            .into_iter()
            .find(|row| row["kind"] == "transition")
            .expect("a transition row");
        let state_row = stream_of(DOC, None)
            .into_iter()
            .find(|row| row["kind"] == "state")
            .expect("a state row");
        let header = serde_json::to_value(a_header()).unwrap();
        let gated_row = featured_stream()
            .into_iter()
            .find(|row| row.get("presence").is_some())
            .expect("a row of a gated node");
        for valid in [&transition_row, &state_row, &header, &gated_row] {
            assert_eq!(violations(valid), Vec::<String>::new(), "{valid}");
        }

        let changes: [(&str, serde_json::Value); 11] = [
            ("a condition of no term, which holds nowhere", {
                let mut r = gated_row.clone();
                r["presence"] = serde_json::json!([]);
                r
            }),
            ("a term of no feature, which holds everywhere", {
                let mut r = gated_row.clone();
                r["presence"] = serde_json::json!([[]]);
                r
            }),
            ("a term naming what is no feature name", {
                let mut r = gated_row.clone();
                r["presence"] = serde_json::json!([["Session_Unicast"]]);
                r
            }),
            ("a transition row without its index", {
                let mut r = transition_row.clone();
                r.as_object_mut().unwrap().remove("index");
                r
            }),
            ("a transition row without its targets", {
                let mut r = transition_row.clone();
                r.as_object_mut().unwrap().remove("targets");
                r
            }),
            ("a state row that carries an index", {
                let mut r = state_row.clone();
                r["index"] = serde_json::json!(0);
                r
            }),
            ("a row of a kind the product does not have", {
                let mut r = state_row.clone();
                r["kind"] = serde_json::json!("junction");
                r
            }),
            ("a row without its node_path", {
                let mut r = state_row.clone();
                r.as_object_mut().unwrap().remove("node_path");
                r
            }),
            ("a header whose generator names no generator", {
                let mut h = header.clone();
                h["generator"] = serde_json::json!("0.1.0");
                h
            }),
            ("a header whose source_hash is not a sha256", {
                let mut h = header.clone();
                h["source_hash"] = serde_json::json!("abc");
                h
            }),
            ("a header without its machine", {
                let mut h = header.clone();
                h.as_object_mut().unwrap().remove("machine");
                h
            }),
        ];
        for (what, instance) in changes {
            assert!(
                !violations(&instance).is_empty(),
                "the schema accepted {what}: {instance}"
            );
        }
    }

    #[test]
    fn the_new_fields_follow_the_existing_columns_on_the_wire() {
        let mut buf = Vec::new();
        emit_transition_table_ndjson(&model(), None, &mut buf).unwrap();
        let out = String::from_utf8(buf).unwrap();
        let line = out
            .lines()
            .find(|l| l.contains("\"node_path\":\"states.idle.transitions[1]\""))
            .expect("the second transition of idle has a row");
        assert!(
            line.starts_with(r#"{"source":"(none)","from":"idle","event":"a b","guard":"-","after":"-","to":"busy done","action":"-","node_path":"states.idle.transitions[1]","#),
            "the pre-existing columns keep their text and order: {line}"
        );
        assert!(
            line.ends_with(r#""kind":"transition","index":1,"targets":["busy","done"]}"#),
            "the additive fields follow them: {line}"
        );
    }
}
