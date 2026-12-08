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
//! name. [`write`] writes:
//!
//! - **Each machine alone.** Its contract's properties, with each guarantee
//!   of the deployment's properties that reads it after its own, over the
//!   exploration it is judged alone with. A guarantee of the deployment
//!   reads one machine, by its name; one that reads two is refused by name,
//!   and is the product's to judge at a cutoff.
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
//! A circle of discharges is sound because each assumption is a safety
//! property of the events that come and each guarantee holds until the
//! assumption it stands under breaks (Abadi and Lamport 1995): an arrival
//! changes no observation, so the first event that breaks an assumption was
//! sent in a macrostep whose observation its sender's guarantee admits. The
//! judgement holds each machine to ending every macrostep for that reason,
//! and an assumption of progress (`<sce:recurs>`) is discharged by nothing.

use std::collections::BTreeSet;

use crate::ecmascript::parser::parse_expression;
use crate::ecmascript::{BinOp, Expr, ExprKind, UnaryOp};
use crate::forge::model::{Property, PropertyForm};
use crate::formal::document_model::{
    event_tag, event_value, is_tla_identifier, tla_string, Sent, TAKEN_MODULE_NAMES,
};
use crate::formal::FormalError;

use super::deployment::{
    call_of_no_machine, data_of_no_machine, is_fact, unjudged, value_constants, Channel, Documents,
    EVENT_OF_ONE_MACHINE,
};
use super::{
    conditions, count_call, write as write_alone, Counted, PropertiesModule, CAME_COUNT, SENT_COUNT,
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
    /// the guarantee admits holds no event the assumption excludes.
    Guarantee { by: String, obligation: String },
    /// The sender's document, which no discharge names a guarantee of: the
    /// invariant `obligation` states that it makes no send the assumption
    /// excludes.
    Document { obligation: String },
    /// Nothing, for the reason `why`.
    Nothing { why: String },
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
    /// order and then the machines that are no member.
    pub senders: Vec<Sender>,
    /// The invariant that states the assumption excludes no event the
    /// member's exploration gives that no member sends it: where it fails,
    /// the assumption is still one of what is outside the deployment.
    pub outside: String,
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

/// The properties of a deployment as its machines' own, and the module of
/// the discharges between them.
#[derive(Debug, Clone)]
pub struct Composition {
    /// Each member, in the order the exploration names them.
    pub members: Vec<Composed>,
    /// Each assumption a discharge names, in the order first named.
    pub assumptions: Vec<Discharged>,
    /// Each guarantee of the deployment's properties, in document order.
    pub guarantees: Vec<Placed>,
    /// The name of the module of the discharges, and its text.
    pub module: String,
    pub text: String,
}

/// The name of the specification the module of the discharges is run with:
/// one state, of which each discharge is an invariant.
const SPEC: &str = "DischargeSpec";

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
/// is of no machine. What else has no translation is the member's own
/// translation's to refuse.
fn machines_read(expr: &Expr, names: &[&str], read: &mut BTreeSet<usize>) -> Result<(), String> {
    match &expr.kind {
        ExprKind::Ident(name) => Err(data_of_no_machine(name)),
        ExprKind::Member { object, .. } => match &object.kind {
            ExprKind::Ident(name) if name == "_event" => Err(EVENT_OF_ONE_MACHINE.to_string()),
            ExprKind::Ident(name) => member_read(name, names, read),
            _ => Err(
                "a member of what is no machine of the deployment, which has no translation"
                    .to_string(),
            ),
        },
        ExprKind::Call { callee, args } => {
            match &callee.kind {
                ExprKind::Ident(name) if name == "In" || name == "sent" => {
                    return Err(call_of_no_machine(name));
                }
                ExprKind::Ident(name) if name == "previous" => {}
                ExprKind::Member { object, property }
                    if property.text == "In" || property.text == "sent" =>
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
                    return Err(
                        "a call other than <machine>.In(), <machine>.sent() and previous(), \
                         which has no translation in a property of a deployment"
                            .to_string(),
                    );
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
                            machines_read(value, names, read)?;
                        }
                    }
                    _ => machines_read(argument, names, read)?,
                }
            }
            Ok(())
        }
        ExprKind::Unary { operand, .. } => machines_read(operand, names, read),
        ExprKind::Logical { left, right, .. } | ExprKind::Binary { left, right, .. } => {
            machines_read(left, names, read)?;
            machines_read(right, names, read)
        }
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            machines_read(condition, names, read)?;
            machines_read(consequent, names, read)?;
            machines_read(alternate, names, read)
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
    let mut refusals = unjudged(properties);
    let mut refused = Vec::new();
    let mut problems = Vec::new();

    // The member each guarantee of the deployment reads: the one that keeps
    // it alone.
    let mut kept_by: Vec<Vec<&Property>> = vec![Vec::new(); members.len()];
    let mut guarantees = Vec::with_capacity(properties.guarantees.len());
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
                Ok(expr) => machines_read(&expr, &names, &mut read),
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
                guarantees.push(Placed {
                    req: property.req.clone(),
                    form: property.form.element(),
                    member: *member,
                });
            }
            several => {
                let named: Vec<String> = several
                    .iter()
                    .map(|at| format!("`{}`", names[*at]))
                    .collect();
                refusals.push(format!(
                    "{place}: it reads the machines {}, and a property of what two machines \
                     hold together has no translation by composition, which composes what each \
                     machine keeps alone: the product judges it at a cutoff (docs/adr/0214, D9)",
                    named.join(" and ")
                ));
            }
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

    // What each member sends each other by the SCXML Event I/O Processor,
    // which is what comes to the other off a wire. Judged alone, a machine is
    // given what its peers send it by its own exploration, so that names
    // each such event.
    let sent_to = |from: usize, to: usize| -> Vec<&Sent> {
        let target = format!("#{}", names[to]);
        composed[from]
            .written
            .machine
            .tables
            .sends
            .iter()
            .filter(|sent| sent.via.is_empty() && sent.to == target)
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
            if !sends.is_empty() {
                match sender.channels.get(&receiver.name) {
                    Some(Channel::Wire(_)) => {}
                    Some(Channel::Causal) => refusals.push(format!(
                        "the member `{}` sends `#{}` by a binding that declares `delivery: \
                         causal`, which has no translation until the causal group's model is \
                         read (docs/adr/0214, D6)",
                        names[from], names[to]
                    )),
                    None => problems.push(format!(
                        "the member `{}` sends to `#{}`, and the deployment {} binds no \
                         `#{}` for it: what the wire promises is its binding's",
                        names[from],
                        names[to],
                        documents.deployment.display(),
                        names[to]
                    )),
                }
            }
            let statechart = &receiver.documents.machine.model;
            let explored = &receiver.documents.exploration;
            let by_wire = sends.iter().map(|sent| (*sent, false));
            let by_journal = facts.iter().map(|fact| (*fact, true));
            for (sent, fact) in by_wire.chain(by_journal) {
                // How the event comes, as a refusal says it.
                let comes = if fact {
                    format!(
                        "the member `{}` says the fact `{}` into the journal `{}` follows",
                        names[from], sent.event, names[to]
                    )
                } else {
                    format!(
                        "the member `{}` sends `{}` the event `{}`",
                        names[from], names[to], sent.event
                    )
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
                    let given = if fact {
                        "the entries of a journal it follows"
                    } else {
                        "what its peers send it"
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
    // comes to a member, with the destination those sends name.
    let sources = |to: usize, event: &str| -> Vec<(usize, String)> {
        let mut found = Vec::new();
        for from in 0..composed.len() {
            if sent_to(from, to).iter().any(|sent| sent.event == event) {
                found.push((from, format!("#{}", names[to])));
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
            if contract.recurring.contains(&named.assume) {
                refusals.push(format!(
                    "{place}: `{}` is an event that keeps coming (<sce:recurs>), which no \
                     guarantee discharges: progress is discharged in no circle of assumptions, \
                     and over a wire needs the wire's fairness named (docs/adr/0214, D9)",
                    named.assume
                ));
            } else {
                problems.push(format!(
                    "{place}: the properties {} of `{}` assume no `{}`",
                    receiver.documents.properties.path.display(),
                    named.of,
                    named.assume
                ));
            }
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
            let reached = Reached {
                target: &target,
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
                let counted = Counting {
                    names: &names,
                    of,
                    receiver: &contract.counted,
                    sender,
                    events: sends.iter().map(|sent| sent.event.as_str()).collect(),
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
        for keeper in &members[of].follows {
            if position(keeper).is_none() && !members[of].bound_by.contains(keeper) {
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
            outside: format!("Outside{number}"),
        });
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
        (sent.via.is_empty() && sent.to == self.target) || (self.followed && is_fact(sent))
    }

    /// That the send `p_c` of a set of sends comes to the receiver, as the
    /// module of the discharges states it.
    fn stated(&self) -> String {
        let wired = format!("p_c.to = {} /\\ p_c.via = \"\"", tla_string(self.target));
        if self.followed {
            format!(
                "({wired}) \\/ (p_c.to = \"\" /\\ p_c.via = {})",
                tla_string(crate::forge::journal::SEND_TYPE)
            )
        } else {
            wired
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
        None => Err(
            match stated.guarantees.iter().find(|known| known.req == by) {
                Some(other) => Undischarged::Untranslated(format!(
                    "`{by}` is written as <sce:{}>, and a guarantee that discharges an \
                     assumption is an <sce:always>, which every observation meets, the first \
                     too",
                    other.form.element()
                )),
                None => Undischarged::Undeclared(format!(
                    "the properties {} of `{}` guarantee no `{by}`",
                    sender.documents.properties.path.display(),
                    sender.name
                )),
            },
        ),
    }
}

/// The condition of the `<sce:always>` guarantee `by` of `sender` as its
/// document writes it.
fn written_condition<'a>(sender: &'a Composed, by: &str) -> &'a str {
    sender
        .documents
        .properties
        .model
        .guarantees
        .iter()
        .find_map(|known| match &known.form {
            PropertyForm::Always { cond } if known.req == by => Some(cond.as_str()),
            _ => None,
        })
        .unwrap_or_default()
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

/// The condition of the guarantee `by` of `sender` over counts, as its
/// module states it, where it may discharge an assumption over counts
/// (docs/adr/0214, D12); or why it may not.
fn counted_guarantee<'a>(sender: &'a Composed, by: &str) -> Result<&'a str, Undischarged> {
    let kept = kept_of(sender, by)?;
    if !sender.written.contract.kept_counts.contains(by) {
        return Err(Undischarged::Untranslated(format!(
            "`{by}` reads no count, and {BOUNDED_BY_WHAT_CAME}"
        )));
    }
    let cond = written_condition(sender, by);
    let expr = parse_expression(cond.trim())
        .map_err(|refusal| Undischarged::Untranslated(format!("`{by}`: {refusal}")))?;
    counts_alone(&expr).map_err(|why| Undischarged::Untranslated(format!("`{by}`: {why}")))?;
    Ok(kept)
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
        let sent = counted
            .sent
            .iter()
            .map(|(destination, event)| {
                self.of(Quantity::Sent {
                    member,
                    destination: destination.clone(),
                    event: event.clone(),
                })
            })
            .collect();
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

/// What a discharge over counts is of: the receiver and the counts its
/// assumption reads, the sender, and the events the sender's sends bring
/// the receiver (docs/adr/0214, D12).
struct Counting<'a> {
    names: &'a [&'a str],
    of: usize,
    receiver: &'a Counted,
    sender: usize,
    events: BTreeSet<&'a str>,
    number: usize,
    suffix: &'a str,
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

/// What holds the sends of `sender` to an assumption over counts, and the
/// statements of its obligation (docs/adr/0214, D12): the guarantee `by`,
/// where a discharge names one, or the sender's document alone. The
/// obligation states that at every count the wires and the guarantee allow
/// each event the sender's sends bring the receiver is one the assumption
/// lets come. A wire forges and repeats nothing (D6), so what came of an
/// event, the event that comes now with it, is at most what its one sender
/// sent; what came to the sender likewise; and the guarantee holds of the
/// sender's counts at that moment (D10).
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
    let mut quantities = Quantities::default();
    let (sent, came) = quantities.of_receiver(receiver, of);
    let mut holds = Vec::new();
    for (event, variable) in receiver.came.iter().zip(&came) {
        if let Some(bound) = one_source(names, of, event, sources)? {
            let wire = quantities.of(bound);
            holds.push(format!(
                "{variable} + (IF VariantTag(p_e) = {} THEN 1 ELSE 0) <= {wire}",
                tla_string(&event_tag(event))
            ));
        }
    }
    let mut kept_text = String::new();
    if let Some(by) = by {
        let kept = counted_guarantee(sender, by)?;
        let counted = &sender.written.contract.counted;
        let (sent_by, came_to) = quantities.of_receiver(counted, counting.sender);
        for (event, variable) in counted.came.iter().zip(&came_to) {
            if let Some(bound) = one_source(names, counting.sender, event, sources)? {
                let wire = quantities.of(bound);
                holds.push(format!("{variable} <= {wire}"));
            }
        }
        kept_text = format!("CountKept{suffix}(sentSoFar, cameBefore) == {kept}\n\n");
        holds.push(format!(
            "CountKept{suffix}(<<{}>>, <<{}>>)",
            sent_by.join(", "),
            came_to.join(", ")
        ));
    }
    let events: Vec<String> = counting
        .events
        .iter()
        .map(|event| event_value(event))
        .collect();
    let holds = if holds.is_empty() {
        "TRUE".to_string()
    } else {
        holds.join(" /\\ ")
    };
    let legend = quantities.legend(names);
    let text = format!(
        "\\* What `{}` sends `{}`, held to an assumption over counts: at every count\n\
         \\* the wires and the guarantee allow, the event that comes is one the\n\
         \\* assumption lets come.\n\
         {legend}\
         {kept_text}\
         Counted{suffix} ==\n    \
         \\A p_e \\in {{{}}} :\n        \
         {}(({holds}) => Assumed{number}(p_e, <<{}>>, <<{}>>))\n\n",
        names[counting.sender],
        names[of],
        events.join(", "),
        quantities.bound(),
        sent.join(", "),
        came.join(", ")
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

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::forge::model::{ForgeDocument, PropertiesModel};
    use crate::formal::document_model::Reading;
    use crate::formal::properties::{read_subject, Subject};

    /// A document of the fixture the properties judge is run on.
    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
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
                Placed {
                    req: "GUARD-1".to_string(),
                    form: "always",
                    member: 0
                },
                Placed {
                    req: "GUARD-2".to_string(),
                    form: "always",
                    member: 1
                },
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
                    outside: "Outside1".to_string(),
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
                    outside: "Outside2".to_string(),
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

    /// docs/adr/0214, D9: what a guarantee of a deployment cannot say by
    /// composition is refused by name. Turns red if a guarantee that reads
    /// two machines is placed on one of them, a state that stays reachable
    /// is judged of a machine alone, a name is read of no machine or of a
    /// machine that is no member, an assumption is taken on the
    /// deployment's own properties, a condition that reads no machine
    /// passes for nothing, or a guarantee takes the name of one its machine
    /// states.
    #[test]
    fn what_composition_cannot_say_of_a_deployment_is_refused_by_name() {
        let always = |cond: &str| format!(r#"<sce:always req="GUARD-1" cond="{cond}"/>"#);
        let place = "`GUARD-1` (<sce:always>)";
        for (guarantees, refusal) in [
            (
                always("!(post.In('shut') &amp;&amp; gate.In('closed'))"),
                format!(
                    "{place}: it reads the machines `post` and `gate`, and a property of what \
                     two machines hold together has no translation by composition, which \
                     composes what each machine keeps alone: the product judges it at a cutoff \
                     (docs/adr/0214, D9)"
                ),
            ),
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
    /// discharged, a guarantee that reads a state or the data a send
    /// carries, or one of another form, is taken to discharge, a name
    /// neither contract states is passed over, or a machine that sends the
    /// receiver nothing is said to discharge.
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
                "{of_post}: `POST-ENV-1` is an event that keeps coming (<sce:recurs>), which no \
                 guarantee discharges: progress is discharged in no circle of assumptions, and \
                 over a wire needs the wire's fairness named (docs/adr/0214, D9)"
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
    /// by no transition, a send with no binding is given a wire, or a
    /// binding of a causal group is read as one.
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

        let mut causal = yard("guard_composed_exploration.scxml");
        causal.members[2]
            .channels
            .insert("gate".to_string(), Channel::Causal);
        assert_eq!(
            untranslated(&causal),
            [
                "the member `bell` sends `#gate` by a binding that declares `delivery: causal`, \
              which has no translation until the causal group's model is read (docs/adr/0214, \
              D6)"
            ]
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
                    outside: "Outside1".to_string(),
                },
                Discharged {
                    req: "STOCK-ENV-1".to_string(),
                    of: 0,
                    senders: vec![Sender {
                        name: "tally".to_string(),
                        member: Some(1),
                        by: guarantee("TALLY-1", "Discharge2x2"),
                    }],
                    outside: "Outside2".to_string(),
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
}
