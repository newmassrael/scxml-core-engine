//! Properties of a deployment of machines (docs/adr/0214, D6 to D8): the
//! product of its members' models, and each guarantee stated over it.
//!
//! A properties document and an exploration document may be of a deployment
//! (`<sce:deployment src>`). The exploration names the members of the product,
//! each by its name in the deployment with the exploration it is judged alone
//! with, and the most events a wire holds. [`read`] reads the deployment's
//! YAML, each member's machine and its exploration; [`write()`] writes one
//! module for each member, the module the member is judged alone as, and the
//! product's module beside them:
//!
//! - **Members.** The product instantiates each member's module over
//!   variables of its own (`M<k> == INSTANCE ... WITH`), so a member takes
//!   the steps it takes alone and is observed as it is alone.
//! - **Wires.** What a step of a member sends another member by the SCXML
//!   Event I/O Processor is put on the wire between them, and a delivery is
//!   the receiver's `Arrive` of it. An event a member sends is no event the
//!   receiver's exploration gives: the receiver's module holds its name, and
//!   the events its exploration names for it are left out.
//! - **The meaning of a wire is its binding's.** In the order sent where the
//!   sender's binding declares `ordering: required`, in any order where it
//!   does not; never lost where it declares `receipt: durable`, and where
//!   it does not the wire may drop any event it holds. A safety property of
//!   the product then holds of every deployment with those bindings.
//! - **Journals.** A fact a member says into its journal comes to each
//!   member whose deployment entry follows it (`follows:`), and is that
//!   member's `Arrive` of the fact's event (docs/adr/0214, D5). The journal
//!   between the two is an instance of `docs/formal/JournalService.tla`,
//!   what a reader of a journal may rely on: the step that says a fact is
//!   its `Extend`, and the follower taking the next entry its `Take`, in
//!   the order said, each once, none passed. No binding is read for it.
//! - **Links.** A link a member imports whose host opens its instances is an
//!   instance of `docs/formal/LinkChannel.tla`, what its host may post
//!   (docs/adr/0214, the amendment of 2026-12-09): an instance's open, each
//!   frame as its row's event or a refusal, and its close are each one step
//!   of the link's model and the member's `Arrive` of the event, with a value
//!   its exploration names. A frame of an instance that is closed arrives
//!   nowhere. The engine's promises of a link's frames are constants of the
//!   product's module ([`LINK_PARTS`]), which every run gives TRUE; whether
//!   a refusal of the link can close its instance is the link's own
//!   ([`Link::refusal_closes`]), given to its instance alone.
//! - **Causal groups.** What a member sends by a binding of `delivery:
//!   causal` is a change in the binding's group, whatever its route names,
//!   and comes to each other member of the group's view the product holds
//!   (docs/adr/0214, D6; docs/adr/0085, section 3). The group is an
//!   instance of `docs/formal/CausalGroup.tla`, what a member of one may
//!   rely on: the step that sends is its `Make`, and a member taking a
//!   change its `Deliver`, once, after each change its maker had
//!   delivered. A machine of the view that is no member stays the
//!   environment's, and what it makes the reader's exploration gives.
//! - **The cutoff.** The most events that arrive at each member, from its
//!   environment, off its wires, off the journals it follows, off the links
//!   it imports and off the causal groups it reads alike, is its own
//!   exploration's; the most a wire holds, the most entries a journal holds
//!   and the most changes a causal group holds are the product
//!   exploration's. A verdict that holds where a count was reached names it.
//! - **Progress.** Where a guarantee is of progress the module states what
//!   one is judged with, which the judgement names: each member is owed
//!   what it is owed alone, its interpreter not starved and its delayed
//!   sends coming due; a wire whose binding declares `receipt: durable`
//!   delivers what it holds, and one whose binding does not is owed
//!   nothing, so it may hold or drop an event for ever; a member that
//!   follows a journal goes on taking its entries, and a member of a
//!   causal group goes on taking its changes. The environment is owed
//!   nothing. A behaviour that ends at a count judges nothing of progress.
//!
//! A guarantee is written in any form one of a machine is, a condition
//! reading each member by its name (`first.In('holding')`, `first.count`,
//! `first.sent('#ledger', 'ev')`) at its last observation, and inside the
//! `previous()` of an `<sce:step>` at the observation before that one.
//! `<sce:always>` and `<sce:step>` are invariants of the product,
//! `<sce:recurs>` and `<sce:leads-to>` properties of it under what progress
//! is judged with, and `<sce:possible>` is `AG EF` over its graph.
//! `<sce:assume>`, observers and `<sce:refines>` are refused by name. That
//! every macrostep of a member ends is its own judgement alone, and is not
//! judged again over the product.
//!
//! The product is one of two routes to a verdict (docs/adr/0214, D9). Where
//! the exploration is composed, [`composition`](super::composition) judges
//! each member alone by its contract, which [`read`] reads with the member,
//! and searches no product; this module then gives it what the two routes
//! read alike: the members, their bindings and what the properties of a
//! deployment may not hold on either route.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::ecmascript::parser::parse_expression;
use crate::ecmascript::{Expr, ExprKind};
use crate::forge::expr::MEMBER_READ;
use crate::forge::model::{ExplorationModel, ForgeDocument, PropertiesModel, PropertyForm};
use crate::formal::behaviour;
use crate::formal::document_flat::{DELAYED_CAPACITY, NO_OVERFLOW, QUEUE_CAPACITY};
use crate::formal::document_model::{
    self, event_tag, is_tla_identifier, tla_string, Carriage, Comparison, InstanceSent, Scope,
    Sent, Tla, Ty, Typed, CUT_TO_TLC, ERROR_COMMUNICATION, MESH_PREFIX, PARTS, SEND_INSTANCE_TAG,
    SEND_TAG, TAKEN_MODULE_NAMES, VALUE_PARTS,
};
use crate::formal::json_object::{MemberRead, UnexploredMember};
use crate::formal::static_terms::code_points;
use crate::formal::text_forms::{self, SentTo};
use crate::formal::FormalError;
use crate::mesh::deploy::{
    parse_deploy, DeliveryMode, OrderingRequirement, ReceiptMode, SessionKeySource, SessionsConfig,
};
use crate::model::SCXMLModel;
use crate::run_trace::Fired;

use super::children::{
    CHILDREN_FAIR, COPIES_NO_OVERFLOW, HAND_OFF_BOUND, INSIDE, STEP_ENABLED, WITHIN_HAND_OFFS,
};
use super::refinement::ModuleFacts;
use super::{
    asked_from, atoms, beside, built_as, called_arguments, condition_asked_from, conditions,
    formula, named_words, outside_values, read_forge, read_machine, read_statechart, same_file,
    sent_arguments, state_argument, strengthen, together_text, unselected_variant, write_as,
    AsMember, Check, Guarantee, Judged, Named, Observed, Over, PropertiesModule, Read, Slot, Spec,
    Strengthened, Unread, World, INTEGER_RANGE, PREVIOUS_INSIDE_PREVIOUS, PREVIOUS_OF_A_STEP,
    PREVIOUS_TAKES_ONE, ROOT, SENT_SO_FAR, WITHIN_INTEGER_RANGE, WITHIN_MOST,
};

/// What a sender's binding promises of the wire to its target
/// (docs/adr/0214, D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Promise {
    /// `ordering: required`: the wire delivers in the order sent.
    pub ordered: bool,
    /// `receipt: durable`: the wire loses nothing it holds.
    pub durable: bool,
}

/// The causal group a binding of `delivery: causal` names (docs/adr/0085,
/// section 3.3): its name, and the machines of its view by their names in
/// the deployment, in the order the view writes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CausalView {
    pub(super) name: String,
    pub(super) machines: Vec<String>,
}

/// A binding of a member for a route it may send to, as the product reads
/// it: a wire and what it promises, or the causal group each change sent by
/// it is made in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Channel {
    Wire(Promise),
    Causal(CausalView),
}

/// A machine the product holds as a family of sessions (docs/adr/0214, the
/// amendment of 2026-12-09, S1): how many, and how an input finds its
/// session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Family {
    /// How many sessions the product holds, from the exploration.
    pub(super) sessions: u32,
    pub(super) keyed: Keyed,
    /// Of an open machine, the most instances the router binds a name of at
    /// once (`members.max_instances`, docs/adr/0214, the amendment of
    /// 2026-12-09, S18); none of a pool.
    pub(super) max_instances: Option<u32>,
}

/// How an input of a family finds the session it is given to (S4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Keyed {
    /// A pool keyed by this field of an event's data
    /// (`sessions.key_from: data.<field>`).
    Field(String),
    /// A pool keyed by the client (`sessions.key_from: client`): the name of
    /// the machine whose session sent the event, the empty key for an event
    /// from outside.
    Client,
    /// An open machine (`instances: open`), whose instances the environment
    /// opens and an event from outside comes to.
    Opened,
}

/// One machine of the product, as it was read.
#[derive(Debug, Clone)]
pub struct Member {
    /// The machine's name in the deployment, which a condition reads it by
    /// and another machine sends to it by (`#name`).
    pub name: String,
    /// The documents the member is judged alone with: its machine, the
    /// exploration that names what its environment gives it, and properties
    /// that state nothing, since those judged are the deployment's.
    pub documents: super::Documents,
    /// What the deployment runs many of where it runs the machine as more
    /// than one session, of which the product holds one (docs/adr/0214, D6):
    /// the words a verdict names the bound by.
    pub one_of: Option<&'static str>,
    /// The member's binding for each route it binds, by the route's name with
    /// no `#`: the machine a wire goes to, or any route of a causal group.
    pub(super) channels: BTreeMap<String, Channel>,
    /// The documents the member is judged alone with by its own properties,
    /// where the deployment's properties name them its contract
    /// (docs/adr/0214, D9): what it assumes of its peers and what it
    /// guarantees them. The product reads none of it.
    pub contract: Option<super::Documents>,
    /// Every machine of the deployment that binds this one, by its name in
    /// order of name, a member or not: the machines that may send it events.
    pub(super) bound_by: Vec<String>,
    /// Every other machine of the deployment with a causal binding whose
    /// group's view names this one, by its name in order of name, a member
    /// or not: the machines that may make a change it reads
    /// (docs/adr/0214, D6).
    pub(super) heard_from: Vec<String>,
    /// Each machine of the deployment whose journal this one follows
    /// (`follows:`, docs/adr/0114, D4), by its name in the order written, a
    /// member or not: each fact that machine says comes to this one. An
    /// observed stream it follows (`streams:`) is no machine of the
    /// deployment, and its entries are the environment's to give.
    pub(super) follows: Vec<String>,
    /// The events of the entries of each observed stream the machine
    /// follows: no machine of the deployment writes them, so each stays the
    /// environment's to give, whatever a member says.
    pub(super) observed: BTreeSet<String>,
    /// The field of an entry's data that names the session an entry the
    /// machine follows is delivered to, where its pool keys its sessions by
    /// one (`sessions.key_from: data.<field>`, docs/adr/0114, D4): a session
    /// then takes the entries of its key and no other. None where the pool
    /// keeps one session that takes every entry, and for a machine that is
    /// no pool.
    pub(super) keyed_by: Option<String>,
    /// The family the product holds the machine as, where its exploration
    /// names how many sessions of it there are (docs/adr/0214, the amendment
    /// of 2026-12-09, S1); none for the one session of D6.
    pub(super) family: Option<Family>,
}

impl Member {
    /// Each route by which a send of this member comes to the machine the
    /// deployment names `receiver`, by the route's name with no `#`, with
    /// this member's binding for it where it binds one (docs/adr/0214, D6
    /// and D17). First the receiver's own name, unless the binding for it is
    /// causal: a send by a binding of `delivery: causal` is a change in its
    /// group whatever its route names, and no event to the machine the route
    /// may name. Then, for another machine than this one, each route of a
    /// causal binding whose group's view names the receiver, by which the
    /// change comes to each member of the view other than its maker.
    pub(super) fn routes_to(&self, receiver: &str) -> Vec<(String, Option<&Channel>)> {
        let own = self.channels.get(receiver);
        let mut routes = Vec::new();
        if !matches!(own, Some(Channel::Causal(_))) {
            routes.push((receiver.to_string(), own));
        }
        if receiver != self.name {
            for (route, channel) in &self.channels {
                if let Channel::Causal(view) = channel {
                    if view.machines.iter().any(|machine| machine == receiver) {
                        routes.push((route.clone(), Some(channel)));
                    }
                }
            }
        }
        routes
    }

    /// What carries the events this member sends `receiver`, as the key of
    /// an obligation of a composition reads it (docs/adr/0214, D15): the
    /// member's binding for each route its sends come to the receiver by
    /// (`routes_to`), a wire and what it promises or the causal group a
    /// route of it is a change in, with that route (D17), and the journal of
    /// this member the receiver follows; `none` where neither is.
    pub fn carried_to(&self, receiver: &Member) -> String {
        let mut said = Vec::new();
        for (route, channel) in self.routes_to(&receiver.name) {
            match channel {
                Some(Channel::Wire(promise)) => said.push(format!(
                    "wire, ordering: {}, receipt: {}",
                    if promise.ordered { "required" } else { "none" },
                    if promise.durable { "durable" } else { "none" }
                )),
                Some(Channel::Causal(view)) => said.push(format!(
                    "causal group {} of {} by #{route}",
                    view.name,
                    view.machines.join(", ")
                )),
                None => {}
            }
        }
        if receiver.follows.contains(&self.name) {
            said.push("the journal the receiver follows".to_string());
        }
        if said.is_empty() {
            "none".to_string()
        } else {
            said.join("; ")
        }
    }
}

/// The documents of a judgement of a deployment (docs/adr/0214, D7 and D8):
/// its properties, the exploration that names the product, the deployment's
/// YAML, and each member in the order the exploration names them.
#[derive(Debug, Clone)]
pub struct Documents {
    pub properties: Read<PropertiesModel>,
    pub exploration: Read<ExplorationModel>,
    /// The deployment's YAML, as the documents name it.
    pub deployment: PathBuf,
    pub members: Vec<Member>,
}

/// Read what `properties` and `exploration`, each of a deployment, name:
/// the deployment at `deployed`, which the exploration must name too
/// (`explored`), and for each member the exploration names, the machine the
/// deployment gives that name and the exploration the member is judged alone
/// with, which must be of that machine. Each member's machine is read under
/// what `reading` gives the build of it, as the machine of a judgement of
/// one machine is.
pub(super) fn read(
    properties: Read<PropertiesModel>,
    exploration: Read<ExplorationModel>,
    deployed: PathBuf,
    explored: &Path,
    reading: crate::formal::document_model::Reading<'_>,
) -> Result<Documents, Unread> {
    if !same_file(&deployed, explored) {
        return Err(Unread::Formal(FormalError::Declaration {
            manifest: exploration.path.display().to_string(),
            problems: vec![format!(
                "explores the deployment {}, and the properties {} are of the deployment {}",
                explored.display(),
                properties.path.display(),
                deployed.display()
            )],
        }));
    }
    let config = parse_deploy(&deployed).map_err(|refused| {
        Unread::Formal(FormalError::Declaration {
            manifest: deployed.display().to_string(),
            problems: vec![refused.to_string()],
        })
    })?;
    let mut problems = Vec::new();
    let mut members = Vec::with_capacity(exploration.model.members.len());
    for written in &exploration.model.members {
        // A machine's name is one machine of a deployment, whichever device
        // runs it.
        let Some(machine) = config
            .topology
            .values()
            .find_map(|device| device.machines.get(&written.machine))
        else {
            problems.push(format!(
                "the member `{}` is no machine of the deployment {}",
                written.machine,
                deployed.display()
            ));
            continue;
        };
        let Some(source) = machine.source_path() else {
            problems.push(format!(
                "the member `{}` is a child session an <invoke> of another machine starts \
                 (`invoked_by`): it is part of its parent's model, and is no member of a product",
                written.machine
            ));
            continue;
        };
        let machine_path = beside(&deployed, source);
        let alone = beside(&exploration.path, &written.exploration);
        let (text, model) = read_forge(&alone, |document| match document {
            ForgeDocument::Exploration(model) => Ok(model),
            other => Err(other.kind().as_attr()),
        })?;
        match Named::by(&alone, model.subject()) {
            Some(Named::Machine(of)) if same_file(&of, &machine_path) => {}
            other => {
                problems.push(format!(
                    "the member `{}` is the machine {}, and its exploration {} explores {}",
                    written.machine,
                    machine_path.display(),
                    alone.display(),
                    named_words(other.as_ref())
                ));
                continue;
            }
        }
        let statechart = read_statechart(&machine_path, built_as(&model, reading))?;
        // docs/adr/0214, the amendment of 2026-12-09, S27: a member's model
        // holds the children its <invoke>s start, each document read as it
        // is written, as where the machine is judged alone.
        let children = super::children::read(
            &statechart,
            built_as(&model, reading).with_features(None).undeployed(),
        )?;
        if model.features.is_none() {
            if let Some(line) = &statechart.model.product_line {
                return Err(Unread::Formal(unselected_variant(
                    &alone,
                    &machine_path,
                    line,
                )));
            }
        }
        let channels = machine
            .bindings
            .iter()
            .map(|(target, binding)| {
                // The deploy refuses a causal binding that names no group,
                // and a group on a binding that is not causal.
                let channel = match (binding.delivery, binding.group.as_ref()) {
                    (Some(DeliveryMode::Causal), Some(group)) => Channel::Causal(CausalView {
                        name: group.name.clone(),
                        machines: group
                            .view
                            .iter()
                            .map(|entry| view_machine(entry).to_string())
                            .collect(),
                    }),
                    _ => Channel::Wire(Promise {
                        ordered: matches!(binding.ordering, OrderingRequirement::Required),
                        durable: matches!(binding.receipt(), ReceiptMode::Durable),
                    }),
                };
                (target.name().to_string(), channel)
            })
            .collect();
        // docs/adr/0214, the amendment of 2026-12-09, S1: a family of the
        // sessions the exploration names, of a keyed pool or an open
        // machine. A pool keyed by nothing keeps one session, which is then
        // exact; written of a machine that is one session, it is a problem.
        let family = match written.sessions {
            None => None,
            Some(sessions) => {
                let keyed = match machine.sessions.as_ref().map(SessionsConfig::key_source) {
                    Some(Ok(SessionKeySource::Field(field))) => Ok(Some(Keyed::Field(field))),
                    Some(Ok(SessionKeySource::Client)) => Ok(Some(Keyed::Client)),
                    Some(Ok(SessionKeySource::One)) if sessions == 1 => Ok(None),
                    Some(Ok(SessionKeySource::One)) => Err(format!(
                        "the member `{}` holds {sessions} sessions (`sessions`), and the pool \
                         keys its sessions by nothing (`key_from: none`), so it keeps one",
                        written.machine
                    )),
                    Some(Err(why)) => Err(format!(
                        "the member `{}` holds {sessions} sessions (`sessions`), and its pool \
                         names no key the product reads: {why}",
                        written.machine
                    )),
                    None if machine.is_open() => match machine.members {
                        Some(terms) if sessions > terms.max_instances => Err(format!(
                            "the member `{}` holds {sessions} sessions (`sessions`), more than \
                             the {} instances its deployment lets stand at once \
                             (`members.max_instances`)",
                            written.machine, terms.max_instances
                        )),
                        _ => Ok(Some(Keyed::Opened)),
                    },
                    None => Err(format!(
                        "the member `{}` holds {sessions} sessions (`sessions`), and the \
                         deployment runs it as one session: neither a pool (`sessions:`) nor an \
                         open machine (`instances: open`)",
                        written.machine
                    )),
                };
                let max_instances = machine.members.as_ref().map(|terms| terms.max_instances);
                match keyed {
                    Ok(keyed) => keyed.map(|keyed| Family {
                        sessions,
                        max_instances: max_instances.filter(|_| keyed == Keyed::Opened),
                        keyed,
                    }),
                    Err(problem) => {
                        problems.push(problem);
                        continue;
                    }
                }
            }
        };
        let one_of = if written.sessions.is_some() {
            None
        } else if machine.sessions.is_some() {
            Some("session of the pool")
        } else if machine.is_open() {
            Some("instance of the open machine")
        } else {
            None
        };
        let bound_by: BTreeSet<String> = config
            .topology
            .values()
            .flat_map(|device| device.machines.iter())
            .filter(|(_, other)| {
                other
                    .bindings
                    .keys()
                    .any(|target| target.name() == written.machine)
            })
            .map(|(name, _)| name.clone())
            .collect();
        let heard_from: BTreeSet<String> = config
            .topology
            .values()
            .flat_map(|device| device.machines.iter())
            .filter(|(name, other)| {
                **name != written.machine
                    && other.bindings.values().any(|binding| {
                        matches!(binding.delivery, Some(DeliveryMode::Causal))
                            && binding.group.as_ref().is_some_and(|group| {
                                group
                                    .view
                                    .iter()
                                    .any(|entry| view_machine(entry) == written.machine)
                            })
                    })
            })
            .map(|(name, _)| name.clone())
            .collect();
        let follows: Vec<String> = machine
            .follows
            .iter()
            .filter(|followed| {
                config
                    .topology
                    .values()
                    .any(|device| device.machines.contains_key(followed.as_str()))
            })
            .cloned()
            .collect();
        let keyed_by = match machine.sessions.as_ref().map(SessionsConfig::key_source) {
            Some(Ok(SessionKeySource::Field(field))) => Some(field),
            _ => None,
        };
        let observed = match crate::mesh::topology::observed_entry_events(
            &written.machine,
            &config,
            deployed.parent().unwrap_or_else(|| Path::new("")),
        ) {
            Ok(observed) => observed,
            Err(refused) => {
                problems.push(format!(
                    "the member `{}` follows an observed stream whose entries cannot be read: \
                     {refused}",
                    written.machine
                ));
                continue;
            }
        };
        let explored = Read {
            path: alone,
            text,
            model,
        };
        // docs/adr/0214, D9: the properties the machine is judged alone by,
        // read with the exploration it is judged alone with, where the
        // deployment's properties name them.
        let named = properties
            .model
            .contracts
            .iter()
            .find(|contract| contract.machine == written.machine);
        let contract = match named {
            Some(named) => {
                let path = beside(&properties.path, &named.properties);
                let (text, model) = read_forge(&path, |document| match document {
                    ForgeDocument::Properties(model) => Ok(model),
                    other => Err(other.kind().as_attr()),
                })?;
                match Named::by(&path, model.subject()) {
                    Some(Named::Machine(of)) if same_file(&of, &machine_path) => {}
                    other => {
                        problems.push(format!(
                            "the member `{}` is the machine {}, and the properties {} its \
                             contract names are of {}",
                            written.machine,
                            machine_path.display(),
                            path.display(),
                            named_words(other.as_ref())
                        ));
                        continue;
                    }
                }
                let mut own = read_machine(
                    Read { path, text, model },
                    explored.clone(),
                    &machine_path,
                    &machine_path,
                    reading,
                )?;
                own.deployed_as = Some(written.machine.clone());
                Some(own)
            }
            None => None,
        };
        members.push(Member {
            name: written.machine.clone(),
            documents: super::Documents {
                machine: statechart,
                properties: Read {
                    path: properties.path.clone(),
                    text: String::new(),
                    model: PropertiesModel {
                        name: properties.model.name.clone(),
                        machine: None,
                        deployment: properties.model.deployment.clone(),
                        contracts: Vec::new(),
                        discharges: Vec::new(),
                        observers: Vec::new(),
                        assumptions: Vec::new(),
                        arrives_settled: false,
                        guarantees: Vec::new(),
                        invariants: Vec::new(),
                        noninterference: Vec::new(),
                        refinement: None,
                        source_location: None,
                    },
                },
                observers: Vec::new(),
                promise: None,
                exploration: explored,
                deployed_as: None,
                children,
            },
            one_of,
            channels,
            contract,
            bound_by: bound_by.into_iter().collect(),
            heard_from: heard_from.into_iter().collect(),
            follows,
            observed,
            keyed_by,
            family,
        });
    }
    for contract in &properties.model.contracts {
        let member = exploration
            .model
            .members
            .iter()
            .any(|written| written.machine == contract.machine);
        if !member {
            problems.push(format!(
                "names no member `{}`, and the properties {} name its contract: a contract is \
                 of a machine the exploration names",
                contract.machine,
                properties.path.display()
            ));
        }
    }
    if !problems.is_empty() {
        return Err(Unread::Formal(FormalError::Declaration {
            manifest: exploration.path.display().to_string(),
            problems,
        }));
    }
    Ok(Documents {
        properties,
        exploration,
        deployment: deployed,
        members,
    })
}

/// The machine an entry of a causal group's view names (`<device>/<machine>`,
/// docs/adr/0085, section 3.3): a machine's name is one machine of a
/// deployment, whichever device runs it.
fn view_machine(entry: &str) -> &str {
    entry.split_once('/').map_or(entry, |(_, machine)| machine)
}

/// A wire of the product: the session it runs from, by its place among the
/// product's sessions (`Product::sessions`), and the member it runs to, by
/// its place among the members, and what the sender's binding promises of
/// it. Each session of a family sends on a wire of its own; a wire to a
/// family brings each event to the session of its key (docs/adr/0214, the
/// amendment of 2026-12-09, S4, S5). Where no member is a family, a session's
/// place is its member's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wire {
    pub from: usize,
    pub to: usize,
    pub ordered: bool,
    pub durable: bool,
    /// Whether the wire carries the sender's sends to an instance of the
    /// open machine it runs to (`SendInstance`), each taken by the instance
    /// that stands under its id, and not its sends to the member's name
    /// (docs/adr/0214, the amendment of 2026-12-09, S18).
    pub instances: bool,
}

/// A journal of the product as one member follows it (docs/adr/0214, D5):
/// the member that keeps it and says its facts, and the member that follows
/// it, by their places in the product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Journal {
    pub kept_by: usize,
    pub followed_by: usize,
}

/// What a reader of a journal may rely on (docs/adr/0115, D1), by its
/// module's name and its text, compiled in as the semantics are: a product
/// instantiates it once for each journal a member follows, and a judge that
/// runs the product stages it beside the product's module.
pub const JOURNAL_SERVICE: (&str, &str) = (
    "JournalService",
    checkout_file!("docs/formal/JournalService.tla"),
);

/// What a link a member imports promises of the instances its host opens
/// (docs/adr/0111, D1 to D3), by its module's name and its text, compiled in
/// as the journal's is: a product instantiates it once for each link a member
/// imports, and a judge that runs the product stages it beside the product's
/// module (docs/adr/0214, the amendment of 2026-12-09).
pub const LINK_CHANNEL: (&str, &str) =
    ("LinkChannel", checkout_file!("docs/formal/LinkChannel.tla"));

/// What the engine promises of the frames of a link, each a part of
/// [`LINK_CHANNEL`]: a frame of an instance no longer held is discarded, and
/// a stream that lost where its frames start hands on nothing more. A product
/// that holds a link declares each as a constant of its own module, which
/// every run of the judge gives TRUE ([`Product::config`]); a run that gives
/// one FALSE is the product without that promise. Whether a refusal can close
/// its instance is no promise but the link's own, which its instance is given
/// ([`Link::refusal_closes`]).
pub const LINK_PARTS: [&str; 2] = ["DiscardStale", "LostStops"];

/// The constant of [`LINK_CHANNEL`] that says every refusal of the link leaves
/// its instance open, which the product gives each link's instance as the link
/// declares it ([`Link::refusal_closes`]).
const REFUSAL_KEEPS_OPEN: &str = "RefusalKeepsOpen";

/// A link of the product (docs/adr/0214, the amendment of 2026-12-09): an
/// `<sce:import kind="link">` of a member whose link names an
/// `<sce:opened>`, as the build reads the import ([`crate::model::LinkKind`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The member that imports it, by its place in the product.
    pub member: usize,
    /// The alias the member imports it under.
    pub alias: String,
    /// The line of the member's document the import is written on.
    pub line: Option<u32>,
    /// The most instances the link holds at once (`<sce:instances capacity>`).
    pub capacity: u32,
    /// How many listeners the link names its host accepts instances on: none
    /// where the host opens each instance on its own.
    pub listeners: usize,
    /// The event the host posts as it opens an instance.
    pub opened: String,
    /// The event of each row of the link, in the order its rows first name
    /// them (`crate::forge::link_rows::type_rows`).
    pub rows: Vec<String>,
    /// The event a refusal is posted as, where the link declares one.
    pub refused: Option<String>,
    /// A refusal of the link can close its instance
    /// ([`crate::model::LinkKind::refusal_closes`]): the link frames a stream
    /// by its framer's header and a header can be refused, so its generated
    /// link hands on the refusal of a header with `closes` true and reads
    /// nothing more of the stream, for its host to close the instance. False
    /// for a link of datagrams and for a stream whose header refuses none,
    /// whose every refusal leaves the instance open. Its instance is given
    /// `RefusalKeepsOpen` as the negation of it.
    pub refusal_closes: bool,
    /// The event an instance's close posts, where the link declares one.
    pub closed: Option<String>,
    /// The values the member's exploration names for each event of the link a
    /// transition of the member takes, by the event's name, each a value of
    /// the member's events. An event no transition takes is not here, and is
    /// posted to no one.
    pub values: BTreeMap<String, Vec<String>>,
}

impl Link {
    /// Every event the link posts, each with the name of the set of its
    /// values in the product's module (`Link<n><name>`): the open, each row's
    /// in order, the refusal's and the close's.
    pub fn events(&self) -> Vec<(String, &str)> {
        let mut events = vec![("Opened".to_string(), self.opened.as_str())];
        for (at, row) in self.rows.iter().enumerate() {
            events.push((format!("Row{}", at + 1), row.as_str()));
        }
        if let Some(refused) = &self.refused {
            events.push(("Refused".to_string(), refused.as_str()));
        }
        if let Some(closed) = &self.closed {
            events.push(("Closed".to_string(), closed.as_str()));
        }
        events
    }
}

/// A step of a run of the product, placed in the documents it is of
/// (docs/adr/0214, the amendment of 2026-12-09).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    /// The action of the product that took the step, as TLC names it.
    pub action: String,
    /// The member the step is of, by its name in the deployment.
    pub member: String,
    /// The member's document, the one the step is placed in.
    pub document: PathBuf,
    /// The lines of `document` the step is placed at, in the order taken: the
    /// `<transition>` of each row a step of the member took, or the
    /// `<sce:import>` of the link a step of a link posted by. Empty for a step
    /// of no line of it: an arrival from the environment, off a wire or off a
    /// journal, and a step of the interpreter that took no written transition.
    pub lines: Vec<u32>,
    /// What the step did, in words.
    pub what: String,
}

/// `placed`, a run of the product placed step by step ([`Product::placed`]),
/// as a verdict says it: each step numbered from 1, with the document and
/// the lines it is placed at.
pub fn in_documents(placed: &[Placed]) -> String {
    let mut text = String::from("the run in the documents:");
    for (at, step) in placed.iter().enumerate() {
        text.push_str(&format!("\n  {}. `{}`: {}", at + 1, step.member, step.what));
        if !step.lines.is_empty() {
            let lines: Vec<String> = step.lines.iter().map(ToString::to_string).collect();
            text.push_str(&format!(
                " ({}:{})",
                step.document.display(),
                lines.join(",")
            ));
        }
    }
    text
}

/// A causal group of the product (docs/adr/0214, D6; docs/adr/0085, section
/// 3): each change a member makes in it comes to each other member of its
/// view, once, after each change its maker had delivered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// The group's name, which every binding that names it declares.
    pub name: String,
    /// The machines of its view the product holds, by their places.
    pub members: Vec<usize>,
    /// Each member that makes changes in it, by its place, with the routes
    /// (`#route`) its causal bindings of the group send them to.
    pub authors: BTreeMap<usize, BTreeSet<String>>,
}

impl Group {
    /// Whether the member at `reader` reads a change another member of the
    /// product makes in the group: it is of the view, and another makes one.
    pub fn reads(&self, reader: usize) -> bool {
        self.members.contains(&reader) && self.authors.keys().any(|author| *author != reader)
    }

    /// The members that read a change another member makes, by their places.
    fn readers(&self) -> impl Iterator<Item = usize> + '_ {
        self.members
            .iter()
            .copied()
            .filter(|member| self.reads(*member))
    }
}

/// What a member of a causal group may rely on (docs/adr/0085, section 3),
/// by its module's name and its text, compiled in as the semantics are: a
/// product instantiates it once for each causal group a member reads, and a
/// judge that runs the product stages it beside the product's module.
pub const CAUSAL_GROUP: (&str, &str) =
    ("CausalGroup", checkout_file!("docs/formal/CausalGroup.tla"));

/// Whether `sent` is a fact said into the session's journal (`<send
/// type="sce:journal">`): the one output with no target that goes by the
/// journal (docs/adr/0214, D5).
pub(super) fn is_fact(sent: &Sent) -> bool {
    sent.to.is_empty() && sent.via == crate::forge::journal::SEND_TYPE
}

/// A count of the exploration the search may reach: the invariant that
/// holds while it is not reached, and the words a verdict names it by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counted {
    pub invariant: String,
    pub bound: String,
}

/// One member of a product as it is written: its name, the module it is
/// judged alone as, which the product instantiates, and the events its
/// environment gives it in the product, those of its exploration that no
/// member sends it.
#[derive(Debug, Clone)]
pub struct WrittenMember {
    pub name: String,
    pub written: PropertiesModule,
    pub outside: Vec<String>,
    /// The member's document, the machine a run of the product is placed in
    /// ([`Product::placed`]).
    pub document: PathBuf,
    /// The line of the member's document each row of its transitions is
    /// written on, the row numbered `r` from 1 at `r - 1`, as the model
    /// numbers them ([`PropertiesModule::rows`]); none for an initial or a
    /// default transition, which no `<transition>` writes.
    pub lines: Vec<Option<u32>>,
}

/// The product of a deployment's machines as TLA+ (docs/adr/0214, D6), and
/// what judges each guarantee.
#[derive(Debug, Clone)]
pub struct Product {
    /// The product module's name and its text.
    pub module: String,
    pub text: String,
    /// The members, in the order the exploration names them: where no member
    /// is a family of sessions, the member numbered `k` from 1 is the
    /// instance `M<k>` over the variables `m<k>_...`, and otherwise
    /// `sessions` numbers the instances.
    pub members: Vec<WrittenMember>,
    /// Each session of the product, by its number from 1, as the module's
    /// instance `M<n>` over the variables `m<n>_...`: a member that is one
    /// session by its name, each session of a family by the member's with its
    /// index (`desk[2]`, docs/adr/0214, the amendment of 2026-12-09, S2). As
    /// many as `members` where no member is a family, numbered alike.
    pub sessions: Vec<String>,
    /// The member each session is of, by the session's place in `sessions`:
    /// the member's place in `members`.
    pub session_members: Vec<usize>,
    pub wires: Vec<Wire>,
    /// Each journal a member follows, in order of the member that keeps it
    /// and then of the one that follows: the journal numbered `n` from 1 is
    /// the instance `J<n>` over the variables `j<n>_...`.
    pub journals: Vec<Journal>,
    /// Each link a member imports whose host opens its instances, in order
    /// of the member and then of its imports: the link numbered `n` from 1
    /// is the instance `K<n>` over the variables `k<n>_...` (docs/adr/0214,
    /// the amendment of 2026-12-09).
    pub links: Vec<Link>,
    /// Each causal group a member reads a change of another in, in order of
    /// name: the group numbered `n` from 1 is the instance `G<n>` over the
    /// variables `g<n>_...`.
    pub groups: Vec<Group>,
    /// Each guarantee, as it is judged over the product.
    pub guarantees: Vec<Guarantee>,
    /// The counts the search may reach, each judged by a run of its own.
    pub counted: Vec<Counted>,
    /// The bounds every run is within, whatever it reaches: each set of
    /// values a member's exploration names, and the one session a pool is
    /// held as.
    pub named: Vec<String>,
    /// Whether a step of a member can be withheld because what it would
    /// compute leaves TLC's integers: the module then states
    /// [`WITHIN_INTEGER_RANGE`].
    pub cuts: bool,
    /// Whether a member's model composes the children its `<invoke>`s start:
    /// the module then states [`WITHIN_HAND_OFFS`] (docs/adr/0214, the
    /// amendment of 2026-12-09, S25).
    pub children: bool,
    /// What a progress guarantee of the product is judged with, each as a
    /// verdict names it (docs/adr/0214, D6): what every member is owed as
    /// it is alone, and of each wire, each journal and each causal group
    /// what its promise gives it, or that it is owed nothing. Empty where no
    /// guarantee is of progress, and the module then states no fairness.
    pub fair: Vec<String>,
}

/// The name of the product's specification.
const SPEC: &str = "ProductSpec";

/// The name of the product's specification with what its progress
/// guarantees are judged with.
const LIVE_SPEC: &str = "ProductLiveSpec";

/// The name of the formula a behaviour of the product that ends at a bound
/// of the search satisfies.
const BOUND_REACHED: &str = "ProductBoundReached";

/// The name of the invariant that holds while no step was withheld because a
/// wire would hold more than the most the exploration names.
const WITHIN_WIRES: &str = "WithinWires";

/// The name of the invariant that holds while no step was withheld because a
/// journal would hold more entries than the most the exploration names.
const WITHIN_JOURNALS: &str = "WithinJournals";

/// The name of the invariant that holds while no event came to a pool that
/// the product holds as a family whose sessions all serve a key of their own
/// (docs/adr/0214, the amendment of 2026-12-09, S3).
const WITHIN_SESSIONS: &str = "WithinSessions";

/// The name of the invariant that holds while no step was withheld because a
/// causal group would hold more changes than the most the exploration names.
const WITHIN_GROUPS: &str = "WithinGroups";

impl Product {
    /// The configuration of a run of the product checking `check`: an
    /// invariant of its specification, a property of the specification with
    /// what its progress guarantees are judged with, or nothing, of the
    /// specification whose states carry a predicate
    /// ([`Product::carrying_module`]). The product extends the value
    /// modules, whose parts a run gives as the members' own runs do; every
    /// other constant of a member is given where the product instantiates
    /// it. Each run checks beside that no queue of a member is given more
    /// than its capacity.
    pub fn config(&self, check: Check<'_>) -> String {
        let (spec, checked) = match check {
            Check::Invariant(name) => {
                (SPEC, format!("INVARIANTS\n    {name}\n    {NO_OVERFLOW}\n"))
            }
            Check::Property(name) => (
                LIVE_SPEC,
                format!("INVARIANT\n    {NO_OVERFLOW}\nPROPERTY\n    {name}\n"),
            ),
            Check::Invariants(invariants) => (SPEC, together_text(NO_OVERFLOW, invariants)),
            Check::Nothing => (
                Spec::Possible.name(),
                format!("INVARIANT\n    {NO_OVERFLOW}\n"),
            ),
        };
        // docs/adr/0214, the amendment of 2026-12-09: what the engine
        // promises of a link's frames, each a part a run gives.
        let mut constants = value_constants();
        if !self.links.is_empty() {
            for part in LINK_PARTS {
                constants.push_str(&format!("    {part} = TRUE\n"));
            }
        }
        format!("SPECIFICATION {spec}\n{constants}{checked}CHECK_DEADLOCK FALSE\n")
    }

    /// The module whose states carry whether each of `predicates` holds, for
    /// the one graph whether each holds in every state, or `AG EF` of it, is
    /// decided over (docs/adr/0115, D9 and D15, "One search for many
    /// checks"): its name and its text.
    pub fn carrying_module(&self, predicates: &[&str]) -> (String, String) {
        let name = format!("{}Possible", self.module);
        // The product declares every variable of its own: what it extends
        // (Effects.tla) declares none, and each member, journal, link and
        // group is an instance over variables the product declares.
        let variables = crate::formal::models::variables_of(
            &self.module,
            [(self.module.as_str(), self.text.as_str())],
        );
        let text = crate::formal::models::carrying_module_each(
            &name,
            &self.module,
            &variables,
            predicates,
            ("ProductInit", "ProductNext", "productVars"),
        );
        (name, text)
    }

    /// The modules the product instantiates beside its members' own, each by
    /// its name and its text, which a judge stages with the product: what a
    /// reader of a journal may rely on, where a member follows one, what the
    /// host of a link promises, where a member imports one, and what a member
    /// of a causal group may rely on, where a member reads a change another
    /// makes in one.
    pub fn promised(&self) -> Vec<(&'static str, &'static str)> {
        let mut promised = Vec::new();
        if !self.journals.is_empty() {
            promised.push(JOURNAL_SERVICE);
        }
        if !self.links.is_empty() {
            promised.push(LINK_CHANNEL);
        }
        if !self.groups.is_empty() {
            promised.push(CAUSAL_GROUP);
        }
        promised
    }

    /// The members by the numbers the module's variables name them with,
    /// as an account of a run says them.
    pub fn legend(&self) -> String {
        let named: Vec<String> = self
            .sessions
            .iter()
            .enumerate()
            .map(|(at, session)| format!("m{} is `{session}`", at + 1))
            .collect();
        format!("the machines of the product: {}", named.join(", "))
    }

    /// The run TLC reported in `output` placed in the documents it is of
    /// (docs/adr/0214, the amendment of 2026-12-09): each step after the first
    /// state by the action of the product that took it. A step of a member is
    /// placed at the lines of the transitions it took, the rows its
    /// `told.fired` names; a step of a link at the line of the import that
    /// brings it in, saying the event it posted or why it posted none; every
    /// other step by its member alone. Why it cannot be placed where the
    /// output holds no behaviour, or a step no action of this product took.
    pub fn placed(&self, output: &str) -> Result<Vec<Placed>, String> {
        let behaviour = behaviour::read(output)?;
        let mut placed = Vec::with_capacity(behaviour.states.len());
        for (at, state) in behaviour.states.iter().enumerate().skip(1) {
            let place = at + 1;
            let action = state
                .action
                .as_deref()
                .ok_or_else(|| format!("state {place} is reached by no action TLC names"))?;
            let step = self
                .place(action, &behaviour.states[at - 1], state)
                .map_err(|why| format!("state {place}, reached by `{action}`: {why}"))?;
            placed.push(step);
        }
        Ok(placed)
    }

    /// The step from `before` to `after` that `action` took, placed.
    fn place(
        &self,
        action: &str,
        before: &behaviour::State,
        after: &behaviour::State,
    ) -> Result<Placed, String> {
        if let Some((number, "")) = numbered(action, "Step") {
            let member = self.session(number)?;
            let told = after
                .variables
                .get(&format!("m{number}_told"))
                .ok_or_else(|| format!("TLC printed no `m{number}_told`"))?;
            let lines = fired_rows(told)?
                .into_iter()
                .filter_map(|row| {
                    row.checked_sub(1)
                        .and_then(|at| member.lines.get(at))
                        .copied()
                        .flatten()
                })
                .collect();
            return Ok(Placed::of(
                action,
                member,
                lines,
                "a step of its interpreter".to_string(),
            ));
        }
        if let Some((number, "")) = numbered(action, "Inside") {
            let member = self.session(number)?;
            return Ok(Placed::of(
                action,
                member,
                Vec::new(),
                "a step inside it, of a child its <invoke>s start".to_string(),
            ));
        }
        if let Some((number, "")) = numbered(action, "Arrive") {
            let member = self.session(number)?;
            return Ok(Placed::of(
                action,
                member,
                Vec::new(),
                "an event from its environment".to_string(),
            ));
        }
        // docs/adr/0214, the amendment of 2026-12-09, S3 and S4: what comes to
        // a family is the family's, by the member's number.
        for (prefix, what) in [
            ("OpenFamily", "the environment opens an instance of it"),
            (
                "ArriveFamily",
                "an event from its environment, to one of its sessions",
            ),
        ] {
            if let Some((number, "")) = numbered(action, prefix) {
                let member = self.member(number)?;
                return Ok(Placed::of(action, member, Vec::new(), what.to_string()));
            }
        }
        for (prefix, between) in [("Deliver", "to"), ("Lose", "to"), ("Take", "of")] {
            let Some((first, second)) = action
                .strip_prefix(prefix)
                .and_then(|rest| rest.split_once(between))
            else {
                continue;
            };
            let (Some(first), Some(second)) = (self.receiving(first), self.receiving(second))
            else {
                continue;
            };
            let ((first, from), (second, to)) = (first?, second?);
            let (at, what) = match prefix {
                "Deliver" => (second, format!("an event off the wire from `{from}`")),
                "Lose" => (first, format!("the wire to `{to}` drops an event")),
                _ => (first, format!("an entry of the journal of `{to}`")),
            };
            return Ok(Placed::of(action, at, Vec::new(), what));
        }
        if let Some((number, rest)) = numbered(action, "Group") {
            if let Some((by, "")) = numbered(rest, "to") {
                let group = number
                    .checked_sub(1)
                    .and_then(|at| self.groups.get(at))
                    .ok_or_else(|| format!("the product holds no causal group {number}"))?;
                let member = self.session(by)?;
                return Ok(Placed::of(
                    action,
                    member,
                    Vec::new(),
                    format!("a change of the causal group `{}` comes to it", group.name),
                ));
            }
        }
        for prefix in ["Open", "Hear", "Refuse", "End"] {
            let Some((number, rest)) = numbered(action, prefix) else {
                continue;
            };
            let link = number
                .checked_sub(1)
                .and_then(|at| self.links.get(at))
                .ok_or_else(|| format!("the product holds no link {number}"))?;
            let member = self.member(link.member + 1)?;
            let moved = |variable: &str| {
                let name = format!("k{number}_{variable}");
                before.variables.get(&name) != after.variables.get(&name)
            };
            let posted = moved("posted");
            let alias = &link.alias;
            let what = match (prefix, rest) {
                ("Open", "") => format!(
                    "the host opens an instance of the link `{alias}`, posting `{}`",
                    link.opened
                ),
                ("Hear", rest) => {
                    let row = numbered(rest, "Row")
                        .filter(|(_, left)| left.is_empty())
                        .and_then(|(row, _)| row.checked_sub(1))
                        .and_then(|at| link.rows.get(at))
                        .ok_or_else(|| format!("the link `{alias}` has no row of `{action}`"))?;
                    if !posted {
                        format!("the link `{alias}` discards a frame of an instance it closed")
                    } else if link.values.contains_key(row) {
                        format!("the link `{alias}` hands on a frame as `{row}`")
                    } else {
                        format!(
                            "the link `{alias}` hands on a frame as `{row}`, which no \
                             transition takes"
                        )
                    }
                }
                ("Refuse", "") => {
                    let refused = link.refused.as_deref().unwrap_or_default();
                    if !posted {
                        format!("the link `{alias}` discards a refusal of an instance it closed")
                    } else if moved("lost") {
                        format!(
                            "the link `{alias}` posts the refusal of a header as `{refused}`, \
                             which closes the instance: its stream lost where its frames start"
                        )
                    } else {
                        format!("the link `{alias}` posts a refusal as `{refused}`")
                    }
                }
                ("End", "") => match &link.closed {
                    Some(closed) => format!(
                        "the host closes an instance of the link `{alias}`, posting `{closed}`"
                    ),
                    None => format!("the host closes an instance of the link `{alias}`"),
                },
                _ => continue,
            };
            return Ok(Placed::of(
                action,
                member,
                link.line.into_iter().collect(),
                what,
            ));
        }
        Err("no action of the product".to_string())
    }

    /// The member numbered `number` from 1.
    fn member(&self, number: usize) -> Result<&WrittenMember, String> {
        number
            .checked_sub(1)
            .and_then(|at| self.members.get(at))
            .ok_or_else(|| format!("the product holds no member {number}"))
    }

    /// The member the session numbered `number` from 1 is of: the instance
    /// `M<number>` of the module, one of a family's sessions or a member's
    /// one (docs/adr/0214, the amendment of 2026-12-09, S2).
    fn session(&self, number: usize) -> Result<&WrittenMember, String> {
        number
            .checked_sub(1)
            .and_then(|at| self.session_members.get(at))
            .and_then(|member| self.members.get(*member))
            .ok_or_else(|| format!("the product holds no session {number}"))
    }

    /// What `text`, a side of the name of an action between two parties,
    /// names: `Family<k>`, the family of the member numbered `k`, or the
    /// number of a session; with the member, and the words a step names the
    /// party by, the session's name or the family's member's. None where it
    /// names neither.
    fn receiving(&self, text: &str) -> Option<Result<(&WrittenMember, &str), String>> {
        if let Some((k, "")) = numbered(text, "Family") {
            return Some(self.member(k).map(|member| (member, member.name.as_str())));
        }
        let (number, "") = numbered(text, "")? else {
            return None;
        };
        Some(self.session(number).map(|member| {
            let named = self
                .sessions
                .get(number - 1)
                .map_or(member.name.as_str(), String::as_str);
            (member, named)
        }))
    }
}

impl Placed {
    /// The step `action` took of `member`, at `lines` of its document.
    fn of(action: &str, member: &WrittenMember, lines: Vec<u32>, what: String) -> Self {
        Placed {
            action: action.to_string(),
            member: member.name.clone(),
            document: member.document.clone(),
            lines,
            what,
        }
    }
}

/// How the host opens an instance of the link numbered `number`, which names
/// `listeners` of them, as a step of its model, and the action of the model
/// that step is: on its own where the link names no listener, and on one of
/// them where it names any (LinkChannel's `HostAccept`, docs/adr/0111, D1, as
/// amended 2026-12-08).
fn opening(number: usize, listeners: usize) -> (String, &'static str) {
    if listeners == 0 {
        (
            format!("\\E p_i \\in K{number}!Instances : K{number}!HostOpen(p_i)"),
            "HostOpen",
        )
    } else {
        (
            format!(
                "\\E p_i \\in K{number}!Instances : \\E p_l \\in K{number}!Listeners :\n           \
                 K{number}!HostAccept(p_i, p_l)"
            ),
            "HostAccept",
        )
    }
}

/// The number `name` holds after `prefix`, and what follows it: `Deliver2to1`
/// after `Deliver` is 2 and `to1`. None where `name` does not begin with
/// `prefix` and a number.
fn numbered<'n>(name: &'n str, prefix: &str) -> Option<(usize, &'n str)> {
    let rest = name.strip_prefix(prefix)?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let number = rest.get(..digits)?.parse().ok()?;
    Some((number, rest.get(digits..)?))
}

/// The rows a step of a member took, as TLC printed its `told`: the numbers
/// `told.fired` holds, each a row of the member's transitions from 1.
fn fired_rows(told: &str) -> Result<Vec<usize>, String> {
    let behaviour::Value::Record(fields) = behaviour::value(told)? else {
        return Err(format!("`told` is no record: {told}"));
    };
    let Some((_, behaviour::Value::Seq(rows))) = fields.iter().find(|(name, _)| name == "fired")
    else {
        return Err(format!("`told` holds no sequence `fired`: {told}"));
    };
    rows.iter()
        .map(|row| match row {
            behaviour::Value::Int(number) => usize::try_from(*number)
                .map_err(|_| format!("`told.fired` holds {number}, which numbers no row")),
            other => Err(format!(
                "`told.fired` holds {other:?}, which numbers no row"
            )),
        })
        .collect()
}

/// The line each row of `rows`, the transitions of `model` as the model
/// numbers them, is written on: the line of the `<transition>` a row names,
/// none for one no `<transition>` writes.
fn row_lines(rows: &[Option<Fired>], model: &SCXMLModel) -> Vec<Option<u32>> {
    rows.iter()
        .map(|row| {
            let fired = row.as_ref()?;
            let state = model.states.get(fired.source.as_str())?;
            let transition = state.transitions.get(usize::try_from(fired.index).ok()?)?;
            transition.source_location.as_ref()?.line
        })
        .collect()
}

/// The constants a run gives a module that extends the value modules: each
/// of their parts as what they formalise, and the cut at TLC's integers.
pub(super) fn value_constants() -> String {
    let mut text = String::from("CONSTANTS\n");
    for part in VALUE_PARTS {
        text.push_str(&format!("    {part} = TRUE\n"));
    }
    text.push_str(&format!("    {CUT_TO_TLC} = TRUE\n"));
    text
}

/// What the properties of a deployment hold that neither route to a verdict
/// reads (docs/adr/0214, D8), each refused by name: an assumption of the
/// deployment itself, an observer and a refinement, each of one machine and
/// written in that machine's own properties.
pub(super) fn unjudged(properties: &PropertiesModel) -> Vec<String> {
    let mut refusals = Vec::new();
    if !properties.assumptions.is_empty() || properties.arrives_settled {
        refusals.push(
            "<sce:assume> on the properties of a deployment, which has no translation: what a \
             machine assumes of its peers is written in that machine's own properties, its \
             contract, and discharged there against what they guarantee (docs/adr/0214, D8 \
             and D9)"
                .to_string(),
        );
    }
    for observer in &properties.observers {
        refusals.push(format!(
            "the observer `{}` on the properties of a deployment, which has no translation: \
             an observer takes the observations of one machine (docs/adr/0214, D8)",
            observer.id
        ));
    }
    if let Some(refinement) = &properties.refinement {
        refusals.push(format!(
            "`{}` (<sce:refines>) on the properties of a deployment, which has no \
             translation: a refinement is of one machine (docs/adr/0214, D8)",
            refinement.req
        ));
    }
    for invariant in &properties.invariants {
        refusals.push(format!(
            "`{}` (<sce:invariant>) on the properties of a deployment, which has no \
             translation: an invariant is of one machine's own state, and the product reads \
             what each member publishes (docs/adr/0115, D16; docs/adr/0214, D8)",
            invariant.id
        ));
    }
    refusals
}

/// What a member sends, read from its model written with no event given
/// ([`sends_of`]).
pub(super) struct Sends {
    /// Its sends out of the session.
    pub(super) out: BTreeSet<Sent>,
    /// Its sends to an instance of an open machine (docs/adr/0214, the
    /// amendment of 2026-12-09, S17).
    pub(super) instances: BTreeSet<InstanceSent>,
    /// Whether its document reads `_event.origin` (S13): a model judged
    /// alone carries the origin only then.
    pub(super) reads_origin: bool,
    /// What the build gathered of its document for the tables of the normal
    /// forms, which the parties of the product read the data of what it
    /// sends by (docs/adr/0156, D17, amended 2026-12-09).
    pub(super) gathered: text_forms::Gathered,
}

/// What `member` sends out of its session, read from its model written
/// with no event given: the sends are the document's, whatever its
/// environment gives it ([`super::written_with_nothing_given`]).
pub(super) fn sends_of(member: &Member) -> Result<Sends, FormalError> {
    let (model, gathered) = super::written_with_nothing_given(&member.documents)?;
    let child = |sent: &Sent| {
        sent.via.is_empty()
            && sent
                .to
                .strip_prefix("#_")
                .is_some_and(|id| model.tables.children.iter().any(|child| child.id == id))
    };
    Ok(Sends {
        reads_origin: model.tables.carriage == Carriage::Originated,
        out: model
            .tables
            .sends
            .iter()
            .filter(|sent| !child(sent))
            .cloned()
            .collect(),
        instances: model.tables.instance_sends,
        gathered,
    })
}

/// How a send out of the session a member makes goes, as the parties of the
/// product read the sends of one by ([`text_forms::Sender`]): a fact said
/// into its journal, or to the target by the processor as it writes them.
fn sent_to(sent: &Sent) -> SentTo {
    if is_fact(sent) {
        SentTo::Journal
    } else {
        SentTo::Out {
            to: sent.to.clone(),
            via: sent.via.clone(),
        }
    }
}

/// Whether the members at `from` and at `to` hold the data of `event`,
/// which comes from the one to the other, by different schemas: the receiver
/// reads the value the sender made by its own import of the event's schema.
fn held_apart(written: &[WrittenMember], from: usize, to: usize, event: &str) -> bool {
    super::held_apart(
        &written[from].written.machine.tables,
        &written[to].written.machine.tables,
        event,
    )
}

/// The name of the wire from the member named `from` to the one named
/// `to`, as the product's `wires` holds it.
fn wire_name(from: &str, to: &str) -> String {
    tla_string(&format!("{from}->{to}"))
}

/// The operations of the host whose calls the guarantees of `properties`
/// read of the member named `member`, by `<member>.called('<operation>')`
/// (docs/adr/0214, the amendment of 2026-12-14): the member's module gathers
/// them over each macrostep, and it is written before the product's
/// conditions are read. A condition that does not parse reads none, and is
/// refused where it is read; an operation the member never calls is refused
/// there by name.
fn calls_read_of(properties: &PropertiesModel, member: &str) -> Vec<String> {
    let mut read = BTreeSet::new();
    for property in &properties.guarantees {
        for (source, _, _) in conditions(&property.form) {
            if let Ok(expr) = parse_expression(source.trim()) {
                calls_read(&expr, member, &mut read);
            }
        }
    }
    read.into_iter().collect()
}

/// Each operation of the host `expr` reads a call of on the machine named
/// `machine` (`<machine>.called('<operation>', ...)`), into `read`.
fn calls_read(expr: &Expr, machine: &str, read: &mut BTreeSet<String>) {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            if let Some(operation) = operation_called(callee, args, machine) {
                read.insert(operation.to_string());
            }
            for argument in args {
                calls_read(argument, machine, read);
            }
        }
        ExprKind::Member { object, .. } => calls_read(object, machine, read),
        ExprKind::Index { object, index } => {
            calls_read(object, machine, read);
            calls_read(index, machine, read);
        }
        ExprKind::Array(items) => {
            for item in items {
                calls_read(item, machine, read);
            }
        }
        ExprKind::Object(fields) => {
            for (_, value) in fields {
                calls_read(value, machine, read);
            }
        }
        ExprKind::Unary { operand, .. } => calls_read(operand, machine, read),
        ExprKind::Logical { left, right, .. } | ExprKind::Binary { left, right, .. } => {
            calls_read(left, machine, read);
            calls_read(right, machine, read);
        }
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            calls_read(condition, machine, read);
            calls_read(consequent, machine, read);
            calls_read(alternate, machine, read);
        }
        _ => {}
    }
}

/// The operation a call `callee(args)` reads a call of on the machine named
/// `machine`, where it is `<machine>.called('<operation>', ...)`.
fn operation_called<'e>(callee: &Expr, args: &'e [Expr], machine: &str) -> Option<&'e str> {
    match (&callee.kind, args.first()) {
        (
            ExprKind::Member { object, property },
            Some(Expr {
                kind: ExprKind::Str(operation),
                ..
            }),
        ) if property.text == "called"
            && matches!(&object.kind, ExprKind::Ident(name) if name == machine) =>
        {
            Some(operation.as_str())
        }
        _ => None,
    }
}

/// Write the product of `documents`' members and each guarantee of the
/// deployment's properties over it. Each member's module is written as it is
/// judged alone, but that the events other members send it are no events its
/// exploration gives ([`AsMember`]).
pub fn write(documents: &Documents) -> Result<Product, FormalError> {
    let properties = &documents.properties.model;
    let properties_label = documents.properties.path.display().to_string();
    let exploration_label = documents.exploration.path.display().to_string();
    let members = &documents.members;
    let mut refusals = unjudged(properties);

    // What each member sends, and so the wires: a send to `#R` by the SCXML
    // Event I/O Processor, where `R` is a member; and the causal groups: a
    // send by a binding of `delivery: causal`, whatever `R` names.
    let mut sends = Vec::with_capacity(members.len());
    for member in members {
        sends.push(sends_of(member)?);
    }
    // docs/adr/0214, the amendment of 2026-12-09, S2: each session of the
    // product, by its place: a member that is one session is one, and a
    // family one for each of its sessions, in order of their indices.
    let mut session_member: Vec<usize> = Vec::new();
    let mut session_names: Vec<String> = Vec::new();
    let mut sessions_of: Vec<Vec<usize>> = Vec::with_capacity(members.len());
    for (at, member) in members.iter().enumerate() {
        let count = member.family.as_ref().map_or(1, |family| family.sessions);
        let mut own = Vec::new();
        for index in 1..=count {
            own.push(session_member.len());
            session_member.push(at);
            session_names.push(match &member.family {
                Some(_) => format!("{}[{index}]", member.name),
                None => member.name.clone(),
            });
        }
        sessions_of.push(own);
    }
    let mut problems = Vec::new();
    let mut wires: BTreeSet<Wire> = BTreeSet::new();
    let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut wired: Vec<BTreeSet<String>> = vec![BTreeSet::new(); members.len()];
    // docs/adr/0156, D17, amended 2026-12-09: beside each event that comes
    // to a member from another, the sends it comes by, each by the member
    // that makes them and the way they go, which the tables of the normal
    // forms read the event's data by ([`text_forms::Sender`]).
    let mut heard: Vec<BTreeSet<(usize, SentTo)>> = vec![BTreeSet::new(); members.len()];
    let mut viewed: BTreeMap<String, Group> = BTreeMap::new();
    for (from, member) in members.iter().enumerate() {
        for sent in sends[from].out.iter().filter(|sent| sent.via.is_empty()) {
            let Some(route) = sent.to.strip_prefix('#') else {
                continue;
            };
            let channel = member.channels.get(route);
            // docs/adr/0214, D6: a change in the group of the binding, which
            // comes to the members of its view, not to the machine the route
            // may name.
            if let Some(Channel::Causal(view)) = channel {
                viewed
                    .entry(view.name.clone())
                    .or_insert_with(|| Group {
                        name: view.name.clone(),
                        members: members
                            .iter()
                            .enumerate()
                            .filter(|(_, other)| view.machines.contains(&other.name))
                            .map(|(at, _)| at)
                            .collect(),
                        authors: BTreeMap::new(),
                    })
                    .authors
                    .entry(from)
                    .or_default()
                    .insert(sent.to.clone());
                continue;
            }
            let Some(to) = members.iter().position(|other| other.name == route) else {
                continue;
            };
            wired[to].insert(sent.event.clone());
            heard[to].insert((from, sent_to(sent)));
            if !seen.insert((from, to)) {
                continue;
            }
            // S4: an instance of an open machine is reached by its id, which a
            // send to the machine's name does not give, and a send to the
            // route of its instances does (S17, S18).
            if matches!(
                members[to].family,
                Some(Family {
                    keyed: Keyed::Opened,
                    ..
                })
            ) {
                refusals.push(format!(
                    "the member `{}` sends `{}`, an open machine the product holds as a family \
                     of instances, and names no instance of it: an instance is reached by the \
                     route of its machine's instances, `mesh://{}/{{instance}}` (docs/adr/0214, \
                     the amendment of 2026-12-09, S4 and S17)",
                    member.name, sent.to, members[to].name
                ));
                continue;
            }
            // S5: each session of a family is a sender of its own.
            if let Some(Channel::Wire(promise)) = channel {
                for &session in &sessions_of[from] {
                    wires.insert(Wire {
                        from: session,
                        to,
                        ordered: promise.ordered,
                        durable: promise.durable,
                        instances: false,
                    });
                }
            } else {
                problems.push(format!(
                    "the member `{}` sends to `{}`, and the deployment {} binds no `{}` \
                     for it: what the wire promises is its binding's",
                    member.name,
                    sent.to,
                    documents.deployment.display(),
                    sent.to
                ));
            }
        }
    }
    // docs/adr/0214, the amendment of 2026-12-09, S18: a send to an instance
    // of an open machine goes over a wire of its own from each session of
    // the sender to the family, by the sender's binding for the machine. A
    // machine that is no member stays the sender's environment.
    for (from, member) in members.iter().enumerate() {
        let mut taken: BTreeSet<usize> = BTreeSet::new();
        for sent in &sends[from].instances {
            let Some(to) = members.iter().position(|other| other.name == sent.machine) else {
                continue;
            };
            wired[to].insert(sent.event.clone());
            heard[to].insert((
                from,
                SentTo::Instance {
                    machine: sent.machine.clone(),
                },
            ));
            if !taken.insert(to) {
                continue;
            }
            if !matches!(
                members[to].family,
                Some(Family {
                    keyed: Keyed::Opened,
                    ..
                })
            ) {
                refusals.push(format!(
                    "the member `{}` sends to an instance of `{}`, which the product holds as \
                     no family of instances of an open machine: an instance is one of the \
                     sessions the product holds of an open machine (`instances: open`) whose \
                     exploration names how many (`sessions`) (docs/adr/0214, the amendment of \
                     2026-12-09, S18)",
                    member.name, sent.machine
                ));
                continue;
            }
            match member.channels.get(&members[to].name) {
                Some(Channel::Wire(promise)) => {
                    for &session in &sessions_of[from] {
                        wires.insert(Wire {
                            from: session,
                            to,
                            ordered: promise.ordered,
                            durable: promise.durable,
                            instances: true,
                        });
                    }
                }
                Some(Channel::Causal(_)) => refusals.push(format!(
                    "the member `{}` sends to an instance of `{}` by a binding that declares \
                     `delivery: causal`, which has no translation until the product \
                     instantiates the causal group's model (docs/adr/0214, D6)",
                    member.name, sent.machine
                )),
                None => problems.push(format!(
                    "the member `{}` sends to an instance of `{}`, and the deployment {} \
                     binds no `{}` for it: what the wire promises is its binding's",
                    member.name,
                    sent.machine,
                    documents.deployment.display(),
                    sent.machine
                )),
            }
        }
    }
    let wires: Vec<Wire> = wires.into_iter().collect();
    // docs/adr/0214, the amendment of 2026-12-09, S13: where the product
    // holds an open machine, or a member reads `_event.origin`, every member
    // carries the origin, so that an event on a wire is of one shape at both
    // ends; any other product is the one it was.
    let originated = members.iter().any(|member| {
        matches!(
            member.family,
            Some(Family {
                keyed: Keyed::Opened,
                ..
            })
        )
    }) || sends.iter().any(|sent| sent.reads_origin);
    // A group no member reads a change of another in is no group of the
    // product: what its members make in it goes out of the product, as a send
    // to no member does. Each change of one that is comes to each reader but
    // its maker, off the group and never from the reader's exploration.
    let groups: Vec<Group> = viewed
        .into_values()
        .filter(|group| group.readers().next().is_some())
        .collect();
    // The amendment of 2026-12-09: a family's sessions would each be a
    // member of the group of its own, which the group's model, of members by
    // their machines, does not hold.
    for group in &groups {
        if let Some(&family) = group
            .members
            .iter()
            .find(|&&member| members[member].family.is_some())
        {
            refusals.push(format!(
                "the causal group `{}` names `{}` in its view, which the product holds as a \
                 family of sessions: a change of a group a family is in has no translation \
                 until each session is a member of the group of its own (docs/adr/0214, D6 \
                 and the amendment of 2026-12-09)",
                group.name, members[family].name
            ));
        }
    }
    for group in &groups {
        for reader in group.readers() {
            for (author, routes) in group
                .authors
                .iter()
                .filter(|(author, _)| **author != reader)
            {
                for sent in sends[*author]
                    .out
                    .iter()
                    .filter(|sent| sent.via.is_empty() && routes.contains(&sent.to))
                {
                    wired[reader].insert(sent.event.clone());
                    heard[reader].insert((*author, sent_to(sent)));
                }
            }
        }
    }
    let group_most = documents.exploration.model.group;
    if !groups.is_empty() && group_most.is_none() {
        problems.push(
            "names no most of the changes a causal group holds (<sce:group most>), and a member \
             of the product reads a change another makes in a causal group"
                .to_string(),
        );
    }
    let wire_most = documents.exploration.model.wire;
    if !wires.is_empty() && wire_most.is_none() {
        problems.push(
            "names no most of the events a wire holds (<sce:wire most>), and members of the \
             product send one another events"
                .to_string(),
        );
    }
    // docs/adr/0214, D5: a member that follows the journal of another takes
    // each fact the other says, off the journal and never from its
    // exploration. A machine it follows that is no member, and an observed
    // stream, stay its environment's.
    let mut journals: BTreeSet<Journal> = BTreeSet::new();
    for (followed_by, member) in members.iter().enumerate() {
        for followed in &member.follows {
            let Some(kept_by) = members.iter().position(|other| other.name == *followed) else {
                continue;
            };
            let mut says = false;
            for fact in sends[kept_by].out.iter().filter(|sent| is_fact(sent)) {
                wired[followed_by].insert(fact.event.clone());
                heard[followed_by].insert((kept_by, sent_to(fact)));
                says = true;
            }
            if !says {
                continue;
            }
            journals.insert(Journal {
                kept_by,
                followed_by,
            });
            // S14: an entry's origin names its position over every journal
            // the store holds, which the product does not hold.
            if sends[followed_by].reads_origin {
                refusals.push(format!(
                    "the member `{}` follows the journal of `{followed}` and reads \
                     `_event.origin`: the origin of an entry of a journal, whose position the \
                     store numbers over every journal it holds, has no translation in a product, \
                     which holds the journals its members follow (docs/adr/0214, the amendment \
                     of 2026-12-09, S14)",
                    member.name
                ));
            }
            // S8: a journal is one stream, which one session keeps.
            if members[kept_by]
                .family
                .as_ref()
                .is_some_and(|family| family.sessions > 1)
            {
                refusals.push(format!(
                    "the member `{}` follows the journal of `{followed}`, which the product \
                     holds as a family of more than one session, each keeping a journal of its \
                     own: this has no translation until the product instantiates JournalService \
                     with a stream for each session (docs/adr/0214, the amendment of 2026-12-09, \
                     S8)",
                    member.name
                ));
            }
            // The product holds one session of a pool where no family is
            // named. One that takes every entry is that session; one of a
            // pool keyed by a field takes the entries of its key alone, which
            // the one session is not. A family of a pool keyed by a field
            // takes each entry into the session of its key (S8); a family
            // keyed otherwise reads no key from an entry.
            match (&member.family, &member.keyed_by) {
                (
                    Some(Family {
                        keyed: Keyed::Field(_),
                        ..
                    }),
                    _,
                ) => {}
                (Some(_), _) => refusals.push(format!(
                    "the member `{}` follows the journal of `{followed}` and is held as a family \
                     of sessions that reads no key from an entry's data: an entry finds the \
                     session of its key only in a pool keyed by a field of it \
                     (`sessions.key_from: data.<field>`) (docs/adr/0214, the amendment of \
                     2026-12-09, S8)",
                    member.name
                )),
                (None, None) => {}
                (None, Some(field)) => refusals.push(format!(
                    "the member `{}` follows the journal of `{}` and keys its sessions by the \
                     field `{field}` of an entry's data (`sessions.key_from`), so a session of \
                     it takes the entries of its key alone: a product holds one session of a \
                     pool, which takes every entry, so this has no translation but for a pool \
                     that keeps one session (`key_from: none`) (docs/adr/0214, D5)",
                    member.name, followed
                )),
            }
        }
    }
    let journals: Vec<Journal> = journals.into_iter().collect();
    let journal_most = documents.exploration.model.journal;
    if !journals.is_empty() && journal_most.is_none() {
        problems.push(
            "names no most of the entries a journal holds (<sce:journal most>), and a member of \
             the product follows the journal of another"
                .to_string(),
        );
    }
    // docs/adr/0214, the amendment of 2026-12-09: each link a member imports
    // whose host opens its instances is an instance of the link's model, and
    // each event its host posts is the member's arrival of it, never its
    // exploration's to give at any moment. A link that names no open enters
    // an instance only by a dial, which no model of a machine holds, and its
    // events stay the member's environment's.
    let mut links: Vec<Link> = Vec::new();
    let mut linked: Vec<BTreeSet<String>> = vec![BTreeSet::new(); members.len()];
    for (at, member) in members.iter().enumerate() {
        let machine = &member.documents.machine.model;
        let explored = &member.documents.exploration.model;
        for kind in &machine.link_kinds {
            let Some(opened) = &kind.opened else {
                continue;
            };
            // A family's sessions would each be an instance of the link,
            // which the product does not yet write: refused by name.
            if member.family.is_some() {
                refusals.push(format!(
                    "the member `{}` imports the link `{}`, whose host opens its instances, and \
                     the product holds the member as a family of sessions: a link imported by a \
                     family has no translation until each session is given instances of its own \
                     (docs/adr/0214, the amendment of 2026-12-09)",
                    member.name, kind.alias
                ));
                continue;
            }
            let link = Link {
                member: at,
                alias: kind.alias.clone(),
                line: kind.line,
                capacity: kind.capacity,
                listeners: kind.listeners.len(),
                opened: opened.clone(),
                rows: kind.rows.clone(),
                refused: kind.refused.clone(),
                refusal_closes: kind.refusal_closes,
                closed: kind.closed.clone(),
                values: BTreeMap::new(),
            };
            for (_, event) in link.events() {
                linked[at].insert(event.to_string());
                if crate::forge::link_dial::taken(machine, event)
                    && !explored.outside.iter().any(|named| named == event)
                {
                    problems.push(format!(
                        "the member `{}` takes `{event}`, which the host of the link `{}` it \
                         imports posts, and its exploration {} names no value of it \
                         (<sce:outside>): the event arrives with a value the exploration names",
                        member.name,
                        kind.alias,
                        member.documents.exploration.path.display()
                    ));
                }
            }
            if explored.most.unwrap_or(0) == 0 {
                problems.push(format!(
                    "the member `{}` imports the link `{}`, whose host posts it events, and its \
                     exploration {} names no most of the events that arrive at it \
                     (<sce:outside most>)",
                    member.name,
                    kind.alias,
                    member.documents.exploration.path.display()
                ));
            }
            links.push(link);
        }
    }
    for (at, member) in members.iter().enumerate() {
        let most = member.documents.exploration.model.most.unwrap_or(0);
        if !wired[at].is_empty() && most == 0 {
            problems.push(format!(
                "members of the product send the member `{}` events, and its exploration {} \
                 names no most of the events that arrive at it (<sce:outside most>)",
                member.name,
                member.documents.exploration.path.display()
            ));
        }
    }
    if !problems.is_empty() {
        return Err(FormalError::Declaration {
            manifest: exploration_label,
            problems,
        });
    }

    // Each member's module, the one it is judged alone as: the events its
    // peers send it come off their wires, and the facts of a journal it
    // follows off the journal, so its exploration's own naming of them,
    // which stands for the peers where it is judged alone, is left out.
    //
    // docs/adr/0156, D17, amended 2026-12-09: the tables of the normal forms
    // read the data of an event one session of the product sends another in
    // the sender's document, over the parties of the product: each member,
    // then each child its model composes (`children::parties`).
    let mut first_party = Vec::with_capacity(members.len());
    let mut count = 0;
    for member in members {
        first_party.push(count);
        count += super::children::party_count(&member.documents.children);
    }
    // Each member's module, named after its document and its place, as two
    // members may be of one document: its children's copies are named after
    // it.
    let modules: Vec<String> = members
        .iter()
        .enumerate()
        .map(|(at, member)| format!("{}Member{}", member.documents.machine.model.name, at + 1))
        .collect();
    let mut alones = Vec::with_capacity(members.len());
    let mut parties = Vec::with_capacity(count);
    for (at, member) in members.iter().enumerate() {
        // An event an observed stream the member follows gives as well stays
        // its environment's too: no member is the stream.
        let off = |event: &str| wired[at].contains(event) && !member.observed.contains(event);
        let mut alone = member.documents.clone();
        let explored = &mut alone.exploration.model;
        explored.outside.retain(|event| !off(event));
        explored.payloads.retain(|given| !off(&given.name));
        // The member's own sends were read with no event from outside given
        // (`sends_of`); the data of the events its environment gives it in
        // the product are the values its exploration names.
        let mut gathered = std::mem::take(&mut sends[at].gathered);
        gathered.take_named(&explored.payloads, &[]);
        let machine = text_forms::Party {
            name: format!("the member `{}`", member.name),
            gathered,
            modelled: true,
            senders: heard[at]
                .iter()
                .map(|(from, to)| text_forms::Sender {
                    party: first_party[*from],
                    to: to.clone(),
                })
                .collect(),
        };
        parties.extend(super::children::parties(
            machine,
            &modules[at],
            &member.documents.children,
            &member.documents.exploration.model.children,
            first_party[at],
        ));
        alones.push(alone);
    }
    let parties = text_forms::Parties::new(parties);
    let mut written = Vec::with_capacity(members.len());
    for (at, (member, alone)) in members.iter().zip(alones).enumerate() {
        let names: Vec<String> = wired[at].iter().cloned().collect();
        // docs/adr/0214, the amendment of 2026-12-14: the calls of the host
        // the product's conditions read of the member, which its module
        // gathers, as it is written before they are read.
        let called = calls_read_of(properties, &member.name);
        let module_written = write_as(
            &alone,
            &[],
            AsMember {
                module: Some(&modules[at]),
                wired: &names,
                originated,
                product: Some(text_forms::Among {
                    parties: &parties,
                    at: first_party[at],
                }),
                called: &called,
                // docs/adr/0115, D15: a step of the product reads the
                // observation before each member's last.
                previous: properties
                    .guarantees
                    .iter()
                    .any(|property| matches!(property.form, PropertyForm::Step { .. })),
            },
        )?;
        // docs/adr/0214, the amendment of 2026-12-09: an event a link the
        // member imports posts comes by the link, so its environment gives it
        // none; the exploration's values of it stay the module's, which the
        // link's arrivals are given.
        let lines = row_lines(&module_written.rows, &member.documents.machine.model);
        written.push(WrittenMember {
            name: member.name.clone(),
            written: module_written,
            outside: alone
                .exploration
                .model
                .outside
                .into_iter()
                .filter(|event| !linked[at].contains(event))
                .collect(),
            document: member.documents.machine.path.clone(),
            lines,
        });
    }
    for link in &mut links {
        let member = &members[link.member];
        let tables = &written[link.member].written.machine.tables;
        let taken: Vec<String> = link
            .events()
            .into_iter()
            .map(|(_, event)| event.to_string())
            .filter(|event| crate::forge::link_dial::taken(&member.documents.machine.model, event))
            .collect();
        for event in taken {
            let values = outside_values(std::slice::from_ref(&event), &tables.outside);
            link.values.insert(event, values);
        }
    }

    // An event on a wire is the value the sender made, which the receiver
    // reads by its own schema of the event: the two hold its data alike.
    let mut problems = Vec::new();
    let pairs: BTreeSet<(usize, usize, bool)> = wires
        .iter()
        .map(|wire| (session_member[wire.from], wire.to, wire.instances))
        .collect();
    for &(from, to, instances) in &pairs {
        let target = format!("#{}", members[to].name);
        let carried: Vec<&str> = if instances {
            sends[from]
                .instances
                .iter()
                .filter(|sent| sent.machine == members[to].name)
                .map(|sent| sent.event.as_str())
                .collect()
        } else {
            sends[from]
                .out
                .iter()
                .filter(|sent| sent.via.is_empty() && sent.to == target)
                .map(|sent| sent.event.as_str())
                .collect()
        };
        for event in carried {
            if held_apart(&written, from, to, event) {
                problems.push(format!(
                    "the member `{}` sends `{}` the event `{event}`, whose data the two \
                     hold by different schemas: each imports the event's schema, and the \
                     product puts on the wire the value the sender made",
                    members[from].name, members[to].name
                ));
            }
        }
    }
    // docs/adr/0214, the amendment of 2026-12-09, S4: a pool keyed by a field
    // finds the session of each event that comes to it by the field, so every
    // such event carries it.
    // The key is compared with the key each session serves, so every event
    // carries it as a value of one kind.
    let mut family_texts: Vec<Option<FamilyText>> = Vec::with_capacity(members.len());
    for (at, member) in members.iter().enumerate() {
        let Some(family) = &member.family else {
            family_texts.push(None);
            continue;
        };
        let mut tags = Vec::new();
        if let Keyed::Field(field) = &family.keyed {
            let payloads = &written[at].written.machine.tables.payloads;
            let coming: BTreeSet<&String> = wired[at].iter().chain(&written[at].outside).collect();
            let mut kinds = Vec::new();
            for event in coming {
                let kind = payloads
                    .get(event.as_str())
                    .and_then(|fields| fields.iter().find(|(name, _)| name == field))
                    .map(|(_, held)| held);
                match kind {
                    Some(held) if is_tla_identifier(field) => {
                        kinds.push(held);
                        tags.push(event_tag(event));
                    }
                    _ => problems.push(format!(
                        "the event `{event}` comes to the member `{}`, a pool that keys its \
                         sessions by the field `{field}` of an event's data \
                         (`sessions.key_from`), and its data hold no such field the model \
                         reads: the product finds no session for it (docs/adr/0214, the \
                         amendment of 2026-12-09, S4)",
                        member.name
                    )),
                }
            }
            if kinds.windows(2).any(|pair| pair[0] != pair[1]) {
                problems.push(format!(
                    "the events that come to the member `{}`, a pool that keys its sessions by \
                     the field `{field}` of an event's data (`sessions.key_from`), hold the \
                     field as values of different kinds, and a key is compared with the key of \
                     each session (docs/adr/0214, the amendment of 2026-12-09, S4)",
                    member.name
                ));
            }
        }
        family_texts.push(Some(FamilyText {
            keyed: family.keyed.clone(),
            tags,
            addressed: wires.iter().any(|wire| wire.instances && wire.to == at),
            binds_all: family.max_instances == Some(family.sessions),
        }));
    }
    // An entry is the value the fact was said with, which the follower
    // reads by its own schema of the event as well.
    for journal in &journals {
        for fact in sends[journal.kept_by]
            .out
            .iter()
            .filter(|sent| is_fact(sent))
        {
            if held_apart(&written, journal.kept_by, journal.followed_by, &fact.event) {
                problems.push(format!(
                    "the member `{}` says the fact `{}` into the journal `{}` follows, \
                     whose data the two hold by different schemas: each imports the event's \
                     schema, and the product gives the follower the value the fact was said \
                     with",
                    members[journal.kept_by].name, fact.event, members[journal.followed_by].name
                ));
            }
        }
    }
    // A change is the value it was sent with, which each reader reads by its
    // own schema of the event as well.
    for group in &groups {
        for reader in group.readers() {
            for (author, routes) in group
                .authors
                .iter()
                .filter(|(author, _)| **author != reader)
            {
                for sent in sends[*author]
                    .out
                    .iter()
                    .filter(|sent| sent.via.is_empty() && routes.contains(&sent.to))
                {
                    if held_apart(&written, *author, reader, &sent.event) {
                        problems.push(format!(
                            "the member `{}` makes the change `{}` in the causal group `{}` \
                             `{}` reads, whose data the two hold by different schemas: each \
                             imports the event's schema, and the product gives the reader the \
                             value the change was sent with",
                            members[*author].name, sent.event, group.name, members[reader].name
                        ));
                    }
                }
            }
        }
    }
    let module = format!("{}Product", properties.name);
    if !is_tla_identifier(&module) || TAKEN_MODULE_NAMES.contains(&module.as_str()) {
        problems.push(format!(
            "the product's module would be named `{module}`, after the properties document, \
             which is no name a TLA+ module of the judge may have"
        ));
    }
    let mut taken: BTreeSet<String> = BTreeSet::from([module.clone()]);
    if !journals.is_empty() {
        taken.insert(JOURNAL_SERVICE.0.to_string());
    }
    if !links.is_empty() {
        taken.insert(LINK_CHANNEL.0.to_string());
    }
    if !groups.is_empty() {
        taken.insert(CAUSAL_GROUP.0.to_string());
    }
    for member in &written {
        let model = &member.written.machine;
        for name in [
            model.module.clone(),
            model.flat_module(),
            model.assumptions_module(),
            member.written.module.clone(),
        ] {
            if !taken.insert(name.clone()) {
                problems.push(format!(
                    "two modules of the product would be named `{name}`: the module of the \
                     member `{}` is named after its document and its place in the product",
                    member.name
                ));
            }
        }
    }
    if !problems.is_empty() {
        return Err(FormalError::Declaration {
            manifest: exploration_label,
            problems,
        });
    }

    let mut instances = Vec::with_capacity(session_member.len());
    for (at, &member) in session_member.iter().enumerate() {
        let family = members[member].family.as_ref().map(|_| {
            let index = sessions_of[member]
                .iter()
                .position(|session| *session == at)
                .unwrap_or(0);
            (member + 1, index + 1)
        });
        instances.push(Instance::of(
            at + 1,
            (session_names[at].as_str(), family),
            &written[member],
            &members[member],
        )?);
    }
    let mut channels = Vec::with_capacity(links.len());
    for (at, link) in links.iter().enumerate() {
        channels.push(LinkInstance::of(
            at + 1,
            link,
            &instances[sessions_of[link.member][0]],
            members,
            LINK_CHANNEL.1,
        )?);
    }

    let readers: Vec<Reader<'_>> = written
        .iter()
        .enumerate()
        .map(|(at, member)| Reader {
            name: &member.name,
            records: sessions_of[at]
                .iter()
                .map(|session| format!("m{}_obs", session + 1))
                .collect(),
            befores: sessions_of[at]
                .iter()
                .map(|session| format!("m{}_before.observation", session + 1))
                .collect(),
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
    // docs/adr/0115, D15: a behaviour that ends at a bound of the search is
    // neither proof nor violation of a progress property, so one is written
    // to hold of every such behaviour, and a verdict that holds names each
    // bound the search reached.
    let pooled = family_texts
        .iter()
        .flatten()
        .any(|family| family.keyed != Keyed::Opened);
    let bounded = !wires.is_empty()
        || !journals.is_empty()
        || pooled
        || !groups.is_empty()
        || instances
            .iter()
            .any(|instance| instance.most > 0 || instance.cuts || instance.children);
    let mut refused = Vec::new();
    let mut guarantees = Vec::new();
    let mut members_read = Vec::new();
    let mut statements = String::new();
    let zero = vec![0; members.len()];
    for (at, property) in properties.guarantees.iter().enumerate() {
        let operator = format!("Guarantee{}", at + 1);
        let place = format!("`{}` (<sce:{}>)", property.req, property.form.element());
        let judged = Judged::of(&property.form);
        let mut stated = Vec::new();
        let mut whole = true;
        for (source, positive, previous) in conditions(&property.form) {
            let trimmed = source.trim();
            let expr = match parse_expression(trimmed) {
                Ok(expr) => expr,
                Err(refusal) => {
                    refusals.push(format!("{place}: `{trimmed}`: {refusal}"));
                    whole = false;
                    continue;
                }
            };
            let mut read = ReadOf::default();
            let Some(text) = condition(
                &readers,
                &zero,
                &place,
                &expr,
                previous,
                &mut read,
                &mut refusals,
            ) else {
                whole = false;
                continue;
            };
            members_read.append(&mut read.members_read);
            let read = read.machines;
            let mut parts = Vec::new();
            atoms(&expr, trimmed, positive, &mut parts);
            stated.push(Stated {
                slot: Slot {
                    expr,
                    text,
                    positive,
                    previous,
                    atoms: parts,
                },
                read,
            });
        }
        if !whole {
            continue;
        }
        if stated.iter().all(|one| one.slot.atoms.is_empty())
            || stated.iter().all(|one| one.read.is_empty())
        {
            refused.push(format!(
                "{place}: its condition reads nothing of the machines, so it passes for nothing"
            ));
            continue;
        }
        // A condition is of the last observation of each machine it reads,
        // and says nothing until each has made one. The condition of an
        // <sce:step> reads the observation before of each machine besides,
        // and says nothing until each has made that one too. A condition that
        // reads a family of more than one session is stated of each choice of
        // its sessions (docs/adr/0214, the amendment of 2026-12-09, S6).
        let families: Vec<usize> = stated
            .iter()
            .flat_map(|one| one.read.iter().copied())
            .collect::<BTreeSet<usize>>()
            .into_iter()
            .filter(|member| sessions_of[*member].len() > 1)
            .collect();
        let statement = Statement {
            readers: &readers,
            sessions_of: &sessions_of,
            place: &place,
            form: &property.form,
            bound: (bounded && judged == Judged::Temporal).then_some(BOUND_REACHED),
            choices: choices(&families, &sessions_of),
            joined: if judged == Judged::Possible {
                " \\/ "
            } else {
                " /\\ "
            },
        };
        // docs/adr/0115, D9, the amendment of 2026-12-11: a possibility asked
        // from a condition is of one choice of sessions, since the element
        // says nothing of how the choices of the two conditions meet.
        let asked = asked_from(&property.form);
        if asked && statement.choices.len() > 1 {
            refusals.push(format!(
                "{place}: a possibility asked from a condition over a family of more than one \
                 session, which has no translation: the element does not say whether each \
                 session is asked from where its own condition holds or one from where any \
                 holds"
            ));
            continue;
        }
        let Some(text) = statement.written(&stated, None, &mut refusals) else {
            continue;
        };
        statements.push_str(&format!(
            "\\* {}\n{operator} ==\n    {text}\n\n",
            property.req
        ));
        let from = if asked {
            let Some(text) = statement.precondition(&stated, None, &mut refusals) else {
                continue;
            };
            let name = format!("{operator}From");
            statements.push_str(&format!("{name} ==\n    {text}\n\n"));
            Some(name)
        } else {
            None
        };
        let mut strengthened = Vec::new();
        let mut number = 0usize;
        for (index, one) in stated.iter().enumerate() {
            for (part_at, part) in one.slot.atoms.iter().enumerate() {
                number += 1;
                let stronger = strengthen(&one.slot.expr, part_at, one.slot.positive);
                let Some(text) =
                    statement.written(&stated, Some((index, &stronger)), &mut refusals)
                else {
                    continue;
                };
                let name = format!("{operator}Stronger{number}");
                statements.push_str(&format!("{name} ==\n    {text}\n\n"));
                // A part of the condition it is asked from makes a condition of
                // its own; a part of its `cond` keeps the guarantee's.
                let from = if asked && index == stated.len() - 1 {
                    let Some(text) =
                        statement.precondition(&stated, Some((index, &stronger)), &mut refusals)
                    else {
                        continue;
                    };
                    let from = format!("{name}From");
                    statements.push_str(&format!("{from} ==\n    {text}\n\n"));
                    Some(from)
                } else {
                    from.clone()
                };
                strengthened.push(Strengthened {
                    part: part.part.clone(),
                    by: !part.positive,
                    operator: name,
                    from,
                });
            }
        }
        // A possibility that holds of a product has no witness written: a
        // witness is a scenario, the run of one machine every lane replays.
        guarantees.push(Guarantee {
            req: property.req.clone(),
            form: property.form.element(),
            judged,
            operator,
            strengthened,
            witness: None,
            from,
            escape: (bounded && judged == Judged::Temporal).then_some(BOUND_REACHED),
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

    let mut counted = Vec::new();
    let mut named = Vec::new();
    for instance in &instances {
        if instance.most > 0 {
            counted.push(Counted {
                invariant: format!("{WITHIN_MOST}{}", instance.number),
                bound: format!("the most events to `{}` ({})", instance.name, instance.most),
            });
        }
    }
    if let (false, Some(most)) = (wires.is_empty(), wire_most) {
        counted.push(Counted {
            invariant: WITHIN_WIRES.to_string(),
            bound: format!("the most events a wire holds ({most})"),
        });
    }
    if let (false, Some(most)) = (journals.is_empty(), journal_most) {
        counted.push(Counted {
            invariant: WITHIN_JOURNALS.to_string(),
            bound: format!("the most entries a journal holds ({most})"),
        });
    }
    // docs/adr/0214, the amendment of 2026-12-09, S3: a pool's sessions are
    // a count the search may reach; an open machine's instances are a set
    // the environment opens within.
    if pooled {
        let held: Vec<String> = members
            .iter()
            .filter_map(|member| match &member.family {
                Some(family) if family.keyed != Keyed::Opened => {
                    Some(format!("`{}`: {}", member.name, family.sessions))
                }
                _ => None,
            })
            .collect();
        counted.push(Counted {
            invariant: WITHIN_SESSIONS.to_string(),
            bound: format!("the most sessions a pool holds ({})", held.join(", ")),
        });
    }
    if let (false, Some(most)) = (groups.is_empty(), group_most) {
        counted.push(Counted {
            invariant: WITHIN_GROUPS.to_string(),
            bound: format!("the most changes a causal group holds ({most})"),
        });
    }
    for (member, read) in written.iter().zip(members) {
        if let Some(one_of) = read.one_of {
            named.push(format!("one {one_of} `{}`", member.name));
        }
        if let Some(Family {
            sessions,
            keyed: Keyed::Opened,
            ..
        }) = &read.family
        {
            named.push(format!(
                "{sessions} instances of the open machine `{}`, which the environment opens",
                member.name
            ));
        }
        for bound in &member.written.machine.tables.bounds {
            named.push(format!("`{}`: {bound}", member.name));
        }
    }
    // docs/adr/0214, the amendment of 2026-12-09, S18: an id the router binds
    // for a send takes a place among its `max_instances` the product does not
    // count.
    if wires.iter().any(|wire| wire.instances) {
        named.push("the instances the router binds are the ones the product opens".to_string());
    }
    let cuts = instances.iter().any(|instance| instance.cuts);
    let children = instances.iter().any(|instance| instance.children);
    let names: Vec<&str> = members.iter().map(|member| member.name.as_str()).collect();
    let progress = guarantees
        .iter()
        .any(|guarantee| guarantee.judged == Judged::Temporal);
    let fair = if progress {
        owed(&session_names, &names, &wires, &journals, &links, &groups)
    } else {
        Vec::new()
    };
    let text = module_text(&Parts {
        module: &module,
        properties: &properties_label,
        deployment: &documents.deployment.display().to_string(),
        instances: &instances,
        names: &names,
        sessions: &session_names,
        sessions_of: &sessions_of,
        families: &family_texts,
        carriage: if originated {
            Carriage::Originated
        } else {
            Carriage::Bare
        },
        wires: &wires,
        wire_most: wire_most.unwrap_or(0),
        journals: &journals,
        journal_most: journal_most.unwrap_or(0),
        links: &links,
        channels: &channels,
        groups: &groups,
        group_most: group_most.unwrap_or(0),
        progress,
        bounded,
        statements: &statements,
    });
    for (at, read) in members_read {
        written[at].written.member_reads.insert(read);
    }
    Ok(Product {
        module,
        text,
        members: written,
        sessions: session_names,
        session_members: session_member,
        wires,
        journals,
        links,
        groups,
        guarantees,
        counted,
        named,
        cuts,
        children,
        fair,
    })
}

impl Product {
    /// The shapes of each member of a JSON object of no schema read that no
    /// object an exploration names has
    /// ([`PropertiesModule::unexplored_members`]), of each machine of the
    /// product by its name, read by it, by its properties or by the product's.
    pub fn unexplored_members(&self) -> Vec<(&str, UnexploredMember)> {
        self.members
            .iter()
            .flat_map(|member| {
                member
                    .written
                    .unexplored_members()
                    .into_iter()
                    .map(|lack| (member.name.as_str(), lack))
            })
            .collect()
    }
}

/// What a progress guarantee of a product is judged with, each as a verdict
/// names it (docs/adr/0214, D6). Every member is owed what it is owed alone:
/// its interpreter is not starved, and its delayed sends come due. A wire is
/// owed what its sender's binding promises: one that declares `receipt:
/// durable` delivers what it holds, and one that does not is owed nothing,
/// so it may hold or drop an event for ever. A member that follows a journal
/// goes on taking its entries, which is what a follower of one is, and a
/// member of a causal group goes on taking the changes of the others, which
/// the group's retention and repair promise (docs/adr/0085, section 3). The
/// host of a link a member imports is owed nothing, as the environment is: it
/// need never open, hand on or close (docs/adr/0214, the amendment of
/// 2026-12-09).
fn owed(
    sessions: &[String],
    names: &[&str],
    wires: &[Wire],
    journals: &[Journal],
    links: &[Link],
    groups: &[Group],
) -> Vec<String> {
    let mut fair = vec![
        "no member's interpreter is starved".to_string(),
        "each delayed send of a member comes due".to_string(),
    ];
    for wire in wires {
        let (from, to) = (&sessions[wire.from], names[wire.to]);
        fair.push(if wire.durable {
            format!("the wire from `{from}` to `{to}` delivers what it holds (`receipt: durable`)")
        } else {
            format!("the wire from `{from}` to `{to}` is owed nothing (no `receipt: durable`)")
        });
    }
    for journal in journals {
        fair.push(format!(
            "`{}` takes each entry of the journal of `{}`",
            names[journal.followed_by], names[journal.kept_by]
        ));
    }
    for link in links {
        fair.push(format!(
            "the host of the link `{}` `{}` imports is owed nothing",
            link.alias, names[link.member]
        ));
    }
    for group in groups {
        for reader in group.readers() {
            fair.push(format!(
                "each change of the causal group `{}` comes to `{}` (`delivery: causal`)",
                group.name, names[reader]
            ));
        }
    }
    fair
}

/// One member as the product's module instantiates it.
struct Instance {
    /// Its place in the product, from 1.
    number: usize,
    /// The session's name: the member's, or of a family's session the
    /// member's with its index (`desk[2]`).
    name: String,
    /// Of a session of a family (docs/adr/0214, the amendment of
    /// 2026-12-09, S2): the member's number, from 1, and the session's index
    /// in the family, from 1.
    family: Option<(usize, usize)>,
    /// What the documents say of it, for the module's comment.
    said: String,
    /// The module instantiated, the member's properties module.
    module: String,
    /// What the member's environment gives it, beside what the wires bring.
    env: Vec<String>,
    /// The most events that arrive at it.
    most: u32,
    /// Each constant the member's modules declare with what the product
    /// gives it, and each variable with the product's own.
    substitutions: Vec<(String, String)>,
    /// The product's variables that are the member's, in the member's order.
    variables: Vec<String>,
    /// Whether a step of it can be withheld at TLC's integers.
    cuts: bool,
    /// Whether its model composes the children its `<invoke>`s start, whose
    /// steps are its own and put nothing on a wire (docs/adr/0214, the
    /// amendment of 2026-12-09, S27).
    children: bool,
}

impl Instance {
    /// The member numbered `number`, written as `member` and read as
    /// `read`: every constant and variable its modules declare is read from
    /// their texts, so the instance gives each, and one the product has no
    /// value for is refused by name.
    fn of(
        number: usize,
        (name, family): (&str, Option<(usize, usize)>),
        member: &WrittenMember,
        read: &Member,
    ) -> Result<Self, FormalError> {
        let written = &member.written;
        let model = &written.machine;
        let exploration = &read.documents.exploration;
        let most = exploration.model.most.unwrap_or(0);
        let capacities = model.tables.capacities;
        let mut substitutions = Vec::new();
        let mut variables = Vec::new();
        let mut unknown = Vec::new();
        for text in [&model.assumptions, &model.flat, &model.text, &written.text] {
            let facts = ModuleFacts::of(text);
            for (constant, _) in facts.constants {
                let given = match constant.as_str() {
                    "Root" => ROOT.to_string(),
                    "Outside" => format!("Env{number}"),
                    "MaxOutside" => most.to_string(),
                    "ArriveSettled" => "FALSE".to_string(),
                    QUEUE_CAPACITY => capacities.events.slots.to_string(),
                    DELAYED_CAPACITY => capacities.delayed.slots.to_string(),
                    part if PARTS.contains(&part) => "TRUE".to_string(),
                    _ => {
                        unknown.push(constant);
                        continue;
                    }
                };
                substitutions.push((constant, given));
            }
            for variable in facts.variables {
                let own = format!("m{number}_{variable}");
                substitutions.push((variable, own.clone()));
                variables.push(own);
            }
        }
        if !unknown.is_empty() {
            return Err(FormalError::NoTranslation {
                document: read.documents.machine.path.display().to_string(),
                refusals: unknown
                    .into_iter()
                    .map(|constant| {
                        format!(
                            "the model of the member `{}` declares the constant `{constant}`, \
                             which a product gives no value (docs/adr/0214, D6)",
                            member.name
                        )
                    })
                    .collect(),
            });
        }
        Ok(Self {
            number,
            name: name.to_string(),
            family,
            said: format!(
                "{}, explored as {}",
                read.documents.machine.path.display(),
                exploration.path.display()
            ),
            module: written.module.clone(),
            // The values the member's own module names (`PropOutside`): it
            // was written with its exploration less the events its peers
            // send it.
            env: outside_values(&member.outside, &model.tables.outside),
            most,
            substitutions,
            variables,
            cuts: written.cuts(),
            children: !written.children.is_empty(),
        })
    }
}

/// One link as the product's module instantiates it (docs/adr/0214, the
/// amendment of 2026-12-09).
struct LinkInstance {
    /// Its place among the product's links, from 1.
    number: usize,
    /// Each constant the link's model declares with what the product gives
    /// it, and each variable with the product's own.
    substitutions: Vec<(String, String)>,
    /// The product's variables that are the link's, in the model's order.
    variables: Vec<String>,
}

impl LinkInstance {
    /// The link numbered `number`, `link`, which the member `owner` of
    /// `members` imports, as an instance of `model`, the text of the link's
    /// model ([`LINK_CHANNEL`]): every constant and variable of the model is
    /// read from its text, as a member's are, so the instance gives each, and
    /// one the product has no value for is refused by name. An open and each
    /// frame posted are each an arrival at the member, so the member's `most`
    /// bounds both: as many instances as the fewer of the link's capacity and
    /// that `most`, and that `most` of frames each. The transmit side, the
    /// dials and the restores are no part of the product, so each is given
    /// what holds none of it, the engine's promises of a link's frames are
    /// the product's own constants (`LINK_PARTS`), and whether a refusal
    /// leaves its instance open is the link's own (`Link::refusal_closes`).
    fn of(
        number: usize,
        link: &Link,
        owner: &Instance,
        members: &[Member],
        model: &str,
    ) -> Result<Self, FormalError> {
        let most = owner.most;
        let mut substitutions = Vec::new();
        let mut variables = Vec::new();
        let mut unknown = Vec::new();
        let facts = ModuleFacts::of(model);
        for (constant, _) in facts.constants {
            let given = match constant.as_str() {
                "N" => link.capacity.min(most).to_string(),
                "F" => most.to_string(),
                "P" => link.listeners.to_string(),
                "S" | "C" | "L" => "1".to_string(),
                "B" | "D" | "R" => "0".to_string(),
                part if LINK_PARTS.contains(&part) => part.to_string(),
                REFUSAL_KEEPS_OPEN => {
                    String::from(if link.refusal_closes { "FALSE" } else { "TRUE" })
                }
                "StrictTake" | "OnlyLower" | "ReturnOnClose" | "QuietAfterEnd" | "TokenCheck"
                | "UnclaimedCloses" | "RestoreCloses" | "HostEndsExplicitly" | "DialNamesNone" => {
                    "TRUE".to_string()
                }
                _ => {
                    unknown.push(constant);
                    continue;
                }
            };
            substitutions.push((constant, given));
        }
        for variable in facts.variables {
            let own = format!("k{number}_{variable}");
            substitutions.push((variable, own.clone()));
            variables.push(own);
        }
        if !unknown.is_empty() {
            return Err(FormalError::NoTranslation {
                document: members[link.member]
                    .documents
                    .machine
                    .path
                    .display()
                    .to_string(),
                refusals: unknown
                    .into_iter()
                    .map(|constant| {
                        format!(
                            "the model of the link `{}` `{}` imports declares the constant \
                             `{constant}`, which a product gives no value (docs/adr/0214, the \
                             amendment of 2026-12-09)",
                            link.alias, owner.name
                        )
                    })
                    .collect(),
            });
        }
        Ok(Self {
            number,
            substitutions,
            variables,
        })
    }
}

/// A family of sessions as the product's module writes it (docs/adr/0214,
/// the amendment of 2026-12-09, S2 to S5).
struct FamilyText {
    keyed: Keyed,
    /// Of a pool keyed by a field: the tag of each event that comes to it,
    /// by which its key is read.
    tags: Vec<String>,
    /// Of an open machine: whether a member sends to an instance of it by
    /// its id (S17, S18).
    addressed: bool,
    /// Of an open machine: whether the family holds as many instances as the
    /// deployment lets stand at once (`members.max_instances`), so the router
    /// has no room for an id none of them stands under once none is dormant
    /// (S18).
    binds_all: bool,
}

/// What the product's module is written from.
struct Parts<'a> {
    module: &'a str,
    properties: &'a str,
    deployment: &'a str,
    instances: &'a [Instance],
    /// The members' names, by their places.
    names: &'a [&'a str],
    /// The sessions' names, by their places: the instance numbered `n` is
    /// the session at `n - 1`.
    sessions: &'a [String],
    /// The places of each member's sessions, by the member's place.
    sessions_of: &'a [Vec<usize>],
    /// The family each member is held as, by its place; none for a member
    /// that is one session.
    families: &'a [Option<FamilyText>],
    /// How the members' events carry their data: alone, or beside their
    /// origin, which a delivery off a wire gives (docs/adr/0214, the
    /// amendment of 2026-12-09, S13, S14).
    carriage: Carriage,
    wires: &'a [Wire],
    wire_most: u32,
    journals: &'a [Journal],
    journal_most: u32,
    /// Each link a member imports, and the instance the module makes of it,
    /// by the same places.
    links: &'a [Link],
    channels: &'a [LinkInstance],
    groups: &'a [Group],
    group_most: u32,
    /// Whether a guarantee is of progress: the module then states what one
    /// is judged with.
    progress: bool,
    /// Whether the search has a bound a behaviour may end at, which a
    /// progress guarantee is then written to hold of.
    bounded: bool,
    /// The guarantees, each a definition.
    statements: &'a str,
}

impl Parts<'_> {
    /// Whether a member is held as a pool's family, whose sessions the
    /// search may spend (docs/adr/0214, the amendment of 2026-12-09, S3).
    fn pooled(&self) -> bool {
        self.families
            .iter()
            .flatten()
            .any(|family| family.keyed != Keyed::Opened)
    }

    /// The number of the instance of the first session of the member at
    /// `member`: the member's one session where it is no family.
    fn first(&self, member: usize) -> usize {
        self.sessions_of[member][0] + 1
    }

    /// The numbers of the instances of the sessions of the member at
    /// `member`, in the order of their indices.
    fn numbers(&self, member: usize) -> Vec<usize> {
        self.sessions_of[member]
            .iter()
            .map(|session| session + 1)
            .collect()
    }

    /// What an action that brings an event to the member at `member` names
    /// it by: `Family<k>` of a family, `k` the member's number, and else the
    /// number of its instance.
    fn receiver(&self, member: usize) -> String {
        match &self.families[member] {
            Some(_) => format!("Family{}", member + 1),
            None => self.first(member).to_string(),
        }
    }

    /// The variables of the families an action leaves as they are: each
    /// family's but that of the member at `but`, and whether the pools were
    /// spent where `spent` is left too.
    fn families_kept(&self, but: Option<usize>, spent: bool) -> Vec<String> {
        let mut kept: Vec<String> = self
            .families
            .iter()
            .enumerate()
            .filter(|(at, family)| family.is_some() && Some(*at) != but)
            .map(|(at, _)| format!("f{}", at + 1))
            .collect();
        if spent && self.pooled() {
            kept.push("spent".to_string());
        }
        kept
    }

    /// The key of `event`, a TLA+ expression of an event that comes to the
    /// family of the member at `member`, from the session at `from` or from
    /// outside where `from` is none (S4): its field of a pool keyed by one,
    /// and else the client it comes from, the name of the machine of the
    /// session that sent it (each session of a family sends over its
    /// machine's one link), the empty name for one from outside.
    fn key(&self, member: usize, event: &str, from: Option<usize>) -> String {
        match &self.families[member] {
            Some(FamilyText {
                keyed: Keyed::Field(_),
                ..
            }) => format!("Key{}({event})", member + 1),
            _ => tla_string(
                from.map(|session| self.member_of(session))
                    .map_or("", |sender| self.names[sender]),
            ),
        }
    }

    /// The place of the member the session at `session` is of.
    fn member_of(&self, session: usize) -> usize {
        self.sessions_of
            .iter()
            .position(|own| own.contains(&session))
            .unwrap_or(0)
    }

    /// The address of the session at `session`, as the code points of the
    /// origin an event it sends comes off a wire with (docs/adr/0214, the
    /// amendment of 2026-12-09, S14): `mesh://<machine>/<id>` of an instance
    /// of an open machine, whose id is the text of its index (S16), and
    /// `mesh://<machine>` of any other session.
    fn origin(&self, session: usize) -> String {
        let member = self.member_of(session);
        let machine = format!("{MESH_PREFIX}{}", self.names[member]);
        match &self.families[member] {
            Some(FamilyText {
                keyed: Keyed::Opened,
                ..
            }) => {
                let index = self.sessions_of[member]
                    .iter()
                    .position(|own| *own == session)
                    .unwrap_or(0);
                code_points(&format!("{machine}/{}", index + 1))
            }
            _ => code_points(&machine),
        }
    }

    /// The event `event`, a TLA+ expression of an event a send of the session
    /// at `session` carried, as a delivery off its wire gives it: with the
    /// session's address for its origin where the events carry one (S14).
    fn delivered(&self, event: &str, session: usize) -> String {
        match self.carriage {
            Carriage::Bare => event.to_string(),
            Carriage::Originated => format!("WithOrigin({event}, {})", self.origin(session)),
        }
    }
}

/// The key a pool keyed by the field `field` reads of an event `p_e` whose
/// tag is `tag`, a TLA+ string: the field of the event's data, which an event
/// that carries its origin holds beside it (docs/adr/0214, the amendment of
/// 2026-12-09, S4 and S13).
fn key_of(carriage: Carriage, tag: &str, field: &str) -> String {
    format!(
        "{}.{field}",
        carriage.data(&format!("VariantGetUnsafe({tag}, p_e)"))
    )
}

/// The text that declares the family of the member at `member` and the
/// operators the product's actions bring an event to one of its sessions by
/// (docs/adr/0214, the amendment of 2026-12-09, S2 to S4).
fn family_text(parts: &Parts<'_>, member: usize, family: &FamilyText) -> String {
    let k = member + 1;
    let numbers = parts.numbers(member);
    let arms = |each: &dyn Fn(usize) -> String| -> String {
        numbers
            .iter()
            .enumerate()
            .map(|(at, number)| format!("p_j = {} -> ({})", at + 1, each(*number)))
            .collect::<Vec<_>>()
            .join("\n      [] ")
    };
    let given = arms(&|number: usize| {
        let rest: Vec<String> = numbers
            .iter()
            .filter(|other| **other != number)
            .map(|other| format!("mvars{other}"))
            .collect();
        if rest.is_empty() {
            format!("M{number}!PArrive(p_e)")
        } else {
            format!(
                "M{number}!PArrive(p_e) /\\ UNCHANGED <<{}>>",
                rest.join(", ")
            )
        }
    });
    let mut text = format!(
        "\\* The family `{}`: the product holds {} sessions of it, m{} to m{}, each an\n\
         \\* indexed copy of the one machine, which starts dormant. f{k}[p_j] is <<>>\n\
         \\* while the session p_j is dormant and else holds what it was opened for. A\n\
         \\* session opens at the least dormant index, so the order sessions open in\n\
         \\* makes no states of its own.\n\
         VARIABLE f{k}\n\n\
         Sessions{k} == 1..{}\n\n\
         \\* Whether the session p_j has ended.\n\
         Ended{k}(p_j) ==\n    \
         CASE {}\n\n\
         Dormant{k} == {{p_j \\in Sessions{k} : f{k}[p_j] = <<>>}}\n\n\
         \\* The least dormant session, which opens next.\n\
         Least{k} == CHOOSE p_j \\in Dormant{k} : \\A p_o \\in Dormant{k} : p_j <= p_o\n\n\
         \\* The event p_e comes to the session p_j; the family's other sessions are as\n\
         \\* they were.\n\
         Give{k}(p_j, p_e) ==\n    \
         CASE {given}\n\n",
        parts.names[member],
        numbers.len(),
        numbers[0],
        numbers[numbers.len() - 1],
        numbers.len(),
        arms(&|number: usize| format!("m{number}_phase = \"end\"")),
    );
    if family.keyed == Keyed::Opened {
        if family.addressed {
            text.push_str(&instance_ids_text(k, numbers.len(), family.binds_all));
        }
        return text;
    }
    if let (Keyed::Field(field), false) = (&family.keyed, family.tags.is_empty()) {
        let cases: Vec<String> = family
            .tags
            .iter()
            .map(|tag| {
                let tag = tla_string(tag);
                format!(
                    "VariantTag(p_e) = {tag} -> {}",
                    key_of(parts.carriage, &tag, field)
                )
            })
            .collect();
        text.push_str(&format!(
            "\\* The key of the event p_e: the field `{field}` of its data, which the pool\n\
             \\* keys its sessions by (`sessions.key_from`).\n\
             Key{k}(p_e) ==\n    \
             CASE {}\n\n",
            cases.join("\n      [] ")
        ));
    }
    let sessions: Vec<String> = numbers
        .iter()
        .map(|number| format!("mvars{number}"))
        .collect();
    text.push_str(&format!(
        "\\* The sessions that serve the key p_k and have not ended: one at most.\n\
         Serving{k}(p_k) == {{p_j \\in Sessions{k} : f{k}[p_j] = <<p_k>> /\\ ~Ended{k}(p_j)}}\n\n\
         \\* The event p_e of the key p_k comes to the session that serves the key;\n\
         \\* where none does, to the least dormant session, which then serves it. Where\n\
         \\* none is dormant the pool would hold more sessions than the product does,\n\
         \\* and the search ends there.\n\
         Into{k}(p_e, p_k) ==\n    \
         IF Serving{k}(p_k) # {{}}\n    \
         THEN /\\ Give{k}(CHOOSE p_j \\in Serving{k}(p_k) : TRUE, p_e)\n         \
         /\\ UNCHANGED <<f{k}, spent>>\n    \
         ELSE IF Dormant{k} # {{}}\n    \
         THEN /\\ f{k}' = [f{k} EXCEPT ![Least{k}] = <<p_k>>]\n         \
         /\\ Give{k}(Least{k}, p_e)\n         \
         /\\ UNCHANGED spent\n    \
         ELSE /\\ spent' = TRUE\n         \
         /\\ UNCHANGED <<f{k}, {}>>\n\n",
        sessions.join(", ")
    ));
    text
}

/// A delivery off `wire`, named `name`, from a session to the instances of
/// an open machine (docs/adr/0214, the amendment of 2026-12-09, S18): the
/// formula the delivery's chosen place `p_i` makes true, and the words its
/// comment says it in; `kept` gains the variables it leaves as they are,
/// `others` naming those of the sessions but the ones it is given. The
/// instance that stands under the id the send names takes the event; where
/// none does, the router binds the id and holds the event for a session that
/// never reads it, and where the router has no room to bind it, the sender
/// is given error.communication from its own machine. The document of a send
/// whose target is computed declares that event (the parser names it among
/// the document's events), so its table of names holds it.
fn instance_delivery(
    parts: &Parts<'_>,
    wire: &Wire,
    name: &str,
    kept: &mut Vec<String>,
    others: &dyn Fn(&[usize]) -> Vec<String>,
) -> (String, String) {
    let k = wire.to + 1;
    let from = wire.from + 1;
    let family = parts.numbers(wire.to);
    let binds_all = parts.families[wire.to]
        .as_ref()
        .is_some_and(|family| family.binds_all);
    let mut touched = family.clone();
    if binds_all && !touched.contains(&from) {
        touched.push(from);
    }
    kept.extend(others(&touched));
    kept.extend(parts.families_kept(None, true));
    let left = |but: &[usize]| -> Vec<String> {
        touched
            .iter()
            .filter(|number| !but.contains(number))
            .map(|number| format!("mvars{number}"))
            .collect()
    };
    let beside = |but: &[usize]| -> String {
        let rest = left(but);
        if rest.is_empty() {
            String::new()
        } else {
            format!(" /\\ UNCHANGED <<{}>>", rest.join(", "))
        }
    };
    let dropped = format!("UNCHANGED <<{}>>", left(&[]).join(", "));
    let (otherwise, refused) = if binds_all {
        let machine = format!("{MESH_PREFIX}{}", parts.names[parts.member_of(wire.from)]);
        let error = parts
            .carriage
            .event_from(ERROR_COMMUNICATION, &code_points(&machine));
        (
            format!(
                "IF Unbound{k}(p_id)\n                  \
                 THEN M{from}!PArrive({error}){}\n                  \
                 ELSE {dropped}",
                beside(&[from])
            ),
            ";\n\\* where the router has no room to bind the id, the sender is given\n\\* \
             error.communication",
        )
    } else {
        (dropped, "")
    };
    let arrives = format!(
        "LET p_c == wires[{name}][p_i]\n                  \
         p_id == InstanceOf(p_c)\n                  \
         p_e == {}\n              \
         IN  IF Standing{k}(p_id) # {{}}\n                  \
         THEN Give{k}(CHOOSE p_j \\in Standing{k}(p_id) : TRUE, p_e){}\n                  \
         ELSE {otherwise}",
        parts.delivered("InstanceCarried(p_c)", wire.from),
        beside(&family)
    );
    let said = format!(
        "the\n\\* instance that stands under the id the send names takes the event, as its\n\\* \
         Arrive of it; where none does, the router holds it for a session that never\n\\* \
         reads it, and it is lost{refused} (docs/adr/0214, the amendment of\n\\* \
         2026-12-09, S18)"
    );
    (arrives, said)
}

/// The text that reads an instance of the open machine numbered `k`, of
/// `count` instances, by the id a send to it names (docs/adr/0214, the
/// amendment of 2026-12-09, S16 and S18): the id of each, the text of its
/// index; the one that stands under an id; and, where `binds_all`, whether
/// the router has no room to bind an id none stands under.
fn instance_ids_text(k: usize, count: usize, binds_all: bool) -> String {
    let ids: Vec<String> = (1..=count)
        .map(|index| code_points(&index.to_string()))
        .collect();
    let mut text = format!(
        "\\* The id each instance stands under, the text of its index, as its code\n\
         \\* points: the instances are copies alike, which open at the least dormant\n\
         \\* index.\n\
         Id{k} == <<{}>>\n\n\
         \\* The instance that stands under the id p_id: opened, and not ended.\n\
         Standing{k}(p_id) ==\n    \
         {{p_j \\in Sessions{k} : Id{k}[p_j] = p_id /\\ f{k}[p_j] # <<>> /\\ ~Ended{k}(p_j)}}\n\n",
        ids.join(", ")
    );
    if binds_all {
        text.push_str(&format!(
            "\\* Whether the router has no room to bind the id p_id: it binds as many\n\
             \\* instances as the family holds, every one of them opened, and none stands\n\
             \\* under the id.\n\
             Unbound{k}(p_id) == Dormant{k} = {{}} /\\ \\A p_j \\in Sessions{k} : Id{k}[p_j] # p_id\n\n"
        ));
    }
    text
}

/// The text of the product's module.
fn module_text(parts: &Parts<'_>) -> String {
    let followed = !parts.journals.is_empty();
    let linked = !parts.links.is_empty();
    let channel = LINK_CHANNEL.0;
    let grouped = !parts.groups.is_empty();
    let mut text = format!("---- MODULE {} ----\n", parts.module);
    for comment in [
        format!(
            "\\* The properties {} of the deployment {}",
            parts.properties, parts.deployment
        ),
        "\\* (docs/adr/0214, D6 to D8), written by `sce-codegen formal properties`:".to_string(),
        "\\* regenerate it, never edit it.".to_string(),
        "\\* The product of the deployment's machines. Each is the module it is judged".to_string(),
        "\\* alone as, over variables of its own; what one sends another by the SCXML".to_string(),
        "\\* Event I/O Processor goes over a wire, which promises what the sender's".to_string(),
        "\\* binding declares and no more.".to_string(),
    ] {
        text.push_str(&comment);
        text.push('\n');
    }
    if followed {
        text.push_str(
            "\\* A fact one says into its journal comes to each member that follows the\n\
             \\* journal as JournalService promises a reader: in the order said, each once,\n\
             \\* none passed (D5).\n",
        );
    }
    if linked {
        text.push_str(&format!(
            "\\* What the host of a link a member imports posts comes to the member as\n\
             \\* {channel} promises: an instance's open first, its rows while it is\n\
             \\* open, its close last (docs/adr/0214, the amendment of 2026-12-09).\n"
        ));
    }
    if grouped {
        text.push_str(
            "\\* A change one makes in a causal group comes to each other member of its\n\
             \\* view as CausalGroup promises a member: once, after each change its maker\n\
             \\* had delivered (D6).\n",
        );
    }
    text.push_str("EXTENDS Effects\n\n");
    if linked {
        text.push_str(&format!(
            "\\* What the engine promises of the frames of a link, each a part of\n\
             \\* {channel} a run gives TRUE: a frame of an instance no longer held is\n\
             \\* discarded, and a stream that lost where its frames start hands on\n\
             \\* nothing more. Whether a refusal can close its instance is the link's\n\
             \\* own, given to its instance alone.\n\
             CONSTANTS {}\n\n",
            LINK_PARTS.join(", ")
        ));
    }
    for instance in parts.instances {
        text.push_str(&format!(
            "\\* The machine `{}` ({}).\nVARIABLES {}\n\n",
            instance.name,
            instance.said,
            instance.variables.join(", ")
        ));
    }
    let wire_names: Vec<String> = parts
        .wires
        .iter()
        .map(|wire| wire_name(&parts.sessions[wire.from], parts.names[wire.to]))
        .collect();
    text.push_str(&format!(
        "\\* What each wire holds, the sends put on it and not yet delivered, in the\n\
         \\* order sent; and whether a step of a member was to put on a wire more than\n\
         \\* it holds, where the search ends.\n\
         VARIABLES wires, cut\n\n\
         WireNames == {{{}}}\n\n\
         \\* The most events a wire holds at once, a bound of the search.\n\
         WireMost == {}\n\n",
        wire_names.join(", "),
        parts.wire_most
    ));
    let send = tla_string(SEND_TAG);
    text.push_str(&format!(
        "\\* The sends among the calls a step told that go to p_to by the SCXML Event\n\
         \\* I/O Processor, in the order told.\n\
         SentTo(p_called, p_to) ==\n    \
         LET p_goes(p_c) ==\n            \
         /\\ VariantTag(p_c) = {send}\n            \
         /\\ VariantGetUnsafe({send}, p_c).to = p_to\n            \
         /\\ VariantGetUnsafe({send}, p_c).via = \"\"\n    \
         IN  SelectSeq(p_called, p_goes)\n\n\
         \\* The event a send on a wire carries.\n\
         Carried(p_c) == VariantGetUnsafe({send}, p_c).event\n\n\
         \\* The sequence p_s without what it holds at p_i.\n\
         Without(p_s, p_i) == SubSeq(p_s, 1, p_i - 1) \\o SubSeq(p_s, p_i + 1, Len(p_s))\n\n"
    ));
    if parts.wires.iter().any(|wire| wire.instances) {
        let tag = tla_string(SEND_INSTANCE_TAG);
        text.push_str(&format!(
            "\\* The sends among the calls a step told that go to an instance of the open\n\
             \\* machine p_m, in the order told (docs/adr/0214, the amendment of\n\
             \\* 2026-12-09, S17).\n\
             SentInstanceTo(p_called, p_m) ==\n    \
             LET p_goes(p_c) ==\n            \
             /\\ VariantTag(p_c) = {tag}\n            \
             /\\ VariantGetUnsafe({tag}, p_c).machine = p_m\n    \
             IN  SelectSeq(p_called, p_goes)\n\n\
             \\* The event a send to an instance carries, and the id it names the\n\
             \\* instance by.\n\
             InstanceCarried(p_c) == VariantGetUnsafe({tag}, p_c).event\n\n\
             InstanceOf(p_c) == VariantGetUnsafe({tag}, p_c).instance\n\n"
        ));
    }
    if parts.carriage == Carriage::Originated {
        text.push_str(
            "\\* The event p_e with the origin p_o, the address of the session that sent\n\
             \\* it, which a delivery off a wire gives it (docs/adr/0214, the amendment\n\
             \\* of 2026-12-09, S14).\n\
             WithOrigin(p_e, p_o) ==\n    \
             Variant(VariantTag(p_e),\n            \
             [data |-> VariantGetUnsafe(VariantTag(p_e), p_e).data, origin |-> p_o])\n\n",
        );
    }
    if followed {
        text.push_str(&format!(
            "\\* Whether a step of a member was to say into its journal more entries than\n\
             \\* a journal holds, where the search ends.\n\
             VARIABLE full\n\n\
             \\* The most entries a journal holds, a bound of the search.\n\
             JournalMost == {}\n\n\
             \\* The facts among the calls a step told, each said into the session's\n\
             \\* journal, in the order told.\n\
             Said(p_called) ==\n    \
             LET p_says(p_c) ==\n            \
             /\\ VariantTag(p_c) = {send}\n            \
             /\\ VariantGetUnsafe({send}, p_c).to = \"\"\n            \
             /\\ VariantGetUnsafe({send}, p_c).via = {}\n    \
             IN  SelectSeq(p_called, p_says)\n\n\
             \\* The entries a journal of p_held entries grows by where its session says\n\
             \\* p_count facts: the session is the journal's one stream, and an entry is\n\
             \\* numbered by its place in it.\n\
             Entries(p_held, p_count) == [p_i \\in 1..p_count |-> <<1, p_held + p_i>>]\n\n",
            parts.journal_most,
            tla_string(crate::forge::journal::SEND_TYPE)
        ));
    }
    let service = JOURNAL_SERVICE.0;
    for (at, journal) in parts.journals.iter().enumerate() {
        let number = at + 1;
        text.push_str(&format!(
            "\\* The journal of `{}` as `{}` follows it: what a reader of a journal may\n\
             \\* rely on ({service}), the one session of `{}` the product holds its one\n\
             \\* stream. j{number}_carried holds the event of each entry `{}` has yet to\n\
             \\* take, in the journal's order.\n\
             VARIABLES j{number}_journal, j{number}_taken, j{number}_did, j{number}_carried\n\n\
             jvars{number} == <<j{number}_journal, j{number}_taken, j{number}_did, \
             j{number}_carried>>\n\n\
             J{number} == INSTANCE {service} WITH\n    \
             Streams <- {{1}},\n    \
             MaxEntry <- JournalMost,\n    \
             journal <- j{number}_journal,\n    \
             taken <- j{number}_taken,\n    \
             did <- j{number}_did\n\n",
            parts.names[journal.kept_by],
            parts.names[journal.followed_by],
            parts.names[journal.kept_by],
            parts.names[journal.followed_by]
        ));
    }
    if grouped {
        text.push_str(&format!(
            "\\* Whether a step of a member was to make in a causal group more changes than\n\
             \\* a group holds, where the search ends.\n\
             VARIABLE crowded\n\n\
             \\* The most changes a causal group holds, a bound of the search.\n\
             GroupMost == {}\n\n\
             \\* The sends among the calls a step told that go to one of the routes p_tos\n\
             \\* by the SCXML Event I/O Processor, in the order told.\n\
             SentAmong(p_called, p_tos) ==\n    \
             LET p_goes(p_c) ==\n            \
             /\\ VariantTag(p_c) = {send}\n            \
             /\\ VariantGetUnsafe({send}, p_c).to \\in p_tos\n            \
             /\\ VariantGetUnsafe({send}, p_c).via = \"\"\n    \
             IN  SelectSeq(p_called, p_goes)\n\n",
            parts.group_most
        ));
    }
    let causal = CAUSAL_GROUP.0;
    for (at, group) in parts.groups.iter().enumerate() {
        let number = at + 1;
        let places: Vec<String> = group
            .members
            .iter()
            .map(|member| parts.first(*member).to_string())
            .collect();
        text.push_str(&format!(
            "\\* The causal group `{}`: what a member of one may rely on ({causal}), its\n\
             \\* members the machines of its view the product holds, by their places.\n\
             \\* g{number}_carried holds the send each change was made by, in the order\n\
             \\* made.\n\
             VARIABLES g{number}_log, g{number}_delivered, g{number}_carried\n\n\
             gvars{number} == <<g{number}_log, g{number}_delivered, g{number}_carried>>\n\n\
             G{number} == INSTANCE {causal} WITH\n    \
             Members <- {{{}}},\n    \
             MaxChange <- GroupMost,\n    \
             log <- g{number}_log,\n    \
             delivered <- g{number}_delivered\n\n",
            group.name,
            places.join(", ")
        ));
    }
    for instance in parts.instances {
        let number = instance.number;
        let substitutions: Vec<String> = instance
            .substitutions
            .iter()
            .map(|(name, given)| format!("    {name} <- {given}"))
            .collect();
        text.push_str(&format!(
            "\\* What the environment gives `{}`, beside what the wires bring it.\n\
             Env{number} == {{{}}}\n\n\
             mvars{number} == <<{}>>\n\n\
             M{number} == INSTANCE {} WITH\n{}\n\n",
            instance.name,
            instance.env.join(", "),
            instance.variables.join(", "),
            instance.module,
            substitutions.join(",\n")
        ));
    }
    // docs/adr/0214, the amendment of 2026-12-09: each link a member imports,
    // an instance of what its host promises, and the values of each event it
    // posts that the member takes.
    for (link, instance) in parts.links.iter().zip(parts.channels) {
        let number = instance.number;
        let member = parts.names[link.member];
        let substitutions: Vec<String> = instance
            .substitutions
            .iter()
            .map(|(name, given)| format!("    {name} <- {given}"))
            .collect();
        text.push_str(&format!(
            "\\* The link `{}` `{member}` imports: what its host may post, as {channel}\n\
             \\* states it, over variables of its own. Its instances are as many as the\n\
             \\* fewer of its capacity and the most events that arrive at `{member}`,\n\
             \\* and each hands on at most that most of frames.\n\
             VARIABLES {variables}\n\n\
             kvars{number} == <<{variables}>>\n\n\
             K{number} == INSTANCE {channel} WITH\n{}\n\n",
            link.alias,
            substitutions.join(",\n"),
            variables = instance.variables.join(", ")
        ));
        for (name, event) in link.events() {
            if let Some(values) = link.values.get(event) {
                text.push_str(&format!(
                    "\\* The values of `{event}` the exploration of `{member}` names.\n\
                     Link{number}{name} == {{{}}}\n\n",
                    values.join(", ")
                ));
            }
        }
    }
    if parts.pooled() {
        text.push_str(
            "\\* Whether an event came to a pool whose sessions in the product all serve a\n\
             \\* key of their own, where the search ends (docs/adr/0214, the amendment of\n\
             \\* 2026-12-09, S3).\n\
             VARIABLE spent\n\n",
        );
    }
    for (member, family) in parts.families.iter().enumerate() {
        if let Some(family) = family {
            text.push_str(&family_text(parts, member, family));
        }
    }
    let others = |but: &[usize]| -> Vec<String> {
        parts
            .instances
            .iter()
            .filter(|instance| !but.contains(&instance.number))
            .map(|instance| format!("mvars{}", instance.number))
            .collect()
    };
    // The variables of each journal an action leaves as they are: every
    // journal's but those numbered in `but`, from 1.
    let journals_but = |but: &[usize]| -> Vec<String> {
        (1..=parts.journals.len())
            .filter(|number| !but.contains(number))
            .map(|number| format!("jvars{number}"))
            .collect()
    };
    // What an action that says no fact leaves as it is of the journals:
    // each, and whether one was to hold more than its most.
    let journals_kept = || -> Vec<String> {
        let mut kept = journals_but(&[]);
        if followed {
            kept.push("full".to_string());
        }
        kept
    };
    // The variables of each link an action leaves as they are: every link's
    // but those numbered in `but`, from 1.
    let links_but = |but: &[usize]| -> Vec<String> {
        (1..=parts.links.len())
            .filter(|number| !but.contains(number))
            .map(|number| format!("kvars{number}"))
            .collect()
    };
    // The variables of each causal group an action leaves as they are: every
    // group's but those numbered in `but`, from 1.
    let groups_but = |but: &[usize]| -> Vec<String> {
        (1..=parts.groups.len())
            .filter(|number| !but.contains(number))
            .map(|number| format!("gvars{number}"))
            .collect()
    };
    // What an action that makes no change leaves as it is of the causal
    // groups: each, and whether one was to hold more than its most.
    let groups_kept = || -> Vec<String> {
        let mut kept = groups_but(&[]);
        if grouped {
            kept.push("crowded".to_string());
        }
        kept
    };
    let unchanged = |kept: Vec<String>| -> String {
        if kept.is_empty() {
            String::new()
        } else {
            format!("    /\\ UNCHANGED <<{}>>\n", kept.join(", "))
        }
    };
    // No action is taken once the search has ended at a bound.
    let mut running = String::from("/\\ ~cut\n    ");
    if followed {
        running.push_str("/\\ ~full\n    ");
    }
    if parts.pooled() {
        running.push_str("/\\ ~spent\n    ");
    }
    if grouped {
        running.push_str("/\\ ~crowded\n    ");
    }
    let mut actions = Vec::new();
    for instance in parts.instances {
        let number = instance.number;
        let outs: Vec<String> = parts
            .wires
            .iter()
            .filter(|wire| wire.from + 1 == number)
            .map(|wire| {
                let to = parts.names[wire.to];
                let sent = if wire.instances {
                    format!("SentInstanceTo(m{number}_told'.called, {})", tla_string(to))
                } else {
                    format!(
                        "SentTo(m{number}_told'.called, {})",
                        tla_string(&format!("#{to}"))
                    )
                };
                format!(
                    "![{}] = @ \\o {sent}",
                    wire_name(&parts.sessions[wire.from], to)
                )
            })
            .collect();
        let put = if outs.is_empty() {
            "    /\\ UNCHANGED <<wires, cut>>\n".to_string()
        } else {
            format!(
                "    /\\ LET p_put == [wires EXCEPT\n                {}]\n       \
                 IN  IF \\E p_w \\in DOMAIN p_put : Len(p_put[p_w]) > WireMost\n           \
                 THEN (cut' = TRUE /\\ wires' = wires)\n           \
                 ELSE (cut' = cut /\\ wires' = p_put)\n",
                outs.join(",\n                ")
            )
        };
        // The journals the member keeps that a member follows, by their
        // numbers: one journal, held once for each follower, so each holds
        // as many entries as the first.
        let kept: Vec<usize> = parts
            .journals
            .iter()
            .enumerate()
            .filter(|(_, journal)| parts.first(journal.kept_by) == number)
            .map(|(at, _)| at + 1)
            .collect();
        let (say, said) = match kept.first() {
            None => (String::new(), String::new()),
            Some(first) => {
                let own: Vec<String> = kept.iter().map(|at| format!("jvars{at}")).collect();
                let grown: Vec<String> = kept
                    .iter()
                    .map(|at| {
                        format!(
                            "j{at}_journal' = j{at}_journal \\o Entries(Len(j{at}_journal), \
                             Len(p_said)) /\\ j{at}_carried' = j{at}_carried \\o p_said /\\ \
                             J{at}!Extend"
                        )
                    })
                    .collect();
                (
                    format!(
                        "    /\\ LET p_said == Said(m{number}_told'.called)\n       \
                         IN  IF p_said = <<>>\n           \
                         THEN UNCHANGED <<{own}, full>>\n           \
                         ELSE IF Len(j{first}_journal) + Len(p_said) > JournalMost\n                \
                         THEN (full' = TRUE /\\ UNCHANGED <<{own}>>)\n                \
                         ELSE (full' = full /\\ {grown})\n",
                        own = own.join(", "),
                        grown = grown.join(" /\\ ")
                    ),
                    format!(
                        "\\* Each fact the step says is an entry of its journal \
                         ({service}!Extend);\n\
                         \\* where the journal would then hold more than JournalMost, the search \
                         ends\n\
                         \\* there.\n"
                    ),
                )
            }
        };
        // The causal groups the member makes changes in, by their numbers,
        // each with the routes its sends of the group's changes go to.
        let made: Vec<(usize, String)> = parts
            .groups
            .iter()
            .enumerate()
            .filter_map(|(at, group)| {
                group
                    .authors
                    .iter()
                    .find(|(author, _)| parts.first(**author) == number)
                    .map(|(_, routes)| {
                        let routes: Vec<String> = routes
                            .iter()
                            .map(|route| tla_string(route.as_str()))
                            .collect();
                        (at + 1, routes.join(", "))
                    })
            })
            .collect();
        let (make, makes) = if made.is_empty() {
            (String::new(), String::new())
        } else {
            let lets: Vec<String> = made
                .iter()
                .map(|(at, routes)| {
                    format!("p_made{at} == SentAmong(m{number}_told'.called, {{{routes}}})")
                })
                .collect();
            let over: Vec<String> = made
                .iter()
                .map(|(at, _)| format!("Len(g{at}_log) + Len(p_made{at}) > GroupMost"))
                .collect();
            let own: Vec<String> = made.iter().map(|(at, _)| format!("gvars{at}")).collect();
            let grown: Vec<String> = made
                .iter()
                .map(|(at, _)| {
                    format!(
                        "(IF p_made{at} = <<>> THEN UNCHANGED gvars{at} ELSE (g{at}_carried' = \
                         g{at}_carried \\o p_made{at} /\\ G{at}!Make({number}, Len(p_made{at}))))"
                    )
                })
                .collect();
            (
                format!(
                    "    /\\ LET {}\n       \
                     IN  IF {}\n           \
                     THEN (crowded' = TRUE /\\ UNCHANGED <<{}>>)\n           \
                     ELSE (crowded' = crowded /\\ {})\n",
                    lets.join("\n           "),
                    over.join(" \\/ "),
                    own.join(", "),
                    grown.join(" /\\ ")
                ),
                format!(
                    "\\* Each change the step makes in a causal group, a send by a binding of\n\
                     \\* `delivery: causal`, is a change of the group ({causal}!Make); where the\n\
                     \\* group would then hold more than GroupMost, the search ends there.\n"
                ),
            )
        };
        let mut left = if kept.is_empty() {
            journals_kept()
        } else {
            journals_but(&kept)
        };
        left.extend(links_but(&[]));
        let numbers: Vec<usize> = made.iter().map(|(at, _)| *at).collect();
        left.extend(if made.is_empty() {
            groups_kept()
        } else {
            groups_but(&numbers)
        });
        left.extend(others(&[number]));
        left.extend(parts.families_kept(None, true));
        // A dormant session of a family takes no step (S2).
        let open = instance.family.map_or_else(String::new, |(family, index)| {
            format!("/\\ f{family}[{index}] # <<>>\n    ")
        });
        text.push_str(&format!(
            "\\* A step of `{}`: one of its interpreter's, or a delayed send of its own\n\
             \\* coming due. What the step sends a member goes onto the wire to it; where\n\
             \\* a wire would then hold more than WireMost, the search ends there.\n\
             {said}{makes}\
             Step{number} ==\n    \
             {running}\
             {open}\
             /\\ (M{number}!PStep \\/ M{number}!PDueAny)\n\
             {put}{say}{make}{}\n",
            instance.name,
            unchanged(left)
        ));
        actions.push(format!("Step{number}"));
        if instance.family.is_none() && !instance.env.is_empty() {
            let mut kept = vec!["wires".to_string(), "cut".to_string()];
            kept.extend(journals_kept());
            kept.extend(links_but(&[]));
            kept.extend(groups_kept());
            kept.extend(others(&[number]));
            kept.extend(parts.families_kept(None, true));
            text.push_str(&format!(
                "\\* An event comes to `{}` from its environment.\n\
                 Arrive{number} ==\n    \
                 {running}\
                 /\\ \\E p_e \\in Env{number} : M{number}!PArrive(p_e)\n\
                 {}\n",
                instance.name,
                unchanged(kept)
            ));
            actions.push(format!("Arrive{number}"));
        }
        if instance.children {
            let mut kept = vec!["wires".to_string(), "cut".to_string()];
            kept.extend(journals_kept());
            kept.extend(links_but(&[]));
            kept.extend(groups_kept());
            kept.extend(others(&[number]));
            kept.extend(parts.families_kept(None, true));
            text.push_str(&format!(
                "\\* A step inside `{}`, of a child its <invoke>s start or between it and\n\
                 \\* one, which puts nothing on a wire (docs/adr/0214, the amendment of\n\
                 \\* 2026-12-09, S27).\n\
                 Inside{number} ==\n    \
                 {running}\
                 {open}\
                 /\\ M{number}!{INSIDE}\n\
                 {}\n",
                instance.name,
                unchanged(kept)
            ));
            actions.push(format!("Inside{number}"));
        }
    }
    // docs/adr/0214, the amendment of 2026-12-09, S3, S4: an event from
    // outside comes to a family as an event from a peer does, and the
    // environment opens an instance of an open machine.
    for (member, family) in parts.families.iter().enumerate() {
        let Some(family) = family else {
            continue;
        };
        let k = member + 1;
        let first = parts.first(member);
        if family.keyed == Keyed::Opened {
            let mut left = vec!["wires".to_string(), "cut".to_string()];
            left.extend(journals_kept());
            left.extend(links_but(&[]));
            left.extend(groups_kept());
            left.extend(others(&[]));
            left.extend(parts.families_kept(Some(member), true));
            text.push_str(&format!(
                "\\* The environment opens an instance of `{}`: the least dormant one.\n\
                 OpenFamily{k} ==\n    \
                 {running}\
                 /\\ Dormant{k} # {{}}\n    \
                 /\\ f{k}' = [f{k} EXCEPT ![Least{k}] = <<Least{k}>>]\n\
                 {}\n",
                parts.names[member],
                unchanged(left)
            ));
            actions.push(format!("OpenFamily{k}"));
        }
        if parts.instances[first - 1].env.is_empty() {
            continue;
        }
        let mut kept = vec!["wires".to_string(), "cut".to_string()];
        kept.extend(journals_kept());
        kept.extend(links_but(&[]));
        kept.extend(groups_kept());
        kept.extend(others(&parts.numbers(member)));
        let arrives = match family.keyed {
            Keyed::Opened => {
                kept.extend(parts.families_kept(None, true));
                format!(
                    "/\\ \\E p_j \\in Sessions{k} :\n           \
                     /\\ f{k}[p_j] # <<>>\n           \
                     /\\ ~Ended{k}(p_j)\n           \
                     /\\ \\E p_e \\in Env{first} : Give{k}(p_j, p_e)\n"
                )
            }
            _ => {
                kept.extend(parts.families_kept(Some(member), false));
                format!(
                    "/\\ \\E p_e \\in Env{first} : Into{k}(p_e, {})\n",
                    parts.key(member, "p_e", None)
                )
            }
        };
        text.push_str(&format!(
            "\\* An event comes to `{}` from its environment, to the session of its key\n\
             \\* or to an instance the environment opened.\n\
             ArriveFamily{k} ==\n    \
             {running}\
             {arrives}\
             {}\n",
            parts.names[member],
            unchanged(kept)
        ));
        actions.push(format!("ArriveFamily{k}"));
    }
    for wire in parts.wires {
        let from = wire.from + 1;
        let to = parts.receiver(wire.to);
        let sender = &parts.sessions[wire.from];
        let name = wire_name(sender, parts.names[wire.to]);
        let (order, places) = if wire.ordered {
            (
                "in the order sent, as its binding declares (`ordering: required`)",
                format!("{{1}} \\cap DOMAIN wires[{name}]"),
            )
        } else {
            (
                "in any order, its binding declaring none",
                format!("DOMAIN wires[{name}]"),
            )
        };
        let mut kept = vec!["cut".to_string()];
        kept.extend(journals_kept());
        kept.extend(links_but(&[]));
        kept.extend(groups_kept());
        let carried = format!("Carried(wires[{name}][p_i])");
        let (arrives, said) = if wire.instances {
            instance_delivery(parts, wire, &name, &mut kept, &others)
        } else if parts.families[wire.to].is_some() {
            kept.extend(others(&parts.numbers(wire.to)));
            kept.extend(parts.families_kept(Some(wire.to), false));
            (
                format!(
                    "Into{}({}, {})",
                    wire.to + 1,
                    parts.delivered(&carried, wire.from),
                    parts.key(wire.to, &carried, Some(wire.from))
                ),
                "the\n\\* event is the receiver's Arrive of it".to_string(),
            )
        } else {
            kept.extend(others(&parts.numbers(wire.to)));
            kept.extend(parts.families_kept(None, true));
            (
                format!("M{to}!PArrive({})", parts.delivered(&carried, wire.from)),
                "the\n\\* event is the receiver's Arrive of it".to_string(),
            )
        };
        text.push_str(&format!(
            "\\* A delivery off the wire from `{sender}` to `{}`, {order}: {said}.\n\
             Deliver{from}to{to} ==\n    \
             {running}\
             /\\ \\E p_i \\in {places} :\n           \
             /\\ {arrives}\n           \
             /\\ wires' = [wires EXCEPT ![{name}] = Without(@, p_i)]\n\
             {}\n",
            parts.names[wire.to],
            unchanged(kept)
        ));
        actions.push(format!("Deliver{from}to{to}"));
        if !wire.durable {
            let mut kept = vec!["cut".to_string()];
            kept.extend(journals_kept());
            kept.extend(links_but(&[]));
            kept.extend(groups_kept());
            kept.extend(others(&[]));
            kept.extend(parts.families_kept(None, true));
            text.push_str(&format!(
                "\\* The wire from `{sender}` to `{}` drops an event it holds: its binding\n\
                 \\* does not declare `receipt: durable`.\n\
                 Lose{from}to{to} ==\n    \
                 {running}\
                 /\\ \\E p_i \\in DOMAIN wires[{name}] :\n           \
                 wires' = [wires EXCEPT ![{name}] = Without(@, p_i)]\n\
                 {}\n",
                parts.names[wire.to],
                unchanged(kept)
            ));
            actions.push(format!("Lose{from}to{to}"));
        }
    }
    for (at, journal) in parts.journals.iter().enumerate() {
        let number = at + 1;
        let (of, by) = (
            parts.first(journal.kept_by),
            parts.receiver(journal.followed_by),
        );
        let mut kept = vec!["wires".to_string(), "cut".to_string(), "full".to_string()];
        kept.extend(journals_but(&[number]));
        kept.extend(links_but(&[]));
        kept.extend(groups_kept());
        kept.extend(others(&parts.numbers(journal.followed_by)));
        let carried = format!("Carried(Head(j{number}_carried))");
        let arrives = if parts.families[journal.followed_by].is_some() {
            kept.extend(parts.families_kept(Some(journal.followed_by), false));
            format!(
                "Into{}({carried}, {})",
                journal.followed_by + 1,
                parts.key(journal.followed_by, &carried, None)
            )
        } else {
            kept.extend(parts.families_kept(None, true));
            format!("M{by}!PArrive({carried})")
        };
        text.push_str(&format!(
            "\\* `{}` takes the next entry of the journal of `{}`: in the order said, each\n\
             \\* once and none passed ({service}!Take). The entry is its Arrive of the event\n\
             \\* the fact was said with.\n\
             Take{by}of{of} ==\n    \
             {running}\
             /\\ J{number}!Take\n    \
             /\\ {arrives}\n    \
             /\\ j{number}_carried' = Tail(j{number}_carried)\n\
             {}\n",
            parts.names[journal.followed_by],
            parts.names[journal.kept_by],
            unchanged(kept)
        ));
        actions.push(format!("Take{by}of{of}"));
    }
    // docs/adr/0214, the amendment of 2026-12-09: each step of a link's model
    // that posts the member an event is the member's Arrive of it, with a
    // value its exploration names; one no transition of the member takes is
    // posted to no one.
    for (link, instance) in parts.links.iter().zip(parts.channels) {
        let number = instance.number;
        let at = parts.first(link.member);
        let member = parts.names[link.member];
        let alias = &link.alias;
        let mut kept = vec!["wires".to_string(), "cut".to_string()];
        kept.extend(journals_kept());
        kept.extend(links_but(&[number]));
        kept.extend(groups_kept());
        kept.extend(others(&[at]));
        kept.extend(parts.families_kept(None, true));
        let kept = unchanged(kept);
        let arrival = |name: &str, event: &str| -> String {
            if link.values.contains_key(event) {
                format!("\\E p_e \\in Link{number}{name} : M{at}!PArrive(p_e)")
            } else {
                format!("UNCHANGED mvars{at}")
            }
        };
        let (host, by) = opening(number, link.listeners);
        text.push_str(&format!(
            "\\* The host of the link `{alias}` opens an instance of it ({channel}!{by}):\n\
             \\* the record it posts is `{member}`'s Arrive of `{}`.\n\
             Open{number} ==\n    \
             {running}\
             /\\ {host}\n    \
             /\\ {}\n\
             {kept}\n",
            link.opened,
            arrival("Opened", &link.opened)
        ));
        actions.push(format!("Open{number}"));
        for (place, row) in link.rows.iter().enumerate() {
            let r = place + 1;
            let posted = if link.values.contains_key(row) {
                format!(
                    "IF Len(k{number}_posted'[p_i]) > Len(k{number}_posted[p_i])\n              \
                     THEN {}\n              \
                     ELSE UNCHANGED mvars{at}",
                    arrival(&format!("Row{r}"), row)
                )
            } else {
                format!("UNCHANGED mvars{at}")
            };
            text.push_str(&format!(
                "\\* The host hands on a frame of an instance of `{alias}` as the event of\n\
                 \\* its row `{row}` ({channel}!Deliver): `{member}`'s Arrive of it while the\n\
                 \\* instance is open. A frame of an instance that is closed is discarded\n\
                 \\* (DiscardStale) and arrives nowhere, and so does one of a row no\n\
                 \\* transition takes.\n\
                 Hear{number}Row{r} ==\n    \
                 {running}\
                 /\\ \\E p_i \\in K{number}!Instances :\n           \
                 /\\ K{number}!Deliver(p_i, \"row\")\n           \
                 /\\ {posted}\n\
                 {kept}\n"
            ));
            actions.push(format!("Hear{number}Row{r}"));
        }
        let closing = link.closed.as_deref().map_or_else(
            || format!("UNCHANGED mvars{at}"),
            |closed| arrival("Closed", closed),
        );
        if let Some(refused) = &link.refused {
            let posted = if link.values.contains_key(refused) {
                format!(
                    "IF Len(k{number}_posted'[p_i]) > Len(k{number}_posted[p_i])\n              \
                     THEN {}\n              \
                     ELSE UNCHANGED mvars{at}",
                    arrival("Refused", refused)
                )
            } else {
                format!("UNCHANGED mvars{at}")
            };
            text.push_str(&format!(
                "\\* The host hands on a refusal of a frame of an instance of `{alias}`\n\
                 \\* ({channel}!Deliver): `{member}`'s Arrive of `{refused}` while the instance\n\
                 \\* is open, which stays open. Of a link whose header can be refused\n\
                 \\* (its RefusalKeepsOpen FALSE) the refusal of a header says the instance\n\
                 \\* closes and nothing more of it is handed on; the host closes it (End{number}).\n\
                 Refuse{number} ==\n    \
                 {running}\
                 /\\ \\E p_i \\in K{number}!Instances : \\E p_w \\in K{number}!Refusals :\n           \
                 /\\ K{number}!Deliver(p_i, p_w)\n           \
                 /\\ {posted}\n\
                 {kept}\n"
            ));
            actions.push(format!("Refuse{number}"));
        }
        text.push_str(&format!(
            "\\* The host closes an instance of `{alias}`, for its peer or of its own\n\
             \\* ({channel}!HostClose): the close it posts is `{member}`'s Arrive of it.\n\
             End{number} ==\n    \
             {running}\
             /\\ \\E p_i \\in K{number}!Instances : \\E p_c \\in K{number}!Causes :\n           \
             K{number}!HostClose(p_i, p_c)\n    \
             /\\ {closing}\n\
             {kept}\n"
        ));
        actions.push(format!("End{number}"));
    }
    // docs/adr/0214, D6: a change another member made in a causal group comes
    // to each reader as the event its send carried, with its maker's address
    // for its origin where the events carry one (the amendment of 2026-12-09,
    // S14). No member of a group is a family, so each is one session.
    for (at, group) in parts.groups.iter().enumerate() {
        let number = at + 1;
        let carried = format!("Carried(g{number}_carried[p_i])");
        for reader in group.readers() {
            let by = parts.first(reader);
            let given = match parts.carriage {
                Carriage::Bare => carried.clone(),
                Carriage::Originated => {
                    let arms: Vec<String> = group
                        .authors
                        .keys()
                        .filter(|author| **author != reader)
                        .map(|&author| {
                            let session = parts.first(author) - 1;
                            format!(
                                "g{number}_log[p_i].author = {} -> {}",
                                session + 1,
                                parts.delivered(&carried, session)
                            )
                        })
                        .collect();
                    format!("CASE {}", arms.join(" [] "))
                }
            };
            let mut kept = vec![
                "wires".to_string(),
                "cut".to_string(),
                format!("g{number}_carried"),
            ];
            kept.extend(journals_kept());
            kept.extend(links_but(&[]));
            kept.extend(groups_but(&[number]));
            kept.push("crowded".to_string());
            kept.extend(others(&[by]));
            kept.extend(parts.families_kept(None, true));
            text.push_str(&format!(
                "\\* A change another member made in the causal group `{}` comes to `{}`:\n\
                 \\* once, after each change its maker had delivered ({causal}!Deliver). It is\n\
                 \\* the reader's Arrive of the event the change was sent with.\n\
                 Group{number}to{by} ==\n    \
                 {running}\
                 /\\ \\E p_i \\in DOMAIN g{number}_log :\n           \
                 /\\ G{number}!Deliver({by}, p_i)\n           \
                 /\\ M{by}!PArrive({given})\n\
                 {}\n",
                group.name,
                parts.names[reader],
                unchanged(kept)
            ));
            actions.push(format!("Group{number}to{by}"));
        }
    }
    let conjoined = |of: &dyn Fn(&Instance) -> Option<String>| -> String {
        parts
            .instances
            .iter()
            .filter_map(of)
            .collect::<Vec<_>>()
            .join(" /\\ ")
    };
    let mut starts = parts
        .instances
        .iter()
        .map(|instance| format!("    /\\ M{}!PInit\n", instance.number))
        .collect::<Vec<_>>()
        .concat();
    starts.push_str("    /\\ wires = [p_w \\in WireNames |-> <<>>]\n    /\\ cut = FALSE\n");
    for number in 1..=parts.journals.len() {
        starts.push_str(&format!(
            "    /\\ J{number}!Init\n    /\\ j{number}_carried = <<>>\n"
        ));
    }
    if followed {
        starts.push_str("    /\\ full = FALSE\n");
    }
    for instance in parts.channels {
        starts.push_str(&format!("    /\\ K{}!Init\n", instance.number));
    }
    // Every session of a family starts dormant (S2).
    for (at, family) in parts.families.iter().enumerate() {
        if family.is_some() {
            let k = at + 1;
            starts.push_str(&format!("    /\\ f{k} = [p_j \\in Sessions{k} |-> <<>>]\n"));
        }
    }
    if parts.pooled() {
        starts.push_str("    /\\ spent = FALSE\n");
    }
    for number in 1..=parts.groups.len() {
        starts.push_str(&format!(
            "    /\\ G{number}!Init\n    /\\ g{number}_carried = <<>>\n"
        ));
    }
    if grouped {
        starts.push_str("    /\\ crowded = FALSE\n");
    }
    let mut all: Vec<String> = others(&[]);
    all.extend(["wires".to_string(), "cut".to_string()]);
    all.extend(journals_kept());
    all.extend(links_but(&[]));
    all.extend(parts.families_kept(None, true));
    all.extend(groups_kept());
    text.push_str(&format!(
        "ProductInit ==\n{starts}\n\
         ProductNext ==\n{}\n\n\
         productVars == <<{}>>\n\n\
         {SPEC} == ProductInit /\\ [][ProductNext]_productVars\n\n\
         \\* No queue of a member is given more than its capacity, past which its\n\
         \\* model is not Appendix D's (docs/adr/0156, D17).\n\
         {NO_OVERFLOW} == {}\n\n",
        actions
            .iter()
            .map(|action| format!("    \\/ {action}"))
            .collect::<Vec<_>>()
            .join("\n"),
        all.join(", "),
        conjoined(&|instance: &Instance| Some(if instance.children {
            format!(
                "M{0}!{NO_OVERFLOW} /\\ M{0}!{COPIES_NO_OVERFLOW}",
                instance.number
            )
        } else {
            format!("M{}!{NO_OVERFLOW}", instance.number)
        }))
    ));
    for instance in parts.instances.iter().filter(|instance| instance.most > 0) {
        text.push_str(&format!(
            "\\* Fewer than the most events have arrived at `{}`, from its environment\n\
             \\* and off its wires alike.\n\
             {WITHIN_MOST}{} == M{}!{WITHIN_MOST}\n\n",
            instance.name, instance.number, instance.number
        ));
    }
    if !parts.wires.is_empty() {
        text.push_str(&format!(
            "\\* No step was to put on a wire more than it holds.\n\
             {WITHIN_WIRES} == ~cut\n\n"
        ));
    }
    if followed {
        text.push_str(&format!(
            "\\* No step was to say into a journal more entries than it holds.\n\
             {WITHIN_JOURNALS} == ~full\n\n"
        ));
    }
    if parts.pooled() {
        text.push_str(&format!(
            "\\* No event came to a pool whose sessions in the product all serve a key of\n\
             \\* their own.\n\
             {WITHIN_SESSIONS} == ~spent\n\n"
        ));
    }
    if grouped {
        text.push_str(&format!(
            "\\* No step was to make in a causal group more changes than it holds.\n\
             {WITHIN_GROUPS} == ~crowded\n\n"
        ));
    }
    if parts.instances.iter().any(|instance| instance.cuts) {
        text.push_str(&format!(
            "\\* No step of a member is withheld because what it would compute leaves\n\
             \\* TLC's integers: a run that finds one that is shows the search reached the\n\
             \\* bound {INTEGER_RANGE} (docs/adr/0156, D17).\n\
             {WITHIN_INTEGER_RANGE} == {}\n\n",
            conjoined(&|instance: &Instance| instance
                .cuts
                .then(|| format!("M{}!{WITHIN_INTEGER_RANGE}", instance.number)))
        ));
    }
    if parts.instances.iter().any(|instance| instance.children) {
        text.push_str(&format!(
            "\\* No member withheld a hand-off to a child: a run that finds one that did\n\
             \\* shows the search reached the bound {HAND_OFF_BOUND} (docs/adr/0214, the\n\
             \\* amendment of 2026-12-09, S25).\n\
             {WITHIN_HAND_OFFS} == {}\n\n",
            conjoined(&|instance: &Instance| instance
                .children
                .then(|| format!("M{}!{WITHIN_HAND_OFFS}", instance.number)))
        ));
    }
    if parts.progress {
        text.push_str(&progress_text(parts));
    }
    text.push_str(parts.statements);
    text.push_str("====\n");
    text
}

/// Of the family of the member at `member`, whose sessions each count the
/// events that come to them, the formula that a wire or a journal holds an
/// event for a session that has come to the most while it runs, so the event
/// is withheld (docs/adr/0214, the amendment of 2026-12-09, S3), with what
/// it is written with; none where no wire or journal brings the family an
/// event or its sessions count none.
fn withheld_of_family(parts: &Parts<'_>, member: usize, family: &FamilyText) -> Option<String> {
    let k = member + 1;
    let numbers = parts.numbers(member);
    if parts.instances[numbers[0] - 1].most == 0 || family.keyed == Keyed::Opened {
        return None;
    }
    let mut held: Vec<String> = parts
        .wires
        .iter()
        .filter(|wire| wire.to == member)
        .map(|wire| {
            let name = wire_name(&parts.sessions[wire.from], parts.names[wire.to]);
            let key = parts.key(
                member,
                &format!("Carried(wires[{name}][p_i])"),
                Some(wire.from),
            );
            format!("\\E p_i \\in DOMAIN wires[{name}] : Stuck{k}({key})")
        })
        .collect();
    held.extend(
        parts
            .journals
            .iter()
            .enumerate()
            .filter(|(_, journal)| journal.followed_by == member)
            .map(|(at, _)| {
                let number = at + 1;
                let key = parts.key(member, &format!("Carried(Head(j{number}_carried))"), None);
                format!("(j{number}_carried # <<>> /\\ Stuck{k}({key}))")
            }),
    );
    if held.is_empty() {
        return None;
    }
    let full: Vec<String> = numbers
        .iter()
        .enumerate()
        .map(|(at, number)| {
            format!(
                "p_j = {} -> (~M{number}!{WITHIN_MOST} /\\ m{number}_phase = \"loop\")",
                at + 1
            )
        })
        .collect();
    Some(format!(
        "\\* Whether the session p_j of `{}` has come to the most events while it runs.\n\
         Full{k}(p_j) ==\n    \
         CASE {}\n\n\
         \\* Whether the session that serves the key p_k withholds what comes to it.\n\
         Stuck{k}(p_k) == \\E p_j \\in Sessions{k} : f{k}[p_j] = <<p_k>> /\\ Full{k}(p_j)\n\n\
         \\* The count of a session of `{}` withholds an event a wire or a journal holds\n\
         \\* for it.\n\
         WithheldFamily{k} ==\n{}\n\n",
        parts.names[member],
        full.join("\n      [] "),
        parts.names[member],
        held.iter()
            .map(|one| format!("    \\/ {one}"))
            .collect::<Vec<_>>()
            .join("\n")
    ))
}

/// What the product's module states for its progress guarantees
/// (docs/adr/0214, D6): the specification with what they are judged with
/// ([`owed`]), and, where the search has a bound, the formula a behaviour
/// that ends at one satisfies, of which a progress guarantee says nothing
/// (docs/adr/0115, D15).
fn progress_text(parts: &Parts<'_>) -> String {
    let mut text = String::from(
        "\\* What a progress guarantee of the product is judged with (docs/adr/0214, D6).\n\
         \\* Each member is owed what it is owed alone: its interpreter is not starved,\n\
         \\* and each delayed send of it comes due. A wire is owed what its binding\n\
         \\* promises and no more: one that declares no `receipt: durable` may hold or\n\
         \\* drop an event for ever.\n",
    );
    let mut fair = Vec::new();
    for instance in parts.instances {
        let number = instance.number;
        // A dormant session of a family is owed no step (docs/adr/0214, the
        // amendment of 2026-12-09, S2).
        // A member with children is owed its step where nothing below it
        // works or waits for a hand-off, and the steps inside it are owed
        // theirs (docs/adr/0214, the amendment of 2026-12-09, S26).
        let step_enabled = if instance.children {
            STEP_ENABLED
        } else {
            "StepEnabled"
        };
        let enabled = match instance.family {
            Some((family, index)) => {
                format!("f{family}[{index}] = <<>> \\/ ~M{number}!{step_enabled}")
            }
            None => format!("~M{number}!{step_enabled}"),
        };
        fair.push(format!(
            "([]<>({enabled}) \\/ []<><<M{number}!PStep>>_mvars{number})"
        ));
        fair.push(format!("M{number}!TimeGoesOn"));
        if instance.children {
            fair.push(format!("M{number}!{CHILDREN_FAIR}"));
        }
    }
    for wire in parts.wires.iter().filter(|wire| wire.durable) {
        let (from, to) = (wire.from + 1, parts.receiver(wire.to));
        let name = wire_name(&parts.sessions[wire.from], parts.names[wire.to]);
        text.push_str(&format!(
            "\\* The wire from `{}` to `{}` delivers the event it has held longest: its\n\
             \\* binding declares `receipt: durable`, which promises that what is sent comes\n\
             \\* to be kept (DurableReceipt.tla's Delivered, under its Fair). So each event\n\
             \\* it holds is delivered, whatever order it delivers in.\n\
             Oldest{from}to{to} == Deliver{from}to{to} /\\ wires'[{name}] = Tail(wires[{name}])\n\n",
            parts.sessions[wire.from],
            parts.names[wire.to]
        ));
        fair.push(format!("WF_productVars(Oldest{from}to{to})"));
    }
    for journal in parts.journals {
        text.push_str(&format!(
            "\\* `{}` goes on taking the entries of the journal of `{}`, as a follower\n\
             \\* of a journal does (EventJournal.tla's Followed, under its Fair).\n",
            parts.names[journal.followed_by], parts.names[journal.kept_by]
        ));
        fair.push(format!(
            "WF_productVars(Take{}of{})",
            parts.receiver(journal.followed_by),
            parts.first(journal.kept_by)
        ));
    }
    for (at, group) in parts.groups.iter().enumerate() {
        let number = at + 1;
        for reader in group.readers() {
            text.push_str(&format!(
                "\\* `{}` goes on taking the changes of the causal group `{}`, as a member of\n\
                 \\* one is given each by its group's retention and repair (CausalLayer.tla's\n\
                 \\* Delivered, under its fairness).\n",
                parts.names[reader], group.name
            ));
            fair.push(format!(
                "WF_productVars(Group{number}to{})",
                parts.first(reader)
            ));
        }
    }
    text.push_str(&format!(
        "{LIVE_SPEC} ==\n    /\\ {SPEC}\n{}\n\n",
        fair.iter()
            .map(|condition| format!("    /\\ {condition}"))
            .collect::<Vec<_>>()
            .join("\n")
    ));
    if !parts.bounded {
        return text;
    }
    let mut ends = Vec::new();
    for instance in parts.instances {
        let number = instance.number;
        if instance.most > 0 || instance.cuts {
            ends.push(format!("M{number}!BoundReached"));
        } else if instance.children {
            // docs/adr/0214, the amendment of 2026-12-09, S25: a member's
            // hand-off to a child withheld is a bound of its own.
            ends.push(format!("<>[]~M{number}!{WITHIN_HAND_OFFS}"));
        }
        if instance.most == 0 || instance.family.is_some() {
            continue;
        }
        // What a wire to the member or a journal it follows holds for it.
        let mut held: Vec<String> = parts
            .wires
            .iter()
            .filter(|wire| parts.first(wire.to) == number)
            .map(|wire| {
                format!(
                    "wires[{}] # <<>>",
                    wire_name(&parts.sessions[wire.from], parts.names[wire.to])
                )
            })
            .collect();
        held.extend(
            parts
                .journals
                .iter()
                .enumerate()
                .filter(|(_, journal)| parts.first(journal.followed_by) == number)
                .map(|(at, _)| format!("j{}_carried # <<>>", at + 1)),
        );
        held.extend(
            parts
                .groups
                .iter()
                .enumerate()
                .filter(|(_, group)| {
                    group
                        .members
                        .iter()
                        .any(|member| parts.first(*member) == number && group.reads(*member))
                })
                .map(|(at, _)| {
                    let group = at + 1;
                    format!("(DOMAIN g{group}_log \\ g{group}_delivered[{number}]) # {{}}")
                }),
        );
        if held.is_empty() {
            continue;
        }
        text.push_str(&format!(
            "\\* The count of `{}` withholds an event a wire or a journal holds for it: the\n\
             \\* most events have come to it while it runs.\n\
             Withheld{number} ==\n    \
             /\\ ~M{number}!{WITHIN_MOST}\n    \
             /\\ m{number}_phase = \"loop\"\n    \
             /\\ ({})\n\n",
            instance.name,
            held.join(" \\/ ")
        ));
        ends.push(format!("<>[]Withheld{number}"));
    }
    for (member, family) in parts.families.iter().enumerate() {
        let Some(family) = family else {
            continue;
        };
        if let Some(withheld) = withheld_of_family(parts, member, family) {
            text.push_str(&withheld);
            ends.push(format!("<>[]WithheldFamily{}", member + 1));
        }
    }
    if !parts.wires.is_empty() {
        ends.push("<>[]cut".to_string());
    }
    if parts.pooled() {
        ends.push("<>[]spent".to_string());
    }
    if !parts.journals.is_empty() {
        ends.push("<>[]full".to_string());
    }
    if !parts.groups.is_empty() {
        ends.push("<>[]crowded".to_string());
    }
    text.push_str(&format!(
        "\\* The behaviour ends at a bound of the search: a member's own, as where it is\n\
         \\* judged alone; the count of a member that withholds what a wire or a journal\n\
         \\* holds for it; a wire or a journal at its most. Of such a behaviour a\n\
         \\* progress guarantee says nothing (docs/adr/0115, D15).\n\
         {BOUND_REACHED} ==\n{}\n\n",
        ends.iter()
            .map(|end| format!("    \\/ {end}"))
            .collect::<Vec<_>>()
            .join("\n")
    ));
    text
}

/// Why a condition of a deployment's properties that reads the `<data>`
/// `name` of no machine is refused: whichever way the properties are judged,
/// a condition reads each machine by its name.
pub(super) fn data_of_no_machine(name: &str) -> String {
    format!(
        "`{name}` is read of no machine: a condition of a deployment's properties reads a \
         <data> of a machine by the machine's name, as `<machine>.{name}`"
    )
}

/// Why a condition of a deployment's properties that calls `name` (`In`,
/// `sent`) of no machine is refused.
pub(super) fn call_of_no_machine(name: &str) -> String {
    format!(
        "{name}() of no machine: a condition of a deployment's properties reads a machine by \
         its name, as `<machine>.{name}(...)`"
    )
}

/// Why a condition of a deployment's properties that reads `_event` is
/// refused.
pub(super) const EVENT_OF_ONE_MACHINE: &str =
    "_event, which is of one machine's macrostep: a condition of a deployment's properties \
     reads each machine's last observation, its states, its data and what it sent";

/// One member as a condition reads it: its name, the record of the product
/// that holds its last observation and the one that holds the observation
/// before it, the words a refusal names it by, and what it holds.
pub(super) struct Reader<'a> {
    pub(super) name: &'a str,
    /// The record of each of the member's sessions, in the order of their
    /// indices: one, or one for each session of its family.
    pub(super) records: Vec<String>,
    pub(super) befores: Vec<String>,
    pub(super) whose: String,
    pub(super) world: World<'a>,
}

/// One condition of a guarantee of a deployment: the condition as a
/// guarantee of one machine holds it, and the members it reads, by their
/// places.
struct Stated {
    slot: Slot,
    read: BTreeSet<usize>,
}

/// That each member of `read`, by its place, has made the observation its
/// record `record` holds (`obs`, its last, or `before.observation`, the
/// one before): what a condition that reads them says nothing before. TRUE
/// of a condition that reads none.
fn made(read: &BTreeSet<usize>, numbers: &[usize], record: &str) -> String {
    if read.is_empty() {
        return "TRUE".to_string();
    }
    let each: Vec<String> = read
        .iter()
        .map(|member| format!("m{}_{record}.made", numbers[*member]))
        .collect();
    format!("({})", each.join(" /\\ "))
}

/// A guarantee of a deployment as the product states it: of each choice of
/// a session of each family it reads (docs/adr/0214, the amendment of
/// 2026-12-09, S6), joined by `joined`.
struct Statement<'a> {
    readers: &'a [Reader<'a>],
    /// The sessions of each member, by its place: their places in the
    /// product, in the order of their indices.
    sessions_of: &'a [Vec<usize>],
    place: &'a str,
    form: &'a PropertyForm,
    bound: Option<&'a str>,
    /// Each choice: the index of the session read of each member, by its
    /// place, among its family's sessions.
    choices: Vec<Vec<usize>>,
    /// ` /\ ` where the guarantee holds of every choice; ` \/ ` for a
    /// possibility, which holds where one of the sessions can come to it.
    joined: &'static str,
}

impl Statement<'_> {
    /// The guarantee's formula over its conditions `stated`, one of them
    /// replaced where `stronger` names it, or `None` with the refusal of a
    /// condition recorded.
    fn written(
        &self,
        stated: &[Stated],
        stronger: Option<(usize, &Expr)>,
        refusals: &mut Vec<String>,
    ) -> Option<String> {
        self.of_each_choice(stated, stronger, refusals, |texts, over| {
            formula(self.form, texts, over)
        })
    }

    /// The condition a possibility [`asked_from`] one is asked from, over its
    /// conditions `stated` as [`Statement::written`] reads them (docs/adr/0115,
    /// D9, the amendment of 2026-12-11).
    fn precondition(
        &self,
        stated: &[Stated],
        stronger: Option<(usize, &Expr)>,
        refusals: &mut Vec<String>,
    ) -> Option<String> {
        self.of_each_choice(stated, stronger, refusals, condition_asked_from)
    }

    /// What `of` writes over the conditions `stated` of each choice, one of
    /// them replaced where `stronger` names it, joined, or `None` with the
    /// refusal of a condition recorded.
    fn of_each_choice(
        &self,
        stated: &[Stated],
        stronger: Option<(usize, &Expr)>,
        refusals: &mut Vec<String>,
        of: impl Fn(&[String], &Over<'_>) -> String,
    ) -> Option<String> {
        let mut each = Vec::with_capacity(self.choices.len());
        for chosen in &self.choices {
            let numbers: Vec<usize> = self
                .sessions_of
                .iter()
                .zip(chosen)
                .map(|(own, session)| own[*session] + 1)
                .collect();
            let mut texts = Vec::with_capacity(stated.len());
            for (index, one) in stated.iter().enumerate() {
                let expr = match stronger {
                    Some((at, expr)) if at == index => expr,
                    _ => &one.slot.expr,
                };
                texts.push(condition(
                    self.readers,
                    chosen,
                    self.place,
                    expr,
                    one.slot.previous,
                    &mut ReadOf::default(),
                    refusals,
                )?);
            }
            let observed: Vec<String> = stated
                .iter()
                .map(|one| made(&one.read, &numbers, "obs"))
                .collect();
            let before = made(&stated[0].read, &numbers, "before.observation");
            each.push(of(
                &texts,
                &Over {
                    made: &observed,
                    before: &before,
                    bound: self.bound,
                },
            ));
        }
        Some(match each.len() {
            1 => each.remove(0),
            _ => each
                .iter()
                .map(|one| format!("({one})"))
                .collect::<Vec<_>>()
                .join(self.joined),
        })
    }
}

/// Each choice of a session of each member of `families`, by their places:
/// the index of the session among its family's of each member, 0 of every
/// other member. One choice where `families` is empty.
fn choices(families: &[usize], sessions_of: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut all = vec![vec![0; sessions_of.len()]];
    for &member in families {
        all = all
            .into_iter()
            .flat_map(|chosen| {
                (0..sessions_of[member].len()).map(move |session| {
                    let mut next = chosen.clone();
                    next[member] = session;
                    next
                })
            })
            .collect();
    }
    all
}

/// What a condition of a guarantee of a deployment read of its members.
#[derive(Debug, Clone, Default)]
pub(super) struct ReadOf {
    /// The members read, by their places.
    pub(super) machines: BTreeSet<usize>,
    /// Each member of a JSON object of no schema read, with the place of the
    /// machine that holds the object (docs/adr/0163, "Amendment
    /// (2026-12-27)", V5).
    pub(super) members_read: Vec<(usize, MemberRead)>,
}

/// `expr`, a condition of a guarantee of a deployment, over the members'
/// last observations, or `None` with its refusal recorded; `read` is given
/// each member it reads, by its place. `previous`: whether it may read the
/// observation before a member's last (`<sce:step>`).
pub(super) fn condition(
    readers: &[Reader<'_>],
    chosen: &[usize],
    place: &str,
    expr: &Expr,
    previous: bool,
    read: &mut ReadOf,
    refusals: &mut Vec<String>,
) -> Option<String> {
    let mut scope = ProductScope {
        readers,
        chosen,
        outputs_read: 0,
        read: ReadOf::default(),
        previous_allowed: previous,
        inside_previous: false,
    };
    let translated = document_model::translate(expr, &mut scope);
    read.machines.extend(scope.read.machines);
    read.members_read.extend(scope.read.members_read);
    match translated {
        // Unbracketed: the formula brackets the condition it holds.
        Ok(typed) if typed.ty == Ty::Bool => Some(typed.term.written().text),
        Ok(typed) => {
            refusals.push(format!("{place}: a condition that is {}", typed.ty.word()));
            None
        }
        Err(why) => {
            refusals.push(format!("{place}: {why}"));
            None
        }
    }
}

/// A condition of a deployment's property, as [`document_model::translate`]
/// reads it (docs/adr/0214, D8): each member by its name.
struct ProductScope<'a> {
    readers: &'a [Reader<'a>],
    /// The session of each member the condition reads, by the member's
    /// place: the index of the session among its family's, 0 of a member
    /// that is one session (docs/adr/0214, the amendment of 2026-12-09, S6).
    chosen: &'a [usize],
    /// How many outputs the condition has read, by `sent()` and
    /// `called()`: each binds a name of its own.
    outputs_read: usize,
    /// What it read of the members.
    read: ReadOf,
    /// Whether the condition may read the observation before a member's
    /// last (`<sce:step>`), and whether it reads inside `previous()` now.
    previous_allowed: bool,
    inside_previous: bool,
}

impl<'a> ProductScope<'a> {
    /// The observation of the member named `name` the condition reads now,
    /// its last or, inside `previous()`, the one before it; the condition
    /// is then one that reads the member.
    fn observed(&mut self, name: &str) -> Result<Observed<'a>, String> {
        let readers: &'a [Reader<'a>] = self.readers;
        let Some(at) = readers.iter().position(|reader| reader.name == name) else {
            let known: Vec<String> = readers
                .iter()
                .map(|reader| format!("`{}`", reader.name))
                .collect();
            return Err(format!(
                "`{name}` is no member of the product, whose members are {}",
                known.join(", ")
            ));
        };
        self.read.machines.insert(at);
        let reader = &readers[at];
        let session = self.chosen.get(at).copied().unwrap_or(0);
        Ok(Observed {
            world: &reader.world,
            record: if self.inside_previous {
                &reader.befores[session]
            } else {
                &reader.records[session]
            },
            whose: &reader.whose,
        })
    }
}

impl ProductScope<'_> {
    /// `Alias.name`, a variant of the enum the members that import one
    /// under `alias` import (docs/adr/0156, D17), read as a property of one
    /// of them reads it; none where `alias` names a member or no member
    /// imports an enum under it. Members that import two enums under one
    /// alias leave the variant of neither.
    fn variant(&self, alias: &str, name: &str) -> Option<Result<Typed<Tla>, String>> {
        if self.readers.iter().any(|reader| reader.name == alias) {
            return None;
        }
        let mut imported = self
            .readers
            .iter()
            .filter_map(|reader| reader.world.facts.enums.get(alias));
        let first = imported.next()?;
        if imported.any(|other| other != first) {
            return Some(Err(format!(
                "`{alias}` names two enums the members import, so `{alias}.{name}` is a \
                 variant of neither"
            )));
        }
        Some(super::variant_read(alias, first, name))
    }
}

impl Scope for ProductScope<'_> {
    type Var = Tla;

    fn ident(&mut self, name: &str) -> Result<Typed<Tla>, String> {
        Err(data_of_no_machine(name))
    }

    fn call(&mut self, callee: &Expr, args: &[Expr]) -> Result<Typed<Tla>, String> {
        match &callee.kind {
            ExprKind::Member { object, property }
                if matches!(property.text.as_str(), "In" | "sent" | "called") =>
            {
                let ExprKind::Ident(name) = &object.kind else {
                    return Err(format!(
                        "a call of {}() on what is no machine of the product",
                        property.text
                    ));
                };
                match property.text.as_str() {
                    "In" => {
                        let state = state_argument(args)?;
                        self.observed(name)?.state(state)
                    }
                    "sent" => {
                        let arguments = sent_arguments(args)?;
                        let observed = self.observed(name)?;
                        self.outputs_read += 1;
                        let bound = format!("sentOut{}", self.outputs_read);
                        observed.sent(arguments, &bound, self)
                    }
                    // docs/adr/0214, the amendment of 2026-12-14: the member's
                    // module gathers each call the product's conditions read
                    // of it (`calls_read_of`).
                    _ => {
                        let arguments = called_arguments(args)?;
                        let observed = self.observed(name)?;
                        self.outputs_read += 1;
                        let bound = format!("calledOut{}", self.outputs_read);
                        observed.called(arguments, &bound, self)
                    }
                }
            }
            ExprKind::Ident(name) if matches!(name.as_str(), "In" | "sent" | "called") => {
                Err(call_of_no_machine(name))
            }
            ExprKind::Ident(name) if name == "len" => super::length(args, self),
            ExprKind::Ident(name) if name == MEMBER_READ => {
                let (member, read) = super::json_member(args, self)?;
                let of = args
                    .first()
                    .and_then(|object| super::machine_named(object))
                    .and_then(|name| self.readers.iter().position(|reader| reader.name == name));
                if let Some(of) = of {
                    self.read.members_read.push((of, read));
                }
                Ok(member)
            }
            // docs/adr/0214, D8: each machine read inside it is read at the
            // observation before its own last.
            ExprKind::Ident(name) if name == "previous" => {
                if !self.previous_allowed {
                    return Err(PREVIOUS_OF_A_STEP.to_string());
                }
                if self.inside_previous {
                    return Err(PREVIOUS_INSIDE_PREVIOUS.to_string());
                }
                let [argument] = args else {
                    return Err(PREVIOUS_TAKES_ONE.to_string());
                };
                self.inside_previous = true;
                let translated = document_model::translate(argument, self);
                self.inside_previous = false;
                translated
            }
            _ => Err(
                "a call other than <machine>.In(), <machine>.sent(), <machine>.called(), \
                 previous(), len() and member(), which has no translation in a property of a \
                 deployment"
                    .to_string(),
            ),
        }
    }

    fn member(&mut self, object: &Expr, property: Option<&str>) -> Result<Typed<Tla>, String> {
        let ExprKind::Ident(name) = &object.kind else {
            // docs/adr/0156, D17: a field of a record a member publishes
            // (`left.slot.number`), read as a property of one machine reads
            // it.
            let Some(field) = property else {
                return Err("a computed member, which has no translation".to_string());
            };
            let read = document_model::translate(object, self)?;
            return super::field_of(read, field);
        };
        if name == "_event" {
            return Err(EVENT_OF_ONE_MACHINE.to_string());
        }
        let Some(field) = property else {
            return Err("a computed member, which has no translation".to_string());
        };
        if let Some(variant) = self.variant(name, field) {
            return variant;
        }
        self.observed(name)?.data(field, false)
    }

    fn string(&mut self, text: &str) -> Result<Typed<Tla>, String> {
        Err(format!(
            "the text '{text}', which a condition of a deployment's properties compares with \
             nothing: it reads no event's name"
        ))
    }

    // docs/adr/0156, D17: a string compared with a text a member publishes is
    // that text, and a value beyond the integers and the booleans is compared
    // as a property of one machine compares it, in the form the member's
    // model holds it.
    fn literal(&mut self, text: &str, against: &Ty) -> Result<Typed<Tla>, String> {
        match super::text_literal(text, against) {
            Some(read) => Ok(read),
            None => self.string(text),
        }
    }

    fn compare(
        &mut self,
        op: Comparison,
        l: Typed<Tla>,
        r: Typed<Tla>,
    ) -> Result<Typed<Tla>, String> {
        super::compared(op, l, r)
    }

    fn null(&mut self, against: &Ty) -> Result<Typed<Tla>, String> {
        super::absent(against)
    }

    fn needs_integers(&mut self) {
        // The product extends the value modules, and with them the integers.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::properties::{read_subject, Subject};
    use crate::formal::tlc::said;

    /// A document of the fixture the properties judge is run on.
    fn fixture(name: &str) -> PathBuf {
        Path::new(crate::PACKAGE_DIR)
            .join("tests/fixtures/formal_properties")
            .join(name)
    }

    /// The documents of a deployment of the fixture: its properties
    /// `properties`, read with the exploration `exploration`.
    fn deployed(properties: &str, exploration: &str) -> Documents {
        match read_subject(
            &fixture(properties),
            &fixture(exploration),
            crate::formal::document_model::Reading::default(),
        ) {
            Ok(Subject::Deployment(documents)) => *documents,
            Ok(Subject::Machine(_)) => panic!("the documents of a deployment"),
            Err(refused) => panic!("the documents are read: {refused:?}"),
        }
    }

    /// The fixture's deployment of two desks and the ledger they ask, with
    /// its properties, read with the exploration `exploration`.
    fn holders(exploration: &str) -> Documents {
        deployed("holders_properties.scxml", exploration)
    }

    /// The fixture's deployment judged by the properties whose body is
    /// `body`, in place of its own.
    fn judged_by(body: &str) -> Documents {
        rewritten(
            holders("holders_exploration.scxml"),
            "holders_properties",
            "holders_deploy.yaml",
            body,
        )
    }

    /// `documents` with their properties, named `name` and of the
    /// deployment `deployment`, holding `body` in place of what they hold.
    fn rewritten(mut documents: Documents, name: &str, deployment: &str, body: &str) -> Documents {
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="{name}">
            <sce:deployment src="{deployment}"/>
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
        let ForgeDocument::Properties(properties) = parsed else {
            panic!("a properties document");
        };
        documents.properties.model = properties;
        documents.properties.text = text;
        documents
    }

    /// One `<sce:always>` of the condition `cond`, written as an attribute.
    fn always(cond: &str) -> String {
        format!(r#"<sce:guarantee><sce:always req="HOLDERS-1" cond="{cond}"/></sce:guarantee>"#)
    }

    /// Every construct `write` finds no translation for in `documents`.
    fn untranslated(documents: &Documents) -> Vec<String> {
        match write(documents) {
            Err(FormalError::NoTranslation { refusals, .. }) => refusals,
            other => panic!("no translation, and not {other:?}"),
        }
    }

    /// Every problem `write` finds in what `documents` declare.
    fn undeclared(documents: &Documents) -> Vec<String> {
        match write(documents) {
            Err(FormalError::Declaration { problems, .. }) => problems,
            other => panic!("a declaration's problems, and not {other:?}"),
        }
    }

    /// docs/adr/0115, D15, "What a search keeps": a member's module holds
    /// the observation before its last, the history variable `before`,
    /// only where a guarantee of the product is an `<sce:step>`, the one
    /// form that reads it, and the product instantiates each member over
    /// the variables its module declares.
    /// Turns red if a member keeps it where no step of the product reads
    /// it, or loses it where one does.
    #[test]
    fn a_member_keeps_the_observation_before_only_where_a_step_reads_it() {
        let members = |product: &Product| -> Vec<String> {
            product
                .text
                .lines()
                .filter(|line| line.starts_with("VARIABLES m"))
                .map(str::to_string)
                .collect()
        };
        let unread = write(&holders("holders_exploration.scxml")).expect("a product");
        let read = write(&judged_by(
            r#"<sce:guarantee>
                <sce:step req="HOLDERS-2"
                          cond="previous(first.In('idle')) || second.In('idle')"/>
            </sce:guarantee>"#,
        ))
        .expect("a product");
        let (unread, read) = (members(&unread), members(&read));
        assert_eq!(unread.len(), 3, "{unread:#?}");
        assert_eq!(read.len(), 3, "{read:#?}");
        for (at, (unread, read)) in unread.iter().zip(&read).enumerate() {
            let number = at + 1;
            assert!(
                unread.contains(&format!("m{number}_obs, m{number}_observers")),
                "{unread}"
            );
            assert!(!unread.contains(&format!("m{number}_before")), "{unread}");
            assert!(
                read.contains(&format!(
                    "m{number}_obs, m{number}_before, m{number}_observers"
                )),
                "{read}"
            );
        }
    }

    /// docs/adr/0214, D6: the product instantiates each member's module, the
    /// one the member is judged alone as, over variables of its own, gives
    /// each constant the member's modules declare, and wires what a member
    /// sends another as the sender's binding declares: in the order sent
    /// where it declares `ordering: required`, in any order where it does
    /// not, and dropped at any moment where it declares no durable receipt.
    /// Turns red if a member is instantiated under another module or over
    /// another member's variables, a constant is left ungiven, a send is put
    /// on no wire or on the wrong one, the first desk's wire delivers out of
    /// order or the second's only in order, a wire stops losing, or a wire
    /// past its most no longer ends the search.
    #[test]
    fn the_product_instantiates_each_member_and_wires_them_as_bound() {
        let product = write(&holders("holders_exploration.scxml")).expect("a product");
        assert_eq!(product.module, "holders_propertiesProduct");
        let names: Vec<&str> = product
            .members
            .iter()
            .map(|member| member.name.as_str())
            .collect();
        assert_eq!(names, ["first", "second", "ledger"]);
        let modules: Vec<&str> = product
            .members
            .iter()
            .map(|member| member.written.module.as_str())
            .collect();
        assert_eq!(
            modules,
            [
                "holders_deskMember1Properties",
                "holders_deskMember2Properties",
                "holders_ledgerMember3Properties"
            ]
        );
        let wire = |from: usize, to: usize, ordered: bool| Wire {
            from,
            to,
            ordered,
            durable: false,
            instances: false,
        };
        assert_eq!(
            product.wires,
            [
                wire(0, 2, true),
                wire(1, 2, false),
                wire(2, 0, false),
                wire(2, 1, false)
            ]
        );
        let text = &product.text;
        for expected in [
            "---- MODULE holders_propertiesProduct ----\n",
            "EXTENDS Effects\n",
            "VARIABLES wires, cut\n",
            "WireNames == {\"first->ledger\", \"second->ledger\", \"ledger->first\", \
             \"ledger->second\"}\n",
            "WireMost == 1\n",
            "    LET p_goes(p_c) ==\n            /\\ VariantTag(p_c) = \"Send\"\n            /\\ \
             VariantGetUnsafe(\"Send\", p_c).to = p_to\n            /\\ \
             VariantGetUnsafe(\"Send\", p_c).via = \"\"\n    IN  SelectSeq(p_called, p_goes)\n",
            "Carried(p_c) == VariantGetUnsafe(\"Send\", p_c).event\n",
            "M1 == INSTANCE holders_deskMember1Properties WITH\n",
            "M2 == INSTANCE holders_deskMember2Properties WITH\n",
            "M3 == INSTANCE holders_ledgerMember3Properties WITH\n",
            "    MaxOutside <- 2,\n    ArriveSettled <- FALSE,\n    ExitOrder <- TRUE,\n",
            "    Root <- \"scxml\",\n    Outside <- Env1,\n",
            "    Root <- \"scxml\",\n    Outside <- Env3,\n",
            "    obs <- m1_obs,\n",
            "    told <- m3_told,\n",
            "    sending <- m2_sending\n",
            "Env3 == {}\n",
            "ProductInit ==\n    /\\ M1!PInit\n    /\\ M2!PInit\n    /\\ M3!PInit\n    /\\ wires = \
             [p_w \\in WireNames |-> <<>>]\n    /\\ cut = FALSE\n",
            "Step1 ==\n    /\\ ~cut\n    /\\ (M1!PStep \\/ M1!PDueAny)\n    /\\ LET p_put == \
             [wires EXCEPT\n                ![\"first->ledger\"] = @ \\o \
             SentTo(m1_told'.called, \"#ledger\")]\n       IN  IF \\E p_w \\in DOMAIN p_put : \
             Len(p_put[p_w]) > WireMost\n           THEN (cut' = TRUE /\\ wires' = wires)\n           \
             ELSE (cut' = cut /\\ wires' = p_put)\n    /\\ UNCHANGED <<mvars2, mvars3>>\n",
            "                ![\"ledger->first\"] = @ \\o SentTo(m3_told'.called, \"#first\"),\n                \
             ![\"ledger->second\"] = @ \\o SentTo(m3_told'.called, \"#second\")]\n",
            "Arrive1 ==\n    /\\ ~cut\n    /\\ \\E p_e \\in Env1 : M1!PArrive(p_e)\n    /\\ \
             UNCHANGED <<wires, cut, mvars2, mvars3>>\n",
            "Deliver1to3 ==\n    /\\ ~cut\n    /\\ \\E p_i \\in {1} \\cap DOMAIN \
             wires[\"first->ledger\"] :\n           /\\ \
             M3!PArrive(Carried(wires[\"first->ledger\"][p_i]))\n           /\\ wires' = [wires \
             EXCEPT ![\"first->ledger\"] = Without(@, p_i)]\n    /\\ UNCHANGED <<cut, mvars1, \
             mvars2>>\n",
            "Deliver2to3 ==\n    /\\ ~cut\n    /\\ \\E p_i \\in DOMAIN wires[\"second->ledger\"] \
             :\n           /\\ M3!PArrive(Carried(wires[\"second->ledger\"][p_i]))\n",
            "Lose3to1 ==\n    /\\ ~cut\n    /\\ \\E p_i \\in DOMAIN wires[\"ledger->first\"] :\n           \
             wires' = [wires EXCEPT ![\"ledger->first\"] = Without(@, p_i)]\n    /\\ UNCHANGED \
             <<cut, mvars1, mvars2, mvars3>>\n",
            "ProductNext ==\n    \\/ Step1\n    \\/ Arrive1\n    \\/ Step2\n    \\/ Arrive2\n    \\/ \
             Step3\n    \\/ Deliver1to3\n    \\/ Lose1to3\n    \\/ Deliver2to3\n    \\/ Lose2to3\n    \
             \\/ Deliver3to1\n    \\/ Lose3to1\n    \\/ Deliver3to2\n    \\/ Lose3to2\n\n",
            "productVars == <<mvars1, mvars2, mvars3, wires, cut>>\n",
            "ProductSpec == ProductInit /\\ [][ProductNext]_productVars\n",
            "NoOverflow == M1!NoOverflow /\\ M2!NoOverflow /\\ M3!NoOverflow\n",
            "WithinMost1 == M1!WithinMost\n",
            "WithinMost3 == M3!WithinMost\n",
            "WithinWires == ~cut\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // The ledger's environment gives it nothing in the product, so no
        // event comes to it but off a wire.
        assert!(!text.contains("Arrive3 =="), "{text}");
        assert!(text.ends_with("====\n"), "{text}");
        // Each variable of a member's modules is the product's own, once.
        for (at, member) in product.members.iter().enumerate() {
            let number = at + 1;
            let model = &member.written.machine;
            let declared: Vec<String> = [
                &model.assumptions,
                &model.flat,
                &model.text,
                &member.written.text,
            ]
            .into_iter()
            .flat_map(|module| ModuleFacts::of(module).variables)
            .collect();
            assert!(declared.iter().any(|variable| variable == "told"));
            let own: Vec<String> = declared
                .iter()
                .map(|variable| format!("m{number}_{variable}"))
                .collect();
            let listed = format!("mvars{number} == <<{}>>\n", own.join(", "));
            assert!(text.contains(&listed), "missing {listed:?} in\n{text}");
        }
        assert_eq!(
            product.config(Check::Invariant("Guarantee1")),
            "SPECIFICATION ProductSpec\nCONSTANTS\n    BoundInBytes = TRUE\n    AdditionChecked = \
             TRUE\n    TruncatedQuotient = TRUE\n    PutInPlace = TRUE\n    WalkInPutOrder = \
             TRUE\n    FailureEndsBlock = TRUE\n    CutToTLC = TRUE\nINVARIANTS\n    Guarantee1\n    \
             NoOverflow\nCHECK_DEADLOCK FALSE\n"
        );
        assert_eq!(
            product.legend(),
            "the machines of the product: m1 is `first`, m2 is `second`, m3 is `ledger`"
        );

        // The control: a binding that declares a durable receipt is a wire
        // that loses nothing, and the others lose as before.
        let mut durable = holders("holders_exploration.scxml");
        durable.members[0].channels.insert(
            "ledger".to_string(),
            Channel::Wire(Promise {
                ordered: true,
                durable: true,
            }),
        );
        let kept = write(&durable).expect("a product").text;
        assert!(!kept.contains("Lose1to3 =="), "{kept}");
        assert!(kept.contains("Lose2to3 =="), "{kept}");
        assert!(kept.contains("Deliver1to3 =="), "{kept}");
    }

    /// docs/adr/0214, D6 and D7: an event a member sends another comes to it
    /// off the wire and never from its exploration, whose naming of it stands
    /// for the sender where the member is judged alone; the most events that
    /// arrive at a member and the most a wire holds are counts a verdict
    /// names where the search reaches them, and the values a member's
    /// exploration names are bounds every run is within. Turns red if the
    /// answer a desk's exploration names is still given by its environment in
    /// the product, an event a member sends is read as one the exploration
    /// gives none of, or a count or a set of values is no longer named.
    #[test]
    fn an_event_a_member_sends_comes_off_its_wire_and_the_counts_are_named() {
        let product = write(&holders("holders_exploration.scxml")).expect("a product");
        let outside: Vec<&[String]> = product
            .members
            .iter()
            .map(|member| member.outside.as_slice())
            .collect();
        assert_eq!(outside[0], ["claim.request"]);
        assert_eq!(outside[1], ["claim.request"]);
        assert!(outside[2].is_empty(), "{:?}", outside[2]);
        let data = "the data of the event `claim.request` the exploration names (1)";
        assert_eq!(product.members[0].written.machine.tables.bounds, [data]);
        assert_eq!(product.members[1].written.machine.tables.bounds, [data]);
        assert!(
            product.members[2].written.machine.tables.bounds.is_empty(),
            "{:?}",
            product.members[2].written.machine.tables.bounds
        );
        let counted: Vec<(&str, &str)> = product
            .counted
            .iter()
            .map(|counted| (counted.invariant.as_str(), counted.bound.as_str()))
            .collect();
        assert_eq!(
            counted,
            [
                ("WithinMost1", "the most events to `first` (2)"),
                ("WithinMost2", "the most events to `second` (2)"),
                ("WithinMost3", "the most events to `ledger` (2)"),
                ("WithinWires", "the most events a wire holds (1)"),
            ]
        );
        assert_eq!(
            product.named,
            [format!("`first`: {data}"), format!("`second`: {data}")]
        );
        // What the environment gives the first desk is the claim alone.
        let env = product
            .text
            .lines()
            .find(|line| line.starts_with("Env1 == "))
            .expect("the first desk's environment");
        assert!(env.contains("claim"), "{env}");
        assert!(!env.contains("reserved"), "{env}");
        // The integers TLC holds are a bound where a member's steps are
        // checked, each member's own.
        let cut: Vec<String> = product
            .members
            .iter()
            .enumerate()
            .filter(|(_, member)| member.written.cuts())
            .map(|(at, _)| format!("M{}!WithinIntegerRange", at + 1))
            .collect();
        assert_eq!(product.cuts, !cut.is_empty());
        if product.cuts {
            let stated = format!("WithinIntegerRange == {}\n", cut.join(" /\\ "));
            assert!(
                product.text.contains(&stated),
                "missing {stated:?} in\n{}",
                product.text
            );
        }
        // The variant of the ledger built with its defect is the same
        // product but for the ledger's own module.
        let double = write(&holders("holders_double_exploration.scxml")).expect("a product");
        assert_eq!(double.wires, product.wires);
        let model_of = |product: &Product, at: usize| {
            let model = &product.members[at].written.machine;
            format!("{}{}", model.text, model.flat)
        };
        assert_ne!(model_of(&double, 2), model_of(&product, 2));
        assert_eq!(model_of(&double, 0), model_of(&product, 0));
    }

    /// docs/adr/0214, D6 and docs/adr/0156, D17, amended 2026-12-09: in the
    /// product, the texts a member normalises from the data of an event
    /// another member sends it are those the sender's sends can give, read
    /// in the sender's document: the gate's `_event.data.text + '!'` over
    /// the names its own exploration gives it, and the empty text. The name
    /// the keeper's exploration gives it judged alone comes off the wire in
    /// the product, and no table reads it. Turns red if the data of a wired
    /// event is refused (`WIRED_DATA` given the parties), the sends that
    /// come to the keeper are not among its senders (`heard`), the sender's
    /// place or event is read in the receiver's document, or the names left
    /// out of a member's exploration are read (`Gathered::take_named`).
    #[test]
    fn a_member_normalises_the_texts_another_member_sends_it() {
        let product = write(&deployed(
            "names_properties.scxml",
            "names_exploration.scxml",
        ))
        .expect("a product");
        assert_keeper_normalises(&product, '!');
    }

    /// Turns red unless the keeper of a fixture of names, the member at 1 of
    /// `product`, normalises each text its sender's sends can give, the name
    /// its sender is given (`a`, U+FB01, or none) with `mark` after it, and
    /// reads no name its own exploration gives it (`zz`).
    fn assert_keeper_normalises(product: &Product, mark: char) {
        let keeper = &product.members[1].written.machine;
        let model = format!("{}{}", keeper.text, keeper.flat);
        let mark = u32::from(mark);
        for arm in [
            "TextFormArg = <<>> -> <<>>".to_string(),
            format!("TextFormArg = <<{mark}>> -> <<{mark}>>"),
            format!("TextFormArg = <<97, {mark}>> -> <<97, {mark}>>"),
            format!("TextFormArg = <<64257, {mark}>> -> <<102, 105, {mark}>>"),
        ] {
            assert!(model.contains(&arm), "missing {arm:?} in\n{model}");
        }
        assert!(
            !model.contains("<<122, 122>>"),
            "the keeper's own name is read in\n{model}"
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S18 and docs/adr/0156,
    /// D17, amended 2026-12-09: a member a product holds as an open machine
    /// normalises the texts another member sends an instance of it, read in
    /// the sender's document, as it does those a wire to its name brings: the
    /// gate of the fixture of names sending `mesh://keeper/1` where it sent
    /// `#keeper`. Turns red if a send to an instance is not among the
    /// receiver's senders (`heard` in the loop over `Sends::instances`), or
    /// the sender's sends are read by another way than the one they go
    /// (`SentTo::Instance`).
    #[test]
    fn a_member_normalises_the_texts_another_sends_an_instance_of_it() {
        let mut documents = deployed("names_properties.scxml", "names_exploration.scxml");
        documents.members[1].family = Some(Family {
            sessions: 1,
            keyed: Keyed::Opened,
            max_instances: Some(1),
        });
        let gate = &mut documents.members[0].documents.machine.model;
        // The parser names error.communication among the events of a
        // document that computes a target.
        gate.events.insert(ERROR_COMMUNICATION.to_string());
        let send = gate
            .states
            .get_mut("open")
            .expect("the state open")
            .transitions[0]
            .actions
            .iter_mut()
            .find(|action| action.event == "keeper.name")
            .expect("the gate's send");
        send.target.clear();
        send.targetexpr = "'mesh://keeper/1'".to_string();
        send.targets = vec!["mesh://keeper/{instance}".to_string()];
        let product = write(&documents).expect("a product");
        assert_eq!(product.sessions, ["gate", "keeper[1]"]);
        assert_keeper_normalises(&product, '!');
    }

    /// docs/adr/0214, D6 and docs/adr/0156, D17, amended 2026-12-09: a member
    /// of a causal group's view normalises the texts of each change another
    /// member makes in the group, read in the maker's document: the crier's
    /// `_event.data.text + '?'`. Turns red if a change is not among the
    /// reader's senders (`heard` in the loop over the groups' readers), or
    /// is read as a send to another route than the one the maker wrote.
    #[test]
    fn a_member_normalises_the_texts_of_the_changes_another_makes_in_its_group() {
        let product = write(&deployed(
            "names_group_properties.scxml",
            "names_group_exploration.scxml",
        ))
        .expect("a product");
        assert_keeper_normalises(&product, '?');
    }

    /// docs/adr/0214, D5 and docs/adr/0156, D17, amended 2026-12-09: a member
    /// that follows another's journal normalises the texts of each fact the
    /// other says into it, read in the teller's document: its
    /// `_event.data.text + '.'`. Turns red if a fact is not among the
    /// follower's senders (`heard` in the loop over the journals), or is
    /// read as a send to a wire (`sent_to`'s arm of a fact,
    /// `SentTo::Journal`).
    #[test]
    fn a_member_normalises_the_texts_of_the_facts_of_a_journal_it_follows() {
        let product = write(&deployed(
            "names_journal_properties.scxml",
            "names_journal_exploration.scxml",
        ))
        .expect("a product");
        assert_keeper_normalises(&product, '.');
    }

    /// docs/adr/0214, D8: an `<sce:always>` of a deployment is an invariant
    /// of the product over the last observation of each machine its
    /// condition reads, by the machine's name, once each has made one; it
    /// reads a state, a `<data>` the machine publishes and a send, and is
    /// judged again with each part made stronger. Turns red if a condition
    /// reads one machine's observation for another's, holds before a machine
    /// it reads has made an observation, reads a `<data>` a machine does not
    /// publish, or is no longer strengthened part by part.
    #[test]
    fn a_guarantee_of_a_deployment_reads_each_machine_by_its_name() {
        let product = write(&holders("holders_exploration.scxml")).expect("a product");
        let stated = "\\* HOLDERS-1\nGuarantee1 ==\n    (m1_obs.made /\\ m2_obs.made) => \
                      (~((\"holding\" \\in m1_obs.conf) /\\ (\"holding\" \\in m2_obs.conf)))\n";
        assert!(
            product.text.contains(stated),
            "missing {stated:?} in\n{}",
            product.text
        );
        let [guarantee] = product.guarantees.as_slice() else {
            panic!("one guarantee, and not {:?}", product.guarantees);
        };
        assert_eq!(guarantee.req, "HOLDERS-1");
        assert_eq!(guarantee.form, "always");
        assert_eq!(guarantee.judged, Judged::Invariant);
        assert_eq!(guarantee.operator, "Guarantee1");
        let stronger: Vec<(&str, bool, &str)> = guarantee
            .strengthened
            .iter()
            .map(|made| (made.part.as_str(), made.by, made.operator.as_str()))
            .collect();
        assert_eq!(
            stronger,
            [
                ("first.In('holding')", true, "Guarantee1Stronger1"),
                ("second.In('holding')", true, "Guarantee1Stronger2"),
            ]
        );
        for name in ["Guarantee1Stronger1", "Guarantee1Stronger2"] {
            let stated = format!("{name} ==\n    (m1_obs.made /\\ m2_obs.made) => (");
            assert!(
                product.text.contains(&stated),
                "missing {stated:?} in\n{}",
                product.text
            );
        }

        // A published <data> of two machines and a send of a third.
        let read = write(&judged_by(&always(
            "first.desk &lt;= 2 || ledger.held || second.sent('#ledger', 'ledger.reserve')",
        )))
        .expect("a product")
        .text;
        for expected in [
            "(m1_obs.made /\\ m2_obs.made /\\ m3_obs.made) => (",
            "m1_obs.data.desk",
            "m3_obs.data.held",
            "\\E sentOut1 \\in m2_obs.sent : <<sentOut1.to, sentOut1.via>> \\in {<<\"#ledger\", \
             \"\">>}",
        ] {
            assert!(read.contains(expected), "missing {expected:?} in\n{read}");
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-14: a property of a deployment
    /// reads a call of the host a member's macrostep made,
    /// `<member>.called()`, as a property of the member alone does: the
    /// member's module gathers the calls of each operation the product's
    /// conditions read of it (`calls_read_of`), and an operation the member
    /// never calls is refused by name, as `In()` of a state the member never
    /// rests in is (D25). Turns red if the member's module is written without
    /// `calling` though the product reads it, the product reads a call
    /// otherwise than over the member's observation, `called()` on a member
    /// is refused or read of an operation the member never calls, or
    /// `<member>.In()` reads a state the member passes inside a macrostep.
    #[test]
    fn a_property_of_a_deployment_reads_a_call_a_member_made() {
        let documents = deployed(
            "common_cause_deployed_properties.scxml",
            "common_cause_deployed_exploration.scxml",
        );
        assert_eq!(
            calls_read_of(&documents.properties.model, "cause"),
            ["reinit_deserializer"]
        );
        assert!(calls_read_of(&documents.properties.model, "other").is_empty());
        let product = write(&documents).expect("a product");
        let member = &product.members[0].written.text;
        for expected in [
            "VARIABLES taking, obs, before, observers, calling\n",
            "VariantTag(told'.called[j]) \\in {\"Call_reinit__deserializer\"}",
        ] {
            assert!(
                member.contains(expected),
                "missing {expected:?} in\n{member}"
            );
        }
        let read = "(\\E calledOut1 \\in m1_obs.called : VariantTag(calledOut1) = \
                    \"Call_reinit__deserializer\")";
        assert!(
            product.text.contains(read),
            "missing {read:?} in\n{}",
            product.text
        );

        let never = rewritten(
            documents,
            "common_cause_deployed_properties",
            "common_cause_deploy.yaml",
            r#"<sce:guarantee><sce:always req="CAUSES-2" cond="!cause.called('nobody')"/></sce:guarantee>"#,
        );
        assert_eq!(
            untranslated(&never),
            [
                "`CAUSES-2` (<sce:always>): the machine `cause` makes no call of the host's \
                 operation `nobody`, so called() of it reads nothing"
            ]
        );

        // D25: a state the member leaves in the macrostep that enters it is
        // held by none of its observations, and In() of it is refused by name.
        let passed = rewritten(
            never,
            "common_cause_deployed_properties",
            "common_cause_deploy.yaml",
            r#"<sce:guarantee><sce:always req="CAUSES-3" cond="!cause.In('reinit')"/></sce:guarantee>"#,
        );
        let refused = untranslated(&passed);
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(
            refused[0].starts_with(
                "`CAUSES-3` (<sce:always>): `reinit` is a state the machine `cause` leaves in \
                 the macrostep that enters it"
            ),
            "{refused:?}"
        );
    }

    /// docs/adr/0214, D8; docs/adr/0156, D17: a property of a deployment
    /// reads a text a member publishes as a property of the member alone
    /// does, in the form the member's model holds a text: a string compared
    /// with it is its code points, and two members' texts are compared as
    /// the model compares texts. Turns red if the product reads a string
    /// compared with a text as an event's name, or refuses a comparison of
    /// two texts (`ProductScope` with no `literal` or no `compare` of its
    /// own), refuses `null` compared with an optional value a member
    /// publishes (no `null` of its own), refuses a field of a record a
    /// member publishes, reads `Mode` of `Mode.busy` as a member, or
    /// refuses `len()`.
    #[test]
    fn a_property_of_a_deployment_reads_a_text_a_member_publishes() {
        let product = write(&deployed(
            "published_values_deployed_properties.scxml",
            "published_values_deployed_exploration.scxml",
        ))
        .expect("a product")
        .text;
        for expected in [
            "(m1_obs.data.holder = <<97, 110, 110>>)",
            "(m1_obs.data.holder = m2_obs.data.holder)",
            "IsPresent(m1_obs.data.since)",
            "m2_obs.data.slot.number <= 2",
            "(m2_obs.data.mode = \"busy\")",
            "Utf8Length(m1_obs.data.holder) <= 3",
        ] {
            assert!(
                product.contains(expected),
                "missing {expected:?} in\n{product}"
            );
        }
    }

    /// docs/adr/0163, "Amendment (2026-12-27)", V5: a property of a
    /// deployment reads a member of the object a machine publishes as a
    /// property of the machine alone does, and what no object of the
    /// machine's own exploration has there is named of that machine. Turns
    /// red if `member()` is refused in the product, an object is read where
    /// the machine publishes none, a read of the product is not gathered, or
    /// one machine is told the lack of the other's exploration.
    #[test]
    fn a_property_of_a_deployment_reads_a_member_of_an_object_a_machine_publishes() {
        let product = write(&deployed(
            "open_shape_deployed_properties.scxml",
            "open_shape_deployed_exploration.scxml",
        ))
        .expect("a product");
        for expected in [
            "IsPresent(m1_obs.data.last)",
            "JsonMember(VariantGetUnsafe(\"Present\", m1_obs.data.last), <<100, 117, 101>>)",
            "JsonMember(VariantGetUnsafe(\"Present\", m2_obs.data.last), <<100, 117, 101>>)",
        ] {
            assert!(
                product.text.contains(expected),
                "missing {expected:?} in\n{}",
                product.text
            );
        }
        let told: Vec<(&str, String)> = product
            .unexplored_members()
            .into_iter()
            .map(|(machine, lack)| (machine, lack.to_string()))
            .collect();
        // What the machine reads, and what the property of the two reads of it, each
        // named as its document writes it.
        let lack = |of: &str| {
            format!(
                "member({of}, 'due') is judged of no object where the member is null, or an \
                 object or an array: the exploration names none"
            )
        };
        assert_eq!(
            told,
            [
                ("right", lack("_event.data.extra")),
                ("right", lack("right.last"))
            ]
        );
    }

    /// docs/adr/0214, D8: a guarantee of a deployment is written in any form
    /// one of a machine is. An `<sce:step>` is an invariant that reads each
    /// machine inside `previous()` at the observation before its last, and
    /// says nothing until each machine it reads has made two; an
    /// `<sce:recurs>` and an `<sce:leads-to>` are properties that a
    /// behaviour ending at a bound of the search satisfies whatever it does,
    /// each condition saying nothing until the machines it reads have made
    /// an observation; an `<sce:possible>` is a predicate of the state,
    /// which a module of its own carries. Turns red if a form is refused or
    /// judged as another, `previous()` reads the last observation, a step is
    /// stated of a machine's first observation, a progress guarantee is
    /// written without the bound's escape or a possibility with it, a
    /// condition is guarded by a machine it does not read, the part of a
    /// `from` is made stronger by `false`, a run of a progress guarantee
    /// checks the specification with no fairness, or a run of invariants
    /// together lists a temporal property (docs/adr/0115, D15, "Each
    /// progress check a search of its own").
    #[test]
    fn a_guarantee_of_a_deployment_is_written_in_any_form() {
        let product = write(&judged_by(
            r#"<sce:guarantee>
                <sce:step req="HOLDERS-2"
                          cond="previous(first.In('idle')) || second.In('idle')"/>
                <sce:recurs req="HOLDERS-3" cond="first.In('idle')"/>
                <sce:recurs req="HOLDERS-4" cond="first.In('idle')"
                            unless="second.In('holding')"/>
                <sce:leads-to req="HOLDERS-5" from="first.In('asking')" to="ledger.held"/>
                <sce:possible req="HOLDERS-6" cond="first.In('idle')"/>
            </sce:guarantee>"#,
        ))
        .expect("a product");
        let text = &product.text;
        let judged: Vec<(&str, &str, Judged)> = product
            .guarantees
            .iter()
            .map(|guarantee| (guarantee.req.as_str(), guarantee.form, guarantee.judged))
            .collect();
        assert_eq!(
            judged,
            [
                ("HOLDERS-2", "step", Judged::Invariant),
                ("HOLDERS-3", "recurs", Judged::Temporal),
                ("HOLDERS-4", "recurs", Judged::Temporal),
                ("HOLDERS-5", "leads-to", Judged::Temporal),
                ("HOLDERS-6", "possible", Judged::Possible),
            ]
        );
        assert!(
            product
                .guarantees
                .iter()
                .all(|guarantee| guarantee.witness.is_none()),
            "a product writes no witness"
        );
        for expected in [
            "\\* HOLDERS-2\nGuarantee1 ==\n    ((m1_obs.made /\\ m2_obs.made) /\\ \
             (m1_before.observation.made /\\ m2_before.observation.made)) => (",
            "\"idle\" \\in m1_before.observation.conf",
            "\"idle\" \\in m2_obs.conf",
            "\\* HOLDERS-3\nGuarantee2 ==\n    ProductBoundReached \\/ ([]<>((m1_obs.made) /\\ \
             (\"idle\" \\in m1_obs.conf)))\n\n",
            "\\* HOLDERS-4\nGuarantee3 ==\n    ProductBoundReached \\/ (([]<>((m1_obs.made) /\\ \
             (\"idle\" \\in m1_obs.conf))) \\/ (<>[]((m2_obs.made) /\\ (\"holding\" \\in \
             m2_obs.conf))))\n\n",
            "\\* HOLDERS-5\nGuarantee4 ==\n    ProductBoundReached \\/ (((m1_obs.made) /\\ \
             (\"asking\" \\in m1_obs.conf)) ~> ((m3_obs.made) /\\ (m3_obs.data.held)))\n\n",
            "Guarantee4Stronger1 ==\n    ProductBoundReached \\/ (((m1_obs.made) /\\ (TRUE)) ~> \
             ((m3_obs.made) /\\ (m3_obs.data.held)))\n\n",
            "Guarantee4Stronger2 ==\n    ProductBoundReached \\/ (((m1_obs.made) /\\ \
             (\"asking\" \\in m1_obs.conf)) ~> ((m3_obs.made) /\\ (FALSE)))\n\n",
            "\\* HOLDERS-6\nGuarantee5 ==\n    ((m1_obs.made) /\\ (\"idle\" \\in \
             m1_obs.conf))\n\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let stronger: Vec<(&str, bool, &str)> = product.guarantees[3]
            .strengthened
            .iter()
            .map(|made| (made.part.as_str(), made.by, made.operator.as_str()))
            .collect();
        assert_eq!(
            stronger,
            [
                ("first.In('asking')", true, "Guarantee4Stronger1"),
                ("ledger.held", false, "Guarantee4Stronger2"),
            ]
        );
        let live = product.config(Check::Property("Guarantee4"));
        assert!(
            live.starts_with("SPECIFICATION ProductLiveSpec\nCONSTANTS\n")
                && live.ends_with(
                    "INVARIANT\n    NoOverflow\nPROPERTY\n    Guarantee4\nCHECK_DEADLOCK FALSE\n"
                ),
            "{live}"
        );
        let graph = product.config(Check::Nothing);
        assert!(
            graph.starts_with("SPECIFICATION PossibleSpec\nCONSTANTS\n")
                && graph.ends_with(
                    "    CutToTLC = TRUE\nINVARIANT\n    NoOverflow\nCHECK_DEADLOCK FALSE\n"
                ),
            "{graph}"
        );
        let (carried, possible) = product.carrying_module(&["Guarantee5"]);
        assert_eq!(carried, "holders_propertiesProductPossible");
        assert!(
            possible.starts_with(
                "---- MODULE holders_propertiesProductPossible ----\nEXTENDS \
                 holders_propertiesProduct\nVARIABLES sce_holds_1\nPossibleAt("
            ) && possible.ends_with(
                "\nPossibleSpec == PossibleInit /\\ [][PossibleNext]_<<productVars, \
                 sce_holds_1>>\n====\n"
            ),
            "{possible}"
        );
        for expected in [
            "\nPossibleInit ==\n    /\\ ProductInit\n",
            "\nPossibleNext ==\n    /\\ ProductNext\n",
        ] {
            assert!(possible.contains(expected), "{expected} in\n{possible}");
        }
        // The label is given the predicate of every variable of the product:
        // those its tuple of variables names, each tuple it names (a
        // machine's `mvars`) read out into the variables it names in turn.
        let tuples: BTreeMap<&str, Vec<&str>> = regex::Regex::new(r"(?m)^(\w+) == <<([^>]*)>>$")
            .expect("a valid expression")
            .captures_iter(&product.text)
            .map(|found| {
                let (_, [name, names]) = found.extract();
                (name, names.split(',').map(str::trim).collect())
            })
            .collect();
        let mut named = BTreeSet::new();
        let mut unread = vec!["productVars"];
        while let Some(name) = unread.pop() {
            match tuples.get(name) {
                Some(names) => unread.extend(names),
                None => {
                    named.insert(name);
                }
            }
        }
        assert!(
            named.len() > tuples["productVars"].len(),
            "the tuple names a machine's tuple: {named:?}"
        );
        let instance = possible
            .lines()
            .find(|line| line.starts_with("PossibleAt("))
            .unwrap_or_else(|| panic!("an instance in\n{possible}"));
        let substituted: BTreeSet<&str> = instance
            .split_once(" WITH ")
            .map(|(_, substitutions)| substitutions)
            .unwrap_or_default()
            .split(", ")
            .filter_map(|substitution| substitution.split_once(" <- "))
            .map(|(variable, _)| variable)
            .collect();
        assert_eq!(substituted, named, "{possible}");
        assert!(possible.contains(")!Guarantee5\n"), "{possible}");
        let safe = product.config(Check::Invariants(&["Guarantee1"]));
        assert!(
            safe.starts_with("SPECIFICATION ProductSpec\nCONSTANTS\n")
                && safe.ends_with(
                    "INVARIANTS\n    Guarantee1\n    NoOverflow\nCHECK_DEADLOCK FALSE\n"
                ),
            "{safe}"
        );
        assert!(!safe.contains("PROPERTIES"), "{safe}");
    }

    /// docs/adr/0214, D6: a progress guarantee of a product is judged with
    /// what each member is owed alone and what each wire's binding promises,
    /// and with no more. No binding of the fixture declares a durable
    /// receipt, so no wire is owed a delivery and each is named as owed
    /// nothing; a wire whose binding declares one delivers the event it has
    /// held longest; a member that follows a journal goes on taking its
    /// entries. A behaviour that ends at a bound of the search, a member's
    /// own, a count that withholds what a wire or a journal holds, or a
    /// wire or a journal at its most, satisfies the bound's formula. Turns
    /// red if a member's interpreter or its delayed sends are owed nothing,
    /// a wire that may drop is owed a delivery or a durable one is not, a
    /// follower is not owed its entries, the environment is owed an
    /// arrival, a bound of the product is left out of the formula, what is
    /// owed is no longer named, or a product with no progress guarantee
    /// states a fairness.
    #[test]
    fn progress_is_owed_what_each_binding_promises_and_no_more() {
        let leads = r#"<sce:guarantee><sce:leads-to req="HOLDERS-2"
            from="first.In('asking')" to="ledger.held"/></sce:guarantee>"#;
        let members = "    /\\ ([]<>(~M1!StepEnabled) \\/ []<><<M1!PStep>>_mvars1)\n    /\\ \
                       M1!TimeGoesOn\n    /\\ ([]<>(~M2!StepEnabled) \\/ \
                       []<><<M2!PStep>>_mvars2)\n    /\\ M2!TimeGoesOn\n";
        let third = "    /\\ ([]<>(~M3!StepEnabled) \\/ []<><<M3!PStep>>_mvars3)\n    /\\ \
                     M3!TimeGoesOn\n";

        let lossy = write(&judged_by(leads)).expect("a product");
        assert_eq!(
            lossy.fair,
            [
                "no member's interpreter is starved",
                "each delayed send of a member comes due",
                "the wire from `first` to `ledger` is owed nothing (no `receipt: durable`)",
                "the wire from `second` to `ledger` is owed nothing (no `receipt: durable`)",
                "the wire from `ledger` to `first` is owed nothing (no `receipt: durable`)",
                "the wire from `ledger` to `second` is owed nothing (no `receipt: durable`)",
            ]
        );
        let spec = format!("ProductLiveSpec ==\n    /\\ ProductSpec\n{members}{third}\n");
        assert!(
            lossy.text.contains(&spec),
            "missing {spec:?} in\n{}",
            lossy.text
        );
        for absent in ["WF_productVars", "Oldest", "Arrive1)", "SF_"] {
            assert!(!lossy.text.contains(absent), "{absent} in\n{}", lossy.text);
        }
        for expected in [
            "Withheld1 ==\n    /\\ ~M1!WithinMost\n    /\\ m1_phase = \"loop\"\n    /\\ \
             (wires[\"ledger->first\"] # <<>>)\n\n",
            "Withheld3 ==\n    /\\ ~M3!WithinMost\n    /\\ m3_phase = \"loop\"\n    /\\ \
             (wires[\"first->ledger\"] # <<>> \\/ wires[\"second->ledger\"] # <<>>)\n\n",
            "ProductBoundReached ==\n    \\/ M1!BoundReached\n    \\/ <>[]Withheld1\n    \\/ \
             M2!BoundReached\n    \\/ <>[]Withheld2\n    \\/ M3!BoundReached\n    \\/ \
             <>[]Withheld3\n    \\/ <>[]cut\n\n",
            "m1_phase,",
        ] {
            assert!(
                lossy.text.contains(expected),
                "missing {expected:?} in\n{}",
                lossy.text
            );
        }

        let mut bound = judged_by(leads);
        bound.members[0].channels.insert(
            "ledger".to_string(),
            Channel::Wire(Promise {
                ordered: true,
                durable: true,
            }),
        );
        let durable = write(&bound).expect("a product");
        assert_eq!(
            durable.fair[2],
            "the wire from `first` to `ledger` delivers what it holds (`receipt: durable`)"
        );
        assert_eq!(
            durable.fair[3],
            "the wire from `second` to `ledger` is owed nothing (no `receipt: durable`)"
        );
        let spec = format!(
            "ProductLiveSpec ==\n    /\\ ProductSpec\n{members}{third}    /\\ \
             WF_productVars(Oldest1to3)\n\n"
        );
        for expected in [
            "Oldest1to3 == Deliver1to3 /\\ wires'[\"first->ledger\"] = \
             Tail(wires[\"first->ledger\"])\n\n",
            spec.as_str(),
        ] {
            assert!(
                durable.text.contains(expected),
                "missing {expected:?} in\n{}",
                durable.text
            );
        }
        assert!(!durable.text.contains("Oldest2to3"), "{}", durable.text);

        let followed = write(&rewritten(
            shelf("shelf_exploration.scxml"),
            "shelf_properties",
            "shelf_deploy.yaml",
            r#"<sce:guarantee><sce:leads-to req="SHELF-2"
                from="stock.In('full')" to="tally.In('stocked')"/></sce:guarantee>"#,
        ))
        .expect("a product");
        assert_eq!(
            followed.fair,
            [
                "no member's interpreter is starved",
                "each delayed send of a member comes due",
                "the wire from `tally` to `stock` is owed nothing (no `receipt: durable`)",
                "`tally` takes each entry of the journal of `stock`",
            ]
        );
        let spec = format!(
            "\\* `tally` goes on taking the entries of the journal of `stock`, as a \
             follower\n\\* of a journal does (EventJournal.tla's Followed, under its \
             Fair).\nProductLiveSpec ==\n    /\\ ProductSpec\n{members}    /\\ \
             WF_productVars(Take2of1)\n\n"
        );
        for expected in [
            spec.as_str(),
            "Withheld1 ==\n    /\\ ~M1!WithinMost\n    /\\ m1_phase = \"loop\"\n    /\\ \
             (wires[\"tally->stock\"] # <<>>)\n\n",
            "Withheld2 ==\n    /\\ ~M2!WithinMost\n    /\\ m2_phase = \"loop\"\n    /\\ \
             (j1_carried # <<>>)\n\n",
            "ProductBoundReached ==\n    \\/ M1!BoundReached\n    \\/ <>[]Withheld1\n    \\/ \
             M2!BoundReached\n    \\/ <>[]Withheld2\n    \\/ <>[]cut\n    \\/ <>[]full\n\n",
        ] {
            assert!(
                followed.text.contains(expected),
                "missing {expected:?} in\n{}",
                followed.text
            );
        }

        // The control: a product whose guarantees are all invariants states
        // no fairness and no formula of a bound.
        let safe = write(&holders("holders_exploration.scxml")).expect("a product");
        assert!(safe.fair.is_empty(), "{:?}", safe.fair);
        for absent in ["ProductLiveSpec", "ProductBoundReached", "Withheld"] {
            assert!(!safe.text.contains(absent), "{absent} in\n{}", safe.text);
        }
    }

    /// docs/adr/0214, D6: the fixture's yard, a post, the gate that revokes
    /// it and a bell, is judged for the progress of a revocation over two
    /// deployments that differ in one promise. Where the gate's binding for
    /// the post declares a durable receipt the wire between them never
    /// drops an event and delivers the one it has held longest; where it
    /// declares none the wire may drop what it holds and is owed nothing.
    /// Each of the four guarantees is in a form of its own. Turns red if a
    /// deployment whose binding declares a durable receipt is no longer
    /// read, the promise of one binding is read of another wire, a wire
    /// with no promise is owed a delivery, or what the verdict names as
    /// owed is no longer what the module states.
    #[test]
    fn a_revocation_is_owed_a_delivery_where_the_gates_binding_promises_one() {
        let kept = write(&deployed(
            "guard_durable_revocation_properties.scxml",
            "guard_durable_revocation_exploration.scxml",
        ))
        .expect("a product");
        let names: Vec<&str> = kept
            .members
            .iter()
            .map(|member| member.name.as_str())
            .collect();
        assert_eq!(names, ["post", "gate", "bell"]);
        let wire = |from: usize, to: usize, durable: bool| Wire {
            from,
            to,
            ordered: false,
            durable,
            instances: false,
        };
        assert_eq!(
            kept.wires,
            [wire(0, 1, false), wire(1, 0, true), wire(2, 1, false)]
        );
        let judged: Vec<(&str, &str, Judged)> = kept
            .guarantees
            .iter()
            .map(|guarantee| (guarantee.req.as_str(), guarantee.form, guarantee.judged))
            .collect();
        assert_eq!(
            judged,
            [
                ("GUARD-REVOKE-1", "leads-to", Judged::Temporal),
                ("GUARD-REVOKE-2", "recurs", Judged::Temporal),
                ("GUARD-REVOKE-3", "step", Judged::Invariant),
                ("GUARD-REVOKE-4", "possible", Judged::Possible),
            ]
        );
        assert_eq!(
            kept.fair,
            [
                "no member's interpreter is starved",
                "each delayed send of a member comes due",
                "the wire from `post` to `gate` is owed nothing (no `receipt: durable`)",
                "the wire from `gate` to `post` delivers what it holds (`receipt: durable`)",
                "the wire from `bell` to `gate` is owed nothing (no `receipt: durable`)",
            ]
        );
        for expected in [
            "Oldest2to1 == Deliver2to1 /\\ wires'[\"gate->post\"] = \
             Tail(wires[\"gate->post\"])\n\n",
            "    /\\ M3!TimeGoesOn\n    /\\ WF_productVars(Oldest2to1)\n\n",
            "Lose1to2 ==",
            "Lose3to2 ==",
            "\\* GUARD-REVOKE-1\nGuarantee1 ==\n    ProductBoundReached \\/ (((m2_obs.made) /\\ \
             (\"closed\" \\in m2_obs.conf)) ~> ((m1_obs.made) /\\ (\"shut\" \\in \
             m1_obs.conf)))\n\n",
            "\\* GUARD-REVOKE-3\nGuarantee3 ==\n    ((m2_obs.made) /\\ \
             (m2_before.observation.made)) => ((~(\"closed\" \\in \
             m2_before.observation.conf)) \\/ (\"closed\" \\in m2_obs.conf))\n\n",
            "Withheld1 ==\n    /\\ ~M1!WithinMost\n    /\\ m1_phase = \"loop\"\n    /\\ \
             (wires[\"gate->post\"] # <<>>)\n\n",
            "Withheld2 ==\n    /\\ ~M2!WithinMost\n    /\\ m2_phase = \"loop\"\n    /\\ \
             (wires[\"post->gate\"] # <<>> \\/ wires[\"bell->gate\"] # <<>>)\n\n",
            "ProductBoundReached ==\n    \\/ M1!BoundReached\n    \\/ <>[]Withheld1\n    \\/ \
             M2!BoundReached\n    \\/ <>[]Withheld2\n    \\/ M3!BoundReached\n    \\/ \
             <>[]cut\n\n",
        ] {
            assert!(
                kept.text.contains(expected),
                "missing {expected:?} in\n{}",
                kept.text
            );
        }
        for absent in ["Lose2to1 ==", "Withheld3"] {
            assert!(!kept.text.contains(absent), "{absent} in\n{}", kept.text);
        }

        let dropped = write(&deployed(
            "guard_revocation_properties.scxml",
            "guard_revocation_exploration.scxml",
        ))
        .expect("a product");
        assert_eq!(
            dropped.wires,
            [wire(0, 1, false), wire(1, 0, false), wire(2, 1, false)]
        );
        assert_eq!(
            dropped.fair[3],
            "the wire from `gate` to `post` is owed nothing (no `receipt: durable`)"
        );
        assert!(
            dropped.text.contains("Lose2to1 =="),
            "missing Lose2to1 in\n{}",
            dropped.text
        );
        for absent in ["Oldest", "WF_productVars"] {
            assert!(
                !dropped.text.contains(absent),
                "{absent} in\n{}",
                dropped.text
            );
        }
    }

    /// docs/adr/0214, D8: what a property of a deployment has no translation
    /// for is refused by name, never left out. Turns red if an assumption, a
    /// name read of no machine, a machine the product has no member of, a
    /// state a machine has none of, `_event`, a `previous()` outside an
    /// `<sce:step>` or inside another, a call of anything else or an
    /// invariant is taken, or a condition that reads no machine passes for
    /// nothing.
    #[test]
    fn what_a_property_of_a_deployment_cannot_say_is_refused_by_name() {
        let place = "`HOLDERS-1` (<sce:always>)";
        for (body, refusal) in [
            (
                r#"<sce:guarantee><sce:step req="HOLDERS-2"
                    cond="previous(previous(first.In('idle')))"/></sce:guarantee>"#
                    .to_string(),
                "`HOLDERS-2` (<sce:step>): previous() inside previous(), which has no \
                 translation: only the observation before the last one is kept"
                    .to_string(),
            ),
            (
                always("prophecy('p')"),
                format!(
                    "{place}: a call other than <machine>.In(), <machine>.sent(), \
                     <machine>.called(), previous(), len() and member(), which has no \
                     translation in a property of a deployment"
                ),
            ),
            (
                format!(
                    r#"<sce:assume><sce:always req="HOLDERS-ENV-1"
                        cond="_event.name != 'claim.request'"/></sce:assume>{}"#,
                    always("!first.In('holding')")
                ),
                "<sce:assume> on the properties of a deployment, which has no translation: what \
                 a machine assumes of its peers is written in that machine's own properties, \
                 its contract, and discharged there against what they guarantee \
                 (docs/adr/0214, D8 and D9)"
                    .to_string(),
            ),
            (
                always("!In('holding')"),
                format!(
                    "{place}: In() of no machine: a condition of a deployment's properties \
                     reads a machine by its name, as `<machine>.In(...)`"
                ),
            ),
            (
                always("held"),
                format!(
                    "{place}: `held` is read of no machine: a condition of a deployment's \
                     properties reads a <data> of a machine by the machine's name, as \
                     `<machine>.held`"
                ),
            ),
            (
                always("!third.In('holding')"),
                format!(
                    "{place}: `third` is no member of the product, whose members are \
                     `first`, `second`, `ledger`"
                ),
            ),
            (
                always("!ledger.In('holding')"),
                format!("{place}: `holding` is no state of the machine `ledger`"),
            ),
            (
                always("_event.name != 'claim.request'"),
                format!(
                    "{place}: _event, which is of one machine's macrostep: a condition of a \
                     deployment's properties reads each machine's last observation, its \
                     states, its data and what it sent"
                ),
            ),
            (
                always("previous(first.In('idle'))"),
                format!(
                    "{place}: previous() reads the observation before, which only an \
                     <sce:step> condition reads"
                ),
            ),
            // docs/adr/0115, D16.
            (
                format!(
                    r#"<sce:invariant id="kept" cond="first.In('idle')"/>{}"#,
                    always("!first.In('holding')")
                ),
                "`kept` (<sce:invariant>) on the properties of a deployment, which has no \
                 translation: an invariant is of one machine's own state, and the product reads \
                 what each member publishes (docs/adr/0115, D16; docs/adr/0214, D8)"
                    .to_string(),
            ),
        ] {
            let refusals = untranslated(&judged_by(&body));
            assert!(
                refusals.contains(&refusal),
                "missing {refusal:?} in {refusals:?}"
            );
        }
        match write(&judged_by(&always("1 &lt; 2"))) {
            Err(FormalError::PropertyRefused { refusals, .. }) => assert_eq!(
                refusals,
                [format!(
                    "{place}: its condition reads nothing of the machines, so it passes for \
                     nothing"
                )]
            ),
            other => panic!("a property refused, and not {other:?}"),
        }
    }

    /// docs/adr/0214, D6 and D7: what a wire promises is its binding's, and
    /// what the search is cut at is the exploration's, so a member that
    /// sends another with no binding for it, a product that names no most of
    /// what a wire holds, and a member that names no most of what arrives at
    /// it are problems of the declaration, as is a product with a causal
    /// group a member reads that names no most of the changes a group holds.
    /// Turns red if a wire with no binding is given a meaning, a count the
    /// exploration does not name is assumed, or a causal binding is read as
    /// a wire.
    #[test]
    fn a_wire_with_no_binding_or_no_count_is_a_problem_of_the_declaration() {
        let mut unbound = holders("holders_exploration.scxml");
        unbound.members[0].channels.clear();
        let problems = undeclared(&unbound);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with("the member `first` sends to `#ledger`, and the deployment ")
                && problems[0].ends_with(
                    " binds no `#ledger` for it: what the wire promises is its binding's"
                ),
            "{problems:?}"
        );

        let mut uncounted = holders("holders_exploration.scxml");
        uncounted.exploration.model.wire = None;
        assert_eq!(
            undeclared(&uncounted),
            [
                "names no most of the events a wire holds (<sce:wire most>), and members of the \
              product send one another events"
            ]
        );

        let mut open = holders("holders_exploration.scxml");
        open.members[2].documents.exploration.model.most = None;
        let problems = undeclared(&open);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with(
                "members of the product send the member `ledger` events, and its exploration "
            ) && problems[0]
                .ends_with(" names no most of the events that arrive at it (<sce:outside most>)"),
            "{problems:?}"
        );

        let mut causal = holders("holders_exploration.scxml");
        causal.members[1].channels.insert(
            "ledger".to_string(),
            Channel::Causal(CausalView {
                name: "books".to_string(),
                machines: vec!["second".to_string(), "ledger".to_string()],
            }),
        );
        assert_eq!(
            undeclared(&causal),
            [
                "names no most of the changes a causal group holds (<sce:group most>), and a \
                 member of the product reads a change another makes in a causal group"
            ]
        );
    }

    /// The fixture's deployment of a stock that keeps a journal and the tally
    /// that follows it, with its properties, read with the exploration
    /// `exploration`.
    fn shelf(exploration: &str) -> Documents {
        deployed("shelf_properties.scxml", exploration)
    }

    /// docs/adr/0214, D5: a fact a member says into its journal comes to the
    /// member that follows the journal off an instance of JournalService,
    /// the step that says it the journal's Extend and the follower taking it
    /// the journal's Take, so in the order said, each once and none passed;
    /// the fact is no event the follower's exploration gives, and the most
    /// entries a journal holds is a count a verdict names. Turns red if the
    /// journal is no instance of the module a reader relies on, a step that
    /// says a fact leaves the journal as it was, the follower takes an entry
    /// otherwise than the next, an entry is still given by the follower's
    /// environment, a journal past its most no longer ends the search, or
    /// the count or the module is no longer named.
    #[test]
    fn a_fact_comes_to_a_follower_off_the_journal_in_the_order_said() {
        let documents = shelf("shelf_exploration.scxml");
        assert!(documents.members[0].follows.is_empty());
        assert_eq!(documents.members[1].follows, ["stock"]);
        assert_eq!(documents.members[1].keyed_by, None);
        assert!(documents.members[1].observed.is_empty());
        let product = write(&documents).expect("a product");
        assert_eq!(
            product.journals,
            [Journal {
                kept_by: 0,
                followed_by: 1
            }]
        );
        assert_eq!(
            product.wires,
            [Wire {
                from: 1,
                to: 0,
                ordered: false,
                durable: false,
                instances: false
            }]
        );
        let staged = product.promised();
        let [(service, promised)] = staged[..] else {
            panic!("the module of a journal alone");
        };
        assert_eq!(service, "JournalService");
        for stated in ["MODULE JournalService", "\nExtend ==", "\nTake =="] {
            assert!(promised.contains(stated), "missing {stated:?}");
        }
        let text = &product.text;
        for expected in [
            "VARIABLES wires, cut\n",
            "VARIABLE full\n",
            "JournalMost == 2\n",
            "Said(p_called) ==\n    LET p_says(p_c) ==\n            /\\ VariantTag(p_c) = \"Send\"\n            \
             /\\ VariantGetUnsafe(\"Send\", p_c).to = \"\"\n            /\\ \
             VariantGetUnsafe(\"Send\", p_c).via = \"sce:journal\"\n    IN  SelectSeq(p_called, \
             p_says)\n",
            "Entries(p_held, p_count) == [p_i \\in 1..p_count |-> <<1, p_held + p_i>>]\n",
            "VARIABLES j1_journal, j1_taken, j1_did, j1_carried\n",
            "jvars1 == <<j1_journal, j1_taken, j1_did, j1_carried>>\n",
            "J1 == INSTANCE JournalService WITH\n    Streams <- {1},\n    MaxEntry <- JournalMost,\n    \
             journal <- j1_journal,\n    taken <- j1_taken,\n    did <- j1_did\n",
            "Env2 == {}\n",
            "Step1 ==\n    /\\ ~cut\n    /\\ ~full\n    /\\ (M1!PStep \\/ M1!PDueAny)\n    /\\ UNCHANGED \
             <<wires, cut>>\n    /\\ LET p_said == Said(m1_told'.called)\n       IN  IF p_said = \
             <<>>\n           THEN UNCHANGED <<jvars1, full>>\n           ELSE IF Len(j1_journal) + \
             Len(p_said) > JournalMost\n                THEN (full' = TRUE /\\ UNCHANGED \
             <<jvars1>>)\n                ELSE (full' = full /\\ j1_journal' = j1_journal \\o \
             Entries(Len(j1_journal), Len(p_said)) /\\ j1_carried' = j1_carried \\o p_said /\\ \
             J1!Extend)\n    /\\ UNCHANGED <<mvars2>>\n",
            "Arrive1 ==\n    /\\ ~cut\n    /\\ ~full\n    /\\ \\E p_e \\in Env1 : M1!PArrive(p_e)\n    /\\ \
             UNCHANGED <<wires, cut, jvars1, full, mvars2>>\n",
            "           ELSE (cut' = cut /\\ wires' = p_put)\n    /\\ UNCHANGED <<jvars1, full, \
             mvars1>>\n",
            "Deliver2to1 ==\n    /\\ ~cut\n    /\\ ~full\n    /\\ \\E p_i \\in DOMAIN \
             wires[\"tally->stock\"] :\n",
            "    /\\ UNCHANGED <<cut, jvars1, full, mvars2>>\n",
            "    /\\ UNCHANGED <<cut, jvars1, full, mvars1, mvars2>>\n",
            "Take2of1 ==\n    /\\ ~cut\n    /\\ ~full\n    /\\ J1!Take\n    /\\ \
             M2!PArrive(Carried(Head(j1_carried)))\n    /\\ j1_carried' = Tail(j1_carried)\n    /\\ \
             UNCHANGED <<wires, cut, full, mvars1>>\n",
            "ProductInit ==\n    /\\ M1!PInit\n    /\\ M2!PInit\n    /\\ wires = [p_w \\in WireNames |-> \
             <<>>]\n    /\\ cut = FALSE\n    /\\ J1!Init\n    /\\ j1_carried = <<>>\n    /\\ full = \
             FALSE\n",
            "ProductNext ==\n    \\/ Step1\n    \\/ Arrive1\n    \\/ Step2\n    \\/ Deliver2to1\n    \\/ \
             Lose2to1\n    \\/ Take2of1\n\n",
            "productVars == <<mvars1, mvars2, wires, cut, jvars1, full>>\n",
            "WithinJournals == ~full\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // Each fact the stock says comes off its journal, so the tally's
        // environment gives it nothing; the word to recount comes off the
        // tally's wire, so the stock's gives it the two others.
        assert!(!text.contains("Arrive2 =="), "{text}");
        assert_eq!(product.members[0].outside, ["stock.put", "stock.take"]);
        assert!(
            product.members[1].outside.is_empty(),
            "{:?}",
            product.members[1].outside
        );
        let counted: Vec<(&str, &str)> = product
            .counted
            .iter()
            .map(|counted| (counted.invariant.as_str(), counted.bound.as_str()))
            .collect();
        assert_eq!(
            counted,
            [
                ("WithinMost1", "the most events to `stock` (3)"),
                ("WithinMost2", "the most events to `tally` (2)"),
                ("WithinWires", "the most events a wire holds (1)"),
                ("WithinJournals", "the most entries a journal holds (2)"),
            ]
        );
        for pool in [
            "one session of the pool `stock`",
            "one session of the pool `tally`",
        ] {
            assert!(
                product.named.iter().any(|named| named == pool),
                "{:?}",
                product.named
            );
        }

        // The control: a tally that follows no journal is given each entry
        // by its environment, and the product holds no journal.
        let mut apart = shelf("shelf_exploration.scxml");
        apart.members[1].follows.clear();
        let unfollowed = write(&apart).expect("a product");
        assert!(unfollowed.journals.is_empty());
        assert!(unfollowed.promised().is_empty());
        assert_eq!(
            unfollowed.members[1].outside,
            ["shelf.added", "shelf.removed", "shelf.voided"]
        );
        for absent in [
            "JournalService",
            "VARIABLE full",
            "~full",
            "Said(",
            "Take2of1",
        ] {
            assert!(
                !unfollowed.text.contains(absent),
                "{absent:?} in\n{}",
                unfollowed.text
            );
        }
        assert!(
            unfollowed.text.contains("Arrive2 =="),
            "{}",
            unfollowed.text
        );
        assert!(
            unfollowed
                .counted
                .iter()
                .all(|counted| counted.invariant != "WithinJournals"),
            "{:?}",
            unfollowed.counted
        );
    }

    /// docs/adr/0214, D5 and D7: the most entries a journal holds is the
    /// exploration's to name, as the most events that arrive at the follower
    /// is its own exploration's; a follower whose pool keys its sessions by a
    /// field takes the entries of its key alone, which the one session a
    /// product holds is not, and is refused by name; and the follower reads
    /// the value a fact was said with by its own schema of the event. Turns
    /// red if a count the exploration does not name is assumed, a keyed
    /// follower is given every entry, or two schemas of one fact pass for
    /// one.
    #[test]
    fn a_journal_with_no_count_or_a_keyed_follower_is_not_judged() {
        let mut uncounted = shelf("shelf_exploration.scxml");
        uncounted.exploration.model.journal = None;
        assert_eq!(
            undeclared(&uncounted),
            [
                "names no most of the entries a journal holds (<sce:journal most>), and a member \
                 of the product follows the journal of another"
            ]
        );

        let mut open = shelf("shelf_exploration.scxml");
        open.members[1].documents.exploration.model.most = None;
        let problems = undeclared(&open);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with(
                "members of the product send the member `tally` events, and its exploration "
            ) && problems[0]
                .ends_with(" names no most of the events that arrive at it (<sce:outside most>)"),
            "{problems:?}"
        );

        let mut keyed = shelf("shelf_exploration.scxml");
        keyed.members[1].keyed_by = Some("item".to_string());
        assert_eq!(
            untranslated(&keyed),
            [
                "the member `tally` follows the journal of `stock` and keys its sessions by the field \
                 `item` of an entry's data (`sessions.key_from`), so a session of it takes the entries \
                 of its key alone: a product holds one session of a pool, which takes every \
                 entry, so this has no translation but for a pool that keeps one session \
                 (`key_from: none`) (docs/adr/0214, D5)"
            ]
        );

        // The two hold each fact by one schema, which each imports.
        let product = write(&shelf("shelf_exploration.scxml")).expect("a product");
        for fact in ["shelf.added", "shelf.removed", "shelf.voided"] {
            assert!(!held_apart(&product.members, 0, 1, fact), "{fact}");
        }
        let mut other = product.members.clone();
        other[1]
            .written
            .machine
            .tables
            .payloads
            .get_mut("shelf.added")
            .expect("the tally holds the data of an addition")
            .clear();
        assert!(held_apart(&other, 0, 1, "shelf.added"));
        assert!(!held_apart(&other, 0, 1, "shelf.removed"));
        // An event whose data the receiver holds none of is read by no schema.
        assert!(!held_apart(&other, 1, 0, "stock.recount"));
    }

    /// The fixture's deployment of an asker, an answerer and a reader in one
    /// causal group, with its properties, read with the exploration
    /// `exploration`.
    fn talk(exploration: &str) -> Documents {
        deployed("talk_properties.scxml", exploration)
    }

    /// docs/adr/0214, D6: what a member sends by a binding of `delivery:
    /// causal` is a change in the binding's group, whatever its route names,
    /// and comes to each other member of the group's view off an instance of
    /// CausalGroup: the step that sends it the group's Make, and a member
    /// taking it the group's Deliver, so once and after each change its maker
    /// had delivered. The change is no event the reader's exploration gives,
    /// and the most changes a group holds is a count a verdict names. Turns
    /// red if the group is no instance of the module a member relies on, a
    /// step that sends a change leaves the group as it was or makes it in
    /// another member's name, a member takes a change otherwise than by the
    /// group's Deliver, a change is still given by the reader's environment
    /// or comes to its maker, a group past its most no longer ends the
    /// search, the count or the module is no longer named, or a group no
    /// other member reads is instantiated.
    #[test]
    fn a_change_comes_to_each_member_of_the_group_after_its_past() {
        let documents = talk("talk_exploration.scxml");
        let view = Channel::Causal(CausalView {
            name: "talk".to_string(),
            machines: vec![
                "asker".to_string(),
                "answerer".to_string(),
                "reader".to_string(),
            ],
        });
        assert_eq!(documents.members[0].channels.get("talk"), Some(&view));
        assert_eq!(documents.members[1].channels.get("talk"), Some(&view));
        assert!(documents.members[2].channels.is_empty());
        assert_eq!(documents.members[0].heard_from, ["answerer"]);
        assert_eq!(documents.members[1].heard_from, ["asker"]);
        assert_eq!(documents.members[2].heard_from, ["answerer", "asker"]);
        let product = write(&documents).expect("a product");
        let routes = || BTreeSet::from(["#talk".to_string()]);
        assert_eq!(
            product.groups,
            [Group {
                name: "talk".to_string(),
                members: vec![0, 1, 2],
                authors: BTreeMap::from([(0, routes()), (1, routes())]),
            }]
        );
        assert!(product.wires.is_empty());
        assert!(product.journals.is_empty());
        let staged = product.promised();
        let [(module, promised)] = staged[..] else {
            panic!("the module of a causal group alone");
        };
        assert_eq!(module, "CausalGroup");
        for stated in [
            "MODULE CausalGroup",
            "\nMake(p_a, p_count) ==",
            "\nDeliver(p_m, p_i) ==",
        ] {
            assert!(promised.contains(stated), "missing {stated:?}");
        }
        let text = &product.text;
        for expected in [
            "VARIABLE crowded\n",
            "GroupMost == 2\n",
            "SentAmong(p_called, p_tos) ==\n    LET p_goes(p_c) ==\n            /\\ VariantTag(p_c) \
             = \"Send\"\n            /\\ VariantGetUnsafe(\"Send\", p_c).to \\in p_tos\n            \
             /\\ VariantGetUnsafe(\"Send\", p_c).via = \"\"\n    IN  SelectSeq(p_called, \
             p_goes)\n",
            "VARIABLES g1_log, g1_delivered, g1_carried\n",
            "gvars1 == <<g1_log, g1_delivered, g1_carried>>\n",
            "G1 == INSTANCE CausalGroup WITH\n    Members <- {1, 2, 3},\n    MaxChange <- \
             GroupMost,\n    log <- g1_log,\n    delivered <- g1_delivered\n",
            "Step1 ==\n    /\\ ~cut\n    /\\ ~crowded\n    /\\ (M1!PStep \\/ M1!PDueAny)\n    \
             /\\ UNCHANGED <<wires, cut>>\n    /\\ LET p_made1 == SentAmong(m1_told'.called, \
             {\"#talk\"})\n       IN  IF Len(g1_log) + Len(p_made1) > GroupMost\n           \
             THEN (crowded' = TRUE /\\ UNCHANGED <<gvars1>>)\n           ELSE (crowded' = \
             crowded /\\ (IF p_made1 = <<>> THEN UNCHANGED gvars1 ELSE (g1_carried' = \
             g1_carried \\o p_made1 /\\ G1!Make(1, Len(p_made1)))))\n    /\\ UNCHANGED \
             <<mvars2, mvars3>>\n",
            "G1!Make(2, Len(p_made1))",
            "Step3 ==\n    /\\ ~cut\n    /\\ ~crowded\n    /\\ (M3!PStep \\/ M3!PDueAny)\n    \
             /\\ UNCHANGED <<wires, cut>>\n    /\\ UNCHANGED <<gvars1, crowded, mvars1, \
             mvars2>>\n",
            "Arrive1 ==\n    /\\ ~cut\n    /\\ ~crowded\n    /\\ \\E p_e \\in Env1 : \
             M1!PArrive(p_e)\n    /\\ UNCHANGED <<wires, cut, gvars1, crowded, mvars2, \
             mvars3>>\n",
            "Group1to3 ==\n    /\\ ~cut\n    /\\ ~crowded\n    /\\ \\E p_i \\in DOMAIN g1_log \
             :\n           /\\ G1!Deliver(3, p_i)\n           /\\ \
             M3!PArrive(Carried(g1_carried[p_i]))\n    /\\ UNCHANGED <<wires, cut, \
             g1_carried, crowded, mvars1, mvars2>>\n",
            "ProductInit ==\n    /\\ M1!PInit\n    /\\ M2!PInit\n    /\\ M3!PInit\n    /\\ \
             wires = [p_w \\in WireNames |-> <<>>]\n    /\\ cut = FALSE\n    /\\ G1!Init\n    \
             /\\ g1_carried = <<>>\n    /\\ crowded = FALSE\n",
            "ProductNext ==\n    \\/ Step1\n    \\/ Arrive1\n    \\/ Step2\n    \\/ Step3\n    \
             \\/ Group1to1\n    \\/ Group1to2\n    \\/ Group1to3\n\n",
            "productVars == <<mvars1, mvars2, mvars3, wires, cut, gvars1, crowded>>\n",
            "WithinGroups == ~crowded\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // Each change comes off the group, so neither the answerer's
        // environment nor the reader's gives one; the word to ask is the
        // asker's environment's still.
        for absent in [
            "Arrive2 ==",
            "Arrive3 ==",
            "VARIABLE full",
            "JournalService",
        ] {
            assert!(!text.contains(absent), "{absent:?} in\n{text}");
        }
        assert_eq!(product.members[0].outside, ["ask.go"]);
        assert!(product.members[1].outside.is_empty());
        assert!(product.members[2].outside.is_empty());
        let counted: Vec<(&str, &str)> = product
            .counted
            .iter()
            .map(|counted| (counted.invariant.as_str(), counted.bound.as_str()))
            .collect();
        assert_eq!(
            counted,
            [
                ("WithinMost1", "the most events to `asker` (2)"),
                ("WithinMost2", "the most events to `answerer` (1)"),
                ("WithinMost3", "the most events to `reader` (2)"),
                ("WithinGroups", "the most changes a causal group holds (2)"),
            ]
        );

        // A prompt from outside is the eager answerer's environment's, beside
        // the changes it reads.
        let eager = write(&talk("talk_eager_exploration.scxml")).expect("a product");
        assert_eq!(eager.members[1].outside, ["talk.prompt"]);
        assert!(eager.text.contains("Arrive2 =="), "{}", eager.text);

        // The control: a group whose view names no other member of the
        // product is none of its groups, and what its maker sends by it goes
        // out of the product; each reader's environment gives it then.
        let mut apart = talk("talk_exploration.scxml");
        for (at, name) in [(0, "asker"), (1, "answerer")] {
            apart.members[at].channels.insert(
                "talk".to_string(),
                Channel::Causal(CausalView {
                    name: format!("{name}_alone"),
                    machines: vec![name.to_string()],
                }),
            );
        }
        let ungrouped = write(&apart).expect("a product");
        assert!(ungrouped.groups.is_empty());
        assert!(ungrouped.promised().is_empty());
        assert_eq!(
            ungrouped.members[2].outside,
            ["talk.asked", "talk.answered"]
        );
        for absent in ["CausalGroup", "crowded", "SentAmong(", "Group1to"] {
            assert!(
                !ungrouped.text.contains(absent),
                "{absent:?} in\n{}",
                ungrouped.text
            );
        }
        assert!(
            ungrouped
                .counted
                .iter()
                .all(|counted| counted.invariant != "WithinGroups"),
            "{:?}",
            ungrouped.counted
        );
    }

    /// docs/adr/0214, D6: a progress guarantee of a product with a causal
    /// group is judged with each member that reads a change of another
    /// taking it, which the group's retention and repair promise; a reader
    /// whose count withholds a change it has not delivered, and the group at
    /// its most, are bounds a behaviour may end at. Turns red if a reader is
    /// owed no delivery, its maker is owed one of its own change, a reader's
    /// count that withholds an undelivered change or a group at its most is
    /// left out of the formula, or what is owed is no longer named.
    #[test]
    fn a_member_of_a_causal_group_is_owed_the_changes_of_the_others() {
        let leads = write(&rewritten(
            talk("talk_exploration.scxml"),
            "talk_properties",
            "talk_deploy.yaml",
            r#"<sce:guarantee><sce:leads-to req="TALK-2"
                from="reader.In('waiting')" to="reader.In('heard')"/></sce:guarantee>"#,
        ))
        .expect("a product");
        assert_eq!(
            leads.fair,
            [
                "no member's interpreter is starved",
                "each delayed send of a member comes due",
                "each change of the causal group `talk` comes to `asker` (`delivery: causal`)",
                "each change of the causal group `talk` comes to `answerer` (`delivery: causal`)",
                "each change of the causal group `talk` comes to `reader` (`delivery: causal`)",
            ]
        );
        for expected in [
            "    /\\ WF_productVars(Group1to1)\n    /\\ WF_productVars(Group1to2)\n    /\\ \
             WF_productVars(Group1to3)\n\n",
            "Withheld3 ==\n    /\\ ~M3!WithinMost\n    /\\ m3_phase = \"loop\"\n    /\\ ((DOMAIN \
             g1_log \\ g1_delivered[3]) # {})\n\n",
            "ProductBoundReached ==\n    \\/ M1!BoundReached\n    \\/ <>[]Withheld1\n    \\/ \
             M2!BoundReached\n    \\/ <>[]Withheld2\n    \\/ M3!BoundReached\n    \\/ \
             <>[]Withheld3\n    \\/ <>[]crowded\n\n",
        ] {
            assert!(
                leads.text.contains(expected),
                "missing {expected:?} in\n{}",
                leads.text
            );
        }
    }

    /// The text of the action `name` of a product's module `text`, from its
    /// name to the blank line that ends it.
    fn action_text<'t>(text: &'t str, name: &str) -> &'t str {
        let head = format!("\n{name} ==\n");
        let at = text
            .find(&head)
            .unwrap_or_else(|| panic!("no action {name} in\n{text}"))
            + 1;
        let rest = &text[at..];
        &rest[..rest.find("\n\n").unwrap_or(rest.len())]
    }

    /// The talk fixture with the group's view cut to the asker and the
    /// answerer, so that the reader is no member of the group and its
    /// environment gives it what they say, held as the family `family`.
    fn talk_beside(family: Family) -> Documents {
        let mut documents = talk("talk_exploration.scxml");
        for at in [0, 1] {
            documents.members[at].channels.insert(
                "talk".to_string(),
                Channel::Causal(CausalView {
                    name: "talk".to_string(),
                    machines: vec!["asker".to_string(), "answerer".to_string()],
                }),
            );
        }
        documents.members[2].family = Some(family);
        documents
    }

    /// docs/adr/0214, D6 and the amendment of 2026-12-09: a causal group whose
    /// view names a member the product holds as a family is refused by name,
    /// since the group's model holds its members by their machines, one
    /// session each. Turns red if such a group is judged as though the family
    /// were one session.
    #[test]
    fn a_family_in_a_causal_groups_view_is_refused_by_name() {
        let mut documents = talk("talk_exploration.scxml");
        documents.members[2].family = Some(Family {
            sessions: 2,
            keyed: Keyed::Client,
            max_instances: None,
        });
        let refusals = untranslated(&documents);
        let expected = "the causal group `talk` names `reader` in its view, which the product \
                        holds as a family of sessions: a change of a group a family is in has no \
                        translation until each session is a member of the group of its own \
                        (docs/adr/0214, D6 and the amendment of 2026-12-09)";
        assert!(
            refusals.iter().any(|refusal| refusal == expected),
            "{refusals:?}"
        );
    }

    /// docs/adr/0214, D6 and the amendment of 2026-12-09, S14: where the
    /// product's events carry their origin, as beside an open machine, a
    /// change comes to its reader with its maker's address for its origin,
    /// told by the author the group's log holds; and the actions of the open
    /// machine's family leave the group as it is. Turns red if a change comes
    /// with no origin or another maker's, or an action of the family leaves
    /// the group's variables unsaid.
    #[test]
    fn a_change_beside_an_open_machine_comes_with_its_makers_origin() {
        let product = write(&talk_beside(Family {
            sessions: 2,
            keyed: Keyed::Opened,
            max_instances: Some(2),
        }))
        .expect("a product");
        let routes = || BTreeSet::from(["#talk".to_string()]);
        assert_eq!(
            product.groups,
            [Group {
                name: "talk".to_string(),
                members: vec![0, 1],
                authors: BTreeMap::from([(0, routes()), (1, routes())]),
            }]
        );
        assert_eq!(
            product.sessions,
            ["asker", "answerer", "reader[1]", "reader[2]"]
        );
        let text = &product.text;
        for (action, maker, reader) in [("Group1to1", 2, 1), ("Group1to2", 1, 2)] {
            let given = action_text(text, action);
            assert!(
                given.contains(&format!(
                    "/\\ M{reader}!PArrive(CASE g1_log[p_i].author = {maker} -> \
                     WithOrigin(Carried(g1_carried[p_i]), "
                )),
                "{given}"
            );
        }
        assert!(!text.contains("Group1to3 =="), "{text}");
        for action in ["OpenFamily3", "ArriveFamily3"] {
            let left = action_text(text, action);
            assert!(
                left.contains("gvars1") && left.contains("crowded"),
                "{left}"
            );
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S2: a run of a product
    /// that holds a family is placed by the sessions its actions number: a
    /// step or a delivery of a session at the member it is a session of, a
    /// delivery to a family at the family's member, and a change of a causal
    /// group at its reader. Turns red if a session's number is read as a
    /// member's, an action of a family is not placed, or a change is placed
    /// at another member.
    #[test]
    fn a_run_of_a_product_with_a_family_is_placed_by_its_sessions() {
        let mut documents = holders("holders_exploration.scxml");
        documents.members[2].family = Some(Family {
            sessions: 2,
            keyed: Keyed::Client,
            max_instances: None,
        });
        let product = write(&documents).expect("a product");
        assert_eq!(product.session_members, [0, 1, 2, 2]);
        let none = || vec![("cut", "FALSE".to_string())];
        let output = reported(&[
            ("", none()),
            ("Step4", vec![("m4_told", told(&[]))]),
            ("Deliver1toFamily3", none()),
            ("Deliver4to2", none()),
            ("Lose3to1", none()),
            ("ArriveFamily3", none()),
        ]);
        let said: Vec<(String, String)> = product
            .placed(&output)
            .expect("the run is placed")
            .into_iter()
            .map(|step| (step.member, step.what))
            .collect();
        let pair = |member: &str, what: &str| (member.to_string(), what.to_string());
        assert_eq!(
            said,
            [
                pair("ledger", "a step of its interpreter"),
                pair("ledger", "an event off the wire from `first`"),
                pair("second", "an event off the wire from `ledger[2]`"),
                pair("ledger", "the wire to `first` drops an event"),
                pair(
                    "ledger",
                    "an event from its environment, to one of its sessions"
                ),
            ]
        );
        for action in ["Step5", "Deliver1toFamily4", "Group1to1"] {
            let unknown = reported(&[("", none()), (action, none())]);
            assert!(product.placed(&unknown).is_err(), "{action} is placed");
        }

        let talked = write(&talk("talk_exploration.scxml")).expect("a product");
        let output = reported(&[("", none()), ("Group1to3", none())]);
        let placed = talked.placed(&output).expect("the run is placed");
        assert_eq!(
            (placed[0].member.as_str(), placed[0].what.as_str()),
            ("reader", "a change of the causal group `talk` comes to it")
        );
    }

    /// docs/adr/0214, D7: an exploration of a deployment names machines the
    /// deployment declares, each with an exploration of that machine's own
    /// document. Turns red if a member the deployment does not declare is
    /// taken, or a member is searched with the exploration of another
    /// machine.
    #[test]
    fn a_member_is_a_machine_of_the_deployment_explored_as_itself() {
        let read_with = |alter: &dyn Fn(&mut ExplorationModel)| {
            let documents = holders("holders_exploration.scxml");
            let mut exploration = documents.exploration.clone();
            alter(&mut exploration.model);
            let deployed = documents.deployment.clone();
            match read(
                documents.properties.clone(),
                exploration,
                deployed.clone(),
                &deployed,
                crate::formal::document_model::Reading::default(),
            ) {
                Err(Unread::Formal(FormalError::Declaration { problems, .. })) => problems,
                other => panic!(
                    "a declaration's problems, and not {:?}",
                    other.map(|read| read.members.len())
                ),
            }
        };
        let problems = read_with(&|explored: &mut ExplorationModel| {
            explored.members[0].machine = "nobody".to_string();
        });
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with("the member `nobody` is no machine of the deployment "),
            "{problems:?}"
        );
        let problems = read_with(&|explored: &mut ExplorationModel| {
            explored.members[2].exploration = "holders_first_exploration.scxml".to_string();
        });
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with("the member `ledger` is the machine ")
                && problems[0].contains("holders_ledger.scxml, and its exploration ")
                && problems[0].contains("holders_first_exploration.scxml explores the machine ")
                && problems[0].ends_with("holders_desk.scxml"),
            "{problems:?}"
        );
    }

    /// The lines of listen_server.scxml a run of its product is placed at:
    /// the import of its link, and the transitions that take the open, the
    /// close and a note after the close.
    const LISTEN_IMPORT: u32 = 9;
    const LISTEN_OPENED: u32 = 11;
    const LISTEN_CLOSED: u32 = 15;
    const LISTEN_STALE: u32 = 18;

    /// The fixture's server of a link its host opens, with its properties,
    /// read with the exploration `exploration`.
    fn listen(exploration: &str) -> Documents {
        deployed("listen_properties.scxml", exploration)
    }

    /// A report of TLC, in its tool mode, whose behaviour is `states`: each
    /// reached by the action named (none for the first), with the values of
    /// the variables printed.
    fn reported(states: &[(&str, Vec<(&str, String)>)]) -> String {
        let mut text = format!(
            "{}{}",
            said::invariant_violated("Guarantee1"),
            said::behaviour_follows()
        );
        for (at, (action, variables)) in states.iter().enumerate() {
            let header = if at == 0 {
                "<Initial predicate>".to_string()
            } else {
                format!(
                    "<{action} line 1, col 1 to line 2, col 2 of module listen_propertiesProduct>"
                )
            };
            let printed: Vec<String> = variables
                .iter()
                .map(|(name, value)| format!("/\\ {name} = {value}"))
                .collect();
            text.push_str(&said::state(at + 1, &header, &printed.join("\n")));
        }
        text
    }

    /// `told` as TLC prints it for a step that took the rows `fired`.
    fn told(fired: &[usize]) -> String {
        let rows: Vec<String> = fired.iter().map(ToString::to_string).collect();
        format!(
            "[called |-> <<>>, entered |-> <<>>, exited |-> <<>>, fired |-> <<{}>>]",
            rows.join(", ")
        )
    }

    /// docs/adr/0214, the amendment of 2026-12-09: a link a member imports
    /// whose host opens its instances is an instance of LinkChannel, of as
    /// many instances as the fewer of its capacity and the member's most, each
    /// handing on that most of frames; each event its host posts is the
    /// member's Arrive of it, with the value its exploration names, and none
    /// is its environment's; a row no transition takes arrives nowhere; the
    /// engine's promises of a link's frames are the product's constants, each
    /// given TRUE; and the host is owed nothing. Turns red if the link is no
    /// instance of the module its host promises, a post no longer arrives or
    /// arrives without its link's step, an event of the link is still given by
    /// the environment, a frame of a closed instance arrives, a part is no
    /// longer the product's or a run gives it FALSE, or another action no
    /// longer leaves the link as it is.
    #[test]
    fn a_link_a_member_imports_is_an_instance_of_its_model_whose_posts_arrive() {
        let documents = listen("listen_exploration.scxml");
        let product = write(&documents).expect("a product");
        assert_eq!(product.links.len(), 1);
        let link = &product.links[0];
        assert_eq!(link.member, 0);
        assert_eq!(link.alias, "peer");
        assert_eq!(link.line, Some(LISTEN_IMPORT));
        assert_eq!(link.capacity, 1);
        assert_eq!(link.listeners, 0);
        assert_eq!(link.opened, "peer.opened");
        assert_eq!(link.rows, ["peer.note", "peer.ping"]);
        assert_eq!(link.refused, None);
        assert!(!link.refusal_closes);
        assert_eq!(link.closed.as_deref(), Some("peer.closed"));
        // The ping, which no transition takes, is posted to no one; each other
        // event arrives with the one value the exploration names.
        let valued: Vec<&str> = link.values.keys().map(String::as_str).collect();
        assert_eq!(valued, ["peer.closed", "peer.note", "peer.opened"]);
        assert!(
            link.values.values().all(|values| values.len() == 1),
            "{:?}",
            link.values
        );
        let promised: Vec<&str> = product
            .promised()
            .into_iter()
            .map(|(module, _)| module)
            .collect();
        assert_eq!(promised, ["LinkChannel"]);
        for stated in [
            "MODULE LinkChannel",
            "\nHostOpen(i) ==",
            "\nDeliver(i, what) ==",
            "\nHostClose(i, c) ==",
        ] {
            assert!(LINK_CHANNEL.1.contains(stated), "missing {stated:?}");
        }
        assert!(
            product.members[0].outside.is_empty(),
            "{:?}",
            product.members[0].outside
        );
        assert!(product.members[0].document.ends_with("listen_server.scxml"));
        let text = &product.text;
        for expected in [
            "CONSTANTS DiscardStale, LostStops\n",
            "Env1 == {}\n",
            "K1 == INSTANCE LinkChannel WITH\n    N <- 1,\n    S <- 1,\n",
            "    P <- 0,\n",
            "    F <- 3,\n",
            "    DiscardStale <- DiscardStale,\n    RefusalKeepsOpen <- TRUE,\n    \
             LostStops <- LostStops,\n    inst <- k1_inst,\n",
            "    heard <- k1_heard\n",
            "Step1 ==\n    /\\ ~cut\n    /\\ (M1!PStep \\/ M1!PDueAny)\n    /\\ UNCHANGED <<wires, \
             cut>>\n    /\\ UNCHANGED <<kvars1>>\n",
            "Open1 ==\n    /\\ ~cut\n    /\\ \\E p_i \\in K1!Instances : K1!HostOpen(p_i)\n    /\\ \\E \
             p_e \\in Link1Opened : M1!PArrive(p_e)\n    /\\ UNCHANGED <<wires, cut>>\n",
            concat!(
                "Hear1Row1 ==\n",
                "    /\\ ~cut\n",
                "    /\\ \\E p_i \\in K1!Instances :\n",
                "           /\\ K1!Deliver(p_i, \"row\")\n",
                "           /\\ IF Len(k1_posted'[p_i]) > Len(k1_posted[p_i])\n",
                "              THEN \\E p_e \\in Link1Row1 : M1!PArrive(p_e)\n",
                "              ELSE UNCHANGED mvars1\n",
                "    /\\ UNCHANGED <<wires, cut>>\n",
            ),
            "Hear1Row2 ==\n    /\\ ~cut\n    /\\ \\E p_i \\in K1!Instances :\n           /\\ \
             K1!Deliver(p_i, \"row\")\n           /\\ UNCHANGED mvars1\n",
            concat!(
                "End1 ==\n",
                "    /\\ ~cut\n",
                "    /\\ \\E p_i \\in K1!Instances : \\E p_c \\in K1!Causes :\n",
                "           K1!HostClose(p_i, p_c)\n",
                "    /\\ \\E p_e \\in Link1Closed : M1!PArrive(p_e)\n",
                "    /\\ UNCHANGED <<wires, cut>>\n",
            ),
            "    /\\ cut = FALSE\n    /\\ K1!Init\n",
            "ProductNext ==\n    \\/ Step1\n    \\/ Open1\n    \\/ Hear1Row1\n    \\/ Hear1Row2\n    \
             \\/ End1\n\n",
            "productVars == <<mvars1, wires, cut, kvars1>>\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        for absent in ["Arrive1 ==", "Link1Row2 ==", "Refuse1", "HostAccept"] {
            assert!(!text.contains(absent), "{absent:?} in\n{text}");
        }
        let config = product.config(Check::Invariant("Guarantee1"));
        assert!(
            config.contains("    DiscardStale = TRUE\n    LostStops = TRUE\n"),
            "{config}"
        );
        let names = ["server"];
        assert_eq!(
            owed(
                &["server".to_string()],
                &names,
                &[],
                &[],
                &product.links,
                &[]
            ),
            [
                "no member's interpreter is starved",
                "each delayed send of a member comes due",
                "the host of the link `peer` `server` imports is owed nothing",
            ]
        );

        // The control: a product of no link names no part of one, and stages
        // no model of one.
        let alone = write(&holders("holders_exploration.scxml")).expect("a product");
        assert!(alone.links.is_empty());
        assert!(alone.promised().is_empty());
        assert!(!alone
            .config(Check::Invariant("Guarantee1"))
            .contains("DiscardStale"));
        for absent in ["LinkChannel", "DiscardStale", "kvars1", "Open1"] {
            assert!(
                !alone.text.contains(absent),
                "{absent:?} in\n{}",
                alone.text
            );
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-09: a link whose host accepts
    /// its instances on listeners opens each on one of them, and one whose
    /// host opens them on its own opens each on none. Turns red if a listened
    /// link opens on no listener, or another link on one.
    #[test]
    fn a_listened_link_opens_each_instance_on_a_listener() {
        assert_eq!(
            opening(2, 0),
            (
                "\\E p_i \\in K2!Instances : K2!HostOpen(p_i)".to_string(),
                "HostOpen"
            )
        );
        assert_eq!(
            opening(2, 3),
            (
                concat!(
                    "\\E p_i \\in K2!Instances : \\E p_l \\in K2!Listeners :\n",
                    "           K2!HostAccept(p_i, p_l)",
                )
                .to_string(),
                "HostAccept"
            )
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09: a link that posts its
    /// refusals hands each on as its event while the instance is open, of
    /// whichever kind its model gives the link, and discards one of an
    /// instance that is closed; the instance stays open, and the host closes
    /// it by its own step. A refusal no transition takes arrives nowhere.
    /// Turns red if a refusal is no step of the link's model, is of one kind
    /// alone whatever the link declares, closes the instance itself, or
    /// arrives where no transition takes it.
    #[test]
    fn a_refusal_of_a_link_arrives_as_posted_of_whichever_kind_its_link_holds() {
        let mut documents = listen("listen_exploration.scxml");
        documents.members[0].documents.machine.model.link_kinds[0].refused =
            Some("peer.refused".to_string());
        let product = write(&documents).expect("a product");
        let text = &product.text;
        for expected in [
            concat!(
                "Refuse1 ==\n",
                "    /\\ ~cut\n",
                "    /\\ \\E p_i \\in K1!Instances : \\E p_w \\in K1!Refusals :\n",
                "           /\\ K1!Deliver(p_i, p_w)\n",
                "           /\\ UNCHANGED mvars1\n",
                "    /\\ UNCHANGED <<wires, cut>>\n",
            ),
            "    \\/ Hear1Row2\n    \\/ Refuse1\n    \\/ End1\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        assert_eq!(product.links[0].refused.as_deref(), Some("peer.refused"));
        assert!(!product.links[0].values.contains_key("peer.refused"));
        assert!(!text.contains("Link1Refused"), "{text}");
        assert!(!text.contains("k1_inst'"), "{text}");
    }

    /// The fixture's server of a link its host opens, as `listen` reads it,
    /// over the link `link` (the text of listen_link.scxml) in place of its
    /// own: every document copied into `dir`, the link written there, and
    /// the documents read from there.
    fn listen_over(dir: &Path, link: &str) -> Documents {
        for name in [
            "listen_properties.scxml",
            "listen_deploy.yaml",
            "listen_server.scxml",
            "listen_server_exploration.scxml",
            "listen_exploration.scxml",
            "listen_frame.scxml",
        ] {
            std::fs::copy(fixture(name), dir.join(name)).expect("copy a document");
        }
        std::fs::write(dir.join("listen_link.scxml"), link).expect("write the link");
        match read_subject(
            &dir.join("listen_properties.scxml"),
            &dir.join("listen_exploration.scxml"),
            crate::formal::document_model::Reading::default(),
        ) {
            Ok(Subject::Deployment(documents)) => *documents,
            Ok(Subject::Machine(_)) => panic!("the documents of a deployment"),
            Err(refused) => panic!("the documents are read: {refused:?}"),
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-09: whether a refusal of a
    /// link can close its instance is the link's own, read from its framer as
    /// the link's generated pump is written from it
    /// (`crate::forge::link_rows::refusal_closes`), and each link's instance
    /// is given it alone: `RefusalKeepsOpen` FALSE where the link frames a
    /// stream by its framer's header and a header can be refused, here a
    /// length that counts the whole frame and may state less than the
    /// header; TRUE for a stream whose header refuses none, the fixture's own
    /// link, and for a link of datagrams. The engine's promises stay the
    /// product's constants, which every run gives TRUE, and no run gives the
    /// link's fact. Turns red if a link's instance is given another value
    /// than its framer says, the value is one constant of the product, or the
    /// product's import of the link reads another fact than the link's.
    #[test]
    fn a_link_s_instance_is_given_whether_its_refusal_closes_as_its_framer_says() {
        let committed = std::fs::read_to_string(fixture("listen_link.scxml")).expect("the link");
        let datagram = committed
            .replace(
                "<sce:link-class>tcp</sce:link-class>",
                "<sce:link-class>udp</sce:link-class>",
            )
            .replace(
                r#"<sce:framer ref="listen_frame" length-field="length"/>"#,
                r#"<sce:framer ref="listen_frame"/>"#,
            );
        assert!(
            datagram.contains("<sce:link-class>udp</sce:link-class>")
                && datagram.contains(r#"<sce:framer ref="listen_frame"/>"#),
            "the copy reads datagrams"
        );
        let dir = tempfile::tempdir().expect("a scratch directory");
        let datagrams = listen_over(dir.path(), &datagram);
        let lost = deployed(
            "listen_lost_properties.scxml",
            "listen_lost_exploration.scxml",
        );
        let lost_link = std::fs::read_to_string(fixture("listen_lost_link.scxml")).expect("a link");
        assert!(
            lost_link.contains("<sce:link-class>tcp</sce:link-class>")
                && lost_link.contains(r#"length-counts="frame""#),
            "the lost link reads a stream by a length that counts the frame"
        );
        for (name, documents, closes) in [
            (
                "a stream whose header refuses none",
                listen("listen_exploration.scxml"),
                false,
            ),
            ("a link of datagrams", datagrams, false),
            ("a stream whose header can be refused", lost, true),
        ] {
            assert_eq!(
                documents.members[0].documents.machine.model.link_kinds[0].refusal_closes, closes,
                "{name}: the import"
            );
            let product = write(&documents).expect("a product");
            assert_eq!(product.links[0].refusal_closes, closes, "{name}: the link");
            let given = if closes { "FALSE" } else { "TRUE" };
            let text = &product.text;
            for expected in [
                "CONSTANTS DiscardStale, LostStops\n".to_string(),
                format!(
                    "    DiscardStale <- DiscardStale,\n    RefusalKeepsOpen <- {given},\n    \
                     LostStops <- LostStops,\n"
                ),
            ] {
                assert!(
                    text.contains(&expected),
                    "{name}: missing {expected:?} in\n{text}"
                );
            }
            let config = product.config(Check::Invariant("Guarantee1"));
            assert!(
                config.contains("    DiscardStale = TRUE\n    LostStops = TRUE\n"),
                "{name}: {config}"
            );
            assert!(!config.contains("RefusalKeepsOpen"), "{name}: {config}");
        }

        // The link that loses its boundary declares its refusal, which is a
        // step of its model of either kind and arrives nowhere: the server
        // takes none.
        let product = write(&deployed(
            "listen_lost_properties.scxml",
            "listen_lost_exploration.scxml",
        ))
        .expect("a product");
        assert_eq!(product.links[0].refused.as_deref(), Some("peer.refused"));
        assert!(
            product.text.contains(concat!(
                "    /\\ \\E p_i \\in K1!Instances : \\E p_w \\in K1!Refusals :\n",
                "           /\\ K1!Deliver(p_i, p_w)\n",
                "           /\\ UNCHANGED mvars1\n",
            )),
            "{}",
            product.text
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09: an event of a link that a
    /// transition of the member takes arrives with a value its exploration
    /// names, so one the exploration names no value of is a problem of the
    /// declaration, and so is a member whose exploration names no most of
    /// what arrives at it; an event no transition takes needs no value. Turns
    /// red if a value or a count is assumed where none is named, or a value is
    /// asked of an event that arrives nowhere.
    #[test]
    fn a_link_event_taken_with_no_value_or_no_most_is_a_problem_of_the_declaration() {
        let mut unnamed = listen("listen_exploration.scxml");
        let explored = &mut unnamed.members[0].documents.exploration.model;
        explored.outside.retain(|event| event != "peer.closed");
        explored
            .payloads
            .retain(|given| given.name != "peer.closed");
        let problems = undeclared(&unnamed);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with("the member `server` takes `peer.closed`, which the host of the link `peer` it imports posts")
                && problems[0].contains("names no value of it"),
            "{problems:?}"
        );
        let mut uncounted = listen("listen_exploration.scxml");
        uncounted.members[0].documents.exploration.model.most = None;
        let problems = undeclared(&uncounted);
        assert!(
            problems.iter().any(|problem| problem.starts_with(
                "the member `server` imports the link `peer`, whose host posts it events"
            ) && problem
                .contains("names no most of the events that arrive at it")),
            "{problems:?}"
        );
        assert!(
            !problems.iter().any(|problem| problem.contains("peer.ping")),
            "{problems:?}"
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09: every constant of a link's
    /// model is given by the product, and one it has no value for is refused
    /// by name, never left to a default. Turns red if an unknown constant of
    /// the model is passed over.
    #[test]
    fn a_constant_of_the_links_model_the_product_gives_no_value_is_refused() {
        let documents = listen("listen_exploration.scxml");
        let product = write(&documents).expect("a product");
        let owner = Instance::of(
            1,
            (product.members[0].name.as_str(), None),
            &product.members[0],
            &documents.members[0],
        )
        .expect("the member's instance");
        let model = "---- MODULE LinkChannel ----\nCONSTANTS N, Extra\nVARIABLES inst\n====\n";
        match LinkInstance::of(1, &product.links[0], &owner, &documents.members, model) {
            Err(FormalError::NoTranslation { refusals, .. }) => {
                assert_eq!(refusals.len(), 1, "{refusals:?}");
                assert!(
                    refusals[0].contains("declares the constant `Extra`"),
                    "{refusals:?}"
                );
            }
            Err(other) => panic!("no translation, and not {other:?}"),
            Ok(_) => panic!("no translation of `Extra`"),
        }
        let given = LinkInstance::of(
            1,
            &product.links[0],
            &owner,
            &documents.members,
            LINK_CHANNEL.1,
        )
        .expect("every constant of the model is given");
        assert_eq!(given.variables.first().map(String::as_str), Some("k1_inst"));
        assert_eq!(given.variables.last().map(String::as_str), Some("k1_heard"));
    }

    /// docs/adr/0214, the amendment of 2026-12-09: a run of a product is placed
    /// in its documents step by step: a step of the member at the lines of the
    /// transitions it took, a step of its link at the line of the link's
    /// import, saying what it posted, and a frame of a closed instance as
    /// discarded. Turns red if a step is placed at another line, a row is read
    /// as another, a post is said to be a discard, or a step no action of the
    /// product took is placed.
    #[test]
    fn a_run_of_the_product_is_placed_at_the_lines_of_its_transitions_and_import() {
        let text = std::fs::read_to_string(fixture("listen_server.scxml")).expect("the fixture");
        let written: Vec<&str> = text.lines().collect();
        for (line, holds) in [
            (LISTEN_IMPORT, r#"kind="link""#),
            (LISTEN_OPENED, r#"event="peer.opened""#),
            (LISTEN_CLOSED, r#"event="peer.closed""#),
            (LISTEN_STALE, r#"target="stale""#),
        ] {
            let at = written[line as usize - 1];
            assert!(at.contains(holds), "line {line}: {at}");
        }
        let product = write(&listen("listen_exploration.scxml")).expect("a product");
        let rows = &product.members[0].written.rows;
        let row = |source: &str, index: u32| -> usize {
            let fired = Fired {
                source: source.to_string(),
                index,
            };
            rows.iter()
                .position(|row| row.as_ref() == Some(&fired))
                .map(|at| at + 1)
                .expect("a row of the transition")
        };
        let (opened, closed, stale) = (row("idle", 0), row("open", 1), row("ended", 0));
        let none = "<<<<>>>>";
        let open = r#"<<<<[kind |-> "opened", reason |-> "none", unsent |-> 0]>>>>"#;
        let ended = r#"<<<<[kind |-> "opened", reason |-> "none", unsent |-> 0], [kind |-> "closed", reason |-> "peer", unsent |-> 0]>>>>"#;
        let stale_post = r#"<<<<[kind |-> "opened", reason |-> "none", unsent |-> 0], [kind |-> "closed", reason |-> "peer", unsent |-> 0], [kind |-> "row", reason |-> "none", unsent |-> 0]>>>>"#;
        let state = |fired: &[usize], posted: &str| {
            vec![("m1_told", told(fired)), ("k1_posted", posted.to_string())]
        };
        let output = reported(&[
            ("", state(&[], none)),
            ("Step1", state(&[], none)),
            ("Open1", state(&[], open)),
            ("Step1", state(&[opened], open)),
            ("End1", state(&[], ended)),
            ("Step1", state(&[closed], ended)),
            ("Hear1Row1", state(&[], stale_post)),
            ("Step1", state(&[stale], stale_post)),
            ("Hear1Row1", state(&[], stale_post)),
        ]);
        let placed = product.placed(&output).expect("the run is placed");
        let said: Vec<(&str, &[u32], &str)> = placed
            .iter()
            .map(|step| {
                (
                    step.action.as_str(),
                    step.lines.as_slice(),
                    step.what.as_str(),
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                ("Step1", &[][..], "a step of its interpreter"),
                (
                    "Open1",
                    &[LISTEN_IMPORT][..],
                    "the host opens an instance of the link `peer`, posting `peer.opened`"
                ),
                ("Step1", &[LISTEN_OPENED][..], "a step of its interpreter"),
                (
                    "End1",
                    &[LISTEN_IMPORT][..],
                    "the host closes an instance of the link `peer`, posting `peer.closed`"
                ),
                ("Step1", &[LISTEN_CLOSED][..], "a step of its interpreter"),
                (
                    "Hear1Row1",
                    &[LISTEN_IMPORT][..],
                    "the link `peer` hands on a frame as `peer.note`"
                ),
                ("Step1", &[LISTEN_STALE][..], "a step of its interpreter"),
                (
                    "Hear1Row1",
                    &[LISTEN_IMPORT][..],
                    "the link `peer` discards a frame of an instance it closed"
                ),
            ]
        );
        assert!(placed
            .iter()
            .all(|step| step.member == "server" && step.document.ends_with("listen_server.scxml")));
        let words = in_documents(&placed);
        assert!(
            words.starts_with(
                "the run in the documents:\n  1. `server`: a step of its interpreter\n"
            ),
            "{words}"
        );
        assert!(
            words.contains(&format!(
                "\n  3. `server`: a step of its interpreter ({}:{LISTEN_OPENED})",
                product.members[0].document.display()
            )),
            "{words}"
        );

        // A row of the link no transition takes is said so, and a step no
        // action of the product took is not placed.
        let ping = reported(&[
            ("", state(&[], open)),
            ("Hear1Row2", state(&[], stale_post)),
        ]);
        let placed = product.placed(&ping).expect("the run is placed");
        assert_eq!(
            placed[0].what,
            "the link `peer` hands on a frame as `peer.ping`, which no transition takes"
        );
        for action in ["Hear1Row3", "Open2", "Step2", "Nothing1"] {
            let unknown = reported(&[("", state(&[], none)), (action, state(&[], none))]);
            assert!(product.placed(&unknown).is_err(), "{action} is placed");
        }
        assert!(product.placed("no behaviour").is_err());
    }

    /// docs/adr/0214, the amendment of 2026-12-09: a refusal is placed at the
    /// import of its link, as posted, as the refusal of a header that lost
    /// the stream's boundary and closes the instance, or as discarded. Turns
    /// red if the three are told apart otherwise than by what the link posted
    /// and whether its stream lost its boundary in the step.
    #[test]
    fn a_refusal_is_placed_as_what_its_link_did_with_it() {
        let mut product = write(&listen("listen_exploration.scxml")).expect("a product");
        product.links[0].refused = Some("peer.refused".to_string());
        let step = |posted: &str, lost: &str| {
            vec![
                ("k1_posted", posted.to_string()),
                ("k1_lost", lost.to_string()),
            ]
        };
        let output = reported(&[
            ("", step("<<a>>", "<<FALSE>>")),
            ("Refuse1", step("<<b>>", "<<FALSE>>")),
            ("Refuse1", step("<<c>>", "<<TRUE>>")),
            ("Refuse1", step("<<c>>", "<<TRUE>>")),
        ]);
        let what: Vec<String> = product
            .placed(&output)
            .expect("the run is placed")
            .into_iter()
            .map(|step| {
                assert_eq!(step.lines, [LISTEN_IMPORT]);
                step.what
            })
            .collect();
        assert_eq!(
            what,
            [
                "the link `peer` posts a refusal as `peer.refused`",
                "the link `peer` posts the refusal of a header as `peer.refused`, which \
                 closes the instance: its stream lost where its frames start",
                "the link `peer` discards a refusal of an instance it closed",
            ]
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09: a step that is no step of a
    /// member or of a link is placed by the member it comes to: an arrival
    /// from the environment, a delivery off a wire, a wire's loss, an entry of
    /// a journal. Turns red if one is placed by the other member of its pair.
    #[test]
    fn a_step_of_a_wire_a_journal_or_the_environment_is_placed_by_its_member() {
        let product = write(&shelf("shelf_exploration.scxml")).expect("a product");
        let output = reported(&[
            ("", vec![("cut", "FALSE".to_string())]),
            ("Arrive1", vec![("cut", "FALSE".to_string())]),
            ("Deliver2to1", vec![("cut", "FALSE".to_string())]),
            ("Lose2to1", vec![("cut", "FALSE".to_string())]),
            ("Take2of1", vec![("cut", "FALSE".to_string())]),
        ]);
        let said: Vec<(String, String, bool)> = product
            .placed(&output)
            .expect("the run is placed")
            .into_iter()
            .map(|step| (step.member, step.what, step.lines.is_empty()))
            .collect();
        assert_eq!(
            said,
            [
                (
                    "stock".to_string(),
                    "an event from its environment".to_string(),
                    true
                ),
                (
                    "stock".to_string(),
                    "an event off the wire from `tally`".to_string(),
                    true
                ),
                (
                    "tally".to_string(),
                    "the wire to `stock` drops an event".to_string(),
                    true
                ),
                (
                    "tally".to_string(),
                    "an entry of the journal of `stock`".to_string(),
                    true
                ),
            ]
        );
    }

    /// The family a member is read as and the one session it is named as,
    /// where it is one.
    type ReadAs = (Option<Family>, Option<&'static str>);

    /// The problems `read` finds in `documents` read with their exploration
    /// altered by `alter` and of the deployment `deployment` of the fixture,
    /// or the family each member is held as.
    fn families_read(
        documents: &Documents,
        deployment: &str,
        alter: &dyn Fn(&mut ExplorationModel),
    ) -> Result<Vec<ReadAs>, Vec<String>> {
        let mut exploration = documents.exploration.clone();
        alter(&mut exploration.model);
        let deployed = fixture(deployment);
        match read(
            documents.properties.clone(),
            exploration,
            deployed.clone(),
            &deployed,
            crate::formal::document_model::Reading::default(),
        ) {
            Ok(read) => Ok(read
                .members
                .into_iter()
                .map(|member| (member.family, member.one_of))
                .collect()),
            Err(Unread::Formal(FormalError::Declaration { problems, .. })) => Err(problems),
            Err(other) => panic!("a declaration's problems or the documents, and not {other:?}"),
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S1: a member whose
    /// exploration names how many sessions the product holds is a family of
    /// that many where the deployment runs it as a keyed pool, and the one
    /// session of D6, then exact, where the pool keys by nothing and one is
    /// named; more than one of such a pool, or any of a machine that runs as
    /// one session, is a problem of the declaration. Turns red if a family
    /// is read of a machine that is one session or of a pool that keeps one,
    /// a pool's key is read otherwise than its `key_from`, or a member that
    /// names no sessions stops being named as the one session of its pool.
    #[test]
    fn a_family_is_of_a_pool_and_as_large_as_the_exploration_names() {
        let holders = holders("holders_exploration.scxml");
        let ledger_of = |count: Option<u32>| {
            move |explored: &mut ExplorationModel| explored.members[2].sessions = count
        };
        assert_eq!(
            families_read(&holders, "holders_pool_deploy.yaml", &ledger_of(Some(2))),
            Ok(vec![
                (None, None),
                (None, None),
                (
                    Some(Family {
                        sessions: 2,
                        keyed: Keyed::Client,
                        max_instances: None
                    }),
                    None
                ),
            ])
        );
        assert_eq!(
            families_read(&holders, "holders_pool_deploy.yaml", &ledger_of(None)),
            Ok(vec![
                (None, None),
                (None, None),
                (None, Some("session of the pool")),
            ])
        );
        assert_eq!(
            families_read(
                &holders,
                "holders_deploy.yaml",
                &|explored: &mut ExplorationModel| { explored.members[0].sessions = Some(2) }
            ),
            Err(vec![
                "the member `first` holds 2 sessions (`sessions`), and the deployment runs it as \
                 one session: neither a pool (`sessions:`) nor an open machine (`instances: open`)"
                    .to_string()
            ])
        );
        let shelf = shelf("shelf_exploration.scxml");
        let stock_of = |count: u32| {
            move |explored: &mut ExplorationModel| explored.members[0].sessions = Some(count)
        };
        assert_eq!(
            families_read(&shelf, "shelf_deploy.yaml", &stock_of(2)),
            Err(vec![
                "the member `stock` holds 2 sessions (`sessions`), and the pool keys its \
                 sessions by nothing (`key_from: none`), so it keeps one"
                    .to_string()
            ])
        );
        assert_eq!(
            families_read(&shelf, "shelf_deploy.yaml", &stock_of(1)),
            Ok(vec![(None, None), (None, Some("session of the pool"))])
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S2 to S5: a family is a
    /// copy of the member's module for each session, dormant until an event
    /// opens it at the least dormant index; a pool keyed by the client gives
    /// each event to the session of the machine that sent it, and each
    /// session sends on a wire of its own. Turns red if a copy is
    /// instantiated under another module or over another copy's variables,
    /// a dormant copy steps, an event is given to a session of another key,
    /// a session's sends share a wire with another's, the search goes on
    /// past the sessions the product holds, or the account of a run names a
    /// session otherwise.
    #[test]
    fn a_pool_is_a_family_of_copies_each_given_the_events_of_its_key() {
        let mut documents = holders("holders_exploration.scxml");
        documents.members[2].family = Some(Family {
            sessions: 2,
            keyed: Keyed::Client,
            max_instances: None,
        });
        let product = write(&documents).expect("a product");
        assert_eq!(
            product.sessions,
            ["first", "second", "ledger[1]", "ledger[2]"]
        );
        assert_eq!(
            product.legend(),
            "the machines of the product: m1 is `first`, m2 is `second`, m3 is `ledger[1]`, \
             m4 is `ledger[2]`"
        );
        let wire = |from: usize, to: usize, ordered: bool| Wire {
            from,
            to,
            ordered,
            durable: false,
            instances: false,
        };
        assert_eq!(
            product.wires,
            [
                wire(0, 2, true),
                wire(1, 2, false),
                wire(2, 0, false),
                wire(2, 1, false),
                wire(3, 0, false),
                wire(3, 1, false)
            ]
        );
        let text = &product.text;
        for expected in [
            "M3 == INSTANCE holders_ledgerMember3Properties WITH\n",
            "M4 == INSTANCE holders_ledgerMember3Properties WITH\n",
            "VARIABLE spent\n",
            "VARIABLE f3\n\nSessions3 == 1..2\n",
            "Ended3(p_j) ==\n    CASE p_j = 1 -> (m3_phase = \"end\")\n      [] p_j = 2 -> \
             (m4_phase = \"end\")\n",
            "Give3(p_j, p_e) ==\n    CASE p_j = 1 -> (M3!PArrive(p_e) /\\ UNCHANGED <<mvars4>>)\n      \
             [] p_j = 2 -> (M4!PArrive(p_e) /\\ UNCHANGED <<mvars3>>)\n",
            "THEN /\\ f3' = [f3 EXCEPT ![Least3] = <<p_k>>]\n",
            "ELSE /\\ spent' = TRUE\n         /\\ UNCHANGED <<f3, mvars3, mvars4>>\n",
            "Step3 ==\n    /\\ ~cut\n    /\\ ~spent\n    /\\ f3[1] # <<>>\n",
            "Step4 ==\n    /\\ ~cut\n    /\\ ~spent\n    /\\ f3[2] # <<>>\n",
            "![\"ledger[1]->first\"] = @ \\o SentTo(m3_told'.called, \"#first\")",
            "![\"ledger[2]->first\"] = @ \\o SentTo(m4_told'.called, \"#first\")",
            "Deliver1toFamily3 ==\n",
            "/\\ Into3(Carried(wires[\"first->ledger\"][p_i]), \"first\")\n",
            "/\\ Into3(Carried(wires[\"second->ledger\"][p_i]), \"second\")\n",
            "Deliver4to2 ==\n",
            "/\\ f3 = [p_j \\in Sessions3 |-> <<>>]\n    /\\ spent = FALSE\n",
            "WithinSessions == ~spent\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        assert!(!text.contains("Deliver1to3 =="), "{text}");
        // The ledger's environment gives it nothing in the product.
        assert!(!text.contains("ArriveFamily3 =="), "{text}");
        assert!(
            product
                .counted
                .iter()
                .any(|counted| counted.invariant == "WithinSessions"
                    && counted.bound == "the most sessions a pool holds (`ledger`: 2)"),
            "{:?}",
            product.counted
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S6: a guarantee that reads
    /// a family is stated of each of its sessions, as their conjunction, and
    /// a possibility as their disjunction; each statement reads the one
    /// session's record alone. Turns red if a session goes unstated, a
    /// statement reads another session's record, or a possibility must hold
    /// of every session at once.
    #[test]
    fn a_guarantee_that_reads_a_family_is_stated_of_each_session() {
        let mut documents = judged_by(
            r#"<sce:guarantee>
                <sce:always req="HOLDERS-1" cond="ledger.held"/>
                <sce:possible req="HOLDERS-2" cond="ledger.held"/>
            </sce:guarantee>"#,
        );
        documents.members[2].family = Some(Family {
            sessions: 2,
            keyed: Keyed::Client,
            max_instances: None,
        });
        let product = write(&documents).expect("a product");
        let text = &product.text;
        for expected in [
            "\\* HOLDERS-1\nGuarantee1 ==\n    ((m3_obs.made) => (m3_obs.data.held)) /\\ \
             ((m4_obs.made) => (m4_obs.data.held))\n\n",
            "Guarantee1Stronger1 ==\n    ((m3_obs.made) => (FALSE)) /\\ ((m4_obs.made) => \
             (FALSE))\n\n",
            "\\* HOLDERS-2\nGuarantee2 ==\n    (((m3_obs.made) /\\ (m3_obs.data.held))) \\/ \
             (((m4_obs.made) /\\ (m4_obs.data.held)))\n\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0115, D9, the amendment of 2026-12-11: a possibility of a
    /// deployment asked from a condition states the condition by an operator
    /// of its own, guarded by the machines it reads as its `cond` is, and a
    /// part of it made stronger makes one of its own; over a family of more
    /// than one session it is refused by name, since the element does not
    /// say how the sessions of the two conditions meet. Turns red if the
    /// condition is not written or is guarded by another machine, a part
    /// made stronger is asked from another condition than its own, or the
    /// sessions of a family are joined as if the element said how.
    #[test]
    fn a_possibility_of_a_deployment_is_asked_from_its_condition() {
        let body = r#"<sce:guarantee>
                <sce:possible req="HOLDERS-7" from="first.In('asking')" cond="ledger.held"/>
            </sce:guarantee>"#;
        let product = write(&judged_by(body)).expect("a product");
        let text = &product.text;
        for expected in [
            "\\* HOLDERS-7\nGuarantee1 ==\n    ((m3_obs.made) /\\ (m3_obs.data.held))\n\n",
            "Guarantee1From ==\n    ((m1_obs.made) /\\ (\"asking\" \\in m1_obs.conf))\n\n",
            "Guarantee1Stronger2From ==\n    ((m1_obs.made) /\\ (TRUE))\n\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let possible = &product.guarantees[0];
        assert_eq!(possible.from.as_deref(), Some("Guarantee1From"));
        let from: Vec<Option<&str>> = possible
            .strengthened
            .iter()
            .map(|made| made.from.as_deref())
            .collect();
        assert_eq!(
            from,
            [Some("Guarantee1From"), Some("Guarantee1Stronger2From")]
        );

        let mut family = judged_by(body);
        family.members[2].family = Some(Family {
            sessions: 2,
            keyed: Keyed::Client,
            max_instances: None,
        });
        assert_eq!(
            untranslated(&family),
            [
                "`HOLDERS-7` (<sce:possible>): a possibility asked from a condition over a \
                 family of more than one session, which has no translation: the element does not \
                 say whether each session is asked from where its own condition holds or one from \
                 where any holds"
            ]
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S4 and S8: what a family
    /// has no translation for yet is refused by name: a send to an open
    /// machine, which names no instance; a journal kept by more than one
    /// session; and a follower held as a family that reads no key from an
    /// entry. Turns red if any of the three is judged as something it is
    /// not.
    #[test]
    fn what_a_family_cannot_yet_be_given_is_refused_by_name() {
        let mut opened = holders("holders_exploration.scxml");
        opened.members[2].family = Some(Family {
            sessions: 2,
            keyed: Keyed::Opened,
            max_instances: Some(2),
        });
        let sent = |by: &str| {
            format!(
                "the member `{by}` sends `#ledger`, an open machine the product holds as a \
                 family of instances, and names no instance of it: an instance is reached by \
                 the route of its machine's instances, `mesh://ledger/{{instance}}` \
                 (docs/adr/0214, the amendment of 2026-12-09, S4 and S17)"
            )
        };
        assert_eq!(untranslated(&opened), [sent("first"), sent("second")]);

        let mut kept = shelf("shelf_exploration.scxml");
        kept.members[0].family = Some(Family {
            sessions: 2,
            keyed: Keyed::Client,
            max_instances: None,
        });
        assert_eq!(
            untranslated(&kept),
            [
                "the member `tally` follows the journal of `stock`, which the product holds as a \
                 family of more than one session, each keeping a journal of its own: this has no \
                 translation until the product instantiates JournalService with a stream for \
                 each session (docs/adr/0214, the amendment of 2026-12-09, S8)"
            ]
        );

        let mut unkeyed = shelf("shelf_exploration.scxml");
        unkeyed.members[1].family = Some(Family {
            sessions: 2,
            keyed: Keyed::Client,
            max_instances: None,
        });
        assert_eq!(
            untranslated(&unkeyed),
            [
                "the member `tally` follows the journal of `stock` and is held as a family of \
                 sessions that reads no key from an entry's data: an entry finds the session of \
                 its key only in a pool keyed by a field of it (`sessions.key_from: \
                 data.<field>`) (docs/adr/0214, the amendment of 2026-12-09, S8)"
            ]
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S4 and S8: a pool keyed by
    /// a field reads each event's key from that field, so a follower of a
    /// journal held as such a family takes each entry into the session of
    /// its key; an event that carries no such field is a problem of the
    /// declaration. Turns red if a key is read from another field or of an
    /// event that does not carry it, an entry is given to a session without
    /// its key, or an event with no key is taken.
    #[test]
    fn a_pool_keyed_by_a_field_takes_each_entry_into_the_session_of_its_key() {
        let mut keyed = shelf("shelf_exploration.scxml");
        keyed.members[1].family = Some(Family {
            sessions: 2,
            keyed: Keyed::Field("item".to_string()),
            max_instances: None,
        });
        let product = write(&keyed).expect("a product");
        assert_eq!(product.sessions, ["stock", "tally[1]", "tally[2]"]);
        let text = &product.text;
        for expected in [
            "Key2(p_e) ==\n    CASE VariantTag(p_e) = \"Ev_shelf_2eadded\" -> \
             VariantGetUnsafe(\"Ev_shelf_2eadded\", p_e).item\n      [] ",
            "VariantTag(p_e) = \"Ev_shelf_2evoided\" -> VariantGetUnsafe(\"Ev_shelf_2evoided\", \
             p_e).item\n\n",
            "TakeFamily2of1 ==\n",
            "/\\ Into2(Carried(Head(j1_carried)), Key2(Carried(Head(j1_carried))))\n",
            "Deliver2to1 ==\n",
            "Deliver3to1 ==\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }

        let mut unkeyed = shelf("shelf_exploration.scxml");
        unkeyed.members[1].family = Some(Family {
            sessions: 2,
            keyed: Keyed::Field("shelf".to_string()),
            max_instances: None,
        });
        let problems = undeclared(&unkeyed);
        let events: Vec<&str> = problems
            .iter()
            .filter_map(|problem| problem.strip_prefix("the event `"))
            .filter_map(|rest| rest.split('`').next())
            .collect();
        assert_eq!(
            events,
            ["shelf.added", "shelf.removed", "shelf.voided"],
            "{problems:?}"
        );
        assert!(
            problems
                .iter()
                .all(|problem| problem.contains("by the field `shelf` of an event's data")),
            "{problems:?}"
        );
    }

    /// The fixture's deployment with the ledger held as `sessions` instances
    /// of an open machine of which the deployment lets `most` stand at once,
    /// or as no family where `sessions` is none, and each desk sending its
    /// request to the instance `mesh://ledger/1` where it sent `#ledger`.
    fn instanced(sessions: Option<u32>, most: u32) -> Documents {
        let mut documents = holders("holders_exploration.scxml");
        documents.members[2].family = sessions.map(|sessions| Family {
            sessions,
            keyed: Keyed::Opened,
            max_instances: Some(most),
        });
        for desk in &mut documents.members[..2] {
            let model = &mut desk.documents.machine.model;
            // The parser names error.communication among the events of a
            // document that computes a target.
            model.events.insert(ERROR_COMMUNICATION.to_string());
            let send = model
                .states
                .get_mut("idle")
                .expect("the state idle")
                .transitions[0]
                .actions
                .iter_mut()
                .find(|action| action.event == "ledger.reserve")
                .expect("the request");
            send.target.clear();
            send.targetexpr = "'mesh://ledger/1'".to_string();
            send.targets = vec!["mesh://ledger/{instance}".to_string()];
        }
        documents
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S13, S14, S16 and S18: a
    /// send to an instance of an open machine goes over a wire of its own
    /// from each session of the sender to the family, and the instance that
    /// stands under the id the send names, the text of its index, takes it
    /// with the sender's address for its origin; where none does the event
    /// is lost, and where the family holds every instance the router lets
    /// stand and none stands under the id, the sender is given
    /// error.communication from its own machine. Every member then carries
    /// its events' origin, and an event off any wire comes with its sender's
    /// address. Turns red if the send is put on a wire to the machine's name
    /// or on none, an instance is found by another id, a dormant or ended
    /// instance takes the event, the origin is left empty or names another
    /// session, the router's answer is given where it has room or not given
    /// where it has none, a member stops carrying the origin, or the verdict
    /// stops naming the ids the router binds as a bound.
    #[test]
    fn a_send_to_an_instance_is_taken_by_the_instance_under_its_id() {
        let product = write(&instanced(Some(2), 2)).expect("a product");
        assert_eq!(
            product.sessions,
            ["first", "second", "ledger[1]", "ledger[2]"]
        );
        let wire = |from: usize, to: usize, ordered: bool, instances: bool| Wire {
            from,
            to,
            ordered,
            durable: false,
            instances,
        };
        assert_eq!(
            product.wires,
            [
                wire(0, 2, true, true),
                wire(1, 2, false, true),
                wire(2, 0, false, false),
                wire(2, 1, false, false),
                wire(3, 0, false, false),
                wire(3, 1, false, false)
            ]
        );
        for member in &product.members {
            assert_eq!(
                member.written.machine.tables.carriage,
                Carriage::Originated,
                "{}",
                member.name
            );
        }
        let refused =
            Carriage::Originated.event_from(ERROR_COMMUNICATION, &code_points("mesh://first"));
        let text = &product.text;
        for expected in [
            "SentInstanceTo(p_called, p_m) ==\n".to_string(),
            "WithOrigin(p_e, p_o) ==\n".to_string(),
            "![\"first->ledger\"] = @ \\o SentInstanceTo(m1_told'.called, \"ledger\")".to_string(),
            "![\"second->ledger\"] = @ \\o SentInstanceTo(m2_told'.called, \"ledger\")".to_string(),
            "Id3 == <<<<49>>, <<50>>>>\n".to_string(),
            "Standing3(p_id) ==\n    {p_j \\in Sessions3 : Id3[p_j] = p_id /\\ f3[p_j] # <<>> /\\ \
             ~Ended3(p_j)}\n"
                .to_string(),
            "Unbound3(p_id) == Dormant3 = {} /\\ \\A p_j \\in Sessions3 : Id3[p_j] # p_id\n"
                .to_string(),
            "Deliver1toFamily3 ==\n".to_string(),
            format!(
                "p_e == WithOrigin(InstanceCarried(p_c), {})\n",
                code_points("mesh://first")
            ),
            format!(
                "p_e == WithOrigin(InstanceCarried(p_c), {})\n",
                code_points("mesh://second")
            ),
            "IN  IF Standing3(p_id) # {}\n                  THEN Give3(CHOOSE p_j \\in \
             Standing3(p_id) : TRUE, p_e) /\\ UNCHANGED <<mvars1>>\n"
                .to_string(),
            format!(
                "THEN M1!PArrive({refused}) /\\ UNCHANGED <<mvars3, mvars4>>\n                  \
                 ELSE UNCHANGED <<mvars3, mvars4, mvars1>>\n"
            ),
            format!(
                "/\\ M1!PArrive(WithOrigin(Carried(wires[\"ledger[1]->first\"][p_i]), {}))\n",
                code_points("mesh://ledger/1")
            ),
            format!(
                "/\\ M2!PArrive(WithOrigin(Carried(wires[\"ledger[2]->second\"][p_i]), {}))\n",
                code_points("mesh://ledger/2")
            ),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        assert!(!text.contains("SentTo(m1_told'.called"), "{text}");
        assert!(
            product
                .named
                .iter()
                .any(|bound| bound
                    == "the instances the router binds are the ones the product opens"),
            "{:?}",
            product.named
        );

        // With room left in the router, an id none stands under is bound and
        // the event lost: the sender is given nothing.
        let roomy = write(&instanced(Some(2), 3)).expect("a product");
        let text = &roomy.text;
        assert!(!text.contains("Unbound3"), "{text}");
        for expected in [
            "THEN Give3(CHOOSE p_j \\in Standing3(p_id) : TRUE, p_e)\n                  \
             ELSE UNCHANGED <<mvars3, mvars4>>\n",
            "/\\ UNCHANGED <<cut, mvars1, mvars2, f3>>\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S18: a send to an instance
    /// of a machine the product holds as no family of an open machine's
    /// instances is refused by name. Turns red if such a send is put on a
    /// wire to the machine's one session.
    #[test]
    fn a_send_to_an_instance_of_no_open_family_is_refused_by_name() {
        let refusal = |by: &str| {
            format!(
                "the member `{by}` sends to an instance of `ledger`, which the product holds as \
                 no family of instances of an open machine: an instance is one of the sessions \
                 the product holds of an open machine (`instances: open`) whose exploration \
                 names how many (`sessions`) (docs/adr/0214, the amendment of 2026-12-09, S18)"
            )
        };
        assert_eq!(
            untranslated(&instanced(None, 2)),
            [refusal("first"), refusal("second")]
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S4 and S13: a pool keyed by
    /// a field reads it of the event's data, which an event that carries its
    /// origin holds beside the origin. Turns red if the key is read of the
    /// carried record and not of its data.
    #[test]
    fn a_pool_reads_its_key_of_the_data_an_event_carries() {
        assert_eq!(
            key_of(Carriage::Bare, "\"Ev_a\"", "item"),
            "VariantGetUnsafe(\"Ev_a\", p_e).item"
        );
        assert_eq!(
            key_of(Carriage::Originated, "\"Ev_a\"", "item"),
            "VariantGetUnsafe(\"Ev_a\", p_e).data.item"
        );
    }
}
