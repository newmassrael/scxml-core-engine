//! Properties of a deployment of machines (docs/adr/0214, D6 to D8): the
//! product of its members' models, and each guarantee as an invariant of it.
//!
//! A properties document and an exploration document may be of a deployment
//! (`<sce:deployment src>`). The exploration names the members of the product,
//! each by its name in the deployment with the exploration it is judged alone
//! with, and the most events a wire holds. [`read`] reads the deployment's
//! YAML, each member's machine and its exploration; [`write`] writes one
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
//! - **The cutoff.** The most events that arrive at each member, from its
//!   environment and off its wires alike, is its own exploration's; the most
//!   a wire holds is the product exploration's. A verdict that holds where a
//!   count was reached names it.
//!
//! `<sce:always>` is judged, a condition reading each member by its name
//! (`first.In('holding')`, `first.count`, `first.sent('#ledger', 'ev')`) at
//! its last observation. The other forms, `<sce:assume>`, observers and
//! `<sce:refines>` are refused by name. That every macrostep of a member
//! ends is its own judgement alone, and is not judged again over the product.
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
use crate::forge::model::{ExplorationModel, ForgeDocument, PropertiesModel, PropertyForm};
use crate::formal::document_flat::{DELAYED_CAPACITY, NO_OVERFLOW, QUEUE_CAPACITY};
use crate::formal::document_model::{
    self, is_tla_identifier, tla_string, Scope, Sent, Tla, Ty, Typed, CUT_TO_TLC, PARTS, SEND_TAG,
    TAKEN_MODULE_NAMES, VALUE_PARTS,
};
use crate::formal::FormalError;
use crate::mesh::deploy::{parse_deploy, DeliveryMode, OrderingRequirement, ReceiptMode};

use super::refinement::ModuleFacts;
use super::{
    atoms, beside, built_as, named_words, outside_values, read_forge, read_machine,
    read_statechart, same_file, sent_arguments, state_argument, strengthen, unselected_variant,
    write_as, AsMember, Guarantee, Judged, Named, Observed, PropertiesModule, Read, Strengthened,
    Unread, World, INTEGER_RANGE, ROOT, WITHIN_INTEGER_RANGE, WITHIN_MOST,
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

/// A binding of a member for a machine it may send to, as the product reads
/// it: a wire and what it promises, or a causal group, whose model the
/// product does not instantiate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Channel {
    Wire(Promise),
    Causal,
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
    /// The member's binding for each machine it binds, by the machine's name.
    pub(super) channels: BTreeMap<String, Channel>,
    /// The documents the member is judged alone with by its own properties,
    /// where the deployment's properties name them its contract
    /// (docs/adr/0214, D9): what it assumes of its peers and what it
    /// guarantees them. The product reads none of it.
    pub contract: Option<super::Documents>,
    /// Every machine of the deployment that binds this one, by its name in
    /// order of name, a member or not: the machines that may send it events.
    pub(super) bound_by: Vec<String>,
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
                let channel = if matches!(binding.delivery, Some(DeliveryMode::Causal)) {
                    Channel::Causal
                } else {
                    Channel::Wire(Promise {
                        ordered: matches!(binding.ordering, OrderingRequirement::Required),
                        durable: matches!(binding.receipt, ReceiptMode::Durable),
                    })
                };
                (target.name().to_string(), channel)
            })
            .collect();
        let one_of = if machine.sessions.is_some() {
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
                        refinement: None,
                        source_location: None,
                    },
                },
                observers: Vec::new(),
                promise: None,
                exploration: explored,
                deployed_as: None,
            },
            one_of,
            channels,
            contract,
            bound_by: bound_by.into_iter().collect(),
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

/// A wire of the product: the members it runs between, by their places in
/// the product, and what the sender's binding promises of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wire {
    pub from: usize,
    pub to: usize,
    pub ordered: bool,
    pub durable: bool,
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
}

/// The product of a deployment's machines as TLA+ (docs/adr/0214, D6), and
/// what judges each guarantee.
#[derive(Debug, Clone)]
pub struct Product {
    /// The product module's name and its text.
    pub module: String,
    pub text: String,
    /// The members, in the order the exploration names them: the member
    /// numbered `k` from 1 is the instance `M<k>` over the variables
    /// `m<k>_...`.
    pub members: Vec<WrittenMember>,
    pub wires: Vec<Wire>,
    /// Each guarantee, an invariant of the product.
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
}

/// The name of the product's specification.
const SPEC: &str = "ProductSpec";

/// The name of the invariant that holds while no step was withheld because a
/// wire would hold more than the most the exploration names.
const WITHIN_WIRES: &str = "WithinWires";

impl Product {
    /// The configuration of a run of the product checking `invariant`. The
    /// product extends the value modules, whose parts a run gives as the
    /// members' own runs do; every other constant of a member is given
    /// where the product instantiates it. Each run checks beside that no
    /// queue of a member is given more than its capacity.
    pub fn config(&self, invariant: &str) -> String {
        format!(
            "SPECIFICATION {SPEC}\n{}INVARIANTS\n    {invariant}\n    {NO_OVERFLOW}\n\
             CHECK_DEADLOCK FALSE\n",
            value_constants()
        )
    }

    /// The members by the numbers the module's variables name them with,
    /// as an account of a run says them.
    pub fn legend(&self) -> String {
        let named: Vec<String> = self
            .members
            .iter()
            .enumerate()
            .map(|(at, member)| format!("m{} is `{}`", at + 1, member.name))
            .collect();
        format!("the machines of the product: {}", named.join(", "))
    }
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
    refusals
}

/// What `member` sends out of its session, read from its model written
/// with no event given: the sends are the document's, whatever its
/// environment gives it.
pub(super) fn sends_of(member: &Member) -> Result<BTreeSet<Sent>, FormalError> {
    let documents = &member.documents;
    let exploration = &documents.exploration.model;
    let machine_label = documents.machine.path.display().to_string();
    let exploration_label = documents.exploration.path.display().to_string();
    let (model, _) = document_model::write_with_facts(
        &documents.machine.model,
        &machine_label,
        document_model::Options {
            given: document_model::Given {
                manifest: &exploration_label,
                payloads: &[],
                deployed: &exploration.deployed,
                sampled: &exploration.sampled,
            },
            ..document_model::Options::default()
        },
    )?;
    Ok(model.tables.sends)
}

/// The name of the wire from the member named `from` to the one named
/// `to`, as the product's `wires` holds it.
fn wire_name(from: &str, to: &str) -> String {
    tla_string(&format!("{from}->{to}"))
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
    // Event I/O Processor, where `R` is a member.
    let mut sends = Vec::with_capacity(members.len());
    for member in members {
        sends.push(sends_of(member)?);
    }
    let mut problems = Vec::new();
    let mut wires: BTreeSet<Wire> = BTreeSet::new();
    let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut wired: Vec<BTreeSet<String>> = vec![BTreeSet::new(); members.len()];
    for (from, member) in members.iter().enumerate() {
        for sent in sends[from].iter().filter(|sent| sent.via.is_empty()) {
            let Some(to) = sent
                .to
                .strip_prefix('#')
                .and_then(|name| members.iter().position(|other| other.name == name))
            else {
                continue;
            };
            wired[to].insert(sent.event.clone());
            if !seen.insert((from, to)) {
                continue;
            }
            match member.channels.get(&members[to].name) {
                Some(Channel::Wire(promise)) => {
                    wires.insert(Wire {
                        from,
                        to,
                        ordered: promise.ordered,
                        durable: promise.durable,
                    });
                }
                Some(Channel::Causal) => refusals.push(format!(
                    "the member `{}` sends `{}` by a binding that declares `delivery: \
                     causal`, which has no translation until the product instantiates the causal \
                     group's model (docs/adr/0214, D6)",
                    member.name, sent.to
                )),
                None => problems.push(format!(
                    "the member `{}` sends to `{}`, and the deployment {} binds no `{}` \
                     for it: what the wire promises is its binding's",
                    member.name,
                    sent.to,
                    documents.deployment.display(),
                    sent.to
                )),
            }
        }
    }
    let wires: Vec<Wire> = wires.into_iter().collect();
    let wire_most = documents.exploration.model.wire;
    if !wires.is_empty() && wire_most.is_none() {
        problems.push(
            "names no most of the events a wire holds (<sce:wire most>), and members of the \
             product send one another events"
                .to_string(),
        );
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
    // peers send it come off their wires, so its exploration's own naming
    // of them, which stands for the peers where it is judged alone, is left
    // out.
    let mut written = Vec::with_capacity(members.len());
    for (at, member) in members.iter().enumerate() {
        let mut alone = member.documents.clone();
        let explored = &mut alone.exploration.model;
        explored.outside.retain(|event| !wired[at].contains(event));
        explored
            .payloads
            .retain(|given| !wired[at].contains(&given.name));
        let module = format!("{}Member{}", alone.machine.model.name, at + 1);
        let names: Vec<String> = wired[at].iter().cloned().collect();
        let module_written = write_as(
            &alone,
            &[],
            AsMember {
                module: Some(&module),
                wired: &names,
            },
        )?;
        written.push(WrittenMember {
            name: member.name.clone(),
            written: module_written,
            outside: alone.exploration.model.outside,
        });
    }

    // An event on a wire is the value the sender made, which the receiver
    // reads by its own schema of the event: the two hold its data alike.
    let mut problems = Vec::new();
    for wire in &wires {
        let sender = &written[wire.from].written.machine.tables;
        let receiver = &written[wire.to].written.machine.tables;
        let target = format!("#{}", members[wire.to].name);
        for sent in sends[wire.from]
            .iter()
            .filter(|sent| sent.via.is_empty() && sent.to == target)
        {
            if let Some(taken) = receiver.payloads.get(&sent.event) {
                if sender.payloads.get(&sent.event) != Some(taken) {
                    problems.push(format!(
                        "the member `{}` sends `{}` the event `{}`, whose data the two \
                         hold by different schemas: each imports the event's schema, and the \
                         product puts on the wire the value the sender made",
                        members[wire.from].name, members[wire.to].name, sent.event
                    ));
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

    let mut instances = Vec::with_capacity(written.len());
    for (at, (member, read)) in written.iter().zip(members).enumerate() {
        instances.push(Instance::of(at + 1, member, read)?);
    }

    let readers: Vec<Reader<'_>> = written
        .iter()
        .enumerate()
        .map(|(at, member)| Reader {
            name: &member.name,
            record: format!("m{}_obs", at + 1),
            whose: format!("the machine `{}`", member.name),
            world: World {
                facts: &member.written.facts,
                readable: &member.written.readable,
                observers: &[],
                sends: &member.written.machine.tables.sends,
                payloads: &member.written.machine.tables.payloads,
                named: None,
            },
        })
        .collect();
    let mut refused = Vec::new();
    let mut guarantees = Vec::new();
    let mut statements = String::new();
    for (at, property) in properties.guarantees.iter().enumerate() {
        let operator = format!("Guarantee{}", at + 1);
        let place = format!("`{}` (<sce:{}>)", property.req, property.form.element());
        let PropertyForm::Always { cond } = &property.form else {
            refusals.push(format!(
                "{place}: a property of a deployment in this form, which has no translation: \
                 <sce:always> is judged, as an invariant of the product (docs/adr/0214, D8)"
            ));
            continue;
        };
        let trimmed = cond.trim();
        let expr = match parse_expression(trimmed) {
            Ok(expr) => expr,
            Err(refusal) => {
                refusals.push(format!("{place}: `{trimmed}`: {refusal}"));
                continue;
            }
        };
        let mut read = BTreeSet::new();
        let Some(text) = condition(&readers, &place, &expr, &mut read, &mut refusals) else {
            continue;
        };
        let mut parts = Vec::new();
        atoms(&expr, trimmed, true, &mut parts);
        if parts.is_empty() || read.is_empty() {
            refused.push(format!(
                "{place}: its condition reads nothing of the machines, so it passes for nothing"
            ));
            continue;
        }
        // A condition is of the last observation of each machine it reads,
        // and says nothing until each has made one.
        let made = read
            .iter()
            .map(|member| format!("m{}_obs.made", member + 1))
            .collect::<Vec<_>>()
            .join(" /\\ ");
        statements.push_str(&format!(
            "\\* {}\n{operator} ==\n    ({made}) => ({text})\n\n",
            property.req
        ));
        let mut strengthened = Vec::new();
        for (part_at, part) in parts.iter().enumerate() {
            let stronger = strengthen(&expr, part_at, true);
            let Some(text) = condition(
                &readers,
                &place,
                &stronger,
                &mut BTreeSet::new(),
                &mut refusals,
            ) else {
                continue;
            };
            let name = format!("{operator}Stronger{}", part_at + 1);
            statements.push_str(&format!("{name} ==\n    ({made}) => ({text})\n\n"));
            strengthened.push(Strengthened {
                part: part.part.clone(),
                by: !part.positive,
                operator: name,
            });
        }
        guarantees.push(Guarantee {
            req: property.req.clone(),
            form: property.form.element(),
            judged: Judged::Invariant,
            operator,
            strengthened,
            witness: None,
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
    for (member, read) in written.iter().zip(members) {
        if let Some(one_of) = read.one_of {
            named.push(format!("one {one_of} `{}`", member.name));
        }
        for bound in &member.written.machine.tables.bounds {
            named.push(format!("`{}`: {bound}", member.name));
        }
    }
    let cuts = instances.iter().any(|instance| instance.cuts);
    let names: Vec<&str> = members.iter().map(|member| member.name.as_str()).collect();
    let text = module_text(&Parts {
        module: &module,
        properties: &properties_label,
        deployment: &documents.deployment.display().to_string(),
        instances: &instances,
        names: &names,
        wires: &wires,
        wire_most: wire_most.unwrap_or(0),
        statements: &statements,
    });
    Ok(Product {
        module,
        text,
        members: written,
        wires,
        guarantees,
        counted,
        named,
        cuts,
    })
}

/// One member as the product's module instantiates it.
struct Instance {
    /// Its place in the product, from 1.
    number: usize,
    name: String,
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
}

impl Instance {
    /// The member numbered `number`, written as `member` and read as
    /// `read`: every constant and variable its modules declare is read from
    /// their texts, so the instance gives each, and one the product has no
    /// value for is refused by name.
    fn of(number: usize, member: &WrittenMember, read: &Member) -> Result<Self, FormalError> {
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
            name: member.name.clone(),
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
        })
    }
}

/// What the product's module is written from.
struct Parts<'a> {
    module: &'a str,
    properties: &'a str,
    deployment: &'a str,
    instances: &'a [Instance],
    /// The members' names, by their places.
    names: &'a [&'a str],
    wires: &'a [Wire],
    wire_most: u32,
    /// The guarantees, each a definition.
    statements: &'a str,
}

/// The text of the product's module.
fn module_text(parts: &Parts<'_>) -> String {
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
    text.push_str("EXTENDS Effects\n\n");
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
        .map(|wire| wire_name(parts.names[wire.from], parts.names[wire.to]))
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
    let others = |but: &[usize]| -> Vec<String> {
        parts
            .instances
            .iter()
            .filter(|instance| !but.contains(&instance.number))
            .map(|instance| format!("mvars{}", instance.number))
            .collect()
    };
    let unchanged = |kept: Vec<String>| -> String {
        if kept.is_empty() {
            String::new()
        } else {
            format!("    /\\ UNCHANGED <<{}>>\n", kept.join(", "))
        }
    };
    let mut actions = Vec::new();
    for instance in parts.instances {
        let number = instance.number;
        let outs: Vec<String> = parts
            .wires
            .iter()
            .filter(|wire| wire.from + 1 == number)
            .map(|wire| {
                format!(
                    "![{}] = @ \\o SentTo(m{number}_told'.called, {})",
                    wire_name(parts.names[wire.from], parts.names[wire.to]),
                    tla_string(&format!("#{}", parts.names[wire.to]))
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
        text.push_str(&format!(
            "\\* A step of `{}`: one of its interpreter's, or a delayed send of its own\n\
             \\* coming due. What the step sends a member goes onto the wire to it; where\n\
             \\* a wire would then hold more than WireMost, the search ends there.\n\
             Step{number} ==\n    \
             /\\ ~cut\n    \
             /\\ (M{number}!PStep \\/ M{number}!PDueAny)\n\
             {put}{}\n",
            instance.name,
            unchanged(others(&[number]))
        ));
        actions.push(format!("Step{number}"));
        if !instance.env.is_empty() {
            let mut kept = vec!["wires".to_string(), "cut".to_string()];
            kept.extend(others(&[number]));
            text.push_str(&format!(
                "\\* An event comes to `{}` from its environment.\n\
                 Arrive{number} ==\n    \
                 /\\ ~cut\n    \
                 /\\ \\E p_e \\in Env{number} : M{number}!PArrive(p_e)\n\
                 {}\n",
                instance.name,
                unchanged(kept)
            ));
            actions.push(format!("Arrive{number}"));
        }
    }
    for wire in parts.wires {
        let (from, to) = (wire.from + 1, wire.to + 1);
        let name = wire_name(parts.names[wire.from], parts.names[wire.to]);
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
        kept.extend(others(&[to]));
        text.push_str(&format!(
            "\\* A delivery off the wire from `{}` to `{}`, {order}: the\n\
             \\* event is the receiver's Arrive of it.\n\
             Deliver{from}to{to} ==\n    \
             /\\ ~cut\n    \
             /\\ \\E p_i \\in {places} :\n           \
             /\\ M{to}!PArrive(Carried(wires[{name}][p_i]))\n           \
             /\\ wires' = [wires EXCEPT ![{name}] = Without(@, p_i)]\n\
             {}\n",
            parts.names[wire.from],
            parts.names[wire.to],
            unchanged(kept)
        ));
        actions.push(format!("Deliver{from}to{to}"));
        if !wire.durable {
            let mut kept = vec!["cut".to_string()];
            kept.extend(others(&[]));
            text.push_str(&format!(
                "\\* The wire from `{}` to `{}` drops an event it holds: its binding\n\
                 \\* does not declare `receipt: durable`.\n\
                 Lose{from}to{to} ==\n    \
                 /\\ ~cut\n    \
                 /\\ \\E p_i \\in DOMAIN wires[{name}] :\n           \
                 wires' = [wires EXCEPT ![{name}] = Without(@, p_i)]\n\
                 {}\n",
                parts.names[wire.from],
                parts.names[wire.to],
                unchanged(kept)
            ));
            actions.push(format!("Lose{from}to{to}"));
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
    let starts = parts
        .instances
        .iter()
        .map(|instance| format!("    /\\ M{}!PInit\n", instance.number))
        .collect::<Vec<_>>()
        .concat();
    let all: Vec<String> = others(&[]);
    text.push_str(&format!(
        "ProductInit ==\n{starts}    \
         /\\ wires = [p_w \\in WireNames |-> <<>>]\n    \
         /\\ cut = FALSE\n\n\
         ProductNext ==\n{}\n\n\
         productVars == <<{}, wires, cut>>\n\n\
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
        conjoined(&|instance: &Instance| Some(format!("M{}!{NO_OVERFLOW}", instance.number)))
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
    text.push_str(parts.statements);
    text.push_str("====\n");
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
/// that holds its last observation, the words a refusal names it by, and
/// what it holds.
struct Reader<'a> {
    name: &'a str,
    record: String,
    whose: String,
    world: World<'a>,
}

/// `expr`, a condition of a guarantee of a deployment, over the members'
/// last observations, or `None` with its refusal recorded; `read` is given
/// each member it reads, by its place.
fn condition(
    readers: &[Reader<'_>],
    place: &str,
    expr: &Expr,
    read: &mut BTreeSet<usize>,
    refusals: &mut Vec<String>,
) -> Option<String> {
    let mut scope = ProductScope {
        readers,
        sends_read: 0,
        read: BTreeSet::new(),
    };
    let translated = document_model::translate(expr, &mut scope);
    read.extend(scope.read);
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
    /// How many `sent()` the condition has read: each binds a name of its
    /// own.
    sends_read: usize,
    /// The members read, by their places.
    read: BTreeSet<usize>,
}

impl<'a> ProductScope<'a> {
    /// The last observation of the member named `name`, which the
    /// condition is then one that reads.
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
        self.read.insert(at);
        let reader = &readers[at];
        Ok(Observed {
            world: &reader.world,
            record: &reader.record,
            whose: &reader.whose,
        })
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
                if property.text == "In" || property.text == "sent" =>
            {
                let ExprKind::Ident(name) = &object.kind else {
                    return Err(format!(
                        "a call of {}() on what is no machine of the product",
                        property.text
                    ));
                };
                if property.text == "In" {
                    let state = state_argument(args)?;
                    self.observed(name)?.state(state)
                } else {
                    let arguments = sent_arguments(args)?;
                    let observed = self.observed(name)?;
                    self.sends_read += 1;
                    let bound = format!("sentOut{}", self.sends_read);
                    observed.sent(arguments, &bound, self)
                }
            }
            ExprKind::Ident(name) if name == "In" || name == "sent" => {
                Err(call_of_no_machine(name))
            }
            ExprKind::Ident(name) if name == "previous" => Err(
                "previous(), which has no translation in a property of a deployment: the \
                 product keeps the last observation of each machine (docs/adr/0214, D8)"
                    .to_string(),
            ),
            _ => Err(
                "a call other than <machine>.In() and <machine>.sent(), which has no \
                 translation in a property of a deployment"
                    .to_string(),
            ),
        }
    }

    fn member(&mut self, object: &Expr, property: Option<&str>) -> Result<Typed<Tla>, String> {
        let ExprKind::Ident(name) = &object.kind else {
            return Err(
                "a member of what is no machine of the product, which has no translation"
                    .to_string(),
            );
        };
        if name == "_event" {
            return Err(EVENT_OF_ONE_MACHINE.to_string());
        }
        let Some(field) = property else {
            return Err("a computed member, which has no translation".to_string());
        };
        self.observed(name)?.data(field, false)
    }

    fn string(&mut self, text: &str) -> Result<Typed<Tla>, String> {
        Err(format!(
            "the text '{text}', which a condition of a deployment's properties compares with \
             nothing: it reads no event's name"
        ))
    }

    fn needs_integers(&mut self) {
        // The product extends the value modules, and with them the integers.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::properties::{read_subject, Subject};

    /// A document of the fixture the properties judge is run on.
    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/formal_properties")
            .join(name)
    }

    /// The fixture's deployment of two desks and the ledger they ask, with
    /// its properties, read with the exploration `exploration`.
    fn holders(exploration: &str) -> Documents {
        match read_subject(
            &fixture("holders_properties.scxml"),
            &fixture(exploration),
            crate::formal::document_model::Reading::default(),
        ) {
            Ok(Subject::Deployment(documents)) => *documents,
            Ok(Subject::Machine(_)) => panic!("the documents of a deployment"),
            Err(refused) => panic!("the documents are read: {refused:?}"),
        }
    }

    /// The fixture's deployment judged by the properties whose body is
    /// `body`, in place of its own.
    fn judged_by(body: &str) -> Documents {
        let mut documents = holders("holders_exploration.scxml");
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="holders_properties">
            <sce:deployment src="holders_deploy.yaml"/>
            {body}
            </scxml>"#
        );
        let parsed = crate::forge::parser::parse_forge_with_imports(
            &text,
            crate::DocumentLabel::symmetric("holders_properties"),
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
            product.config("Guarantee1"),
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

    /// docs/adr/0214, D8: what a property of a deployment has no translation
    /// for is refused by name, never left out. Turns red if a form but
    /// `<sce:always>`, an assumption, a name read of no machine, a machine
    /// the product has no member of, a state a machine has none of, `_event`
    /// or `previous()` is taken, or a condition that reads no machine passes
    /// for nothing.
    #[test]
    fn what_a_property_of_a_deployment_cannot_say_is_refused_by_name() {
        let place = "`HOLDERS-1` (<sce:always>)";
        for (body, refusal) in [
            (
                r#"<sce:guarantee><sce:leads-to req="HOLDERS-2" from="first.In('asking')"
                    to="first.In('holding')"/></sce:guarantee>"#
                    .to_string(),
                "`HOLDERS-2` (<sce:leads-to>): a property of a deployment in this form, which \
                 has no translation: <sce:always> is judged, as an invariant of the product \
                 (docs/adr/0214, D8)"
                    .to_string(),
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
                    "{place}: previous(), which has no translation in a property of a \
                     deployment: the product keeps the last observation of each machine \
                     (docs/adr/0214, D8)"
                ),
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
    /// it are problems of the declaration; a binding of a causal group is
    /// refused by name. Turns red if a wire with no binding is given a
    /// meaning, a count the exploration does not name is assumed, or a causal
    /// binding is read as a wire.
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
        causal.members[1]
            .channels
            .insert("ledger".to_string(), Channel::Causal);
        assert_eq!(
            untranslated(&causal),
            [
                "the member `second` sends `#ledger` by a binding that declares `delivery: \
              causal`, which has no translation until the product instantiates the causal \
              group's model (docs/adr/0214, D6)"
            ]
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
}
