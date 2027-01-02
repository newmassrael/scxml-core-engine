// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The child sessions a machine's `<invoke>`s start, inside the machine's
//! model (docs/adr/0214, the amendment of 2026-12-09, S20 to S27).
//!
//! The runtime drives a child within its parent's step (docs/adr/0045): it
//! starts the child as the macrostep that entered the invoking state ends,
//! hands it an event sent to it as the send is made, and lets it run until it
//! is settled before the send returns. The properties module of a machine
//! whose document invokes a child holds each `<invoke>` of a SCXML document
//! as a copy of that document's flat module over variables of its own
//! (`C<n> == INSTANCE ... WITH`, Lamport, *Specifying Systems*, chapter 10),
//! numbered in pre-order over the tree of invocations, and gives the steps
//! of the sessions the runtime's order:
//!
//! - **What a session hands its children** waits on `handing`, at its front
//!   in the order the step made it: the start of a child where the step made
//!   the calls the macrostep left (Appendix D's `Call`), and each event it
//!   sent one, which its step tells as an output to `#_<id>`.
//! - **A hand-off is made** only where no session below its maker works,
//!   and a session takes a step, or a delayed send of its comes due, only
//!   where no hand-off of it or below it waits and no session below it
//!   works. A session works where it was started and is not settled.
//! - **What a child sends `#_parent`** joins its parent's external queue at
//!   its step, and the step that ends its session puts `done.invoke.<id>`
//!   after it and clears the parent's field of the model's own that holds
//!   whether the child runs. A parent's step that clears the field, the exit
//!   of the invoking state, restarts the copy and every copy below it.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use crate::forge::model::{ExploredChild, ExploredValues};
use crate::model::{Invoke, SCXMLModel};

use super::super::document_flat::{DELAYED_CAPACITY, QUEUE_CAPACITY, STARTS};
use super::super::document_model::{
    self, child_src, child_started_with, tla_string, ChildInvoke, DocumentModel, SEND_TAG,
};
use super::super::text_forms::{self, Party, Sender, SentTo};
use super::super::FormalError;
use super::{beside, read_statechart, Pending, Read, Unread};

/// The target a child names its parent by.
const PARENT_TARGET: &str = "#_parent";

/// The variable of the hand-offs pending.
const HANDING: &str = "handing";

/// The names of the actions of the composition, as TLC names a step of a
/// behaviour by them: the machine's calls, a hand-off, a step of a copy's
/// interpreter and a delayed send of a copy's coming due
/// (`super::super::behaviour`).
pub(crate) const CALL_ACTION: &str = "PCall";
pub(crate) const HAND_ACTION: &str = "PHand";
pub(crate) const CHILD_ACTION: &str = "PChild";
pub(crate) const CHILD_DUE_ACTION: &str = "PChildDue";

/// The action by which an event comes from outside to a child, its number
/// after it (docs/adr/0261, D4).
pub(crate) const CHILD_ARRIVE_ACTION: &str = "PChildArrive";

/// The action of the properties module that takes a step inside the
/// machine, of a child or between it and a child (S27): a product takes it
/// as a step of the member that puts nothing on a wire.
pub(crate) const INSIDE: &str = "PInside";

/// The fairness the steps inside the machine are owed (S26).
pub(crate) const CHILDREN_FAIR: &str = "ChildrenFair";

/// The machine's step is owed where it is enabled and no session below it
/// works or waits for a hand-off (S26).
pub(crate) const STEP_ENABLED: &str = "PStepEnabled";

/// The invariant that no hand-off is withheld, which a run that breaks shows
/// the search reached [`HAND_OFF_BOUND`] (S25).
pub(crate) const WITHIN_HAND_OFFS: &str = "WithinHandOffs";

/// The bound a verdict names where the search withheld a hand-off: a send
/// with no delay to a child that a send of the same step before it ended
/// (S25).
pub(crate) const HAND_OFF_BOUND: &str = "hand-off-withheld";

/// The invariant that no queue of a copy was given more events than the
/// slots it is held in, which every run of a module with children checks
/// beside the machine's `NoOverflow`.
pub(crate) const COPIES_NO_OVERFLOW: &str = "CopiesNoOverflow";

/// One child session a machine's model composes, read: the `<invoke>` that
/// starts it and its document (S20).
#[derive(Debug, Clone)]
pub struct ReadChild {
    /// The `id` of the `<invoke>` that starts it.
    pub id: String,
    /// The child whose document holds the `<invoke>`, by its place in the
    /// list of children from 0; none for the machine's own.
    pub parent: Option<usize>,
    /// Where its `src` names its document, beside the invoking one.
    pub path: PathBuf,
    /// Its document, each `<data>` the `<invoke>` hands a value starting at
    /// it ([`start_with`]); none where the document is on the path from the
    /// machine to it, so that it invokes itself.
    pub document: Option<Read<SCXMLModel>>,
}

/// The children the machine `machine` composes, in pre-order over the tree
/// of invocations, each document read under `reading` beside the one that
/// invokes it. A document on the path from the machine to an `<invoke>` of
/// it is not read again: its child is held with no document, which
/// [`write()`] refuses by name.
pub(super) fn read(
    machine: &Read<SCXMLModel>,
    reading: document_model::Reading<'_>,
) -> Result<Vec<ReadChild>, Unread> {
    let mut children = Vec::new();
    let mut path = vec![normal(&machine.path)];
    read_below(
        (&machine.path, &machine.model),
        None,
        &mut path,
        &mut |file: &Path| read_statechart(file, reading),
        &mut children,
    )?;
    Ok(children)
}

/// The children the document `model` at `at` invokes, and each below them,
/// pushed onto `children` in pre-order, each read by `reader`; `parent`
/// is the place of the document among the children, `path` the documents
/// from the machine to it.
fn read_below(
    (at, model): (&Path, &SCXMLModel),
    parent: Option<usize>,
    path: &mut Vec<PathBuf>,
    reader: &mut impl FnMut(&Path) -> Result<Read<SCXMLModel>, Unread>,
    children: &mut Vec<ReadChild>,
) -> Result<(), Unread> {
    for Invoked { id, src, handed } in invoked(model) {
        let file = beside(at, &src);
        let key = normal(&file);
        if path.contains(&key) {
            children.push(ReadChild {
                id,
                parent,
                path: file,
                document: None,
            });
            continue;
        }
        let mut document = reader(&file)?;
        start_with(&mut document.model, handed);
        let below = document.model.clone();
        let place = children.len();
        children.push(ReadChild {
            id,
            parent,
            path: file.clone(),
            document: Some(document),
        });
        path.push(key);
        read_below((&file, &below), Some(place), path, reader, children)?;
        path.pop();
    }
    Ok(())
}

/// An `<invoke>` whose child the model composes, as its document writes it.
struct Invoked {
    id: String,
    /// The document its `src` names.
    src: String,
    /// The values it starts the child with ([`child_started_with`]); none
    /// where it computes one, which the model of its document refuses.
    handed: Vec<(String, String)>,
}

/// Each `<invoke>` of `model` whose child the model composes, in document
/// order: one of the SCXML processor that names a file beside the document
/// and writes its id. The model refuses each other part of one by name (S21).
fn invoked(model: &SCXMLModel) -> Vec<Invoked> {
    let mut states: Vec<_> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    let mut found = Vec::new();
    for state in states {
        for invoke in &state.invokes {
            let Invoke::Scxml(info) = invoke else {
                continue;
            };
            let base = &info.common.base;
            let named = !base.id_generated
                && !base.invoke_id.trim().is_empty()
                && base.idlocation.trim().is_empty();
            if let Some(src) = child_src(info).filter(|_| named) {
                found.push(Invoked {
                    id: base.invoke_id.clone(),
                    src,
                    handed: child_started_with(info).unwrap_or_default(),
                });
            }
        }
    }
    found
}

/// `model` as the values `handed` start it: each the initial value of the
/// top-level `<data>` of its name in place of the one the document writes, so
/// that a `<data>` after it that reads it reads the value handed, as the
/// runtime's `accept_params` has it (docs/adr/0098). A name no `<data>` has is
/// left out, as the runtime leaves it; a `sce-static` parent that hands one is
/// refused as it is read.
fn start_with(model: &mut SCXMLModel, handed: Vec<(String, String)>) {
    for (name, value) in handed {
        for variable in &mut model.variables {
            if variable.id == name {
                variable.expr.clone_from(&value);
                variable.expr_spelling = None;
                variable.src.clear();
                variable.content.clear();
            }
        }
    }
}

/// `path` as one name of its file: its canonical form where it has one,
/// else with no `.` in it.
fn normal(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| {
        path.components()
            .filter(|component| *component != Component::CurDir)
            .collect()
    })
}

/// The names of the events the children directly below `parent` (the
/// machine where none) send `#_parent`, as their documents write them: the
/// events the parent's table of names holds besides its own.
pub(super) fn sent_up(children: &[ReadChild], parent: Option<usize>) -> Vec<String> {
    let mut names = BTreeSet::new();
    for child in children.iter().filter(|child| child.parent == parent) {
        let Some(document) = &child.document else {
            continue;
        };
        names.extend(sent_to_parent(&document.model));
    }
    names.into_iter().collect()
}

/// The names of the events `model` sends `#_parent` by the event it writes,
/// by that target or by one its `targetexpr` may compute.
fn sent_to_parent(model: &SCXMLModel) -> BTreeSet<String> {
    document_model::events_named_to(model, PARENT_TARGET)
}

/// The place among the parties a machine is judged with of the child at
/// `child` among those its model composes, in pre-order after the machine's
/// own place, `machine`.
fn party(machine: usize, child: usize) -> usize {
    machine + 1 + child
}

/// How many parties a machine whose model composes the children `read` is
/// with them ([`parties`]): itself and each child.
pub(super) fn party_count(read: &[ReadChild]) -> usize {
    party(0, read.len())
}

/// The module of the copy of the child at `child` among those a machine's
/// model composes, whose own module is `machine`: named after the machine's
/// and the child's place, whatever its document is named.
fn copy_module(machine: &str, child: usize) -> String {
    format!("{machine}Child{}", child + 1)
}

/// The parties of a machine and of the children its model composes, as the
/// tables of the normal forms read them (docs/adr/0156, D17, amended
/// 2026-12-09): the machine's own, `machine`, whose module is `module`, at
/// `at` among the parties it is judged with, then each child `read` holds,
/// in pre-order ([`party`]). A child takes each event its parent sends
/// `#_<id>`, and a parent each event a child it starts sends `#_parent`
/// (S20). What the build gathers of a child's document is of its model
/// written with nothing given, with the data `given` names for the events
/// that come to it from outside (docs/adr/0261, D4), and as the module of its copy ([`copy_module`]), so that a document whose
/// own name no module may have is gathered as [`write()`] writes its copy; a
/// child whose document has none, or that invokes itself, sends what no
/// table reads.
pub(super) fn parties(
    mut machine: Party,
    module: &str,
    read: &[ReadChild],
    given: &[ExploredChild],
    at: usize,
) -> Vec<Party> {
    let mut children: Vec<Party> = Vec::with_capacity(read.len());
    for (place, child) in read.iter().enumerate() {
        let parent = child.parent.map_or(at, |parent| party(at, parent));
        let parent_name = match child.parent {
            None => machine.name.as_str(),
            Some(parent) => children[parent].name.as_str(),
        };
        let name = format!("the child `{}` of {parent_name}", child.id);
        let copy = copy_module(module, place);
        let path = read_path(read, place);
        let payloads = given
            .iter()
            .find(|named| named.invoke == path)
            .map_or(&[] as &[ExploredValues], |named| &named.payloads);
        let gathered = child.document.as_ref().and_then(|document| {
            document_model::write_gathering(
                &document.model,
                &document.path.display().to_string(),
                document_model::Options {
                    module: Some(&copy),
                    children: true,
                    ..document_model::Options::default()
                },
            )
            .ok()
        });
        children.push(Party {
            name,
            modelled: gathered.is_some(),
            gathered: gathered
                .map(|(_, _, mut gathered)| {
                    gathered.take_named(payloads, &[]);
                    gathered
                })
                .unwrap_or_default(),
            senders: BTreeSet::from([Sender {
                party: parent,
                to: SentTo::Out {
                    to: format!("#_{}", child.id),
                    via: String::new(),
                },
            }]),
        });
        let up = Sender {
            party: party(at, place),
            to: SentTo::Out {
                to: PARENT_TARGET.to_string(),
                via: String::new(),
            },
        };
        match child.parent {
            None => machine.senders.insert(up),
            Some(parent) => children[parent].senders.insert(up),
        };
    }
    std::iter::once(machine).chain(children).collect()
}

/// A child the machine's model composes, written: the copy `C<number>` over
/// the variables `c<number>_...`.
#[derive(Debug, Clone)]
pub struct ChildModel {
    /// Its place in pre-order over the tree of invocations, from 1.
    pub number: usize,
    /// The number of the copy whose document invokes it; none for the
    /// machine's own.
    pub parent: Option<usize>,
    /// The `<invoke>` that starts it, as its parent's model holds it.
    pub invoke: ChildInvoke,
    /// Its document's model, whose flat module the copy instantiates.
    pub model: DocumentModel,
    /// The events it takes that nothing gives it, where it sends to a peer
    /// and a peer may so send it any (docs/adr/0261, D3), each as the
    /// descriptor of a transition names it; empty for a child with no peer.
    pub ungiven: Vec<String>,
    /// What may come to it from outside, where the exploration says
    /// (docs/adr/0261, D4).
    pub outside: Option<ChildOutside>,
}

impl ChildModel {
    /// The targets of the peers it sends to, in order.
    fn peers(&self) -> BTreeSet<&str> {
        peers(&self.model)
    }

    /// Why a product or a composition of contracts holds no copy of it, one
    /// refusal for each peer it sends to (docs/adr/0261, D3): there a send to
    /// a peer is a wire, and no wire carries a copy's.
    pub(super) fn beside_peers(&self, machine: &str) -> Vec<String> {
        self.peers()
            .into_iter()
            .map(|peer| {
                format!(
                    "the child `{}` of `{machine}` sends to `{peer}`, and no wire of a \
                     deployment carries what a child sends a peer (docs/adr/0261, D3)",
                    self.invoke.id
                )
            })
            .collect()
    }
}

/// What may come from outside to a child the exploration gives events
/// (docs/adr/0261, D4).
#[derive(Debug, Clone)]
pub struct ChildOutside {
    /// Each event that may come, as a value of the module's events.
    values: Vec<String>,
    /// The most of them that come in one session of the child; none where the
    /// environment waits for the machine to settle, which counts none.
    pub most: Option<u32>,
    /// The invariant that fewer than the most have come, which a run that
    /// breaks shows the search reached that bound; stated where they are
    /// counted.
    pub within_most: String,
}

/// What an exploration lets come from outside to the children
/// (docs/adr/0261, D4): its path, as a problem of it names it, and each
/// `<sce:outside invoke>` of it.
#[derive(Debug, Clone, Copy)]
pub(super) struct ToChildren<'a> {
    pub(super) manifest: &'a str,
    pub(super) children: &'a [ExploredChild],
}

/// The place of the child at `at` of `read`, as [`invoke_path`] says it of a
/// child written.
fn read_path(read: &[ReadChild], at: usize) -> String {
    let child = &read[at];
    match child.parent {
        Some(parent) => format!("{}/{}", read_path(read, parent), child.id),
        None => child.id.clone(),
    }
}

/// What is wrong of the events `given` lets come to the children `read`,
/// written as `written` (docs/adr/0261, D4): one that names no child of the
/// machine `machine`, one of a child that sends to no peer, which nothing
/// could send to, an event the child takes by no transition, and a count
/// where the environment waits for the machine to settle (`settled`), or none
/// where it does not.
pub(super) fn misgiven(
    machine: &str,
    read: &[ReadChild],
    written: &[ChildModel],
    given: &[ExploredChild],
    settled: bool,
) -> Vec<String> {
    let mut problems = Vec::new();
    for named in given {
        let child = &named.invoke;
        let Some(at) = (0..read.len()).find(|&at| read_path(read, at) == *child) else {
            problems.push(format!(
                "names what may come from outside to the child `{child}`, and {machine} starts \
                 no child by that path of ids"
            ));
            continue;
        };
        match (settled, named.most) {
            (true, Some(most)) => problems.push(format!(
                "names the most events that come from outside to the child `{child}` ({most}), \
                 and the properties assume that the environment waits for the machine to settle, \
                 so no count of arrivals is named"
            )),
            (false, None) => problems.push(format!(
                "names no most of the events that come from outside to the child `{child}`, and \
                 the properties do not assume that the environment waits for the machine to settle"
            )),
            _ => {}
        }
        // A child not written is refused by what its own model says of it.
        let Some(model) = written.iter().find(|child| child.number == at + 1) else {
            continue;
        };
        if model.peers().is_empty() {
            problems.push(format!(
                "names what may come from outside to the child `{child}`, which sends to no \
                 peer: what comes to it comes from its parent"
            ));
        }
        let Some(document) = &read[at].document else {
            continue;
        };
        for event in &named.outside {
            if !super::takes(&document.model, event) {
                problems.push(format!(
                    "the event `{event}` is taken by no transition of the child `{child}` \
                     ({}), so it is no event of its alphabet",
                    document.path.display()
                ));
            }
            if !super::printable(event) {
                problems.push(format!(
                    "the event `{event}` holds a character a TLA+ string cannot"
                ));
            }
        }
    }
    problems
}

/// The place of `child` among `children` as a scenario names a child: the ids
/// of the `<invoke>`s from the machine to it, joined by `/` (docs/adr/0043,
/// section 6).
pub(crate) fn invoke_path(children: &[ChildModel], child: &ChildModel) -> String {
    let own = &child.invoke.id;
    match children
        .iter()
        .find(|parent| Some(parent.number) == child.parent)
    {
        Some(parent) => format!("{}/{own}", invoke_path(children, parent)),
        None => own.clone(),
    }
}

/// The targets of the peers the document of `model` sends to by the SCXML
/// Event I/O Processor: `#<name>`, which no session of its family is named by.
fn peers(model: &DocumentModel) -> BTreeSet<&str> {
    model
        .tables
        .sends
        .iter()
        .filter(|sent| sent.via.is_empty() && is_peer(&sent.to))
        .map(|sent| sent.to.as_str())
        .collect()
}

/// Whether `target` is the route of a peer, `#<name>`: `#_` begins the
/// names of sessions.
fn is_peer(target: &str) -> bool {
    target.starts_with('#') && !target.starts_with("#_")
}

/// The models of the children `read` holds, the machine's own written as
/// `machine`, each of the module named after the machine's and its number
/// and carrying its events' origin as the machine does (`originated`), and
/// each reading the data of the events of the parties the machine is judged
/// with as the party [`parties`] places it at after the machine's,
/// `product` (docs/adr/0156, D17, amended 2026-12-09). What a child does
/// that no copy holds is pushed onto `refusals` by name (S20, S21); a child
/// whose document refuses its model is pushed there with the document's own
/// refusals. `alone` is whether the machine is judged alone, where a child
/// may send to a peer, its environment (docs/adr/0261, D3), and
/// `from_outside` what the exploration lets such a peer send it (D4).
pub(super) fn write(
    machine: &DocumentModel,
    read: &[ReadChild],
    originated: bool,
    product: Option<text_forms::Among<'_>>,
    alone: bool,
    from_outside: ToChildren<'_>,
    refusals: &mut Vec<String>,
) -> Result<Vec<ChildModel>, FormalError> {
    let mut written: Vec<Option<ChildModel>> = Vec::with_capacity(read.len());
    for (at, child) in read.iter().enumerate() {
        let parent_model = match child.parent {
            None => Some(machine),
            Some(parent) => written[parent].as_ref().map(|parent| &parent.model),
        };
        let Some(parent_model) = parent_model else {
            written.push(None);
            continue;
        };
        let Some(invoke) = parent_model
            .tables
            .children
            .iter()
            .find(|invoke| invoke.id == child.id)
            .cloned()
        else {
            written.push(None);
            continue;
        };
        let Some(document) = &child.document else {
            refusals.push(format!(
                "{}: the <invoke> `{}` starts {}, a document that invokes itself, whose \
                 sessions are no finite family (docs/adr/0214, the amendment of 2026-12-09, S20)",
                parent_label(machine, &written, child.parent),
                child.id,
                child.path.display()
            ));
            written.push(None);
            continue;
        };
        let target = format!("#_{}", child.id);
        let handed: BTreeSet<String> = parent_model
            .tables
            .sends
            .iter()
            .filter(|sent| sent.via.is_empty() && sent.to == target)
            .map(|sent| sent.event.clone())
            .collect();
        let mut wired = handed.clone();
        wired.extend(sent_up(read, Some(at)));
        let wired: Vec<String> = wired.into_iter().collect();
        let module = copy_module(&machine.module, at);
        let label = document.path.display().to_string();
        let path = read_path(read, at);
        let given = from_outside
            .children
            .iter()
            .find(|named| named.invoke == path);
        let model =
            match document_model::write_with_facts(
                &document.model,
                &label,
                document_model::Options {
                    module: Some(&module),
                    events: given.map_or(&[], |given| given.outside.as_slice()),
                    wired: &wired,
                    given: document_model::Given {
                        manifest: from_outside.manifest,
                        payloads: given.map_or(&[], |given| given.payloads.as_slice()),
                        ..document_model::Given::default()
                    },
                    originated,
                    children: true,
                    product: product.map(|among| text_forms::Among {
                        parties: among.parties,
                        at: party(among.at, at),
                    }),
                    ..document_model::Options::default()
                },
            ) {
                Ok((model, _)) => model,
                Err(FormalError::NoTranslation {
                    document,
                    refusals: theirs,
                }) => {
                    refusals.extend(theirs.into_iter().map(|refusal| {
                        format!("the child `{}` ({document}): {refusal}", child.id)
                    }));
                    written.push(None);
                    continue;
                }
                Err(other) => return Err(other),
            };
        let up = sent_to_parent(&document.model);
        let mut why_not = not_held(&model, &up, alone);
        if document.model.product_line.is_some() {
            why_not.push(
                "is written against a feature model, and a child is built as its document is \
                 written"
                    .to_string(),
            );
        }
        for why in why_not {
            refusals.push(format!(
                "the child `{}` ({label}): {why} (docs/adr/0214, the amendment of 2026-12-09, \
                 S21)",
                child.id
            ));
        }
        // What passes between a child and its parent is the value its sender
        // made, which the receiver reads by its own import of the event's
        // schema, as a member of a product reads what another sends it.
        let parent = parent_label(machine, &written, child.parent);
        for event in &handed {
            if super::held_apart(&parent_model.tables, &model.tables, event) {
                refusals.push(format!(
                    "{parent} sends the child `{}` ({label}) the event `{event}`, whose data \
                     the two hold by different schemas: each imports the event's schema, and the \
                     composition hands the child the value its parent made (docs/adr/0214, the \
                     amendment of 2026-12-09, S23)",
                    child.id
                ));
            }
        }
        for event in &up {
            if super::held_apart(&model.tables, &parent_model.tables, event) {
                refusals.push(format!(
                    "the child `{}` ({label}) sends {parent} the event `{event}`, whose data \
                     the two hold by different schemas: each imports the event's schema, and the \
                     composition puts on its parent's queue the value the child made \
                     (docs/adr/0214, the amendment of 2026-12-09, S24)",
                    child.id
                ));
            }
        }
        // docs/adr/0261, D3: a peer the child sends to may send it any event
        // it takes, and comes to it off no wire of this model.
        let ungiven = if peers(&model).is_empty() {
            Vec::new()
        } else {
            let given: Vec<String> = handed
                .iter()
                .chain(given.into_iter().flat_map(|given| &given.outside))
                .cloned()
                .collect();
            super::ungiven_events(&document.model, &given)
        };
        let outside = given.map(|given| ChildOutside {
            values: super::outside_values(&given.outside, &model.tables.outside),
            most: given.most,
            within_most: format!("WithinMostOfChild{}", at + 1),
        });
        written.push(Some(ChildModel {
            number: at + 1,
            parent: child.parent.map(|parent| parent + 1),
            invoke,
            model,
            ungiven,
            outside,
        }));
    }
    Ok(written.into_iter().flatten().collect())
}

/// How the place of the `<invoke>` of the parent `parent` is named: the
/// machine's document, or the child's.
fn parent_label(
    machine: &DocumentModel,
    written: &[Option<ChildModel>],
    parent: Option<usize>,
) -> String {
    match parent.and_then(|parent| written[parent].as_ref()) {
        Some(parent) => format!("the child `{}`", parent.invoke.id),
        None => format!("the machine `{}`", machine.module),
    }
}

/// What the child whose model is `model` does that no copy holds, each said
/// by why (S21): `up` names the events its document sends `#_parent` by name,
/// which its parent's table of names holds, and `alone` whether the machine is
/// judged alone, where a send to a peer is an output of the copy's
/// (docs/adr/0261, D3).
fn not_held(model: &DocumentModel, up: &BTreeSet<String>, alone: bool) -> Vec<String> {
    let tables = &model.tables;
    let mut why = Vec::new();
    if !tables.chosen.is_empty() {
        let chosen: Vec<&str> = tables.chosen.iter().map(|(id, _)| id.as_str()).collect();
        why.push(format!(
            "chooses a value the environment gives ({}), and a child is given nothing from \
             outside",
            chosen.join(", ")
        ));
    }
    if !tables.invokers.is_empty() {
        why.push("calls a seam".to_string());
    }
    if !tables.calls.is_empty() {
        let calls: Vec<&str> = tables.calls.iter().map(String::as_str).collect();
        why.push(format!("calls the host ({})", calls.join(", ")));
    }
    if tables.reads_origin {
        why.push("reads an event's origin (`_event.origin`)".to_string());
    }
    for sent in &tables.sends {
        let own_child = sent
            .to
            .strip_prefix("#_")
            .is_some_and(|id| tables.children.iter().any(|child| child.id == id));
        if super::deployment::is_fact(sent) {
            why.push(format!("says the fact `{}` into a journal", sent.event));
        } else if !sent.via.is_empty() {
            why.push(format!("sends by the processor `{}`", sent.via));
        } else if sent.to == PARENT_TARGET {
            if !up.contains(&sent.event) {
                why.push(format!(
                    "sends `#_parent` the event `{}` by a name it computes (`eventexpr`)",
                    sent.event
                ));
            }
        } else if !own_child && !(alone && is_peer(&sent.to)) {
            why.push(format!(
                "sends to `{}`, out of its session to no child of its own and not its parent",
                sent.to
            ));
        }
    }
    for sent in &tables.instance_sends {
        why.push(format!("sends to an instance of `{}`", sent.machine));
    }
    why
}

/// What the composition adds to the properties module of a machine with
/// children (S20 to S27).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Composed {
    /// The variables of the copies and of the hand-offs, declared before
    /// `pvars`, and `cvars`, the tuple of them.
    pub(super) declarations: String,
    /// The copies and the steps inside the machine, defined before `PInit`.
    pub(super) definitions: String,
    /// The conjuncts `PInit` adds: each copy at its start, nothing handed.
    pub(super) init: String,
    /// What each step of the machine's own is guarded by, before it.
    pub(super) gate: String,
    /// What follows a step of the machine's interpreter, and a delayed send
    /// of its coming due.
    pub(super) after_step: String,
    pub(super) after_due: String,
    /// What follows an event's coming from outside.
    pub(super) after_arrive: String,
    /// The disjuncts `PNext` adds beside the steps inside the machine: an
    /// event's coming from outside to a child (docs/adr/0261, D4).
    pub(super) arrivals: String,
    /// The disjuncts `BoundRefuses` adds: the most events have come to a child
    /// that runs.
    pub(super) bound_refuses: String,
}

/// The variables of a session `session`: the machine's where none, else the
/// copy's of that number.
fn variable(session: Option<usize>, name: &str) -> String {
    match session {
        None => name.to_string(),
        Some(number) => format!("c{number}_{name}"),
    }
}

/// The composition of `children` into the properties module whose history
/// variables are `history` (S20 to S26).
pub(super) fn composed(children: &[ChildModel], history: &[String]) -> Composed {
    Composition { children, history }.text()
}

/// The children of a machine, as the composition writes them.
struct Composition<'a> {
    children: &'a [ChildModel],
    history: &'a [String],
}

impl Composition<'_> {
    /// The copies directly below `session`.
    fn below(&self, session: Option<usize>) -> Vec<&ChildModel> {
        self.children
            .iter()
            .filter(|child| child.parent == session)
            .collect()
    }

    /// The numbers of every copy below `session`, in pre-order.
    fn descendants(&self, session: Option<usize>) -> Vec<usize> {
        self.children
            .iter()
            .filter(|child| self.is_below(child.number, session))
            .map(|child| child.number)
            .collect()
    }

    /// Whether the copy `number` is below `session`.
    fn is_below(&self, number: usize, session: Option<usize>) -> bool {
        let mut at = self
            .children
            .iter()
            .find(|child| child.number == number)
            .and_then(|child| child.parent);
        loop {
            if at == session {
                return true;
            }
            match at {
                None => return false,
                Some(parent) => {
                    at = self
                        .children
                        .iter()
                        .find(|child| child.number == parent)
                        .and_then(|child| child.parent);
                }
            }
        }
    }

    /// Every variable of the module: the machine's, the histories', the
    /// hand-offs' and each copy's.
    fn every_variable(&self) -> Vec<String> {
        let mut every: Vec<String> = STARTS.iter().map(|(name, _, _)| name.to_string()).collect();
        every.extend(self.history.iter().cloned());
        every.extend(self.copy_variables());
        every
    }

    /// The variables of the hand-offs and of each copy.
    fn copy_variables(&self) -> Vec<String> {
        let mut variables = vec![HANDING.to_string()];
        for child in self.children {
            variables.extend(self.of_copy(child.number));
        }
        variables
    }

    /// The variables of the copy `number`.
    fn of_copy(&self, number: usize) -> Vec<String> {
        STARTS
            .iter()
            .map(|(name, _, _)| variable(Some(number), name))
            .collect()
    }

    /// `UNCHANGED` of every variable but those of `assigned`.
    fn unchanged(&self, assigned: &BTreeSet<String>) -> String {
        let left: Vec<String> = self
            .every_variable()
            .into_iter()
            .filter(|name| !assigned.contains(name))
            .collect();
        format!("UNCHANGED <<{}>>", wrapped(&left, "                   "))
    }

    fn text(&self) -> Composed {
        let mut declarations = String::from(
            "\\* The children the machine's <invoke>s start, each a copy of its document's flat\n\
             \\* module over variables of its own, and the hand-offs pending: the starts and the\n\
             \\* events a session handed a child, the first the next made (docs/adr/0214, the\n\
             \\* amendment of 2026-12-09, S20 and S23).\n",
        );
        let copies = self.copy_variables();
        declarations.push_str(&format!(
            "VARIABLES {}\n\ncvars == <<{}>>\n\n",
            copies.join(", "),
            wrapped(&copies, "            ")
        ));
        let mut text = String::new();
        for child in self.children {
            text.push_str(&self.instance(child));
        }
        text.push_str(&self.running());
        text.push_str(&self.clear_text());
        text.push_str(
            "\\* A start a session hands a child.\n\
             Started(st_n) == [to |-> st_n, start |-> TRUE, delayed |-> FALSE, event |-> <<>>]\n\n",
        );
        for child in self.children {
            text.push_str(&self.restart(child.number));
        }
        for session in
            std::iter::once(None).chain(self.children.iter().map(|child| Some(child.number)))
        {
            if self.below(session).is_empty() {
                continue;
            }
            text.push_str(&self.hand_offs(session));
            text.push_str(&self.starts(session));
            text.push_str(&self.cancels(session));
        }
        text.push_str(&format!(
            "\\* What follows a step of the machine's own: the hand-offs it made, at the front\n\
             \\* of those pending, and each copy restarted whose child the step cancelled.\n\
             MachineAfter(late) ==\n    \
             /\\ {HANDING}' = HandOffs(told', late) \\o {HANDING}\n    \
             /\\ Cancels\n\n"
        ));
        // Call itself leaves the machine's other variables as they are.
        let mut assigned: BTreeSet<String> =
            STARTS.iter().map(|(name, _, _)| name.to_string()).collect();
        assigned.insert(HANDING.to_string());
        text.push_str(&format!(
            "\\* The machine makes the calls its macrostep left, Appendix D's Call: each child\n\
             \\* of a state left to invoke is handed its start (S20).\n\
             {CALL_ACTION} ==\n    \
             /\\ Clear\n    \
             /\\ Call\n    \
             /\\ {HANDING}' = Starts \\o {HANDING}\n    \
             /\\ {}\n\n",
            self.unchanged(&assigned)
        ));
        let mut inside = vec![CALL_ACTION.to_string()];
        for child in self.children {
            text.push_str(&self.hand_text(child, &mut inside));
        }
        for child in self.children {
            text.push_str(&self.copy_steps(child, &mut inside));
        }
        text.push_str(&self.arrivals());
        text.push_str(&format!(
            "\\* A step inside the machine: its calls, a hand-off, or a step of a copy\n\
             \\* (docs/adr/0214, the amendment of 2026-12-09, S27).\n\
             {INSIDE} ==\n{}\n\n",
            inside
                .iter()
                .map(|action| format!("    \\/ {action}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
        text.push_str(&self.bounds_text());
        text.push_str(&self.fairness());
        let init = self
            .children
            .iter()
            .map(|child| format!("\n    /\\ C{}!Init", child.number))
            .chain(std::iter::once(format!("\n    /\\ {HANDING} = <<>>")))
            .collect();
        Composed {
            declarations,
            definitions: text,
            init,
            gate: "Clear /\\ ".to_string(),
            after_step: " /\\ MachineAfter(FALSE)".to_string(),
            after_due: " /\\ MachineAfter(TRUE)".to_string(),
            after_arrive: " /\\ (ArriveSettled => Clear) /\\ UNCHANGED cvars".to_string(),
            arrivals: self
                .given()
                .map(|(child, _)| {
                    let n = child.number;
                    format!("\n    \\/ \\E e \\in OutsideOfChild{n} : {CHILD_ARRIVE_ACTION}{n}(e)")
                })
                .collect(),
            bound_refuses: self
                .given()
                .filter(|(_, outside)| outside.most.is_some())
                .map(|(child, _)| format!("\n    \\/ BoundRefusesChild{}", child.number))
                .collect(),
        }
    }

    /// Each child the exploration gives events, with what it gives it.
    fn given(&self) -> impl Iterator<Item = (&ChildModel, &ChildOutside)> {
        self.children
            .iter()
            .filter_map(|child| child.outside.as_ref().map(|outside| (child, outside)))
    }

    /// An event's coming from outside to each child the exploration gives
    /// some (docs/adr/0261, D4): at any moment of the child's session, or,
    /// where the environment waits, once the whole family has settled, onto
    /// the child's external queue, where what its parent sends it stands too;
    /// and, where they are counted, the bound on them.
    fn arrivals(&self) -> String {
        let mut text = String::new();
        for (child, outside) in self.given() {
            let n = child.number;
            let assigned: BTreeSet<String> = self.of_copy(n).into_iter().collect();
            text.push_str(&format!(
                "\\* An event comes from outside to the child `{id}` while it runs: what a\n\
                 \\* peer sends it (docs/adr/0261, D4).\n\
                 {CHILD_ARRIVE_ACTION}{n}(e) ==\n    \
                 /\\ Running{n}\n    \
                 /\\ (ArriveSettled => Settled /\\ Clear)\n    \
                 /\\ C{n}!Arrive(e)\n    \
                 /\\ {}\n\n",
                self.unchanged(&assigned),
                id = child.invoke.id,
            ));
            if let Some(most) = outside.most {
                text.push_str(&format!(
                    "\\* Fewer than the most events have come to the child `{id}` in its session,\n\
                     \\* and whether that bound refuses it another.\n\
                     {within} == c{n}_arrived < {most}\n\n\
                     BoundRefusesChild{n} == Running{n} /\\ c{n}_phase = \"loop\" /\\ ~{within}\n\n",
                    id = child.invoke.id,
                    within = outside.within_most,
                ));
            }
        }
        text
    }

    /// The copy `child` of its document's flat module, over the variables of
    /// its own: given the events the exploration lets come to it from outside,
    /// none where it names none, its capacities as its document declares them, and every other constant as the machine's.
    fn instance(&self, child: &ChildModel) -> String {
        let n = child.number;
        let capacities = child.model.tables.capacities;
        let mut with: Vec<String> = STARTS
            .iter()
            .map(|(name, _, _)| format!("{name} <- {}", variable(Some(n), name)))
            .collect();
        let (given, outside, most, settled) = match &child.outside {
            Some(outside) => (
                format!(
                    "\\* The events that may come from outside to the child `{}`.\n\
                     OutsideOfChild{n} == {{{}}}\n\n",
                    child.invoke.id,
                    outside.values.join(", ")
                ),
                format!("OutsideOfChild{n}"),
                outside.most.unwrap_or(0),
                "ArriveSettled",
            ),
            None => (String::new(), "{}".to_string(), 0, "FALSE"),
        };
        with.extend([
            format!("Outside <- {outside}"),
            format!("MaxOutside <- {most}"),
            format!("ArriveSettled <- {settled}"),
            format!("{QUEUE_CAPACITY} <- {}", capacities.events.slots),
            format!("{DELAYED_CAPACITY} <- {}", capacities.delayed.slots),
        ]);
        format!(
            "{given}\\* The child of the <invoke> `{}` of state `{}`.\n\
             C{n} == INSTANCE {} WITH\n    {}\n\n",
            child.invoke.id,
            child.invoke.state,
            child.model.flat_module(),
            with.join(",\n    ")
        )
    }

    /// Whether each child runs, as its parent holds it, under each ancestor
    /// that runs; whether it works; and `RunningOf`, by its number.
    fn running(&self) -> String {
        let mut text = String::from(
            "\\* Whether each child runs: started, and its session not ended nor cancelled\n\
             \\* (S22); and whether it works: it runs and is not settled (S23).\n",
        );
        for child in self.children {
            let n = child.number;
            let field = format!(
                "{}.{}",
                variable(child.parent, "datamodel"),
                child.invoke.field
            );
            let running = match child.parent {
                None => field,
                Some(parent) => format!("Running{parent} /\\ {field}"),
            };
            text.push_str(&format!(
                "Running{n} == {running}\n\nWorks{n} == Running{n} /\\ ~C{n}!Settled\n\n"
            ));
        }
        let arms: Vec<String> = self
            .children
            .iter()
            .map(|child| format!("rn_k = {0} -> Running{0}", child.number))
            .collect();
        text.push_str(&format!(
            "RunningOf(rn_k) == CASE {}\n\n",
            arms.join("\n                   [] ")
        ));
        text
    }

    /// For the machine and each copy with children: whether no session below
    /// it works and no hand-off of it or below it waits (S23).
    fn clear_text(&self) -> String {
        let mut text = String::from(
            "\\* No session below works and no hand-off of it or below it waits (S23).\n",
        );
        for session in
            std::iter::once(None).chain(self.children.iter().map(|child| Some(child.number)))
        {
            let below = self.descendants(session);
            if below.is_empty() {
                continue;
            }
            let works: Vec<String> = below.iter().map(|n| format!("Works{n}")).collect();
            let numbers: Vec<String> = below.iter().map(usize::to_string).collect();
            text.push_str(&format!(
                "{0} == ~({1}) /\\ \\A cl_i \\in DOMAIN {HANDING} : {HANDING}[cl_i].to \\notin {{{2}}}\n\n",
                name_of("Clear", session),
                works.join(" \\/ "),
                numbers.join(", ")
            ));
        }
        text
    }

    /// The hand-offs a step of `session` makes, from what it tells `t`:
    /// each send to a child of it, in the order made, `late` where it came
    /// due.
    fn hand_offs(&self, session: Option<usize>) -> String {
        let below = self.below(session);
        let targets: Vec<String> = below
            .iter()
            .map(|child| tla_string(&format!("#_{}", child.invoke.id)))
            .collect();
        let arms: Vec<String> = below
            .iter()
            .zip(&targets)
            .map(|(child, target)| format!("ho_to = {target} -> {}", child.number))
            .collect();
        let send = tla_string(SEND_TAG);
        let to_child = name_of("ToChild", session);
        let child_of = name_of("ChildOf", session);
        format!(
            "\\* Whether the output `ho_c` is a send to a child, and which.\n\
             {to_child}(ho_c) == VariantTag(ho_c) = {send} /\\ VariantGetUnsafe({send}, ho_c).to \\in {{{}}}\n\n\
             {child_of}(ho_to) == CASE {}\n\n\
             \\* The hand-offs the step that tells `t` makes, in the order it made them.\n\
             {}(t, late) ==\n    \
             LET ho_sent == SelectSeq(t.called, {to_child})\n    \
             IN  [ho_k \\in 1..Len(ho_sent) |->\n            \
             [to |-> {child_of}(VariantGetUnsafe({send}, ho_sent[ho_k]).to), start |-> FALSE,\n             \
             delayed |-> late, event |-> <<VariantGetUnsafe({send}, ho_sent[ho_k]).event>>]]\n\n",
            targets.join(", "),
            arms.join("\n                       [] "),
            name_of("HandOffs", session)
        )
    }

    /// The starts the calls of `session` hand its children: each child of a
    /// state left to invoke, in document order (S20).
    fn starts(&self, session: Option<usize>) -> String {
        let invoking = variable(session, "invoking");
        let parts: Vec<String> = self
            .below(session)
            .iter()
            .map(|child| {
                format!(
                    "(IF {} \\in {invoking} THEN <<Started({})>> ELSE <<>>)",
                    tla_string(&child.invoke.state),
                    child.number
                )
            })
            .collect();
        format!(
            "{} ==\n    {}\n\n",
            name_of("Starts", session),
            parts.join(" \\o\n    ")
        )
    }

    /// Each copy below `session` whose child a step of it cancelled,
    /// restarted; every other as it was (S24).
    fn cancels(&self, session: Option<usize>) -> String {
        let conjuncts: Vec<String> = self
            .descendants(session)
            .into_iter()
            .map(|n| {
                format!(
                    "    /\\ IF Running{n} /\\ ~Running{n}' THEN Restart{n}\n       \
                     ELSE UNCHANGED <<{}>>",
                    wrapped(&self.of_copy(n), "                       ")
                )
            })
            .collect();
        format!(
            "{} ==\n{}\n\n",
            name_of("Cancels", session),
            conjuncts.join("\n")
        )
    }

    /// The copy `number` back where it starts, as its Init starts it.
    fn restart(&self, number: usize) -> String {
        let conjuncts: Vec<String> = STARTS
            .iter()
            .map(|(name, relation, value)| {
                format!(
                    "    /\\ {}' {relation} {}",
                    variable(Some(number), name),
                    value.replace("{q}", &format!("C{number}!"))
                )
            })
            .collect();
        format!("Restart{number} ==\n{}\n\n", conjuncts.join("\n"))
    }

    /// The hand-offs to `child`: its start, an event while it runs, and a
    /// delayed send that came due after it ended, which raises what its
    /// parent raises for an invocation that is not running (S23, S25).
    fn hand_text(&self, child: &ChildModel, inside: &mut Vec<String>) -> String {
        let n = child.number;
        let parent = child.parent;
        let head = format!("{HANDING}[1]");
        // No session below the maker works, the child among them.
        let maker_clear = format!("    /\\ ~({})\n", self.works_below(parent));
        let guard = format!(
            "    /\\ {HANDING} # <<>>\n    /\\ {head}.to = {n}\n{maker_clear}    /\\ {HANDING}' = Tail({HANDING})\n"
        );
        let datamodel = variable(parent, "datamodel");
        let mut started: BTreeSet<String> = self.of_copy(n).into_iter().collect();
        started.insert(HANDING.to_string());
        started.insert(datamodel.clone());
        let queue = variable(Some(n), "externalQueue");
        let handed: BTreeSet<String> = [HANDING.to_string(), queue.clone()].into_iter().collect();
        let internal = variable(parent, "internalQueue");
        let late: BTreeSet<String> = [HANDING.to_string(), internal.clone()]
            .into_iter()
            .collect();
        let names = [
            format!("{HAND_ACTION}{n}Start"),
            format!("{HAND_ACTION}{n}Event"),
            format!("{HAND_ACTION}{n}Late"),
        ];
        inside.extend(names.iter().cloned());
        format!(
            "\\* The child `{id}` is handed its start, which sets its parent's field (S22).\n\
             {start} ==\n{guard}    /\\ {head}.start\n    /\\ Restart{n}\n    \
             /\\ {datamodel}' = [{datamodel} EXCEPT !.{field} = TRUE]\n    /\\ {}\n\n\
             \\* The child `{id}` is handed an event while it runs.\n\
             {event} ==\n{guard}    /\\ ~{head}.start\n    /\\ Running{n}\n    \
             /\\ {queue}' = C{n}!QueueCat({queue}, {head}.event)\n    /\\ {}\n\n\
             \\* A delayed send to the child `{id}` came due after it ended: what its parent\n\
             \\* raises for an invocation that is not running (S25).\n\
             {late_name} ==\n{guard}    /\\ ~{head}.start\n    /\\ ~Running{n}\n    \
             /\\ {head}.delayed\n    /\\ {internal}' = {held_by}QueueCat({internal}, {unreached})\n    /\\ {}\n\n",
            self.unchanged(&started),
            self.unchanged(&handed),
            self.unchanged(&late),
            id = child.invoke.id,
            start = names[0],
            event = names[1],
            late_name = names[2],
            field = child.invoke.field,
            unreached = child.invoke.unreached,
            held_by = qualifier(parent),
        )
    }

    /// Whether a session below `session` works.
    fn works_below(&self, session: Option<usize>) -> String {
        let works: Vec<String> = self
            .descendants(session)
            .iter()
            .map(|n| format!("Works{n}"))
            .collect();
        works.join(" \\/ ")
    }

    /// The steps of the copy `child`: its interpreter's, its calls where it
    /// has children, and its delayed sends coming due (S23, S24).
    fn copy_steps(&self, child: &ChildModel, inside: &mut Vec<String>) -> String {
        let n = child.number;
        let parent = child.parent;
        let has_children = !self.below(Some(n)).is_empty();
        let gate = if has_children {
            format!("Running{n} /\\ {}", name_of("Clear", Some(n)))
        } else {
            format!("Running{n}")
        };
        let up = if child
            .model
            .tables
            .sends
            .iter()
            .any(|sent| sent.via.is_empty() && sent.to == PARENT_TARGET)
        {
            let send = tla_string(SEND_TAG);
            let parent_target = tla_string(PARENT_TARGET);
            format!(
                "\\* What a step of the child `{id}` that tells `t` sends its parent, in order.\n\
                 Up{n}(t) ==\n    \
                 LET up_goes(up_c) ==\n            \
                 /\\ VariantTag(up_c) = {send}\n            \
                 /\\ VariantGetUnsafe({send}, up_c).to = {parent_target}\n        \
                 up_sent == SelectSeq(t.called, up_goes)\n    \
                 IN  [up_k \\in 1..Len(up_sent) |-> VariantGetUnsafe({send}, up_sent[up_k]).event]\n\n",
                id = child.invoke.id
            )
        } else {
            String::new()
        };
        let sent_up = if up.is_empty() {
            String::new()
        } else {
            format!("Up{n}(c{n}_told') \\o ")
        };
        let queue = variable(parent, "externalQueue");
        let datamodel = variable(parent, "datamodel");
        let mut assigned: BTreeSet<String> = self.of_copy(n).into_iter().collect();
        assigned.insert(queue.clone());
        assigned.insert(datamodel.clone());
        let after = if has_children {
            assigned.insert(HANDING.to_string());
            assigned.extend(
                self.descendants(Some(n))
                    .into_iter()
                    .flat_map(|d| self.of_copy(d)),
            );
            format!(
                "\n    /\\ {HANDING}' = HandOffs{n}(c{n}_told', late) \\o {HANDING}\n    /\\ Cancels{n}"
            )
        } else {
            String::new()
        };
        let mut text = up;
        text.push_str(&format!(
            "\\* What follows a step of the child `{id}`: what it sent its parent onto the\n\
             \\* parent's external queue, and done.invoke.{id} after it where its session ended,\n\
             \\* which clears the parent's field (S24); then the hand-offs it made.\n\
             Answered{n}(late) ==\n    \
             /\\ {queue}' = {held_by}QueueCat({queue}, {sent_up}(IF c{n}_phase' = \"end\" THEN <<{done}>> ELSE <<>>))\n    \
             /\\ {datamodel}' = IF c{n}_phase' = \"end\" THEN [{datamodel} EXCEPT !.{field} = FALSE]\n                  \
             ELSE {datamodel}\n    \
             /\\ {}{after}\n\n",
            self.unchanged(&assigned),
            id = child.invoke.id,
            done = child.invoke.done,
            field = child.invoke.field,
            held_by = qualifier(parent),
        ));
        let steps = ["Start", "Macrostep", "External", "Stop"];
        for step in steps {
            text.push_str(&format!(
                "{CHILD_ACTION}{n}{step} == {gate} /\\ C{n}!{step} /\\ Answered{n}(FALSE)\n\n"
            ));
        }
        let names: Vec<String> = steps
            .iter()
            .map(|step| format!("{CHILD_ACTION}{n}{step}"))
            .collect();
        text.push_str(&format!(
            "\\* A step of the child `{}`'s interpreter.\n{CHILD_ACTION}{n} ==\n{}\n\n",
            child.invoke.id,
            names
                .iter()
                .map(|name| format!("    \\/ {name}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
        inside.push(format!("{CHILD_ACTION}{n}"));
        if has_children {
            let mut called: BTreeSet<String> = self.of_copy(n).into_iter().collect();
            called.insert(HANDING.to_string());
            text.push_str(&format!(
                "{CHILD_ACTION}{n}Call ==\n    /\\ {gate}\n    /\\ C{n}!Call\n    \
                 /\\ {HANDING}' = Starts{n} \\o {HANDING}\n    /\\ {}\n\n",
                self.unchanged(&called)
            ));
            inside.push(format!("{CHILD_ACTION}{n}Call"));
        }
        if child.model.tables.delays {
            let slots = child.model.tables.capacities.delayed.slots;
            text.push_str(&format!(
                "\\* A delayed send of the child `{}` comes due.\n\
                 {CHILD_DUE_ACTION}{n}(i) == {gate} /\\ C{n}!Due(i) /\\ Answered{n}(TRUE)\n\n\
                 {CHILD_DUE_ACTION}Any{n} == \\E i \\in 1..{slots} : {CHILD_DUE_ACTION}{n}(i)\n\n",
                child.invoke.id
            ));
            text.push_str(&owed_of(child).0);
            inside.push(format!("{CHILD_DUE_ACTION}Any{n}"));
        }
        text
    }

    /// What the search may reach with children: a step of a copy withheld
    /// at TLC's integers, a hand-off withheld (S25), and a copy's queue
    /// given more events than its slots.
    fn bounds_text(&self) -> String {
        let cuts: Vec<String> = std::iter::once("CutHere".to_string())
            .chain(
                self.children
                    .iter()
                    .map(|child| format!("(Running{0} /\\ C{0}!CutHere)", child.number)),
            )
            .collect();
        let overflow: Vec<String> = self
            .children
            .iter()
            .map(|child| format!("C{}!NoOverflow", child.number))
            .collect();
        format!(
            "\\* A step of the machine or of a copy that runs is withheld at TLC's integers.\n\
             AnyCut == {}\n\n\
             \\* No hand-off is withheld: one with no delay whose child ended before it was\n\
             \\* made, by a hand-off of the same step (S25).\n\
             {WITHIN_HAND_OFFS} ==\n    \
             {HANDING} = <<>> \\/ {HANDING}[1].start \\/ {HANDING}[1].delayed \\/ RunningOf({HANDING}[1].to)\n\n\
             \\* No queue of a copy was given more events than its slots hold.\n\
             {COPIES_NO_OVERFLOW} == {}\n\n",
            cuts.join(" \\/ "),
            overflow.join(" /\\ ")
        )
    }

    /// The fairness of the steps inside the machine (S26): the calls and
    /// each hand-off weakly fair, each copy's interpreter not starved where
    /// it may step, its calls weakly fair, and each delayed send of it
    /// coming due as the machine's do.
    fn fairness(&self) -> String {
        let mut fair = vec![format!("WF_pvars({CALL_ACTION})")];
        for child in self.children {
            let n = child.number;
            for kind in ["Start", "Event", "Late"] {
                fair.push(format!("WF_pvars({HAND_ACTION}{n}{kind})"));
            }
            let has_children = !self.below(Some(n)).is_empty();
            let may = if has_children {
                format!(
                    "Running{n} /\\ {} /\\ C{n}!StepEnabled",
                    name_of("Clear", Some(n))
                )
            } else {
                format!("Running{n} /\\ C{n}!StepEnabled")
            };
            fair.push(format!(
                "([]<>(~({may})) \\/ []<><<{CHILD_ACTION}{n}>>_pvars)"
            ));
            if has_children {
                fair.push(format!("WF_pvars({CHILD_ACTION}{n}Call)"));
            }
            if child.model.tables.delays {
                fair.extend(owed_of(child).1);
            }
        }
        format!(
            "\\* The steps inside the machine are owed their turns (S26).\n\
             {CHILDREN_FAIR} ==\n{}\n\n\
             \\* The machine's step is owed where it is enabled and nothing below it works or\n\
             \\* waits for a hand-off (S26).\n\
             {STEP_ENABLED} == StepEnabled /\\ Clear\n\n",
            fair.iter()
                .map(|condition| format!("    /\\ {condition}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    }
}

/// The delayed sends pending of the copy `child`, owed their coming due as
/// the machine's are (docs/adr/0115, the amendments of 2026-12-11 and
/// 2026-12-14): the definitions of the first send pending of each kind, and
/// the strong fairness to the coming due of each, one conjunct by kind and
/// none by send ([`Pending`]).
fn owed_of(child: &ChildModel) -> (String, Vec<String>) {
    let n = child.number.to_string();
    let module = format!("C{n}!");
    let variable = format!("c{n}_delayed");
    let places = child.model.tables.capacities.delayed.slots.to_string();
    let due = format!("{CHILD_DUE_ACTION}{n}");
    let pending = Pending {
        prefix: CHILD_ACTION,
        suffix: &n,
        module: &module,
        variable: &variable,
        places: &places,
        due: &due,
    };
    pending.written(&pending.by_queue())
}

/// What names an operator of the flat module of `session`: nothing for the
/// machine's, which the properties module extends, and the copy's instance
/// for a child's. A queue is a record of as many slots as its module holds,
/// so only its own module's `QueueCat` adds to it.
fn qualifier(session: Option<usize>) -> String {
    match session {
        None => String::new(),
        Some(number) => format!("C{number}!"),
    }
}

/// The name of the operator `base` of `session`: the machine's bare, each
/// copy's with its number.
fn name_of(base: &str, session: Option<usize>) -> String {
    match session {
        None => base.to_string(),
        Some(number) => format!("{base}{number}"),
    }
}

/// `names` joined by commas, a new line after each that would pass a
/// hundred columns, indented by `indent`.
fn wrapped(names: &[String], indent: &str) -> String {
    let mut text = String::new();
    let mut line = 0usize;
    for (at, name) in names.iter().enumerate() {
        if at > 0 {
            text.push(',');
            if line + name.len() + 2 > 100 {
                text.push('\n');
                text.push_str(indent);
                line = indent.len();
            } else {
                text.push(' ');
                line += 2;
            }
        }
        text.push_str(name);
        line += name.len();
    }
    text
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// An exploration that names nothing of any child.
    const GIVEN_NOTHING: ToChildren<'static> = ToChildren {
        manifest: "",
        children: &[],
    };

    /// `text` parsed and analysed, read from `path`.
    fn read_text(text: &str, path: &str) -> Read<SCXMLModel> {
        let mut model = crate::parser::SCXMLParser::new()
            .parse_string(text, path)
            .expect("the statechart parses");
        crate::analyzer::analyze(&mut model, "");
        Read {
            path: PathBuf::from(path),
            text: text.to_string(),
            model,
        }
    }

    /// A document whose one state invokes each of `invokes`, by its id and
    /// the document its `src` names.
    fn invoker(invokes: &[(&str, &str)]) -> String {
        let written: String = invokes
            .iter()
            .map(|(id, src)| format!(r#"<invoke id="{id}" type="scxml" src="{src}"/>"#))
            .collect();
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null"
                initial="s"><state id="s">{written}</state></scxml>"#
        )
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S20: the children are read
    /// in pre-order over the tree of invocations, each beside the document
    /// that invokes it, and a document on the path from the machine to an
    /// `<invoke>` of it is not read again but held with no document. Turns red
    /// if the order is not pre-order, a parent is misnumbered, a child is
    /// read beside another document than its invoker, or the machine is read
    /// again where its child invokes it.
    #[test]
    fn the_children_are_read_in_pre_order_and_a_document_on_the_path_is_not_read_again() {
        let documents: BTreeMap<PathBuf, String> = [
            (
                "dir/b.scxml",
                invoker(&[("again", "a.scxml"), ("d", "d.scxml")]),
            ),
            ("dir/c.scxml", invoker(&[])),
            ("dir/d.scxml", invoker(&[])),
        ]
        .into_iter()
        .map(|(path, text)| (PathBuf::from(path), text))
        .collect();
        let machine = read_text(
            &invoker(&[("b", "b.scxml"), ("c", "c.scxml")]),
            "dir/a.scxml",
        );
        let mut asked = Vec::new();
        let mut children = Vec::new();
        let mut path = vec![normal(&machine.path)];
        read_below(
            (&machine.path, &machine.model),
            None,
            &mut path,
            &mut |file: &Path| {
                asked.push(file.to_path_buf());
                Ok(read_text(&documents[file], &file.display().to_string()))
            },
            &mut children,
        )
        .expect("the children are read");
        let found: Vec<(&str, Option<usize>, PathBuf, bool)> = children
            .iter()
            .map(|child| {
                (
                    child.id.as_str(),
                    child.parent,
                    child.path.clone(),
                    child.document.is_some(),
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                ("b", None, PathBuf::from("dir/b.scxml"), true),
                ("again", Some(0), PathBuf::from("dir/a.scxml"), false),
                ("d", Some(0), PathBuf::from("dir/d.scxml"), true),
                ("c", None, PathBuf::from("dir/c.scxml"), true),
            ]
        );
        assert_eq!(
            asked,
            ["dir/b.scxml", "dir/d.scxml", "dir/c.scxml"]
                .map(PathBuf::from)
                .to_vec()
        );
    }

    /// A machine whose state `busy` invokes the child `kid` and sends it
    /// `pong`.
    const MACHINE: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="idle">
        <state id="idle">
            <transition event="go" target="busy"/>
        </state>
        <state id="busy">
            <invoke id="kid" type="scxml" src="kid.scxml"/>
            <transition event="ping">
                <send target="#_kid" event="pong"/>
            </transition>
            <transition event="tick"/>
            <transition event="done.invoke.kid" target="idle"/>
        </state>
    </scxml>"##;

    /// A child that tells its parent `tick` as it starts, sends `#_peer`
    /// `lost` where `lost` is written, and takes `pong`.
    fn kid(lost: bool) -> String {
        let peer = if lost {
            r##"<send target="#_peer" event="lost"/>"##
        } else {
            ""
        };
        format!(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                version="1.0" datamodel="sce-static" initial="run">
            <state id="run">
                <onentry><send target="#_parent" event="tick"/>{peer}</onentry>
                <transition event="pong" target="over"/>
            </state>
            <final id="over"/>
        </scxml>"##
        )
    }

    /// A child that starts the grandchild `grand` and takes `pong`.
    const NESTING: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="run">
        <state id="run">
            <invoke id="grand" type="scxml" src="grand.scxml"/>
            <transition event="pong"/>
        </state>
    </scxml>"##;

    /// A grandchild that ends as it starts.
    const GRAND: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml"
            version="1.0" datamodel="sce-static" initial="over">
        <final id="over"/>
    </scxml>"##;

    /// [`MACHINE`]'s model, the module `m`, composing its children.
    fn machine() -> DocumentModel {
        let read = read_text(MACHINE, "m.scxml");
        document_model::write_with_facts(
            &read.model,
            "m.scxml",
            document_model::Options {
                module: Some("m"),
                wired: &["tick".to_string()],
                children: true,
                ..document_model::Options::default()
            },
        )
        .expect("the machine's model")
        .0
    }

    /// The child `id` of `parent`, read from `text` at `path`.
    fn child(id: &str, parent: Option<usize>, text: &str, path: &str) -> ReadChild {
        ReadChild {
            id: id.to_string(),
            parent,
            path: PathBuf::from(path),
            document: Some(read_text(text, path)),
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S20: a document that
    /// invokes itself, at any depth, has no finite family and is refused by
    /// name, and no copy is written of it. Turns red if a copy is written or
    /// the refusal does not name the `<invoke>`.
    #[test]
    fn a_document_that_invokes_itself_is_refused_by_name() {
        let read = [ReadChild {
            id: "kid".to_string(),
            parent: None,
            path: PathBuf::from("m.scxml"),
            document: None,
        }];
        let mut refusals = Vec::new();
        let written = write(
            &machine(),
            &read,
            false,
            None,
            true,
            GIVEN_NOTHING,
            &mut refusals,
        )
        .expect("written");
        assert!(written.is_empty(), "{written:?}");
        assert!(
            refusals
                .iter()
                .any(|refusal| refusal.contains("the <invoke> `kid`")
                    && refusal.contains("a document that invokes itself")),
            "{refusals:#?}"
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S20 and S21: a child is a
    /// copy of its document's model, named after the machine's module and
    /// its number, which takes the events its parent sends it; what it sends
    /// `#_parent` by name is its parent's, and a send out of its session to
    /// none of its children nor its parent is refused by name. Turns red if
    /// the copy is misnamed or misnumbered, the event the parent sends it is
    /// not among its names, a send to `#_parent` is refused, or the send to
    /// `#_peer` is not.
    #[test]
    fn a_child_is_a_copy_of_its_document_and_a_send_out_of_its_family_is_refused() {
        let read = [child("kid", None, &kid(true), "kid.scxml")];
        assert_eq!(sent_up(&read, None), ["tick"]);
        assert!(sent_up(&read, Some(0)).is_empty());
        let mut refusals = Vec::new();
        let written = write(
            &machine(),
            &read,
            false,
            None,
            true,
            GIVEN_NOTHING,
            &mut refusals,
        )
        .expect("written");
        assert_eq!(written.len(), 1, "{refusals:#?}");
        let copy = &written[0];
        assert_eq!(
            (
                copy.number,
                copy.parent,
                copy.invoke.id.as_str(),
                copy.model.module.as_str()
            ),
            (1, None, "kid", "mChild1")
        );
        assert!(
            copy.model.tables.events.iter().any(|event| event == "pong"),
            "{:?}",
            copy.model.tables.events
        );
        assert!(
            refusals
                .iter()
                .any(|refusal| refusal.contains("sends to `#_peer`")),
            "{refusals:#?}"
        );
        assert!(
            !refusals.iter().any(|refusal| refusal.contains("#_parent")),
            "{refusals:#?}"
        );
    }

    /// docs/adr/0261, D3: a child's send to a peer is an output of its copy
    /// where the machine is judged alone, and each event the child takes that
    /// its parent sends it none of is named, a peer being able to send it. In
    /// a product it is refused by name, and a child with no peer names
    /// nothing. Turns red if the send is refused alone or held in a product,
    /// the event its parent sends is named, or the other is not.
    #[test]
    fn a_child_that_sends_to_a_peer_is_open_alone_and_refused_in_a_product() {
        let text = kid(true).replace("#_peer", "#shop").replace(
            r#"<transition event="pong""#,
            r#"<transition event="stock"/><transition event="pong""#,
        );
        let peered = [child("kid", None, &text, "kid.scxml")];
        let mut refusals = Vec::new();
        let written = write(
            &machine(),
            &peered,
            false,
            None,
            true,
            GIVEN_NOTHING,
            &mut refusals,
        )
        .expect("written");
        assert!(refusals.is_empty(), "{refusals:#?}");
        assert_eq!(written[0].ungiven, ["stock"]);
        assert_eq!(invoke_path(&written, &written[0]), "kid");
        assert!(
            written[0].beside_peers("m")[0].contains("sends to `#shop`"),
            "{:?}",
            written[0].beside_peers("m")
        );
        write(
            &machine(),
            &peered,
            false,
            None,
            false,
            GIVEN_NOTHING,
            &mut refusals,
        )
        .expect("written");
        assert!(
            refusals.len() == 1 && refusals[0].contains("sends to `#shop`, out of its session"),
            "{refusals:#?}"
        );
        refusals.clear();
        let alone = [child("kid", None, &kid(false), "kid.scxml")];
        let written = write(
            &machine(),
            &alone,
            false,
            None,
            true,
            GIVEN_NOTHING,
            &mut refusals,
        )
        .expect("written");
        assert!(written[0].ungiven.is_empty(), "{:?}", written[0].ungiven);
        assert!(written[0].beside_peers("m").is_empty());
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S20 to S26: the
    /// composition of one child holds a copy of its flat module over
    /// variables of its own, given nothing from outside; the child runs while
    /// its parent's field says so; its start sets the field, an event sent it
    /// joins its own external queue by its own module's `QueueCat`; what it
    /// sends `#_parent` and its end join the machine's external queue; the
    /// machine waits while it works; and the steps inside the machine are
    /// one action. Turns red if any of those lines is written otherwise.
    #[test]
    fn a_child_is_composed_as_a_copy_the_machine_waits_for() {
        let mut refusals = Vec::new();
        let written = write(
            &machine(),
            &[child("kid", None, &kid(false), "kid.scxml")],
            false,
            None,
            true,
            GIVEN_NOTHING,
            &mut refusals,
        )
        .expect("written");
        assert!(refusals.is_empty(), "{refusals:#?}");
        let composed = composed(&written, &["taking".to_string(), "obs".to_string()]);
        assert!(
            composed
                .declarations
                .contains("VARIABLES handing, c1_active, c1_recorded, c1_datamodel,"),
            "{}",
            composed.declarations
        );
        assert!(
            composed
                .declarations
                .contains("cvars == <<handing, c1_active,"),
            "{}",
            composed.declarations
        );
        let text = &composed.definitions;
        for expected in [
            "C1 == INSTANCE mChild1Flat WITH\n    active <- c1_active,",
            "Outside <- {},\n    MaxOutside <- 0,\n    ArriveSettled <- FALSE,",
            "Running1 == datamodel._x_invoked_1\n",
            "Works1 == Running1 /\\ ~C1!Settled\n",
            "Clear == ~(Works1) /\\ \\A cl_i \\in DOMAIN handing : handing[cl_i].to \\notin {1}\n",
            "Restart1 ==\n    /\\ c1_active' = C1!Unstarted.conf\n",
            "/\\ c1_datamodel' \\in C1!DocSample(TRUE, C1!Unstarted.data)\n",
            "/\\ datamodel' = [datamodel EXCEPT !._x_invoked_1 = TRUE]\n",
            "/\\ c1_externalQueue' = C1!QueueCat(c1_externalQueue, handing[1].event)\n",
            "/\\ internalQueue' = QueueCat(internalQueue, ",
            "Up1(t) ==",
            "/\\ externalQueue' = QueueCat(externalQueue, Up1(c1_told') \\o (IF c1_phase' = \"end\" THEN <<",
            "/\\ datamodel' = IF c1_phase' = \"end\" THEN [datamodel EXCEPT !._x_invoked_1 = FALSE]\n",
            "PChild1Start == Running1 /\\ C1!Start /\\ Answered1(FALSE)\n",
            "PChild1Macrostep == Running1 /\\ C1!Macrostep /\\ Answered1(FALSE)\n",
            "PCall ==\n    /\\ Clear\n    /\\ Call\n    /\\ handing' = Starts \\o handing\n",
            "Starts ==\n    (IF \"busy\" \\in invoking THEN <<Started(1)>> ELSE <<>>)\n",
            "/\\ handing' = HandOffs(told', late) \\o handing\n    /\\ Cancels\n",
            "/\\ IF Running1 /\\ ~Running1' THEN Restart1\n",
            "PInside ==\n    \\/ PCall\n    \\/ PHand1Start\n    \\/ PHand1Event\n    \\/ PHand1Late\n    \\/ PChild1\n\n",
            "AnyCut == CutHere \\/ (Running1 /\\ C1!CutHere)\n",
            "CopiesNoOverflow == C1!NoOverflow\n",
            "PStepEnabled == StepEnabled /\\ Clear\n",
            "WF_pvars(PHand1Event)",
            "([]<>(~(Running1 /\\ C1!StepEnabled)) \\/ []<><<PChild1>>_pvars)",
            "LET up_goes(up_c) ==\n            /\\ VariantTag(up_c) = \"Send\"\n            /\\ \
             VariantGetUnsafe(\"Send\", up_c).to = \"#_parent\"\n        up_sent == \
             SelectSeq(t.called, up_goes)\n    IN ",
            "LET ho_sent == SelectSeq(t.called, ToChild)\n    IN ",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // An operator given to another is a definition of a name of its own
        // (docs/adr/0115, D15, "Labelled by the alias").
        assert!(!text.contains("LAMBDA"), "{text}");
        assert_eq!(composed.init, "\n    /\\ C1!Init\n    /\\ handing = <<>>");
        assert_eq!(composed.gate, "Clear /\\ ");
        assert_eq!(composed.after_step, " /\\ MachineAfter(FALSE)");
        assert_eq!(composed.after_due, " /\\ MachineAfter(TRUE)");
    }

    /// docs/adr/0214, D2 and the amendment of 2026-12-09, S21: what a child
    /// sends `#_parent` by a `targetexpr` is its parent's, as what it sends by
    /// the target written is: each target it declares is the one it would
    /// write, so another out of its family is refused by name, and so is an
    /// event whose name it computes. Turns red if the parent's table of names
    /// lacks the event of a declared target, the copy is refused for it, or
    /// either refusal is lost.
    #[test]
    fn a_child_sends_its_parent_by_a_target_it_declares() {
        let sending = |sends: &str| {
            let text = kid(false).replace(
                r##"<send target="#_parent" event="tick"/>"##,
                &format!("<send {sends}/>"),
            );
            assert!(text.contains(sends), "{text}");
            let read = [child("kid", None, &text, "kid.scxml")];
            let mut refusals = Vec::new();
            let written = write(
                &machine(),
                &read,
                false,
                None,
                true,
                GIVEN_NOTHING,
                &mut refusals,
            )
            .expect("written");
            (sent_up(&read, None), written, refusals)
        };
        let (up, written, refusals) =
            sending(r##"targetexpr="'#_parent'" sce:targets="#_parent" event="tick""##);
        assert!(refusals.is_empty(), "{refusals:#?}");
        assert_eq!(up, ["tick"]);
        assert!(composed(&written, &[]).definitions.contains("Up1(t) =="));

        let (up, _, refusals) =
            sending(r##"targetexpr="'#_parent'" sce:targets="#_parent #_peer" event="tick""##);
        assert_eq!(up, ["tick"]);
        assert!(
            refusals.len() == 1 && refusals[0].contains("sends to `#_peer`, out of its session"),
            "{refusals:#?}"
        );

        let (up, _, refusals) = sending(r##"target="#_parent" eventexpr="'tick'""##);
        assert!(up.is_empty(), "{up:?}");
        assert!(
            refusals.len() == 1 && refusals[0].contains("`tick` by a name it computes"),
            "{refusals:#?}"
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S20 and S23: a child's
    /// child is a copy below it, running only while its parent runs, whose
    /// start the child's calls hand it, and a session's step waits on every
    /// session below it. Turns red if the grandchild runs apart from its
    /// parent, its start is not made by the child's calls, the child steps
    /// while the grandchild works, or the machine steps while either works.
    #[test]
    fn a_childs_child_is_a_copy_below_it() {
        let read = [
            child("kid", None, NESTING, "kid.scxml"),
            child("grand", Some(0), GRAND, "grand.scxml"),
        ];
        let mut refusals = Vec::new();
        let written = write(
            &machine(),
            &read,
            false,
            None,
            true,
            GIVEN_NOTHING,
            &mut refusals,
        )
        .expect("written");
        assert!(refusals.is_empty(), "{refusals:#?}");
        assert_eq!(
            written
                .iter()
                .map(|copy| (copy.number, copy.parent))
                .collect::<Vec<_>>(),
            [(1, None), (2, Some(1))]
        );
        let text = composed(&written, &["taking".to_string()]).definitions;
        for expected in [
            "C2 == INSTANCE mChild2Flat WITH",
            "Running2 == Running1 /\\ c1_datamodel._x_invoked_1\n",
            "Clear == ~(Works1 \\/ Works2) /\\ \\A cl_i \\in DOMAIN handing : handing[cl_i].to \\notin {1, 2}\n",
            "Clear1 == ~(Works2) /\\ \\A cl_i \\in DOMAIN handing : handing[cl_i].to \\notin {2}\n",
            "Starts1 ==\n    (IF \"run\" \\in c1_invoking THEN <<Started(2)>> ELSE <<>>)\n",
            "PChild1Start == Running1 /\\ Clear1 /\\ C1!Start /\\ Answered1(FALSE)\n",
            "PChild1Call ==\n    /\\ Running1 /\\ Clear1\n    /\\ C1!Call\n    /\\ handing' = Starts1 \\o handing\n",
            "/\\ handing' = HandOffs1(c1_told', late) \\o handing\n    /\\ Cancels1",
            "PHand2Start ==\n    /\\ handing # <<>>\n    /\\ handing[1].to = 2\n    /\\ ~(Works2)\n",
            "/\\ c1_datamodel' = [c1_datamodel EXCEPT !._x_invoked_1 = TRUE]\n",
            "PHand1Start ==\n    /\\ handing # <<>>\n    /\\ handing[1].to = 1\n    /\\ ~(Works1 \\/ Works2)\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0115, the amendments of 2026-12-11 and 2026-12-14: a copy's
    /// delayed sends are owed their coming due as the machine's are, the
    /// environment strongly fair to the first send pending of each kind of
    /// the copy's, one conjunct by kind and none by mark. Turns red if
    /// `ChildrenFair` owes a copy's sends by their marks, leaves a kind of
    /// them out, or reads another copy's sends or the machine's.
    #[test]
    fn a_childs_delayed_sends_are_owed_by_the_first_of_each_kind() {
        let ticking = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                version="1.0" datamodel="sce-static" initial="run">
            <state id="run">
                <onentry><send event="tock" delay="1s"/></onentry>
                <transition event="tock" target="over"/>
            </state>
            <final id="over"/>
        </scxml>"##;
        let mut refusals = Vec::new();
        let written = write(
            &machine(),
            &[child("kid", None, ticking, "kid.scxml")],
            false,
            None,
            true,
            GIVEN_NOTHING,
            &mut refusals,
        )
        .expect("written");
        assert!(refusals.is_empty(), "{refusals:#?}");
        assert!(written[0].model.tables.delays);
        let slots = written[0].model.tables.capacities.delayed.slots;
        let text = composed(&written, &["taking".to_string()]).definitions;
        let owed = |first: &str| {
            format!(
                "    /\\ ([]<><<PChildMarkAt1({first})' # PChildMarkAt1({first})>>_pvars \\/ \
                 <>[](~ENABLED <<PChildDueAt1({first})>>_pvars))\n"
            )
        };
        for expected in [
            "PChildMarkAt1(fp_i) == IF fp_i = 0 THEN 0 ELSE C1!DelayedAt(c1_delayed, fp_i).mark\n"
                .to_string(),
            "PChildDueAt1(fp_i) == fp_i # 0 /\\ PChildDue1(fp_i)\n".to_string(),
            format!(
                "PChildFirstInternal1 ==\n    LET fp_at == {{fp_i \\in 1..{slots} : \
                 fp_i <= c1_delayed.len /\\ C1!DelayedAt(c1_delayed, fp_i).internal}}\n"
            ),
            format!(
                "PChildFirstOther1 ==\n    LET fp_at == {{fp_i \\in 1..{slots} : \
                 fp_i <= c1_delayed.len /\\ ~C1!DelayedAt(c1_delayed, fp_i).internal}}\n"
            ),
            owed("PChildFirstInternal1"),
            owed("PChildFirstOther1"),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        for absent in ["PChildMarkHeld", "Marked1", "\\A cm"] {
            assert!(!text.contains(absent), "{absent:?} written in\n{text}");
        }
    }

    /// docs/adr/0156, D17, amended 2026-12-09 and docs/adr/0214, the
    /// amendment of 2026-12-09, S20: the parties of a machine are its own,
    /// then each child in pre-order from the machine's place among the
    /// parties it is judged with, each named after its parent; a child takes
    /// what its parent sends `#_<id>` and its parent what it sends
    /// `#_parent`; a child with no document is held as one whose sends are
    /// not known; and a child whose document is named `kid.scxml`, which no
    /// module may be, is gathered as its copy `mChild1` is written. Turns red
    /// if a child is placed otherwise (`party`), a send between a session and
    /// its child is not among the receiver's senders, a child with no document
    /// is held as one with a model, or a child's document is gathered under
    /// its own name (`copy_module`).
    #[test]
    fn the_parties_of_a_machine_hold_each_child_after_it_with_the_sends_between_them() {
        let read = [
            child("kid", None, NESTING, "kid.scxml"),
            ReadChild {
                id: "grand".to_string(),
                parent: Some(0),
                path: PathBuf::from("grand.scxml"),
                document: None,
            },
        ];
        let machine = Party {
            name: "the member `m`".to_string(),
            gathered: text_forms::Gathered::default(),
            modelled: true,
            senders: BTreeSet::new(),
        };
        let parties = parties(machine, "m", &read, &[], 3);
        let out = |party: usize, to: &str| Sender {
            party,
            to: SentTo::Out {
                to: to.to_string(),
                via: String::new(),
            },
        };
        assert_eq!(
            parties
                .iter()
                .map(|party| (party.name.as_str(), party.modelled))
                .collect::<Vec<_>>(),
            [
                ("the member `m`", true),
                ("the child `kid` of the member `m`", true),
                (
                    "the child `grand` of the child `kid` of the member `m`",
                    false
                ),
            ]
        );
        assert_eq!(parties[0].senders, BTreeSet::from([out(4, "#_parent")]));
        assert_eq!(
            parties[1].senders,
            BTreeSet::from([out(3, "#_kid"), out(5, "#_parent")])
        );
        assert_eq!(parties[2].senders, BTreeSet::from([out(4, "#_grand")]));
    }
}
