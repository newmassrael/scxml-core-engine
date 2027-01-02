// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Properties of a deployment by composition (docs/adr/0214, D9): each
//! machine judged alone by its own properties, and what one assumes of the
//! events its peers send it discharged by what they guarantee of the events
//! they send.
//!
//! An exploration of a deployment that writes `<sce:composed/>` searches no
//! product. The properties of the deployment then name, for each machine, the
//! properties it is judged alone by (`<sce:contract>`), and which guarantee
//! of one machine discharges which assumption of another
//! (`<sce:discharge>`); nothing is discharged that the document does not
//! name. [`write()`] writes:
//!
//! - **Each machine alone.** Its contract's properties, with each guarantee
//!   of the deployment's properties that reads it alone after its own, over
//!   the exploration it is judged alone with, reading it by its name.
//! - **Each guarantee of several machines.** An `<sce:always>` of the
//!   deployment that reads several members holds where what their
//!   guarantees admit, at every count the wires allow, meets it
//!   (docs/adr/0214, D13). The module states, over each member's last
//!   observation as far as a condition reads it (the states, the sends and
//!   the boolean `<data>` it reads) and over each count the members'
//!   guarantees read, that wherever every `<sce:always>` guarantee of each
//!   member that reads nothing else holds, and what came of each event to a
//!   member is at most what its one sender sent, the guarantee holds. Each
//!   such guarantee holds at every state of its member once it has made an
//!   observation, since its counts take every step, and no wire forges or
//!   repeats, so every moment of the deployment is one the statement ranges
//!   over. An `<sce:recurs>` or an `<sce:leads-to>` of several members
//!   holds where a guarantee of progress of one of them, with those, implies
//!   it, one statement through each (docs/adr/0214, D18). An `<sce:step>`
//!   of several members holds where those guarantees, of each member's last
//!   observation, those that read no count, of the one before it, and its
//!   `<sce:step>` guarantees, of the two, imply it (D19): each member's
//!   observation before its last is one it made, the two a step of it, and
//!   no premise holds the moments of two members' observations before to
//!   each other, which are moments of no one behaviour of the deployment.
//! - **Each discharge.** An assumption that is discharged is a condition
//!   each event that comes meets (`<sce:always>`); a guarantee that
//!   discharges it is a condition every observation of the sender meets
//!   (`<sce:always>`) over what the sender sent alone. The module of the
//!   discharges states, for each sender, that every set of sends the
//!   guarantee admits holds no event the assumption excludes. An event is
//!   read by its name, so the implication holds whatever data it carries,
//!   and over any wire that forges nothing: one that reorders, drops or
//!   repeats what it holds brings no event that was not sent.
//! - **Each sender.** An assumption a discharge names is discharged for
//!   every machine that sends its machine events: by the guarantee the
//!   document names for the sender, or by the sender's document where it
//!   makes no send the assumption excludes. A machine of the deployment
//!   that binds the receiver and is no member is read by nothing, and the
//!   assumption then stands discharged for no one.
//! - **Each journal followed.** A machine whose journal the receiver
//!   follows (`follows:` of the deployment) sends it each fact it says
//!   (docs/adr/0214, D5), so it is a sender as a machine that binds the
//!   receiver is, and a guarantee over `sent('sce:journal', '<event>')`
//!   discharges an assumption of the follower. A journal forges nothing
//!   either. An entry of an observed stream comes from outside the
//!   deployment, and an assumption that excludes one is still of what is
//!   outside it.
//! - **Each causal group.** What a member sends by a binding of `delivery:
//!   causal` is a change in the binding's group (docs/adr/0214, D6), no
//!   event to the machine its route names: it comes to each other member of
//!   the group's view, once, in the order its maker made its changes, and
//!   after each change its maker had delivered (D17). So a change is
//!   discharged as an event over a channel that forges and repeats nothing,
//!   and that keeps the order of one maker and loses nothing; over counts,
//!   the module states the receiver's assumption at the maker's counts where
//!   it made the change, what came of the maker's changes before it being
//!   what it had made, and what came of another member's changes in the
//!   group at least what had come of them to the maker as the macrostep that
//!   made it began, its past. A machine of the deployment that is no member
//!   and makes changes in a group whose view names the receiver is read by
//!   nothing, as one that binds it is.
//!
//! - **Each event that keeps coming.** An assumption that an event keeps
//!   coming (`<sce:recurs>`) is discharged for each sender a discharge
//!   names by its guarantee that an observation whose sends meet a
//!   condition keeps coming (`<sce:recurs>` with no `unless`), over what
//!   it sent alone, and by the channel between them, the third part of the
//!   argument (docs/adr/0214, D14): the module states that every set of
//!   sends that condition admits holds an event that comes to the receiver
//!   and the assumption says keeps coming, and the channel is one that
//!   delivers what it holds, a wire whose binding declares `receipt:
//!   durable` or the journal of a machine the receiver follows where its
//!   pool takes every entry. Over a channel that is owed no delivery the
//!   discharge does not stand, the key the binding lacks named. A discharge
//!   of progress on a circle of discharges of progress is refused by name,
//!   each discharge of the circle named, and the product judges it.
//!
//! - **Each count.** An assumption that ties what comes to what its machine
//!   sent reads counts of what crossed the interface (`cameCount`,
//!   `sentCount`, docs/adr/0214, D12), and a guarantee that discharges it
//!   bounds what the sender sent by what had come to it when its macrostep
//!   began. The module states, for each sender, that every count the wires
//!   and the guarantee allow lets the event that comes come: no wire forges
//!   or repeats, so what came of an event is at most what its one sender
//!   sent. Each comparison is of two counts, so the counts that break such a
//!   statement, if any do, are found among those up to the number of counts
//!   it reads, which is all the module quantifies over.
//!
//! - **Each order.** An assumption may compare what came of two events, the
//!   order they came in, and a guarantee the sends of two events, the order
//!   its machine sends in, which is read at each send (docs/adr/0214, D16).
//!   Over a channel that keeps the order sent and loses nothing, a wire whose
//!   binding declares `ordering: required` and `receipt: durable` or the
//!   journal of a machine the receiver follows where its pool takes every
//!   entry, what came to the receiver before an event is what its sender had
//!   sent before it, so the module states the receiver's assumption at the
//!   sender's counts where it sent the event, its guarantee of the order of
//!   sends holding there. Over a channel that keeps no order the discharge
//!   does not stand, the key the binding lacks named; a receiver that lets
//!   more events come than its sender is a problem of the declaration, since
//!   the guarantee is read where its counts are within the sender's most.
//!
//! A circle of discharges is sound because each assumption is a safety
//! property of the events that come and each guarantee holds until the
//! assumption it stands under breaks (Abadi and Lamport 1995): an arrival
//! changes no observation, so the first event that breaks an assumption was
//! sent in a macrostep whose observation its sender's guarantee admits. The
//! judgement holds each machine to ending every macrostep for that reason.
//! Progress is not: a guarantee of progress holds under the assumptions of
//! progress of its machine, so the discharges of progress are taken in an
//! order, each resting only on those below it, and a circle of them proves
//! nothing (Abadi and Lamport 1995, the composition theorem's hypothesis
//! that each assumption follows from the safety of the guarantees). A circle
//! that passes through a discharge of safety alone is no such circle: a
//! guarantee of safety holds of every prefix whatever progress its machine
//! is owed, and whether a macrostep ends rests on no event that comes.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::ecmascript::parser::parse_expression;
use crate::ecmascript::{BinOp, Expr, ExprKind, UnaryOp};
use crate::forge::expr::MEMBER_READ;
use crate::forge::model::{Property, PropertyDischarge, PropertyForm};
use crate::formal::document_model::{
    call_value, event_tag, event_value, is_tla_identifier, tla_string, Sent, Ty, TAKEN_MODULE_NAMES,
};
use crate::formal::FormalError;

use super::deployment::{
    call_of_no_machine, condition, data_of_no_machine, is_fact, unjudged, value_constants, Channel,
    Documents, Member, ReadOf, Reader, EVENT_OF_ONE_MACHINE,
};
use super::{
    atoms, conditions, count_call, sent_counts_read, strengthen, write as write_alone, Counted,
    Progress, PropertiesModule, Strengthened, World, CAME_COUNT, SENT_COUNT, SENT_SO_FAR,
};

/// One machine of a deployment judged by composition.
#[derive(Debug, Clone)]
pub struct Composed {
    /// The machine's name in the deployment.
    pub name: String,
    /// The documents it is judged alone with: its contract's, with each
    /// guarantee of the deployment's properties that reads it after its own.
    pub documents: super::Documents,
    /// The module of those properties.
    pub written: PropertiesModule,
    /// The `sce:req` of each guarantee of the deployment's properties the
    /// machine keeps, in document order.
    pub placed: Vec<String>,
}

/// What holds the events one machine sends to an assumption of their
/// receiver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum By {
    /// The guarantee `by` of the sender, as a discharge names it: the
    /// invariant `obligation` of the module states that every set of sends
    /// the guarantee admits holds no event the assumption excludes, or, of
    /// an event that keeps coming, holds one the assumption says keeps
    /// coming.
    Guarantee { by: String, obligation: String },
    /// The sender's document, which no discharge names a guarantee of: the
    /// invariant `obligation` states that it makes no send the assumption
    /// excludes.
    Document { obligation: String },
    /// Nothing, for the reason `why`.
    Nothing { why: String },
    /// The guarantee `by` of the sender, over a channel that does not
    /// promise what the guarantee needs of it, for the reason `why`: one
    /// that is owed no delivery of what it holds, so that the sender keeps
    /// sending an event is not that it keeps coming (docs/adr/0214, D14);
    /// or one that may reorder or drop what it holds, so that the order the
    /// sender sends in is not the order the receiver is given (D16).
    Unpromised { by: String, why: String },
}

/// One machine that sends the receiver of an assumption events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sender {
    /// The machine's name in the deployment.
    pub name: String,
    /// Its place among the members; none for a machine of the deployment
    /// the exploration names no member for.
    pub member: Option<usize>,
    pub by: By,
}

/// One assumption a discharge names, and what holds each sender to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discharged {
    /// The `sce:req` token the assumption states.
    pub req: String,
    /// The place of the member that assumes it.
    pub of: usize,
    /// Each machine that sends that member events, the members in their
    /// order and then the machines that are no member; of an event that
    /// keeps coming, each member a discharge names, in the order named.
    pub senders: Vec<Sender>,
    /// The invariant that states the assumption excludes no event the
    /// member's exploration gives that no member sends it: where it fails,
    /// the assumption is still one of what is outside the deployment. None
    /// of an event that keeps coming, which no event excludes.
    pub outside: Option<String>,
    /// Whether it is an assumption that an event keeps coming
    /// (`<sce:recurs>`, docs/adr/0214, D14), rather than a condition each
    /// event that comes meets (`<sce:always>`).
    pub progress: bool,
}

/// One guarantee of the deployment's properties and the member that keeps
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    /// The `sce:req` token it states.
    pub req: String,
    /// The form it is written in.
    pub form: &'static str,
    /// The place of the member it reads.
    pub member: usize,
}

/// One guarantee of the deployment's properties that reads several
/// members, and the statement of the module of the discharges that their
/// guarantees imply it: an `<sce:always>` (docs/adr/0214, D13), an
/// `<sce:recurs>` or an `<sce:leads-to>` through a guarantee of progress
/// of one of them (D18), or an `<sce:step>` of each member's last
/// observation and the one before it (D19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joined {
    /// The `sce:req` token it states.
    pub req: String,
    /// The form it is written in.
    pub form: &'static str,
    /// The places of the members it reads, in their order.
    pub members: Vec<usize>,
    /// Each guarantee of those members the statement rests on, by the
    /// member's place and its `sce:req`: every `<sce:always>` of the member
    /// that reads only its states, its sends, its boolean `<data>` and the
    /// counts of what crossed its interface; of an `<sce:step>`, after them,
    /// every `<sce:step>` of the member that reads only its states, its sends
    /// and its boolean `<data>`, inside `previous()` too (docs/adr/0214,
    /// D19).
    pub premises: Vec<(usize, String)>,
    /// The invariant of the module that states that wherever those
    /// guarantees hold, at every count the wires allow, the guarantee holds;
    /// of a guarantee of progress, that it holds through one of `through`.
    pub obligation: String,
    /// The same statement with each part of the guarantee made stronger in
    /// turn: one that still holds shows the part passes for nothing.
    pub strengthened: Vec<Strengthened>,
    /// Of a guarantee of progress, each guarantee of progress of a member it
    /// reads that the statement may rest on, in the order of the members
    /// and of each member's document; none of an `<sce:always>`.
    pub through: Vec<Through>,
}

/// A guarantee of progress of a member that a guarantee of progress of
/// several machines may rest on, besides the premises (docs/adr/0214, D18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Through {
    /// The place of the member that keeps it.
    pub member: usize,
    /// The `sce:req` token it states.
    pub req: String,
    /// The invariant of the module that states that wherever it holds of
    /// its member's last observation, and the premises hold, at every count
    /// the wires allow, the guarantee of several machines holds as its form
    /// says.
    pub obligation: String,
}

/// What keeps a guarantee of the deployment's properties.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// The one member it reads, judged alone.
    Alone(Placed),
    /// The guarantees of the several members it reads, composed.
    Joined(Joined),
}

impl Kept {
    /// The `sce:req` token the guarantee states.
    pub fn req(&self) -> &str {
        match self {
            Kept::Alone(placed) => &placed.req,
            Kept::Joined(joined) => &joined.req,
        }
    }

    /// The form the guarantee is written in.
    pub fn form(&self) -> &'static str {
        match self {
            Kept::Alone(placed) => placed.form,
            Kept::Joined(joined) => joined.form,
        }
    }
}

/// The properties of a deployment as its machines' own, and the module of
/// the discharges between them.
#[derive(Debug, Clone)]
pub struct Composition {
    /// Each member, in the order the exploration names them.
    pub members: Vec<Composed>,
    /// Each assumption a discharge names, in the order first named.
    pub assumptions: Vec<Discharged>,
    /// Each guarantee of the deployment's properties, in document order.
    pub guarantees: Vec<Kept>,
    /// The name of the module of the discharges, and its text.
    pub module: String,
    pub text: String,
}

/// The name of the specification the module of the discharges is run with:
/// one state, of which each discharge is an invariant. An obligation of the
/// manifest states a discharge under it (`super::super::obligations`).
pub const SPEC: &str = "DischargeSpec";

impl Composition {
    /// The configuration of a run of the module of the discharges checking
    /// `invariant`. The module extends the value modules, whose parts a run
    /// gives as every run of a machine's module does.
    pub fn config(&self, invariant: &str) -> String {
        format!(
            "SPECIFICATION {SPEC}\n{}INVARIANT\n    {invariant}\nCHECK_DEADLOCK FALSE\n",
            value_constants()
        )
    }
}

/// Why a guarantee that reads more than what its machine sent discharges
/// nothing.
const MORE_THAN_SENT: &str =
    "it reads more than what the machine sent, and a guarantee that discharges an assumption \
     is a condition over sent('<destination>', '<event>') alone: an assumption is of the \
     events that come, and nothing else of the sender reaches its receiver";

/// Why a guarantee that holds a send to the data its event carries
/// discharges nothing.
const SENT_WITH_DATA: &str =
    "it holds a send to the data its event carries, and an assumption reads the event that \
     comes by its name alone: a guarantee that discharges one is a condition over \
     sent('<destination>', '<event>')";

/// The sends a guarantee that discharges an assumption reads, each by where
/// it goes and its event, into `read`; or why `expr`, its condition,
/// discharges nothing. `machine` is the name the deployment gives the
/// machine, which the condition may read it by.
fn sends_alone(
    expr: &Expr,
    machine: &str,
    read: &mut BTreeSet<(String, String)>,
) -> Result<(), String> {
    match &expr.kind {
        ExprKind::Unary {
            op: UnaryOp::Not,
            operand,
        } => sends_alone(operand, machine, read),
        ExprKind::Logical { left, right, .. } => {
            sends_alone(left, machine, read)?;
            sends_alone(right, machine, read)
        }
        ExprKind::Bool(_) => Ok(()),
        ExprKind::Call { callee, args } => {
            let sent = match &callee.kind {
                ExprKind::Ident(name) => name == "sent",
                ExprKind::Member { object, property } => {
                    property.text == "sent"
                        && matches!(&object.kind, ExprKind::Ident(name) if name == machine)
                }
                _ => false,
            };
            match (sent, args.as_slice()) {
                (
                    true,
                    [Expr {
                        kind: ExprKind::Str(destination),
                        ..
                    }, Expr {
                        kind: ExprKind::Str(event),
                        ..
                    }],
                ) => {
                    read.insert((destination.clone(), event.clone()));
                    Ok(())
                }
                (true, _) => Err(SENT_WITH_DATA.to_string()),
                (false, _) => Err(MORE_THAN_SENT.to_string()),
            }
        }
        _ => Err(MORE_THAN_SENT.to_string()),
    }
}

/// The member named `name` among `names`, by its place, into `read`; or
/// that the exploration names no such member.
fn member_read(name: &str, names: &[&str], read: &mut BTreeSet<usize>) -> Result<(), String> {
    match names.iter().position(|known| *known == name) {
        Some(at) => {
            read.insert(at);
            Ok(())
        }
        None => {
            let known: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
            Err(format!(
                "`{name}` is no member the exploration names, whose members are {}",
                known.join(", ")
            ))
        }
    }
}

/// The members a condition of a guarantee of the deployment reads, each by
/// its place among `names`, into `read`; or why the condition reads what
/// is of no machine. `aliases` are those the members import an enum under,
/// none a member's name: `Alias.variant` reads no machine (docs/adr/0156,
/// D17). What else has no translation is the member's own translation's to
/// refuse.
fn machines_read(
    expr: &Expr,
    names: &[&str],
    aliases: &BTreeSet<&str>,
    read: &mut BTreeSet<usize>,
) -> Result<(), String> {
    match &expr.kind {
        ExprKind::Ident(name) => Err(data_of_no_machine(name)),
        ExprKind::Member { object, .. } => match &object.kind {
            ExprKind::Ident(name) if name == "_event" => Err(EVENT_OF_ONE_MACHINE.to_string()),
            ExprKind::Ident(name) if aliases.contains(name.as_str()) => Ok(()),
            ExprKind::Ident(name) => member_read(name, names, read),
            // A field of a record a member publishes (`left.slot.number`).
            _ => machines_read(object, names, aliases, read),
        },
        ExprKind::Call { callee, args } => {
            match &callee.kind {
                ExprKind::Ident(name) if matches!(name.as_str(), "In" | "sent" | "called") => {
                    return Err(call_of_no_machine(name));
                }
                ExprKind::Ident(name)
                    if name == "previous" || name == "len" || name == MEMBER_READ => {}
                ExprKind::Member { object, property }
                    if matches!(property.text.as_str(), "In" | "sent" | "called") =>
                {
                    let ExprKind::Ident(name) = &object.kind else {
                        return Err(format!(
                            "a call of {}() on what is no machine of the deployment",
                            property.text
                        ));
                    };
                    member_read(name, names, read)?;
                }
                _ => {
                    return Err("a call other than <machine>.In(), <machine>.sent(), \
                         <machine>.called(), previous(), len() and member(), which has no \
                         translation in a property of a deployment"
                        .to_string());
                }
            }
            // A state, where a send goes and its event are written as text
            // and read nothing; the fields a send's data must have are
            // conditions of their own.
            for argument in args {
                match &argument.kind {
                    ExprKind::Str(_) => {}
                    ExprKind::Object(fields) => {
                        for (_, value) in fields {
                            machines_read(value, names, aliases, read)?;
                        }
                    }
                    _ => machines_read(argument, names, aliases, read)?,
                }
            }
            Ok(())
        }
        ExprKind::Unary { operand, .. } => machines_read(operand, names, aliases, read),
        ExprKind::Logical { left, right, .. } | ExprKind::Binary { left, right, .. } => {
            machines_read(left, names, aliases, read)?;
            machines_read(right, names, aliases, read)
        }
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            machines_read(condition, names, aliases, read)?;
            machines_read(consequent, names, aliases, read)?;
            machines_read(alternate, names, aliases, read)
        }
        _ => Ok(()),
    }
}

/// A send as an element of what a machine may send: where it goes, the
/// processor it goes by, and its event by its name alone, which stands for
/// the event with whatever data it carries.
fn sent_value(sent: &Sent) -> String {
    format!(
        "[to |-> {}, via |-> {}, event |-> {}]",
        tla_string(&sent.to),
        tla_string(&sent.via),
        event_value(&sent.event)
    )
}

/// The set of `sends`, each as [`sent_value`] writes it.
fn alphabet<'a>(sends: impl Iterator<Item = &'a Sent>) -> String {
    let values: Vec<String> = sends.map(sent_value).collect();
    format!("{{{}}}", values.join(", "))
}

/// Write `documents`' deployment as its machines judged alone and the
/// discharges between them: each member's module, the member each guarantee
/// of the deployment's properties is kept by, and the module that states
/// each discharge the properties name.
pub fn write(documents: &Documents) -> Result<Composition, FormalError> {
    let properties = &documents.properties.model;
    let properties_label = documents.properties.path.display().to_string();
    let members = &documents.members;
    let names: Vec<&str> = members.iter().map(|member| member.name.as_str()).collect();
    let aliases: BTreeSet<&str> = members
        .iter()
        .flat_map(|member| member.documents.machine.model.imported_enums.keys())
        .map(String::as_str)
        .filter(|alias| !names.contains(alias))
        .collect();
    let mut refusals = unjudged(properties);
    let mut refused = Vec::new();
    let mut problems = Vec::new();

    // The member each guarantee of the deployment reads: the one that keeps
    // it alone; or the members a guarantee of several reads, whose
    // guarantees keep it together (docs/adr/0214, D13).
    let mut kept_by: Vec<Vec<&Property>> = vec![Vec::new(); members.len()];
    let mut placing: Vec<(&Property, Vec<usize>)> = Vec::with_capacity(properties.guarantees.len());
    for property in &properties.guarantees {
        let place = format!("`{}` (<sce:{}>)", property.req, property.form.element());
        if matches!(property.form, PropertyForm::Possible { .. }) {
            refusals.push(format!(
                "{place}: a state that stays reachable, which has no translation by \
                 composition: a machine judged alone is given every event its peers may send \
                 it, so a state it reaches alone it may not reach among them; the product \
                 judges it at a cutoff (docs/adr/0214, D9)"
            ));
            continue;
        }
        let mut read = BTreeSet::new();
        let mut whole = true;
        for (source, _, _) in conditions(&property.form) {
            let trimmed = source.trim();
            let checked = match parse_expression(trimmed) {
                Ok(expr) => machines_read(&expr, &names, &aliases, &mut read),
                Err(refusal) => Err(format!("`{trimmed}`: {refusal}")),
            };
            if let Err(why) = checked {
                refusals.push(format!("{place}: {why}"));
                whole = false;
            }
        }
        if !whole {
            continue;
        }
        let read: Vec<usize> = read.into_iter().collect();
        match read.as_slice() {
            [] => refused.push(format!(
                "{place}: its condition reads no machine of the deployment, so it passes for \
                 nothing"
            )),
            [member] => {
                kept_by[*member].push(property);
                placing.push((property, vec![*member]));
            }
            several => placing.push((property, several.to_vec())),
        }
    }

    // Each member's own documents: its contract's where the properties name
    // one, and properties that state nothing where they name none.
    let mut alone = Vec::with_capacity(members.len());
    for (at, member) in members.iter().enumerate() {
        let mut own = match &member.contract {
            Some(contract) => contract.clone(),
            None => {
                let mut own = member.documents.clone();
                own.deployed_as = Some(member.name.clone());
                own
            }
        };
        for property in &kept_by[at] {
            let stated = &own.properties.model;
            let taken = stated
                .assumptions
                .iter()
                .chain(&stated.guarantees)
                .any(|known| known.req == property.req)
                || stated
                    .invariants
                    .iter()
                    .any(|known| known.id == property.req)
                || stated
                    .refinement
                    .as_ref()
                    .is_some_and(|refinement| refinement.req == property.req);
            if taken {
                problems.push(format!(
                    "the guarantee `{}` reads the machine `{}`, whose own properties {} \
                     state a property of that name",
                    property.req,
                    member.name,
                    own.properties.path.display()
                ));
                continue;
            }
            own.properties.model.guarantees.push((*property).clone());
        }
        alone.push(own);
    }
    let module = format!("{}Discharge", properties.name);
    if !is_tla_identifier(&module) || TAKEN_MODULE_NAMES.contains(&module.as_str()) {
        problems.push(format!(
            "the module of the discharges would be named `{module}`, after the properties \
             document, which is no name a TLA+ module of the judge may have"
        ));
    }
    if !problems.is_empty() {
        return Err(FormalError::Declaration {
            manifest: properties_label,
            problems,
        });
    }
    if !refusals.is_empty() {
        return Err(FormalError::NoTranslation {
            document: properties_label,
            refusals,
        });
    }
    if !refused.is_empty() {
        return Err(FormalError::PropertyRefused {
            document: properties_label,
            refusals: refused,
        });
    }
    let mut composed = Vec::with_capacity(members.len());
    for (at, own) in alone.into_iter().enumerate() {
        let written = write_alone(&own)?;
        composed.push(Composed {
            name: members[at].name.clone(),
            documents: own,
            written,
            placed: kept_by[at]
                .iter()
                .map(|property| property.req.clone())
                .collect(),
        });
    }
    // docs/adr/0261, D3: a member is judged alone here, and what its child
    // sends a peer reaches no other member of the composition.
    let unwired: Vec<String> = composed
        .iter()
        .flat_map(|member| {
            member
                .written
                .children
                .iter()
                .flat_map(|child| child.beside_peers(&member.name))
        })
        .collect();
    if !unwired.is_empty() {
        return Err(FormalError::NoTranslation {
            document: properties_label,
            refusals: unwired,
        });
    }

    // What each member sends each other by the SCXML Event I/O Processor,
    // which is what comes to the other off a wire. Judged alone, a machine is
    // given what its peers send it by its own exploration, so that names
    // each such event.
    // A send by a binding of `delivery: causal` is a change in its group,
    // whatever its route names (docs/adr/0214, D6): no event to the machine
    // the route may name, and one to each other member of the group's view
    // (D17). These are the destinations by which a send of one member comes
    // to another, the receiver's own name first, as `Member::routes_to`
    // reads them for the key of an obligation too (D15).
    let reaching = |from: usize, to: usize| -> Vec<String> {
        members[from]
            .routes_to(names[to])
            .into_iter()
            .map(|(route, _)| format!("#{route}"))
            .collect()
    };
    let sent_to = |from: usize, to: usize| -> Vec<&Sent> {
        let routes = reaching(from, to);
        composed[from]
            .written
            .machine
            .tables
            .sends
            .iter()
            .filter(|sent| sent.via.is_empty() && routes.contains(&sent.to))
            .collect()
    };
    // docs/adr/0214, D5: what each member says into its journal comes to
    // each member that follows the journal, as an entry of it.
    let follows = |by: usize, of: usize| members[by].follows.iter().any(|name| name == names[of]);
    let said_to = |from: usize, to: usize| -> Vec<&Sent> {
        if !follows(to, from) {
            return Vec::new();
        }
        composed[from]
            .written
            .machine
            .tables
            .sends
            .iter()
            .filter(|sent| is_fact(sent))
            .collect()
    };
    let mut problems = Vec::new();
    let mut refusals = Vec::new();
    for (from, sender) in members.iter().enumerate() {
        for (to, receiver) in composed.iter().enumerate() {
            let sends = sent_to(from, to);
            let facts = said_to(from, to);
            let wired_to = format!("#{}", names[to]);
            if sends.iter().any(|sent| sent.to == wired_to)
                && !sender.channels.contains_key(&receiver.name)
            {
                problems.push(format!(
                    "the member `{}` sends to `#{}`, and the deployment {} binds no `#{}` \
                     for it: what the wire promises is its binding's",
                    names[from],
                    names[to],
                    documents.deployment.display(),
                    names[to]
                ));
            }
            let statechart = &receiver.documents.machine.model;
            let explored = &receiver.documents.exploration;
            let by_wire = sends.iter().map(|sent| (*sent, false));
            let by_journal = facts.iter().map(|fact| (*fact, true));
            for (sent, fact) in by_wire.chain(by_journal) {
                // How the event comes, as a refusal says it: a change in a
                // causal group is made in the group, which the receiver
                // reads (docs/adr/0214, D17).
                let group = if fact {
                    None
                } else {
                    group_of(members, from, &sent.to)
                };
                let comes = match (fact, group) {
                    (true, _) => format!(
                        "the member `{}` says the fact `{}` into the journal `{}` follows",
                        names[from], sent.event, names[to]
                    ),
                    (false, Some(group)) => format!(
                        "the member `{}` makes the change `{}` in the causal group `{group}` \
                         `{}` reads",
                        names[from], sent.event, names[to]
                    ),
                    (false, None) => format!(
                        "the member `{}` sends `{}` the event `{}`",
                        names[from], names[to], sent.event
                    ),
                };
                let taken = statechart.states.values().any(|state| {
                    state.transitions.iter().any(|transition| {
                        crate::event_descriptor::attribute_matches(&transition.event, &sent.event)
                    })
                });
                if !taken {
                    refusals.push(format!(
                        "{comes}, which `{}` takes by \
                         no transition: judged alone a machine is given the events of its \
                         alphabet, so this one has no translation by composition \
                         (docs/adr/0214, D9)",
                        names[to]
                    ));
                } else if !explored.model.outside.contains(&sent.event) {
                    let given = match (fact, group) {
                        (true, _) => "the entries of a journal it follows",
                        (false, Some(_)) => "the changes of a causal group it reads",
                        (false, None) => "what its peers send it",
                    };
                    problems.push(format!(
                        "{comes}, and the exploration \
                         {} of `{}` gives none of it: judged alone, a machine is given {given} \
                         by its own exploration",
                        explored.path.display(),
                        names[to]
                    ));
                }
            }
        }
    }

    // docs/adr/0214, D12: each member by whose sends an event of a name
    // comes to a member, with the destination those sends name: the
    // receiver's name, or a route of a causal group it reads (D17).
    let sources = |to: usize, event: &str| -> Vec<(usize, String)> {
        let mut found = Vec::new();
        for from in 0..composed.len() {
            let made = sent_to(from, to);
            for route in reaching(from, to) {
                if made
                    .iter()
                    .any(|sent| sent.event == event && sent.to == route)
                {
                    found.push((from, route));
                }
            }
            if said_to(from, to).iter().any(|sent| sent.event == event) {
                found.push((from, crate::forge::journal::SEND_TYPE.to_string()));
            }
        }
        found
    };

    // Each assumption a discharge names, and what holds each sender to it.
    let mut assumptions: Vec<Discharged> = Vec::new();
    let mut statements = String::new();
    let position = |name: &str| names.iter().position(|known| *known == name);
    // docs/adr/0214, D14: each discharge of an assumption that an event keeps
    // coming, by the member that assumes it and the member whose guarantee
    // discharges it.
    let progress: Vec<(usize, usize, &PropertyDischarge)> = properties
        .discharges
        .iter()
        .filter_map(|named| {
            let of = position(&named.of)?;
            let from = position(&named.from)?;
            composed[of]
                .written
                .contract
                .recurring
                .iter()
                .any(|(req, _)| *req == named.assume)
                .then_some((of, from, named))
        })
        .collect();
    for named in &properties.discharges {
        let place = format!(
            "the discharge of `{}` of `{}` by `{}` of `{}`",
            named.assume, named.of, named.by, named.from
        );
        // The sender is only to be a member here: each member's sends to the
        // receiver are bound to the discharge that names it, by its name, where
        // they are read below.
        let of = match position(&named.of) {
            Some(of) if position(&named.from).is_some() => of,
            _ => {
                problems.push(format!(
                    "{place}: each machine a discharge names is a member the exploration names"
                ));
                continue;
            }
        };
        if assumptions
            .iter()
            .any(|known| known.of == of && known.req == named.assume)
        {
            continue;
        }
        let receiver = &composed[of];
        let contract = &receiver.written.contract;
        let Some((_, assumed)) = contract
            .assumed
            .iter()
            .find(|(req, _)| *req == named.assume)
        else {
            let Some((_, recurring)) = contract
                .recurring
                .iter()
                .find(|(req, _)| *req == named.assume)
            else {
                problems.push(format!(
                    "{place}: the properties {} of `{}` assume no `{}`",
                    receiver.documents.properties.path.display(),
                    named.of,
                    named.assume
                ));
                continue;
            };
            // docs/adr/0214, D14: an event that keeps coming, discharged for
            // each member a discharge names by its guarantee that it keeps
            // sending one and by the channel between them.
            let number = assumptions.len() + 1;
            let target = format!("#{}", names[of]);
            statements.push_str(&format!(
                "\\* `{}` of `{}`: the condition an event that keeps coming meets.\n\
                 Recurring{number}(e) == {recurring}\n\n",
                named.assume, names[of]
            ));
            let mut senders = Vec::new();
            for other in properties
                .discharges
                .iter()
                .filter(|other| other.assume == named.assume && other.of == named.of)
            {
                // A discharge from a machine that is no member is a problem
                // of its own, named where the loop reads it.
                let Some(sender) = position(&other.from) else {
                    continue;
                };
                let at = format!(
                    "the discharge of `{}` of `{}` by `{}` of `{}`",
                    other.assume, other.of, other.by, other.from
                );
                if let Some(around) = circle(&progress, of, sender) {
                    let named_around: Vec<String> = std::iter::once(other)
                        .chain(around)
                        .map(|known| {
                            format!(
                                "`{}` of `{}` by `{}` of `{}`",
                                known.assume, known.of, known.by, known.from
                            )
                        })
                        .collect();
                    refusals.push(format!(
                        "{at}: `{}` is an event that keeps coming (<sce:recurs>), and the \
                         discharges of progress make a circle through it: {}; progress is \
                         discharged in no circle of assumptions, so this has no translation \
                         by composition, and the product judges it (docs/adr/0214, D14)",
                        other.assume,
                        named_around.join(", then ")
                    ));
                    continue;
                }
                let followed = follows(of, sender);
                let mut sends = sent_to(sender, of);
                sends.extend(said_to(sender, of));
                if sends.is_empty() {
                    let journal = if followed {
                        " and says no fact into its journal"
                    } else {
                        ""
                    };
                    problems.push(format!(
                        "{at}: `{}` sends `{}` no event by the SCXML Event I/O \
                         Processor{journal}, so the guarantee discharges nothing",
                        other.from, other.of
                    ));
                    continue;
                }
                let suffix = format!("{number}x{}", sender + 1);
                let routes = reaching(sender, of);
                let reached = Reached {
                    target: &target,
                    routes: &routes,
                    followed,
                    suffix: &suffix,
                    number,
                };
                let by = match kept_sending(&composed[sender], &other.by, &reached) {
                    Ok((text, read)) => match uncarried(documents, of, sender, &reached, &read) {
                        Some(why) => By::Unpromised {
                            by: other.by.clone(),
                            why,
                        },
                        None => {
                            statements.push_str(&text);
                            By::Guarantee {
                                by: other.by.clone(),
                                obligation: format!("Progress{suffix}"),
                            }
                        }
                    },
                    Err(Undischarged::Untranslated(why)) => {
                        refusals.push(format!("{at}: {why}"));
                        continue;
                    }
                    Err(Undischarged::Undeclared(why)) => {
                        problems.push(format!("{at}: {why}"));
                        continue;
                    }
                };
                senders.push(Sender {
                    name: composed[sender].name.clone(),
                    member: Some(sender),
                    by,
                });
            }
            assumptions.push(Discharged {
                req: named.assume.clone(),
                of,
                senders,
                outside: None,
                progress: true,
            });
            continue;
        };
        let number = assumptions.len() + 1;
        let target = format!("#{}", names[of]);
        // docs/adr/0214, D12: an assumption that reads counts of what crossed
        // the interface is a condition of those counts too.
        let counting = contract.assumed_counts.contains(&named.assume);
        let parameters = if counting {
            "(e, sentSoFar, cameSoFar)"
        } else {
            "(e)"
        };
        statements.push_str(&format!(
            "\\* `{}` of `{}`: the condition each event that comes to it meets.\n\
             Assumed{number}{parameters} == {assumed}\n\n",
            named.assume, names[of]
        ));
        let mut wired: BTreeSet<&str> = BTreeSet::new();
        let mut senders = Vec::new();
        for (sender, peer) in composed.iter().enumerate() {
            // What comes to the receiver from the sender: what it sends it by
            // the SCXML Event I/O Processor, and each fact it says where the
            // receiver follows its journal.
            let followed = follows(of, sender);
            let mut sends = sent_to(sender, of);
            sends.extend(said_to(sender, of));
            let stated = properties.discharges.iter().find(|other| {
                other.assume == named.assume && other.of == named.of && other.from == peer.name
            });
            if sends.is_empty() {
                if let Some(other) = stated {
                    let journal = if followed {
                        " and says no fact into its journal"
                    } else {
                        ""
                    };
                    problems.push(format!(
                        "the discharge of `{}` of `{}` by `{}` of `{}`: `{}` sends \
                         `{}` no event by the SCXML Event I/O Processor{journal}, so the \
                         guarantee discharges nothing",
                        other.assume, other.of, other.by, other.from, other.from, other.of
                    ));
                }
                continue;
            }
            wired.extend(sends.iter().map(|sent| sent.event.as_str()));
            let suffix = format!("{number}x{}", sender + 1);
            let routes = reaching(sender, of);
            let reached = Reached {
                target: &target,
                routes: &routes,
                followed,
                suffix: &suffix,
                number,
            };
            let by = if counting {
                // docs/adr/0214, D12: what the sender sends the receiver, held to
                // an assumption over counts.
                let at = match stated {
                    Some(other) => format!(
                        "the discharge of `{}` of `{}` by `{}` of `{}`",
                        other.assume, other.of, other.by, other.from
                    ),
                    None => format!(
                        "the assumption `{}` of `{}`, of what `{}` sends it",
                        named.assume, names[of], names[sender]
                    ),
                };
                // docs/adr/0214, D16: each way the sender's events come to the
                // receiver by, and whether it keeps the order they were sent in:
                // the receiver's name, each route of a causal group it reads
                // (D17), and the sender's journal it follows.
                let made = sent_to(sender, of);
                let ways = routes
                    .iter()
                    .map(|route| {
                        let events: BTreeSet<&str> = made
                            .iter()
                            .copied()
                            .filter(|sent| sent.to == *route)
                            .map(|sent| sent.event.as_str())
                            .collect();
                        (route.clone(), events)
                    })
                    .chain(std::iter::once((
                        crate::forge::journal::SEND_TYPE.to_string(),
                        said_to(sender, of)
                            .into_iter()
                            .map(|sent| sent.event.as_str())
                            .collect(),
                    )))
                    .filter(|(_, events)| !events.is_empty())
                    .map(|(destination, events)| Way {
                        unkept: unordered(documents, of, sender, &destination),
                        group: group_of(members, sender, &destination).map(str::to_string),
                        events,
                        destination,
                    })
                    .collect();
                let counted = Counting {
                    names: &names,
                    members,
                    of,
                    receiver: &contract.counted,
                    most: composed[of].written.most,
                    sender,
                    ways,
                    number,
                    suffix: &suffix,
                };
                match counted_by(
                    peer,
                    stated.map(|other| other.by.as_str()),
                    &counted,
                    &sources,
                ) {
                    Ok((by, text)) => {
                        statements.push_str(&text);
                        by
                    }
                    Err(Undischarged::Untranslated(why)) => {
                        refusals.push(format!("{at}: {why}"));
                        continue;
                    }
                    Err(Undischarged::Undeclared(why)) => {
                        problems.push(format!("{at}: {why}"));
                        continue;
                    }
                }
            } else {
                match stated {
                    Some(other) => match discharging(peer, &other.by, &reached) {
                        Ok(text) => {
                            statements.push_str(&text);
                            By::Guarantee {
                                by: other.by.clone(),
                                obligation: format!("Discharge{suffix}"),
                            }
                        }
                        Err(Undischarged::Untranslated(why)) => {
                            refusals.push(format!(
                                "the discharge of `{}` of `{}` by `{}` of `{}`: {why}",
                                other.assume, other.of, other.by, other.from
                            ));
                            continue;
                        }
                        Err(Undischarged::Undeclared(why)) => {
                            problems.push(format!(
                                "the discharge of `{}` of `{}` by `{}` of `{}`: {why}",
                                other.assume, other.of, other.by, other.from
                            ));
                            continue;
                        }
                    },
                    None => {
                        statements.push_str(&format!(
                            "\\* What `{}` sends `{}`, which no discharge names a guarantee \
                             for:\n\\* its document makes no send the assumption excludes.\n\
                             Alphabet{suffix} == {}\n\n\
                             Silent{suffix} == \\A p_c \\in Alphabet{suffix} : \
                             Assumed{number}(p_c.event)\n\n",
                            names[sender],
                            names[of],
                            alphabet(sends.iter().copied())
                        ));
                        By::Document {
                            obligation: format!("Silent{suffix}"),
                        }
                    }
                }
            };
            senders.push(Sender {
                name: peer.name.clone(),
                member: Some(sender),
                by,
            });
        }
        for binder in &members[of].bound_by {
            if position(binder).is_none() {
                senders.push(Sender {
                    name: binder.clone(),
                    member: None,
                    by: By::Nothing {
                        why: format!(
                            "the machine `{binder}` of the deployment binds `{}` and is no \
                             member the exploration names, so what it sends `{}` is read by \
                             nothing",
                            names[of], names[of]
                        ),
                    },
                });
            }
        }
        for maker in &members[of].heard_from {
            if position(maker).is_none() && !members[of].bound_by.contains(maker) {
                senders.push(Sender {
                    name: maker.clone(),
                    member: None,
                    by: By::Nothing {
                        why: format!(
                            "the machine `{maker}` of the deployment makes changes in a causal \
                             group whose view names `{}` and is no member the exploration \
                             names, so what it makes is read by nothing",
                            names[of]
                        ),
                    },
                });
            }
        }
        for keeper in &members[of].follows {
            if position(keeper).is_none()
                && !members[of].bound_by.contains(keeper)
                && !members[of].heard_from.contains(keeper)
            {
                senders.push(Sender {
                    name: keeper.clone(),
                    member: None,
                    by: By::Nothing {
                        why: format!(
                            "the machine `{keeper}` of the deployment keeps a journal `{}` \
                             follows and is no member the exploration names, so what it says \
                             is read by nothing",
                            names[of]
                        ),
                    },
                });
            }
        }
        // An entry of an observed stream the receiver follows comes from
        // outside the deployment, whatever member says an event of its name.
        let observed = &members[of].observed;
        let outside: Vec<String> = receiver
            .documents
            .exploration
            .model
            .outside
            .iter()
            .filter(|event| !wired.contains(event.as_str()) || observed.contains(event.as_str()))
            .map(|event| event_value(event))
            .collect();
        // docs/adr/0214, D12: an assumption over counts excludes none of those
        // events at any count.
        let assumed_of = if counting {
            let mut quantities = Quantities::default();
            let (sent, came) = quantities.of_receiver(&contract.counted, of);
            format!(
                "{}Assumed{number}(p_e, <<{}>>, <<{}>>)",
                quantities.bound(),
                sent.join(", "),
                came.join(", ")
            )
        } else {
            format!("Assumed{number}(p_e)")
        };
        statements.push_str(&format!(
            "\\* The events the exploration of `{}` gives that no member sends it: where\n\
             \\* the assumption excludes one, it is still one of what is outside the\n\
             \\* deployment.\n\
             Outside{number} == \\A p_e \\in {{{}}} : {assumed_of}\n\n",
            names[of],
            outside.join(", ")
        ));
        assumptions.push(Discharged {
            req: named.assume.clone(),
            of,
            senders,
            outside: Some(format!("Outside{number}")),
            progress: false,
        });
    }

    // docs/adr/0214, D13 and D18: each guarantee of the deployment, kept by
    // the one member it reads or by the guarantees of the several it reads.
    let mut guarantees = Vec::with_capacity(placing.len());
    let mut joined_statements = String::new();
    for (property, read) in placing {
        let kept = match read.as_slice() {
            [member] => Kept::Alone(Placed {
                req: property.req.clone(),
                form: property.form.element(),
                member: *member,
            }),
            _ => {
                let number = guarantees
                    .iter()
                    .filter(|kept| matches!(kept, Kept::Joined(_)))
                    .count()
                    + 1;
                let together = Together {
                    names: &names,
                    composed: &composed,
                    sources: &sources,
                };
                match together.statement(property, &read, number) {
                    Ok((joined, text)) => {
                        joined_statements.push_str(&text);
                        Kept::Joined(joined)
                    }
                    Err(why) => {
                        refusals.extend(why);
                        continue;
                    }
                }
            }
        };
        guarantees.push(kept);
    }
    if !problems.is_empty() {
        return Err(FormalError::Declaration {
            manifest: properties_label,
            problems,
        });
    }
    if !refusals.is_empty() {
        return Err(FormalError::NoTranslation {
            document: properties_label,
            refusals,
        });
    }

    let mut text = format!("---- MODULE {module} ----\n");
    for comment in [
        format!(
            "\\* The discharges of the properties {properties_label} of the deployment {}",
            documents.deployment.display()
        ),
        "\\* (docs/adr/0214, D9), written by `sce-codegen formal properties`:".to_string(),
        "\\* regenerate it, never edit it.".to_string(),
        "\\* Each discharge states that every set of sends a guarantee of the sender".to_string(),
        "\\* admits holds no event the assumption of the receiver excludes. An event is"
            .to_string(),
        "\\* read by its name, so a send stands for its event with whatever data it".to_string(),
        "\\* carries. The module has one state, of which each discharge is an invariant."
            .to_string(),
        "\\* Each guarantee of several members states that wherever what their guarantees"
            .to_string(),
        "\\* admit, at every count the wires allow, it holds (docs/adr/0214, D13).".to_string(),
    ] {
        text.push_str(&comment);
        text.push('\n');
    }
    text.push_str(&format!(
        "EXTENDS Effects\n\n\
         VARIABLE sce_checked\n\n\
         DischargeInit == sce_checked = TRUE\n\n\
         DischargeNext == UNCHANGED sce_checked\n\n\
         {SPEC} == DischargeInit /\\ [][DischargeNext]_sce_checked\n\n"
    ));
    text.push_str(&statements);
    text.push_str(&joined_statements);
    text.push_str("====\n");
    Ok(Composition {
        members: composed,
        assumptions,
        guarantees,
        module,
        text,
    })
}

/// Why a discharge the properties name is not written.
enum Undischarged {
    /// What it names has no translation.
    Untranslated(String),
    /// What it names is not as the documents declare.
    Undeclared(String),
}

/// What a discharge is of: how an event of the sender reaches the receiver,
/// and the numbers its statements are named by.
struct Reached<'a> {
    /// The receiver as a send names it (`#name`).
    target: &'a str,
    /// The destinations by which a send of the sender by the SCXML Event
    /// I/O Processor comes to the receiver: its name, where the sender's
    /// binding for it is no causal one, and each route of a causal binding of
    /// the sender whose group's view names it (docs/adr/0214, D17).
    routes: &'a [String],
    /// Whether the receiver follows the sender's journal, so that each fact
    /// the sender says comes to it as well.
    followed: bool,
    /// The discharge's number, and its assumption's.
    suffix: &'a str,
    number: usize,
}

impl Reached<'_> {
    /// Whether `sent` comes to the receiver.
    fn by(&self, sent: &Sent) -> bool {
        (sent.via.is_empty() && self.routes.contains(&sent.to)) || (self.followed && is_fact(sent))
    }

    /// That the send `p_c` of a set of sends comes to the receiver, as the
    /// module of the discharges states it: by one of its routes, or as a
    /// fact of the journal it follows.
    fn stated(&self) -> String {
        let mut ways: Vec<String> = self
            .routes
            .iter()
            .map(|route| format!("p_c.to = {} /\\ p_c.via = \"\"", tla_string(route)))
            .collect();
        if self.followed {
            ways.push(format!(
                "p_c.to = \"\" /\\ p_c.via = {}",
                tla_string(crate::forge::journal::SEND_TYPE)
            ));
        }
        match ways.as_slice() {
            [] => "FALSE".to_string(),
            [one] => one.clone(),
            several => several
                .iter()
                .map(|way| format!("({way})"))
                .collect::<Vec<_>>()
                .join(" \\/ "),
        }
    }
}

/// The statements of the discharge `reached` numbers: what `sender` may
/// send, its guarantee `by` over a set of sends, and that every set the
/// guarantee admits holds no event that comes to the receiver and the
/// assumption excludes.
fn discharging(sender: &Composed, by: &str, reached: &Reached<'_>) -> Result<String, Undischarged> {
    let Reached {
        target,
        suffix,
        number,
        ..
    } = *reached;
    let kept = kept_of(sender, by)?;
    let cond = written_condition(sender, by);
    let mut read = BTreeSet::new();
    let checked = match parse_expression(cond.trim()) {
        Ok(expr) => sends_alone(&expr, &sender.name, &mut read),
        Err(refusal) => Err(refusal.to_string()),
    };
    if let Err(why) = checked {
        return Err(Undischarged::Untranslated(format!("`{by}`: {why}")));
    }
    // What the guarantee is judged over: each send it reads, and each send
    // that comes to the receiver, which the assumption is held to.
    let sends = sender.written.machine.tables.sends.iter().filter(|sent| {
        sent.destination() == target
            || reached.by(sent)
            || read.iter().any(|(destination, event)| {
                sent.destination() == destination && sent.event == *event
            })
    });
    Ok(format!(
        "\\* What `{}` sends that `{by}` reads or that goes to `{target}`, and `{by}`\n\
         \\* over a set of sends: whatever it admits holds no event the assumption\n\
         \\* excludes.\n\
         Alphabet{suffix} == {}\n\n\
         Kept{suffix}(obs) == {kept}\n\n\
         Discharge{suffix} ==\n    \
         \\A p_sent \\in SUBSET Alphabet{suffix} :\n        \
         Kept{suffix}([sent |-> p_sent]) =>\n            \
         (\\A p_c \\in p_sent :\n                \
         ({}) => Assumed{number}(p_c.event))\n\n",
        sender.name,
        alphabet(sends),
        reached.stated()
    ))
}

/// The condition of the guarantee `by` of `sender` as its module states it
/// over the observation; or why no discharge reads it.
fn kept_of<'a>(sender: &'a Composed, by: &str) -> Result<&'a str, Undischarged> {
    let stated = &sender.documents.properties.model;
    match sender
        .written
        .contract
        .kept
        .iter()
        .find(|(req, _)| req == by)
    {
        Some((_, kept)) => Ok(kept.as_str()),
        None if sender
            .written
            .contract
            .kept_order
            .iter()
            .any(|(req, _)| req == by) =>
        {
            Err(Undischarged::Untranslated(format!(
                "`{by}` is a guarantee of the order of sends, read at each send, and it \
                 discharges an assumption that compares counts of what came alone, of the events \
                 that come by the way its sends go (docs/adr/0214, D16)"
            )))
        }
        None => Err(
            match stated.guarantees.iter().find(|known| known.req == by) {
                Some(other) => Undischarged::Untranslated(format!(
                    "`{by}` is written as <sce:{}>, and a guarantee that discharges an \
                     assumption is an <sce:always>, which every observation meets, the first \
                     too",
                    other.form.element()
                )),
                None => no_guarantee(sender, by),
            },
        ),
    }
}

/// Why `by` discharges nothing where the properties of `sender` state no
/// guarantee of that name: it is an invariant of the machine's own state, on
/// which no property of another machine rests (docs/adr/0115, D16), or it is
/// nothing they state.
fn no_guarantee(sender: &Composed, by: &str) -> Undischarged {
    if sender
        .documents
        .properties
        .model
        .invariants
        .iter()
        .any(|known| known.id == by)
    {
        return Undischarged::Undeclared(format!(
            "`{by}` is an invariant of `{}`, of its own state, and a property of another \
             machine rests on none: an assumption is discharged by a guarantee",
            sender.name
        ));
    }
    Undischarged::Undeclared(format!(
        "the properties {} of `{}` guarantee no `{by}`",
        sender.documents.properties.path.display(),
        sender.name
    ))
}

/// The condition of the guarantee `by` of `sender` as its document writes
/// it, an `<sce:always>`, an `<sce:step>` or an `<sce:recurs>` with no
/// `unless`.
fn written_condition<'a>(sender: &'a Composed, by: &str) -> &'a str {
    sender
        .documents
        .properties
        .model
        .guarantees
        .iter()
        .find_map(|known| match &known.form {
            PropertyForm::Always { cond }
            | PropertyForm::Step { cond }
            | PropertyForm::Recurs { cond, unless: None }
                if known.req == by =>
            {
                Some(cond.as_str())
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// The discharges of progress that lead from the member at `from` back to
/// the member at `of`, in the order they lead, where some do: with the
/// discharge of an assumption of `of` by a guarantee of `from` they make a
/// circle, which is that discharge alone where the two are one member
/// (docs/adr/0214, D14). Each of `progress` is the member that assumes an
/// event keeps coming, the member whose guarantee discharges it, and the
/// discharge: a guarantee of progress holds under what its member assumes
/// of progress, so a discharge leads from the member that assumes to the
/// member that guarantees. Searched breadth first, so the circle named is a
/// shortest one.
fn circle<'a>(
    progress: &[(usize, usize, &'a PropertyDischarge)],
    of: usize,
    from: usize,
) -> Option<Vec<&'a PropertyDischarge>> {
    let mut seen = BTreeSet::from([from]);
    let mut came_by: BTreeMap<usize, (usize, &'a PropertyDischarge)> = BTreeMap::new();
    let mut frontier = VecDeque::from([from]);
    while let Some(at) = frontier.pop_front() {
        if at == of {
            let mut around = Vec::new();
            let mut here = at;
            while let Some(&(before, discharge)) = came_by.get(&here) {
                around.push(discharge);
                here = before;
            }
            around.reverse();
            return Some(around);
        }
        for &(assumes, guarantees, discharge) in progress {
            if assumes == at && seen.insert(guarantees) {
                came_by.insert(guarantees, (at, discharge));
                frontier.push_back(guarantees);
            }
        }
    }
    None
}

/// The statements of the discharge of progress `reached` numbers, and the
/// sends its guarantee reads (docs/adr/0214, D14): what `sender` may send,
/// its guarantee `by` that an observation whose sends meet a condition
/// keeps coming, over a set of sends, and that every set of sends the
/// condition admits holds an event that comes to the receiver and the
/// assumption says keeps coming. An event is read by its name, as an
/// assumption reads it, so the send stands for its event with whatever data
/// it carries.
fn kept_sending(
    sender: &Composed,
    by: &str,
    reached: &Reached<'_>,
) -> Result<(String, BTreeSet<(String, String)>), Undischarged> {
    let Reached {
        target,
        suffix,
        number,
        ..
    } = *reached;
    let Some((_, kept)) = sender
        .written
        .contract
        .kept_recurring
        .iter()
        .find(|(req, _)| req == by)
    else {
        let stated = &sender.documents.properties.model;
        return Err(
            match stated.guarantees.iter().find(|known| known.req == by) {
                Some(other) => {
                    let written = match &other.form {
                        PropertyForm::Recurs {
                            unless: Some(_), ..
                        } => "<sce:recurs> with an unless".to_string(),
                        form => format!("<sce:{}>", form.element()),
                    };
                    Undischarged::Untranslated(format!(
                        "`{by}` is written as {written}, and a guarantee that discharges an \
                         event that keeps coming is an <sce:recurs> with no unless: that an \
                         observation whose sends meet its condition keeps coming, which no \
                         other condition lets the machine stop"
                    ))
                }
                None => no_guarantee(sender, by),
            },
        );
    };
    let cond = written_condition(sender, by);
    let mut read = BTreeSet::new();
    let checked = match parse_expression(cond.trim()) {
        Ok(expr) => sends_alone(&expr, &sender.name, &mut read),
        Err(refusal) => Err(refusal.to_string()),
    };
    if let Err(why) = checked {
        return Err(Undischarged::Untranslated(format!("`{by}`: {why}")));
    }
    let sends = sender.written.machine.tables.sends.iter().filter(|sent| {
        sent.destination() == target
            || reached.by(sent)
            || read.iter().any(|(destination, event)| {
                sent.destination() == destination && sent.event == *event
            })
    });
    let text = format!(
        "\\* What `{}` sends that `{by}` reads or that goes to `{target}`, and `{by}`\n\
         \\* over a set of sends: whatever it admits holds an event that comes to\n\
         \\* `{target}` and the assumption says keeps coming.\n\
         Alphabet{suffix} == {}\n\n\
         Kept{suffix}(obs) == {kept}\n\n\
         Progress{suffix} ==\n    \
         \\A p_sent \\in SUBSET Alphabet{suffix} :\n        \
         Kept{suffix}([sent |-> p_sent]) =>\n            \
         \\E p_c \\in p_sent : ({}) /\\ Recurring{number}(p_c.event)\n\n",
        sender.name,
        alphabet(sends),
        reached.stated()
    );
    Ok((text, read))
}

/// Why the channel a send of the member at `sender` that `read` names
/// comes to the member at `of` by is owed no delivery of what it holds, or
/// none where each is (docs/adr/0214, D14): a wire whose binding declares
/// `receipt: durable` delivers what it holds, and a member that follows a
/// journal goes on taking its entries, where its pool takes every entry
/// (docs/adr/0214, D6). A route of a causal group is owed the delivery of
/// each change to each member of its view, which the group's retention and
/// repair promise (D6 and D17). A send by a binding that declares no
/// channel is refused where the deployment is read.
fn uncarried(
    documents: &Documents,
    of: usize,
    sender: usize,
    reached: &Reached<'_>,
    read: &BTreeSet<(String, String)>,
) -> Option<String> {
    let members = &documents.members;
    let (from, to) = (members[sender].name.as_str(), members[of].name.as_str());
    let reads = |destination: &str| read.iter().any(|(known, _)| known == destination);
    let lossy = matches!(
        members[sender].channels.get(to),
        Some(Channel::Wire(promise)) if !promise.durable
    );
    if reads(reached.target) && lossy {
        return Some(format!(
            "the binding of `{from}` for `#{to}` declares no `receipt: durable`: a wire \
             that may drop what it holds is owed no delivery, so that `{from}` keeps sending \
             an event is not that it keeps coming (docs/adr/0214, D6 and D14)"
        ));
    }
    let journal = reached.followed && reads(crate::forge::journal::SEND_TYPE);
    match &members[of].keyed_by {
        Some(field) if journal => Some(format!(
            "`{to}` follows the journal of `{from}` as a pool whose sessions each take the \
             entries of their own key (`sessions.key_from: data.{field}`), so a fact `{from}` \
             keeps saying need not come to any one session (docs/adr/0214, D5 and D14)"
        )),
        _ => None,
    }
}

/// Why a guarantee discharges no assumption over counts where it bounds the
/// sends otherwise than by what had come.
const BOUNDED_BY_WHAT_CAME: &str = "a guarantee that discharges an assumption over counts \
     bounds what the machine sent by what had come to it, each part a sentCount() at most or \
     below a cameCount(), joined by && and ||: it is read where a macrostep ends and the \
     assumption where an event comes, perhaps inside that macrostep, and only a bound of that \
     form still holds of the counts at that moment (docs/adr/0214, D12)";

/// That `expr`, the condition of a guarantee that discharges an assumption
/// over counts, bounds what the machine sent by what had come to it
/// (docs/adr/0214, D12); or why it does not. A part that does keeps holding
/// from the end of a macrostep back to any moment inside it: what was sent
/// then is no more, and what had come when the macrostep began is no more
/// than what had come then.
fn counts_alone(expr: &Expr) -> Result<(), String> {
    match &expr.kind {
        ExprKind::Logical { left, right, .. } => {
            counts_alone(left)?;
            counts_alone(right)
        }
        ExprKind::Bool(_) => Ok(()),
        ExprKind::Binary { op, left, right } => match (op, count_call(left), count_call(right)) {
            (BinOp::Lt | BinOp::LtEq, Some(SENT_COUNT), Some(CAME_COUNT))
            | (BinOp::Gt | BinOp::GtEq, Some(CAME_COUNT), Some(SENT_COUNT)) => Ok(()),
            _ => Err(BOUNDED_BY_WHAT_CAME.to_string()),
        },
        _ => Err(BOUNDED_BY_WHAT_CAME.to_string()),
    }
}

/// What a guarantee that discharges an assumption over counts says of the
/// sender's counts (docs/adr/0214, D12 and D16).
enum Bounding<'a> {
    /// A bound of what was sent by what had come, its condition over
    /// `sentSoFar` and `cameBefore`, which holds at every moment once it
    /// holds where each macrostep ends (D12).
    Count(&'a str),
    /// The order of sends, its condition over the counts at a send
    /// (`p_sent`), read at each send, and the one destination the sends it
    /// compares name (D16).
    Order { kept: &'a str, way: String },
}

/// Why a guarantee of the order of sends that compares sends of two ways
/// discharges nothing.
const ORDER_ONE_WAY: &str = "a guarantee of the order of sends that discharges an assumption \
     compares sends that go by one way, a wire or a journal, since no order holds between two \
     channels (docs/adr/0214, D16)";

/// The condition of the guarantee `by` of `sender` over counts, as its
/// module states it, where it may discharge an assumption over counts
/// (docs/adr/0214, D12 and D16); or why it may not.
fn counted_guarantee<'a>(sender: &'a Composed, by: &str) -> Result<Bounding<'a>, Undischarged> {
    let cond = written_condition(sender, by);
    if let Some((_, kept)) = sender
        .written
        .contract
        .kept_order
        .iter()
        .find(|(req, _)| req == by)
    {
        let expr = parse_expression(cond.trim())
            .map_err(|refusal| Undischarged::Untranslated(format!("`{by}`: {refusal}")))?;
        let mut read = Vec::new();
        sent_counts_read(&expr, &mut read);
        let ways: BTreeSet<&str> = read
            .iter()
            .map(|(destination, _)| destination.as_str())
            .collect();
        let mut ways = ways.into_iter();
        return match (ways.next(), ways.next()) {
            (Some(way), None) => Ok(Bounding::Order {
                kept: kept.as_str(),
                way: way.to_string(),
            }),
            _ => Err(Undischarged::Untranslated(format!(
                "`{by}`: {ORDER_ONE_WAY}"
            ))),
        };
    }
    let kept = kept_of(sender, by)?;
    if !sender.written.contract.kept_counts.contains(by) {
        return Err(Undischarged::Untranslated(format!(
            "`{by}` reads no count, and {BOUNDED_BY_WHAT_CAME}"
        )));
    }
    let expr = parse_expression(cond.trim())
        .map_err(|refusal| Undischarged::Untranslated(format!("`{by}`: {refusal}")))?;
    counts_alone(&expr).map_err(|why| Undischarged::Untranslated(format!("`{by}`: {why}")))?;
    Ok(Bounding::Count(kept))
}

/// A quantity a discharge over counts reads (docs/adr/0214, D12): how many
/// sends of an event a member made to a destination, or how many events of
/// a name came to a member.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Quantity {
    Sent {
        member: usize,
        destination: String,
        event: String,
    },
    Came {
        member: usize,
        event: String,
    },
}

/// The variables a discharge over counts reads, one for each quantity, in
/// the order first read.
#[derive(Debug, Default)]
struct Quantities(Vec<Quantity>);

impl Quantities {
    /// The variable that holds `quantity`.
    fn of(&mut self, quantity: Quantity) -> String {
        let at = match self.0.iter().position(|known| *known == quantity) {
            Some(at) => at,
            None => {
                self.0.push(quantity);
                self.0.len() - 1
            }
        };
        format!("p_n{}", at + 1)
    }

    /// The variables of the counts the member `member` reads, numbered as
    /// its module numbers them: its sends, and what came to it.
    fn of_receiver(&mut self, counted: &Counted, member: usize) -> (Vec<String>, Vec<String>) {
        let sent = self.of_sends(counted, member);
        let came = counted
            .came
            .iter()
            .map(|event| {
                self.of(Quantity::Came {
                    member,
                    event: event.clone(),
                })
            })
            .collect();
        (sent, came)
    }

    /// The variables of the counts of what the member `member` sent that it
    /// reads, numbered as its module numbers them.
    fn of_sends(&mut self, counted: &Counted, member: usize) -> Vec<String> {
        counted
            .sent
            .iter()
            .map(|(destination, event)| {
                self.of(Quantity::Sent {
                    member,
                    destination: destination.clone(),
                    event: event.clone(),
                })
            })
            .collect()
    }

    /// The variable that holds `quantity`, where one does.
    fn known(&self, quantity: &Quantity) -> Option<String> {
        self.0
            .iter()
            .position(|known| known == quantity)
            .map(|at| format!("p_n{}", at + 1))
    }

    /// What each variable holds, one comment line each, as a statement over
    /// them says it.
    fn legend(&self, names: &[&str]) -> String {
        self.0
            .iter()
            .enumerate()
            .map(|(at, quantity)| match quantity {
                Quantity::Sent {
                    member,
                    destination,
                    event,
                } => format!(
                    "\\* p_n{}: the sends `{}` made of `{event}` to `{destination}`.\n",
                    at + 1,
                    names[*member]
                ),
                Quantity::Came { member, event } => format!(
                    "\\* p_n{}: the events `{event}` that came to `{}`.\n",
                    at + 1,
                    names[*member]
                ),
            })
            .collect()
    }

    /// Every variable, each over the counts from 0 to their number, as the
    /// head of a statement over them; nothing where there is none. Each
    /// comparison the statement makes is of two counts, or of a count and
    /// one more than another, so whether it holds depends on how the counts
    /// are ordered alone: every order of that many counts is found among
    /// those values.
    fn bound(&self) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        let names: Vec<String> = (1..=self.0.len()).map(|n| format!("p_n{n}")).collect();
        format!("\\A {} \\in 0..{} : ", names.join(", "), self.0.len())
    }
}

/// Each member, with the destination its sends name, by whose sends an
/// event of a name comes to a member.
type Sources<'a> = dyn Fn(usize, &str) -> Vec<(usize, String)> + 'a;

/// What a discharge over counts is of: the receiver, the counts its
/// assumption reads and the most events that come to it, the sender, and
/// each way the sender's sends bring the receiver events by
/// (docs/adr/0214, D12, D16 and D17), with the members whose bindings name
/// each causal group.
struct Counting<'a> {
    names: &'a [&'a str],
    members: &'a [Member],
    of: usize,
    receiver: &'a Counted,
    most: u32,
    sender: usize,
    ways: Vec<Way<'a>>,
    number: usize,
    suffix: &'a str,
}

/// One way the sends of a member bring another events by
/// (docs/adr/0214, D16): the destination those sends name, the events they
/// bring, why it does not keep the order sent and lose nothing, or none
/// where it does, and the causal group whose route it is, or none where it
/// is no route of one (D17).
struct Way<'a> {
    destination: String,
    events: BTreeSet<&'a str>,
    unkept: Option<String>,
    group: Option<String>,
}

/// The causal group the sends of the member at `from` to `destination` are
/// changes in, by its name: none where `destination` is no route of a
/// binding of that member that declares `delivery: causal`
/// (docs/adr/0214, D6).
fn group_of<'a>(members: &'a [Member], from: usize, destination: &str) -> Option<&'a str> {
    let route = destination.strip_prefix('#')?;
    match members[from].channels.get(route) {
        Some(Channel::Causal(view)) => Some(view.name.as_str()),
        _ => None,
    }
}

/// Why the way `destination` by which the sends of the member at `sender`
/// come to the member at `of` does not keep the order sent and lose
/// nothing, or none where it does (docs/adr/0214, D16): a wire whose
/// binding declares `ordering: required` and `receipt: durable` keeps it,
/// so does the sender's journal where the receiver's pool takes every
/// entry (`JournalService.tla`: a reader takes a session's entries in the
/// order made, each once, and passes none), and so does a route of a causal
/// group (`CausalGroup.tla`: a member is given the changes of one maker in
/// the order made, each once, a change after every one its maker had
/// delivered, D17).
fn unordered(documents: &Documents, of: usize, sender: usize, destination: &str) -> Option<String> {
    let members = &documents.members;
    let (from, to) = (members[sender].name.as_str(), members[of].name.as_str());
    if group_of(members, sender, destination).is_some() {
        return None;
    }
    if destination == crate::forge::journal::SEND_TYPE {
        return members[of].keyed_by.as_ref().map(|field| {
            format!(
                "`{to}` follows the journal of `{from}` as a pool whose sessions each take the \
                 entries of their own key (`sessions.key_from: data.{field}`), so the order \
                 `{from}` says its facts in is not the order any one session takes them in \
                 (docs/adr/0214, D5 and D16)"
            )
        });
    }
    let lacks = match members[sender].channels.get(to) {
        Some(Channel::Wire(promise)) => match (promise.ordered, promise.durable) {
            (true, true) => return None,
            (false, true) => "no `ordering: required`",
            (true, false) => "no `receipt: durable`",
            (false, false) => "neither `ordering: required` nor `receipt: durable`",
        },
        _ => "no wire",
    };
    Some(format!(
        "the binding of `{from}` for `#{to}` declares {lacks}: a wire that may reorder or \
         drop what it holds gives `{to}` what `{from}` sent in another order, so the order \
         `{from}` sends in is not the order `{to}` is given (docs/adr/0214, D6 and D16)"
    ))
}

/// The sends whose count bounds what came of `event` to the member `to`:
/// those of the one member that sends it, by the one way it comes; none
/// where no member sends it, so that it comes from outside the deployment.
fn one_source(
    names: &[&str],
    to: usize,
    event: &str,
    sources: &Sources<'_>,
) -> Result<Option<Quantity>, Undischarged> {
    match sources(to, event).as_slice() {
        [] => Ok(None),
        [(from, destination)] => Ok(Some(Quantity::Sent {
            member: *from,
            destination: destination.clone(),
            event: event.to_string(),
        })),
        several => {
            let named: Vec<String> = several
                .iter()
                .map(|(from, destination)| format!("`{}` by `{destination}`", names[*from]))
                .collect();
            Err(Undischarged::Untranslated(format!(
                "the event `{event}` comes to `{}` from {}, so a count of what came of it is \
                 no count of what one sender sent, which has no translation \
                 (docs/adr/0214, D12)",
                names[to],
                named.join(" and ")
            )))
        }
    }
}

/// The premises of what came to the receiver of a discharge over counts
/// (docs/adr/0214, D12 and D16), each of a count `came` names of the events
/// `receiver` counts: what came of an event, the event `p_e` that comes now
/// with it, is at most what its one sender sent, since a wire forges and
/// repeats nothing (D6). Where `exact` names the sender and the way that
/// keeps order the event comes by, what came of an event that sender alone
/// sends by that way is what it had sent of it, the sender's counts taken
/// where it sent `p_e`; and of an event it sends by another of its ways
/// nothing is said, since no order holds between two ways.
fn came_premises(
    counting: &Counting<'_>,
    came: &[String],
    exact: Option<&str>,
    quantities: &mut Quantities,
    sources: &Sources<'_>,
) -> Result<Vec<String>, Undischarged> {
    let mut holds = Vec::new();
    for (event, variable) in counting.receiver.came.iter().zip(came) {
        let Some(bound) = one_source(counting.names, counting.of, event, sources)? else {
            continue;
        };
        let compared = match (&bound, exact) {
            (
                Quantity::Sent {
                    member,
                    destination,
                    ..
                },
                Some(way),
            ) if *member == counting.sender => {
                if destination != way {
                    continue;
                }
                "="
            }
            _ => "<=",
        };
        let wire = quantities.of(bound);
        holds.push(format!(
            "{variable} + (IF VariantTag(p_e) = {} THEN 1 ELSE 0) {compared} {wire}",
            tla_string(&event_tag(event))
        ));
    }
    Ok(holds)
}

/// The premises of the guarantee over counts of the sender of a discharge
/// over counts (docs/adr/0214, D12), where `bounding` is one: what came to
/// the sender of each event it counts is at most what its one sender sent,
/// and the guarantee holds of the sender's counts. None where the discharge
/// names no guarantee, or one of the order of sends.
fn kept_premises(
    sender: &Composed,
    counting: &Counting<'_>,
    bounding: Option<&Bounding<'_>>,
    quantities: &mut Quantities,
    sources: &Sources<'_>,
) -> Result<Vec<String>, Undischarged> {
    let Some(Bounding::Count(_)) = bounding else {
        return Ok(Vec::new());
    };
    let counted = &sender.written.contract.counted;
    let (sent_by, came_to) = quantities.of_receiver(counted, counting.sender);
    let mut holds = Vec::new();
    for (event, variable) in counted.came.iter().zip(&came_to) {
        if let Some(bound) = one_source(counting.names, counting.sender, event, sources)? {
            let wire = quantities.of(bound);
            holds.push(format!("{variable} <= {wire}"));
        }
    }
    holds.push(format!(
        "CountKept{}(<<{}>>, <<{}>>)",
        counting.suffix,
        sent_by.join(", "),
        came_to.join(", ")
    ));
    Ok(holds)
}

/// The premises of the past of a change the sender makes in the causal group
/// `group` (docs/adr/0214, D17), each of a count `came` names of the events
/// the receiver counts: of an event another member makes in that group, which
/// comes to the sender and the receiver by the one route, what came of it to
/// the receiver before the sender's change is at least what had come of it to
/// the sender as the macrostep that made the change began, since a member is
/// given a change after every change its maker had delivered
/// (`CausalGroup.tla`). Only a count of the sender's that its guarantee reads
/// is stated, `quantities` holding it already.
fn past_premises(
    counting: &Counting<'_>,
    came: &[String],
    group: &str,
    quantities: &Quantities,
    sources: &Sources<'_>,
) -> Result<Vec<String>, Undischarged> {
    let mut holds = Vec::new();
    for (event, variable) in counting.receiver.came.iter().zip(came) {
        let Some(made) = one_source(counting.names, counting.of, event, sources)? else {
            continue;
        };
        let Quantity::Sent {
            member,
            destination,
            ..
        } = &made
        else {
            continue;
        };
        if *member == counting.sender
            || group_of(counting.members, *member, destination) != Some(group)
        {
            continue;
        }
        let Some(before) = quantities.known(&Quantity::Came {
            member: counting.sender,
            event: event.clone(),
        }) else {
            continue;
        };
        if one_source(counting.names, counting.sender, event, sources)?.as_ref() != Some(&made) {
            continue;
        }
        holds.push(format!("{variable} >= {before}"));
    }
    Ok(holds)
}

/// What holds the sends of `sender` to an assumption over counts, and the
/// statements of its obligation (docs/adr/0214, D12): the guarantee `by`,
/// where a discharge names one, or the sender's document alone. The
/// obligation states that at every count the wires and the guarantee allow
/// each event the sender's sends bring the receiver is one the assumption
/// lets come. A wire forges and repeats nothing (D6), so what came of an
/// event, the event that comes now with it, is at most what its one sender
/// sent; what came to the sender likewise; and the guarantee holds of the
/// sender's counts at that moment (D10).
///
/// Where `by` is a guarantee of the order of sends (D16), it is read where
/// the sender sent the event that comes, of the events that come by the way
/// its sends go: that way keeps the order sent and loses nothing, or the
/// discharge does not stand, and the receiver lets no more events come than
/// the sender, or the declaration is refused. Over that way what came
/// before the event is what was sent before it ([`came_premises`]); an
/// event that comes by another way is stated as D12 states it, with no
/// premise of the guarantee.
///
/// Otherwise an event that comes by a route of a causal group (D17) is
/// stated at the sender's counts where it made the change: what came of the
/// sender's changes by that route is what it had made, the guarantee over
/// counts holds there as at every moment, and what came of another member's
/// changes in the group is at least what had come of them to the sender
/// ([`past_premises`]). An event that comes by no such route is stated as
/// D12 states it.
fn counted_by(
    sender: &Composed,
    by: Option<&str>,
    counting: &Counting<'_>,
    sources: &Sources<'_>,
) -> Result<(By, String), Undischarged> {
    let Counting {
        names,
        of,
        receiver,
        number,
        suffix,
        ..
    } = *counting;
    let bounding = by.map(|by| counted_guarantee(sender, by)).transpose()?;
    let mut quantities = Quantities::default();
    let (sent, came) = quantities.of_receiver(receiver, of);
    let mut kept_text = String::new();
    // The events of each part of the statement, with its premises: the
    // events that come by the way an order of sends is read over, and the
    // rest.
    let mut parts: Vec<(BTreeSet<&str>, Vec<String>)> = Vec::new();
    let mut over = String::new();
    match (by, &bounding) {
        (Some(by), Some(Bounding::Order { kept, way })) => {
            let Some(ordered) = counting.ways.iter().find(|known| known.destination == *way) else {
                return Err(Undischarged::Untranslated(format!(
                    "`{by}` compares sends to `{way}`, by which no event of `{}` comes to \
                     `{}`: a guarantee of the order of sends discharges an assumption of the \
                     events that come by the way its sends go (docs/adr/0214, D16)",
                    names[counting.sender], names[of]
                )));
            };
            if counting.most > sender.written.most {
                return Err(Undischarged::Undeclared(format!(
                    "`{}` lets {} events come and `{}` {}: a guarantee of the order of sends \
                     is read where the counts it compares are at most the most events that come \
                     to its machine, and the receiver takes as many sends as its own most, so \
                     the most events that come to the receiver is at most the sender's \
                     (docs/adr/0214, D16)",
                    names[of], counting.most, names[counting.sender], sender.written.most
                )));
            }
            if let Some(why) = &ordered.unkept {
                return Ok((
                    By::Unpromised {
                        by: by.to_string(),
                        why: why.clone(),
                    },
                    String::new(),
                ));
            }
            let mut holds = came_premises(
                counting,
                &came,
                Some(way.as_str()),
                &mut quantities,
                sources,
            )?;
            let sent_by = quantities.of_sends(&sender.written.contract.counted, counting.sender);
            kept_text = format!("OrderKept{suffix}(p_sent) == {kept}\n\n");
            holds.push(format!("OrderKept{suffix}(<<{}>>)", sent_by.join(", ")));
            over = match &ordered.group {
                None => format!(
                    "\\* By `{way}`, which keeps the order sent and loses nothing, what came\n\
                     \\* before the event is what was sent before it, where it was sent\n\
                     \\* (docs/adr/0214, D16).\n"
                ),
                Some(group) => format!(
                    "\\* By `{way}`, a route of the causal group `{group}`, which gives each\n\
                     \\* member the changes of one maker in the order made, none lost, what came\n\
                     \\* before the event is what was sent before it, where it was sent\n\
                     \\* (docs/adr/0214, D16 and D17).\n"
                ),
            };
            parts.push((ordered.events.clone(), holds));
            let rest: BTreeSet<&str> = counting
                .ways
                .iter()
                .filter(|other| other.destination != *way)
                .flat_map(|other| other.events.iter().copied())
                .collect();
            if !rest.is_empty() {
                let holds = came_premises(counting, &came, None, &mut quantities, sources)?;
                parts.push((rest, holds));
            }
        }
        _ => {
            if let Some(Bounding::Count(kept)) = &bounding {
                kept_text = format!("CountKept{suffix}(sentSoFar, cameBefore) == {kept}\n\n");
            }
            // docs/adr/0214, D17: by a route of a causal group the sender's
            // counts are taken where it made the change that comes; what came
            // before it of the sender's changes by that route is what it had
            // made, and of another member's changes in the group at least what
            // had come of them to the sender as its macrostep began.
            for way in &counting.ways {
                let Some(group) = &way.group else {
                    continue;
                };
                let mut holds = came_premises(
                    counting,
                    &came,
                    Some(way.destination.as_str()),
                    &mut quantities,
                    sources,
                )?;
                holds.extend(kept_premises(
                    sender,
                    counting,
                    bounding.as_ref(),
                    &mut quantities,
                    sources,
                )?);
                holds.extend(past_premises(counting, &came, group, &quantities, sources)?);
                over.push_str(&format!(
                    "\\* By `{}`, a route of the causal group `{group}`, which gives each\n\
                     \\* member the changes of one maker in the order made and after its maker's\n\
                     \\* past: what came before the change is what was made before it, and at\n\
                     \\* least what had come to its maker as the macrostep that made it began\n\
                     \\* (docs/adr/0214, D17).\n",
                    way.destination
                ));
                parts.push((way.events.clone(), holds));
            }
            let rest: BTreeSet<&str> = counting
                .ways
                .iter()
                .filter(|way| way.group.is_none())
                .flat_map(|way| way.events.iter().copied())
                .collect();
            if !rest.is_empty() {
                let mut holds = came_premises(counting, &came, None, &mut quantities, sources)?;
                holds.extend(kept_premises(
                    sender,
                    counting,
                    bounding.as_ref(),
                    &mut quantities,
                    sources,
                )?);
                parts.push((rest, holds));
            }
        }
    }
    let bound = quantities.bound();
    let each = |(events, holds): &(BTreeSet<&str>, Vec<String>), indent: &str| {
        let events: Vec<String> = events.iter().map(|event| event_value(event)).collect();
        let holds = if holds.is_empty() {
            "TRUE".to_string()
        } else {
            holds.join(" /\\ ")
        };
        format!(
            "\\A p_e \\in {{{}}} :\n{indent}    \
             {bound}(({holds}) => Assumed{number}(p_e, <<{}>>, <<{}>>))",
            events.join(", "),
            sent.join(", "),
            came.join(", ")
        )
    };
    let stated = match parts.as_slice() {
        [one] => format!("    {}", each(one, "    ")),
        several => several
            .iter()
            .map(|part| format!("    /\\ {}", each(part, "       ")))
            .collect::<Vec<_>>()
            .join("\n"),
    };
    let legend = quantities.legend(names);
    let text = format!(
        "\\* What `{}` sends `{}`, held to an assumption over counts: at every count\n\
         \\* the wires and the guarantee allow, the event that comes is one the\n\
         \\* assumption lets come.\n\
         {over}\
         {legend}\
         {kept_text}\
         Counted{suffix} ==\n\
         {stated}\n\n",
        names[counting.sender], names[of],
    );
    let obligation = format!("Counted{suffix}");
    let by = match by {
        Some(by) => By::Guarantee {
            by: by.to_string(),
            obligation,
        },
        None => By::Document { obligation },
    };
    Ok((by, text))
}

/// Why a guarantee of several machines that holds a send to the data its
/// event carries has no translation by composition.
const JOINED_SENT_WITH_DATA: &str = "it holds a send to the data its event carries, and a \
     property of what several machines hold together reads what each sent by its destination \
     and its event alone: what a guarantee of a machine says of the data a send carries is read \
     of that machine alone (docs/adr/0214, D13)";

/// Why a guarantee of several machines that holds a call of the host to the
/// arguments it carries has no translation by composition.
const JOINED_CALLED_WITH_ARGUMENTS: &str = "it holds a call of the host to the arguments it \
     carries, and a property of what several machines hold together reads what each called by \
     its operation alone: what a guarantee of a machine says of the arguments of a call is read \
     of that machine alone (docs/adr/0214, D13 and the amendment of 2026-12-14)";

/// What a statement of what several members hold together reads of one
/// member's last observation (docs/adr/0214, D13): the states, the sends,
/// by where they go and their event, the calls of the host, by their
/// operation (the amendment of 2026-12-14), and the boolean `<data>` any
/// condition it states reads. The statement ranges over every observation
/// that differs in nothing else, which holds every observation the member
/// makes.
#[derive(Debug, Clone, Default)]
struct Parts {
    states: BTreeSet<String>,
    sends: BTreeSet<(String, String)>,
    calls: BTreeSet<String>,
    data: BTreeSet<String>,
}

impl Parts {
    fn take(&mut self, other: Parts) {
        self.states.extend(other.states);
        self.sends.extend(other.sends);
        self.calls.extend(other.calls);
        self.data.extend(other.data);
    }
}

/// Whether the `<data>` `name` of `member` is a boolean.
fn boolean_data(member: &Composed, name: &str) -> bool {
    member
        .written
        .facts
        .data
        .iter()
        .any(|(id, ty)| id == name && *ty == Ty::Bool)
}

/// The parts of the members' observations `expr`, the condition of a
/// guarantee of several machines that the members' own translation has
/// read, reads, each into the member's place of `parts`; or why it reads
/// one no statement ranges over a finite set of. A state, where a send goes
/// and its event are written as text.
fn joined_parts(
    expr: &Expr,
    names: &[&str],
    composed: &[Composed],
    parts: &mut [Parts],
) -> Result<(), String> {
    let member = |object: &Expr| match &object.kind {
        ExprKind::Ident(name) => names.iter().position(|known| *known == name.as_str()),
        _ => None,
    };
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            if let ExprKind::Member { object, property } = &callee.kind {
                if let Some(at) = member(object) {
                    match (property.text.as_str(), args.as_slice()) {
                        (
                            "In",
                            [Expr {
                                kind: ExprKind::Str(state),
                                ..
                            }],
                        ) => {
                            parts[at].states.insert(state.clone());
                        }
                        (
                            "sent",
                            [Expr {
                                kind: ExprKind::Str(destination),
                                ..
                            }, Expr {
                                kind: ExprKind::Str(event),
                                ..
                            }],
                        ) => {
                            parts[at].sends.insert((destination.clone(), event.clone()));
                        }
                        ("sent", _) => return Err(JOINED_SENT_WITH_DATA.to_string()),
                        (
                            "called",
                            [Expr {
                                kind: ExprKind::Str(operation),
                                ..
                            }],
                        ) => {
                            parts[at].calls.insert(operation.clone());
                        }
                        ("called", _) => return Err(JOINED_CALLED_WITH_ARGUMENTS.to_string()),
                        _ => {}
                    }
                    return Ok(());
                }
            }
            for argument in args {
                joined_parts(argument, names, composed, parts)?;
            }
            Ok(())
        }
        ExprKind::Member { object, property } => {
            // A field of a record a member publishes (`left.slot.number`)
            // reads the `<data>` that holds it; a variant of an enum reads
            // none.
            let Some(at) = member(object) else {
                return joined_parts(object, names, composed, parts);
            };
            let field = property.text.as_str();
            if boolean_data(&composed[at], field) {
                parts[at].data.insert(field.to_string());
                return Ok(());
            }
            Err(format!(
                "`{}.{field}` is a <data> that is no boolean, and a property of what several \
                 machines hold together reads a machine's states, its sends and its boolean \
                 <data>, over which a statement of every observation is finite: the product \
                 judges it at a cutoff (docs/adr/0214, D13)",
                names[at]
            ))
        }
        ExprKind::Unary { operand, .. } => joined_parts(operand, names, composed, parts),
        ExprKind::Logical { left, right, .. } | ExprKind::Binary { left, right, .. } => {
            joined_parts(left, names, composed, parts)?;
            joined_parts(right, names, composed, parts)
        }
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            joined_parts(condition, names, composed, parts)?;
            joined_parts(consequent, names, composed, parts)?;
            joined_parts(alternate, names, composed, parts)
        }
        _ => Ok(()),
    }
}

/// Whether `expr`, a condition of an `<sce:always>` guarantee of `member`,
/// of one of progress (docs/adr/0214, D18) or of an `<sce:step>`, read
/// inside its `previous()` too (D19), reads only what a statement
/// of what several members hold together ranges over: the member's states, its sends by where they go
/// and their event, its boolean `<data>` and the counts of what crossed its
/// interface (docs/adr/0214, D13), each count compared with another count
/// and with nothing else; each part it reads is put into `parts`. A
/// guarantee that reads anything else (the event taken, the data a send
/// carries, an integer `<data>`, an observer, a count compared with a
/// number or summed) is no premise of one: a statement over counts ranges
/// over values up to their number, which holds every order of them, and a
/// comparison of two counts reads their order alone.
fn premise_parts(expr: &Expr, member: &Composed, parts: &mut Parts) -> bool {
    let itself =
        |object: &Expr| matches!(&object.kind, ExprKind::Ident(name) if *name == member.name);
    match &expr.kind {
        ExprKind::Bool(_) => true,
        ExprKind::Ident(name) => {
            let read = boolean_data(member, name);
            if read {
                parts.data.insert(name.clone());
            }
            read
        }
        ExprKind::Member { object, property } => {
            let read = itself(object) && boolean_data(member, &property.text);
            if read {
                parts.data.insert(property.text.clone());
            }
            read
        }
        ExprKind::Call { callee, args } => {
            let called = match &callee.kind {
                ExprKind::Ident(name) => name.as_str(),
                ExprKind::Member { object, property } if itself(object) => property.text.as_str(),
                _ => return false,
            };
            match (called, args.as_slice()) {
                (
                    "In",
                    [Expr {
                        kind: ExprKind::Str(state),
                        ..
                    }],
                ) => {
                    parts.states.insert(state.clone());
                    true
                }
                (
                    "sent",
                    [Expr {
                        kind: ExprKind::Str(destination),
                        ..
                    }, Expr {
                        kind: ExprKind::Str(event),
                        ..
                    }],
                ) => {
                    parts.sends.insert((destination.clone(), event.clone()));
                    true
                }
                (
                    "called",
                    [Expr {
                        kind: ExprKind::Str(operation),
                        ..
                    }],
                ) => {
                    parts.calls.insert(operation.clone());
                    true
                }
                // Only an <sce:step> reads it, and the statement ranges over
                // the observation before as over the last (docs/adr/0214,
                // D19).
                ("previous", [inner]) => premise_parts(inner, member, parts),
                _ => false,
            }
        }
        ExprKind::Binary { op, left, right } => match (count_call(left), count_call(right)) {
            (Some(_), Some(_)) => matches!(
                op,
                BinOp::Lt
                    | BinOp::LtEq
                    | BinOp::Gt
                    | BinOp::GtEq
                    | BinOp::StrictEq
                    | BinOp::StrictNeq
                    | BinOp::LooseEq
                    | BinOp::LooseNeq
            ),
            (None, None) => {
                premise_parts(left, member, parts) && premise_parts(right, member, parts)
            }
            _ => false,
        },
        ExprKind::Unary { operand, .. } => premise_parts(operand, member, parts),
        ExprKind::Logical { left, right, .. } => {
            premise_parts(left, member, parts) && premise_parts(right, member, parts)
        }
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            premise_parts(condition, member, parts)
                && premise_parts(consequent, member, parts)
                && premise_parts(alternate, member, parts)
        }
        _ => false,
    }
}

/// What a statement of what several members hold together is written over
/// (docs/adr/0214, D13): the members' names and modules, and by whose sends
/// an event of a name comes to a member.
struct Together<'a> {
    names: &'a [&'a str],
    composed: &'a [Composed],
    sources: &'a Sources<'a>,
}

impl Together<'_> {
    /// The statement, numbered `number`, that the guarantees of the members
    /// at `read` imply `property`, a guarantee of the deployment, at every
    /// count the wires allow; or why it has no translation.
    ///
    /// It ranges over each member's last observation as far as a condition
    /// reads it, and over every count the members' guarantees read. Each
    /// guarantee of a member holds at every state of the member once it has
    /// made an observation; what came of an event to a member is at most
    /// what its one sender sent, the more so what had come when its
    /// macrostep began, since no wire forges or repeats (docs/adr/0214, D6);
    /// and a comparison of two counts reads their order alone, every order of
    /// that many counts being found among the values up to their number. So
    /// every moment of the deployment at which each member it reads has made
    /// an observation is one the statement ranges over, and where it holds
    /// the guarantee holds at each.
    ///
    /// Of an `<sce:step>` it ranges over each member's observation before
    /// its last besides (docs/adr/0214, D19). That one the member made, so
    /// each of its guarantees that reads no count held of it, and the two
    /// are a step of the member, of which each of its `<sce:step>`
    /// guarantees holds. The counts are those of the last observations
    /// alone: the observations before of two members are of two moments,
    /// which nothing a wire promises holds to each other.
    fn statement(
        &self,
        property: &Property,
        read: &[usize],
        number: usize,
    ) -> Result<(Joined, String), Vec<String>> {
        let Together {
            names,
            composed,
            sources,
        } = *self;
        let place = format!("`{}` (<sce:{}>)", property.req, property.form.element());
        // Each condition the guarantee writes, with whether it stands
        // positive in it (`from` of an <sce:leads-to> does not) and whether
        // it may read the observation before (an <sce:step>'s).
        let mut parsed = Vec::new();
        for (source, positive, previous) in conditions(&property.form) {
            let trimmed = source.trim();
            let expr = parse_expression(trimmed)
                .map_err(|refusal| vec![format!("{place}: `{trimmed}`: {refusal}")])?;
            parsed.push((trimmed, positive, previous, expr));
        }
        let step = matches!(property.form, PropertyForm::Step { .. });
        let readers: Vec<Reader<'_>> = composed
            .iter()
            .enumerate()
            .map(|(at, member)| Reader {
                name: &member.name,
                records: vec![format!("m{}_obs", at + 1)],
                befores: vec![format!("m{}_before.observation", at + 1)],
                whose: format!("the machine `{}`", member.name),
                world: World {
                    facts: &member.written.facts,
                    readable: &member.written.readable,
                    observers: &[],
                    sends: &member.written.machine.tables.sends,
                    payloads: &member.written.machine.tables.payloads,
                    calls: &member.written.machine.tables.calls,
                    call_arguments: &member.written.machine.tables.call_arguments,
                    called: None,
                    carriage: member.written.machine.tables.carriage,
                    named: None,
                    counted: None,
                    sent_counts: SENT_SO_FAR,
                },
            })
            .collect();
        let mut refusals = Vec::new();
        let mut seen = ReadOf::default();
        let mut stated = Vec::with_capacity(parsed.len());
        for (_, _, previous, expr) in &parsed {
            if let Some(text) = condition(
                &readers,
                &[],
                &place,
                expr,
                *previous,
                &mut seen,
                &mut refusals,
            ) {
                stated.push(text);
            }
        }
        if stated.len() < parsed.len() {
            return Err(refusals);
        }
        let mut parts = vec![Parts::default(); composed.len()];
        for (_, _, _, expr) in &parsed {
            joined_parts(expr, names, composed, &mut parts)
                .map_err(|why| vec![format!("{place}: {why}")])?;
        }

        // The guarantees of each member the statement rests on: of its last
        // observation; of an <sce:step>, of the one before it, those that
        // read no count, and of the two, its <sce:step> guarantees
        // (docs/adr/0214, D19).
        let mut premises = Vec::new();
        let mut kept = Vec::with_capacity(read.len());
        let mut earlier = Vec::with_capacity(read.len());
        let mut stepped = Vec::with_capacity(read.len());
        for &at in read {
            let member = &composed[at];
            let contract = &member.written.contract;
            let mut texts = Vec::new();
            let mut before = Vec::new();
            for (req, text) in &contract.kept {
                let Ok(written) = parse_expression(written_condition(member, req).trim()) else {
                    continue;
                };
                let mut own = Parts::default();
                if premise_parts(&written, member, &mut own) {
                    parts[at].take(own);
                    premises.push((at, req.clone()));
                    texts.push(format!("({text})"));
                    if step && !contract.kept_counts.contains(req) {
                        before.push(format!("({text})"));
                    }
                }
            }
            let mut steps = Vec::new();
            let stepping: &[(String, String)] = if step { &contract.kept_step } else { &[] };
            for (req, text) in stepping {
                let Ok(written) = parse_expression(written_condition(member, req).trim()) else {
                    continue;
                };
                let mut own = Parts::default();
                if premise_parts(&written, member, &mut own) {
                    parts[at].take(own);
                    premises.push((at, req.clone()));
                    steps.push(format!("({text})"));
                }
            }
            kept.push(texts);
            earlier.push(before);
            stepped.push(steps);
        }

        // docs/adr/0214, D18: of a guarantee of progress, each guarantee of
        // progress of a member it reads whose conditions read only what the
        // statement ranges over; of an <sce:recurs>, no <sce:leads-to> of a
        // member, which says nothing of a condition's coming again.
        let leads = matches!(property.form, PropertyForm::LeadsTo { .. });
        let progress = leads || matches!(property.form, PropertyForm::Recurs { .. });
        let mut candidates: Vec<(usize, &str, &Progress)> = Vec::new();
        let rested: &[usize] = if progress { read } else { &[] };
        for &at in rested {
            let member = &composed[at];
            for (req, kept) in &member.written.contract.kept_progress {
                if !leads && matches!(kept, Progress::LeadsTo { .. }) {
                    continue;
                }
                let Some(form) = member
                    .documents
                    .properties
                    .model
                    .guarantees
                    .iter()
                    .find(|known| known.req == *req)
                    .map(|known| &known.form)
                else {
                    continue;
                };
                let mut own = Parts::default();
                let whole = conditions(form).into_iter().all(|(source, _, _)| {
                    parse_expression(source.trim())
                        .is_ok_and(|expr| premise_parts(&expr, member, &mut own))
                });
                if whole {
                    parts[at].take(own);
                    candidates.push((at, req.as_str(), kept));
                }
            }
        }

        // The counts each member's guarantees read, numbered as its module
        // numbers them, and what the wires allow of them: what had come of an
        // event to a member is at most what its one sender sent, where the
        // statement reads that sender's count too.
        let mut quantities = Quantities::default();
        let counts: Vec<(Vec<String>, Vec<String>)> = read
            .iter()
            .map(|&at| quantities.of_receiver(&composed[at].written.contract.counted, at))
            .collect();
        let mut holds = Vec::new();
        for (&at, (_, came)) in read.iter().zip(&counts) {
            let counted = &composed[at].written.contract.counted;
            for (event, variable) in counted.came.iter().zip(came) {
                if let [(from, destination)] = sources(at, event.as_str()).as_slice() {
                    let wire = Quantity::Sent {
                        member: *from,
                        destination: destination.clone(),
                        event: event.clone(),
                    };
                    if let Some(sent) = quantities.known(&wire) {
                        holds.push(format!("{variable} <= {sent}"));
                    }
                }
            }
        }

        let records: Vec<String> = read.iter().map(|at| format!("m{}_obs", at + 1)).collect();
        // Of an <sce:step>, each member's observation before its last, as
        // the record of the member's module holds it.
        let befores: Vec<String> = read
            .iter()
            .map(|at| format!("m{}_before", at + 1))
            .collect();
        let parameters: Vec<String> = records
            .iter()
            .zip(&befores)
            .flat_map(|(record, before)| {
                std::iter::once(record.clone()).chain(step.then(|| before.clone()))
            })
            .chain((1..=quantities.0.len()).map(|n| format!("p_n{n}")))
            .collect();
        let parameters = parameters.join(", ");
        let header = if progress {
            "\\* at every count the wires allow, a guarantee of progress of one of them\n\
             \\* implies it (docs/adr/0214, D18).\n"
        } else if step {
            "\\* of each one's last observation and the one before it, at every count the\n\
             \\* wires allow, it holds (docs/adr/0214, D19).\n"
        } else {
            "\\* at every count the wires allow, it holds (docs/adr/0214, D13).\n"
        };
        let mut text = format!(
            "\\* `{}`, which reads {}: wherever the guarantees of those members hold,\n\
             {header}{}",
            property.req,
            read.iter()
                .map(|at| format!("`{}`", names[*at]))
                .collect::<Vec<_>>()
                .join(" and "),
            quantities.legend(names)
        );
        let conjoined = |texts: &[String]| {
            if texts.is_empty() {
                "TRUE".to_string()
            } else {
                texts.join(" /\\ ")
            }
        };
        for (index, &at) in read.iter().enumerate() {
            let (sent, came) = &counts[index];
            let (record, before) = (&records[index], &befores[index]);
            let operator = format!("Joined{number}Kept{}", at + 1);
            text.push_str(&format!(
                "{operator}(obs, sentSoFar, cameBefore) == {}\n\n",
                conjoined(&kept[index])
            ));
            holds.push(format!(
                "{operator}({record}, <<{}>>, <<{}>>)",
                sent.join(", "),
                came.join(", ")
            ));
            if step {
                let operator = format!("Joined{number}Before{}", at + 1);
                text.push_str(&format!(
                    "{operator}(obs) == {}\n\n",
                    conjoined(&earlier[index])
                ));
                holds.push(format!("{operator}({before}.observation)"));
                let operator = format!("Joined{number}Step{}", at + 1);
                text.push_str(&format!(
                    "{operator}(obs, before) == {}\n\n",
                    conjoined(&stepped[index])
                ));
                holds.push(format!("{operator}({record}, {before})"));
            }
        }
        // The conditions of each guarantee of progress the statement may
        // rest on, over its member's observation, and as each is read of
        // that member's last observation.
        let mut applied = Vec::with_capacity(candidates.len());
        for (j, (at, req, kept)) in candidates.iter().enumerate() {
            let record = format!("m{}_obs", at + 1);
            let operator = |part: &str| format!("Joined{number}{part}{}", j + 1);
            text.push_str(&format!(
                "\\* {}: `{req}` of `{}`.\n",
                operator("Through"),
                names[*at]
            ));
            let mut define = |part: &str, condition: &str| {
                let name = operator(part);
                text.push_str(&format!("{name}(obs) == {condition}\n\n"));
                format!("{name}({record})")
            };
            applied.push(match kept {
                Progress::Recurs { cond, unless } => Progress::Recurs {
                    cond: define("Recurs", cond),
                    unless: unless.as_deref().map(|unless| define("Unless", unless)),
                },
                Progress::LeadsTo { from, to } => Progress::LeadsTo {
                    from: define("From", from),
                    to: define("To", to),
                },
            });
        }
        let domains: Vec<String> = read
            .iter()
            .zip(records.iter().zip(&befores))
            .flat_map(|(&at, (record, before))| {
                let member = &composed[at];
                let own = &parts[at];
                let states: Vec<String> =
                    own.states.iter().map(|state| tla_string(state)).collect();
                let sends = member.written.machine.tables.sends.iter().filter(|sent| {
                    own.sends.iter().any(|(destination, event)| {
                        sent.destination() == destination && sent.event == *event
                    })
                });
                let mut fields = vec![
                    format!("conf : SUBSET {{{}}}", states.join(", ")),
                    format!("sent : SUBSET {}", alphabet(sends)),
                ];
                // docs/adr/0214, the amendment of 2026-12-14: each call of the
                // host read, by its operation alone, which stands for the call
                // with whatever it carries.
                if !own.calls.is_empty() {
                    let calls: Vec<String> = own
                        .calls
                        .iter()
                        .map(|operation| call_value(operation.as_str()))
                        .collect();
                    fields.push(format!("called : SUBSET {{{}}}", calls.join(", ")));
                }
                if !own.data.is_empty() {
                    let data: Vec<String> = own
                        .data
                        .iter()
                        .map(|id| format!("{id} : BOOLEAN"))
                        .collect();
                    fields.push(format!("data : [{}]", data.join(", ")));
                }
                let fields = fields.join(", ");
                let mut domain = vec![format!("{record} \\in [{fields}]")];
                if step {
                    domain.push(format!("{before} \\in [observation : [{fields}]]"));
                }
                domain
            })
            .collect();
        let admitted = format!("Joined{number}Admitted");
        text.push_str(&format!(
            "{admitted}({parameters}) ==\n    {}\n\n",
            if holds.is_empty() {
                "TRUE".to_string()
            } else {
                holds.join(" /\\ ")
            }
        ));
        let implied = |condition: &str| {
            format!(
                "\\A {} :\n        {}{admitted}({parameters}) => ({condition})",
                domains.join(", "),
                quantities.bound()
            )
        };
        let obligation = format!("Joined{number}");
        let mut through = Vec::with_capacity(candidates.len());
        for (j, ((at, req, _), applied)) in candidates.iter().zip(&applied).enumerate() {
            let operator = format!("{obligation}Through{}", j + 1);
            text.push_str(&format!(
                "{operator} ==\n    {}\n\n",
                implied(&through_goal(leads, &stated, applied))
            ));
            through.push(Through {
                member: *at,
                req: req.to_string(),
                obligation: operator,
            });
        }
        let whole = if !progress {
            implied(&stated[0])
        } else if through.is_empty() {
            "FALSE".to_string()
        } else {
            through
                .iter()
                .map(|known| known.obligation.as_str())
                .collect::<Vec<_>>()
                .join(" \\/ ")
        };
        text.push_str(&format!("{obligation} ==\n    {whole}\n\n"));

        // docs/adr/0115, D15: each part made stronger in turn; of a guarantee
        // of progress, through each guarantee of progress it may rest on.
        let mut strengthened = Vec::new();
        let mut numbered = 0;
        for (at_condition, (trimmed, positive, previous, expr)) in parsed.iter().enumerate() {
            let mut found = Vec::new();
            atoms(expr, trimmed, *positive, &mut found);
            for (at, atom) in found.iter().enumerate() {
                numbered += 1;
                let stronger = strengthen(expr, at, *positive);
                let mut unread = Vec::new();
                let Some(stronger) = condition(
                    &readers,
                    &[],
                    &place,
                    &stronger,
                    *previous,
                    &mut seen,
                    &mut unread,
                ) else {
                    continue;
                };
                let mut made = stated.clone();
                made[at_condition] = stronger;
                let statement = if !progress {
                    implied(&made[0])
                } else if applied.is_empty() {
                    continue;
                } else {
                    applied
                        .iter()
                        .map(|applied| {
                            format!("({})", implied(&through_goal(leads, &made, applied)))
                        })
                        .collect::<Vec<_>>()
                        .join(" \\/ ")
                };
                let operator = format!("{obligation}Stronger{numbered}");
                text.push_str(&format!("{operator} ==\n    {statement}\n\n"));
                strengthened.push(Strengthened {
                    part: atom.part.clone(),
                    by: !atom.positive,
                    operator,
                    from: None,
                });
            }
        }
        Ok((
            Joined {
                req: property.req.clone(),
                form: property.form.element(),
                members: read.to_vec(),
                premises,
                obligation,
                strengthened,
                through,
            },
            text,
        ))
    }
}

/// What a guarantee of progress of several machines, whose conditions are
/// `stated` (an `<sce:leads-to>`'s `from` and `to` where `leads`, an
/// `<sce:recurs>`'s condition and `unless` otherwise), asks of the moments
/// the premises hold at through the guarantee of progress of a member
/// `applied`, as it is read of that member's last observation
/// (docs/adr/0214, D18):
///
/// - an `<sce:recurs>` through an `<sce:recurs>`: where the member's
///   condition holds, the guarantee's does, and where the member's `unless`
///   holds, the guarantee's does, which is `FALSE` where it writes none;
/// - an `<sce:leads-to>` through an `<sce:recurs>`: where the member's
///   condition or its `unless` holds, `to` does;
/// - an `<sce:leads-to>` through an `<sce:leads-to>`: where `from` holds,
///   the member's `from` does, and where the member's `to` holds, `to`
///   does.
fn through_goal(leads: bool, stated: &[String], applied: &Progress) -> String {
    match applied {
        Progress::Recurs { cond, unless } => {
            let (goal, otherwise) = if leads {
                (stated[1].as_str(), stated[1].as_str())
            } else {
                (
                    stated[0].as_str(),
                    stated.get(1).map_or("FALSE", String::as_str),
                )
            };
            let mut asked = format!("({cond} => ({goal}))");
            if let Some(unless) = unless {
                asked.push_str(&format!(" /\\ ({unless} => ({otherwise}))"));
            }
            asked
        }
        Progress::LeadsTo { from, to } => {
            format!("(({}) => {from}) /\\ ({to} => ({}))", stated[0], stated[1])
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::super::deployment::{CausalView, Promise};
    use super::*;
    use crate::forge::model::{ForgeDocument, PropertiesModel};
    use crate::formal::document_model::Reading;
    use crate::formal::properties::{read_subject, Subject};

    /// docs/adr/0156, D17: a variant of an enum a member imports reads no
    /// machine, and `len()` and a field of a record read the member they
    /// are of, so a guarantee that reads one member through them is kept by
    /// that member alone. Turns red if `Alias.variant` is read as a member,
    /// `len()` is refused, or a field of a record is refused as a member of
    /// what is no machine.
    #[test]
    fn a_variant_a_length_and_a_field_read_the_member_they_are_of() {
        let names = ["left", "right"];
        let aliases = BTreeSet::from(["Mode"]);
        for (source, expected) in [
            ("right.mode === Mode.busy", BTreeSet::from([1])),
            ("len(left.holder) <= 3", BTreeSet::from([0])),
            ("left.slot.number <= 2", BTreeSet::from([0])),
        ] {
            let expr = parse_expression(source).expect("the condition parses");
            let mut read = BTreeSet::new();
            machines_read(&expr, &names, &aliases, &mut read).expect(source);
            assert_eq!(read, expected, "{source}");
        }
        let expr = parse_expression("left.mode === Kind.busy").expect("the condition parses");
        let refused = machines_read(&expr, &names, &aliases, &mut BTreeSet::new())
            .expect_err("Kind is no alias and no member");
        assert!(
            refused.starts_with("`Kind` is no member the exploration names"),
            "{refused}"
        );
    }

    /// A document of the fixture the properties judge is run on.
    fn fixture(name: &str) -> PathBuf {
        Path::new(crate::PACKAGE_DIR)
            .join("tests/fixtures/formal_properties")
            .join(name)
    }

    /// The documents of the deployment `properties` are of, read with
    /// `exploration`.
    fn read(properties: &str, exploration: &str) -> Documents {
        match read_subject(
            &fixture(properties),
            &fixture(exploration),
            Reading::default(),
        ) {
            Ok(Subject::Deployment(documents)) => *documents,
            other => panic!(
                "the documents of a deployment, and not {:?}",
                other.map(|_| "those of one machine")
            ),
        }
    }

    /// The yard's properties, read with `exploration`.
    fn yard(exploration: &str) -> Documents {
        read("guard_properties.scxml", exploration)
    }

    /// A properties document named `name` whose body is `body`.
    fn properties(name: &str, body: &str) -> (String, PropertiesModel) {
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="{name}">
            {body}
            </scxml>"#
        );
        let parsed = crate::forge::parser::parse_forge_with_imports(
            &text,
            crate::DocumentLabel::symmetric(name),
        )
        .expect("the document parses")
        .expect("a forge document")
        .document;
        let ForgeDocument::Properties(model) = parsed else {
            panic!("a properties document");
        };
        (text, model)
    }

    const CONTRACTS: &str = r#"<sce:deployment src="guard_deploy.yaml"/>
        <sce:contract machine="post" properties="guard_post_properties.scxml"/>
        <sce:contract machine="gate" properties="guard_gate_properties.scxml"/>"#;

    const DISCHARGES: &str = r#"<sce:discharge assume="POST-ENV-1" of="post" by="GATE-1" from="gate"/>
        <sce:discharge assume="GATE-ENV-1" of="gate" by="POST-1" from="post"/>"#;

    /// The yard judged by composition, its properties stating `body` after
    /// the two contracts.
    fn argued(body: &str) -> Documents {
        let mut documents = yard("guard_composed_exploration.scxml");
        let (text, model) = properties("guard_properties", &format!("{CONTRACTS}{body}"));
        documents.properties.model = model;
        documents.properties.text = text;
        documents
    }

    /// The yard judged by composition with the two discharges, its
    /// properties guaranteeing `guarantees`.
    fn guaranteeing(guarantees: &str) -> Documents {
        argued(&format!(
            "{DISCHARGES}<sce:guarantee>{guarantees}</sce:guarantee>"
        ))
    }

    /// The yard judged by composition, the member at `member` judged alone
    /// by a contract of the machine `machine` that states `body`.
    fn contracted(member: usize, machine: &str, body: &str) -> Documents {
        recontracted(
            yard("guard_composed_exploration.scxml"),
            member,
            machine,
            body,
        )
    }

    /// `documents`, the member at `member` judged alone by a contract of the
    /// machine `machine` that states `body`.
    fn recontracted(
        mut documents: Documents,
        member: usize,
        machine: &str,
        body: &str,
    ) -> Documents {
        let (text, model) = properties(
            "guard_contract",
            &format!(r#"<sce:machine src="{machine}"/>{body}"#),
        );
        let contract = documents.members[member]
            .contract
            .as_mut()
            .expect("the member's contract");
        contract.properties.model = model;
        contract.properties.text = text;
        documents
    }

    fn untranslated(documents: &Documents) -> Vec<String> {
        match write(documents) {
            Err(FormalError::NoTranslation { refusals, .. }) => refusals,
            other => panic!(
                "no translation, and not {:?}",
                other.map(|_| "a composition")
            ),
        }
    }

    fn undeclared(documents: &Documents) -> Vec<String> {
        match write(documents) {
            Err(FormalError::Declaration { problems, .. }) => problems,
            other => panic!(
                "a declaration's problems, and not {:?}",
                other.map(|_| "a composition")
            ),
        }
    }

    /// docs/adr/0214, D9: composed, each member is written as the module it
    /// is judged alone by, its contract's properties with each guarantee of
    /// the deployment that reads it after them, read by the name the
    /// deployment gives it; a member the properties name no contract for is
    /// written with what reads it alone. Turns red if a guarantee of the
    /// deployment is placed on another machine than the one it reads, or on
    /// none, a contract's own properties are dropped or follow the
    /// deployment's, or a machine is no longer read by its name.
    #[test]
    fn each_guarantee_of_a_deployment_is_kept_by_the_machine_it_reads() {
        let written = write(&yard("guard_composed_exploration.scxml")).expect("a composition");
        // A member's name, its assumptions, its guarantees and the guarantees
        // of the deployment placed on it.
        type MemberAsWritten<'a> = (&'a str, Vec<&'a str>, Vec<&'a str>, Vec<&'a str>);
        let members: Vec<MemberAsWritten> = written
            .members
            .iter()
            .map(|member| {
                (
                    member.name.as_str(),
                    member
                        .written
                        .assumptions
                        .iter()
                        .map(String::as_str)
                        .collect(),
                    member
                        .written
                        .guarantees
                        .iter()
                        .map(|guarantee| guarantee.req.as_str())
                        .collect(),
                    member.placed.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        assert_eq!(
            members,
            [
                (
                    "post",
                    vec!["POST-ENV-1"],
                    vec!["POST-1", "GUARD-1"],
                    vec!["GUARD-1"]
                ),
                (
                    "gate",
                    vec!["GATE-ENV-1"],
                    vec!["GATE-1", "GUARD-2"],
                    vec!["GUARD-2"]
                ),
                ("bell", vec![], vec![], vec![]),
            ]
        );
        assert_eq!(
            written.guarantees,
            [
                Kept::Alone(Placed {
                    req: "GUARD-1".to_string(),
                    form: "always",
                    member: 0
                }),
                Kept::Alone(Placed {
                    req: "GUARD-2".to_string(),
                    form: "always",
                    member: 1
                }),
            ]
        );
        // The post's module states the deployment's guarantee of the post's
        // own observation.
        let post = &written.members[0].written.text;
        let stated = post
            .split("\\* GUARD-1\nGuarantee2 ==\n")
            .nth(1)
            .and_then(|after| after.lines().next())
            .unwrap_or_else(|| panic!("no GUARD-1 as the second guarantee in\n{post}"));
        assert!(
            stated.contains("\"shut\" \\in obs.conf") && !stated.contains("post"),
            "{stated}"
        );
    }

    /// docs/adr/0261, D3: a member whose child sends to a peer is refused by
    /// name, each peer of it: the member is judged alone, and what the child
    /// sends comes to no other member. Turns red if the composition is
    /// written, where nothing would say the sends are lost.
    #[test]
    fn a_member_whose_child_sends_to_a_peer_is_refused_by_name() {
        let placard = super::super::read(
            &fixture("placard_properties.scxml"),
            &fixture("placard_exploration.scxml"),
            Reading::default(),
        )
        .expect("the placard's documents");
        let mut yard = yard("guard_composed_exploration.scxml");
        let bell = &mut yard.members[2];
        bell.documents.machine = placard.machine;
        bell.documents.exploration = placard.exploration;
        bell.documents.children = placard.children;
        // The yard's properties count the events that come.
        bell.documents.exploration.model.most = Some(3);
        let refused = untranslated(&yard);
        assert_eq!(refused.len(), 2, "{refused:#?}");
        for peer in ["#journal", "#people"] {
            assert!(
                refused.iter().any(|refusal| refusal
                    .starts_with("the child `list` of `bell` sends to ")
                    && refusal.contains(&format!("`{peer}`"))),
                "{peer}: {refused:#?}"
            );
        }
    }

    /// docs/adr/0214, D9: the module of the discharges states, for each
    /// assumption a discharge names, the condition each event that comes
    /// meets; for each sender a discharge names a guarantee of, what it may
    /// send, the guarantee over a set of sends, and that every set the
    /// guarantee admits holds no event to the receiver the assumption
    /// excludes; for a sender no discharge names a guarantee of, that its
    /// document makes no such send; and that the assumption excludes no
    /// event its machine's exploration gives that no member sends. Turns
    /// red if a discharge is stated of another sender or another
    /// assumption, the guarantee is read of more than a set of sends, the
    /// bell is left out of what holds the gate's assumption, or an event a
    /// member sends is still counted as one from outside the deployment.
    #[test]
    fn each_discharge_is_an_implication_over_what_the_sender_may_send() {
        let written = write(&yard("guard_composed_exploration.scxml")).expect("a composition");
        let guarantee = |by: &str, obligation: &str| By::Guarantee {
            by: by.to_string(),
            obligation: obligation.to_string(),
        };
        assert_eq!(
            written.assumptions,
            [
                Discharged {
                    req: "POST-ENV-1".to_string(),
                    of: 0,
                    senders: vec![Sender {
                        name: "gate".to_string(),
                        member: Some(1),
                        by: guarantee("GATE-1", "Discharge1x2"),
                    }],
                    outside: Some("Outside1".to_string()),
                    progress: false,
                },
                Discharged {
                    req: "GATE-ENV-1".to_string(),
                    of: 1,
                    senders: vec![
                        Sender {
                            name: "post".to_string(),
                            member: Some(0),
                            by: guarantee("POST-1", "Discharge2x1"),
                        },
                        Sender {
                            name: "bell".to_string(),
                            member: Some(2),
                            by: By::Document {
                                obligation: "Silent2x3".to_string(),
                            },
                        },
                    ],
                    outside: Some("Outside2".to_string()),
                    progress: false,
                },
            ]
        );
        assert_eq!(written.module, "guard_propertiesDischarge");
        let text = &written.text;
        assert!(
            text.starts_with("---- MODULE guard_propertiesDischarge ----\n")
                && text.ends_with("====\n"),
            "{text}"
        );
        for expected in [
            "EXTENDS Effects\n\nVARIABLE sce_checked\n\nDischargeInit == sce_checked = TRUE\n\n\
             DischargeNext == UNCHANGED sce_checked\n\n\
             DischargeSpec == DischargeInit /\\ [][DischargeNext]_sce_checked\n\n",
            "Alphabet1x2 == {[to |-> \"#post\", via |-> \"\", event |-> \
             Variant(\"Ev_post_2erevoke\", UNIT)]}\n",
            "Discharge1x2 ==\n    \\A p_sent \\in SUBSET Alphabet1x2 :\n        \
             Kept1x2([sent |-> p_sent]) =>\n            (\\A p_c \\in p_sent :\n                \
             (p_c.to = \"#post\" /\\ p_c.via = \"\") => Assumed1(p_c.event))\n",
            "Alphabet2x1 == {[to |-> \"#gate\", via |-> \"\", event |-> \
             Variant(\"Ev_gate_2ecomplaint\", UNIT)]}\n",
            "Discharge2x1 ==\n    \\A p_sent \\in SUBSET Alphabet2x1 :\n        \
             Kept2x1([sent |-> p_sent]) =>\n            (\\A p_c \\in p_sent :\n                \
             (p_c.to = \"#gate\" /\\ p_c.via = \"\") => Assumed2(p_c.event))\n",
            "Alphabet2x3 == {[to |-> \"#gate\", via |-> \"\", event |-> \
             Variant(\"Ev_gate_2echecked\", UNIT)]}\n",
            "Silent2x3 == \\A p_c \\in Alphabet2x3 : Assumed2(p_c.event)\n",
            "Outside1 == \\A p_e \\in {Variant(\"Ev_post_2ekicked\", UNIT)} : Assumed1(p_e)\n",
            "Outside2 == \\A p_e \\in {} : Assumed2(p_e)\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let line = |starts: &str| {
            text.lines()
                .find(|line| line.starts_with(starts))
                .unwrap_or_else(|| panic!("no line that starts {starts:?} in\n{text}"))
        };
        // The assumption reads the event that comes by its name, and the
        // guarantee what a set of sends holds, by the tag of each event.
        let assumed = line("Assumed1(e) == ");
        assert!(
            assumed.contains("Variant(VariantTag(e), UNIT) # Variant(\"Ev_post_2erevoke\", UNIT)"),
            "{assumed}"
        );
        let kept = line("Kept2x1(obs) == ");
        assert!(
            kept.contains(" \\in obs.sent : ")
                && kept.contains("VariantTag(")
                && kept.contains("\"Ev_gate_2ecomplaint\"")
                && !kept.contains("obs.conf")
                && !kept.contains("obs.data"),
            "{kept}"
        );
        let config = written.config("Discharge2x1");
        assert!(
            config.starts_with("SPECIFICATION DischargeSpec\n")
                && config.ends_with("INVARIANT\n    Discharge2x1\nCHECK_DEADLOCK FALSE\n"),
            "{config}"
        );
    }

    /// docs/adr/0214, D9: an assumption a discharge names is held to every
    /// machine of the deployment that binds its machine, a member or not: a
    /// machine the exploration names no member for is read by nothing, and
    /// the assumption stands discharged for no one. Turns red if a machine
    /// that binds the receiver and is no member is passed over.
    #[test]
    fn a_machine_that_is_no_member_discharges_nothing() {
        let written = write(&yard("guard_composed_pair_exploration.scxml")).expect("a composition");
        let gate = &written.assumptions[1];
        assert_eq!(gate.req, "GATE-ENV-1");
        let senders: Vec<(&str, Option<usize>)> = gate
            .senders
            .iter()
            .map(|sender| (sender.name.as_str(), sender.member))
            .collect();
        assert_eq!(senders, [("post", Some(0)), ("bell", None)]);
        assert_eq!(
            gate.senders[1].by,
            By::Nothing {
                why: "the machine `bell` of the deployment binds `gate` and is no member the \
                      exploration names, so what it sends `gate` is read by nothing"
                    .to_string()
            }
        );
        // Nothing binds the post but the gate.
        assert_eq!(written.assumptions[0].senders.len(), 1);
    }

    /// docs/adr/0214, D9, D13 and D18: what a guarantee of a deployment
    /// cannot say by composition is refused by name. Turns red if a
    /// state that stays reachable is judged of a machine alone, a name is
    /// read of no machine or of a machine that is no member, an assumption
    /// is taken on the deployment's own properties, a condition that reads
    /// no machine passes for nothing, or a guarantee takes the name of one
    /// its machine states.
    #[test]
    fn what_composition_cannot_say_of_a_deployment_is_refused_by_name() {
        let always = |cond: &str| format!(r#"<sce:always req="GUARD-1" cond="{cond}"/>"#);
        let place = "`GUARD-1` (<sce:always>)";
        for (guarantees, refusal) in [
            (
                r#"<sce:possible req="GUARD-3" cond="post.In('standing')"/>"#.to_string(),
                "`GUARD-3` (<sce:possible>): a state that stays reachable, which has no \
                 translation by composition: a machine judged alone is given every event its \
                 peers may send it, so a state it reaches alone it may not reach among them; the \
                 product judges it at a cutoff (docs/adr/0214, D9)"
                    .to_string(),
            ),
            (
                always("!In('shut')"),
                format!("{place}: {}", call_of_no_machine("In")),
            ),
            (
                always("reason &lt; 2"),
                format!("{place}: {}", data_of_no_machine("reason")),
            ),
            (
                always("!tower.In('shut')"),
                format!(
                    "{place}: `tower` is no member the exploration names, whose members are \
                     `post`, `gate`, `bell`"
                ),
            ),
            (
                always("_event.name != 'post.revoke'"),
                format!("{place}: {EVENT_OF_ONE_MACHINE}"),
            ),
        ] {
            let refusals = untranslated(&guaranteeing(&guarantees));
            assert!(
                refusals.contains(&refusal),
                "missing {refusal:?} in {refusals:?}"
            );
        }
        let assumed = untranslated(&argued(&format!(
            r#"{DISCHARGES}<sce:assume><sce:always req="GUARD-ENV-1"
                cond="_event.name != 'post.revoke'"/></sce:assume>
            <sce:guarantee>{}</sce:guarantee>"#,
            always("!post.In('shut')")
        )));
        assert!(
            assumed.iter().any(
                |refusal| refusal.starts_with("<sce:assume> on the properties of a deployment")
            ),
            "{assumed:?}"
        );
        match write(&guaranteeing(&always("1 &lt; 2"))) {
            Err(FormalError::PropertyRefused { refusals, .. }) => assert_eq!(
                refusals,
                [format!(
                    "{place}: its condition reads no machine of the deployment, so it passes \
                     for nothing"
                )]
            ),
            other => panic!(
                "a property refused, and not {:?}",
                other.map(|_| "a composition")
            ),
        }
        let taken = undeclared(&guaranteeing(
            r#"<sce:always req="POST-1" cond="!post.In('shut')"/>"#,
        ));
        assert_eq!(taken.len(), 1, "{taken:?}");
        assert!(
            taken[0].starts_with(
                "the guarantee `POST-1` reads the machine `post`, whose own properties "
            ) && taken[0].ends_with("guard_post_properties.scxml state a property of that name"),
            "{taken:?}"
        );
        let mut unnamed = yard("guard_composed_exploration.scxml");
        unnamed.properties.model.name = "guard-properties".to_string();
        assert_eq!(
            undeclared(&unnamed),
            [
                "the module of the discharges would be named `guard-propertiesDischarge`, after \
              the properties document, which is no name a TLA+ module of the judge may have"
            ]
        );
    }

    /// docs/adr/0214, D9: a discharge names an assumption of the event that
    /// comes and a guarantee over what its machine sent alone, each as the
    /// two contracts state them. Turns red if an event that keeps coming is
    /// discharged by a guarantee of safety, a guarantee that reads a state
    /// or the data a send carries, or one of another form, is taken to
    /// discharge, a name neither contract states is passed over, or a
    /// machine that sends the receiver nothing is said to discharge.
    #[test]
    fn a_discharge_is_of_an_assumption_and_a_guarantee_that_can_be_composed() {
        let of_post = "the discharge of `POST-ENV-1` of `post` by `GATE-1` of `gate`";
        let stated = |body: &str| {
            format!(
                r#"<sce:assume><sce:always req="GATE-ENV-1"
                    cond="_event.name != 'gate.complaint'"/></sce:assume>
                <sce:guarantee>{body}</sce:guarantee>"#
            )
        };
        for (guarantee, why) in [
            (
                r#"<sce:always req="GATE-1" cond="!sent('#post', 'post.revoke') || In('open')"/>"#,
                format!("`GATE-1`: {MORE_THAN_SENT}"),
            ),
            (
                r#"<sce:always req="GATE-1" cond="!sent('#post', 'post.revoke', {reason: 1})"/>"#,
                format!("`GATE-1`: {SENT_WITH_DATA}"),
            ),
            (
                r#"<sce:step req="GATE-1" cond="complaints &gt;= previous(complaints)"/>"#,
                "`GATE-1` is written as <sce:step>, and a guarantee that discharges an \
                 assumption is an <sce:always>, which every observation meets, the first too"
                    .to_string(),
            ),
        ] {
            let refusals = untranslated(&contracted(1, "guard_gate.scxml", &stated(guarantee)));
            assert_eq!(refusals, [format!("{of_post}: {why}")]);
        }
        let recurring = contracted(
            0,
            "guard_post.scxml",
            r#"<sce:assume><sce:recurs req="POST-ENV-1" cond="_event.name == 'post.kicked'"/>
            </sce:assume>
            <sce:guarantee>
                <sce:always req="POST-1" cond="!sent('#gate', 'gate.complaint')"/>
            </sce:guarantee>"#,
        );
        assert_eq!(
            untranslated(&recurring),
            [format!(
                "{of_post}: `GATE-1` is written as <sce:always>, {ONLY_RECURS}"
            )]
        );

        let guarantee = r#"<sce:guarantee><sce:always req="GUARD-1" cond="!post.In('shut')"/>
            </sce:guarantee>"#;
        let unknown = undeclared(&argued(&format!(
            r#"<sce:discharge assume="POST-ENV-9" of="post" by="GATE-1" from="gate"/>
            <sce:discharge assume="GATE-ENV-1" of="gate" by="POST-9" from="post"/>{guarantee}"#
        )));
        assert_eq!(unknown.len(), 2, "{unknown:?}");
        assert!(
            unknown[0].starts_with(
                "the discharge of `POST-ENV-9` of `post` by `GATE-1` of `gate`: the properties "
            ) && unknown[0]
                .ends_with("guard_post_properties.scxml of `post` assume no `POST-ENV-9`"),
            "{unknown:?}"
        );
        assert!(
            unknown[1].starts_with(
                "the discharge of `GATE-ENV-1` of `gate` by `POST-9` of `post`: the properties "
            ) && unknown[1]
                .ends_with("guard_post_properties.scxml of `post` guarantee no `POST-9`"),
            "{unknown:?}"
        );
        // The bell sends the post nothing: a guarantee of it discharges
        // nothing of the post's.
        let silent = undeclared(&argued(&format!(
            r#"<sce:contract machine="bell" properties="guard_gate_properties.scxml"/>
            <sce:discharge assume="POST-ENV-1" of="post" by="GATE-1" from="gate"/>
            <sce:discharge assume="POST-ENV-1" of="post" by="BELL-1" from="bell"/>{guarantee}"#
        )));
        assert_eq!(
            silent,
            [
                "the discharge of `POST-ENV-1` of `post` by `BELL-1` of `bell`: `bell` sends \
              `post` no event by the SCXML Event I/O Processor, so the guarantee discharges \
              nothing"
            ]
        );
    }

    /// Why a guarantee of another form than an `<sce:recurs>` with no
    /// `unless` discharges no event that keeps coming.
    const ONLY_RECURS: &str = "and a guarantee that discharges an event that keeps coming is an \
         <sce:recurs> with no unless: that an observation whose sends meet its condition keeps \
         coming, which no other condition lets the machine stop";

    /// The yard of guard_deploy.yaml argued with the progress the gate
    /// assumes, the bell's contract with the others, judged by composition,
    /// the gate and the bell searched with their events counted by no most,
    /// as their contracts assume (docs/adr/0115, D15, the amendment of
    /// 2026-12-20). A contract a test gives the gate assumes so too.
    fn rung() -> Documents {
        read(
            "guard_rung_properties.scxml",
            "guard_settled_composed_exploration.scxml",
        )
    }

    /// `documents` with its properties stating `body`, under their name.
    fn restated(mut documents: Documents, body: &str) -> Documents {
        let name = documents.properties.model.name.clone();
        let (text, model) = properties(&name, body);
        documents.properties.model = model;
        documents.properties.text = text;
        documents
    }

    /// The assumption `req` a discharge of `written` names.
    fn assumption<'a>(written: &'a Composition, req: &str) -> &'a Discharged {
        written
            .assumptions
            .iter()
            .find(|assumption| assumption.req == req)
            .expect("the assumption a discharge names")
    }

    /// docs/adr/0214, D14: an event that keeps coming is discharged by the
    /// guarantee of the member a discharge names that it keeps sending one,
    /// and by the channel between them: the module states that every set of
    /// sends the guarantee admits holds an event that comes to the receiver
    /// and the assumption says keeps coming, over a wire whose binding
    /// declares `receipt: durable`; over one whose binding does not, the
    /// discharge does not stand, and the key the binding lacks is named.
    /// The bell's discharge stands beside the circle of safety between the
    /// post and the gate. A route of a causal group whose view names the
    /// receiver delivers each change to it, which the group's retention and
    /// repair promise (D6 and D17). Turns red if a discharge of progress is
    /// held to every sender, given an assumption of what is outside, stated
    /// as an implication of what is excluded, read over a wire that may
    /// drop, refused for the circle of safety, or refused over a causal
    /// group.
    #[test]
    fn an_event_that_keeps_coming_is_discharged_over_a_channel_that_delivers_it() {
        let lossy = write(&rung()).expect("a composition");
        let kept = assumption(&lossy, "GATE-ENV-2");
        assert_eq!((kept.of, kept.progress, &kept.outside), (1, true, &None));
        assert_eq!(
            kept.senders,
            [Sender {
                name: "bell".to_string(),
                member: Some(2),
                by: By::Unpromised {
                    by: "BELL-1".to_string(),
                    why: "the binding of `bell` for `#gate` declares no `receipt: durable`: a \
                          wire that may drop what it holds is owed no delivery, so that `bell` \
                          keeps sending an event is not that it keeps coming (docs/adr/0214, D6 \
                          and D14)"
                        .to_string(),
                },
            }]
        );
        assert!(lossy.text.contains("Recurring3(e) == "), "{}", lossy.text);
        assert!(!lossy.text.contains("Progress3x3"), "{}", lossy.text);
        let safety = assumption(&lossy, "GATE-ENV-1");
        assert_eq!((safety.progress, safety.senders.len()), (false, 2));

        // The control: the bell's binding declares a durable receipt.
        let mut durable = rung();
        durable.members[2].channels.insert(
            "gate".to_string(),
            Channel::Wire(Promise {
                ordered: false,
                durable: true,
            }),
        );
        let written = write(&durable).expect("a composition");
        let delivered = vec![Sender {
            name: "bell".to_string(),
            member: Some(2),
            by: By::Guarantee {
                by: "BELL-1".to_string(),
                obligation: "Progress3x3".to_string(),
            },
        }];
        assert_eq!(assumption(&written, "GATE-ENV-2").senders, delivered);
        for expected in [
            "Kept3x3(obs) == ",
            "Progress3x3 ==\n    \\A p_sent \\in SUBSET Alphabet3x3 :\n        \
             Kept3x3([sent |-> p_sent]) =>\n            \\E p_c \\in p_sent : \
             (p_c.to = \"#gate\" /\\ p_c.via = \"\") /\\ Recurring3(p_c.event)\n\n",
        ] {
            assert!(
                written.text.contains(expected),
                "{expected}\n{}",
                written.text
            );
        }
        let declared = write(&read(
            "guard_rung_durable_properties.scxml",
            "guard_rung_composed_exploration.scxml",
        ))
        .expect("a composition");
        assert_eq!(assumption(&declared, "GATE-ENV-2").senders, delivered);

        // The bell's binding for the gate makes each check a change in a
        // causal group whose view names the gate.
        let mut grouped = rung();
        grouped.members[2].channels.insert(
            "gate".to_string(),
            Channel::Causal(CausalView {
                name: "yard".to_string(),
                machines: vec!["bell".to_string(), "gate".to_string()],
            }),
        );
        let changed = write(&grouped).expect("a composition");
        assert_eq!(assumption(&changed, "GATE-ENV-2").senders, delivered);
    }

    /// docs/adr/0214, D14: a member that follows a journal goes on taking its
    /// entries, so a fact its keeper keeps saying keeps coming to it, where
    /// its pool takes every entry; a pool whose sessions each take the
    /// entries of their own key is owed no fact of another key. Turns red if
    /// the journal is not read as a channel of the discharge, or a keyed pool
    /// is taken to be given every fact.
    #[test]
    fn a_fact_said_again_and_again_keeps_coming_to_its_follower() {
        let judged = |keyed: Option<&str>| {
            let mut documents = restated(
                shelf("shelf_composed_exploration.scxml"),
                r#"<sce:deployment src="shelf_deploy.yaml"/>
                <sce:contract machine="stock" properties="shelf_stock_properties.scxml"/>
                <sce:contract machine="tally" properties="shelf_tally_properties.scxml"/>
                <sce:discharge assume="TALLY-ENV-1" of="tally" by="STOCK-1" from="stock"/>
                <sce:discharge assume="STOCK-ENV-1" of="stock" by="TALLY-1" from="tally"/>
                <sce:discharge assume="TALLY-ENV-2" of="tally" by="STOCK-2" from="stock"/>
                <sce:guarantee><sce:always req="SHELF-1" cond="!tally.In('condemned')"/>
                </sce:guarantee>"#,
            );
            documents = recontracted(
                documents,
                0,
                "shelf_stock.scxml",
                r#"<sce:assume>
                    <sce:always req="STOCK-ENV-1" cond="_event.name != 'stock.recount'"/>
                </sce:assume>
                <sce:guarantee>
                    <sce:always req="STOCK-1" cond="!sent('sce:journal', 'shelf.voided')"/>
                    <sce:recurs req="STOCK-2" cond="sent('sce:journal', 'shelf.added')"/>
                </sce:guarantee>"#,
            );
            documents = recontracted(
                documents,
                1,
                "shelf_tally.scxml",
                r#"<sce:assume>
                    <sce:always req="TALLY-ENV-1" cond="_event.name != 'shelf.voided'"/>
                    <sce:recurs req="TALLY-ENV-2" cond="_event.name == 'shelf.added'"/>
                </sce:assume>
                <sce:guarantee>
                    <sce:always req="TALLY-1" cond="!sent('#stock', 'stock.recount')"/>
                </sce:guarantee>"#,
            );
            documents.members[1].keyed_by = keyed.map(str::to_string);
            write(&documents).expect("a composition")
        };
        let followed = judged(None);
        assert_eq!(
            assumption(&followed, "TALLY-ENV-2").senders,
            [Sender {
                name: "stock".to_string(),
                member: Some(0),
                by: By::Guarantee {
                    by: "STOCK-2".to_string(),
                    obligation: "Progress3x1".to_string(),
                },
            }]
        );
        let journal = "\\E p_c \\in p_sent : ((p_c.to = \"#tally\" /\\ p_c.via = \"\") \\/ \
                       (p_c.to = \"\" /\\ p_c.via = \"sce:journal\")) /\\ Recurring3(p_c.event)";
        assert!(followed.text.contains(journal), "{}", followed.text);
        let keyed = judged(Some("item"));
        assert_eq!(
            assumption(&keyed, "TALLY-ENV-2").senders[0].by,
            By::Unpromised {
                by: "STOCK-2".to_string(),
                why: "`tally` follows the journal of `stock` as a pool whose sessions each take \
                      the entries of their own key (`sessions.key_from: data.item`), so a fact \
                      `stock` keeps saying need not come to any one session (docs/adr/0214, D5 \
                      and D14)"
                    .to_string(),
            }
        );
    }

    /// docs/adr/0214, D14: a discharge of progress on a circle of discharges
    /// of progress is refused by name, each discharge of the circle named in
    /// the order it leads, and the product judges it; a circle one of whose
    /// discharges is of safety is none. Turns red if a circle of progress is
    /// discharged, a discharge of it is left unnamed, or a circle through a
    /// discharge of safety is refused.
    #[test]
    fn a_discharge_of_progress_on_a_circle_of_them_is_the_products_to_judge() {
        let argued_over = |discharges: &str, post: &str, gate: &str| {
            let documents = restated(
                rung(),
                &format!(
                    r#"<sce:deployment src="guard_deploy.yaml"/>
                    <sce:contract machine="post" properties="guard_post_properties.scxml"/>
                    <sce:contract machine="gate" properties="guard_gate_rung_properties.scxml"/>
                    <sce:contract machine="bell" properties="guard_bell_properties.scxml"/>
                    {discharges}
                    <sce:guarantee><sce:always req="GUARD-1" cond="!post.In('shut')"/>
                    </sce:guarantee>"#
                ),
            );
            let documents = recontracted(documents, 0, "guard_post.scxml", post);
            recontracted(documents, 1, "guard_gate.scxml", gate)
        };
        let circled = argued_over(
            r#"<sce:discharge assume="POST-ENV-2" of="post" by="GATE-3" from="gate"/>
            <sce:discharge assume="GATE-ENV-3" of="gate" by="POST-2" from="post"/>"#,
            r#"<sce:assume><sce:recurs req="POST-ENV-2" cond="_event.name == 'post.revoke'"/>
            </sce:assume>
            <sce:guarantee><sce:recurs req="POST-2" cond="sent('#gate', 'gate.complaint')"/>
            </sce:guarantee>"#,
            r#"<sce:assume><sce:arrival when="settled"/><sce:recurs req="GATE-ENV-3" cond="_event.name == 'gate.complaint'"/>
            </sce:assume>
            <sce:guarantee><sce:recurs req="GATE-3" cond="sent('#post', 'post.revoke')"/>
            </sce:guarantee>"#,
        );
        let of_post = "`POST-ENV-2` of `post` by `GATE-3` of `gate`";
        let of_gate = "`GATE-ENV-3` of `gate` by `POST-2` of `post`";
        let refused = |first: &str, then: &str, req: &str| {
            format!(
                "the discharge of {first}: `{req}` is an event that keeps coming \
                 (<sce:recurs>), and the discharges of progress make a circle through it: \
                 {first}, then {then}; progress is discharged in no circle of assumptions, so \
                 this has no translation by composition, and the product judges it \
                 (docs/adr/0214, D14)"
            )
        };
        assert_eq!(
            untranslated(&circled),
            [
                refused(of_post, of_gate, "POST-ENV-2"),
                refused(of_gate, of_post, "GATE-ENV-3"),
            ]
        );

        // A machine's own guarantee is a circle of one. The parser refuses a
        // discharge of a machine's assumption by its own guarantee first, so
        // the discharge is made here on a parsed document.
        let mut own = argued_over(
            "",
            r#"<sce:guarantee><sce:always req="POST-1" cond="!sent('#gate', 'gate.complaint')"/>
            </sce:guarantee>"#,
            r#"<sce:assume><sce:arrival when="settled"/><sce:recurs req="GATE-ENV-3" cond="_event.name == 'gate.complaint'"/>
            </sce:assume>
            <sce:guarantee><sce:recurs req="GATE-3" cond="sent('#post', 'post.revoke')"/>
            </sce:guarantee>"#,
        );
        own.properties
            .model
            .discharges
            .push(crate::forge::model::PropertyDischarge {
                assume: "GATE-ENV-3".to_string(),
                of: "gate".to_string(),
                by: "GATE-3".to_string(),
                from: "gate".to_string(),
                line: None,
            });
        let of_itself = "`GATE-ENV-3` of `gate` by `GATE-3` of `gate`";
        assert_eq!(
            untranslated(&own),
            [format!(
                "the discharge of {of_itself}: `GATE-ENV-3` is an event that keeps coming \
                 (<sce:recurs>), and the discharges of progress make a circle through it: \
                 {of_itself}; progress is discharged in no circle of assumptions, so this has \
                 no translation by composition, and the product judges it (docs/adr/0214, D14)"
            )]
        );

        // The post's assumption of safety discharged by the gate, and the
        // gate's of progress by the post: a circle of discharges, one of them
        // of safety, which a guarantee of progress does not rest on.
        let mixed = argued_over(
            r#"<sce:discharge assume="POST-ENV-1" of="post" by="GATE-1" from="gate"/>
            <sce:discharge assume="GATE-ENV-3" of="gate" by="POST-2" from="post"/>"#,
            r#"<sce:assume><sce:always req="POST-ENV-1" cond="_event.name != 'post.revoke'"/>
            </sce:assume>
            <sce:guarantee><sce:recurs req="POST-2" cond="sent('#gate', 'gate.complaint')"/>
            </sce:guarantee>"#,
            r#"<sce:assume><sce:arrival when="settled"/><sce:recurs req="GATE-ENV-3" cond="_event.name == 'gate.complaint'"/>
            </sce:assume>
            <sce:guarantee><sce:always req="GATE-1" cond="!sent('#post', 'post.revoke')"/>
            </sce:guarantee>"#,
        );
        let written = write(&mixed).expect("a composition");
        assert_eq!(
            assumption(&written, "GATE-ENV-3").senders[0].by,
            By::Unpromised {
                by: "POST-2".to_string(),
                why: "the binding of `post` for `#gate` declares no `receipt: durable`: a \
                      wire that may drop what it holds is owed no delivery, so that `post` \
                      keeps sending an event is not that it keeps coming (docs/adr/0214, D6 \
                      and D14)"
                    .to_string(),
            }
        );
    }

    /// docs/adr/0214, D14: a guarantee that discharges an event that keeps
    /// coming is an `<sce:recurs>` with no `unless` over what its machine
    /// sent alone, of a member that sends the receiver events. Turns red if
    /// one with an unless, which lets the machine stop, or one that reads a
    /// state is taken to discharge, a guarantee the contract does not state
    /// is passed over, or a machine that sends the receiver nothing is said
    /// to discharge.
    #[test]
    fn what_a_discharge_of_progress_cannot_read_is_refused_by_name() {
        let post = r#"<sce:assume><sce:recurs req="POST-ENV-1" cond="_event.name == 'post.revoke'"/>
            </sce:assume>
            <sce:guarantee><sce:always req="POST-1" cond="!sent('#gate', 'gate.complaint')"/>
            </sce:guarantee>"#;
        let gate = |guarantee: &str| {
            format!(
                r#"<sce:assume><sce:always req="GATE-ENV-1"
                    cond="_event.name != 'gate.complaint'"/></sce:assume>
                <sce:guarantee>{guarantee}</sce:guarantee>"#
            )
        };
        let of_post = "the discharge of `POST-ENV-1` of `post` by `GATE-1` of `gate`";
        for (guarantee, why) in [
            (
                r#"<sce:recurs req="GATE-1" cond="sent('#post', 'post.revoke')"
                    unless="In('closed')"/>"#,
                format!("`GATE-1` is written as <sce:recurs> with an unless, {ONLY_RECURS}"),
            ),
            (
                r#"<sce:recurs req="GATE-1" cond="sent('#post', 'post.revoke') || In('open')"/>"#,
                format!("`GATE-1`: {MORE_THAN_SENT}"),
            ),
        ] {
            let documents = recontracted(
                contracted(0, "guard_post.scxml", post),
                1,
                "guard_gate.scxml",
                &gate(guarantee),
            );
            assert_eq!(untranslated(&documents), [format!("{of_post}: {why}")]);
        }

        let unknown = undeclared(&recontracted(
            argued(
                r#"<sce:discharge assume="POST-ENV-1" of="post" by="GATE-9" from="gate"/>
                <sce:guarantee><sce:always req="GUARD-1" cond="!post.In('shut')"/>
                </sce:guarantee>"#,
            ),
            0,
            "guard_post.scxml",
            post,
        ));
        assert_eq!(unknown.len(), 1, "{unknown:?}");
        assert!(
            unknown[0].starts_with(
                "the discharge of `POST-ENV-1` of `post` by `GATE-9` of `gate`: the properties "
            ) && unknown[0]
                .ends_with("guard_gate_properties.scxml of `gate` guarantee no `GATE-9`"),
            "{unknown:?}"
        );
        // The bell sends the post nothing. A discharge reads the properties
        // of the machine it names, so the bell is given a contract.
        let silent = undeclared(&recontracted(
            argued(
                r#"<sce:contract machine="bell" properties="guard_bell_properties.scxml"/>
                <sce:discharge assume="POST-ENV-1" of="post" by="BELL-1" from="bell"/>
                <sce:guarantee><sce:always req="GUARD-1" cond="!post.In('shut')"/>
                </sce:guarantee>"#,
            ),
            0,
            "guard_post.scxml",
            post,
        ));
        assert_eq!(
            silent,
            [
                "the discharge of `POST-ENV-1` of `post` by `BELL-1` of `bell`: `bell` sends \
                 `post` no event by the SCXML Event I/O Processor, so the guarantee discharges \
                 nothing"
            ]
        );
    }

    /// docs/adr/0115, D16: an invariant is of its machine's own state, and no
    /// assumption of another machine is discharged by it. Turns red if a
    /// discharge whose `by` names an invariant is taken, or refused as a
    /// guarantee its machine does not state.
    #[test]
    fn no_assumption_is_discharged_by_an_invariant() {
        let guarantee = r#"<sce:guarantee><sce:always req="GUARD-1" cond="!post.In('shut')"/>
            </sce:guarantee>"#;
        let mut documents = argued(&format!(
            r#"<sce:discharge assume="POST-ENV-1" of="post" by="gate_kept" from="gate"/>{guarantee}"#
        ));
        let (text, model) = properties(
            "guard_contract",
            r#"<sce:machine src="guard_gate.scxml"/>
            <sce:guarantee>
                <sce:always req="GATE-1" cond="!sent('#post', 'post.revoke')"/>
            </sce:guarantee>
            <sce:invariant id="gate_kept" cond="complaints &gt;= 0"/>"#,
        );
        let contract = documents.members[1]
            .contract
            .as_mut()
            .expect("the gate's contract");
        contract.properties.model = model;
        contract.properties.text = text;
        let problems = undeclared(&documents);
        let expected = "the discharge of `POST-ENV-1` of `post` by `gate_kept` of `gate`: \
                        `gate_kept` is an invariant of `gate`, of its own state, and a property \
                        of another machine rests on none: an assumption is discharged by a \
                        guarantee";
        assert!(
            problems.iter().any(|problem| problem == expected),
            "missing {expected:?} in {problems:?}"
        );
    }

    /// docs/adr/0214, D9: the two machines a discharge names, the one that
    /// assumes and the one whose guarantee discharges it, are each a member
    /// the exploration names. Turns red if a discharge of or from a machine
    /// the exploration does not name is passed over, which leaves what it
    /// would discharge read by nothing and the composition judged without it.
    #[test]
    fn each_machine_a_discharge_names_is_a_member() {
        let guarantee = r#"<sce:guarantee><sce:always req="GUARD-1" cond="!post.In('shut')"/>
            </sce:guarantee>"#;
        for (body, place) in [
            (
                r#"<sce:contract machine="tower" properties="guard_gate_properties.scxml"/>
            <sce:discharge assume="POST-ENV-1" of="post" by="GATE-1" from="tower"/>"#,
                "the discharge of `POST-ENV-1` of `post` by `GATE-1` of `tower`",
            ),
            (
                r#"<sce:contract machine="tower" properties="guard_post_properties.scxml"/>
            <sce:discharge assume="POST-ENV-1" of="tower" by="GATE-1" from="gate"/>"#,
                "the discharge of `POST-ENV-1` of `tower` by `GATE-1` of `gate`",
            ),
        ] {
            assert_eq!(
                undeclared(&argued(&format!("{body}{guarantee}"))),
                [format!(
                    "{place}: each machine a discharge names is a member the exploration names"
                )]
            );
        }
    }

    /// docs/adr/0214, D9: judged alone, a machine is given what its peers
    /// send it by its own exploration, over the wire its sender's binding
    /// declares. Turns red if an event a member sends is passed over where
    /// its receiver's exploration gives none of it or its receiver takes it
    /// by no transition, a send with no binding is given a wire, a change in
    /// a causal group whose view names another member no longer comes to
    /// that member or is not named as a change where its exploration gives
    /// none of it, or a send by a causal binding is read as an event to the
    /// machine its route names where the group's view does not name it
    /// (docs/adr/0214, D6 and D17).
    #[test]
    fn an_event_a_member_sends_is_one_its_receiver_is_judged_alone_with() {
        let mut ungiven = yard("guard_composed_exploration.scxml");
        ungiven.members[1]
            .contract
            .as_mut()
            .expect("the gate's contract")
            .exploration
            .model
            .outside
            .retain(|event| event != "gate.checked");
        let problems = undeclared(&ungiven);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with(
                "the member `bell` sends `gate` the event `gate.checked`, and the exploration "
            ) && problems[0].ends_with(
                "guard_gate_exploration.scxml of `gate` gives none of it: judged alone, a \
                 machine is given what its peers send it by its own exploration"
            ),
            "{problems:?}"
        );

        assert_eq!(
            untranslated(&read(
                "guard_deaf_properties.scxml",
                "guard_deaf_exploration.scxml"
            )),
            [
                "the member `post` sends `gate` the event `gate.complaint`, which `gate` takes by \
              no transition: judged alone a machine is given the events of its alphabet, so \
              this one has no translation by composition (docs/adr/0214, D9)"
            ]
        );

        let mut unbound = yard("guard_composed_exploration.scxml");
        unbound.members[0].channels.clear();
        let problems = undeclared(&unbound);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with("the member `post` sends to `#gate`, and the deployment ")
                && problems[0]
                    .ends_with(" binds no `#gate` for it: what the wire promises is its binding's"),
            "{problems:?}"
        );

        let view = |machines: &[&str]| {
            Channel::Causal(CausalView {
                name: "yard".to_string(),
                machines: machines.iter().map(|machine| machine.to_string()).collect(),
            })
        };
        // A change the bell makes in a group whose view names the gate comes
        // to the gate (D17), and is held to the gate's assumption as what the
        // bell sends it by a wire is.
        let mut causal = yard("guard_composed_exploration.scxml");
        causal.members[2]
            .channels
            .insert("gate".to_string(), view(&["bell", "gate"]));
        let grouped = write(&causal).expect("a composition");
        assert_eq!(
            assumption(&grouped, "GATE-ENV-1").senders[1],
            Sender {
                name: "bell".to_string(),
                member: Some(2),
                by: By::Document {
                    obligation: "Silent2x3".to_string(),
                },
            }
        );
        assert!(
            grouped.text.contains(
                "Alphabet2x3 == {[to |-> \"#gate\", via |-> \"\", event |-> \
                 Variant(\"Ev_gate_2echecked\", UNIT)]}\n"
            ),
            "{}",
            grouped.text
        );
        causal.members[1]
            .contract
            .as_mut()
            .expect("the gate's contract")
            .exploration
            .model
            .outside
            .retain(|event| event != "gate.checked");
        let problems = undeclared(&causal);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with(
                "the member `bell` makes the change `gate.checked` in the causal group `yard` \
                 `gate` reads, and the exploration "
            ) && problems[0].ends_with(
                "guard_gate_exploration.scxml of `gate` gives none of it: judged alone, a \
                 machine is given the changes of a causal group it reads by its own exploration"
            ),
            "{problems:?}"
        );
        // A group whose view names no other member is no group of the
        // deployment's members: what the bell makes in it leaves them, and
        // comes to the gate off no wire.
        let mut alone = yard("guard_composed_exploration.scxml");
        alone.members[2]
            .channels
            .insert("gate".to_string(), view(&["bell"]));
        let written = write(&alone).expect("a composition");
        assert!(
            written
                .assumptions
                .iter()
                .all(|assumed| assumed.senders.iter().all(|sender| sender.name != "bell")),
            "{:?}",
            written.assumptions
        );
    }

    /// The shelf's properties, read with `exploration`.
    fn shelf(exploration: &str) -> Documents {
        read("shelf_properties.scxml", exploration)
    }

    /// docs/adr/0214, D5 and D9: a machine whose journal the receiver
    /// follows sends it each fact it says, so it is a sender of the
    /// receiver's assumptions as a machine that binds the receiver is, and a
    /// guarantee over what it says into its journal discharges one: the
    /// discharge holds the guarantee to each send that comes to the
    /// receiver, off a wire or off the journal. Turns red if a fact is no
    /// longer among what the sender may send, a discharge over a journal
    /// holds the guarantee to the sends to the receiver's name alone, a
    /// discharge over a wire is held to the facts of a journal its receiver
    /// does not follow, a fact is still counted as an event from outside the
    /// deployment, or a machine whose journal is followed and is no member
    /// is passed over.
    #[test]
    fn a_journal_followed_is_a_sender_its_guarantee_discharges_for() {
        let written = write(&shelf("shelf_composed_exploration.scxml")).expect("a composition");
        let guarantee = |by: &str, obligation: &str| By::Guarantee {
            by: by.to_string(),
            obligation: obligation.to_string(),
        };
        assert_eq!(
            written.assumptions,
            [
                Discharged {
                    req: "TALLY-ENV-1".to_string(),
                    of: 1,
                    senders: vec![Sender {
                        name: "stock".to_string(),
                        member: Some(0),
                        by: guarantee("STOCK-1", "Discharge1x1"),
                    }],
                    outside: Some("Outside1".to_string()),
                    progress: false,
                },
                Discharged {
                    req: "STOCK-ENV-1".to_string(),
                    of: 0,
                    senders: vec![Sender {
                        name: "tally".to_string(),
                        member: Some(1),
                        by: guarantee("TALLY-1", "Discharge2x2"),
                    }],
                    outside: Some("Outside2".to_string()),
                    progress: false,
                },
            ]
        );
        let text = &written.text;
        for expected in [
            "Alphabet1x1 == {[to |-> \"\", via |-> \"sce:journal\", event |-> \
             Variant(\"Ev_shelf_2eadded\", UNIT)], [to |-> \"\", via |-> \"sce:journal\", event |-> \
             Variant(\"Ev_shelf_2eremoved\", UNIT)], [to |-> \"\", via |-> \"sce:journal\", event \
             |-> Variant(\"Ev_shelf_2evoided\", UNIT)]}\n",
            "Discharge1x1 ==\n    \\A p_sent \\in SUBSET Alphabet1x1 :\n        \
             Kept1x1([sent |-> p_sent]) =>\n            (\\A p_c \\in p_sent :\n                \
             ((p_c.to = \"#tally\" /\\ p_c.via = \"\") \\/ (p_c.to = \"\" /\\ p_c.via = \
             \"sce:journal\")) => Assumed1(p_c.event))\n",
            "Alphabet2x2 == {[to |-> \"#stock\", via |-> \"\", event |-> \
             Variant(\"Ev_stock_2erecount\", UNIT)]}\n",
            "Discharge2x2 ==\n    \\A p_sent \\in SUBSET Alphabet2x2 :\n        \
             Kept2x2([sent |-> p_sent]) =>\n            (\\A p_c \\in p_sent :\n                \
             (p_c.to = \"#stock\" /\\ p_c.via = \"\") => Assumed2(p_c.event))\n",
            "Outside1 == \\A p_e \\in {} : Assumed1(p_e)\n",
            "Outside2 == \\A p_e \\in {Variant(\"Ev_stock_2eput\", UNIT), \
             Variant(\"Ev_stock_2etake\", UNIT)} : Assumed2(p_e)\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // The stock's guarantee is of what it said into its journal.
        let kept = text
            .lines()
            .find(|line| line.starts_with("Kept1x1(obs) == "))
            .unwrap_or_else(|| panic!("no Kept1x1 in\n{text}"));
        assert!(
            kept.contains(" \\in obs.sent : ")
                && kept.contains("\"sce:journal\"")
                && kept.contains("\"Ev_shelf_2evoided\""),
            "{kept}"
        );

        // The control: a tally that follows no journal is sent nothing by
        // the stock, whose guarantee then discharges nothing of it.
        let mut apart = shelf("shelf_composed_exploration.scxml");
        apart.members[1].follows.clear();
        assert_eq!(
            undeclared(&apart),
            [
                "the discharge of `TALLY-ENV-1` of `tally` by `STOCK-1` of `stock`: `stock` sends \
                 `tally` no event by the SCXML Event I/O Processor, so the guarantee discharges \
                 nothing"
            ]
        );

        // A machine whose journal the tally follows and the exploration
        // names no member for is read by nothing.
        let mut unread = shelf("shelf_composed_exploration.scxml");
        unread.members[1].follows.push("ledger".to_string());
        let written = write(&unread).expect("a composition");
        let tally = &written.assumptions[0];
        assert_eq!(tally.req, "TALLY-ENV-1");
        let senders: Vec<(&str, Option<usize>)> = tally
            .senders
            .iter()
            .map(|sender| (sender.name.as_str(), sender.member))
            .collect();
        assert_eq!(senders, [("stock", Some(0)), ("ledger", None)]);
        assert_eq!(
            tally.senders[1].by,
            By::Nothing {
                why: "the machine `ledger` of the deployment keeps a journal `tally` follows and \
                      is no member the exploration names, so what it says is read by nothing"
                    .to_string()
            }
        );
        // The stock follows no journal.
        assert_eq!(written.assumptions[1].senders.len(), 1);
    }

    /// docs/adr/0214, D5 and D9: judged alone, a machine is given the
    /// entries of a journal it follows by its own exploration, as it is what
    /// its peers send it. Turns red if a fact a member says is passed over
    /// where its follower's exploration gives none of it or its follower
    /// takes it by no transition.
    #[test]
    fn a_fact_a_member_says_is_one_its_follower_is_judged_alone_with() {
        let mut ungiven = shelf("shelf_composed_exploration.scxml");
        let explored = &mut ungiven.members[1]
            .contract
            .as_mut()
            .expect("the tally's contract")
            .exploration
            .model;
        explored.outside.retain(|event| event != "shelf.removed");
        explored
            .payloads
            .retain(|given| given.name != "shelf.removed");
        let problems = undeclared(&ungiven);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with(
                "the member `stock` says the fact `shelf.removed` into the journal `tally` follows, \
                 and the exploration "
            ) && problems[0].ends_with(
                "shelf_tally_exploration.scxml of `tally` gives none of it: judged alone, a \
                 machine is given the entries of a journal it follows by its own exploration"
            ),
            "{problems:?}"
        );

        let deaf = |fact: &str| {
            format!(
                "the member `stock` says the fact `{fact}` into the journal `tally` follows, which \
                 `tally` takes by no transition: judged alone a machine is given the events of \
                 its alphabet, so this one has no translation by composition (docs/adr/0214, D9)"
            )
        };
        assert_eq!(
            untranslated(&read(
                "shelf_deaf_properties.scxml",
                "shelf_deaf_exploration.scxml"
            )),
            [
                deaf("shelf.added"),
                deaf("shelf.removed"),
                deaf("shelf.voided")
            ]
        );
    }

    /// The post's and the gate's contracts with every assumption and
    /// guarantee over counts (docs/adr/0214, D12): each assumes the other
    /// answers no more often than it was asked, and each guarantees it
    /// answers no more often than it was asked. The gate's guarantee is
    /// `gate_kept`.
    fn counted_yard(gate_kept: &str) -> Documents {
        let post = r#"<sce:assume>
                <sce:always req="POST-ENV-1"
                    cond="_event.name != 'post.revoke' || cameCount('post.revoke') &lt; sentCount('#gate', 'gate.complaint')"/>
            </sce:assume>
            <sce:guarantee>
                <sce:always req="POST-1"
                    cond="sentCount('#gate', 'gate.complaint') &lt;= cameCount('post.revoke')"/>
            </sce:guarantee>"#;
        let gate = format!(
            r#"<sce:assume>
                <sce:always req="GATE-ENV-1"
                    cond="_event.name != 'gate.complaint' || cameCount('gate.complaint') &lt;= sentCount('#post', 'post.revoke')"/>
            </sce:assume>
            <sce:guarantee>
                <sce:always req="GATE-1" cond="{gate_kept}"/>
            </sce:guarantee>"#
        );
        recontracted(
            contracted(0, "guard_post.scxml", post),
            1,
            "guard_gate.scxml",
            &gate,
        )
    }

    /// docs/adr/0214, D12: an assumption that reads counts of what crossed
    /// the interface is a condition of the event and those counts, and the
    /// discharge of it by a guarantee states that at every count the wires
    /// allow (what came of an event, the one coming with it, is at most what
    /// its one sender sent; what came to the sender likewise) and the
    /// guarantee allows of the sender's counts, the event that comes is one
    /// the assumption lets come. A sender no discharge names a guarantee of
    /// is held by the wires alone. Turns red if the event that comes is not
    /// counted with what came before it, a wire is read as bounding what came
    /// by what another member sent or by nothing, the guarantee is read of
    /// other counts than the sender's or of what came by the end of the
    /// macrostep, a count is shared between two members, or the counts are
    /// searched over fewer values than there are counts.
    #[test]
    fn an_assumption_over_counts_is_discharged_by_what_its_sender_sent_and_had_come() {
        let written = write(&counted_yard(
            "sentCount('#post', 'post.revoke') &lt;= cameCount('gate.complaint')",
        ))
        .expect("a composition");
        let guarantee = |by: &str, obligation: &str| By::Guarantee {
            by: by.to_string(),
            obligation: obligation.to_string(),
        };
        let senders: Vec<Vec<(&str, &By)>> = written
            .assumptions
            .iter()
            .map(|assumption| {
                assumption
                    .senders
                    .iter()
                    .map(|sender| (sender.name.as_str(), &sender.by))
                    .collect()
            })
            .collect();
        assert_eq!(
            senders,
            [
                vec![("gate", &guarantee("GATE-1", "Counted1x2"))],
                vec![
                    ("post", &guarantee("POST-1", "Counted2x1")),
                    (
                        "bell",
                        &By::Document {
                            obligation: "Counted2x3".to_string()
                        }
                    ),
                ],
            ]
        );
        let text = &written.text;
        for expected in [
            "Assumed1(e, sentSoFar, cameSoFar) == ",
            "Assumed2(e, sentSoFar, cameSoFar) == ",
            "\\* p_n1: the sends `post` made of `gate.complaint` to `#gate`.\n\
             \\* p_n2: the events `post.revoke` that came to `post`.\n\
             \\* p_n3: the sends `gate` made of `post.revoke` to `#post`.\n\
             \\* p_n4: the events `gate.complaint` that came to `gate`.\n\
             CountKept1x2(sentSoFar, cameBefore) == ",
            "Counted1x2 ==\n    \\A p_e \\in {Variant(\"Ev_post_2erevoke\", UNIT)} :\n        \
             \\A p_n1, p_n2, p_n3, p_n4 \\in 0..4 : ((p_n2 + (IF VariantTag(p_e) = \
             \"Ev_post_2erevoke\" THEN 1 ELSE 0) <= p_n3 /\\ p_n4 <= p_n1 /\\ \
             CountKept1x2(<<p_n3>>, <<p_n4>>)) => Assumed1(p_e, <<p_n1>>, <<p_n2>>))\n",
            "Counted2x1 ==\n    \\A p_e \\in {Variant(\"Ev_gate_2ecomplaint\", UNIT)} :\n        \
             \\A p_n1, p_n2, p_n3, p_n4 \\in 0..4 : ((p_n2 + (IF VariantTag(p_e) = \
             \"Ev_gate_2ecomplaint\" THEN 1 ELSE 0) <= p_n3 /\\ p_n4 <= p_n1 /\\ \
             CountKept2x1(<<p_n3>>, <<p_n4>>)) => Assumed2(p_e, <<p_n1>>, <<p_n2>>))\n",
            "Counted2x3 ==\n    \\A p_e \\in {Variant(\"Ev_gate_2echecked\", UNIT)} :\n        \
             \\A p_n1, p_n2, p_n3 \\in 0..3 : ((p_n2 + (IF VariantTag(p_e) = \
             \"Ev_gate_2ecomplaint\" THEN 1 ELSE 0) <= p_n3) => Assumed2(p_e, <<p_n1>>, <<p_n2>>))\n",
            "Outside1 == \\A p_e \\in {Variant(\"Ev_post_2ekicked\", UNIT)} : \
             \\A p_n1, p_n2 \\in 0..2 : Assumed1(p_e, <<p_n1>>, <<p_n2>>)\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let line = |starts: &str| {
            text.lines()
                .find(|line| line.starts_with(starts))
                .unwrap_or_else(|| panic!("no line that starts {starts:?} in\n{text}"))
        };
        // Each guarantee is stated over the sender's counts of what it sent
        // and of what had come when its macrostep began.
        for kept in [
            "CountKept1x2(sentSoFar, cameBefore) == ",
            "CountKept2x1(sentSoFar, cameBefore) == ",
        ] {
            let kept = line(kept);
            assert!(kept.contains("sentSoFar[1] <= cameBefore[1]"), "{kept}");
        }
        // Each assumption reads what came before the event and what was sent.
        let assumed = line("Assumed1(e, sentSoFar, cameSoFar) == ");
        assert!(assumed.contains("cameSoFar[1] < sentSoFar[1]"), "{assumed}");
        let assumed = line("Assumed2(e, sentSoFar, cameSoFar) == ");
        assert!(
            assumed.contains("cameSoFar[1] <= sentSoFar[1]"),
            "{assumed}"
        );
    }

    /// docs/adr/0214, D12: a guarantee discharges an assumption over counts
    /// only where it bounds what the sender sent by what had come to it,
    /// each part a sentCount() at most or below a cameCount(), joined by &&
    /// and ||; any other form, or one that reads no count, is refused by
    /// name. Turns red if a guarantee negated, bounding what came by what was
    /// sent, or over no count discharges such an assumption: the first two
    /// do not keep holding back from the end of a macrostep to an arrival
    /// inside it, and the last says nothing the obligation could read.
    #[test]
    fn only_a_bound_of_what_was_sent_by_what_had_come_discharges_counts() {
        let at = "the discharge of `POST-ENV-1` of `post` by `GATE-1` of `gate`: `GATE-1`";
        for kept in [
            "!(sentCount('#post', 'post.revoke') &gt; cameCount('gate.complaint'))",
            "cameCount('gate.complaint') &lt;= sentCount('#post', 'post.revoke')",
            "sentCount('#post', 'post.revoke') &lt;= cameCount('gate.complaint') || !In('open')",
        ] {
            assert_eq!(
                untranslated(&counted_yard(kept)),
                [format!("{at}: {BOUNDED_BY_WHAT_CAME}")],
                "{kept}"
            );
        }
        assert_eq!(
            untranslated(&counted_yard("!sent('#post', 'post.revoke')")),
            [format!("{at} reads no count, and {BOUNDED_BY_WHAT_CAME}")]
        );
    }

    /// docs/adr/0214, D12: what came of an event is bounded by what its one
    /// sender sent; an event that comes from no member comes from outside
    /// the deployment and is bounded by no send, and one that comes from two
    /// is refused, since what came of it is no count of one sender's. Turns
    /// red if an event of two senders is bounded by the sends of either one.
    #[test]
    fn what_came_of_an_event_is_bounded_by_its_one_sender() {
        let names = ["post", "gate", "bell"];
        let none: &Sources<'_> = &|_: usize, _: &str| Vec::new();
        assert!(matches!(
            one_source(&names, 1, "gate.checked", none),
            Ok(None)
        ));
        let one: &Sources<'_> = &|_: usize, _: &str| vec![(2, "#gate".to_string())];
        assert_eq!(
            one_source(&names, 1, "gate.checked", one).ok(),
            Some(Some(Quantity::Sent {
                member: 2,
                destination: "#gate".to_string(),
                event: "gate.checked".to_string(),
            }))
        );
        let two: &Sources<'_> =
            &|_: usize, _: &str| vec![(0, "#gate".to_string()), (2, "#gate".to_string())];
        match one_source(&names, 1, "gate.checked", two) {
            Err(Undischarged::Untranslated(why)) => assert_eq!(
                why,
                "the event `gate.checked` comes to `gate` from `post` by `#gate` and `bell` by \
                 `#gate`, so a count of what came of it is no count of what one sender sent, \
                 which has no translation (docs/adr/0214, D12)"
            ),
            _ => panic!("an event of two senders refused"),
        }
    }

    /// docs/adr/0214, D16: an assumption of the order events come in is
    /// discharged by the sender's guarantee of the order it sends in, over a
    /// wire that keeps the order sent and loses nothing: the module states
    /// the assumption at the sender's counts where it sent the event that
    /// comes, what came of each event the sender sends by that wire being
    /// what it had sent of it, the event that comes now with it, and the
    /// guarantee read there over the sender's sends. Turns red if what came
    /// is read as at most what was sent, which lets a second come with no
    /// first; if the guarantee is read of other counts than the sender's
    /// sends to the receiver, or of what came; or if the statement is left
    /// out.
    #[test]
    fn an_order_of_events_is_discharged_over_a_channel_that_keeps_it() {
        let written = write(&read(
            "order_properties.scxml",
            "order_composed_exploration.scxml",
        ))
        .expect("a composition");
        assert_eq!(
            assumption(&written, "RECEIVER-ENV-1").senders,
            [Sender {
                name: "sender".to_string(),
                member: Some(0),
                by: By::Guarantee {
                    by: "SENDER-1".to_string(),
                    obligation: "Counted1x1".to_string(),
                },
            }]
        );
        let text = &written.text;
        for expected in [
            "Assumed1(e, sentSoFar, cameSoFar) == ",
            "\\* By `#receiver`, which keeps the order sent and loses nothing, what came\n\
             \\* before the event is what was sent before it, where it was sent\n\
             \\* (docs/adr/0214, D16).\n\
             \\* p_n1: the events `receiver.second` that came to `receiver`.\n\
             \\* p_n2: the events `receiver.first` that came to `receiver`.\n\
             \\* p_n3: the sends `sender` made of `receiver.second` to `#receiver`.\n\
             \\* p_n4: the sends `sender` made of `receiver.first` to `#receiver`.\n\
             OrderKept1x1(p_sent) == ",
            "Counted1x1 ==\n    \\A p_e \\in {Variant(\"Ev_receiver_2efirst\", UNIT), \
             Variant(\"Ev_receiver_2esecond\", UNIT)} :\n        \
             \\A p_n1, p_n2, p_n3, p_n4 \\in 0..4 : ((p_n1 + (IF VariantTag(p_e) = \
             \"Ev_receiver_2esecond\" THEN 1 ELSE 0) = p_n3 /\\ p_n2 + (IF VariantTag(p_e) = \
             \"Ev_receiver_2efirst\" THEN 1 ELSE 0) = p_n4 /\\ OrderKept1x1(<<p_n3, p_n4>>)) => \
             Assumed1(p_e, <<>>, <<p_n1, p_n2>>))\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let kept = text
            .lines()
            .find(|line| line.starts_with("OrderKept1x1(p_sent) == "))
            .expect("the guarantee of the order of sends");
        assert!(kept.contains("p_sent[1] <= p_sent[2]"), "{kept}");
        assert!(!kept.contains("sentSoFar"), "{kept}");
    }

    /// docs/adr/0214, D16: a guarantee of the order of sends discharges
    /// nothing over a channel that may reorder or drop what it holds, the
    /// keys the binding lacks named, and the receiver may let no more events
    /// come than its sender, since the guarantee is read where the counts it
    /// compares are within the sender's most. Turns red if a discharge of an
    /// order stands over a wire that promises only one of the order sent and
    /// a durable receipt, or neither; if the key named is not the one the
    /// binding lacks; or if a receiver whose most passes its sender's is
    /// discharged.
    #[test]
    fn an_order_of_sends_discharges_nothing_over_a_channel_that_keeps_none() {
        let unpromised = |why: &str| {
            vec![Sender {
                name: "sender".to_string(),
                member: Some(0),
                by: By::Unpromised {
                    by: "SENDER-1".to_string(),
                    why: format!(
                        "the binding of `sender` for `#receiver` declares {why}: a wire that \
                         may reorder or drop what it holds gives `receiver` what `sender` sent \
                         in another order, so the order `sender` sends in is not the order \
                         `receiver` is given (docs/adr/0214, D6 and D16)"
                    ),
                },
            }]
        };
        let loose = write(&read(
            "order_loose_properties.scxml",
            "order_loose_composed_exploration.scxml",
        ))
        .expect("a composition");
        assert_eq!(
            assumption(&loose, "RECEIVER-ENV-1").senders,
            unpromised("neither `ordering: required` nor `receipt: durable`")
        );
        assert!(!loose.text.contains("Counted1x1"), "{}", loose.text);
        for (ordered, durable, why) in [
            (true, false, "no `receipt: durable`"),
            (false, true, "no `ordering: required`"),
        ] {
            let mut half = read("order_properties.scxml", "order_composed_exploration.scxml");
            half.members[0].channels.insert(
                "receiver".to_string(),
                Channel::Wire(Promise { ordered, durable }),
            );
            let written = write(&half).expect("a composition");
            assert_eq!(
                assumption(&written, "RECEIVER-ENV-1").senders,
                unpromised(why),
                "{why}"
            );
        }
        let mut wider = read("order_properties.scxml", "order_composed_exploration.scxml");
        wider.members[1]
            .contract
            .as_mut()
            .expect("the receiver's contract")
            .exploration
            .model
            .most = Some(3);
        assert_eq!(
            undeclared(&wider),
            [
                "the discharge of `RECEIVER-ENV-1` of `receiver` by `SENDER-1` of `sender`: \
                 `receiver` lets 3 events come and `sender` 2: a guarantee of the order of \
                 sends is read where the counts it compares are at most the most events that \
                 come to its machine, and the receiver takes as many sends as its own most, so \
                 the most events that come to the receiver is at most the sender's \
                 (docs/adr/0214, D16)"
            ]
        );
    }

    /// The talk's properties, read with `exploration`.
    fn talk(exploration: &str) -> Documents {
        read("talk_properties.scxml", exploration)
    }

    /// A causal group of the talk's three machines named `name`, whose view
    /// names each of them.
    fn talk_group(name: &str) -> Channel {
        Channel::Causal(CausalView {
            name: name.to_string(),
            machines: vec![
                "asker".to_string(),
                "answerer".to_string(),
                "reader".to_string(),
            ],
        })
    }

    /// docs/adr/0214, D17: a change a member makes in a causal group comes to
    /// each other member of the group's view, in the order its maker made its
    /// changes and after each change its maker had delivered. So the reader's
    /// assumption that an answer comes only after more questions than
    /// answers came is discharged by the answerer's guarantee that it answers
    /// no more than the questions that came to it: the module states the
    /// assumption at the answerer's counts where it made the answer, what came
    /// of its answers being what it had made, and what came of the asker's
    /// questions at least what had come of them to the answerer, the answer's
    /// past. The asker, which no discharge names a guarantee of, is held by
    /// the group alone. Turns red if a change no longer comes to the members
    /// of its view, if what came of the maker's changes is read as at most
    /// what it made, if the past is left out, which lets an answer come with
    /// no question, or if the past is stated of a change made in another
    /// group.
    #[test]
    fn a_change_in_a_causal_group_is_discharged_after_its_past() {
        let written = write(&talk("talk_composed_exploration.scxml")).expect("a composition");
        assert_eq!(
            assumption(&written, "READER-ENV-1").senders,
            [
                Sender {
                    name: "asker".to_string(),
                    member: Some(0),
                    by: By::Document {
                        obligation: "Counted1x1".to_string(),
                    },
                },
                Sender {
                    name: "answerer".to_string(),
                    member: Some(1),
                    by: By::Guarantee {
                        by: "ANSWERER-1".to_string(),
                        obligation: "Counted1x2".to_string(),
                    },
                },
            ]
        );
        let text = &written.text;
        let past = "\\* By `#talk`, a route of the causal group `talk`, which gives each\n\
                    \\* member the changes of one maker in the order made and after its maker's\n\
                    \\* past: what came before the change is what was made before it, and at\n\
                    \\* least what had come to its maker as the macrostep that made it began\n\
                    \\* (docs/adr/0214, D17).\n";
        let legend = "\\* p_n1: the events `talk.answered` that came to `reader`.\n\
                      \\* p_n2: the events `talk.asked` that came to `reader`.\n\
                      \\* p_n3: the sends `answerer` made of `talk.answered` to `#talk`.\n\
                      \\* p_n4: the sends `asker` made of `talk.asked` to `#talk`.\n";
        let answered = "Counted1x2 ==\n    \\A p_e \\in {Variant(\"Ev_talk_2eanswered\", UNIT)} :\n        \
                        \\A p_n1, p_n2, p_n3, p_n4, p_n5 \\in 0..5 : ((p_n1 + (IF VariantTag(p_e) = \
                        \"Ev_talk_2eanswered\" THEN 1 ELSE 0) = p_n3 /\\ p_n2 + (IF VariantTag(p_e) = \
                        \"Ev_talk_2easked\" THEN 1 ELSE 0) <= p_n4 /\\ p_n5 <= p_n4 /\\ \
                        CountKept1x2(<<p_n3>>, <<p_n5>>) /\\ p_n2 >= p_n5) => \
                        Assumed1(p_e, <<>>, <<p_n1, p_n2>>))\n";
        for expected in [
            "Assumed1(e, sentSoFar, cameSoFar) == ".to_string(),
            format!("{past}{legend}\\* p_n5: the events `talk.asked` that came to `answerer`.\n\
                     CountKept1x2(sentSoFar, cameBefore) == "),
            answered.to_string(),
            format!("{past}{legend}Counted1x1 ==\n    \\A p_e \\in \
                     {{Variant(\"Ev_talk_2easked\", UNIT)}} :\n        \\A p_n1, p_n2, p_n3, p_n4 \\in \
                     0..4 : ((p_n1 + (IF VariantTag(p_e) = \"Ev_talk_2eanswered\" THEN 1 ELSE 0) <= \
                     p_n3 /\\ p_n2 + (IF VariantTag(p_e) = \"Ev_talk_2easked\" THEN 1 ELSE 0) = \
                     p_n4) => Assumed1(p_e, <<>>, <<p_n1, p_n2>>))\n"),
            "Outside1 == \\A p_e \\in {} : \\A p_n1, p_n2 \\in 0..2 : \
             Assumed1(p_e, <<>>, <<p_n1, p_n2>>)\n"
                .to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        let kept = text
            .lines()
            .find(|line| line.starts_with("CountKept1x2(sentSoFar, cameBefore) == "))
            .expect("the answerer's guarantee over counts");
        assert!(kept.contains("sentSoFar[1] <= cameBefore[1]"), "{kept}");

        // The control: the asker makes its questions in another group, whose
        // view names the same machines. A question is then no change of the
        // answer's past, and none is stated.
        let mut apart = talk("talk_composed_exploration.scxml");
        apart.members[0]
            .channels
            .insert("talk".to_string(), talk_group("hall"));
        let written = write(&apart).expect("a composition");
        assert!(
            written
                .text
                .contains("CountKept1x2(<<p_n3>>, <<p_n5>>)) => "),
            "{}",
            written.text
        );
        assert!(!written.text.contains(">= p_n5"), "{}", written.text);
    }

    /// docs/adr/0214, D16 and D17: a route of a causal group keeps the order
    /// its maker made its changes in and loses none, so an assumption of the
    /// order events come in is discharged over it by the sender's guarantee
    /// of the order it sends in, as over a wire that keeps the order sent and
    /// loses nothing. Turns red if a causal group's route is read as a wire
    /// that keeps no order, or the statement differs from the one over such
    /// a wire but for the way it names.
    #[test]
    fn an_order_of_events_is_discharged_over_a_causal_group() {
        let mut grouped = read("order_properties.scxml", "order_composed_exploration.scxml");
        grouped.members[0].channels.insert(
            "receiver".to_string(),
            Channel::Causal(CausalView {
                name: "line".to_string(),
                machines: vec!["sender".to_string(), "receiver".to_string()],
            }),
        );
        assert_eq!(unordered(&grouped, 1, 0, "#receiver"), None);
        let written = write(&grouped).expect("a composition");
        assert_eq!(
            assumption(&written, "RECEIVER-ENV-1").senders,
            [Sender {
                name: "sender".to_string(),
                member: Some(0),
                by: By::Guarantee {
                    by: "SENDER-1".to_string(),
                    obligation: "Counted1x1".to_string(),
                },
            }]
        );
        let text = &written.text;
        for expected in [
            "\\* By `#receiver`, a route of the causal group `line`, which gives each\n\
             \\* member the changes of one maker in the order made, none lost, what came\n\
             \\* before the event is what was sent before it, where it was sent\n\
             \\* (docs/adr/0214, D16 and D17).\n\
             \\* p_n1: the events `receiver.second` that came to `receiver`.\n",
            "Counted1x1 ==\n    \\A p_e \\in {Variant(\"Ev_receiver_2efirst\", UNIT), \
             Variant(\"Ev_receiver_2esecond\", UNIT)} :\n        \
             \\A p_n1, p_n2, p_n3, p_n4 \\in 0..4 : ((p_n1 + (IF VariantTag(p_e) = \
             \"Ev_receiver_2esecond\" THEN 1 ELSE 0) = p_n3 /\\ p_n2 + (IF VariantTag(p_e) = \
             \"Ev_receiver_2efirst\" THEN 1 ELSE 0) = p_n4 /\\ OrderKept1x1(<<p_n3, p_n4>>)) => \
             Assumed1(p_e, <<>>, <<p_n1, p_n2>>))\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0214, D9 to D19: the module of the discharges extends
    /// `Effects`, so it defines no operator a module of the semantics
    /// `Effects` extends defines, which SANY refuses as a symbol defined
    /// twice. Read over a deployment of each kind of discharge, of what is
    /// sent, of what keeps coming, of counts over a wire and over a causal
    /// group, of an order of events, of a guarantee of several machines, of
    /// one of progress through a guarantee of progress of each kind and of a
    /// step of several machines.
    /// Turns red if an operator the discharges write takes a name of those
    /// modules, as `Held` of `Checked.tla` would, or if a kind of
    /// discharge is no longer written by the deployments read.
    #[test]
    fn a_module_of_discharges_defines_no_operator_of_the_semantics() {
        let written: Vec<Composition> = [
            yard("guard_composed_exploration.scxml"),
            read(
                "guard_rung_durable_properties.scxml",
                "guard_rung_composed_exploration.scxml",
            ),
            talk("talk_composed_exploration.scxml"),
            read("order_properties.scxml", "order_composed_exploration.scxml"),
            read("lend_properties.scxml", "lend_composed_exploration.scxml"),
            lending(
                r#"<sce:recurs req="KEEPER-2" cond="In('free')" unless="In('lent')"/>
                <sce:leads-to req="KEEPER-3" from="In('lent')" to="In('free')"/>"#,
                "",
                r#"<sce:recurs req="LEND-2" cond="keeper.In('free') || holder.holds"/>
                <sce:leads-to req="LEND-3" from="keeper.In('lent')"
                    to="keeper.In('free') || holder.holds"/>"#,
            ),
            lending_steps(),
        ]
        .iter()
        .map(|documents| write(documents).expect("a composition"))
        .collect();
        for composition in &written {
            assert!(
                composition.text.contains("\nEXTENDS Effects\n"),
                "{}",
                composition.text
            );
        }
        let ours: BTreeSet<&str> = written
            .iter()
            .flat_map(|composition| crate::formal::properties::tests::defined(&composition.text))
            .collect();
        for operator in [
            "DischargeInit",
            "DischargeNext",
            SPEC,
            "Joined1Through1",
            "Joined1Recurs1",
            "Joined1Unless1",
            "Joined2From2",
            "Joined2To2",
            "Joined1Before1",
            "Joined1Step1",
        ] {
            assert!(ours.contains(operator), "{operator} in {ours:?}");
        }
        for kind in [
            "Assumed",
            "Alphabet",
            "Kept",
            "Discharge",
            "Silent",
            "Outside",
            "Recurring",
            "Progress",
            "Counted",
            "CountKept",
            "OrderKept",
            "Joined",
        ] {
            assert!(
                ours.iter().any(|operator| operator
                    .strip_prefix(kind)
                    .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))),
                "no operator {kind}<n> in {ours:?}"
            );
        }
        // `Effects` and the modules it extends in turn, by the EXTENDS line
        // of each.
        let semantics = crate::formal::document_model::SEMANTICS_MODULES;
        let mut extended = vec!["Effects"];
        let mut at = 0;
        while let Some(&module) = extended.get(at) {
            at += 1;
            let (_, text) = semantics
                .iter()
                .find(|(name, _)| *name == module)
                .unwrap_or_else(|| panic!("the module {module} of the semantics"));
            for names in text
                .lines()
                .filter_map(|line| line.strip_prefix("EXTENDS "))
            {
                for name in names.split(',').map(str::trim) {
                    if semantics.iter().any(|(known, _)| *known == name)
                        && !extended.contains(&name)
                    {
                        extended.push(name);
                    }
                }
            }
        }
        assert_eq!(
            extended,
            [
                "Effects",
                "Map",
                "Decimal",
                "Checked",
                "Values",
                "Iteration"
            ]
        );
        for module in extended {
            let (_, text) = semantics
                .iter()
                .find(|(name, _)| *name == module)
                .expect("a module of the semantics");
            let theirs = crate::formal::properties::tests::defined(text);
            let shared: Vec<&str> = ours.intersection(&theirs).copied().collect();
            assert!(shared.is_empty(), "{module} defines {shared:?} as well");
        }
    }

    /// The lending deployment with its contracts restated: the keeper's and
    /// the holder's guarantees over counts (docs/adr/0214, D13) with
    /// `keeper` and `holder` after them, and the deployment guaranteeing
    /// `guarantees`.
    fn lending(keeper: &str, holder: &str, guarantees: &str) -> Documents {
        let documents = restated(
            read("lend_properties.scxml", "lend_composed_exploration.scxml"),
            &format!(
                r#"<sce:deployment src="lend_deploy.yaml"/>
                <sce:contract machine="keeper" properties="lend_keeper_properties.scxml"/>
                <sce:contract machine="holder" properties="lend_holder_properties.scxml"/>
                <sce:guarantee>{guarantees}</sce:guarantee>"#
            ),
        );
        let documents = recontracted(
            documents,
            0,
            "lend_keeper.scxml",
            &format!(
                r#"<sce:guarantee>
                    <sce:always req="KEEPER-1"
                        cond="!In('free') || sentCount('#holder', 'holder.grant') &lt;= cameCount('keeper.back')"/>
                    {keeper}
                </sce:guarantee>"#
            ),
        );
        recontracted(
            documents,
            1,
            "lend_holder.scxml",
            &format!(
                r#"<sce:guarantee>
                    <sce:always req="HOLDER-1"
                        cond="!holds || sentCount('#keeper', 'keeper.back') &lt; cameCount('holder.grant')"/>
                    {holder}
                </sce:guarantee>"#
            ),
        )
    }

    /// docs/adr/0214, D18: an `<sce:recurs>` or an `<sce:leads-to>` of the
    /// deployment that reads several machines is stated through each
    /// guarantee of progress of a member it reads that a statement ranges
    /// over, with the premises of D13: an `<sce:recurs>` through each
    /// `<sce:recurs>` alone, an `<sce:leads-to>` through each of both; the
    /// guarantee is their disjunction, and each part made stronger is
    /// stated through each of them. Turns red if a guarantee of progress
    /// of a member is not among those it may rest on, a member's
    /// `<sce:leads-to>` is taken for an `<sce:recurs>` of several machines,
    /// a statement drops the premises, the member's condition is read of
    /// another member's observation, or the `from` of an `<sce:leads-to>`
    /// is not read as implying the member's.
    #[test]
    fn a_guarantee_of_progress_of_several_machines_is_stated_through_one_of_theirs() {
        let written = write(&lending(
            r#"<sce:recurs req="KEEPER-2" cond="In('free')"/>
            <sce:leads-to req="KEEPER-3" from="In('lent')" to="In('free')"/>"#,
            r#"<sce:recurs req="HOLDER-2" cond="!holds"/>"#,
            r#"<sce:recurs req="LEND-2" cond="keeper.In('free') || holder.holds"/>
            <sce:leads-to req="LEND-3" from="keeper.In('lent')"
                to="keeper.In('free') || holder.holds"/>"#,
        ))
        .expect("the composition is written");
        let through = |number: usize, j: usize, member: usize, req: &str| Through {
            member,
            req: req.to_string(),
            obligation: format!("Joined{number}Through{j}"),
        };
        let stronger = |number: usize, at: usize, part: &str, by: bool| Strengthened {
            part: part.to_string(),
            by,
            operator: format!("Joined{number}Stronger{at}"),
            from: None,
        };
        let premises = vec![(0, "KEEPER-1".to_string()), (1, "HOLDER-1".to_string())];
        assert_eq!(
            written.guarantees,
            [
                Kept::Joined(Joined {
                    req: "LEND-2".to_string(),
                    form: "recurs",
                    members: vec![0, 1],
                    premises: premises.clone(),
                    obligation: "Joined1".to_string(),
                    strengthened: vec![
                        stronger(1, 1, "keeper.In('free')", false),
                        stronger(1, 2, "holder.holds", false),
                    ],
                    through: vec![through(1, 1, 0, "KEEPER-2"), through(1, 2, 1, "HOLDER-2")],
                }),
                Kept::Joined(Joined {
                    req: "LEND-3".to_string(),
                    form: "leads-to",
                    members: vec![0, 1],
                    premises,
                    obligation: "Joined2".to_string(),
                    strengthened: vec![
                        stronger(2, 1, "keeper.In('lent')", true),
                        stronger(2, 2, "keeper.In('free')", false),
                        stronger(2, 3, "holder.holds", false),
                    ],
                    through: vec![
                        through(2, 1, 0, "KEEPER-2"),
                        through(2, 2, 0, "KEEPER-3"),
                        through(2, 3, 1, "HOLDER-2"),
                    ],
                }),
            ]
        );
        assert_eq!(
            written
                .guarantees
                .iter()
                .map(Kept::form)
                .collect::<Vec<_>>(),
            ["recurs", "leads-to"]
        );
        let text = &written.text;
        let line = |head: &str| {
            text.lines()
                .find(|line| line.starts_with(head))
                .unwrap_or_else(|| panic!("no line {head:?} in {text}"))
                .to_string()
        };
        for (head, read) in [
            ("Joined1Recurs1(obs) == ", "obs.conf"),
            ("Joined1Recurs2(obs) == ", "obs.data.holds"),
            ("Joined2From2(obs) == ", "obs.conf"),
            ("Joined2To2(obs) == ", "obs.conf"),
        ] {
            let defined = line(head);
            assert!(defined.contains(read), "{defined}");
        }
        for expected in [
            "\\* `LEND-2`, which reads `keeper` and `holder`: wherever the guarantees of \
             those members hold,\n\\* at every count the wires allow, a guarantee of progress \
             of one of them\n\\* implies it (docs/adr/0214, D18).\n",
            "\\* Joined1Through1: `KEEPER-2` of `keeper`.\n",
            "\\* Joined1Through2: `HOLDER-2` of `holder`.\n",
            "\\* Joined2Through2: `KEEPER-3` of `keeper`.\n",
            "Joined1 ==\n    Joined1Through1 \\/ Joined1Through2\n\n",
            "Joined2 ==\n    Joined2Through1 \\/ Joined2Through2 \\/ Joined2Through3\n\n",
            "Joined1Admitted(m1_obs, m2_obs, p_n1, p_n2, p_n3, p_n4) => \
             ((Joined1Recurs1(m1_obs) => (",
            "Joined1Admitted(m1_obs, m2_obs, p_n1, p_n2, p_n3, p_n4) => \
             ((Joined1Recurs2(m2_obs) => (",
            "Joined2Admitted(m1_obs, m2_obs, p_n1, p_n2, p_n3, p_n4) => \
             ((Joined2Recurs1(m1_obs) => (",
            ") => Joined2From2(m1_obs)) /\\ (Joined2To2(m1_obs) => (",
            "Joined1Stronger1 ==\n    (\\A ",
            "Joined2Stronger3 ==\n    (\\A ",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // An <sce:recurs> of several machines rests on no <sce:leads-to>.
        assert!(!text.contains("Joined1From"), "{text}");
        assert!(!text.contains("Joined1Through3"), "{text}");
    }

    /// docs/adr/0214, D18: a guarantee of progress of several machines none
    /// of which guarantees progress a statement ranges over rests on none,
    /// and its statement is `FALSE`, which the judge says is implied by
    /// nothing; one whose `unless` the member's `unless` must imply is
    /// read so, and `FALSE` where the guarantee writes none. Turns red if a
    /// statement with nothing to rest on is said to hold or is made stronger,
    /// or a member's `unless` is dropped.
    #[test]
    fn a_guarantee_of_progress_of_several_machines_rests_only_on_what_it_may() {
        let alone = write(&lending(
            "",
            "",
            r#"<sce:recurs req="LEND-2" cond="keeper.In('free') || holder.holds"/>"#,
        ))
        .expect("the composition is written");
        let [Kept::Joined(joined)] = alone.guarantees.as_slice() else {
            panic!("one guarantee of several machines: {:?}", alone.guarantees);
        };
        assert!(joined.through.is_empty(), "{joined:?}");
        assert!(joined.strengthened.is_empty(), "{joined:?}");
        assert!(
            alone.text.contains("Joined1 ==\n    FALSE\n\n"),
            "{}",
            alone.text
        );

        let unless = write(&lending(
            r#"<sce:recurs req="KEEPER-2" cond="In('free')" unless="In('lent')"/>"#,
            "",
            r#"<sce:recurs req="LEND-2" cond="keeper.In('free') || holder.holds"/>
            <sce:recurs req="LEND-4" cond="keeper.In('free') || holder.holds"
                unless="keeper.In('lent') || holder.holds"/>"#,
        ))
        .expect("the composition is written");
        let text = &unless.text;
        for expected in [
            "Joined1Unless1(obs) == ",
            "(Joined1Recurs1(m1_obs) => (",
            ")) /\\ (Joined1Unless1(m1_obs) => (FALSE))",
            "Joined2Unless1(obs) == ",
            ")) /\\ (Joined2Unless1(m1_obs) => ((",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// The lending deployment whose keeper and holder each guarantee a step
    /// of their own, the keeper an `<sce:always>` that reads no count
    /// besides, and whose guarantee `LEND-2` is a step of the two
    /// (docs/adr/0214, D19).
    fn lending_steps() -> Documents {
        lending(
            r#"<sce:step req="KEEPER-2" cond="previous(In('free')) || !In('free') || !lending"/>
            <sce:always req="KEEPER-3" cond="!In('lent') || lending"/>"#,
            r#"<sce:step req="HOLDER-2"
                cond="!previous(holds) || holds || sent('#keeper', 'keeper.back')"/>"#,
            r#"<sce:step req="LEND-2"
                cond="!previous(holder.holds) || holder.holds || !keeper.In('free') || holder.sent('#keeper', 'keeper.back')"/>"#,
        )
    }

    /// docs/adr/0214, D19: an `<sce:step>` of the deployment that reads
    /// several machines is stated over each one's last observation and the
    /// one before it: wherever the premises of D13 hold of the last
    /// observations and their counts, each member's `<sce:always>`
    /// guarantees that read no count hold of the one before, and its
    /// `<sce:step>` guarantees of the two, it holds; each part made stronger
    /// is stated too, the one inside `previous()` among them. Turns red if
    /// such a step is refused, `previous()` is not read of the observation
    /// before, a guarantee that reads a count is held of the observation
    /// before, a member's `<sce:step>` is left out of the premises or held
    /// of the last observation alone, or the observations before are not
    /// ranged over.
    #[test]
    fn a_step_of_several_machines_is_stated_over_each_ones_observation_before() {
        let written = write(&lending_steps()).expect("the composition is written");
        let stronger = |at: usize, part: &str, by: bool| Strengthened {
            part: part.to_string(),
            by,
            operator: format!("Joined1Stronger{at}"),
            from: None,
        };
        assert_eq!(
            written.guarantees,
            [Kept::Joined(Joined {
                req: "LEND-2".to_string(),
                form: "step",
                members: vec![0, 1],
                premises: vec![
                    (0, "KEEPER-1".to_string()),
                    (0, "KEEPER-3".to_string()),
                    (0, "KEEPER-2".to_string()),
                    (1, "HOLDER-1".to_string()),
                    (1, "HOLDER-2".to_string()),
                ],
                obligation: "Joined1".to_string(),
                strengthened: vec![
                    stronger(1, "previous(holder.holds)", true),
                    stronger(2, "holder.holds", false),
                    stronger(3, "keeper.In('free')", true),
                    stronger(4, "holder.sent('#keeper', 'keeper.back')", false),
                ],
                through: Vec::new(),
            })]
        );
        let text = &written.text;
        let line = |head: &str| {
            text.lines()
                .find(|line| line.starts_with(head))
                .unwrap_or_else(|| panic!("no line {head:?} in {text}"))
                .to_string()
        };
        let kept = line("Joined1Kept1(obs, sentSoFar, cameBefore) == ");
        assert!(kept.contains("sentSoFar[1] <= cameBefore[1]"), "{kept}");
        assert!(kept.contains("obs.data.lending"), "{kept}");
        // Of the observation before, the keeper's guarantee over counts is
        // no premise, and the holder's only one is over counts.
        let before = line("Joined1Before1(obs) == ");
        assert!(before.contains("obs.data.lending"), "{before}");
        assert!(!before.contains("sentSoFar"), "{before}");
        assert_eq!(
            line("Joined1Before2(obs) == "),
            "Joined1Before2(obs) == TRUE"
        );
        let keeper = line("Joined1Step1(obs, before) == ");
        assert!(keeper.contains("before.observation.conf"), "{keeper}");
        assert!(keeper.contains("obs.data.lending"), "{keeper}");
        let holder = line("Joined1Step2(obs, before) == ");
        assert!(holder.contains("before.observation.data.holds"), "{holder}");
        let keeper_domain = "[conf : SUBSET {\"free\", \"lent\"}, sent : SUBSET {}, \
                             data : [lending : BOOLEAN]]";
        let statement = format!(
            "Joined1 ==\n    \\A m1_obs \\in {keeper_domain}, \
             m1_before \\in [observation : {keeper_domain}], m2_obs \\in [conf : SUBSET {{}}, "
        );
        for expected in [
            "\\* `LEND-2`, which reads `keeper` and `holder`: wherever the guarantees of \
             those members hold,\n\\* of each one's last observation and the one before it, \
             at every count the\n\\* wires allow, it holds (docs/adr/0214, D19).\n",
            "Joined1Admitted(m1_obs, m1_before, m2_obs, m2_before, p_n1, p_n2, p_n3, p_n4) ==\n    \
             p_n2 <= p_n3 /\\ p_n4 <= p_n1 /\\ \
             Joined1Kept1(m1_obs, <<p_n1>>, <<p_n2>>) /\\ \
             Joined1Before1(m1_before.observation) /\\ Joined1Step1(m1_obs, m1_before) /\\ \
             Joined1Kept2(m2_obs, <<p_n3>>, <<p_n4>>) /\\ \
             Joined1Before2(m2_before.observation) /\\ Joined1Step2(m2_obs, m2_before)\n",
            statement.as_str(),
            ", m2_before \\in [observation : [conf : SUBSET {}, ",
            "\\A p_n1, p_n2, p_n3, p_n4 \\in 0..4 : \
             Joined1Admitted(m1_obs, m1_before, m2_obs, m2_before, p_n1, p_n2, p_n3, p_n4) => (",
            "m2_before.observation.data.holds",
            "Joined1Stronger1 ==\n    \\A ",
            "Joined1Stronger4 ==\n    \\A ",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0214, D13: a guarantee of several machines is kept by the
    /// guarantees of each it reads: the module of the discharges states
    /// that what those guarantees admit, at every count the wires allow,
    /// meets it, over each member's states, sends and boolean `<data>` it
    /// reads, and with each part made stronger. Turns red if a premise of
    /// a member is left out, a wire's bound is not stated, a count is not
    /// bounded, or a part made stronger is not stated.
    #[test]
    fn a_guarantee_of_several_machines_is_stated_over_their_guarantees() {
        let written = write(&read(
            "lend_properties.scxml",
            "lend_composed_exploration.scxml",
        ))
        .expect("the composition is written");
        assert_eq!(
            written.guarantees,
            [Kept::Joined(Joined {
                req: "LEND-1".to_string(),
                form: "always",
                members: vec![0, 1],
                premises: vec![(0, "KEEPER-1".to_string()), (1, "HOLDER-1".to_string())],
                obligation: "Joined1".to_string(),
                strengthened: vec![
                    Strengthened {
                        part: "keeper.In('free')".to_string(),
                        by: true,
                        operator: "Joined1Stronger1".to_string(),
                        from: None,
                    },
                    Strengthened {
                        part: "holder.holds".to_string(),
                        by: true,
                        operator: "Joined1Stronger2".to_string(),
                        from: None,
                    },
                ],
                through: Vec::new(),
            })]
        );
        // Neither member keeps a guarantee of the deployment alone.
        assert!(written
            .members
            .iter()
            .all(|member| member.placed.is_empty()));
        let text = &written.text;
        let line = |head: &str| {
            text.lines()
                .find(|line| line.starts_with(head))
                .unwrap_or_else(|| panic!("no line {head:?} in {text}"))
                .to_string()
        };
        let keeper = line("Joined1Kept1(obs, sentSoFar, cameBefore) == ");
        assert!(keeper.contains("obs.conf"), "{keeper}");
        assert!(keeper.contains("sentSoFar[1] <= cameBefore[1]"), "{keeper}");
        let holder = line("Joined1Kept2(obs, sentSoFar, cameBefore) == ");
        assert!(holder.contains("obs.data.holds"), "{holder}");
        assert!(holder.contains("sentSoFar[1] < cameBefore[1]"), "{holder}");
        assert!(
            text.contains(
                "Joined1Admitted(m1_obs, m2_obs, p_n1, p_n2, p_n3, p_n4) ==\n    \
                 p_n2 <= p_n3 /\\ p_n4 <= p_n1 /\\ \
                 Joined1Kept1(m1_obs, <<p_n1>>, <<p_n2>>) /\\ \
                 Joined1Kept2(m2_obs, <<p_n3>>, <<p_n4>>)\n"
            ),
            "{text}"
        );
        let domains = "\\A m1_obs \\in [conf : SUBSET {\"free\"}, sent : SUBSET {}], \
                       m2_obs \\in [conf : SUBSET {}, sent : SUBSET {}, data : [holds : BOOLEAN]] :\n        \
                       \\A p_n1, p_n2, p_n3, p_n4 \\in 0..4 : \
                       Joined1Admitted(m1_obs, m2_obs, p_n1, p_n2, p_n3, p_n4) => (";
        for operator in ["Joined1", "Joined1Stronger1", "Joined1Stronger2"] {
            assert!(
                text.contains(&format!("{operator} ==\n    {domains}")),
                "{operator} in {text}"
            );
        }
        for quantity in [
            "\\* p_n1: the sends `keeper` made of `holder.grant` to `#holder`.",
            "\\* p_n2: the events `keeper.back` that came to `keeper`.",
            "\\* p_n3: the sends `holder` made of `keeper.back` to `#keeper`.",
            "\\* p_n4: the events `holder.grant` that came to `holder`.",
        ] {
            assert!(text.contains(quantity), "{quantity} in {text}");
        }
    }

    /// docs/adr/0214, D13: a guarantee of a member is a premise of one of
    /// several machines only where it reads what the statement ranges over;
    /// one that reads an integer `<data>` is left out, and the statement
    /// still rests on the others. Turns red if a guarantee over an integer
    /// is taken as a premise, or one over the member's sends is not.
    #[test]
    fn a_premise_reads_only_what_a_statement_of_several_machines_ranges_over() {
        let documents = recontracted(
            guaranteeing(
                r#"<sce:always req="GUARD-4" cond="!(post.In('shut') &amp;&amp; gate.In('closed'))"/>"#,
            ),
            1,
            "guard_gate.scxml",
            r#"<sce:assume><sce:always req="GATE-ENV-1"
                cond="_event.name != 'gate.complaint'"/></sce:assume>
            <sce:guarantee>
                <sce:always req="GATE-1" cond="!sent('#post', 'post.revoke')"/>
                <sce:always req="GATE-2" cond="complaints &lt; 2"/>
            </sce:guarantee>"#,
        );
        let written = write(&documents).expect("the composition is written");
        let [Kept::Joined(joined)] = written.guarantees.as_slice() else {
            panic!(
                "one guarantee of several machines: {:?}",
                written.guarantees
            );
        };
        assert_eq!(
            joined.premises,
            [(0, "POST-1".to_string()), (1, "GATE-1".to_string())]
        );
        assert!(
            written
                .text
                .contains("Joined1Kept2(obs, sentSoFar, cameBefore) == ("),
            "{}",
            written.text
        );
        assert!(!written.text.contains("complaints"), "{}", written.text);
    }

    /// docs/adr/0214, D13: a field of a record a member publishes is read of
    /// the `<data>` that holds the record, which is judged as any other: the
    /// condition was taken with nothing of it held. Turns red if
    /// `left.slot.open` is read of no `<data>` (`joined_parts`).
    #[test]
    fn a_field_of_a_record_is_read_of_the_data_that_holds_it() {
        let refused = untranslated(&read(
            "published_values_composed_properties.scxml",
            "published_values_composed_exploration.scxml",
        ));
        assert!(
            refused.iter().any(|refusal| refusal.starts_with(
                "`LOCKERS-1` (<sce:always>): `left.slot` is a <data> that is no boolean"
            )),
            "{refused:?}"
        );
    }

    /// docs/adr/0214, D13: what a guarantee of several machines reads that
    /// no statement of every observation ranges over a finite set of is
    /// refused by name. Turns red if an integer `<data>` or the data a send
    /// carries is read by a statement of several machines, or a call of the
    /// host a member never makes is read (the amendment of 2026-12-14).
    #[test]
    fn what_a_guarantee_of_several_machines_cannot_read_is_refused_by_name() {
        let place = "`GUARD-4` (<sce:always>)";
        let integer = untranslated(&guaranteeing(
            r#"<sce:always req="GUARD-4" cond="!(post.reason &gt; 0 &amp;&amp; gate.In('closed'))"/>"#,
        ));
        assert!(
            integer.iter().any(|refusal| refusal.starts_with(&format!(
                "{place}: `post.reason` is a <data> that is no boolean"
            ))),
            "{integer:?}"
        );
        let carried = untranslated(&guaranteeing(
            r#"<sce:always req="GUARD-4"
                cond="!(gate.sent('#post', 'post.revoke', {reason: 1}) &amp;&amp; post.In('standing'))"/>"#,
        ));
        assert!(
            carried.contains(&format!("{place}: {JOINED_SENT_WITH_DATA}")),
            "{carried:?}"
        );
        // docs/adr/0214, the amendment of 2026-12-14: a call of the host is
        // read of a member as a send is, and one the member never makes is
        // refused by name.
        let called = untranslated(&guaranteeing(
            r#"<sce:always req="GUARD-4"
                cond="!(gate.called('nobody') &amp;&amp; post.In('standing'))"/>"#,
        ));
        assert!(
            called.contains(&format!(
                "{place}: the machine `gate` makes no call of the host's operation `nobody`, so \
                 called() of it reads nothing"
            )),
            "{called:?}"
        );
    }
}
