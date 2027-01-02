// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The properties of one machine as TLA+ (docs/adr/0115, D15): the module
//! `sce-codegen formal properties` writes beside the machine's own model
//! ([`super::document_model`]), and the configuration of each run that judges
//! it.
//!
//! A run of the machine, as its user sees it, is a sequence of observations,
//! one at the end of each macrostep: the event the macrostep took, the states
//! the machine is in and the values it publishes. The module adds them to the
//! machine's model as history variables (Abadi and Lamport 1991), which take
//! every step the machine takes and refuse none: `obs`, the last observation;
//! `before`, the one before it with the observers then, which a
//! `<sce:step>` reads through `previous(...)`; and `observers`, each
//! observer's machine, a statechart of its own over Appendix D that takes the
//! event of every observation as its event. A step of the interpreter ends a
//! macrostep when the interpreter is then settled: about to leave, or with no
//! eventless transition enabled and nothing on its internal queue.
//!
//! An assumption is of what the environment does and never of the machine: a
//! condition of it reads the event that comes (`_event.name`) and nothing
//! else. An event's name is read apart from the data the event carries. An `<sce:always>` of it is a condition every event that comes meets,
//! so the model's environment sends no other, and since an event that comes
//! changes no observation, a guarantee that fails can only fail after the
//! assumption has (Abadi and Lamport 1995). An `<sce:recurs>` of it is an
//! event that keeps coming, a strong fairness of its arrival; the exploration
//! bounds how many come, so a progress guarantee is then judged over the runs
//! that do not end at that bound (a run that does is neither proof nor
//! violation of it).
//!
//! Each guarantee is stated once, and once more for each of its parts with
//! that part replaced by what makes the guarantee stronger: false where it
//! stands under an even count of negations, true elsewhere. A guarantee that
//! holds though one part is so replaced passes for nothing in that part
//! (Purandare and Somenzi 2002), and is refused.
//!
//! What has no translation is refused by name, every such construct at once,
//! and the properties then have no module.
//!
//! A properties document may also declare that the machine refines a promise
//! module its user writes (docs/adr/0156, D6): the module then instantiates
//! the promise under a map of each of its names, and judges `PRefines` as one
//! more guarantee (its child module `refinement`).
//!
//! Where the machine sends out of its session (docs/adr/0214, D4), one more
//! history variable, `sending`, gathers the sends the steps of a macrostep
//! tell, and the observation at its end holds them as `sent`, which a
//! condition reads through `sent(...)`. Whoever the machine sends to is its
//! environment: an answer is an event from outside like any other, and each
//! event the machine takes that the exploration gives none of is a bound a
//! verdict that holds names (D3), never an answer assumed not to come.
//!
//! A call of the host (an `<sce:action>`) is the other output a step tells
//! (docs/adr/0156, D17), and is read as a send is (docs/adr/0214, the
//! amendment of 2026-12-14): where a condition reads one through
//! `called('<operation>')`, the history variable `calling` gathers the calls
//! of the operations conditions read that the steps of a macrostep tell, and
//! the observation at its end holds them as `called`. A machine whose
//! conditions read no call keeps no such variable, so its search is as it was.
//! It is how a condition reads what the machine does in a state it leaves in
//! the macrostep that enters it: an observation is made only where the
//! machine is at rest, so `In()` of such a state holds of none, and is
//! refused by name (D25).
//!
//! An assumption that ties what comes to what the machine sent (an answer
//! comes only to a question, once each) reads counts of what crossed the
//! interface (docs/adr/0214, D12): `cameCount('<event>')`, the events of
//! that name that came before the one now coming, and
//! `sentCount('<destination>', '<event>')`, the sends of that event to that
//! destination made so far. A guarantee that discharges such an assumption
//! reads the same counts, what came being what had come when the macrostep
//! it observes began. Three
//! history variables hold them, `sentSoFar`, `cameSoFar` and `cameBefore`;
//! a count is compared only with a count, so a count of what was sent is
//! held at most one past the most events that come and the search stays as
//! finite as the machine's own.
//!
//! An assumption may compare two counts of what came: the order the events
//! came in (docs/adr/0214, D16). A guarantee may compare two counts of what
//! was sent: the order the machine sends in, which is read at each send out
//! of the session, after the counts as the step that told it began (`sentBefore`)
//! and the sends of that step up to it, so that the sequence of a
//! macrostep's sends is read whole without a history of it. It is read where
//! no count it compares is held, and a run says whether the search reached
//! the hold.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::ecmascript::parser::parse_expression;
use crate::ecmascript::{BinOp, Expr, ExprKind, UnaryOp};
use crate::forge::error::{ForgeError, Located};
use crate::forge::expr::MEMBER_READ;
use crate::forge::model::{
    ExplorationModel, ForgeDocument, JudgedSubject, PropertiesModel, Property, PropertyForm,
    PropertyNoninterference,
};
use crate::model::SCXMLModel;
use crate::run_trace::Fired;

use super::document_flat::{capacity_constants, NO_OVERFLOW};
use super::document_model::{
    self, call_tag, event_tag, event_value, push_substitutions, table_substitutions, tla_string,
    Binding, Carriage, Comparison, DocumentModel, Facts, Held, Scope, Sent, Term, Tla, Ty, Typed,
    Width, CUT_TO_TLC, DOCUMENT_PREFIX, NO_ORIGIN, PARTS, SEMANTICS, SEND_TAG, VALUE_PARTS,
};
use super::json_object::{self, ExploredObject, MemberRead, Place, UnexploredMember};
use super::static_terms::{self, At, Computation, Printer, Relation};
use super::text_forms;
use super::FormalError;

mod children;
pub mod composition;
pub mod deployment;
mod refinement;

pub(crate) use children::{
    invoke_path, CALL_ACTION, CHILD_ACTION, CHILD_ARRIVE_ACTION, CHILD_DUE_ACTION,
    COPIES_NO_OVERFLOW, HAND_ACTION, HAND_OFF_BOUND, WITHIN_HAND_OFFS,
};
pub use children::{ChildModel, ReadChild};

pub use refinement::{Clause, ReadPromise, Refinement};

/// The value of `Root` in every run, as in the W3C models: no XML name of a
/// state can be it.
const ROOT: &str = "\"scxml\"";

/// A document of one judgement, as it was read.
#[derive(Debug, Clone)]
pub struct Read<T> {
    pub path: PathBuf,
    pub text: String,
    pub model: T,
}

/// One observer of a properties document, read.
#[derive(Debug, Clone)]
pub struct ReadObserver {
    /// The name a condition reads it by.
    pub id: String,
    pub document: Read<SCXMLModel>,
}

/// The documents of one judgement (docs/adr/0115, D15): the machine, its
/// properties with their observers and the promise they declare it refines
/// (docs/adr/0156, D6), and an exploration of it.
#[derive(Debug, Clone)]
pub struct Documents {
    pub machine: Read<SCXMLModel>,
    pub properties: Read<PropertiesModel>,
    pub observers: Vec<ReadObserver>,
    /// The promise of `<sce:refines>`, where the properties declare one.
    pub promise: Option<ReadPromise>,
    pub exploration: Read<ExplorationModel>,
    /// The name the machine has in a deployment whose properties are judged
    /// of it by composition (docs/adr/0214, D9): a condition may then read
    /// the machine by it, as the deployment's own properties do
    /// (`post.In('shut')`). None for a machine judged for itself.
    pub deployed_as: Option<String>,
    /// The child sessions the machine's `<invoke>`s start, in pre-order over
    /// the tree of invocations, which its model composes (docs/adr/0214, the
    /// amendment of 2026-12-09, S20).
    pub children: Vec<ReadChild>,
}

/// Why the documents of a judgement were not read.
#[derive(Debug)]
pub enum Unread {
    /// A document is refused by its own parser, with its own diagnostic.
    Document(Box<Located<ForgeError>>),
    /// A document is not there, is of another kind than its place asks, or an
    /// exploration is of another machine than the properties are
    /// (`formal/declaration`).
    Formal(FormalError),
}

impl From<Located<ForgeError>> for Unread {
    fn from(refused: Located<ForgeError>) -> Self {
        Unread::Document(Box::new(refused))
    }
}

/// What a judgement of properties is of, read: one machine
/// (docs/adr/0115, D15), or a deployment of machines (docs/adr/0214, D6 to
/// D8).
#[derive(Debug, Clone)]
pub enum Subject {
    Machine(Box<Documents>),
    Deployment(Box<deployment::Documents>),
}

/// What a properties or an exploration document names as what it is of, as
/// the file its `src` names beside the document.
enum Named {
    Machine(PathBuf),
    Deployment(PathBuf),
}

impl Named {
    /// What the document at `document` is of, where it names anything.
    fn by(document: &Path, subject: Option<JudgedSubject<'_>>) -> Option<Self> {
        subject.map(|subject| match subject {
            JudgedSubject::Machine(src) => Named::Machine(beside(document, src)),
            JudgedSubject::Deployment(src) => Named::Deployment(beside(document, src)),
        })
    }
}

/// How a declaration's problem says what a document is of.
fn named_words(named: Option<&Named>) -> String {
    match named {
        Some(Named::Machine(path)) => format!("the machine {}", path.display()),
        Some(Named::Deployment(path)) => format!("the deployment {}", path.display()),
        None => "nothing".to_string(),
    }
}

/// Read the properties document at `properties` and the exploration at
/// `exploration`, which must be of the same machine or of the same
/// deployment, with every document each names: of a machine, the machine,
/// the observers and the promise; of a deployment, its YAML and each member's
/// machine and exploration ([`deployment::read`]). Each statechart is read
/// under what `reading` gives the build of it.
pub fn read_subject(
    properties: &Path,
    exploration: &Path,
    reading: document_model::Reading<'_>,
) -> Result<Subject, Unread> {
    let (properties_text, properties_model) = read_forge(properties, |document| match document {
        ForgeDocument::Properties(model) => Ok(model),
        other => Err(other.kind().as_attr()),
    })?;
    let (exploration_text, exploration_model) =
        read_forge(exploration, |document| match document {
            ForgeDocument::Exploration(model) => Ok(model),
            other => Err(other.kind().as_attr()),
        })?;
    let of = Named::by(properties, properties_model.subject());
    let explored = Named::by(exploration, exploration_model.subject());
    let properties_read = Read {
        path: properties.to_path_buf(),
        text: properties_text,
        model: properties_model,
    };
    let exploration_read = Read {
        path: exploration.to_path_buf(),
        text: exploration_text,
        model: exploration_model,
    };
    match (of, explored) {
        (Some(Named::Machine(machine_path)), Some(Named::Machine(explored))) => read_machine(
            properties_read,
            exploration_read,
            &machine_path,
            &explored,
            reading,
        )
        .map(|documents| Subject::Machine(Box::new(documents))),
        (Some(Named::Deployment(deployed)), Some(Named::Deployment(explored))) => {
            // docs/adr/0214, D6: the members of a product are the machines of
            // the deployment its documents name, each by its name there. A
            // deployment the command is given places the machine of a
            // judgement of one machine, by its document, and is refused here
            // by name, whichever file it is.
            if let Some(given) = reading.deployment {
                return Err(Unread::Formal(FormalError::Declaration {
                    manifest: properties.display().to_string(),
                    problems: vec![format!(
                        "is of the deployment {}, which it names itself (docs/adr/0214, D8), and \
                         the deployment the command is given (`--deploy {}`) is of the \
                         judgement of one machine",
                        deployed.display(),
                        given.display()
                    )],
                }));
            }
            deployment::read(
                properties_read,
                exploration_read,
                deployed,
                &explored,
                reading,
            )
            .map(|documents| Subject::Deployment(Box::new(documents)))
        }
        (of, explored) => Err(Unread::Formal(FormalError::Declaration {
            manifest: exploration.display().to_string(),
            problems: vec![format!(
                "explores {}, and the properties {} are of {}",
                named_words(explored.as_ref()),
                properties.display(),
                named_words(of.as_ref())
            )],
        })),
    }
}

/// Of the properties document at `properties` and the exploration at
/// `exploration`, the documents a judgement by composition reads
/// (docs/adr/0214, D9): where both are of one deployment and the exploration
/// writes `<sce:composed/>`. None where the two are of no one deployment or
/// the exploration searches the product; a document that is no properties or
/// no exploration, or that cannot be read, is refused as [`read_subject`]
/// refuses it.
pub fn read_composition(
    properties: &Path,
    exploration: &Path,
    reading: document_model::Reading<'_>,
) -> Result<Option<deployment::Documents>, Unread> {
    let (_, properties_model) = read_forge(properties, |document| match document {
        ForgeDocument::Properties(model) => Ok(model),
        other => Err(other.kind().as_attr()),
    })?;
    let (_, exploration_model) = read_forge(exploration, |document| match document {
        ForgeDocument::Exploration(model) => Ok(model),
        other => Err(other.kind().as_attr()),
    })?;
    let one_deployment = match (
        Named::by(properties, properties_model.subject()),
        Named::by(exploration, exploration_model.subject()),
    ) {
        (Some(Named::Deployment(deployed)), Some(Named::Deployment(explored))) => {
            same_file(&deployed, &explored)
        }
        _ => false,
    };
    if !one_deployment || !exploration_model.composed {
        return Ok(None);
    }
    match read_subject(properties, exploration, reading)? {
        Subject::Deployment(documents) => Ok(Some(*documents)),
        Subject::Machine(_) => Ok(None),
    }
}

/// Read the properties document at `properties`, the machine, the observers
/// and the promise it names, and the exploration at `exploration`, which
/// must name the same machine. Properties of a deployment are no documents of
/// one machine, and are refused: [`read_subject`] reads either.
pub fn read(
    properties: &Path,
    exploration: &Path,
    reading: document_model::Reading<'_>,
) -> Result<Documents, Unread> {
    match read_subject(properties, exploration, reading)? {
        Subject::Machine(documents) => Ok(*documents),
        Subject::Deployment(_) => Err(Unread::Formal(FormalError::Declaration {
            manifest: properties.display().to_string(),
            problems: vec![
                "is of a deployment of machines (docs/adr/0214, D8), which `sce-codegen formal \
                 properties` judges, and what is asked here is of one machine"
                    .to_string(),
            ],
        })),
    }
}

/// The documents of a judgement of one machine: `properties` and
/// `exploration` as read, the machine at `machine_path`, which the
/// exploration must name too (`explored`), and the observers and the promise
/// the properties name, each statechart read under `reading`.
fn read_machine(
    properties: Read<PropertiesModel>,
    exploration: Read<ExplorationModel>,
    machine_path: &Path,
    explored: &Path,
    reading: document_model::Reading<'_>,
) -> Result<Documents, Unread> {
    let asked = format!(
        "the properties {} are of {}",
        properties.path.display(),
        machine_path.display()
    );
    let machine = read_explored_machine(&exploration, machine_path, explored, &asked, reading)?;
    let mut observers = Vec::with_capacity(properties.model.observers.len());
    for observer in &properties.model.observers {
        observers.push(ReadObserver {
            id: observer.id.clone(),
            document: read_statechart(
                &beside(&properties.path, &observer.src),
                reading.with_features(None).undeployed(),
            )?,
        });
    }
    let promise = match &properties.model.refinement {
        Some(declared) => Some(refinement::read_promise(&beside(
            &properties.path,
            &declared.src,
        ))?),
        None => None,
    };
    // docs/adr/0214, the amendment of 2026-12-09, S20: a child's document
    // is read as it is written, beside the one that invokes it: the
    // features select the variant of the machine, and a deployment places
    // the machine and none of its children.
    let children = children::read(
        &machine,
        built_as(&exploration.model, reading)
            .with_features(None)
            .undeployed(),
    )?;
    Ok(Documents {
        machine,
        properties,
        observers,
        promise,
        exploration,
        deployed_as: None,
        children,
    })
}

/// A machine and the exploration of it, read for the machine's own model
/// (`sce-codegen model --exploration`, docs/adr/0172, D6): the model is then
/// given what the exploration names, the events from outside and the values
/// the environment gives, as the module of its properties is.
#[derive(Debug, Clone)]
pub struct Explored {
    pub machine: Read<SCXMLModel>,
    pub exploration: Read<ExplorationModel>,
}

/// Read the exploration at `exploration` and the machine at `machine`, which
/// it must explore, as the build the exploration names reads the machine
/// ([`built_as`]), under what `reading` gives the build of it. Refused as
/// [`read_subject`] refuses the same documents (`formal/declaration`): a
/// document that is no exploration, an exploration of another machine or of a
/// deployment, whose model is the product of its machines and no one
/// machine's, and one that names no variant of a machine written against a
/// feature model.
pub fn read_explored(
    machine: &Path,
    exploration: &Path,
    reading: document_model::Reading<'_>,
) -> Result<Explored, Unread> {
    let (text, model) = read_forge(exploration, |document| match document {
        ForgeDocument::Exploration(model) => Ok(model),
        other => Err(other.kind().as_attr()),
    })?;
    let explored = Named::by(exploration, model.subject());
    let read = Read {
        path: exploration.to_path_buf(),
        text,
        model,
    };
    let asked = format!("the model asked is of {}", machine.display());
    match explored {
        // docs/adr/0261, D4: the model of one document alone composes no
        // child, so what comes to one would be left out of it unsaid.
        Some(Named::Machine(_)) if !read.model.children.is_empty() => {
            Err(Unread::Formal(FormalError::Declaration {
                manifest: read.path.display().to_string(),
                problems: read
                    .model
                    .children
                    .iter()
                    .map(|child| {
                        format!(
                            "names what may come from outside to the child `{}`, and {asked}, \
                             which composes no child: the properties judge reads it \
                             (`sce-codegen formal properties`)",
                            child.invoke
                        )
                    })
                    .collect(),
            }))
        }
        Some(Named::Machine(explored)) => {
            let machine = read_explored_machine(&read, machine, &explored, &asked, reading)?;
            Ok(Explored {
                machine,
                exploration: read,
            })
        }
        explored => Err(Unread::Formal(FormalError::Declaration {
            manifest: read.path.display().to_string(),
            problems: vec![format!(
                "explores {}, and {asked}",
                named_words(explored.as_ref())
            )],
        })),
    }
}

/// The machine at `machine_path` as the build `exploration` names reads it
/// ([`built_as`]), which must be the machine the exploration explores
/// (`explored`): a refusal of another one ends with `asked`, what the
/// machine is asked for. A machine written against a feature model the
/// exploration names no variant of is refused ([`unselected_variant`]).
fn read_explored_machine(
    exploration: &Read<ExplorationModel>,
    machine_path: &Path,
    explored: &Path,
    asked: &str,
    reading: document_model::Reading<'_>,
) -> Result<Read<SCXMLModel>, Unread> {
    if !same_file(machine_path, explored) {
        return Err(Unread::Formal(FormalError::Declaration {
            manifest: exploration.path.display().to_string(),
            problems: vec![format!("explores {}, and {asked}", explored.display())],
        }));
    }
    let machine = read_statechart(machine_path, built_as(&exploration.model, reading))?;
    if exploration.model.features.is_none() {
        if let Some(line) = &machine.model.product_line {
            return Err(Unread::Formal(unselected_variant(
                &exploration.path,
                machine_path,
                line,
            )));
        }
    }
    Ok(machine)
}

/// `src` as a document beside `document` names it: a file beside it, or a
/// document of the standard library.
fn beside(document: &Path, src: &str) -> PathBuf {
    let dir = document
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    crate::forge::stdlib::resolve(dir, src)
}

/// The statements of two runs (docs/adr/0151, D7 and D10) the properties
/// document at `properties` declares, with the machine they are of, as the
/// file its `src` names beside the document; none where the document is of a
/// deployment, which declares none. A document that is no properties, or that
/// cannot be read, is refused as [`read_subject`] refuses it.
pub fn declared_noninterference(
    properties: &Path,
) -> Result<Option<(PathBuf, Vec<PropertyNoninterference>)>, Unread> {
    let (_, model) = read_forge(properties, |document| match document {
        ForgeDocument::Properties(model) => Ok(model),
        other => Err(other.kind().as_attr()),
    })?;
    Ok(match Named::by(properties, model.subject()) {
        Some(Named::Machine(machine)) => Some((machine, model.noninterference)),
        Some(Named::Deployment(_)) | None => None,
    })
}

/// Whether two paths name one document: two of the standard library by the name
/// each folds to, two files by their canonical forms where both have one, else
/// as written.
pub(super) fn same_file(a: &Path, b: &Path) -> bool {
    use crate::forge::stdlib::{identity, names_standard};
    if names_standard(a) && names_standard(b) {
        return identity(a) == identity(b);
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// The text of the document at `path`, a file or one of the standard library, or
/// the declaration's problem.
fn read_text(path: &Path) -> Result<String, Unread> {
    crate::forge::stdlib::read_to_string(path).map_err(|e| {
        Unread::Formal(FormalError::Declaration {
            manifest: path.display().to_string(),
            problems: vec![format!("cannot be read: {e}")],
        })
    })
}

/// The properties document at `path`, as the judge reads it.
pub fn read_properties(path: &Path) -> Result<PropertiesModel, Unread> {
    read_forge(path, |document| match document {
        ForgeDocument::Properties(model) => Ok(model),
        other => Err(other.kind().as_attr()),
    })
    .map(|(_, model)| model)
}

/// Whether the exploration at `exploration` is of the machine `properties`,
/// the properties document at `path`, is of: each of one machine, the same
/// file (docs/adr/0115, D16, what an invariant's obligation is stated
/// under). An exploration that cannot be read, or is of a deployment, is of
/// none.
pub fn explores(properties: &PropertiesModel, path: &Path, exploration: &Path) -> bool {
    let Ok((_, explored)) = read_forge(exploration, |document| match document {
        ForgeDocument::Exploration(model) => Ok(model),
        other => Err(other.kind().as_attr()),
    }) else {
        return false;
    };
    match (
        Named::by(path, properties.subject()),
        Named::by(exploration, explored.subject()),
    ) {
        (Some(Named::Machine(of)), Some(Named::Machine(explored))) => same_file(&of, &explored),
        _ => false,
    }
}

/// The forge document at `path`, as the kind `take` accepts: `take` answers
/// the kind a document of another kind is.
fn read_forge<T>(
    path: &Path,
    take: impl FnOnce(ForgeDocument) -> Result<T, &'static str>,
) -> Result<(String, T), Unread> {
    let text = read_text(path)?;
    let shown = path.to_string_lossy().into_owned();
    let parsed = crate::forge::parser::parse_forge_with_imports(
        &text,
        crate::DocumentLabel::for_input_path(&shown),
    )?;
    let kind = match parsed {
        Some(parsed) => match take(parsed.document) {
            Ok(model) => return Ok((text, model)),
            Err(kind) => kind,
        },
        None => "statechart",
    };
    Err(Unread::Formal(FormalError::Declaration {
        manifest: shown,
        problems: vec![format!("is a document of sce:kind=\"{kind}\"")],
    }))
}

/// How the machine `exploration` explores is read: under `reading`, what the
/// command gives every statechart it reads, as the build its
/// `<sce:machine>` says, with the features that select its variant and the
/// processors its host is declared to serve.
pub(super) fn built_as<'a>(
    exploration: &'a ExplorationModel,
    reading: document_model::Reading<'a>,
) -> document_model::Reading<'a> {
    document_model::Reading {
        features: exploration.features.as_deref(),
        host_processors: &exploration.host_processors,
        ..reading
    }
}

/// The statechart at `path`, analysed as the generator receives it, so its
/// tables are the ones its code is printed from: the variant the features of
/// `reading` select where they are given, its sends by a processor `reading`
/// declares the host's, under what `reading` gives the build of it
/// ([`document_model::read_document`]).
fn read_statechart(
    path: &Path,
    reading: document_model::Reading<'_>,
) -> Result<Read<SCXMLModel>, Unread> {
    let text = read_text(path)?;
    let shown = path.to_string_lossy().into_owned();
    let model = document_model::read_document(&shown, reading)?;
    Ok(Read {
        path: path.to_path_buf(),
        text,
        model,
    })
}

/// The refusal of an exploration that names no variant of a machine written
/// against a feature model (docs/adr/0115, D15): a judgement is of one
/// machine, and the machine is the variant the features it is built with
/// select, which only the exploration names. Said with the features the
/// machine's conditions name, so the author knows what there is to choose.
fn unselected_variant(
    exploration: &Path,
    machine: &Path,
    line: &crate::product_line::ProductLine,
) -> FormalError {
    let mentioned = line.mentioned_features();
    let named = if mentioned.is_empty() {
        "whose conditions name no feature".to_string()
    } else {
        let quoted: Vec<String> = mentioned.iter().map(|name| format!("`{name}`")).collect();
        format!("whose conditions name {}", quoted.join(", "))
    };
    FormalError::Declaration {
        manifest: exploration.display().to_string(),
        problems: vec![format!(
            "explores {}, written against the feature model `{}` {named}, and names no \
             variant of it: write the features the machine is built with as the `features` \
             of <sce:machine>, empty for the variant with no feature on",
            machine.display(),
            line.model_name(),
        )],
    }
}

/// What a guarantee is judged as by TLC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judged {
    /// An invariant of the safe specification: `<sce:always>`, `<sce:step>`.
    Invariant,
    /// A temporal property of the specification with its fairness:
    /// `<sce:recurs>`, `<sce:leads-to>`.
    Temporal,
    /// `AG EF` over the whole state graph (docs/adr/0115, D9):
    /// `<sce:possible>`.
    Possible,
    /// A temporal property with a safety part and a liveness part, of the
    /// specification the refinement is judged under (docs/adr/0156, D6):
    /// `<sce:refines>`.
    Refinement,
    /// An invariant of the self-composition of the machine's model, under
    /// the specification of its statement ([`super::self_composed`];
    /// docs/adr/0151, D7 and D10): `<sce:noninterference>`.
    Noninterference,
}

impl Judged {
    /// What a guarantee written in `form` is judged as.
    fn of(form: &PropertyForm) -> Self {
        match form {
            PropertyForm::Always { .. } | PropertyForm::Step { .. } => Judged::Invariant,
            PropertyForm::Recurs { .. } | PropertyForm::LeadsTo { .. } => Judged::Temporal,
            PropertyForm::Possible { .. } => Judged::Possible,
        }
    }
}

/// A guarantee with one part replaced by what makes it stronger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Strengthened {
    /// The part, as the document writes it.
    pub part: String,
    /// What replaces it: false under an even count of negations, else true.
    pub by: bool,
    /// The operator that states the stronger guarantee.
    pub operator: String,
    /// Of a `<sce:possible>` asked from a condition, the operator that
    /// states the condition the stronger guarantee is asked from: the
    /// guarantee's own where the part is of its `cond`.
    pub from: Option<String>,
}

/// One guarantee as the module states it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guarantee {
    /// The `sce:req` token it states.
    pub req: String,
    /// The form it is written in (`always`, `leads-to`, ...).
    pub form: &'static str,
    pub judged: Judged,
    /// The operator that states it.
    pub operator: String,
    /// Each part of it, made stronger in turn.
    pub strengthened: Vec<Strengthened>,
    /// For a `<sce:possible>`, the invariant that it never holds: a run TLC
    /// finds to break it reaches a state where it holds, which is the
    /// guarantee's witness.
    pub witness: Option<String>,
    /// For a `<sce:possible>` asked from a condition, the operator that
    /// states the condition: it is judged `AG (from => EF cond)` (docs/adr/0115,
    /// D9, the amendment of 2026-12-11).
    pub from: Option<String>,
    /// For a temporal guarantee of a search with a bound, the temporal
    /// operator that a behaviour ends where the bound decides it, which the
    /// guarantee and each part of it made stronger are written so that such
    /// a behaviour cannot break (docs/adr/0115, D15). A part made stronger
    /// that holds is vacuity only where some fair behaviour is not so
    /// decided, which a run of this operator alone asks (the amendment of
    /// 2026-12-20). None for every other guarantee.
    pub escape: Option<&'static str>,
}

/// The specification a run checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spec {
    /// The machine with its observations, with no fairness: invariants.
    Safe,
    /// With the interpreter's fairness, time's, and the arrivals the
    /// assumptions say keep coming: temporal properties.
    Live,
    /// The safe specification of the module that labels each state with
    /// whether each predicate holds, by a variable of its own for each, for
    /// the graph `AG EF` and every invariant the graph decides are decided
    /// over.
    Possible,
    /// The live specification, of the behaviours that do not end at the
    /// most events from outside where arrivals are counted: a refinement
    /// (docs/adr/0156, D6).
    Refine,
}

impl Spec {
    fn name(self) -> &'static str {
        match self {
            Spec::Safe => "PSpec",
            Spec::Live => "PLiveSpec",
            Spec::Possible => "PossibleSpec",
            Spec::Refine => "PRefineSpec",
        }
    }
}

/// What a run checks of a specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check<'a> {
    Invariant(&'a str),
    Property(&'a str),
    /// Every invariant named, over the one state graph a run explores
    /// (docs/adr/0115, D15, "One search for many checks"). No run lists a
    /// temporal property beside another check: TLC names none it finds
    /// broken, so each is a run of its own ("Each progress check a search of
    /// its own").
    Invariants(&'a [&'a str]),
    Nothing,
}

/// What a run that checks `invariants` together lists: each invariant, and
/// `overflow` beside them, what every run checks of the queues it holds
/// (`NoOverflow`, and a copy's where the machine has children).
fn together_text(overflow: &str, invariants: &[&str]) -> String {
    let mut text = String::from("INVARIANTS\n");
    for name in invariants {
        text.push_str(&format!("    {name}\n"));
    }
    text.push_str(&format!("    {overflow}\n"));
    text
}

/// The initial predicate, the next-state action and the tuple of variables of
/// a properties module's specification, which a module whose states carry
/// predicates extends ([`PropertiesModule::carrying_module`]).
const SPECIFIED_BY: (&str, &str, &str) = ("PInit", "PNext", "pvars");

/// The form a statement of two runs is reported in.
pub const NONINTERFERENCE_FORM: &str = "noninterference";

/// What the properties' environment gives the viewers a self-composition
/// keeps (docs/adr/0151, step 4 of its order).
const PROP_VIEWERS: &str = "PropViewers";

/// The operator that is the texts the viewers of a self-composition are named by.
const PROP_VIEWER_TEXTS: &str = "PropViewerTexts";

/// The self-composition a statement of two runs is judged on (docs/adr/0151,
/// D7 and D10): the self-composed module of the machine, and the module that
/// extends it with the properties' environment, which every such run checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composed {
    pub module: super::self_composed::SelfComposed,
    /// The name of the module of the environment and its text.
    pub environment: String,
    pub text: String,
}

/// The properties of one machine as TLA+, and what judges each.
#[derive(Debug, Clone)]
pub struct PropertiesModule {
    /// The machine's own model, as `sce-codegen model` writes it.
    pub machine: DocumentModel,
    /// The self-composition the statements of two runs are judged on, where
    /// the properties state one (docs/adr/0151, D7 and D10).
    pub composed: Option<Composed>,
    /// The module's name and its text.
    pub module: String,
    pub text: String,
    /// Where in `text` each definition its properties state is: a run is
    /// staged with those it reads alone ([`PropertiesModule::text_read_by`]).
    pub(super) definitions: Vec<Definition>,
    pub guarantees: Vec<Guarantee>,
    /// The invariants of the machine's own state, each by its id and judged
    /// as an `<sce:always>` is (docs/adr/0115, D16): no guarantee, and no
    /// part of what composition reads.
    pub invariants: Vec<Guarantee>,
    /// The assumptions, by the `sce:req` token each states. None is
    /// discharged by another machine here, so every verdict lists them.
    pub assumptions: Vec<String>,
    /// The most events that come from outside, a bound of the search; 0 when
    /// none come, or when the environment waits and counts none.
    pub most: u32,
    /// Whether the properties assume `<sce:arrival when="settled"/>`: the
    /// environment gives an event from outside, and a delayed send comes due,
    /// only to a settled machine (docs/adr/0115, D15). The model is then
    /// judged with `ArriveSettled`, every verdict lists the assumption as not
    /// discharged, and the machine is held to settling again.
    pub arrives_settled: bool,
    /// Under that assumption, the capacities that bound the search in place
    /// of a count of arrivals: the delayed sends waiting and the external
    /// queue. None otherwise.
    pub capacities: Vec<Capacity>,
    /// Each row of the machine's transitions, numbered from 1 as the model
    /// numbers them, as a run trace names it: a written transition by its
    /// source and its place among that source's own (docs/adr/0089); `None`
    /// for an initial or a default transition.
    pub rows: Vec<Option<Fired>>,
    /// The refinement the properties declare, whose promise modules every
    /// run is staged with (docs/adr/0156, D6).
    pub refinement: Option<Refinement>,
    /// What a condition reads the machine by, its states and its data, and
    /// the ids of the `<data>` a property reads of it ([`readable_data`]): a
    /// property of a deployment the machine is a member of reads it by them
    /// too (docs/adr/0214, D8).
    pub(super) facts: Facts,
    pub(super) readable: BTreeSet<String>,
    /// What the module states that a judgement by composition reads of it
    /// (docs/adr/0214, D9).
    pub(super) contract: Contract,
    /// The children the machine's model composes, whose flat modules every
    /// run is staged with (docs/adr/0214, the amendment of 2026-12-09, S20).
    pub children: Vec<ChildModel>,
    /// Each member of a JSON object of no schema the machine, a child its model
    /// composes, an observer or a condition of its properties or of its
    /// deployment's reads.
    pub(super) member_reads: BTreeSet<MemberRead>,
}

/// What a machine's properties state that a judgement of its deployment by
/// composition reads (docs/adr/0214, D9): what the machine assumes of the
/// events that come, which a peer's guarantee may discharge, and what it
/// guarantees of every observation, which may discharge a peer's.
#[derive(Debug, Clone, Default)]
pub(super) struct Contract {
    /// Each `<sce:always>` assumption, by its `sce:req`, with the condition
    /// each event that comes meets, over the event `e`.
    pub(super) assumed: Vec<(String, String)>,
    /// Each `<sce:recurs>` assumption, by its `sce:req`, with the condition
    /// an event that keeps coming meets, over the event `e`: where no circle
    /// of discharges of progress passes through it, a guarantee of a peer
    /// that it keeps sending one discharges it (docs/adr/0214, D14).
    pub(super) recurring: Vec<(String, String)>,
    /// Each `<sce:always>` guarantee, by its `sce:req`, with its condition
    /// over the observation `obs`.
    pub(super) kept: Vec<(String, String)>,
    /// Each `<sce:recurs>` guarantee with no `unless`, by its `sce:req`,
    /// with the condition over the observation `obs` that an observation
    /// keeps meeting (docs/adr/0214, D14).
    pub(super) kept_recurring: Vec<(String, String)>,
    /// Each guarantee of progress, by its `sce:req`, with its conditions
    /// over the observation `obs` (docs/adr/0214, D18).
    pub(super) kept_progress: Vec<(String, Progress)>,
    /// Each `<sce:step>` guarantee, by its `sce:req`, with its condition
    /// over the observation `obs` and the one before it,
    /// `before.observation` (docs/adr/0214, D19).
    pub(super) kept_step: Vec<(String, String)>,
    /// The counts of what crossed the machine's interface its conditions
    /// read (docs/adr/0214, D12), numbered as the module holds them.
    pub(super) counted: Counted,
    /// The `sce:req` of each `<sce:always>` assumption that reads a count,
    /// whose condition is then over `e`, `sentSoFar` and `cameSoFar`.
    pub(super) assumed_counts: BTreeSet<String>,
    /// The `sce:req` of each `<sce:always>` guarantee that reads a count,
    /// whose condition is then over `sentSoFar` and `cameBefore`.
    pub(super) kept_counts: BTreeSet<String>,
    /// Each `<sce:always>` guarantee of the order of sends, by its
    /// `sce:req`, with its condition over the counts at a send
    /// (`p_sent`), at each of which it is read (docs/adr/0214, D16).
    pub(super) kept_order: Vec<(String, String)>,
}

/// The conditions of a guarantee of progress over the observation `obs`
/// (docs/adr/0214, D18).
#[derive(Debug, Clone)]
pub(super) enum Progress {
    /// `<sce:recurs>`: `cond` holds again and again, unless from some
    /// moment `unless` always does.
    Recurs {
        cond: String,
        unless: Option<String>,
    },
    /// `<sce:leads-to>`: after an observation where `from` holds, one comes
    /// where `to` does.
    LeadsTo { from: String, to: String },
}

/// The counts of what crossed a machine's interface its conditions read
/// (docs/adr/0214, D12), each numbered from 1 in the order first read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Counted {
    /// Each destination and event a `sentCount()` reads: the sends of that
    /// event that destination names (`Sent::destination`).
    pub(super) sent: Vec<(String, String)>,
    /// Each event a `cameCount()` reads, by its name.
    pub(super) came: Vec<String>,
}

impl Counted {
    fn is_empty(&self) -> bool {
        self.sent.is_empty() && self.came.is_empty()
    }

    /// The number of the count of the sends of `event` to `destination`.
    fn sent_at(&mut self, destination: &str, event: &str) -> usize {
        let known = self
            .sent
            .iter()
            .position(|(to, sent)| to == destination && sent == event);
        known.unwrap_or_else(|| {
            self.sent.push((destination.to_string(), event.to_string()));
            self.sent.len() - 1
        }) + 1
    }

    /// The number of the count of the events named `event` that came.
    fn came_at(&mut self, event: &str) -> usize {
        let known = self.came.iter().position(|came| came == event);
        known.unwrap_or_else(|| {
            self.came.push(event.to_string());
            self.came.len() - 1
        }) + 1
    }
}

/// The call a condition counts the sends the machine made by
/// (docs/adr/0214, D12).
pub(super) const SENT_COUNT: &str = "sentCount";

/// The call a condition counts the events that came to the machine by
/// (docs/adr/0214, D12).
pub(super) const CAME_COUNT: &str = "cameCount";

/// What a count of the calls of the host would be called by, which no
/// condition reads (docs/adr/0214, the amendment of 2026-12-14).
const CALLED_COUNT: &str = "calledCount";

/// Why the calls of the host are not counted: a count of what crossed the
/// interface ties what comes to what was sent, for an assumption of an answer
/// and the guarantee of a peer that discharges it (docs/adr/0214, D12), and of
/// a call of the host nothing comes and no peer is told.
const CALLS_UNCOUNTED: &str = "calledCount(), which has no translation: a count of what crossed \
     the machine's interface ties what comes to what it sent, for an assumption that an answer \
     comes only to a question and the guarantee of the peer that discharges it (docs/adr/0214, \
     D12), and a call of the host is an output no event answers and no peer is told \
     (docs/adr/0156, D17); called() reads whether the macrostep observed made one";

/// Why a count is refused where it is not compared with a count.
const COUNT_COMPARED: &str = "a count compared with what is no count, which has no translation: \
     a condition compares a sentCount() or a cameCount() with another count, each the whole of \
     its side of the comparison, since what came is at most the most events the exploration lets \
     come and what was sent is held one past it (docs/adr/0214, D12 and D16)";

/// Why an assumption that compares two counts of what was sent is refused.
const ORDER_SENT_ASSUMED: &str = "two counts of what the machine sent compared in an \
     assumption, which has no translation: what the machine sent is no order it is given, and an \
     assumption compares what came of two events, the order they came in, or what came with what \
     was sent (docs/adr/0214, D16)";

/// Why a guarantee that compares two counts of what came is refused.
const ORDER_CAME_KEPT: &str = "two counts of what came compared in a guarantee, which has no \
     translation: what had come when a macrostep began is the order the machine was given, read \
     in an assumption where each event comes (docs/adr/0214, D16)";

/// Why a guarantee of the order of sends that reads anything else is
/// refused.
const ORDER_ALONE: &str = "a guarantee that compares two counts of what the machine sent, the \
     order it sends in, is read at each send, and reads nothing else: its condition is such \
     comparisons joined by &&, || and !, since anything else is read where a step ends, which is \
     another moment (docs/adr/0214, D16)";

/// What `sentCount()` reads where the counts so far are read
/// (docs/adr/0214, D12).
pub(super) const SENT_SO_FAR: &str = "sentSoFar";

/// What `sentCount()` reads in a guarantee of the order of sends: the
/// counts at the send it is read at (docs/adr/0214, D16).
const SENT_AT: &str = "p_sent";

/// The name of the invariant that holds while no count a guarantee of the
/// order of sends compares has passed the most events that come: a run of it
/// that fails shows the search reached the hold (docs/adr/0214, D16).
pub const SENT_COUNTS_UNHELD: &str = "SentCountsUnheld";

/// Why a count is refused where no condition of the moment reads one.
const COUNT_NOT_READ: &str = "a count of what crossed the machine's interface, which only the \
     condition of an <sce:always> assumption or guarantee reads (docs/adr/0214, D12)";

/// Why a count is refused in a property that is no `<sce:always>`.
const COUNTS_ALWAYS: &str = "a count of what crossed the machine's interface in a property \
     that is no <sce:always>, which has no translation: a count is read where an event comes and \
     where a macrostep is observed, and the assumption it serves and the guarantee that \
     discharges it are each a condition of that moment (docs/adr/0214, D12)";

/// Why a count is refused where the environment waits for the machine to
/// settle.
const COUNTS_SETTLED: &str = "a count of what crossed the machine's interface where the \
     environment waits for the machine to settle (<sce:arrival when=\"settled\"/>), which \
     counts no arrivals: no most holds the counts, and the search would not end \
     (docs/adr/0214, D12)";

/// The count call `expr` is, by its name.
pub(super) fn count_call(expr: &Expr) -> Option<&str> {
    let ExprKind::Call { callee, .. } = &expr.kind else {
        return None;
    };
    match &callee.kind {
        ExprKind::Ident(name) if name == SENT_COUNT || name == CAME_COUNT => Some(name.as_str()),
        _ => None,
    }
}

/// What the comparisons of counts a condition makes compare
/// (docs/adr/0214, D12 and D16).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Compared {
    /// A count of what was sent with one of what came.
    across: bool,
    /// Two counts of what came: the order the events came in.
    came: bool,
    /// Two counts of what was sent: the order the machine sent in.
    sent: bool,
}

impl Compared {
    fn any(self) -> bool {
        self.across || self.came || self.sent
    }

    fn with(self, other: Compared) -> Compared {
        Compared {
            across: self.across || other.across,
            came: self.came || other.came,
            sent: self.sent || other.sent,
        }
    }
}

/// What `expr` compares of the counts of what crossed the machine's
/// interface (docs/adr/0214, D12 and D16), each count compared with another
/// count; or why it reads one that has no translation.
fn counts_compared(expr: &Expr) -> Result<Compared, String> {
    match &expr.kind {
        ExprKind::Binary { op, left, right }
            if count_call(left).is_some() || count_call(right).is_some() =>
        {
            let compares = matches!(
                op,
                BinOp::Lt
                    | BinOp::LtEq
                    | BinOp::Gt
                    | BinOp::GtEq
                    | BinOp::StrictEq
                    | BinOp::StrictNeq
                    | BinOp::LooseEq
                    | BinOp::LooseNeq
            );
            match (count_call(left), count_call(right)) {
                (Some(one), Some(other)) if compares => Ok(if one != other {
                    Compared {
                        across: true,
                        ..Compared::default()
                    }
                } else if one == CAME_COUNT {
                    Compared {
                        came: true,
                        ..Compared::default()
                    }
                } else {
                    Compared {
                        sent: true,
                        ..Compared::default()
                    }
                }),
                _ => Err(COUNT_COMPARED.to_string()),
            }
        }
        ExprKind::Call { args, .. } => {
            if count_call(expr).is_some() {
                return Err(COUNT_COMPARED.to_string());
            }
            let mut read = Compared::default();
            for argument in args {
                read = read.with(counts_compared(argument)?);
            }
            Ok(read)
        }
        ExprKind::Object(fields) => {
            let mut read = Compared::default();
            for (_, value) in fields {
                read = read.with(counts_compared(value)?);
            }
            Ok(read)
        }
        ExprKind::Unary { operand, .. } => counts_compared(operand),
        ExprKind::Logical { left, right, .. } | ExprKind::Binary { left, right, .. } => {
            Ok(counts_compared(left)?.with(counts_compared(right)?))
        }
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => Ok(counts_compared(condition)?
            .with(counts_compared(consequent)?)
            .with(counts_compared(alternate)?)),
        _ => Ok(Compared::default()),
    }
}

/// Whether `expr` is comparisons of two counts of what was sent alone,
/// joined by `&&`, `||` and `!` (docs/adr/0214, D16).
fn order_alone(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Bool(_) => true,
        ExprKind::Logical { left, right, .. } => order_alone(left) && order_alone(right),
        ExprKind::Unary {
            op: UnaryOp::Not,
            operand,
        } => order_alone(operand),
        ExprKind::Binary { left, right, .. } => {
            count_call(left) == Some(SENT_COUNT) && count_call(right) == Some(SENT_COUNT)
        }
        _ => false,
    }
}

/// Each destination and event a `sentCount()` of `expr` counts, in the
/// order written, into `read`.
pub(super) fn sent_counts_read(expr: &Expr, read: &mut Vec<(String, String)>) {
    match &expr.kind {
        ExprKind::Call { args, .. } => {
            if count_call(expr) == Some(SENT_COUNT) {
                if let [Expr {
                    kind: ExprKind::Str(destination),
                    ..
                }, Expr {
                    kind: ExprKind::Str(event),
                    ..
                }] = args.as_slice()
                {
                    read.push((destination.clone(), event.clone()));
                }
                return;
            }
            for argument in args {
                sent_counts_read(argument, read);
            }
        }
        ExprKind::Unary { operand, .. } => sent_counts_read(operand, read),
        ExprKind::Logical { left, right, .. } | ExprKind::Binary { left, right, .. } => {
            sent_counts_read(left, read);
            sent_counts_read(right, read);
        }
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            sent_counts_read(condition, read);
            sent_counts_read(consequent, read);
            sent_counts_read(alternate, read);
        }
        _ => {}
    }
}

/// What a condition reads of the counts of what crossed the machine's
/// interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reads {
    /// No count.
    Nothing,
    /// Counts, read where an event comes or where a step ends
    /// (docs/adr/0214, D12).
    Counts,
    /// The order the machine sends in, read at each send (docs/adr/0214,
    /// D16).
    Order,
}

/// What a condition of `form` reads of the counts of what crossed the
/// machine's interface (docs/adr/0214, D12 and D16), in an assumption where
/// `assumed` and in a guarantee where not; or why one has no translation
/// there. A condition that does not parse is its translation's to refuse.
fn reads_counts(form: &PropertyForm, settled: bool, assumed: bool) -> Result<Reads, String> {
    let mut compared = Compared::default();
    let mut parsed = Vec::new();
    for (source, _, _) in conditions(form) {
        if let Ok(expr) = parse_expression(source.trim()) {
            compared = compared.with(counts_compared(&expr)?);
            parsed.push(expr);
        }
    }
    if !compared.any() {
        return Ok(Reads::Nothing);
    }
    if settled {
        return Err(COUNTS_SETTLED.to_string());
    }
    if !matches!(form, PropertyForm::Always { .. }) {
        return Err(COUNTS_ALWAYS.to_string());
    }
    if assumed {
        return if compared.sent {
            Err(ORDER_SENT_ASSUMED.to_string())
        } else {
            Ok(Reads::Counts)
        };
    }
    if compared.came {
        return Err(ORDER_CAME_KEPT.to_string());
    }
    if !compared.sent {
        return Ok(Reads::Counts);
    }
    if parsed.iter().all(order_alone) {
        Ok(Reads::Order)
    } else {
        Err(ORDER_ALONE.to_string())
    }
}

/// The name of the invariant that holds while fewer than the most events
/// have come: a run of it that fails shows the bound was reached.
pub const WITHIN_MOST: &str = "WithinMost";

/// The name of the property every machine is held to: every macrostep ends,
/// so there is always a next observation, or the session has ended.
pub const MACROSTEPS_END: &str = "MacrostepsEnd";

/// The name of the invariant that holds while no step of the machine is
/// withheld because what it would compute leaves TLC's integers (`CutHere`,
/// docs/adr/0156, D17): a run of it that fails shows the search reached
/// [`INTEGER_RANGE`]. Written where a step can be withheld so
/// ([`PropertiesModule::cuts`]).
pub const WITHIN_INTEGER_RANGE: &str = "WithinIntegerRange";

/// The bound a search names where it withheld a step of the machine because
/// what the step would compute leaves TLC's integers (docs/adr/0156, D17).
pub const INTEGER_RANGE: &str = "integer-range";

/// The name of the property every machine judged under
/// `<sce:arrival when="settled"/>` is held to besides: it settles again, or
/// the session has ended. Without it the machine could keep every event from
/// outside away, and a guarantee about answering one would hold for nothing.
pub const SETTLES_AGAIN: &str = "SettlesAgain";

/// The temporal operator of one machine's module that a behaviour ends
/// where a bound of the search decides it: from some step on the bound
/// refuses every arrival, a step is withheld at TLC's integers, or the
/// model's time has ended (docs/adr/0115, D15).
pub const BOUND_REACHED: &str = "BoundReached";

/// What the assumptions not discharged name `<sce:arrival when="settled"/>`
/// by: the element as it is written, since it states no `sce:req`.
pub const ARRIVAL_SETTLED: &str = "<sce:arrival when=\"settled\"/>";

/// The most a queue holds in the search where the document declares no
/// capacity for it: a bound of the search, named where it is reached
/// (docs/adr/0115, D15).
pub const SEARCHED_CAPACITY: u32 = 2;

/// A queue the environment that waits bounds by its capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Queue {
    /// The delayed sends not yet due, bounded by `sce:scheduler-capacity`
    /// (docs/adr/0132).
    Delayed,
    /// The external queue, bounded by `sce:capacity`.
    External,
}

impl Queue {
    /// What it holds, as a verdict names it.
    pub fn holds(self) -> &'static str {
        match self {
            Queue::Delayed => "the delayed sends waiting",
            Queue::External => "the events on the external queue",
        }
    }

    /// The invariant of the properties module that no step of the
    /// interpreter passes its capacity.
    pub fn invariant(self) -> &'static str {
        match self {
            Queue::Delayed => "DelayedKept",
            Queue::External => "QueueKept",
        }
    }

    /// The definition of the properties module that gives its capacity.
    fn constant(self) -> &'static str {
        match self {
            Queue::Delayed => "PropDelayedCapacity",
            Queue::External => "PropQueueCapacity",
        }
    }

    /// The attribute of a document's `<scxml>` that declares its capacity.
    fn declared_by(self) -> &'static str {
        match self {
            Queue::Delayed => "sce:scheduler-capacity",
            Queue::External => "sce:capacity",
        }
    }
}

/// The capacity of one queue in the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capacity {
    /// The queue it bounds.
    pub queue: Queue,
    /// The most it holds.
    pub most: u32,
    /// Whether the document declares it, or the deployment the machine is
    /// read as placed by does in its place: a step that would pass it is then
    /// a violation, since the runtime refuses that step; else the capacity is
    /// a bound of the search, which a verdict names where it is reached.
    pub declared: bool,
    /// Whether it is the deployment's default, the document declaring none
    /// ([`document_model::DEPLOYED_QUEUE_CAPACITY`]): a declared capacity,
    /// which the module names the deployment's.
    pub deployed: bool,
}

impl Capacity {
    /// The capacity of `queue`, as the document declares it or, where
    /// `deployed`, as its deployment does in its place, or as the search
    /// bounds it where neither declares one.
    fn of(queue: Queue, declared: Option<u32>, deployed: bool) -> Self {
        Self {
            queue,
            most: declared.unwrap_or(SEARCHED_CAPACITY),
            declared: declared.is_some(),
            deployed: deployed && declared.is_some(),
        }
    }

    /// The bound it is named by where a step would pass it.
    pub fn bound(&self) -> String {
        format!("{} ({})", self.queue.holds(), self.most)
    }
}

/// One definition the properties state of a guarantee or of a part of one
/// (the guarantee, its witness, the condition it is asked from, each part made
/// stronger): the operator it defines, and where its text, with the comment
/// that names the guarantee, is in the module's, and that text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Definition {
    operator: String,
    at: std::ops::Range<usize>,
    stated: String,
}

/// The definitions the properties state, written in order, each by the
/// operator it defines ([`Writer::stated`]).
#[derive(Debug, Default)]
struct Statements {
    text: String,
    each: Vec<Definition>,
}

impl Statements {
    /// Write `text`, the definition of `operator`, after the others.
    fn define(&mut self, operator: &str, text: String) {
        let start = self.text.len();
        self.text.push_str(&text);
        self.each.push(Definition {
            operator: operator.to_string(),
            at: start..self.text.len(),
            stated: text,
        });
    }

    /// Each definition, placed in a module whose text holds the statements
    /// from `at` on.
    fn placed(self, at: usize) -> Vec<Definition> {
        self.each
            .into_iter()
            .map(|definition| Definition {
                at: at + definition.at.start..at + definition.at.end,
                ..definition
            })
            .collect()
    }
}

/// Whether `text` names `operator`: holds it with no character of a TLA+
/// identifier on either side.
fn names_operator(text: &str, operator: &str) -> bool {
    let identifier = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(operator).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(identifier)
            && !text[at + operator.len()..]
                .chars()
                .next()
                .is_some_and(identifier)
    })
}

impl PropertiesModule {
    /// The shapes of each member read that no JSON object the exploration
    /// names has, so that no verdict says what is done with one (docs/adr/0163,
    /// "Amendment (2026-12-27)", V5).
    pub fn unexplored_members(&self) -> Vec<UnexploredMember> {
        let explored: Vec<ExploredObject> = std::iter::once(&self.machine.tables)
            .chain(self.children.iter().map(|child| &child.model.tables))
            .flat_map(|tables| tables.json_objects.iter().cloned())
            .collect();
        json_object::unexplored(&self.member_reads, &explored)
    }

    /// The text of the module as a run that reads `read` beside it (its
    /// configuration and every other module it is staged with) is staged
    /// with it (docs/adr/0230, D3): the module's own text with every
    /// definition the properties state that a text of `read`, the module's
    /// text around the definitions, or a definition kept names, and no other.
    /// A definition no text the run reads names is no part of what TLC
    /// evaluates, so the run answers alike without it; and a run is keyed by
    /// what it is staged with, so a guarantee written otherwise moves the key
    /// of each run that reads it, and of no other. A text that no longer
    /// holds each definition where it was written, written over since, is
    /// staged whole: what it states apart is then not known.
    pub fn text_read_by(&self, read: &[&str]) -> String {
        let (Some(first), Some(last)) = (self.definitions.first(), self.definitions.last()) else {
            return self.text.clone();
        };
        let placed = self.definitions.iter().all(|definition| {
            self.text.get(definition.at.clone()) == Some(definition.stated.as_str())
        });
        if !placed {
            return self.text.clone();
        }
        let around = [&self.text[..first.at.start], &self.text[last.at.end..]];
        let mut kept = vec![false; self.definitions.len()];
        let mut reading: Vec<&str> = around.into_iter().chain(read.iter().copied()).collect();
        while let Some(text) = reading.pop() {
            for (at, definition) in self.definitions.iter().enumerate() {
                if !kept[at] && names_operator(text, &definition.operator) {
                    kept[at] = true;
                    reading.push(&self.text[definition.at.clone()]);
                }
            }
        }
        let mut text = around[0].to_string();
        for (definition, kept) in self.definitions.iter().zip(kept) {
            if kept {
                text.push_str(&self.text[definition.at.clone()]);
            }
        }
        text.push_str(around[1]);
        text
    }

    /// The definition of `operator` the module states, as `Name == formula`:
    /// the statement of the obligation of an invariant (docs/adr/0115, D16).
    /// None where the module states no such operator.
    pub fn statement(&self, operator: &str) -> Option<String> {
        let head = format!("\n{operator} ==\n    ");
        let start = self.text.find(&head)? + head.len();
        let end = self.text[start..]
            .find("\n\n")
            .map_or(self.text.len(), |length| start + length);
        Some(format!("{operator} == {}", &self.text[start..end]))
    }

    /// Whether a step of the machine can be withheld because what it would
    /// compute leaves TLC's integers (`CutHere`, docs/adr/0156, D17): a
    /// `sce-static` document's, whose computations are checked, or a step of
    /// a child the machine's model composes whose document is one
    /// (docs/adr/0214, the amendment of 2026-12-09, S26). The module then
    /// states [`WITHIN_INTEGER_RANGE`], and every escape of a bound takes the
    /// cut besides.
    pub fn cuts(&self) -> bool {
        self.machine.tables.typed.is_some()
            || self
                .children
                .iter()
                .any(|child| child.model.tables.typed.is_some())
    }

    /// Whether a guarantee of the order of sends is read at each send, where
    /// none of the counts it compares is held: the module then states
    /// [`SENT_COUNTS_UNHELD`], a run of which says whether the search
    /// reached the hold (docs/adr/0214, D16).
    pub fn reads_order_of_sends(&self) -> bool {
        !self.contract.kept_order.is_empty()
    }

    /// The invariant that fewer than the most events from outside came to
    /// each child the exploration gives some, where they are counted, with
    /// the bound a verdict names where a run breaks it (docs/adr/0261, D4).
    pub fn child_bounds(&self) -> impl Iterator<Item = (&str, String)> {
        self.children.iter().filter_map(|child| {
            let outside = child.outside.as_ref()?;
            let most = outside.most?;
            let path = children::invoke_path(&self.children, child);
            Some((
                outside.within_most.as_str(),
                format!("the most events from outside to a session of the child `{path}` ({most})"),
            ))
        })
    }

    /// The configuration of a run of `spec` checking `check`.
    pub fn config(&self, spec: Spec, check: Check<'_>) -> String {
        let mut text = format!("SPECIFICATION {}\n", spec.name());
        text.push_str(&self.constants());
        // Past its capacity a queue of the machine's flat module is no longer
        // Appendix D's (docs/adr/0156, D17), so every run checks that none is
        // passed, beside what it checks: `super::verdicts` refuses a run that
        // passes one, and answers nothing of the property it checked.
        // docs/adr/0214, the amendment of 2026-12-09, S20: a copy's queues are
        // held to their slots as the machine's are.
        let overflow = if self.children.is_empty() {
            NO_OVERFLOW.to_string()
        } else {
            format!("{NO_OVERFLOW}\n    {}", children::COPIES_NO_OVERFLOW)
        };
        match check {
            Check::Invariant(name) => {
                text.push_str(&format!("INVARIANTS\n    {name}\n    {overflow}\n"));
            }
            Check::Property(name) => text.push_str(&format!(
                "INVARIANT\n    {overflow}\nPROPERTY\n    {name}\n"
            )),
            Check::Invariants(invariants) => text.push_str(&together_text(&overflow, invariants)),
            Check::Nothing => text.push_str(&format!("INVARIANT\n    {overflow}\n")),
        }
        text.push_str("CHECK_DEADLOCK FALSE\n");
        text
    }

    /// The configuration of the run that checks `invariant`, the invariant
    /// of a statement of two runs, on the self-composition (docs/adr/0151,
    /// D7 and D10): the constants of every run, every part of a view's plan
    /// in, and the viewers the environment gives, under the specification of
    /// the statement, with neither copy passing a queue's capacity.
    pub fn composed_config(&self, invariant: &str) -> String {
        let mut text = format!(
            "SPECIFICATION {}\n",
            super::self_composed::spec_of(invariant)
        );
        text.push_str(&self.constants());
        for part in super::view_model::PARTS {
            text.push_str(&format!("    {part} = TRUE\n"));
        }
        let views = &self.machine.tables.views;
        if views.iter().any(|(_, view)| view.names_texts()) {
            text.push_str(&format!(
                "    {} <- {PROP_VIEWER_TEXTS}\n",
                super::view_model::VIEWER_TEXTS
            ));
        }
        text.push_str(&format!(
            "    {} <- {PROP_VIEWERS}\nINVARIANTS\n    {invariant}\n    {}\nCHECK_DEADLOCK FALSE\n",
            super::view_model::VIEWERS,
            super::self_composed::NO_OVERFLOW
        ));
        text
    }

    /// The CONSTANTS section every run of the machine's module gives.
    fn constants(&self) -> String {
        // The machine's flat module writes Appendix D's tables, and its module
        // substitutes each into every instance of the semantics
        // (docs/adr/0156, D17): a run gives the scxml element, the
        // environment, and every part of the semantics and of the value
        // modules in, as the semantics is the recommendation's.
        let mut text = "CONSTANTS\n".to_string();
        text.push_str(&format!("    Root = {ROOT}\n"));
        if self.arrives_settled {
            // docs/adr/0115, D15: the environment waits for the machine to
            // settle, and no count of arrivals is named.
            text.push_str(
                "    Outside <- PropOutside\n    MaxOutside = 0\n    ArriveSettled = TRUE\n",
            );
        } else {
            text.push_str(
                "    Outside <- PropOutside\n    MaxOutside <- PropMaxOutside\n    ArriveSettled = FALSE\n",
            );
        }
        for part in PARTS.iter().chain(VALUE_PARTS.iter()) {
            text.push_str(&format!("    {part} = TRUE\n"));
        }
        text.push_str(&format!("    {CUT_TO_TLC} = TRUE\n"));
        // The machine's flat module holds its queues in as many slots as the
        // document's capacities, and a run gives it those capacities.
        text.push_str(&capacity_constants(self.machine.tables.capacities));
        text
    }

    /// The module whose states carry whether each of `predicates` holds, for
    /// the one graph whether each holds in every state, or `AG EF` of it, is
    /// decided over (docs/adr/0115, D9 and D15, "One search for many
    /// checks"): its name and its text.
    pub fn carrying_module(&self, predicates: &[&str]) -> (String, String) {
        let name = format!("{}Possible", self.module);
        let modules = self.modules();
        let variables = super::models::variables_of(
            &self.module,
            modules
                .iter()
                .map(|(module, text)| (module.as_str(), *text)),
        );
        let text = super::models::carrying_module_each(
            &name,
            &self.module,
            &variables,
            predicates,
            SPECIFIED_BY,
        );
        (name, text)
    }

    /// The modules a run of the properties reads beside the semantics, each
    /// by its name and its text: the machine's model, the flat module it
    /// extends and the module of assumptions that one extends, the
    /// properties module, the modules of the promise the properties declare
    /// the machine refines (docs/adr/0156, D6), the self-composed module and
    /// the module of its environment (docs/adr/0151, D7 and D10), and the
    /// flat module and the module of assumptions of each child the machine's
    /// model composes (docs/adr/0214, the amendment of 2026-12-09, S20).
    pub fn modules(&self) -> Vec<(String, &str)> {
        let mut modules = vec![
            (self.machine.module.clone(), self.machine.text.as_str()),
            (self.machine.flat_module(), self.machine.flat.as_str()),
            (
                self.machine.assumptions_module(),
                self.machine.assumptions.as_str(),
            ),
            (self.module.clone(), self.text.as_str()),
        ];
        if let Some(refinement) = &self.refinement {
            for (module, text) in &refinement.modules {
                modules.push((module.clone(), text.as_str()));
            }
        }
        if let Some(composed) = &self.composed {
            modules.push((
                composed.module.module.clone(),
                composed.module.text.as_str(),
            ));
            modules.push((composed.environment.clone(), composed.text.as_str()));
        }
        for child in &self.children {
            modules.push((child.model.flat_module(), child.model.flat.as_str()));
            modules.push((
                child.model.assumptions_module(),
                child.model.assumptions.as_str(),
            ));
        }
        modules
    }
}

/// The module of `documents`' properties, or every construct of them with no
/// translation, every property refused, or what of the exploration is not as
/// the machine is.
pub fn write(documents: &Documents) -> Result<PropertiesModule, FormalError> {
    write_meeting(documents, &[])
}

/// The module of `documents`' properties as [`write()`] writes it, with the
/// history variable `met` keeping each kind of goal of `met` where it names
/// any (docs/adr/0156, D16): the module paths are chosen over.
pub fn write_meeting(documents: &Documents, met: &[Met]) -> Result<PropertiesModule, FormalError> {
    write_as(documents, met, AsMember::default())
}

/// What a product of machines gives the module of one of its members
/// (docs/adr/0214, D6), each none for a machine judged alone.
#[derive(Debug, Clone, Copy, Default)]
struct AsMember<'a> {
    /// The name of the machine's module: a product holds one module for each
    /// member, and two members may be of one document. None names it by the
    /// document.
    module: Option<&'a str>,
    /// The events the members of the product send the machine, which come to
    /// it off their wires and never from the exploration: its table of names
    /// holds each, and none is an event the exploration gives none of.
    wired: &'a [String],
    /// Whether the machine's events carry their origin whatever its document
    /// reads: the product holds an open machine, or a member reads
    /// `_event.origin` (docs/adr/0214, the amendment of 2026-12-09, S13).
    originated: bool,
    /// The parties of the product as the tables of the normal forms read
    /// them, and which of them the machine is, its children after it
    /// ([`document_model::Options::product`]).
    product: Option<text_forms::Among<'a>>,
    /// The operations of the host whose calls the conditions of the product
    /// read of the machine (docs/adr/0214, the amendment of 2026-12-14): the
    /// module is written before those conditions are read, so it gathers
    /// them beside the calls its own conditions read.
    called: &'a [String],
    /// Whether a guarantee of the product is an `<sce:step>`, which reads
    /// the observation before each member's last, so the member's module
    /// keeps it ([`ModuleParts::previous`]).
    previous: bool,
}

/// The model of the machine `documents` names written with no event from
/// outside given, and what the build gathered of its document for the
/// tables of the normal forms (docs/adr/0156, D17, amended 2026-12-09): its
/// sends are the document's whatever its environment gives it
/// (docs/adr/0214, D6), and the parties it is judged with read the data of
/// what it sends them by what it gathers ([`text_forms::Party`]). A send to
/// a child its `<invoke>`s start stays inside it (docs/adr/0214, the
/// amendment of 2026-12-09, S20).
pub(super) fn written_with_nothing_given(
    documents: &Documents,
) -> Result<(DocumentModel, text_forms::Gathered), FormalError> {
    let exploration = &documents.exploration.model;
    let machine_label = documents.machine.path.display().to_string();
    let exploration_label = documents.exploration.path.display().to_string();
    let (model, _, gathered) = document_model::write_gathering(
        &documents.machine.model,
        &machine_label,
        document_model::Options {
            given: document_model::Given {
                manifest: &exploration_label,
                payloads: &[],
                deployed: &exploration.deployed,
                sampled: &exploration.sampled,
                origins: &[],
                decoded: &exploration.decoded,
            },
            children: true,
            ..document_model::Options::default()
        },
    )?;
    Ok((model, gathered))
}

/// Whether a session whose model's tables are `receiver` holds the data of
/// `event`, which comes to it from one whose tables are `sender`, by another
/// schema than the sender does: each imports the event's schema, and the
/// receiver reads the value the sender made by its own (docs/adr/0214, D6, and
/// the amendment of 2026-12-09, S24). An event whose data the receiver holds
/// none of is read by no schema. A member of a product and the members it
/// sends, and a child and its parent, are held to it alike.
fn held_apart(
    sender: &document_model::ModelTables,
    receiver: &document_model::ModelTables,
    event: &str,
) -> bool {
    receiver
        .payloads
        .get(event)
        .is_some_and(|taken| sender.payloads.get(event) != Some(taken))
}

/// The module of `documents`' properties as [`write_meeting`] writes it, of
/// a machine that is the member of a product `member` says.
fn write_as(
    documents: &Documents,
    met: &[Met],
    member: AsMember<'_>,
) -> Result<PropertiesModule, FormalError> {
    let machine_label = documents.machine.path.display().to_string();
    let exploration = &documents.exploration.model;
    let exploration_label = documents.exploration.path.display().to_string();
    // docs/adr/0214, the amendment of 2026-12-09, S20: what the machine's
    // children send it `#_parent` comes to it from them, and its model
    // composes them.
    let machine_wired: Vec<String> = member
        .wired
        .iter()
        .cloned()
        .chain(children::sent_up(&documents.children, None))
        .collect();
    // docs/adr/0156, D17, amended 2026-12-09: the tables of the normal forms
    // read the data of an event a child sends the machine in the child's
    // document, as a member of a product reads its peers'. A machine judged
    // alone whose model composes children is the first of its parties, its
    // children after it.
    let alone_parties;
    let product = match member.product {
        Some(product) => Some(product),
        None if documents.children.is_empty() => None,
        None => {
            let (_, mut gathered) = written_with_nothing_given(documents)?;
            gathered.take_named(&exploration.payloads, &[]);
            let machine = text_forms::Party {
                name: format!("the machine `{}`", documents.machine.model.name),
                gathered,
                modelled: true,
                senders: BTreeSet::new(),
            };
            // The machine's module, as the one written below names it.
            let module = member.module.unwrap_or(&documents.machine.model.name);
            alone_parties = text_forms::Parties::new(children::parties(
                machine,
                module,
                &documents.children,
                &exploration.children,
                0,
            ));
            Some(text_forms::Among {
                parties: &alone_parties,
                at: 0,
            })
        }
    };
    // The events the exploration lets come from outside are events of the
    // machine's table of names, which `NameMatch` reads them by; the values
    // it names are those the environment gives (docs/adr/0115, D15).
    let (mut machine, facts) = document_model::write_with_facts(
        &documents.machine.model,
        &machine_label,
        document_model::Options {
            module: member.module,
            events: &exploration.outside,
            wired: &machine_wired,
            originated: member.originated,
            children: true,
            product,
            given: document_model::Given {
                manifest: &exploration_label,
                payloads: &exploration.payloads,
                deployed: &exploration.deployed,
                sampled: &exploration.sampled,
                origins: &exploration.origins,
                decoded: &exploration.decoded,
            },
            ..document_model::Options::default()
        },
    )?;
    // docs/adr/0214, D3: whoever a machine sends to is its environment, and
    // may answer with any event the machine takes. The events the
    // exploration gives are the ones searched, so each the machine takes
    // and the exploration gives none of is a bound a verdict that holds
    // names: never an answer assumed not to come. In a product the events
    // its members send the machine come too (D6).
    if !machine.tables.sends.is_empty() {
        let given: Vec<String> = exploration
            .outside
            .iter()
            .chain(&machine_wired)
            .cloned()
            .collect();
        let ungiven = ungiven_events(&documents.machine.model, &given);
        if !ungiven.is_empty() {
            let named: Vec<String> = ungiven.iter().map(|name| format!("`{name}`")).collect();
            machine.tables.bounds.push(format!(
                "the events the machine takes that the exploration gives none of ({})",
                named.join(", ")
            ));
        }
    }
    let mut writer = Writer {
        refusals: Vec::new(),
        refused: Vec::new(),
        integers: false,
        member_reads: BTreeSet::new(),
    };
    // docs/adr/0170, the amendment in order step 8, item 6: a scenario of the
    // properties replays the inputs it gives, and no answer of a seam.
    for state in &machine.tables.invokers {
        writer.refusals.push(format!(
            "{machine_label}: the state `{state}` calls a seam, and the scenarios of a \
             properties document replay the inputs they give, which no seam answers \
             (docs/adr/0170, the amendment in order step 8, item 6)"
        ));
    }
    let children = children::write(
        &machine,
        &documents.children,
        member.originated,
        product,
        member.product.is_none(),
        children::ToChildren {
            manifest: &exploration_label,
            children: &exploration.children,
        },
        &mut writer.refusals,
    )?;
    // docs/adr/0261, D4: what the exploration names for the data of an event
    // that comes to a child bounds the search as what it names for the
    // machine's own does.
    for child in &children {
        let path = children::invoke_path(&children, child);
        for bound in &child.model.tables.bounds {
            machine
                .tables
                .bounds
                .push(format!("of the child `{path}`, {bound}"));
        }
    }
    for child in children.iter().filter(|child| !child.ungiven.is_empty()) {
        let named: Vec<String> = child
            .ungiven
            .iter()
            .map(|name| format!("`{name}`"))
            .collect();
        machine.tables.bounds.push(format!(
            "the events the child `{}` takes that nothing gives it ({})",
            children::invoke_path(&children, child),
            named.join(", ")
        ));
    }

    let properties = &documents.properties.model;
    let mut problems = Vec::new();
    // docs/adr/0115, D15: where the environment waits for the machine to
    // settle no count of arrivals is named, and everywhere else one is.
    match (properties.arrives_settled, exploration.most) {
        (true, Some(most)) => problems.push(format!(
            "names the most events that come from outside ({most}), and {} assume \
             {ARRIVAL_SETTLED}: the environment waits for the machine to settle, so an \
             exploration of them names no count of arrivals",
            documents.properties.path.display()
        )),
        (false, None) if !exploration.outside.is_empty() => problems.push(format!(
            "names no most of the events that come from outside, and {} do not assume \
             {ARRIVAL_SETTLED}: events then come at any moment, up to the most an exploration \
             names",
            documents.properties.path.display()
        )),
        _ => {}
    }
    problems.extend(children::misgiven(
        &machine_label,
        &documents.children,
        &children,
        &exploration.children,
        properties.arrives_settled,
    ));
    for event in &exploration.outside {
        if !takes(&documents.machine.model, event) {
            problems.push(format!(
                "the event `{event}` is taken by no transition of {machine_label}, so it is no \
                 event of its alphabet"
            ));
        }
        if !printable(event) {
            problems.push(format!(
                "the event `{event}` holds a character a TLA+ string cannot"
            ));
        }
    }
    // docs/adr/0172, D3: a send with a delay comes due against the instant
    // the machine reads, by a clock of the module.
    let clock = match Clock::of(&machine.tables) {
        Ok(clock) => clock,
        Err(problem) => {
            problems.push(problem);
            None
        }
    };
    if !problems.is_empty() {
        return Err(FormalError::Declaration {
            manifest: documents.exploration.path.display().to_string(),
            problems,
        });
    }

    let mut observers: Vec<(String, Facts)> = Vec::new();
    let mut observer_text = String::new();
    for (at, observer) in documents.observers.iter().enumerate() {
        let number = at + 1;
        let prefix = format!("Obs{number}");
        match document_model::observer_tables(
            &observer.document.model,
            &prefix,
            &facts.events,
            machine.tables.carriage,
        ) {
            Ok(tables) => {
                writer.integers |= tables.integers;
                writer.member_reads.extend(tables.json_reads);
                observer_text.push_str(&format!(
                    "\\* The observer `{}` ({}), its tables and its machine.\n",
                    observer.id,
                    observer.document.path.display()
                ));
                observer_text.push_str(&tables.text);
                observer_text.push_str(&observer_machine(number, &prefix));
                observers.push((observer.id.clone(), tables.facts));
            }
            Err(refusals) => {
                for refusal in refusals {
                    writer.refusals.push(format!(
                        "the observer `{}` ({}): {refusal}",
                        observer.id,
                        observer.document.path.display()
                    ));
                }
                observers.push((observer.id.clone(), empty_facts()));
            }
        }
    }

    let readable = readable_data(&documents.machine.model);
    // docs/adr/0214, D12: the counts of what crossed the interface the
    // conditions read, numbered as they are first read.
    let counted = RefCell::new(Counted::default());
    // docs/adr/0214, the amendment of 2026-12-14: the calls of the host the
    // conditions read, and those a product's conditions read of the machine,
    // which the module gathers over each macrostep.
    let called: RefCell<BTreeSet<String>> = RefCell::new(
        member
            .called
            .iter()
            .filter(|operation| machine.tables.calls.contains(*operation))
            .cloned()
            .collect(),
    );
    let world = World {
        facts: &facts,
        readable: &readable,
        observers: &observers,
        sends: &machine.tables.sends,
        payloads: &machine.tables.payloads,
        calls: &machine.tables.calls,
        call_arguments: &machine.tables.call_arguments,
        called: Some(&called),
        carriage: machine.tables.carriage,
        named: documents.deployed_as.as_deref(),
        counted: Some(&counted),
        sent_counts: SENT_SO_FAR,
    };
    let at_send = World {
        sent_counts: SENT_AT,
        ..world
    };

    let mut assumed = Vec::new();
    let mut recurring = Vec::new();
    let mut contract = Contract::default();
    for assumption in &properties.assumptions {
        let place = format!("`{}` (<sce:{}>)", assumption.req, assumption.form.element());
        match reads_counts(&assumption.form, properties.arrives_settled, true) {
            Ok(Reads::Nothing) => {}
            Ok(_) => {
                contract.assumed_counts.insert(assumption.req.clone());
            }
            Err(why) => {
                writer.refusals.push(format!("{place}: {why}"));
                continue;
            }
        }
        match &assumption.form {
            PropertyForm::Always { cond } => {
                if let Some(text) = writer.arrival(&world, &place, cond) {
                    contract
                        .assumed
                        .push((assumption.req.clone(), text.clone()));
                    assumed.push(text);
                }
            }
            PropertyForm::Recurs { cond, unless: None } => {
                if let Some(text) = writer.arrival(&world, &place, cond) {
                    contract
                        .recurring
                        .push((assumption.req.clone(), text.clone()));
                    recurring.push(text);
                }
            }
            PropertyForm::Recurs {
                unless: Some(_), ..
            } => writer.refusals.push(format!(
                "{place}: an assumption that an event keeps coming unless another condition \
                 holds, which has no translation: an assumption of the environment is a \
                 condition each event that comes meets (<sce:always>) or an event that keeps \
                 coming (<sce:recurs> with no unless)"
            )),
            PropertyForm::Step { .. }
            | PropertyForm::LeadsTo { .. }
            | PropertyForm::Possible { .. } => writer.refusals.push(format!(
                "{place}: an assumption in this form, which has no translation: an assumption \
                 of the environment is a condition each event that comes meets (<sce:always>) \
                 or an event that keeps coming (<sce:recurs>)"
            )),
        }
    }

    // docs/adr/0156, D17: a `sce-static` document's step is withheld where
    // what it would compute leaves TLC's integers (`CutHere`).
    let cuts = machine.tables.typed.is_some()
        || children
            .iter()
            .any(|child| child.model.tables.typed.is_some());
    // docs/adr/0115, D15: a bound is not an assumption, and a behaviour
    // that ends at a bound is neither proof nor violation of a progress
    // property. A progress guarantee is written so that such a behaviour
    // cannot break it (`BoundReached`), whatever the assumptions say, and
    // one that holds so holds within the bound, which the run of
    // `WithinMost` names; a lasso in which no bound refuses a step still
    // breaks it. With no event from outside no bound cuts anything. A
    // behaviour that ends where a step is withheld, since what it would
    // compute leaves TLC's integers, judges nothing either
    // (docs/adr/0156, D17).
    let bounded = exploration.most.is_some_and(|most| most > 0) || cuts || !children.is_empty();
    let mut guarantees = Vec::new();
    let mut statements = Statements::default();
    // docs/adr/0214, D16: the counts each guarantee of the order of sends
    // compares, by their numbers.
    let mut order_counts: BTreeSet<usize> = BTreeSet::new();
    for (at, property) in properties.guarantees.iter().enumerate() {
        let operator = format!("Guarantee{}", at + 1);
        let place = format!("`{}` (<sce:{}>)", property.req, property.form.element());
        let order = match reads_counts(&property.form, properties.arrives_settled, false) {
            Ok(Reads::Nothing) => false,
            Ok(Reads::Counts) => {
                contract.kept_counts.insert(property.req.clone());
                false
            }
            Ok(Reads::Order) => true,
            Err(why) => {
                writer.refusals.push(format!("{place}: {why}"));
                continue;
            }
        };
        // docs/adr/0214, D16: a guarantee of the order of sends reads the
        // counts at each send, and is read where none of the counts it
        // compares is held.
        let read = if order { &at_send } else { &world };
        let mut unheld_of = |first: &Expr| {
            let mut compared = Vec::new();
            sent_counts_read(first, &mut compared);
            let numbered = counted.borrow();
            let mut unheld = Vec::new();
            for (destination, event) in &compared {
                if let Some(at) = numbered
                    .sent
                    .iter()
                    .position(|(to, sent)| to == destination && sent == event)
                {
                    order_counts.insert(at + 1);
                    let guard = format!("{SENT_AT}[{}] <= PropMaxOutside", at + 1);
                    if !unheld.contains(&guard) {
                        unheld.push(guard);
                    }
                }
            }
            unheld
        };
        let how = How {
            whose: Whose::Guarantee,
            bounded,
            order: order.then_some(&mut unheld_of as UnheldOf<'_>),
        };
        let Some((guarantee, texts)) =
            writer.stated(read, &mut statements, property, operator, how)
        else {
            continue;
        };
        match &property.form {
            PropertyForm::Always { .. } if order => {
                contract
                    .kept_order
                    .push((property.req.clone(), texts[0].clone()));
            }
            PropertyForm::Always { .. } => {
                contract.kept.push((property.req.clone(), texts[0].clone()));
            }
            PropertyForm::Step { .. } => {
                contract
                    .kept_step
                    .push((property.req.clone(), texts[0].clone()));
            }
            PropertyForm::Recurs { unless, .. } => {
                if unless.is_none() {
                    contract
                        .kept_recurring
                        .push((property.req.clone(), texts[0].clone()));
                }
                contract.kept_progress.push((
                    property.req.clone(),
                    Progress::Recurs {
                        cond: texts[0].clone(),
                        unless: texts.get(1).cloned(),
                    },
                ));
            }
            PropertyForm::LeadsTo { .. } => {
                contract.kept_progress.push((
                    property.req.clone(),
                    Progress::LeadsTo {
                        from: texts[0].clone(),
                        to: texts[1].clone(),
                    },
                ));
            }
            _ => {}
        }
        guarantees.push(guarantee);
    }
    // docs/adr/0115, D16: each invariant of the machine's own state, stated
    // as an <sce:always> is and judged as one, apart from the guarantees and
    // no part of what composition reads (`contract`).
    let mut invariants = Vec::new();
    for (at, invariant) in properties.invariants.iter().enumerate() {
        let always = Property {
            req: invariant.id.clone(),
            form: PropertyForm::Always {
                cond: invariant.cond.clone(),
            },
            line: invariant.line,
        };
        let how = How {
            whose: Whose::Invariant,
            bounded,
            order: None,
        };
        let operator = format!("Invariant{}", at + 1);
        if let Some((written, _)) = writer.stated(&world, &mut statements, &always, operator, how) {
            invariants.push(written);
        }
    }

    // docs/adr/0151, D7 and D10: a statement of two runs is an invariant of
    // the self-composition of the machine's model, judged on it alone.
    let mut self_composed = None;
    if !properties.noninterference.is_empty() {
        let document = documents.machine.path.display().to_string();
        match super::self_composed::write(&machine, &document) {
            Ok(written) => self_composed = Some(written),
            Err(FormalError::NoTranslation { refusals, .. }) => {
                writer.refusals.extend(refusals.into_iter().map(|refusal| {
                    format!("<sce:noninterference>: the self-composed model: {refusal}")
                }));
            }
            Err(other) => return Err(other),
        }
    }
    for statement in &properties.noninterference {
        let operator = match &statement.view {
            None => super::self_composed::MACHINE_INVARIANT.to_string(),
            Some(alias) => match documents.machine.model.views.iter().find(|held| {
                held.view == *alias && machine.tables.views.iter().any(|(id, _)| *id == held.id)
            }) {
                Some(held) => super::self_composed::view_invariant(&held.id),
                None => {
                    writer.refused.push(format!(
                        "`{}` (<sce:noninterference view=\"{alias}\">): the machine holds no \
                         view with a viewer under the alias `{alias}`, so the statement is of \
                         nothing the self-composition writes (docs/adr/0151, D7)",
                        statement.req
                    ));
                    continue;
                }
            },
        };
        guarantees.push(Guarantee {
            req: statement.req.clone(),
            form: NONINTERFERENCE_FORM,
            judged: Judged::Noninterference,
            operator,
            strengthened: Vec::new(),
            witness: None,
            from: None,
            escape: None,
        });
    }

    // docs/adr/0156, D6: the refinement, refused by name where it is not
    // declared as its promise is, before anything is refused for having no
    // translation.
    let module = format!("{}Properties", machine.module);
    let possible = format!("{module}Possible");
    let flat = machine.flat_module();
    let assumptions = machine.assumptions_module();
    let taken: Vec<&str> = document_model::TAKEN_MODULE_NAMES
        .into_iter()
        .chain([
            machine.module.as_str(),
            flat.as_str(),
            assumptions.as_str(),
            module.as_str(),
            possible.as_str(),
        ])
        .collect();
    let arrivals_counted = !properties.arrives_settled
        && (exploration.most.is_some_and(|most| most > 0) || !exploration.children.is_empty());
    let mut undeclared = Vec::new();
    let refined = properties.refinement.as_ref().and_then(|declared| {
        refinement::write(
            declared,
            documents,
            &world,
            &mut writer,
            &taken,
            &mut undeclared,
            arrivals_counted,
        )
    });
    if !undeclared.is_empty() {
        return Err(FormalError::Declaration {
            manifest: documents.properties.path.display().to_string(),
            problems: undeclared,
        });
    }
    if let Some(written) = &refined {
        guarantees.push(written.guarantee.clone());
    }

    if !writer.refusals.is_empty() {
        return Err(FormalError::NoTranslation {
            document: documents.properties.path.display().to_string(),
            refusals: writer.refusals,
        });
    }
    if !writer.refused.is_empty() {
        return Err(FormalError::PropertyRefused {
            document: documents.properties.path.display().to_string(),
            refusals: writer.refused,
        });
    }

    // docs/adr/0115, D15: the delayed sends waiting and the external queue,
    // each bounded by the capacity the document declares, or by the search's
    // where it declares none. The external queue's is the deployment's where
    // the machine is read as placed by one that gives it.
    let capacities = if properties.arrives_settled {
        let declared = &documents.machine.model;
        vec![
            Capacity::of(Queue::Delayed, declared.scheduler_capacity, false),
            Capacity::of(
                Queue::External,
                declared.event_queue_capacity,
                declared.event_queue_capacity_deployed,
            ),
        ]
    } else {
        Vec::new()
    };
    let properties_label = documents.properties.path.display().to_string();
    contract.counted = counted.borrow().clone();
    let calls_gathered = called.borrow().clone();
    let counts = if contract.counted.is_empty() {
        String::new()
    } else {
        counts_text(&contract.counted, &machine.tables.sends, &order_counts)
    };
    let (text, stated_at) = module_text(&ModuleParts {
        module: &module,
        machine: &machine.module,
        properties: &properties_label,
        integers: writer.integers,
        observers: &observer_text,
        count: observers.len(),
        outside: &exploration.outside,
        outside_data: &machine.tables.outside,
        most: exploration.most.unwrap_or(0),
        settled: properties.arrives_settled,
        capacities: &capacities,
        assumed: &assumed,
        recurring: &recurring,
        statements: &statements.text,
        refinement: refined.as_ref(),
        met,
        cuts,
        sends: !machine.tables.sends.is_empty(),
        calls: &calls_gathered,
        delays: machine.tables.delays,
        clock,
        children: &children,
        counts: &counts,
        orders: !order_counts.is_empty(),
        previous: member.previous
            || properties
                .guarantees
                .iter()
                .any(|property| matches!(property.form, PropertyForm::Step { .. })),
    });
    // docs/adr/0151, step 4 of its order: the environment of the
    // self-composition, the properties' events from outside and the viewers.
    let composed = self_composed.map(|written| {
        let environment = format!("{module}Composed");
        let text = composed_environment(&ComposedEnvironment {
            module: &environment,
            composed: &written.module,
            properties: &properties_label,
            outside: &outside_values(&exploration.outside, &machine.tables.outside),
            most: (!properties.arrives_settled).then_some(exploration.most.unwrap_or(0)),
            viewers: &Kept::of(&exploration.payloads, &machine.tables),
        });
        Composed {
            module: written,
            environment,
            text,
        }
    });
    let mut member_reads = writer.member_reads;
    for tables in
        std::iter::once(&machine.tables).chain(children.iter().map(|child| &child.model.tables))
    {
        member_reads.extend(tables.json_reads.iter().cloned());
    }
    Ok(PropertiesModule {
        member_reads,
        machine,
        composed,
        module,
        definitions: statements.placed(stated_at),
        text,
        guarantees,
        invariants,
        // The element states no `sce:req`, and is named as it is written.
        assumptions: properties
            .arrives_settled
            .then(|| ARRIVAL_SETTLED.to_string())
            .into_iter()
            .chain(
                properties
                    .assumptions
                    .iter()
                    .map(|assumption| assumption.req.clone()),
            )
            .collect(),
        most: exploration.most.unwrap_or(0),
        arrives_settled: properties.arrives_settled,
        capacities,
        rows: facts
            .rows
            .iter()
            .map(|row| {
                row.as_ref().map(|(source, index)| Fired {
                    source: source.clone(),
                    index: *index,
                })
            })
            .collect(),
        refinement: refined.map(|written| written.refinement),
        facts,
        readable,
        contract,
        children,
    })
}

/// The events `machine` takes that the exploration gives none of
/// (docs/adr/0214, D3), each as the descriptor of a transition names it and
/// `*` for one that takes every event, in order of name: a descriptor none of
/// the events `given` matches. The events the platform raises, under `error`
/// and `done`, are the machine's own doing and are not among them.
fn ungiven_events(machine: &SCXMLModel, given: &[String]) -> Vec<String> {
    let mut ungiven = BTreeSet::new();
    for transition in machine
        .states
        .values()
        .flat_map(|state| state.transitions.iter())
    {
        for descriptor in crate::event_descriptor::descriptors(&transition.event) {
            if given.iter().any(|event| descriptor.matches(event)) {
                continue;
            }
            let name = descriptor.prefix().unwrap_or("*");
            if !matches!(name.split('.').next(), Some("error" | "done")) {
                ungiven.insert(name.to_string());
            }
        }
    }
    ungiven.into_iter().collect()
}

/// Whether a transition of `machine` takes the event `event`.
fn takes(machine: &SCXMLModel, event: &str) -> bool {
    machine.states.values().any(|state| {
        state
            .transitions
            .iter()
            .any(|transition| crate::event_descriptor::attribute_matches(&transition.event, event))
    })
}

/// Facts of an observer that has no tables: its own refusals name why, and
/// the module is not written.
fn empty_facts() -> Facts {
    Facts {
        states: Vec::new(),
        data: Vec::new(),
        enums: BTreeMap::new(),
        rows: Vec::new(),
        events: Vec::new(),
        passing: BTreeSet::new(),
    }
}

/// Whether `text` is printable ASCII, which a TLA+ string holds as written.
fn printable(text: &str) -> bool {
    text.chars().all(|c| (' '..='~').contains(&c))
}

/// The observer numbered `number`, whose tables are named `prefix`: the
/// semantics instantiated over them, its start, and the event of an
/// observation taken to completion. An observer's macrostep is one step of
/// the module, so each is a function of its machine record, as Appendix D's
/// procedures are: it starts as Appendix D starts (`StartFrom`), and takes
/// the steps of a macrostep (`NextInMacrostep`) until the macrostep is done.
fn observer_machine(number: usize, prefix: &str) -> String {
    let instance = format!("Observer{number}");
    let mut text = format!("{instance} == INSTANCE {SEMANTICS} WITH\n");
    let mut substitutions: Vec<String> = vec!["Root <- Root".to_string()];
    substitutions.extend(table_substitutions(prefix));
    substitutions.push("Outside <- {}".to_string());
    substitutions.push("MaxOutside <- 0".to_string());
    substitutions.push("ArriveSettled <- FALSE".to_string());
    for part in PARTS {
        substitutions.push(format!("{part} <- TRUE"));
    }
    push_substitutions(&mut text, &substitutions);
    text.push('\n');
    text.push_str(&format!(
        "RECURSIVE {prefix}Settle(_)\n\
         {prefix}Settle(m) ==\n    \
         IF m.phase # \"loop\" \\/ {instance}!MacrostepDone(m) THEN m\n    \
         ELSE {prefix}Settle({instance}!NextInMacrostep(m).m)\n\n\
         {prefix}Start == {prefix}Settle({instance}!StartFrom({instance}!Unstarted).m)\n\n\
         {prefix}Take(m, e) ==\n    \
         IF e = {DOCUMENT_PREFIX}NoEvent \\/ m.phase # \"loop\" THEN m\n    \
         ELSE {prefix}Settle({instance}!TakeEvent([m EXCEPT !.event = e]).m)\n\n"
    ));
    text
}

/// An output of the machine's steps that an observation holds of the
/// macrostep it ends (docs/adr/0214, D4, and the amendment of 2026-12-14): the
/// history variable that gathers it over the macrostep, the field of the
/// observation that holds it, and the operator of what one step tells of it.
/// A send out of the session and a call of the host are gathered by the one
/// mechanism: a set the steps of a macrostep add to, which the observation at
/// its end takes, the next macrostep starting it again from empty.
#[derive(Debug, Clone, Copy)]
struct Gathered {
    variable: &'static str,
    field: &'static str,
    step: &'static str,
}

/// The sends out of the session, which `sent()` reads (docs/adr/0214, D4).
const GATHERED_SENDS: Gathered = Gathered {
    variable: "sending",
    field: "sent",
    step: "StepSends",
};

/// The calls of the host a condition reads, which `called()` reads
/// (docs/adr/0214, the amendment of 2026-12-14).
const GATHERED_CALLS: Gathered = Gathered {
    variable: "calling",
    field: "called",
    step: "StepCalls",
};

/// What [`module_text`] writes.
struct ModuleParts<'a> {
    module: &'a str,
    machine: &'a str,
    properties: &'a str,
    integers: bool,
    observers: &'a str,
    count: usize,
    outside: &'a [String],
    /// The values of each event from outside that carries data, by its
    /// name, which come in place of the event of its name alone.
    outside_data: &'a BTreeMap<String, Vec<String>>,
    most: u32,
    /// Whether the environment waits for the machine to settle
    /// (`<sce:arrival when="settled"/>`).
    settled: bool,
    /// The capacities that bound the search where it does.
    capacities: &'a [Capacity],
    assumed: &'a [String],
    recurring: &'a [String],
    statements: &'a str,
    /// The refinement the properties declare, written (docs/adr/0156, D6).
    refinement: Option<&'a refinement::Written>,
    /// The kinds of goal the steps are kept by, where paths are chosen
    /// (docs/adr/0156, D16); none where the properties are judged.
    met: &'a [Met],
    /// Whether a step of the machine can be withheld because what it would
    /// compute leaves TLC's integers ([`PropertiesModule::cuts`]).
    cuts: bool,
    /// Whether the machine makes a send out of its session, so that an
    /// observation holds those its macrostep told (docs/adr/0214, D4).
    sends: bool,
    /// The operations of the host whose calls a condition reads, so that an
    /// observation holds those its macrostep told (docs/adr/0214, the
    /// amendment of 2026-12-14); empty where none reads one.
    calls: &'a BTreeSet<String>,
    /// Whether the machine makes a send with a delay, so that a send can be
    /// pending and is owed its coming due ([`time_goes_on`]).
    delays: bool,
    /// The clock the machine's delayed sends come due against, where it
    /// reads the turn's instant and makes one (docs/adr/0172, D3).
    clock: Option<Clock>,
    /// The children the machine's model composes (docs/adr/0214, the
    /// amendment of 2026-12-09, S20).
    children: &'a [ChildModel],
    /// The counts of what crossed the interface a condition reads, as
    /// [`counts_text`] writes them; empty where none reads one
    /// (docs/adr/0214, D12).
    counts: &'a str,
    /// Whether a guarantee of the order of sends is read at each send, so
    /// that the counts as the step last taken began are kept too
    /// (`sentBefore`, docs/adr/0214, D16).
    orders: bool,
    /// Whether a guarantee reads the observation before the last: an
    /// `<sce:step>`, the one form whose condition may read it, by
    /// `previous()` or by saying nothing until it is made. Only then is the
    /// history variable `before` written, which holds it: a history
    /// variable no property reads changes no verdict, and keeps apart
    /// states that differ only in what it remembers (docs/adr/0115, D15,
    /// "What a search keeps").
    previous: bool,
}

/// The one clock of a machine that reads the turn's instant and makes a send
/// with a delay (docs/adr/0172, D3): the delay is measured from the instant
/// of the turn that makes the send, and the send comes due in a turn whose
/// instant is not below that instant and the delay. The module holds, by the
/// mark of each send pending, the instant it may come due from (`dueAt`),
/// and lets the environment give none before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Clock {
    /// The last moment the exploration names for the instant: where time
    /// ends in the model.
    last: i128,
}

/// The last moment a clock reads a delay up to: Values.tla's `MillisUpTo`
/// forms ten times one more than its cap and nine, which TLC's integers
/// (at most 2^31 - 1) hold up to here. A delay past the last moment comes
/// due at none the exploration names, however far past, so the last moment
/// is all the cap a clock needs.
const MOST_LAST_MOMENT: i128 = 214_748_362;

impl Clock {
    /// The clock of the machine whose model holds `tables`: none where it
    /// holds no instant or makes no send with a delay, and the problem of the
    /// exploration where its last moment is one no delay is read up to.
    fn of(tables: &document_model::ModelTables) -> Result<Option<Self>, String> {
        match tables.last_moment.filter(|_| tables.delays) {
            Some(last) if last > MOST_LAST_MOMENT => Err(format!(
                "names the moment {last} for `{}`, and the machine makes a send with a delay, \
                 which comes due against the instant (docs/adr/0172, D3): the model reads a \
                 delay up to its last moment, within TLC's integers at most {MOST_LAST_MOMENT}",
                crate::forge::expr::TURN_INSTANT
            )),
            last => Ok(last.map(|last| Self { last })),
        }
    }

    /// The definitions of the clock, which read what every flat module
    /// defines and the field the model holds the instant under.
    fn text(self) -> String {
        let instant = super::static_terms::INSTANT_DATA;
        format!(
            "\\* One clock (docs/adr/0172, D3): a send's delay is measured from the instant\n\
             \\* of the turn that makes it, and the send comes due in a turn whose instant\n\
             \\* is not below that instant and its delay, in whole milliseconds as the\n\
             \\* instant counts them. dueAt holds, by the mark of each send pending\n\
             \\* (Effects.tla's FreeMark), the instant it may come due from: a history\n\
             \\* variable, which takes every step of the machine and refuses the\n\
             \\* environment only a send before its time. A host may be late, so a send\n\
             \\* that is due may come at any later moment the exploration names.\n\n\
             \\* The last moment the exploration names: where time ends in the model.\n\
             LastMoment == {last}\n\n\
             \\* No send pending.\n\
             NoneDue == [p_n \\in {{}} |-> 0]\n\n\
             \\* The instant a send of the delay p_t, made in a turn of the instant p_now,\n\
             \\* may come due from: one past LastMoment where no moment named reaches it.\n\
             DueFrom(p_now, p_t) ==\n    \
             LET p_wait == MillisUpTo(p_t, LastMoment)\n    \
             IN  IF p_now + p_wait > LastMoment THEN LastMoment + 1 ELSE p_now + p_wait\n\n\
             \\* The instants the sends pending after the step of result p_r may come due\n\
             \\* from: a send the step found pending keeps its own, a mark held in two\n\
             \\* states one step apart being the same send's, and one it made is measured\n\
             \\* from the instant of the turn the step is taken in.\n\
             DueAfter(p_r) ==\n    \
             [p_n \\in PendingMarks(DelayedSeq(p_r.m.delayed)) |->\n        \
             IF p_n \\in DOMAIN dueAt THEN dueAt[p_n]\n        \
             ELSE DueFrom(datamodel.{instant}, MadeDelay(p_r.m.made, p_n))]\n\n\
             \\* The send at the place i comes due on the clock: in a turn whose instant\n\
             \\* has reached its own, and its mark is held no longer.\n\
             DueOnClock(i) ==\n    \
             LET p_n == DelayedAt(delayed, i).mark\n    \
             IN  /\\ datamodel'.{instant} >= dueAt[p_n]\n        \
             /\\ dueAt' = [p_k \\in DOMAIN dueAt \\ {{p_n}} |-> dueAt[p_k]]\n\n\
             \\* Time has ended for a send: no moment the exploration names reaches the\n\
             \\* instant it may come due from, so it waits for ever. A bound of the\n\
             \\* search, and never a machine that stops time (docs/adr/0172, D6).\n\
             TimeEnded == \\E p_n \\in DOMAIN dueAt : dueAt[p_n] > LastMoment\n\n",
            last = self.last,
        )
    }
}

/// A kind of goal a path of the machine is chosen to meet (docs/adr/0156,
/// D16), each kept by a field of the properties module's history variable
/// `met`: what the steps since the machine was last quiet met of it. A kind
/// added here is a field more, and changes nothing of the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Met {
    /// The rows of the transition table a step takes, by their numbers from 1
    /// ([`PropertiesModule::rows`]).
    Rows,
}

impl Met {
    /// The field of `met` that keeps it.
    pub fn field(self) -> &'static str {
        match self {
            Met::Rows => "rows",
        }
    }

    /// What one step of the interpreter meets of it: a set, over the
    /// variables after the step.
    fn of_step(self) -> &'static str {
        match self {
            Met::Rows => "{told'.fired[i] : i \\in 1..Len(told'.fired)}",
        }
    }
}

/// The name of the predicate of the properties module that holds where the
/// machine is quiet, written where paths are chosen (docs/adr/0156, D16): it
/// has settled, or its session has ended. A lane's run of a path's inputs
/// ends there, since each lane's harness runs the machine to rest after the
/// last input.
pub const QUIET: &str = "Quiet";

/// A record of TLA+ with one field per kind of goal in `met`, each `value`.
fn met_record(met: &[Met], value: impl Fn(Met) -> String) -> String {
    let fields: Vec<String> = met
        .iter()
        .map(|kind| format!("{} |-> {}", kind.field(), value(*kind)))
        .collect();
    format!("[{}]", fields.join(", "))
}

/// The definitions that keep what the steps meet, where paths are chosen
/// (docs/adr/0156, D16), and the conjunct of the initial predicate that
/// starts `met` with nothing met: both empty where `met` names no kind of
/// goal, so the module the properties judge reads is unchanged.
fn meeting_text(met: &[Met]) -> (String, String) {
    if met.is_empty() {
        return (String::new(), String::new());
    }
    let step = met_record(met, |kind| kind.of_step().to_string());
    let since = met_record(met, |kind| {
        format!("met.{0} \\cup StepMeets.{0}", kind.field())
    });
    let nothing = met_record(met, |_| "{}".to_string());
    let definitions = format!(
        "\\* The machine is quiet: it has settled, or its session has ended. A\n\
         \\* lane's run of the same inputs ends there (docs/adr/0156, D16).\n\
         {QUIET} == Settled \\/ phase = \"end\"\n\n\
         \\* What one step of the interpreter meets of each kind of goal.\n\
         StepMeets == {step}\n\n\
         \\* The step of the history variable met, which holds what the steps since\n\
         \\* the machine was last quiet met: it takes every step and refuses none.\n\
         Meet == met' = IF {QUIET} THEN StepMeets ELSE {since}\n\n"
    );
    (definitions, format!("\n    /\\ met = {nothing}"))
}

/// The events the environment gives, each as a value of the module's events:
/// of each event named in `outside`, the values `data` holds for one that
/// carries data, by its name, and else the event of its name alone.
fn outside_values(outside: &[String], data: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    outside
        .iter()
        .flat_map(|name| {
            data.get(name)
                .cloned()
                .unwrap_or_else(|| vec![event_value(name)])
        })
        .collect()
}

/// What the module of the environment of a self-composition is written from.
struct ComposedEnvironment<'a> {
    module: &'a str,
    composed: &'a str,
    properties: &'a str,
    outside: &'a [String],
    /// The most events that come from outside, where they are counted.
    most: Option<u32>,
    viewers: &'a Kept,
}

/// The module that extends the self-composed module with the environment of
/// the properties (docs/adr/0151, step 4 of its order): the events that may
/// come from outside, the most that come where they are counted, and the
/// viewers kept.
fn composed_environment(parts: &ComposedEnvironment<'_>) -> String {
    let viewers: Vec<String> = parts.viewers.numbers.iter().map(i128::to_string).collect();
    let texts = parts
        .viewers
        .texts
        .as_ref()
        .map(|texts| {
            let points: Vec<String> = texts.iter().map(|t| static_terms::code_points(t)).collect();
            format!(
                "\\* The texts a viewer may be named by, every text the machine may hold: a\n\
                 \\* viewer whose number tells no place here is named by one it never meets.\n\
                 {PROP_VIEWER_TEXTS} == << {} >>\n",
                points.join(", ")
            )
        })
        .unwrap_or_default();
    let most = parts
        .most
        .map(|most| format!("PropMaxOutside == {most}\n"))
        .unwrap_or_default();
    format!(
        "---- MODULE {module} ----\n\
         \\* The environment of the properties {properties} around the self-composition\n\
         \\* of the machine (docs/adr/0151, D7 and D10), written by `sce-codegen formal\n\
         \\* properties` for its runs: the events that may come from outside, and the\n\
         \\* viewers kept, every integer the exploration names in the data of an event\n\
         \\* or the machine writes as a literal, and one named in neither.\n\
         EXTENDS {composed}\n\n\
         PropOutside == {{{outside}}}\n\
         {most}\
         {texts}\
         {PROP_VIEWERS} == {{{viewers}}}\n\
         ====\n",
        module = parts.module,
        properties = parts.properties,
        composed = parts.composed,
        outside = parts.outside.join(", "),
        viewers = viewers.join(", "),
    )
}

/// The viewers a self-composition keeps (docs/adr/0151, step 4 of its order), as
/// [`super::view_model::Numbered`] numbers them. An identity enters the machine
/// through the data its events carry or through a literal it writes, so those
/// kept are every integer, or every text, named in either, and one named in
/// neither, which stands for every identity the machine never meets: a run
/// compares identities for equality alone, so one it never meets reads as any
/// other it never meets. Each is kept once for each kind of a view whose viewer
/// is a principal of several. An identity the machine computes of others, by a
/// sum or by a join of texts, is kept only where it is one of these.
#[derive(Debug, PartialEq, Eq)]
struct Kept {
    /// The number of each viewer, in ascending order.
    numbers: BTreeSet<i128>,
    /// The texts a viewer is named by, in the order of their places; `None` where
    /// no view names one by a text.
    texts: Option<Vec<String>>,
}

impl Kept {
    fn of(
        payloads: &[crate::forge::model::ExploredValues],
        tables: &document_model::ModelTables,
    ) -> Self {
        let mut integers = tables.literals.clone();
        for explored in payloads {
            for written in &explored.values {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(written) {
                    integers_of(&value, &mut integers);
                }
            }
        }
        if let Some(unnamed) = (0..).find(|identity| !integers.contains(identity)) {
            integers.insert(unnamed);
        }
        let mut forms: BTreeSet<super::view_model::Numbered> = tables
            .views
            .iter()
            .filter_map(|(_, view)| view.numbered)
            .collect();
        if forms.is_empty() {
            // A view that asks no relation of its viewer reads alike for each.
            forms.insert(super::view_model::Numbered {
                kinds: 1,
                texts: false,
            });
        }
        let texts = forms
            .iter()
            .any(|form| form.texts)
            .then(|| tables.texts.iter().cloned().collect::<Vec<String>>());
        let mut numbers = BTreeSet::new();
        for form in forms {
            let identities: Vec<i128> = match &texts {
                // The places from 1, and 0, which is no place.
                Some(texts) if form.texts => (0..).take(texts.len() + 1).collect(),
                Some(_) | None => integers.iter().copied().collect(),
            };
            for kind in (0i128..).take(form.kinds) {
                numbers.extend(
                    identities
                        .iter()
                        .map(|identity| identity * form.kinds as i128 + kind),
                );
            }
        }
        Self { numbers, texts }
    }
}

/// Each integer of `value`, at any depth of it, added to `into`.
fn integers_of(value: &serde_json::Value, into: &mut BTreeSet<i128>) {
    match value {
        serde_json::Value::Number(number) => into.extend(
            number
                .as_i64()
                .map(i128::from)
                .or_else(|| number.as_u64().map(i128::from)),
        ),
        serde_json::Value::Array(items) => {
            for item in items {
                integers_of(item, into);
            }
        }
        serde_json::Value::Object(fields) => {
            for field in fields.values() {
                integers_of(field, into);
            }
        }
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::String(_) => {}
    }
}

/// What the properties module owes the machine's delayed sends: `TimeGoesOn`,
/// which its live specification conjoins, and a product's for each member
/// (docs/adr/0115, the amendments of 2026-12-11 and 2026-12-14). Where the
/// machine makes a send with a delay, each send pending comes due, the
/// environment strongly fair to the first send pending of each kind
/// ([`Pending`]): as many conjuncts at every capacity, each a `[]<>` and
/// a `<>[]`, by which TLC's disjunctive normal form doubles, so the normal
/// form does not grow with the capacity. Where the machine reads the turn's
/// instant (`clock`), its sends are of the kinds the clock tells apart too
/// ([`Pending::by_queue_and_clock`]). Where it makes none, no send is ever
/// pending and nothing is owed, so the obligation is `TRUE`.
fn time_goes_on(delays: bool, clock: Option<Clock>) -> String {
    if !delays {
        return "\\* Time goes on: the machine makes no send with a delay, so no send is ever\n\
                \\* pending and none is owed its coming due (docs/adr/0115, the amendment of\n\
                \\* 2026-12-14).\n\
                TimeGoesOn == TRUE\n\n"
            .to_string();
    }
    let pending = Pending {
        prefix: "P",
        suffix: "",
        module: "",
        variable: "delayed",
        places: super::document_flat::DELAYED_CAPACITY,
        due: "PDue",
    };
    let kinds = if clock.is_some() {
        pending.by_queue_and_clock(static_terms::INSTANT_DATA)
    } else {
        pending.by_queue()
    };
    let (mut text, owed) = pending.written(&kinds);
    text.push_str(&format!(
        "\\* Time goes on: the environment is strongly fair to the first send pending\n\
         \\* of each kind, whose sends are ready to come due in the same states, or\n\
         \\* the first's in more: the first of a kind changes again and again, or from\n\
         \\* some point it can never come due. A send held for ever and ready again\n\
         \\* and again has, from some point, one first of its kind held for ever and\n\
         \\* ready wherever it is, which comes due; so each send comes due as strong\n\
         \\* fairness to each by its mark would make it, and a send a step cancels\n\
         \\* and makes again is a new one, owed nothing of the one before\n\
         \\* (docs/adr/0156, D17; docs/adr/0115, the amendments of 2026-12-11 and\n\
         \\* 2026-12-14). One conjunct by kind and none by send, so the disjunctive\n\
         \\* normal form TLC takes of a temporal property judged under it is as\n\
         \\* large at every capacity.\n\
         TimeGoesOn ==\n{}\n\n",
        owed.iter()
            .map(|conjunct| format!("    /\\ {conjunct}"))
            .collect::<Vec<_>>()
            .join("\n")
    ));
    text
}

/// The sends pending of one session, as the fairness of their coming due
/// reads them (docs/adr/0115, the amendment of 2026-12-14): the machine's,
/// or a copy's of a child it composes.
///
/// A step makes a send at the end of those pending, under the least mark
/// free of the sends pending as it began and as it runs (Effects.tla's
/// `Timed` and `FreeMark`), and a send that comes due or is cancelled
/// leaves the rest in their order: so the first send pending of a kind is
/// the oldest of that kind, and a mark held in two states in a row is one
/// send's. Strong fairness to the first of each kind, among kinds whose
/// sends are ready to come due in the same states, is strong fairness to
/// each send: of the sends of a kind held for ever, the oldest is from some
/// point the first of its kind for ever, since no send made later is older.
pub(super) struct Pending<'a> {
    /// What the name of each operator written of them begins with and ends
    /// with: `P` and nothing for the machine's, `PChild` and the copy's
    /// number for a child's.
    pub(super) prefix: &'a str,
    pub(super) suffix: &'a str,
    /// The module that defines `DelayedAt`: none for the machine's, the
    /// copy's instance (`C1!`) for a child's.
    pub(super) module: &'a str,
    /// The variable that holds them, and the places it has.
    pub(super) variable: &'a str,
    pub(super) places: &'a str,
    /// The action of the send at a place coming due.
    pub(super) due: &'a str,
}

/// A kind of send pending: what names it, what its sends are, and the
/// predicate a send pending at the place `fp_i` is of it by.
pub(super) struct Kind {
    name: &'static str,
    what: &'static str,
    holds: String,
}

impl Pending<'_> {
    /// The send pending at the place `fp_i`.
    fn send(&self) -> String {
        format!("{}DelayedAt({}, fp_i)", self.module, self.variable)
    }

    /// The kinds of the sends pending of a session with no clock: those to
    /// the internal queue, which come due only between macrosteps once the
    /// calls a macrostep left are made, and the rest (the flat module's
    /// `DueReady`). The sends of each are ready to come due in the same
    /// states, since nothing else of a send pending is read where it may
    /// come due.
    pub(super) fn by_queue(&self) -> Vec<Kind> {
        let send = self.send();
        vec![
            Kind {
                name: "Internal",
                what: "to the internal queue",
                holds: format!("{send}.internal"),
            },
            Kind {
                name: "Other",
                what: "to the external queue or out of the session",
                holds: format!("~{send}.internal"),
            },
        ]
    }

    /// The kinds of the sends pending of a machine whose sends come due
    /// against the turn's instant, held under the field `instant` of its
    /// data, by the clock's `dueAt` (docs/adr/0172, D3): of each queue's,
    /// those whose instant the turn's has reached, which may come due
    /// wherever a send of their queue may, and those a moment the
    /// exploration names reaches and that open a turn, which may come due
    /// wherever a send of their queue may and the machine is settled, since
    /// the turn a send opens may open at any later moment named. The instant
    /// never goes back and a send keeps its own while it is held, so a send
    /// of the first kind is of it for as long as it is held once it is, and
    /// one of the second for as long as it is held; the first of either kind
    /// is ready wherever another of it is.
    pub(super) fn by_queue_and_clock(&self, instant: &str) -> Vec<Kind> {
        let send = self.send();
        let reached = format!("datamodel.{instant} >= dueAt[{send}.mark]");
        let reachable = format!("{send}.out = <<>> /\\ dueAt[{send}.mark] <= LastMoment");
        vec![
            Kind {
                name: "InternalReached",
                what: "to the internal queue whose instant the turn's has reached",
                holds: format!("{send}.internal /\\ {reached}"),
            },
            Kind {
                name: "OtherReached",
                what: "elsewhere whose instant the turn's has reached",
                holds: format!("~{send}.internal /\\ {reached}"),
            },
            Kind {
                name: "InternalReachable",
                what: "to the internal queue whose instant a moment named reaches",
                holds: format!("{send}.internal /\\ {reachable}"),
            },
            Kind {
                name: "OtherReachable",
                what: "to the external queue whose instant a moment named reaches",
                holds: format!("~{send}.internal /\\ {reachable}"),
            },
        ]
    }

    /// The definitions of the first send pending of each of `kinds`, and,
    /// for each, the strong fairness to its coming due: the first changes
    /// again and again, or from some point it can never come due.
    pub(super) fn written(&self, kinds: &[Kind]) -> (String, Vec<String>) {
        let Pending {
            prefix,
            suffix,
            variable,
            places,
            due,
            ..
        } = self;
        let send = self.send();
        let mark_at = format!("{prefix}MarkAt{suffix}");
        let due_at = format!("{prefix}DueAt{suffix}");
        let mut text = format!(
            "\\* The mark of the send pending at the place fp_i, or 0 at none: a mark held\n\
             \\* in two states in a row is one send's (Effects.tla's FreeMark).\n\
             {mark_at}(fp_i) == IF fp_i = 0 THEN 0 ELSE {send}.mark\n\n\
             \\* The send pending at the place fp_i comes due.\n\
             {due_at}(fp_i) == fp_i # 0 /\\ {due}(fp_i)\n\n"
        );
        let mut owed = Vec::with_capacity(kinds.len());
        for kind in kinds {
            let first = format!("{prefix}First{}{suffix}", kind.name);
            text.push_str(&format!(
                "\\* The place of the first send pending {}, the oldest of them,\n\
                 \\* or 0 where none is.\n\
                 {first} ==\n    \
                 LET fp_at == {{fp_i \\in 1..{places} : fp_i <= {variable}.len /\\ {}}}\n    \
                 IN  IF fp_at = {{}} THEN 0 ELSE CHOOSE fp_i \\in fp_at : \\A fp_j \\in fp_at : fp_i <= fp_j\n\n",
                kind.what, kind.holds
            ));
            owed.push(format!(
                "([]<><<{mark_at}({first})' # {mark_at}({first})>>_pvars \\/ \
                 <>[](~ENABLED <<{due_at}({first})>>_pvars))"
            ));
        }
        (text, owed)
    }
}

/// The text of the properties module, with where in it its statements are.
fn module_text(parts: &ModuleParts<'_>) -> (String, usize) {
    let mut text = format!("---- MODULE {} ----\n", parts.module);
    for comment in [
        format!(
            "\\* The properties {} of the machine {} (docs/adr/0115, D15),",
            parts.properties, parts.machine
        ),
        "\\* written by `sce-codegen formal properties`: regenerate it, never edit it.".to_string(),
        "\\* An observation is made at the end of each macrostep: the event it took,".to_string(),
        "\\* the states the machine is in and its data. The observations and the".to_string(),
        "\\* observers are history variables: they take every step the machine takes".to_string(),
        "\\* and refuse none.".to_string(),
    ] {
        text.push_str(&comment);
        text.push('\n');
    }
    if parts.integers {
        text.push_str(&format!("EXTENDS {}, Integers\n\n", parts.machine));
    } else {
        text.push_str(&format!("EXTENDS {}\n\n", parts.machine));
    }
    text.push_str(parts.observers);

    let numbers: Vec<usize> = (1..=parts.count).collect();
    let starts: Vec<String> = numbers.iter().map(|n| format!("Obs{n}Start")).collect();
    let takes: Vec<String> = numbers
        .iter()
        .map(|n| format!("Obs{n}Take(os[{n}], e)"))
        .collect();
    let outside = outside_values(parts.outside, parts.outside_data);
    if parts.settled {
        text.push_str(&format!(
            "\\* The events that may come from outside. The environment waits for the\n\
             \\* machine to settle ({ARRIVAL_SETTLED}), so no count of them is named.\n\
             PropOutside == {{{}}}\n\n",
            outside.join(", ")
        ));
        text.push_str(&capacities_text(parts.capacities));
    } else {
        text.push_str(&format!(
            "\\* The events that may come from outside, and the most that come.\n\
             PropOutside == {{{}}}\n\
             PropMaxOutside == {}\n\n",
            outside.join(", "),
            parts.most
        ));
    }
    // docs/adr/0156, D6: the prophecies of a refinement are variables of
    // their own, which every step of the interpreter chooses and an arrival
    // leaves as they are.
    let prophecies: &[String] = parts
        .refinement
        .map(|written| written.variables.as_slice())
        .unwrap_or_default();
    // docs/adr/0214, D4: where the machine sends out of its session, the
    // history variable `sending` gathers the sends the steps of a macrostep
    // tell, which the observation at its end holds. A set: a condition asks
    // whether a send was told, and a macrostep that does not end and keeps
    // sending still has a finite search. The amendment of 2026-12-14: where a
    // condition reads a call of the host, `calling` gathers the calls the
    // conditions read in the same way.
    let gathered: Vec<Gathered> = [
        parts.sends.then_some(GATHERED_SENDS),
        (!parts.calls.is_empty()).then_some(GATHERED_CALLS),
    ]
    .into_iter()
    .flatten()
    .collect();
    // docs/adr/0115, D15: the observation before the last is held only where
    // a guarantee reads it (`ModuleParts::previous`).
    let observed = if parts.previous {
        "obs, before, observers"
    } else {
        "obs, observers"
    };
    let unchanged: Vec<&str> = ["taking", observed]
        .into_iter()
        .chain(prophecies.iter().map(String::as_str))
        .chain(gathered.iter().map(|output| output.variable))
        .collect();
    let unchanged = unchanged.join(", ");
    // docs/adr/0214, D4: where the machine sends out of its session, a
    // delayed send that comes due may be such a send, which the observation
    // says (ObserveDue), and the prophecies are chosen again where it
    // observes; elsewhere a send coming due leaves every history as it is.
    let (due_observed, due_unchanged) = match (parts.sends, prophecies.is_empty()) {
        (false, _) => ("", unchanged.clone()),
        (true, true) => (" /\\ ObserveDue", "taking".to_string()),
        (true, false) => (
            " /\\ ObserveDue /\\ Prophesy(DueObserved)",
            "taking".to_string(),
        ),
    };
    // Each output an observation holds of its macrostep: none before the
    // first, what the history variable gathered and the step that ends the
    // macrostep told where it ends one, which empties the variable again, and
    // where it does not, the variable gathers what the step told.
    let mut gathered_none = String::new();
    let mut gathered_at_rest = String::new();
    let mut gathered_reset = String::new();
    let mut gathered_kept = String::new();
    let mut gathered_at_start = String::new();
    for &Gathered {
        variable,
        field,
        step,
    } in &gathered
    {
        gathered_none.push_str(&format!(", {field} |-> {{}}"));
        gathered_at_rest.push_str(&format!(", {field} |-> {variable} \\cup {step}"));
        gathered_reset.push_str(&format!("\n         /\\ {variable}' = {{}}"));
        gathered_kept.push_str(&format!(
            "\n         /\\ {variable}' = {variable} \\cup {step}"
        ));
        gathered_at_start.push_str(&format!("\n    /\\ {variable} = {{}}"));
    }
    let observation_kept = if gathered.is_empty() {
        format!("UNCHANGED <<{observed}>>")
    } else {
        format!("/\\ UNCHANGED <<{observed}>>{gathered_kept}")
    };
    let (before_kept, before_at_init) = if parts.previous {
        (
            "/\\ before' = [observation |-> obs, observers |-> observers]\n         ",
            "\n    /\\ before = [observation |-> NoObservation, observers |-> ObserversAtStart]",
        )
    } else {
        ("", "")
    };
    // docs/adr/0156, D16: where paths are chosen, the history variable `met`
    // keeps what the steps since the machine was last quiet met. An arrival
    // takes a step of it too, so it is not among the variables one leaves.
    let history = if parts.met.is_empty() {
        unchanged.clone()
    } else {
        format!("{unchanged}, met")
    };
    // docs/adr/0172, D3: where the machine's delayed sends come due against
    // the instant, the history variable `dueAt` holds the instant each may
    // come due from. A step of the interpreter gives it the sends the step
    // leaves pending, a send coming due takes its own out, and an arrival
    // leaves it as it is.
    let clocked = parts.clock.is_some();
    let history = if clocked {
        format!("{history}, dueAt")
    } else {
        history
    };
    let arrival_unchanged = if clocked {
        format!("{unchanged}, dueAt")
    } else {
        unchanged.clone()
    };
    // docs/adr/0214, D12: where a condition reads a count of what crossed the
    // interface, the history variables that hold the counts take every step:
    // a step of the interpreter counts the sends it tells and, where a
    // macrostep begins, what had come by then; a send coming due counts what
    // it tells; an arrival counts the event that comes.
    let counting = !parts.counts.is_empty();
    let history = if counting {
        format!("{history}, sentSoFar, cameSoFar, cameBefore")
    } else {
        history
    };
    // docs/adr/0214, D16: where a guarantee of the order of sends is read at
    // each send, the counts as the step last taken began are kept too.
    let history = if parts.orders {
        format!("{history}, sentBefore")
    } else {
        history
    };
    let (counts_at_start, count_step, count_due, count_arrival) = if counting {
        (
            "\n    /\\ CountsAtStart",
            " /\\ CountStep",
            " /\\ CountDue",
            " /\\ CountArrival(e)",
        )
    } else {
        ("", "", "", "")
    };
    let (none_due, on_clock, time_ended) = if clocked {
        (
            "\n    /\\ dueAt = NoneDue",
            " /\\ DueOnClock(i)",
            " \\/ <>[]TimeEnded",
        )
    } else {
        ("", "", "")
    };
    let due_after = |result: &str| {
        if clocked {
            format!(" /\\ dueAt' = DueAfter({result})")
        } else {
            String::new()
        }
    };
    // docs/adr/0214, the amendment of 2026-12-09, S20: the children the
    // machine's <invoke>s start, each a copy of its document's flat module
    // over variables of its own, which the steps of the module hold apart.
    let history_names: Vec<String> = history.split(", ").map(str::to_string).collect();
    let composed =
        (!parts.children.is_empty()).then(|| children::composed(parts.children, &history_names));
    let copies = if composed.is_some() { "cvars, " } else { "" };
    if let Some(composed) = &composed {
        text.push_str(&composed.declarations);
    }
    text.push_str(&format!(
        "VARIABLES {history}\n\n\
         pvars == <<vars, {copies}{history}>>\n\n\
         NoObservation == [made |-> FALSE, event |-> {DOCUMENT_PREFIX}NoEvent, conf |-> {{}}, data |-> {DOCUMENT_PREFIX}Data0{gathered_none}]\n\n\
         ObserversAtStart == <<{}>>\n\n\
         ObserversTaking(os, e) == <<{}>>\n\n",
        starts.join(", "),
        takes.join(", ")
    ));
    if let Some(clock) = parts.clock {
        text.push_str(&clock.text());
    }
    // docs/adr/0115, D15: where the environment waits, a step of the
    // interpreter that would pass a capacity is not taken.
    let kept = if parts.settled {
        " /\\ InCapacity'"
    } else {
        ""
    };
    let prophesy = if prophecies.is_empty() {
        ""
    } else {
        " /\\ Prophesy(AtRestAfter)"
    };
    let meet = if parts.met.is_empty() {
        ""
    } else {
        " /\\ Meet"
    };
    let kept = format!("{kept}{meet}");
    let (meeting, met_at_start) = meeting_text(parts.met);
    let (definitions, children_init, gate, after_step, after_due, after_arrive) = match &composed {
        Some(composed) => (
            composed.definitions.as_str(),
            composed.init.as_str(),
            composed.gate.as_str(),
            composed.after_step.as_str(),
            composed.after_due.as_str(),
            composed.after_arrive.as_str(),
        ),
        None => ("", "", "", "", "", ""),
    };
    let step_sends = if parts.sends {
        let send = tla_string(SEND_TAG);
        format!(
            "\\* The sends out of the session the step of the interpreter tells among its\n\
             \\* calls, each as where it goes, the processor it goes by and its event\n\
             \\* (docs/adr/0214, D4).\n\
             StepSends ==\n    \
             {{VariantGetUnsafe({send}, told'.called[i]) :\n        \
             i \\in {{j \\in DOMAIN told'.called : VariantTag(told'.called[j]) = {send}}}}}\n\n"
        )
    } else {
        String::new()
    };
    // docs/adr/0214, the amendment of 2026-12-14: the calls of the host a
    // condition reads, each the variant of its operation with what it carries.
    let step_calls = if parts.calls.is_empty() {
        String::new()
    } else {
        let tags: Vec<String> = parts
            .calls
            .iter()
            .map(|operation| tla_string(&call_tag(operation)))
            .collect();
        format!(
            "\\* The calls of the host the step of the interpreter tells among its calls\n\
             \\* that a condition reads, each the variant of its operation with what it\n\
             \\* carries (docs/adr/0214, the amendment of 2026-12-14).\n\
             StepCalls ==\n    \
             {{told'.called[i] :\n        \
             i \\in {{j \\in DOMAIN told'.called : VariantTag(told'.called[j]) \\in {{{}}}}}}}\n\n",
            tags.join(", ")
        )
    };
    // docs/adr/0214, D4: a delayed send out of the session that comes due
    // while the machine is at rest is observed then, as the step it is; one
    // that comes due inside a macrostep is said by the observation at its
    // end, as a send the macrostep made is.
    let due_observation = if parts.sends {
        // The amendment of 2026-12-14: a step that brings a send due calls no
        // operation of the host, so where the machine is at rest each output
        // the observation holds is what the step told, none of them a call.
        let excepted: String = gathered
            .iter()
            .map(|output| {
                format!(
                    ", !.{} = {} \\cup {}",
                    output.field, output.variable, output.step
                )
            })
            .collect();
        let emptied: String = gathered
            .iter()
            .map(|output| format!("/\\ {}' = {{}}\n         ", output.variable))
            .collect();
        format!(
            "\\* A delayed send comes due. One out of the session that comes due while the\n\
             \\* machine is at rest is an observation of its own: the states and the data\n\
             \\* as they are, no event taken, and the sends it tells. One that comes due\n\
             \\* while a macrostep is under way joins the sends the observation at its end\n\
             \\* holds. A send to a queue of the session's tells nothing, and the\n\
             \\* macrostep that takes its event is observed (docs/adr/0214, D4).\n\
             DueObserved == StepSends # {{}} /\\ AtRestAfter\n\n\
             ObserveDue ==\n    \
             IF DueObserved\n    \
             THEN {before_kept}/\\ obs' = [obs EXCEPT !.event = {DOCUMENT_PREFIX}NoEvent{excepted}]\n         \
             {emptied}\
             /\\ UNCHANGED observers\n    \
             ELSE /\\ UNCHANGED <<{observed}>>{gathered_kept}\n\n"
        )
    } else {
        String::new()
    };
    text.push_str(&format!(
        "\\* The interpreter is at rest: about to leave, or with no eventless\n\
         \\* transition enabled and nothing on its internal queue. A step that brings\n\
         \\* it to rest ends a macrostep. (Appendix D's Settled asks besides that\n\
         \\* nothing waits on its external queue.)\n\
         AtRestIn(p_phase, p_machine) ==\n    \
         p_phase = \"exit\" \\/ (p_phase = \"loop\" /\\ MacrostepDone(p_machine))\n\n\
         AtRest == AtRestIn(phase, Machine)\n\n\
         \\* Whether a step brings the interpreter to rest, of the values it gives the\n\
         \\* variables: the semantics is evaluated in the step, where TLC keeps what it\n\
         \\* evaluates, and never under a prime, where it keeps nothing (docs/adr/0115,\n\
         \\* D15, \"Labelled by the step\"). Machine is the record of the variables.\n\
         AtRestAfter == AtRestIn(phase', Machine')\n\n\
         \\* The event the macrostep a step of the interpreter is in took: the one it\n\
         \\* takes from the external queue, none when the interpreter starts.\n\
         Taking == IF CanStart THEN {DOCUMENT_PREFIX}NoEvent ELSE IF CanExternal THEN externalQueue.s1 ELSE taking\n\n\
         {step_sends}{step_calls}\
         Observe ==\n    \
         IF AtRestAfter\n    \
         THEN {before_kept}/\\ obs' = [made |-> TRUE, event |-> taking', conf |-> configuration',\n                    \
         data |-> datamodel'{gathered_at_rest}]\n         \
         /\\ observers' = ObserversTaking(observers, taking'){gathered_reset}\n    \
         ELSE {observation_kept}\n\n\
         {due_observation}",
    ));
    text.push_str(&meeting);
    if let Some(written) = parts.refinement {
        text.push_str(&written.prophecies);
    }
    let guessed: String = prophecies
        .iter()
        .map(|variable| format!("    /\\ {variable} \\in BOOLEAN\n"))
        .collect();
    text.push_str(definitions);
    text.push_str(parts.counts);
    text.push_str(&format!(
        "PInit ==\n    \
         /\\ Init\n    \
         /\\ taking = {DOCUMENT_PREFIX}NoEvent\n    \
         /\\ obs = NoObservation\n    \
         /\\ observers = ObserversAtStart{before_at_init}{met_at_start}{gathered_at_start}{none_due}{children_init}{counts_at_start}\n{guessed}\n\
         \\* Each kind of step of the interpreter, by a name of its own: TLC names each\n\
         \\* step of a behaviour it reports by the action it took, and a scenario is\n\
         \\* read from those names (sce-build/crates/formal/src/formal/behaviour.rs).\n\
         PStart == {gate}Start /\\ taking' = Taking /\\ Observe{kept}{prophesy}{due_start}{after_step}{count_step}\n\n\
         PEventless == {gate}Eventless /\\ taking' = Taking /\\ Observe{kept}{prophesy}{due_eventless}{after_step}{count_step}\n\n\
         PInternal == {gate}Internal /\\ taking' = Taking /\\ Observe{kept}{prophesy}{due_internal}{after_step}{count_step}\n\n\
         PExternal == {gate}External /\\ taking' = Taking /\\ Observe{kept}{prophesy}{due_external}{after_step}{count_step}\n\n\
         PStop == {gate}Stop /\\ taking' = Taking /\\ Observe{kept}{prophesy}{due_stop}{after_step}{count_step}\n\n\
         PStep == PStart \\/ PEventless \\/ PInternal \\/ PExternal \\/ PStop\n\n",
        due_start = due_after("StartResult"),
        due_eventless = due_after("EventlessResult"),
        due_internal = due_after("InternalResult"),
        due_external = due_after("ExternalResult"),
        due_stop = due_after("StopResult"),
    ));
    let assumed = if parts.assumed.is_empty() {
        "TRUE".to_string()
    } else {
        parts
            .assumed
            .iter()
            .map(|condition| format!("({condition})"))
            .collect::<Vec<_>>()
            .join(" /\\ ")
    };
    let inside = match &composed {
        Some(composed) => format!("\n    \\/ {}{}", children::INSIDE, composed.arrivals),
        None => String::new(),
    };
    text.push_str(&format!(
        "\\* What the assumptions let come from outside.\n\
         Assumed(e) == {assumed}\n\n\
         PArrive(e) == Arrive(e) /\\ Assumed(e){meet}{count_arrival} /\\ UNCHANGED <<{arrival_unchanged}>>{after_arrive}\n\n\
         PDue(i) == {gate}Due(i){on_clock}{meet}{due_observed}{count_due} /\\ UNCHANGED <<{due_unchanged}>>{after_due}\n\n\
         \\* A delayed send comes due: one action, whose name TLC reports, since the\n\
         \\* sends it chooses among are a variable's.\n\
         PDueAny == \\E i \\in 1..DelayedCapacity : PDue(i)\n\n\
         PNext ==\n    \
         \\/ PStep\n    \
         \\/ PDueAny\n    \
         \\/ \\E e \\in Outside : PArrive(e){inside}\n\n\
         PSpec == PInit /\\ [][PNext]_pvars\n\n"
    ));
    text.push_str(&time_goes_on(parts.delays, parts.clock));
    // docs/adr/0214, the amendment of 2026-12-09, S26: with children, the
    // machine is owed a step only where nothing below it works or waits for
    // a hand-off, and the steps inside it are owed theirs.
    let enabled = if composed.is_some() {
        children::STEP_ENABLED
    } else {
        "StepEnabled"
    };
    let mut fairness = vec![
        format!("([]<>(~{enabled}) \\/ []<><<PStep>>_pvars)"),
        "TimeGoesOn".to_string(),
    ];
    if composed.is_some() {
        fairness.push(children::CHILDREN_FAIR.to_string());
    }
    for (at, condition) in parts.recurring.iter().enumerate() {
        let name = format!("Recurring{}", at + 1);
        text.push_str(&format!("{name}(e) == {condition}\n\n"));
        fairness.push(format!(
            "SF_pvars(\\E e \\in Outside : {name}(e) /\\ PArrive(e))"
        ));
    }
    text.push_str(&format!(
        "\\* The interpreter is not starved, time goes on, and the events the\n\
         \\* assumptions say keep coming come.\n\
         PLiveSpec ==\n    \
         /\\ PSpec\n{}\n\n",
        fairness
            .iter()
            .map(|condition| format!("    /\\ {condition}"))
            .collect::<Vec<_>>()
            .join("\n")
    ));
    // docs/adr/0156, D17: a behaviour that ends where a step is withheld,
    // since what it would compute leaves TLC's integers, judges nothing.
    // With children, a step of a copy may be withheld so too, and a
    // behaviour that ends at a withheld hand-off judges nothing either
    // (docs/adr/0214, the amendment of 2026-12-09, S26).
    let cut_here = if composed.is_some() {
        "AnyCut"
    } else {
        "CutHere"
    };
    let cut = if parts.cuts {
        format!(" \\/ <>[]{cut_here}")
    } else {
        String::new()
    };
    let withheld = if composed.is_some() {
        format!(" \\/ <>[]~{}", children::WITHIN_HAND_OFFS)
    } else {
        String::new()
    };
    // docs/adr/0214, the amendment of 2026-12-09, S28: the runtime's drive
    // of a step returns only where every child it drove has settled, so the
    // macrostep a machine with children takes ends there, and the machine
    // settles again only there.
    let (at_rest, settled_again, of_children) = if composed.is_some() {
        (
            "(AtRest /\\ Clear)",
            "(Settled /\\ Clear)",
            "\\* With children, the machine rests only where each child its steps drove has\n\
             \\* settled and no hand-off waits (docs/adr/0214, the amendment of 2026-12-09,\n\
             \\* S28).\n",
        )
    } else {
        ("AtRest", "Settled", "")
    };
    text.push_str(&format!(
        "\\* Every macrostep ends: there is always a next observation, or the session\n\
         \\* has ended.\n\
         {of_children}\
         {MACROSTEPS_END} == []<>({at_rest} \\/ phase = \"end\"){cut}{withheld}\n\n"
    ));
    if parts.cuts {
        text.push_str(&format!(
            "\\* No step of the interpreter is withheld because what it would compute\n\
             \\* leaves TLC's integers: a run that finds one that is shows the search\n\
             \\* reached the bound {INTEGER_RANGE} (docs/adr/0156, D17).\n\
             {WITHIN_INTEGER_RANGE} == ~{cut_here}\n\n"
        ));
    }
    // docs/adr/0172, D6: a behaviour in which a send waits for an instant no
    // moment the exploration names reaches ends where the model's time does,
    // and judges nothing of a progress property either.
    let at_times_end = if clocked {
        "\\* Or it ends where the model's time does: from some step on a send waits\n\
         \\* for an instant no moment the exploration names reaches\n\
         \\* (docs/adr/0172, D6).\n"
    } else {
        ""
    };
    if parts.settled {
        text.push_str(&format!(
            "\\* The machine settles again: running, its macrostep done and nothing\n\
             \\* waiting on its external queue, or the session has ended. A machine that\n\
             \\* keeps its external queue from emptying keeps every event from outside\n\
             \\* away (docs/adr/0115, D15).\n\
             {of_children}\
             {SETTLES_AGAIN} == []<>({settled_again} \\/ phase = \"end\")\n\n"
        ));
        if parts.cuts || composed.is_some() {
            let at_the_cut = if parts.cuts {
                "\\* The behaviour ends at the cut: from some step on, a step of the\n\
                 \\* interpreter is withheld because what it would compute leaves TLC's\n\
                 \\* integers (docs/adr/0156, D17).\n"
            } else {
                ""
            };
            let ends: Vec<String> = parts
                .cuts
                .then(|| format!("<>[]{cut_here}"))
                .into_iter()
                .chain(
                    composed
                        .is_some()
                        .then(|| format!("<>[]~{}", children::WITHIN_HAND_OFFS)),
                )
                .collect();
            text.push_str(&format!(
                "{at_the_cut}{}{at_times_end}\
                 BoundReached == {}{time_ended}\n\n",
                at_withheld(composed.is_some()),
                ends.join(" \\/ ")
            ));
        }
    } else {
        let at_the_cut = if parts.cuts {
            "\\* Or it ends at the cut: from some step on, a step of the interpreter\n\
             \\* is withheld because what it would compute leaves TLC's integers\n\
             \\* (docs/adr/0156, D17).\n"
        } else {
            ""
        };
        // docs/adr/0261, D4: the most events that come to a child bound the
        // search as those that come to the machine do.
        const MACHINE_REFUSES: &str =
            "arrived = MaxOutside /\\ phase = \"loop\" /\\ \\E e \\in Outside : Assumed(e)";
        let refuses = match &composed {
            Some(composed) if !composed.bound_refuses.is_empty() => {
                format!("\n    \\/ {MACHINE_REFUSES}{}", composed.bound_refuses)
            }
            _ => format!(" {MACHINE_REFUSES}"),
        };
        text.push_str(&format!(
            "{WITHIN_MOST} == arrived < MaxOutside\n\n\
             \\* The bound refuses a step: the most events have come while the\n\
             \\* interpreter runs and an event the assumptions let come would come.\n\
             BoundRefuses =={refuses}\n\n\
             \\* The behaviour ends at the bound: from some step on, the bound refuses\n\
             \\* every arrival (docs/adr/0115, D15).\n\
             {at_the_cut}\
             {}\
             {at_times_end}\
             BoundReached == <>[]BoundRefuses{cut}{withheld}{time_ended}\n\n",
            at_withheld(composed.is_some())
        ));
    }
    let stated_at = text.len();
    text.push_str(parts.statements);
    if let Some(written) = parts.refinement {
        text.push_str(&written.text);
    }
    text.push_str("====\n");
    (text, stated_at)
}

/// The comment that says a behaviour ends at a hand-off withheld, where the
/// machine has `children` (docs/adr/0214, the amendment of 2026-12-09, S25
/// and S26); none where it has none.
fn at_withheld(children: bool) -> &'static str {
    if children {
        "\\* Or it ends at a hand-off withheld: from some step on, a send with no delay\n\
         \\* to a child that a send of the same step before it ended waits for ever\n\
         \\* (docs/adr/0214, the amendment of 2026-12-09, S25).\n"
    } else {
        ""
    }
}

/// The counts of what crossed the machine's interface as the properties
/// module holds them (docs/adr/0214, D12): the sends each `sentCount()` reads,
/// by where they go and their event, the events each `cameCount()` reads,
/// the counts at the start, and how each kind of step changes them. A count
/// of what was sent is held at most one past the most events that come
/// (`PropMaxOutside`); no count of what came passes it, so a comparison of
/// the two reads as it would of the count unheld, and a machine that keeps
/// sending with nothing coming still has a finite search.
///
/// Where a guarantee of the order of sends compares the counts numbered
/// `order` (docs/adr/0214, D16), the counts as the step last taken began
/// are kept too (`sentBefore`), from which the counts at each send that
/// step told are read (`SentAt`), and the invariant that none of those
/// counts is held (`SentCountsUnheld`) says whether the search reached the
/// hold.
fn counts_text(counted: &Counted, sends: &BTreeSet<Sent>, order: &BTreeSet<usize>) -> String {
    let send = tla_string(SEND_TAG);
    let reads: Vec<String> = counted
        .sent
        .iter()
        .map(|(destination, event)| {
            let made: Vec<String> = sends
                .iter()
                .filter(|sent| sent.destination() == destination && sent.event == *event)
                .map(|sent| format!("<<{}, {}>>", tla_string(&sent.to), tla_string(&sent.via)))
                .collect();
            format!(
                "[made |-> {{{}}}, tag |-> {}]",
                made.join(", "),
                tla_string(&event_tag(event))
            )
        })
        .collect();
    let tags: Vec<String> = counted
        .came
        .iter()
        .map(|event| tla_string(&event_tag(event)))
        .collect();
    let sent = counted.sent.len();
    let came = counted.came.len();
    // Whether the call p_c is a send the count numbered p_i reads.
    let counted_call = format!(
        "LET p_counted(p_c) ==\n            \
         /\\ VariantTag(p_c) = {send}\n            \
         /\\ <<VariantGetUnsafe({send}, p_c).to, VariantGetUnsafe({send}, p_c).via>> \\in CountedSends[p_i].made\n            \
         /\\ VariantTag(VariantGetUnsafe({send}, p_c).event) = CountedSends[p_i].tag\n    "
    );
    let ordered = !order.is_empty();
    let (before_at_start, sends_counted, before_unchanged) = if ordered {
        (
            format!("\n    /\\ sentBefore = [p_i \\in 1..{sent} |-> 0]"),
            "CountSends ==\n    \
             /\\ sentSoFar' = [p_i \\in DOMAIN sentSoFar |->\n           \
             IF sentSoFar[p_i] + StepCounted(p_i) > PropMaxOutside THEN PropMaxOutside + 1\n           \
             ELSE sentSoFar[p_i] + StepCounted(p_i)]\n    \
             /\\ sentBefore' = sentSoFar\n\n",
            "sentSoFar, sentBefore, cameBefore",
        )
    } else {
        (
            String::new(),
            "CountSends ==\n    \
             sentSoFar' = [p_i \\in DOMAIN sentSoFar |->\n        \
             IF sentSoFar[p_i] + StepCounted(p_i) > PropMaxOutside THEN PropMaxOutside + 1\n        \
             ELSE sentSoFar[p_i] + StepCounted(p_i)]\n\n",
            "sentSoFar, cameBefore",
        )
    };
    let mut text = format!(
        "\\* What crossed the machine's interface so far, as the counts its conditions\n\
         \\* read (docs/adr/0214, D12): the sends each sentCount() reads, by where they\n\
         \\* go and their event, held at most one past the most events that come; and\n\
         \\* the events of each name a cameCount() reads that came, by every arrival\n\
         \\* (cameSoFar) and by those before the macrostep last begun (cameBefore).\n\
         CountedSends == <<{}>>\n\n\
         CameTags == <<{}>>\n\n\
         CountsAtStart ==\n    \
         /\\ sentSoFar = [p_i \\in 1..{sent} |-> 0]\n    \
         /\\ cameSoFar = [p_i \\in 1..{came} |-> 0]\n    \
         /\\ cameBefore = [p_i \\in 1..{came} |-> 0]{before_at_start}\n\n\
         \\* The sends among the calls the step tells that the count numbered p_i reads.\n\
         StepCounted(p_i) ==\n    \
         {counted_call}\
         IN  Len(SelectSeq(told'.called, p_counted))\n\n\
         {sends_counted}\
         \\* A step of the interpreter counts the sends it tells; one that begins a\n\
         \\* macrostep, starting the interpreter or taking an event from its external\n\
         \\* queue, keeps what had come by then.\n\
         CountStep ==\n    \
         /\\ CountSends\n    \
         /\\ cameBefore' = IF CanStart \\/ CanExternal THEN cameSoFar ELSE cameBefore\n    \
         /\\ UNCHANGED cameSoFar\n\n\
         \\* A send coming due counts the sends it tells.\n\
         CountDue == CountSends /\\ UNCHANGED <<cameSoFar, cameBefore>>\n\n\
         \\* An event that comes is counted after the assumptions read what came before it.\n\
         CountArrival(e) ==\n    \
         /\\ cameSoFar' = [p_i \\in DOMAIN cameSoFar |->\n        \
         IF VariantTag(e) = CameTags[p_i] THEN cameSoFar[p_i] + 1 ELSE cameSoFar[p_i]]\n    \
         /\\ UNCHANGED <<{before_unchanged}>>\n\n",
        reads.join(", "),
        tags.join(", ")
    );
    if ordered {
        let numbers: Vec<String> = order.iter().map(usize::to_string).collect();
        text.push_str(&format!(
            "\\* The order of sends, read at each send out of the session the step last\n\
             \\* taken told, after the counts as that step began (sentBefore) and the\n\
             \\* sends it told up to that one, each held as a count of what was sent is\n\
             \\* (docs/adr/0214, D16).\n\
             SentOut(p_c) == VariantTag(p_c) = {send}\n\n\
             SentHeld(p_n) == IF p_n > PropMaxOutside THEN PropMaxOutside + 1 ELSE p_n\n\n\
             CountedAmong(p_calls, p_i) ==\n    \
             {counted_call}\
             IN  Len(SelectSeq(p_calls, p_counted))\n\n\
             SentAt(p_j) ==\n    \
             [p_i \\in DOMAIN sentBefore |->\n        \
             SentHeld(sentBefore[p_i] + CountedAmong(SubSeq(told.called, 1, p_j), p_i))]\n\n\
             \\* No count an order of sends compares has passed the most events that\n\
             \\* come: where one has, what lies past it is not judged.\n\
             {SENT_COUNTS_UNHELD} == \\A p_i \\in {{{}}} : sentSoFar[p_i] <= PropMaxOutside\n\n",
            numbers.join(", ")
        ));
    }
    text
}

/// The capacities of the queues as the properties module states them, where
/// the environment waits for the machine to settle (docs/adr/0115, D15): each
/// queue's, a predicate that both are within them, which every step of the
/// interpreter is held to, and for each the invariant that no step the
/// machine could take would pass it.
fn capacities_text(capacities: &[Capacity]) -> String {
    let mut text = String::from(
        "\\* The capacities of the queues, which bound the search in place of a count\n\
         \\* of arrivals: each as the document declares it, or its deployment in its\n\
         \\* place, or a bound of the search where neither declares one.\n",
    );
    for capacity in capacities {
        let declared = if capacity.deployed {
            format!(
                "the deployment's {}: no {} declared",
                document_model::DEPLOYED_QUEUE_CAPACITY,
                capacity.queue.declared_by()
            )
        } else if capacity.declared {
            format!("declared by {}", capacity.queue.declared_by())
        } else {
            format!(
                "no {} declared: a bound of the search",
                capacity.queue.declared_by()
            )
        };
        text.push_str(&format!(
            "{} == {} \\* {declared}\n",
            capacity.queue.constant(),
            capacity.most
        ));
    }
    text.push_str(
        "\n\\* The queues are within their capacities.\n\
         InCapacity == delayed.len <= PropDelayedCapacity /\\ externalQueue.len <= PropQueueCapacity\n\n\
         \\* Whether the step of the interpreter r is the result of passes a capacity.\n\
         DelayedPassed(r) == r.m.delayed.len > PropDelayedCapacity\n\n\
         QueuePassed(r) == r.m.extq.len > PropQueueCapacity\n\n\
         \\* A step of the interpreter the machine could take now would pass what\n\
         \\* Passed says.\n\
         StepPasses(Passed(_)) ==\n    \
         \\/ CanStart /\\ Passed(StartResult)\n    \
         \\/ CanEventless /\\ Passed(EventlessResult)\n    \
         \\/ CanInternal /\\ Passed(InternalResult)\n    \
         \\/ CanExternal /\\ Passed(ExternalResult)\n    \
         \\/ CanStop /\\ Passed(StopResult)\n\n\
         \\* No step passes the capacity of the delayed sends, of the external queue.\n\
         DelayedKept == ~StepPasses(DelayedPassed)\n\n\
         QueueKept == ~StepPasses(QueuePassed)\n\n",
    );
    text
}

/// What the conditions of a guarantee are read over, as [`formula`] states
/// it. A guarantee of one machine reads that machine's observation; one of a
/// deployment reads each member's (docs/adr/0214, D8).
struct Over<'a> {
    /// For each condition, in the order of its text: that every machine it
    /// reads has made an observation, before which it says nothing.
    made: &'a [String],
    /// That every machine the condition of an `<sce:step>` reads has made
    /// an observation before its last, which `previous()` reads.
    before: &'a str,
    /// The formula a behaviour that ends at a bound of the search satisfies,
    /// where such a behaviour judges nothing of the guarantee
    /// (docs/adr/0115, D15): a progress guarantee of a search that has one.
    bound: Option<&'a str>,
}

/// The formula of a guarantee in `form`, over its conditions translated
/// (`texts`, in the order [`conditions`] gives them) and what they are read
/// over.
fn formula(form: &PropertyForm, texts: &[String], over: &Over<'_>) -> String {
    let observed = |at: usize| format!("({} /\\ ({}))", over.made[at], texts[at]);
    let stated = match form {
        PropertyForm::Always { .. } => format!("{} => ({})", over.made[0], texts[0]),
        PropertyForm::Step { .. } => {
            format!("({} /\\ {}) => ({})", over.made[0], over.before, texts[0])
        }
        PropertyForm::Recurs { unless: None, .. } => format!("[]<>{}", observed(0)),
        PropertyForm::Recurs {
            unless: Some(_), ..
        } => format!("([]<>{}) \\/ (<>[]{})", observed(0), observed(1)),
        PropertyForm::LeadsTo { .. } => format!("{} ~> {}", observed(0), observed(1)),
        PropertyForm::Possible { .. } => observed(0),
    };
    match over.bound {
        Some(bound) => format!("{bound} \\/ ({stated})"),
        None => stated,
    }
}

/// Whether a guarantee in `form` is asked from a condition: a
/// `<sce:possible>` that writes `from` (docs/adr/0115, D9, the amendment
/// of 2026-12-11).
fn asked_from(form: &PropertyForm) -> bool {
    matches!(form, PropertyForm::Possible { from: Some(_), .. })
}

/// The condition a guarantee [`asked_from`] one is asked from, over its
/// conditions `texts` as [`formula`] reads them: the last, of the
/// observation its condition is of, as the condition itself is read.
fn condition_asked_from(texts: &[String], over: &Over<'_>) -> String {
    let at = texts.len() - 1;
    format!("({} /\\ ({}))", over.made[at], texts[at])
}

/// The statement of a guarantee of the order of sends whose condition is
/// `text`, over the counts at a send (`p_sent`): at each send out of the
/// session the step last taken told, after the counts as that step began and
/// the sends it told up to that one, where none of the counts it compares is
/// held (`unheld`), it holds (docs/adr/0214, D16). A step that tells no send
/// out of the session, and an arrival, which tells nothing, read nothing.
fn at_each_send(text: &str, unheld: &[String]) -> String {
    let unheld = if unheld.is_empty() {
        "TRUE".to_string()
    } else {
        unheld.join(" /\\ ")
    };
    format!(
        "\\A p_j \\in 1..Len(told.called) :\n        \
         SentOut(told.called[p_j]) =>\n            \
         (LET {SENT_AT} == SentAt(p_j) IN (({unheld}) => ({text})))"
    )
}

/// The conditions a guarantee in `form` is written with, in the order
/// [`formula`] reads them: each as written, whether it stands where the
/// guarantee is stronger when it is false, and whether it may read the
/// observation before (`<sce:step>`).
fn conditions(form: &PropertyForm) -> Vec<(&str, bool, bool)> {
    match form {
        PropertyForm::Always { cond } => vec![(cond.as_str(), true, false)],
        // docs/adr/0115, D9: the guarantee is stronger asked from more states.
        PropertyForm::Possible { cond, from } => {
            let mut written = vec![(cond.as_str(), true, false)];
            if let Some(from) = from {
                written.push((from.as_str(), false, false));
            }
            written
        }
        PropertyForm::Step { cond } => vec![(cond.as_str(), true, true)],
        PropertyForm::Recurs { cond, unless } => {
            let mut written = vec![(cond.as_str(), true, false)];
            if let Some(unless) = unless {
                written.push((unless.as_str(), true, false));
            }
            written
        }
        PropertyForm::LeadsTo { from, to } => {
            vec![(from.as_str(), false, false), (to.as_str(), true, false)]
        }
    }
}

/// A part of a condition: a boolean part of it that is no `!`, `&&` or `||`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Atom {
    /// As the document writes it.
    part: String,
    /// Whether it stands under an even count of negations in the guarantee.
    positive: bool,
}

/// The parts of `expr`, written as `source`, in the order they are written.
fn atoms(expr: &Expr, source: &str, positive: bool, out: &mut Vec<Atom>) {
    match &expr.kind {
        ExprKind::Unary {
            op: UnaryOp::Not,
            operand,
        } => atoms(operand, source, !positive, out),
        ExprKind::Logical { left, right, .. } => {
            atoms(left, source, positive, out);
            atoms(right, source, positive, out);
        }
        ExprKind::Bool(_) => {}
        _ => out.push(Atom {
            part: source
                .get(expr.span.clone())
                .map_or_else(|| "?".to_string(), str::to_string),
            positive,
        }),
    }
}

/// `expr` with its part numbered `target` (in the order [`atoms`] gives)
/// replaced by what makes the guarantee stronger.
fn strengthen(expr: &Expr, target: usize, positive: bool) -> Expr {
    fn walk(expr: &Expr, target: usize, positive: bool, seen: &mut usize) -> Expr {
        match &expr.kind {
            ExprKind::Unary {
                op: UnaryOp::Not,
                operand,
            } => Expr::new(
                ExprKind::Unary {
                    op: UnaryOp::Not,
                    operand: Box::new(walk(operand, target, !positive, seen)),
                },
                expr.span.clone(),
            ),
            ExprKind::Logical { op, left, right } => Expr::new(
                ExprKind::Logical {
                    op: *op,
                    left: Box::new(walk(left, target, positive, seen)),
                    right: Box::new(walk(right, target, positive, seen)),
                },
                expr.span.clone(),
            ),
            ExprKind::Bool(_) => expr.clone(),
            _ => {
                let here = *seen;
                *seen += 1;
                if here == target {
                    Expr::new(ExprKind::Bool(!positive), expr.span.clone())
                } else {
                    expr.clone()
                }
            }
        }
    }
    walk(expr, target, positive, &mut 0)
}

/// One condition of a guarantee: its expression, its translation, whether it
/// stands where the guarantee is stronger when it is false, whether it may
/// read the observation before, and its parts.
struct Slot {
    expr: Expr,
    text: String,
    positive: bool,
    previous: bool,
    atoms: Vec<Atom>,
}

/// The ids of the `<data>` of `statechart` a property reads of its
/// observation, the one rule every form that reads one is held to
/// (docs/adr/0115, D15, and its amendment of 2026-12-12): what the machine's
/// user sees. That is a variable a reader is generated for, and in a
/// `sce-static` statechart, whose variables are fields of the machine and have
/// no reader, one it publishes (`sce:direction="out"`) and each value its
/// deployment supplies (`sce:from="deployment"`, docs/adr/0109, D12). The
/// user gave the machine that value before it started, and the machine never
/// writes it: every route that reads a document refuses a statement that
/// writes one (`validation/deployment-value-assigned`), so the model chooses
/// it once, at the start, and holds it unchanged through every step, a
/// constant of the run. A property reads it without the machine publishing it
/// back, which would add an output to the machine's interface for the
/// property's sake. A map of a refinement and an invariant of the machine's
/// own state read every `<data>` besides ([`Reading`]).
fn readable_data(statechart: &SCXMLModel) -> BTreeSet<String> {
    let static_data = statechart.datamodel == crate::model::Datamodel::SceStatic;
    statechart
        .readable_variables
        .iter()
        .chain(
            statechart
                .variables
                .iter()
                .chain(
                    statechart
                        .states
                        .values()
                        .flat_map(|state| state.datamodel.iter()),
                )
                .filter(|variable| {
                    static_data && (variable.is_published() || variable.from_deployment)
                }),
        )
        .map(|variable| variable.id.clone())
        .collect()
}

/// What a condition may read: the machine's states, the data its user sees
/// ([`readable_data`]), the sends out of its session it makes with the data
/// their events carry (docs/adr/0214, D4), the calls of its host it makes
/// with their arguments (the amendment of 2026-12-14), and the observers.
struct World<'a> {
    facts: &'a Facts,
    readable: &'a BTreeSet<String>,
    observers: &'a [(String, Facts)],
    sends: &'a BTreeSet<Sent>,
    payloads: &'a BTreeMap<String, Vec<(String, Held)>>,
    /// The name of every operation of the host the machine calls.
    calls: &'a BTreeSet<String>,
    /// The arguments of each call of the host the machine makes with
    /// arguments, by the operation's name: each with its kind where the
    /// model holds the kind of every one, and none where it does not.
    call_arguments: &'a BTreeMap<String, Option<Vec<(String, Held)>>>,
    /// The operations whose calls the conditions read so far, which the
    /// module written after them gathers over each macrostep (`calling`).
    /// None where the module the conditions read is written before them (a
    /// member's of a product, which gathers what the product's conditions
    /// read of it) or where they range over every observation (a statement of
    /// several machines by composition).
    called: Option<&'a RefCell<BTreeSet<String>>>,
    /// How the machine's events carry their data (docs/adr/0214, the
    /// amendment of 2026-12-09, S13).
    carriage: Carriage,
    /// The name the machine has in a deployment whose properties are judged
    /// of it by composition (docs/adr/0214, D9), by which a condition may
    /// read it too: `post.In('s')` is then `In('s')`.
    named: Option<&'a str>,
    /// The counts of what crossed the machine's interface the conditions
    /// read so far, each numbered as it is first read (docs/adr/0214, D12);
    /// none where nothing reads one.
    counted: Option<&'a RefCell<Counted>>,
    /// What a `sentCount()` is read of: the counts so far
    /// (`sentSoFar`), or, in a guarantee of the order of sends, the counts
    /// at the send it is read at (`p_sent`, docs/adr/0214, D16).
    sent_counts: &'a str,
}

/// A machine's observation as a condition reads it: what the machine holds
/// (`world`), the record of the module that holds the observation
/// (`record`), and the words a refusal names the machine by (`whose`). A
/// property of one machine reads its own (`obs`, `the machine`); a property
/// of a deployment reads each member's (docs/adr/0214, D8).
struct Observed<'a> {
    world: &'a World<'a>,
    record: &'a str,
    whose: &'a str,
}

impl Observed<'_> {
    /// Whether the observation holds the state `state`. A state the
    /// machine leaves in the macrostep that enters it is held by no
    /// observation, which is made only where the machine is at rest, so
    /// `In()` of it is refused by name rather than read as never true
    /// (docs/adr/0214, the amendment of 2026-12-14, D25).
    fn state(&self, state: &str) -> Result<Typed<Tla>, String> {
        let whose = self.whose;
        if !self.world.facts.states.iter().any(|known| known == state) {
            return Err(format!("`{state}` is no state of {whose}"));
        }
        if self.world.facts.passing.contains(state) {
            return Err(format!(
                "`{state}` is a state {whose} leaves in the macrostep that enters it, by a \
                 transition that waits for no event and no condition, and an observation is \
                 made only where the machine is at rest, so In() of it holds of none: what the \
                 machine does on the way is read by sent() and called()"
            ));
        }
        Ok(reads(
            Tla {
                text: format!("{} \\in {}.conf", tla_string(state), self.record),
                binding: Binding::Compound,
            },
            Ty::Bool,
        ))
    }

    /// The `<data>` `name` as the observation holds it: one its user sees
    /// ([`readable_data`]), or any where `unpublished` are read too.
    fn data(&self, name: &str, unpublished: bool) -> Result<Typed<Tla>, String> {
        match self.world.facts.data.iter().find(|(id, _)| id == name) {
            Some((_, ty)) if unpublished || self.world.readable.contains(name) => Ok(reads(
                Tla::atom(format!("{}.data.{name}", self.record)),
                ty.clone(),
            )),
            Some(_) => Err(format!(
                "`{name}` is a <data> {} does not publish, and a property reads what the \
                 machine's user sees: what it publishes and the values its deployment supplies",
                self.whose
            )),
            None => Err(format!("`{name}` is no <data> of {}", self.whose)),
        }
    }

    /// Whether the macrostep the observation ends told a send of `event` out
    /// of the session to `destination`, its data holding each of `fields`
    /// (docs/adr/0214, D4, and its amendment of 2026-12-11). The destination
    /// is the send's `target` as written, or its `type` for a send that names
    /// none. A field is one of the event's schema, of any kind the model
    /// holds, compared with the expression written for it, which `values`
    /// reads, as a condition compares a value of that kind
    /// (`document_model::compare_terms`): a string as a value of the field's
    /// kind and `null` as the absent value of an optional field
    /// (`document_model::translate_against`), so each is compared in the one
    /// form the model holds it in (docs/adr/0156, D17). `bound` is the name
    /// the send is bound by, one of its own for each `sent()` of a condition.
    fn sent<S: Scope<Var = Tla>>(
        &self,
        (destination, event, fields): SentArguments<'_>,
        bound: &str,
        values: &mut S,
    ) -> Result<Typed<Tla>, String> {
        let world = self.world;
        let made: Vec<String> = world
            .sends
            .iter()
            .filter(|sent| sent.destination() == destination && sent.event == event)
            .map(|sent| format!("<<{}, {}>>", tla_string(&sent.to), tla_string(&sent.via)))
            .collect();
        if made.is_empty() {
            return Err(format!(
                "{} makes no send of `{event}` to `{destination}`, so sent() of it reads \
                 nothing",
                self.whose
            ));
        }
        let tag = tla_string(&event_tag(event));
        let data = world
            .carriage
            .data(&format!("VariantGetUnsafe({tag}, {bound}.event)"));
        let mut holds = vec![
            format!("<<{bound}.to, {bound}.via>> \\in {{{}}}", made.join(", ")),
            format!("VariantTag({bound}.event) = {tag}"),
        ];
        let declared = world
            .payloads
            .get(event)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let carried = Carried {
            noun: "field",
            whole: &format!("the data the event `{event}` carries"),
            owner: &format!("the event `{event}`"),
        };
        holds.extend(held_to(&data, declared, fields, &carried, values)?);
        Ok(self.told(GATHERED_SENDS.field, bound, &holds))
    }

    /// Whether a step of the macrostep the observation ends called the
    /// host's operation `operation`, the call carrying each of `arguments`
    /// (docs/adr/0214, the amendment of 2026-12-14): a call of the host is an
    /// output with no answer that the step tells among its calls
    /// (docs/adr/0156, D17), whatever the effect the action states, since
    /// what the host owes the machine is no value of the model. An argument
    /// is one the call carries, by the name its `<sce:arg>` gives it, of the
    /// kind the model holds it at, compared with the expression written for it
    /// as a field of a send's data is ([`Observed::sent`]). `bound` is the
    /// name the call is bound by, one of its own for each output a condition
    /// reads. The operation is put among those the module gathers, where it
    /// gathers what the conditions read.
    fn called<S: Scope<Var = Tla>>(
        &self,
        (operation, arguments): CalledArguments<'_>,
        bound: &str,
        values: &mut S,
    ) -> Result<Typed<Tla>, String> {
        let world = self.world;
        if !world.calls.contains(operation) {
            return Err(format!(
                "{} makes no call of the host's operation `{operation}`, so called() of it \
                 reads nothing",
                self.whose
            ));
        }
        let tag = tla_string(&call_tag(operation));
        let mut holds = vec![format!("VariantTag({bound}) = {tag}")];
        if !arguments.is_empty() {
            let declared = match world.call_arguments.get(operation) {
                Some(Some(declared)) => declared.as_slice(),
                Some(None) => {
                    return Err(format!(
                        "the call of `{operation}` carries an argument of no kind the model \
                         holds, so called() holds none of its arguments to a value"
                    ))
                }
                None => &[],
            };
            let carried = Carried {
                noun: "argument",
                whole: &format!("the call of `{operation}`"),
                owner: &format!("the call of `{operation}`"),
            };
            let record = format!("VariantGetUnsafe({tag}, {bound})");
            holds.extend(held_to(&record, declared, arguments, &carried, values)?);
        }
        if let Some(gathering) = world.called {
            gathering.borrow_mut().insert(operation.to_string());
        }
        Ok(self.told(GATHERED_CALLS.field, bound, &holds))
    }

    /// Whether one of the outputs the observation holds in `field`, bound
    /// to `bound`, meets each of `holds`.
    fn told(&self, field: &str, bound: &str, holds: &[String]) -> Typed<Tla> {
        reads(
            Tla::atom(format!(
                "(\\E {bound} \\in {}.{field} : {})",
                self.record,
                holds.join(" /\\ ")
            )),
            Ty::Bool,
        )
    }
}

/// What the values an output carries by name are, in the words a refusal
/// names them in: the fields of a send's data, or the arguments of a call of
/// the host (docs/adr/0214, the amendment of 2026-12-14).
struct Carried<'w> {
    /// What one of them is (`field`, `argument`).
    noun: &'w str,
    /// What holds them all: the data an event carries, the call of an
    /// operation.
    whole: &'w str,
    /// What one is named of where it is held to a value it cannot equal.
    owner: &'w str,
}

/// Each of `named`, a value of `record` by its name, held equal to the
/// expression written for it: a value `declared` gives the kind of, read at
/// that kind (`Ty::of_held`) and compared as a condition compares a value of
/// that kind (`document_model::compare_terms`), the expression read as the
/// other side of a comparison is (`document_model::translate_against`), which
/// `values` reads (docs/adr/0214, the amendment of 2026-12-11, D20).
fn held_to<S: Scope<Var = Tla>>(
    record: &str,
    declared: &[(String, Held)],
    named: &[(String, Expr)],
    carried: &Carried<'_>,
    values: &mut S,
) -> Result<Vec<String>, String> {
    let mut holds = Vec::with_capacity(named.len());
    for (name, value) in named {
        let Some((_, held)) = declared.iter().find(|(known, _)| known == name) else {
            return Err(format!(
                "`{name}` is no {} of {}",
                carried.noun, carried.whole
            ));
        };
        let read = reads(Tla::atom(format!("{record}.{name}")), Ty::of_held(held));
        let equal = document_model::translate_against(value, &read.ty, values)
            .and_then(|given| document_model::compare_terms(Comparison::Equal, read, given, values))
            .map_err(|why| format!("the {} `{name}` of {}: {why}", carried.noun, carried.owner))?;
        holds.push(equal.term.written().operand());
    }
    Ok(holds)
}

/// What a `sent()` is written with: where the send goes, its event, and the
/// fields its data must have, each with the expression written for it.
type SentArguments<'a> = (&'a str, &'a str, &'a [(String, Expr)]);

/// The arguments of `sent('<destination>', '<event>')`, with the fields the
/// event's data must have after them where the condition names any
/// (docs/adr/0214, D4).
fn sent_arguments(args: &[Expr]) -> Result<SentArguments<'_>, String> {
    const TAKES: &str = "sent() takes where a send goes and its event, each written as a \
                         string, and after them the fields its data must have, written as \
                         an object";
    let no_fields: &[(String, Expr)] = &[];
    match args {
        [Expr {
            kind: ExprKind::Str(destination),
            ..
        }, Expr {
            kind: ExprKind::Str(event),
            ..
        }] => Ok((destination.as_str(), event.as_str(), no_fields)),
        [Expr {
            kind: ExprKind::Str(destination),
            ..
        }, Expr {
            kind: ExprKind::Str(event),
            ..
        }, Expr {
            kind: ExprKind::Object(fields),
            ..
        }] => Ok((destination.as_str(), event.as_str(), fields.as_slice())),
        _ => Err(TAKES.to_string()),
    }
}

/// What a `called()` is written with: the operation of the host, and the
/// arguments its call must carry, each with the expression written for it.
type CalledArguments<'a> = (&'a str, &'a [(String, Expr)]);

/// The arguments of `called('<operation>')`, with the arguments the call must
/// carry after it where the condition names any (docs/adr/0214, the amendment
/// of 2026-12-14).
fn called_arguments(args: &[Expr]) -> Result<CalledArguments<'_>, String> {
    const TAKES: &str = "called() takes the name of an operation of the host, written as a \
                         string, and after it the arguments its call must carry, written as an \
                         object";
    let no_arguments: &[(String, Expr)] = &[];
    match args {
        [Expr {
            kind: ExprKind::Str(operation),
            ..
        }] => Ok((operation.as_str(), no_arguments)),
        [Expr {
            kind: ExprKind::Str(operation),
            ..
        }, Expr {
            kind: ExprKind::Object(arguments),
            ..
        }] => Ok((operation.as_str(), arguments.as_slice())),
        _ => Err(TAKES.to_string()),
    }
}

/// The one state id `args` holds, as a string literal.
fn state_argument(args: &[Expr]) -> Result<&str, String> {
    match args {
        [Expr {
            kind: ExprKind::Str(state),
            ..
        }] => Ok(state.as_str()),
        _ => Err("In() takes one state id, written as a string".to_string()),
    }
}

/// The name of the event `event` holds, as the value of the event of that
/// name that carries nothing, which is what an event's name written in a
/// condition is ([`event_name`]). An event that carries data is the variant
/// of its name over that data, so it is read by its tag: read whole, it would
/// equal no name, and a condition of its name would say nothing of it. Where
/// the events carry their origin, the value is of none (docs/adr/0214, the
/// amendment of 2026-12-09, S13).
fn named_alone(event: &str, carriage: Carriage) -> Tla {
    Tla::atom(format!(
        "Variant(VariantTag({event}), {})",
        carriage.value("UNIT", NO_ORIGIN)
    ))
}

/// The string literal `text` of a condition, an event's name, as the value
/// of that event, carried as the machine's events are.
fn event_name(text: &str, carriage: Carriage) -> Result<Typed<Tla>, String> {
    if text.split('.').any(str::is_empty) || !printable(text) || text.contains(' ') {
        return Err(format!(
            "'{text}' is no event name: tokens of printable characters separated by single \
             dots"
        ));
    }
    Ok(reads(Tla::atom(carriage.event(text)), Ty::Name))
}

/// Collects every refusal: a construct with no translation, and a property
/// refused for what it says.
struct Writer {
    refusals: Vec<String>,
    refused: Vec<String>,
    integers: bool,
    /// Each member of a JSON object of no schema a condition reads.
    member_reads: BTreeSet<MemberRead>,
}

/// Whose a condition is: a guarantee's, of what the machine's user sees
/// (docs/adr/0115, D15), or an invariant's, of the machine's own state (D16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whose {
    Guarantee,
    Invariant,
}

impl Whose {
    /// What a condition of it is read over; `previous`: whether a
    /// guarantee's may read the observation before (`<sce:step>`).
    fn reading(self, previous: bool) -> Reading {
        match self {
            Whose::Guarantee => Reading::Observation {
                previous_allowed: previous,
                inside_previous: false,
            },
            Whose::Invariant => Reading::Invariant,
        }
    }

    /// The element it is written as, `form` a guarantee's.
    fn element(self, form: &PropertyForm) -> &'static str {
        match self {
            Whose::Guarantee => form.element(),
            Whose::Invariant => "invariant",
        }
    }
}

/// What a guarantee of the order of sends compares that is held nowhere it
/// is read, from its first condition (docs/adr/0214, D16).
type UnheldOf<'h> = &'h mut dyn FnMut(&Expr) -> Vec<String>;

/// How a property is stated ([`Writer::stated`]): whose it is; whether its
/// search has a bound, so that a progress guarantee is written such that a
/// behaviour that ends at the bound cannot break it; and, for a guarantee of
/// the order of sends, what of its counts it is read where none is held.
struct How<'h> {
    whose: Whose,
    bounded: bool,
    order: Option<UnheldOf<'h>>,
}

impl Writer {
    /// `property` stated as the operator `operator` in `statements`, with
    /// each part of it made stronger in turn, and its conditions as written;
    /// or `None` with its refusal recorded. `how` says whose it is and how
    /// it is stated.
    fn stated(
        &mut self,
        world: &World<'_>,
        statements: &mut Statements,
        property: &Property,
        operator: String,
        how: How<'_>,
    ) -> Option<(Guarantee, Vec<String>)> {
        let How {
            whose,
            bounded,
            order,
        } = how;
        let form = &property.form;
        let place = format!("`{}` (<sce:{}>)", property.req, whose.element(form));
        let slots = self.slots(world, &place, form, whose)?;
        let parts: usize = slots.iter().map(|slot| slot.atoms.len()).sum();
        if parts == 0 {
            self.refused.push(format!(
                "{place}: its condition reads nothing of the machine, so it passes for nothing"
            ));
            return None;
        }
        let judged = Judged::of(form);
        let escape = bounded && judged == Judged::Temporal;
        let texts: Vec<String> = slots.iter().map(|slot| slot.text.clone()).collect();
        // docs/adr/0214, D16: the counts a guarantee of the order of sends
        // compares that are held nowhere it is read.
        let unheld = order.map(|unheld_of| unheld_of(&slots[0].expr));
        // Each condition of one machine's property is of its observation.
        let made = vec!["obs.made".to_string(); texts.len()];
        let over = Over {
            made: &made,
            before: "before.observation.made",
            bound: escape.then_some(BOUND_REACHED),
        };
        let written = |texts: &[String]| match &unheld {
            Some(unheld) => at_each_send(&texts[0], unheld),
            None => formula(form, texts, &over),
        };
        statements.define(
            &operator,
            format!(
                "\\* {}\n{operator} ==\n    {}\n\n",
                property.req,
                written(&texts)
            ),
        );
        let witness = (judged == Judged::Possible).then(|| {
            let name = format!("{operator}Unseen");
            statements.define(&name, format!("{name} == ~{operator}\n\n"));
            name
        });
        // docs/adr/0115, D9, the amendment of 2026-12-11: the condition a
        // possibility is asked from, a predicate of the state of its own.
        let asked = asked_from(form);
        let from = asked.then(|| {
            let name = format!("{operator}From");
            statements.define(
                &name,
                format!("{name} ==\n    {}\n\n", condition_asked_from(&texts, &over)),
            );
            name
        });
        let mut strengthened = Vec::new();
        let mut number = 0usize;
        for (index, slot) in slots.iter().enumerate() {
            for (atom_at, atom) in slot.atoms.iter().enumerate() {
                number += 1;
                let stronger = strengthen(&slot.expr, atom_at, slot.positive);
                let reading = whose.reading(slot.previous);
                let Some(text) = self.condition(world, &place, &stronger, reading) else {
                    continue;
                };
                let mut replaced = texts.clone();
                replaced[index] = text;
                let name = format!("{operator}Stronger{number}");
                statements.define(&name, format!("{name} ==\n    {}\n\n", written(&replaced)));
                // A part of the condition it is asked from makes a condition of
                // its own; a part of its `cond` keeps the guarantee's.
                let from = if asked && index == texts.len() - 1 {
                    let from = format!("{name}From");
                    statements.define(
                        &from,
                        format!(
                            "{from} ==\n    {}\n\n",
                            condition_asked_from(&replaced, &over)
                        ),
                    );
                    Some(from)
                } else {
                    from.clone()
                };
                strengthened.push(Strengthened {
                    part: atom.part.clone(),
                    by: !atom.positive,
                    operator: name,
                    from,
                });
            }
        }
        Some((
            Guarantee {
                req: property.req.clone(),
                form: whose.element(form),
                judged,
                operator,
                strengthened,
                witness,
                from,
                escape: escape.then_some(BOUND_REACHED),
            },
            texts,
        ))
    }

    /// The conditions of a property in `form`, each translated, in the
    /// order [`formula`] reads them, or `None` with each refusal recorded.
    fn slots(
        &mut self,
        world: &World<'_>,
        place: &str,
        form: &PropertyForm,
        whose: Whose,
    ) -> Option<Vec<Slot>> {
        let written = conditions(form);
        let mut slots = Vec::with_capacity(written.len());
        let mut whole = true;
        for (source, positive, previous) in written {
            let trimmed = source.trim();
            let expr = match parse_expression(trimmed) {
                Ok(expr) => expr,
                Err(refusal) => {
                    self.refusals
                        .push(format!("{place}: `{trimmed}`: {refusal}"));
                    whole = false;
                    continue;
                }
            };
            let Some(text) = self.condition(world, place, &expr, whose.reading(previous)) else {
                whole = false;
                continue;
            };
            let mut found = Vec::new();
            atoms(&expr, trimmed, positive, &mut found);
            slots.push(Slot {
                expr,
                text,
                positive,
                previous,
                atoms: found,
            });
        }
        whole.then_some(slots)
    }

    /// `expr`, a condition of a property, read as `reading` says, or `None`
    /// with its refusal recorded.
    fn condition(
        &mut self,
        world: &World<'_>,
        place: &str,
        expr: &Expr,
        reading: Reading,
    ) -> Option<String> {
        let mut scope = PropertyScope {
            world,
            reading,
            about_machine: Vec::new(),
            integers: false,
            prophecies: None,
            undeclared: Vec::new(),
            outputs_read: 0,
            member_reads: BTreeSet::new(),
        };
        let translated = document_model::translate(expr, &mut scope);
        self.integers |= scope.integers;
        self.member_reads.append(&mut scope.member_reads);
        self.boolean(place, translated)
    }

    /// `cond`, a condition of an assumption, over the event that comes
    /// (`e`), or `None` with its refusal recorded: as an assumption about the
    /// machine itself where it reads what the machine decides.
    fn arrival(&mut self, world: &World<'_>, place: &str, cond: &str) -> Option<String> {
        let trimmed = cond.trim();
        let expr = match parse_expression(trimmed) {
            Ok(expr) => expr,
            Err(refusal) => {
                self.refusals
                    .push(format!("{place}: `{trimmed}`: {refusal}"));
                return None;
            }
        };
        let mut scope = PropertyScope {
            world,
            reading: Reading::Arrival,
            about_machine: Vec::new(),
            integers: false,
            prophecies: None,
            undeclared: Vec::new(),
            outputs_read: 0,
            member_reads: BTreeSet::new(),
        };
        let translated = document_model::translate(&expr, &mut scope);
        self.integers |= scope.integers;
        self.member_reads.append(&mut scope.member_reads);
        if !scope.about_machine.is_empty() {
            self.refused.push(format!(
                "{place}: an assumption about the machine itself: it reads {}, and an \
                 assumption is of what the environment does, the event that comes \
                 (_event.name), never of what the machine decides",
                scope.about_machine.join(", ")
            ));
            return None;
        }
        self.boolean(place, translated)
    }

    /// A condition's translation as a boolean, or `None` with why recorded.
    fn boolean(&mut self, place: &str, translated: Result<Typed<Tla>, String>) -> Option<String> {
        match translated {
            // Unbracketed: every formula brackets each condition it holds.
            Ok(typed) if typed.ty == Ty::Bool => Some(typed.term.written().text),
            Ok(typed) => {
                self.refusals
                    .push(format!("{place}: a condition that is {}", typed.ty.word()));
                None
            }
            Err(why) => {
                self.refusals.push(format!("{place}: {why}"));
                None
            }
        }
    }
}

/// What a condition is read over.
#[derive(Debug, Clone, Copy)]
enum Reading {
    /// The last observation, and the one before where `previous_allowed`.
    Observation {
        previous_allowed: bool,
        inside_previous: bool,
    },
    /// The event that comes from outside, `e`.
    Arrival,
    /// A map of a refinement (docs/adr/0156, D6): the last observation, with
    /// every `<data>` of the machine whether it publishes it or not, since a
    /// refinement mapping is a function of the whole state.
    Mapping,
    /// The map of a constant of a promise, which reads nothing of the
    /// machine.
    Constant,
    /// An invariant of the machine's own state (docs/adr/0115, D16): the
    /// last observation's states and every `<data>` of the machine, whether
    /// it publishes it or not, and nothing of its event, its sends, the
    /// observation before or an observer.
    Invariant,
}

/// A property's condition, as [`document_model::translate`] reads it.
struct PropertyScope<'a> {
    world: &'a World<'a>,
    reading: Reading,
    /// What an assumption, or a constant's map, read of the machine, each as
    /// written.
    about_machine: Vec<String>,
    integers: bool,
    /// The prophecies a map may read, by their ids; `None` where nothing
    /// reads one.
    prophecies: Option<&'a [String]>,
    /// Each prophecy read that is not among `prophecies`.
    undeclared: Vec<String>,
    /// How many outputs the condition has read, by `sent()` and
    /// `called()`: each binds a name of its own, since one may stand in a
    /// field of another.
    outputs_read: usize,
    /// Each member of a JSON object of no schema it reads
    /// ([`super::json_object::unexplored`]).
    member_reads: BTreeSet<MemberRead>,
}

/// Why `previous()` is refused in a condition of another form than
/// `<sce:step>`.
const PREVIOUS_OF_A_STEP: &str =
    "previous() reads the observation before, which only an <sce:step> condition reads";

/// Why `previous()` is refused inside `previous()`.
const PREVIOUS_INSIDE_PREVIOUS: &str = "previous() inside previous(), which has no translation: \
                                        only the observation before the last one is kept";

/// Why `previous()` is refused with no argument, or with several.
const PREVIOUS_TAKES_ONE: &str = "previous() takes one expression";

/// Why an invariant reads none of `what` (docs/adr/0115, D16).
fn beyond_a_state(what: &str) -> String {
    format!(
        "{what} in an invariant, which reads the machine's states and its <data> alone: what \
         came before or around a state is a guarantee's to read"
    )
}

/// What a refusal of a condition says where an assumption reads the machine:
/// the assumption is then refused as one about the machine itself, which
/// names what it read, and this text is not shown.
const OF_THE_MACHINE: &str = "reads the machine";

impl<'a> PropertyScope<'a> {
    /// The record of the observation read, and of the observers then.
    fn records(&self) -> (&'static str, &'static str) {
        match self.reading {
            Reading::Observation {
                inside_previous: true,
                ..
            } => ("before.observation", "before.observers"),
            _ => ("obs", "observers"),
        }
    }

    /// Whether an invariant is read, which reads nothing but the machine's
    /// states and its `<data>` (docs/adr/0115, D16): `what` is then
    /// refused.
    fn of_a_state_alone(&self, what: &str) -> Result<(), String> {
        match self.reading {
            Reading::Invariant => Err(beyond_a_state(what)),
            _ => Ok(()),
        }
    }

    /// Whether an assumption or a constant's map is read, which may read
    /// nothing of the machine: `what` is then recorded.
    fn of_the_machine(&mut self, what: String) -> bool {
        if matches!(self.reading, Reading::Arrival | Reading::Constant) {
            self.about_machine.push(what);
            true
        } else {
            false
        }
    }

    /// The observer named `id`, by its number, and its facts.
    fn observer(&self, id: &str) -> Option<(usize, &'a Facts)> {
        let observers: &'a [(String, Facts)] = self.world.observers;
        observers
            .iter()
            .position(|(name, _)| name == id)
            .map(|at| (at + 1, &observers[at].1))
    }

    /// The machine's observation as the condition reads it now: the last,
    /// or the one before inside `previous()`.
    fn observed(&self) -> Observed<'a> {
        let (record, _) = self.records();
        Observed {
            world: self.world,
            record,
            whose: "the machine",
        }
    }

    /// `In('<state>')`: whether the observation read holds the state.
    fn in_state(&mut self, args: &[Expr]) -> Result<Typed<Tla>, String> {
        let state = state_argument(args)?;
        if self.of_the_machine(format!("In('{state}')")) {
            return Err(OF_THE_MACHINE.to_string());
        }
        self.observed().state(state)
    }

    /// `Alias.name`, a variant of an enum the machine imports under `alias`
    /// (docs/adr/0156, D17), written as the model writes a value of the enum,
    /// its variant's name; none where `alias` names an observer or a
    /// `<data>` of the machine, or no enum it imports.
    fn variant(&self, alias: &str, name: &str) -> Option<Result<Typed<Tla>, String>> {
        let facts = self.world.facts;
        if self.observer(alias).is_some() || facts.data.iter().any(|(id, _)| id == alias) {
            return None;
        }
        facts
            .enums
            .get(alias)
            .map(|held| variant_read(alias, held, name))
    }

    /// Whether `object` is the machine itself, by the name a deployment
    /// gives it (docs/adr/0214, D9).
    fn is_the_machine(&self, object: &Expr) -> bool {
        matches!(&object.kind, ExprKind::Ident(id) if self.world.named == Some(id.as_str()))
    }

    /// `sent('<destination>', '<event>')`, with the fields the event's data
    /// must have after them where the condition names any (docs/adr/0214,
    /// D4): whether the macrostep the observation ends told such a send out
    /// of the session ([`Observed::sent`]).
    fn sent(&mut self, args: &[Expr]) -> Result<Typed<Tla>, String> {
        self.of_a_state_alone("sent()")?;
        let arguments = sent_arguments(args)?;
        let (destination, event, _) = arguments;
        if self.of_the_machine(format!("sent('{destination}', '{event}')")) {
            return Err(OF_THE_MACHINE.to_string());
        }
        let observed = self.observed();
        self.outputs_read += 1;
        let bound = format!("sentOut{}", self.outputs_read);
        observed.sent(arguments, &bound, self)
    }

    /// `called('<operation>')`, with the arguments its call must carry after
    /// it where the condition names any (docs/adr/0214, the amendment of
    /// 2026-12-14): whether a step of the macrostep the observation ends
    /// called that operation of the host ([`Observed::called`]).
    fn called(&mut self, args: &[Expr]) -> Result<Typed<Tla>, String> {
        self.of_a_state_alone("called()")?;
        let arguments = called_arguments(args)?;
        let (operation, _) = arguments;
        if self.of_the_machine(format!("called('{operation}')")) {
            return Err(OF_THE_MACHINE.to_string());
        }
        let observed = self.observed();
        self.outputs_read += 1;
        let bound = format!("calledOut{}", self.outputs_read);
        observed.called(arguments, &bound, self)
    }
}

impl PropertyScope<'_> {
    /// `sentCount('<destination>', '<event>')` or `cameCount('<event>')`
    /// (docs/adr/0214, D12): how many sends of that event to that
    /// destination the machine has made, or how many events of that name
    /// came to it, read where an event comes before it is counted and where
    /// a macrostep is observed as it began.
    fn count(&mut self, name: &str, args: &[Expr]) -> Result<Typed<Tla>, String> {
        let arrival = match self.reading {
            Reading::Arrival => true,
            Reading::Observation {
                inside_previous: false,
                ..
            } => false,
            // An invariant reads the machine's states and its <data> alone
            // (docs/adr/0115, D16), and a count is of what crossed it.
            Reading::Invariant => return Err(beyond_a_state(&format!("{name}()"))),
            Reading::Observation { .. } | Reading::Mapping | Reading::Constant => {
                return Err(COUNT_NOT_READ.to_string())
            }
        };
        let Some(counted) = self.world.counted else {
            return Err(COUNT_NOT_READ.to_string());
        };
        self.integers = true;
        if name == SENT_COUNT {
            let [Expr {
                kind: ExprKind::Str(destination),
                ..
            }, Expr {
                kind: ExprKind::Str(event),
                ..
            }] = args
            else {
                return Err(
                    "sentCount() takes where a send goes and its event, each written \
                            as a string"
                        .to_string(),
                );
            };
            let (destination, event) = (destination.as_str(), event.as_str());
            let made = self
                .world
                .sends
                .iter()
                .any(|sent| sent.destination() == destination && sent.event == event);
            if !made {
                return Err(format!(
                    "the machine makes no send of `{event}` to `{destination}`, so \
                     sentCount() of it counts nothing"
                ));
            }
            let at = counted.borrow_mut().sent_at(destination, event);
            return Ok(reads(
                Tla::atom(format!("{}[{at}]", self.world.sent_counts)),
                Ty::Int,
            ));
        }
        let [Expr {
            kind: ExprKind::Str(event),
            ..
        }] = args
        else {
            return Err("cameCount() takes the name of an event, written as a string".to_string());
        };
        event_name(event, self.world.carriage)?;
        let at = counted.borrow_mut().came_at(event);
        let held = if arrival { "cameSoFar" } else { "cameBefore" };
        Ok(reads(Tla::atom(format!("{held}[{at}]")), Ty::Int))
    }
}

/// What a property's condition reads, written as TLA+, and its type.
fn reads(tla: Tla, ty: Ty) -> Typed<Tla> {
    Typed::new(Term::Var(tla), ty)
}

/// The string `text` compared with a value of the type `against`: a text
/// where `against` is one, itself or as an optional value, in the form the
/// model holds a text, its code points (docs/adr/0156, D17); none where it
/// is no text, and the string is then read as the scope reads any other.
fn text_literal(text: &str, against: &Ty) -> Option<Typed<Tla>> {
    let texts = match against {
        Ty::Value(Held::Text { .. }) => true,
        Ty::Value(Held::Optional(inner)) => matches!(**inner, Held::Text { .. }),
        _ => false,
    };
    texts.then(|| {
        let bound = u32::try_from(text.len()).unwrap_or(u32::MAX);
        reads(
            Tla::atom(static_terms::code_points(text)),
            Ty::Value(Held::Text { bound }),
        )
    })
}

/// The kind of a value of type `ty` as the model's computation reads it
/// (docs/adr/0156, D17), or none for an event name, which is no value of
/// the data, and for `null`, which is of the kind it is compared with. An
/// integer a condition computes is placed at no width, and a comparison
/// reads no width of it.
fn kind_of(ty: &Ty) -> Option<Held> {
    match ty {
        Ty::Int => Some(Held::Integer(Width {
            signed: true,
            bits: 64,
        })),
        Ty::Bool => Some(Held::Boolean),
        Ty::Value(held) => Some(held.clone()),
        Ty::Name | Ty::Absent => None,
    }
}

/// Whether a value of the kind `l` and one of `r` are compared as values of
/// one type, `l_literal` and `r_literal` whether each is an integer written
/// as a literal: of one type as the model writes it and of one enum where
/// each is a value of one, an optional value with a value of the kind it
/// holds, a value of an enum with a literal, the variant it carries
/// (docs/adr/0055; docs/adr/0156, D17), and a decimal with a decimal of any
/// scale and with an integer.
fn kinds_meet(l: &Held, l_literal: bool, r: &Held, r_literal: bool) -> bool {
    match (l, r) {
        (Held::Optional(l), Held::Optional(r)) => kinds_meet(l, false, r, false),
        (Held::Optional(l), r) => kinds_meet(l, false, r, r_literal),
        (l, Held::Optional(r)) => kinds_meet(l, l_literal, r, false),
        (Held::Enum { .. }, Held::Integer(_)) => r_literal,
        (Held::Integer(_), Held::Enum { .. }) => l_literal,
        // docs/adr/0162, D2: by the numbers they are, whatever scale each is
        // held at, and an integer is a decimal of no fraction digits.
        (Held::Decimal(_), Held::Decimal(_) | Held::Integer(_))
        | (Held::Integer(_), Held::Decimal(_)) => true,
        (l, r) => document_model::same_one_value(l, r),
    }
}

/// The relation of the model's computation that `op` is.
fn relation_of(op: Comparison) -> Relation {
    match op {
        Comparison::Equal => Relation::Equal,
        Comparison::NotEqual => Relation::NotEqual,
        Comparison::Less => Relation::Less,
        Comparison::Greater => Relation::Greater,
        Comparison::LessOrEqual => Relation::LessOrEqual,
        Comparison::GreaterOrEqual => Relation::GreaterOrEqual,
    }
}

/// A side of a comparison as the model's computation reads it: a literal as
/// itself, and every other value as the term the condition reads it by,
/// with its kind.
fn computed(side: Typed<Tla>, kind: Held) -> Computation {
    match side.term {
        Term::Int(value) => Computation::Integer(i128::from(value)),
        Term::Bool(value) => Computation::Boolean(value),
        term => Computation::Local {
            term: term.written().operand(),
            held: kind,
        },
    }
}

/// `computation`, which reads nothing but terms a condition has read
/// already, written as the model writes the document's own
/// (`super::static_terms`), as an atom. A computation that may fail is
/// refused: a condition that fails would be neither true nor false
/// (docs/adr/0115, D15).
fn written_value(computation: &Computation) -> Result<Tla, String> {
    let mut fresh = 0;
    let printed = Printer::new(DOCUMENT_PREFIX, &mut fresh).print(
        computation,
        At {
            data: "data",
            conf: "conf",
        },
    );
    if printed.answer {
        return Err(
            "a computation that may fail, which a condition does not hold: it would be \
             neither true nor false"
                .to_string(),
        );
    }
    Ok(Tla::atom(printed.text))
}

/// `l` compared with `r` by `op`, where either is a value of a `sce-static`
/// machine beyond the integers and the booleans (docs/adr/0156, D17):
/// computed as the model computes a comparison of the machine's own
/// ([`static_terms::compare_read`]) and written as it writes one, so a
/// property reads each value in the one form the model holds it in.
fn compared(op: Comparison, l: Typed<Tla>, r: Typed<Tla>) -> Result<Typed<Tla>, String> {
    let unlike = || {
        format!(
            "compares {} with {}, which are of no one type",
            l.ty.word(),
            r.ty.word()
        )
    };
    let (l_value, r_value) = if l.ty == Ty::Absent || r.ty == Ty::Absent {
        // docs/adr/0055: `null` is the absent value of the optional value
        // it is compared with, and of no other.
        let optional = |side: &Typed<Tla>| matches!(side.ty, Ty::Value(Held::Optional(_)));
        if !(optional(&l) || optional(&r)) {
            return Err(unlike());
        }
        let side = |typed: Typed<Tla>| match kind_of(&typed.ty) {
            Some(kind) => computed(typed, kind),
            None => Computation::Absent,
        };
        (side(l), side(r))
    } else {
        let (Some(l_kind), Some(r_kind)) = (kind_of(&l.ty), kind_of(&r.ty)) else {
            return Err(unlike());
        };
        let literal = |side: &Typed<Tla>| matches!(side.term, Term::Int(_));
        if !kinds_meet(&l_kind, literal(&l), &r_kind, literal(&r)) {
            return Err(unlike());
        }
        (computed(l, l_kind), computed(r, r_kind))
    };
    let computation = static_terms::compare_read(relation_of(op), l_value, r_value)?;
    written_value(&computation).map(|tla| reads(tla, Ty::Bool))
}

/// `Alias.name`, a variant of the enum `held` imported under `alias`
/// (docs/adr/0156, D17), written as the model writes a value of the enum,
/// its variant's name.
fn variant_read(alias: &str, held: &Held, name: &str) -> Result<Typed<Tla>, String> {
    let declared = match held {
        Held::Enum { variants, .. } => variants.iter().any(|(known, _)| known == name),
        _ => false,
    };
    if !declared {
        return Err(format!("`{alias}.{name}` is no variant of the enum"));
    }
    written_value(&Computation::Variant {
        alias: alias.to_string(),
        name: name.to_string(),
    })
    .map(|tla| reads(tla, Ty::Value(held.clone())))
}

/// `null` compared with a value of the type `against` (docs/adr/0055): the
/// absent value of an optional value, and of nothing else.
fn absent(against: &Ty) -> Result<Typed<Tla>, String> {
    match against {
        Ty::Value(Held::Optional(_)) => Ok(reads(Tla::atom("Absent".to_string()), Ty::Absent)),
        other => Err(format!(
            "compares {} with null, the absent value of an optional value alone",
            other.word()
        )),
    }
}

/// The field `field` of `read`, a record the model holds (docs/adr/0156,
/// D17), written as the model writes a field of a record of the machine's
/// own, of the type its kind is read as ([`Ty::of_held`]).
fn field_of(read: Typed<Tla>, field: &str) -> Result<Typed<Tla>, String> {
    let Ty::Value(Held::Record {
        alias,
        identity,
        fields,
    }) = &read.ty
    else {
        return Err(format!(
            "`.{field}` of {}, and a property reads a field of a record alone",
            read.ty.word()
        ));
    };
    let Some((_, kind)) = fields.iter().find(|(name, _)| name == field) else {
        return Err(format!("`{field}` is no field of the record `{alias}`"));
    };
    let ty = Ty::of_held(kind);
    let record = Computation::Local {
        term: read.term.written().operand(),
        held: Held::Record {
            alias: alias.clone(),
            identity: identity.clone(),
            fields: fields.clone(),
        },
    };
    written_value(&Computation::Field(Box::new(record), field.to_string()))
        .map(|tla| reads(tla, ty))
}

/// `len(v)` of a value a condition reads (docs/adr/0187, D1): the UTF-8
/// bytes of a text, the bytes of a byte string, and how many a list, a map
/// or a set holds, written as the model writes the length of a value of the
/// machine's own.
fn length<S: Scope<Var = Tla>>(args: &[Expr], scope: &mut S) -> Result<Typed<Tla>, String> {
    let [arg] = args else {
        return Err(static_terms::LEN_OF_OTHER_THAN_ONE.to_string());
    };
    let read = document_model::translate(arg, scope)?;
    let held = match read.ty {
        Ty::Value(
            held @ (Held::Text { .. }
            | Held::Bytes { .. }
            | Held::List { .. }
            | Held::Map { .. }
            | Held::Set { .. }),
        ) => held,
        _ => return Err(static_terms::LEN_OF_NO_LENGTH.to_string()),
    };
    let text = matches!(held, Held::Text { .. });
    let measured = Computation::Length {
        of: Box::new(Computation::Local {
            term: read.term.written().operand(),
            held,
        }),
        text,
    };
    written_value(&measured).map(|tla| reads(tla, Ty::Int))
}

/// `member(v, 'name')` of a JSON object of no schema a condition reads
/// (docs/adr/0163, "Amendment (2026-12-27)", V5), written as the model writes
/// the machine's own read of one, with what it reads. Of an `optional` object
/// it is absent where the object is, so `v !== null && member(v, 'name') ===
/// null` says of a condition what it says of the document, whose judge asks
/// for the first half.
fn json_member<S: Scope<Var = Tla>>(
    args: &[Expr],
    scope: &mut S,
) -> Result<(Typed<Tla>, MemberRead), String> {
    let refused = || static_terms::MEMBER_OF_NO_OBJECT.to_string();
    let [object, Expr {
        kind: ExprKind::Str(name),
        ..
    }] = args
    else {
        return Err(refused());
    };
    let read = document_model::translate(object, scope)?;
    let Ty::Value(held) = read.ty else {
        return Err(refused());
    };
    let value = Computation::Local {
        term: read.term.written().operand(),
        held: held.clone(),
    };
    let read = MemberRead {
        name: name.clone(),
        of: spoken(object),
        place: object_place(object, scope),
    };
    let member = |of: Computation, bytes: u32| Computation::JsonMember {
        of: Box::new(of),
        bytes,
        read: read.clone(),
    };
    let (bytes, computation) = match held {
        Held::JsonObject { bytes, .. } => (bytes, member(value, bytes)),
        Held::Optional(inner) => {
            let Held::JsonObject { bytes, .. } = *inner else {
                return Err(refused());
            };
            let present = Box::new(Computation::IsPresent(Box::new(value.clone())));
            let of = Computation::Value(Box::new(value));
            let read = Computation::Choose(
                present,
                Box::new(member(of, bytes)),
                Box::new(Computation::Absent),
            );
            (bytes, read)
        }
        _ => return Err(refused()),
    };
    let ty = Ty::Value(Held::Optional(Box::new(Held::Text { bound: bytes })));
    written_value(&computation).map(|tla| (reads(tla, ty), read))
}

/// `object` outside the `previous()` it stands in, if it stands in one: the
/// place it reads is the same.
fn outside_previous(object: &Expr) -> &Expr {
    match &object.kind {
        ExprKind::Call { callee, args } => match (&callee.kind, args.as_slice()) {
            (ExprKind::Ident(name), [argument]) if name == "previous" => outside_previous(argument),
            _ => object,
        },
        _ => object,
    }
}

/// Where the object the condition `object` reads stands: the field of a record
/// by the document that declares it, or a variable, by its own name or behind
/// the name of the machine that holds it.
fn object_place<S: Scope<Var = Tla>>(object: &Expr, scope: &mut S) -> Option<Place> {
    match &outside_previous(object).kind {
        ExprKind::Ident(id) => Some(Place::variable(id)),
        ExprKind::Member { object, property } => match document_model::translate(object, scope) {
            Ok(Typed {
                ty: Ty::Value(Held::Record { identity, .. }),
                ..
            }) => Some(Place::field(&identity, &property.text)),
            Ok(_) => None,
            Err(_) => Some(Place::variable(&property.text)),
        },
        _ => None,
    }
}

/// The machine whose `<data>` the condition `object` reads, or a field of
/// whose `<data>`, where a deployment names it.
fn machine_named(object: &Expr) -> Option<&str> {
    match &outside_previous(object).kind {
        ExprKind::Member { object, .. } => match &object.kind {
            ExprKind::Ident(name) => Some(name),
            _ => machine_named(object),
        },
        _ => None,
    }
}

/// The object the condition `object` reads, as the condition names it.
fn spoken(object: &Expr) -> String {
    let inner = outside_previous(object);
    match &inner.kind {
        ExprKind::Ident(id) => id.clone(),
        ExprKind::Member { object, property } => format!("{}.{}", spoken(object), property.text),
        _ => "a value".to_string(),
    }
}

impl Scope for PropertyScope<'_> {
    type Var = Tla;

    fn ident(&mut self, name: &str) -> Result<Typed<Tla>, String> {
        if self.of_the_machine(format!("`{name}`")) {
            return Err(OF_THE_MACHINE.to_string());
        }
        let unpublished = matches!(self.reading, Reading::Mapping | Reading::Invariant);
        self.observed().data(name, unpublished)
    }

    fn call(&mut self, callee: &Expr, args: &[Expr]) -> Result<Typed<Tla>, String> {
        match &callee.kind {
            ExprKind::Ident(name) if name == "In" => self.in_state(args),
            // docs/adr/0214, D9: the machine read by the name a deployment
            // gives it.
            ExprKind::Member { object, property }
                if self.is_the_machine(object)
                    && matches!(property.text.as_str(), "In" | "sent" | "called") =>
            {
                match property.text.as_str() {
                    "In" => self.in_state(args),
                    "sent" => self.sent(args),
                    _ => self.called(args),
                }
            }
            ExprKind::Ident(name) if name == "previous" => {
                let (previous_allowed, inside_previous) = match self.reading {
                    Reading::Observation {
                        previous_allowed,
                        inside_previous,
                    } => (previous_allowed, inside_previous),
                    Reading::Arrival | Reading::Constant => {
                        self.about_machine.push("previous(...)".to_string());
                        return Err(OF_THE_MACHINE.to_string());
                    }
                    Reading::Mapping => {
                        return Err("previous() in a map, which reads the observation it maps: \
                                    an observer holds what came before it"
                            .to_string())
                    }
                    Reading::Invariant => return Err(beyond_a_state("previous()")),
                };
                if !previous_allowed {
                    return Err(PREVIOUS_OF_A_STEP.to_string());
                }
                if inside_previous {
                    return Err(PREVIOUS_INSIDE_PREVIOUS.to_string());
                }
                let [argument] = args else {
                    return Err(PREVIOUS_TAKES_ONE.to_string());
                };
                self.reading = Reading::Observation {
                    previous_allowed,
                    inside_previous: true,
                };
                let translated = document_model::translate(argument, self);
                self.reading = Reading::Observation {
                    previous_allowed,
                    inside_previous: false,
                };
                translated
            }
            ExprKind::Member { object, property } if property.text == "In" => {
                let ExprKind::Ident(id) = &object.kind else {
                    return Err("a call of In() on what is no observer".to_string());
                };
                self.of_a_state_alone("an observer's In()")?;
                let state = state_argument(args)?;
                if self.of_the_machine(format!("{id}.In('{state}')")) {
                    return Err(OF_THE_MACHINE.to_string());
                }
                let Some((number, facts)) = self.observer(id) else {
                    return Err(format!("`{id}` is no observer of the properties"));
                };
                if !facts.states.iter().any(|known| known == state) {
                    return Err(format!("`{state}` is no state of the observer `{id}`"));
                }
                let (_, observers) = self.records();
                Ok(reads(
                    Tla {
                        text: format!("{} \\in {observers}[{number}].conf", tla_string(state)),
                        binding: Binding::Compound,
                    },
                    Ty::Bool,
                ))
            }
            ExprKind::Ident(name) if name == "prophecy" => {
                let [Expr {
                    kind: ExprKind::Str(id),
                    ..
                }] = args
                else {
                    return Err("prophecy() takes one prophecy id, written as a string".to_string());
                };
                let Some(declared) = self.prophecies else {
                    return Err("prophecy(), which only a map of a refinement reads".to_string());
                };
                if self.of_the_machine(format!("prophecy('{id}')")) {
                    return Err(OF_THE_MACHINE.to_string());
                }
                if !declared.iter().any(|known| known == id) {
                    self.undeclared.push(id.clone());
                    return Err(format!("`{id}` is no prophecy of the refinement"));
                }
                Ok(reads(Tla::atom(format!("prophecy_{id}")), Ty::Bool))
            }
            ExprKind::Ident(name) if name == "sent" => self.sent(args),
            ExprKind::Ident(name) if name == "called" => self.called(args),
            ExprKind::Ident(name) if name == SENT_COUNT || name == CAME_COUNT => {
                self.count(name, args)
            }
            ExprKind::Ident(name) if name == CALLED_COUNT => Err(CALLS_UNCOUNTED.to_string()),
            ExprKind::Ident(name) if name == "len" => length(args, self),
            ExprKind::Ident(name) if name == MEMBER_READ => {
                let (member, mut read) = json_member(args, self)?;
                // An observer's `<data>` is not the machine's of the same name,
                // and the exploration gives it no value.
                if let [object, ..] = args {
                    if let ExprKind::Member { object, .. } = &outside_previous(object).kind {
                        if matches!(&object.kind, ExprKind::Ident(id) if self.observer(id).is_some())
                        {
                            read.place = None;
                        }
                    }
                }
                self.member_reads.insert(read);
                Ok(member)
            }
            _ => Err(
                "a call other than In(), previous(), sent(), called(), sentCount(), cameCount(), \
                 prophecy(), len() and member(), which has no translation"
                    .to_string(),
            ),
        }
    }

    fn member(&mut self, object: &Expr, property: Option<&str>) -> Result<Typed<Tla>, String> {
        let ExprKind::Ident(name) = &object.kind else {
            let of_event = matches!(
                &object.kind,
                ExprKind::Member { object: inner, .. }
                    if matches!(&inner.kind, ExprKind::Ident(name) if name == "_event")
            );
            if of_event {
                return Err(
                    "a member of _event other than its name, which the observation does not hold"
                        .to_string(),
                );
            }
            // A field of a record read through another field, an observer's
            // `<data>` or `previous()` (`slot.owner.name`).
            let Some(field) = property else {
                return Err("a computed member, which has no translation".to_string());
            };
            let read = document_model::translate(object, self)?;
            return field_of(read, field);
        };
        match (name.as_str(), property) {
            ("_event", Some("name")) => match self.reading {
                Reading::Arrival => Ok(reads(named_alone("e", self.world.carriage), Ty::Name)),
                Reading::Constant => {
                    self.about_machine.push("_event.name".to_string());
                    Err(OF_THE_MACHINE.to_string())
                }
                Reading::Observation { .. } | Reading::Mapping => {
                    let (observation, _) = self.records();
                    Ok(reads(
                        named_alone(&format!("{observation}.event"), self.world.carriage),
                        Ty::Name,
                    ))
                }
                Reading::Invariant => Err(beyond_a_state("_event.name")),
            },
            ("_event", _) => Err(
                "a member of _event other than its name, which the observation does not hold"
                    .to_string(),
            ),
            // docs/adr/0214, D9: a `<data>` of the machine, read by the name
            // a deployment gives it.
            (_, Some(field)) if self.is_the_machine(object) => self.ident(field),
            (id, Some(field)) => {
                if let Some(variant) = self.variant(id, field) {
                    return variant;
                }
                // A field of a record the machine holds (`slot.number`).
                if self.observer(id).is_none()
                    && self.world.facts.data.iter().any(|(known, _)| known == id)
                {
                    let read = self.ident(id)?;
                    return field_of(read, field);
                }
                if self.of_the_machine(format!("{id}.{field}")) {
                    return Err(OF_THE_MACHINE.to_string());
                }
                if self.observer(id).is_some() {
                    self.of_a_state_alone("an observer's <data>")?;
                }
                let Some((number, facts)) = self.observer(id) else {
                    return Err(format!("`{id}` is no observer of the properties"));
                };
                let Some((_, ty)) = facts.data.iter().find(|(known, _)| known == field) else {
                    return Err(format!("`{field}` is no <data> of the observer `{id}`"));
                };
                let (_, observers) = self.records();
                Ok(reads(
                    Tla::atom(format!("{observers}[{number}].data.{field}")),
                    ty.clone(),
                ))
            }
            (_, None) => Err("a computed member, which has no translation".to_string()),
        }
    }

    fn string(&mut self, text: &str) -> Result<Typed<Tla>, String> {
        event_name(text, self.world.carriage)
    }

    fn literal(&mut self, text: &str, against: &Ty) -> Result<Typed<Tla>, String> {
        match text_literal(text, against) {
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
        compared(op, l, r)
    }

    fn null(&mut self, against: &Ty) -> Result<Typed<Tla>, String> {
        absent(against)
    }

    fn needs_integers(&mut self) {
        self.integers = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TURNSTILE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="ecmascript" name="turnstile" initial="locked">
        <datamodel><data id="coins" expr="0"/></datamodel>
        <state id="locked">
            <transition event="coin" target="unlocked">
                <assign location="coins" expr="coins + 1"/>
            </transition>
        </state>
        <state id="unlocked">
            <transition event="push" target="locked"/>
        </state>
    </scxml>"#;

    /// An observer that remembers whether a coin was taken since the last push.
    const SINCE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="null" name="since" initial="unpaid">
        <state id="unpaid"><transition event="coin" target="paid"/></state>
        <state id="paid"><transition event="push" target="unpaid"/></state>
    </scxml>"#;

    const EXPLORATION: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
            xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="exploration"
            name="turnstile_exploration">
        <sce:machine src="turnstile.scxml"/>
        <sce:outside most="3">
            <sce:event name="coin"/>
            <sce:event name="push"/>
        </sce:outside>
    </scxml>"#;

    fn statechart(text: &str, name: &str) -> Read<SCXMLModel> {
        let mut model = crate::parser::SCXMLParser::new()
            .parse_string(text, name)
            .expect("the statechart parses");
        crate::analyzer::analyze(&mut model, "");
        Read {
            path: PathBuf::from(format!("{name}.scxml")),
            text: text.to_string(),
            model,
        }
    }

    /// A document of the standard library is one document under every spelling
    /// of its name, named from any folder, and is read from the library. Red
    /// where its name is joined to the folder of the document that names it.
    #[test]
    fn a_document_of_the_library_is_one_wherever_it_is_named_from() {
        let named = beside(
            Path::new("formal/list_properties.scxml"),
            "sce:std/shared/record_list.scxml",
        );
        assert_eq!(named, Path::new("sce:std/shared/record_list.scxml"));
        assert!(same_file(
            &named,
            &beside(
                Path::new("deploy.yaml"),
                "sce:std/time/../shared/record_list.scxml"
            )
        ));
        assert!(!same_file(
            &named,
            Path::new("sce:std/shared/record_op.scxml")
        ));
        assert_eq!(
            read_text(&named).ok().as_deref(),
            crate::forge::stdlib::lookup(&named)
        );
    }

    fn forge(text: &str, name: &str) -> ForgeDocument {
        crate::forge::parser::parse_forge_with_imports(text, crate::DocumentLabel::symmetric(name))
            .expect("the document parses")
            .expect("a forge document")
            .document
    }

    /// The documents of a judgement: the turnstile, the properties whose body
    /// is `body`, observing with `since` when `observed`, and `exploration`.
    fn documents(body: &str, observed: bool, exploration: &str) -> Documents {
        let observer = if observed {
            r#"<sce:observer id="since" src="since.scxml"/>"#
        } else {
            ""
        };
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="turnstile_properties">
            <sce:machine src="turnstile.scxml"/>
            {observer}
            {body}
            </scxml>"#
        );
        let ForgeDocument::Properties(properties) = forge(&text, "turnstile_properties") else {
            panic!("a properties document");
        };
        let ForgeDocument::Exploration(explored) = forge(exploration, "turnstile_exploration")
        else {
            panic!("an exploration document");
        };
        let observers = if observed {
            vec![ReadObserver {
                id: "since".to_string(),
                document: statechart(SINCE, "since"),
            }]
        } else {
            Vec::new()
        };
        Documents {
            machine: statechart(TURNSTILE, "turnstile"),
            properties: Read {
                path: PathBuf::from("turnstile_properties.scxml"),
                text,
                model: properties,
            },
            observers,
            promise: None,
            exploration: Read {
                path: PathBuf::from("turnstile_exploration.scxml"),
                text: exploration.to_string(),
                model: explored,
            },
            deployed_as: None,
            children: Vec::new(),
        }
    }

    fn refusals_of(result: Result<PropertiesModule, FormalError>) -> (&'static str, Vec<String>) {
        match result {
            Err(FormalError::NoTranslation { refusals, .. }) => ("no-translation", refusals),
            Err(FormalError::PropertyRefused { refusals, .. }) => ("property-refused", refusals),
            Err(FormalError::Declaration { problems, .. }) => ("declaration", problems),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    const EVERY_FORM: &str = r#"<sce:assume>
            <sce:always req="ENV-1" cond="_event.name != 'kick'"/>
        </sce:assume>
        <sce:guarantee>
            <sce:always req="TURN-1" cond="!(In('locked') &amp;&amp; In('unlocked'))"/>
            <sce:step req="TURN-2" cond="coins &gt;= previous(coins)"/>
            <sce:leads-to req="TURN-3" from="In('unlocked')" to="In('locked')"/>
            <sce:possible req="TURN-4" cond="In('unlocked')"/>
            <sce:always req="TURN-5" cond="!In('unlocked') || since.In('paid')"/>
        </sce:guarantee>"#;

    /// docs/adr/0115, D15: `<sce:arrival when="settled"/>` is a form of its
    /// own, written only as an assumption. Turns red if it is read anywhere
    /// else (a guarantee, beside the blocks, an exploration), read without its
    /// moment or with another, read twice, or taken for a property of the five
    /// forms.
    #[test]
    fn the_arrival_is_read_only_in_an_assumption() {
        let properties = |body: &str| {
            format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                    xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                    name="turnstile_properties">
                <sce:machine src="turnstile.scxml"/>
                {body}
                </scxml>"#
            )
        };
        let guarantee =
            r#"<sce:guarantee><sce:always req="TURN-1" cond="!In('unlocked')"/></sce:guarantee>"#;
        let ForgeDocument::Properties(waits) = forge(
            &properties(&format!(
                r#"<sce:assume><sce:arrival when="settled"/></sce:assume>{guarantee}"#
            )),
            "turnstile_properties",
        ) else {
            panic!("a properties document");
        };
        assert!(waits.arrives_settled);
        assert!(
            waits.assumptions.is_empty(),
            "the arrival is no property of the five forms"
        );
        let ForgeDocument::Properties(counts) =
            forge(&properties(guarantee), "turnstile_properties")
        else {
            panic!("a properties document");
        };
        assert!(!counts.arrives_settled);
        let refused = [
            (
                properties(
                    r#"<sce:guarantee><sce:arrival when="settled"/><sce:always req="TURN-1" cond="!In('unlocked')"/></sce:guarantee>"#,
                ),
                "in a guarantee",
            ),
            (
                properties(&format!(r#"<sce:arrival when="settled"/>{guarantee}"#)),
                "beside the blocks",
            ),
            (
                properties(&format!(
                    r#"<sce:assume><sce:arrival/></sce:assume>{guarantee}"#
                )),
                "without its moment",
            ),
            (
                properties(&format!(
                    r#"<sce:assume><sce:arrival when="idle"/></sce:assume>{guarantee}"#
                )),
                "at another moment",
            ),
            (
                properties(&format!(
                    r#"<sce:assume><sce:arrival when="settled"/><sce:arrival when="settled"/></sce:assume>{guarantee}"#
                )),
                "twice",
            ),
            (
                EXPLORATION.replace(
                    "<sce:outside",
                    r#"<sce:arrival when="settled"/><sce:outside"#,
                ),
                "in an exploration",
            ),
        ];
        for (text, place) in refused {
            let parsed = crate::forge::parser::parse_forge_with_imports(
                &text,
                crate::DocumentLabel::symmetric("turnstile_properties"),
            );
            assert!(parsed.is_err(), "an arrival {place} must be refused");
        }
    }

    /// A properties document of the turnstile whose body is `body`.
    fn properties_text(body: &str) -> String {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="turnstile_properties">
            <sce:machine src="turnstile.scxml"/>
            {body}
            </scxml>"#
        )
    }

    /// docs/adr/0115, D16: an invariant is read apart from the guarantees,
    /// by its id and its condition as written, and a document that states
    /// one may guarantee nothing. Turns red if an invariant is dropped, read
    /// into the guarantees, or read with no id, an id that is no identifier,
    /// or an id a guarantee takes; or if a document of invariants alone is
    /// refused for guaranteeing nothing.
    #[test]
    fn an_invariant_is_read_apart_from_the_guarantees() {
        let invariant = r#"<sce:invariant id="paid_while_open" cond="coins >= 0"/>"#;
        let ForgeDocument::Properties(read) = forge(
            &properties_text(&format!(
                r#"<sce:guarantee><sce:always req="T-1" cond="In('locked')"/></sce:guarantee>
                {invariant}"#
            )),
            "turnstile_properties",
        ) else {
            panic!("a properties document");
        };
        let invariants: Vec<(&str, &str)> = read
            .invariants
            .iter()
            .map(|invariant| (invariant.id.as_str(), invariant.cond.as_str()))
            .collect();
        assert_eq!(invariants, [("paid_while_open", "coins >= 0")]);
        assert_eq!(read.guarantees.len(), 1);
        let ForgeDocument::Properties(alone) =
            forge(&properties_text(invariant), "turnstile_properties")
        else {
            panic!("a properties document");
        };
        assert!(alone.guarantees.is_empty());
        assert_eq!(alone.invariants.len(), 1);
        for (body, what, named) in [
            (
                r#"<sce:invariant cond="coins >= 0"/>"#.to_string(),
                "an invariant with no id",
                "<sce:invariant>",
            ),
            (
                r#"<sce:invariant id="paid-while-open" cond="coins >= 0"/>"#.to_string(),
                "an id that is no identifier",
                "an identifier a verdict names the invariant by",
            ),
            (
                format!(
                    r#"<sce:guarantee><sce:always req="paid_while_open" cond="In('locked')"/>
                    </sce:guarantee>{invariant}"#
                ),
                "an id a guarantee takes",
                "DuplicateId",
            ),
            (
                r#"<sce:invariant id="paid_while_open"/>"#.to_string(),
                "an invariant with no condition",
                "<sce:invariant>",
            ),
        ] {
            match crate::forge::parser::parse_forge_with_imports(
                &properties_text(&body),
                crate::DocumentLabel::symmetric("turnstile_properties"),
            ) {
                Err(refused) => {
                    let refused = format!("{refused:?}");
                    assert!(
                        refused.contains(named),
                        "{what} is refused for another reason: {refused}"
                    );
                }
                Ok(_) => panic!("{what} must be refused"),
            }
        }
    }

    /// docs/adr/0156, D6: a refinement is read with its promise, its
    /// specification, each map as written, its prophecies and its clauses,
    /// and a document that declares one may guarantee nothing more. Turns red
    /// if a map's cases or its otherwise are dropped or read out of order, if
    /// `value` is read as an expression, if a prophecy's `when` is lost, or
    /// if the guarantee stays required beside a refinement.
    #[test]
    fn a_refinement_is_read_as_written() {
        use crate::forge::model::RefinementValue;

        let text = properties_text(
            r#"<sce:refines req="REF-1" src="TurnstileService.tla" spec="Spec">
                <sce:map name="open">
                    <sce:case when="In('unlocked')" expr="true"/>
                    <sce:case when="In('locked')" value="shut"/>
                    <sce:otherwise expr="false"/>
                </sce:map>
                <sce:map name="paid" expr="coins"/>
                <sce:prophecy id="opening" predicts="In('unlocked')" when="_event.name == 'coin'"/>
                <sce:prophecy id="any" predicts="In('locked')"/>
                <sce:clause action="Pay"/>
            </sce:refines>"#,
        );
        let ForgeDocument::Properties(read) = forge(&text, "turnstile_properties") else {
            panic!("a properties document");
        };
        assert!(read.guarantees.is_empty());
        let refinement = read.refinement.expect("the refinement is read");
        assert_eq!(
            (
                refinement.req.as_str(),
                refinement.src.as_str(),
                refinement.spec.as_str()
            ),
            ("REF-1", "TurnstileService.tla", "Spec")
        );
        let names: Vec<&str> = refinement
            .maps
            .iter()
            .map(|map| map.name.as_str())
            .collect();
        assert_eq!(names, ["open", "paid"]);
        let open = &refinement.maps[0];
        let cases: Vec<(&str, &RefinementValue)> = open
            .cases
            .iter()
            .map(|case| (case.when.as_str(), &case.then))
            .collect();
        assert_eq!(
            cases,
            [
                ("In('unlocked')", &RefinementValue::Expr("true".to_string())),
                ("In('locked')", &RefinementValue::Text("shut".to_string())),
            ]
        );
        assert_eq!(open.otherwise, RefinementValue::Expr("false".to_string()));
        assert!(refinement.maps[1].cases.is_empty());
        assert_eq!(
            refinement.maps[1].otherwise,
            RefinementValue::Expr("coins".to_string())
        );
        let prophecies: Vec<(&str, &str, Option<&str>)> = refinement
            .prophecies
            .iter()
            .map(|p| (p.id.as_str(), p.predicts.as_str(), p.when.as_deref()))
            .collect();
        assert_eq!(
            prophecies,
            [
                ("opening", "In('unlocked')", Some("_event.name == 'coin'")),
                ("any", "In('locked')", None),
            ]
        );
        let clauses: Vec<&str> = refinement
            .clauses
            .iter()
            .map(|clause| clause.action.as_str())
            .collect();
        assert_eq!(clauses, ["Pay"]);
    }

    /// docs/adr/0156, D6: a refinement written outside its shape is refused
    /// by the parser, each with its own diagnostic. Turns red if any of these
    /// is taken: a second refinement, a req a property states, a map with
    /// two values, with a value and cases, with cases and no otherwise, an
    /// otherwise with no case or written twice, a case with no value, no map,
    /// a name that is no identifier, a name mapped twice, a prophecy or a
    /// clause declared twice, a missing spec; or a document with neither a
    /// guarantee nor a refinement.
    #[test]
    fn a_refinement_written_otherwise_is_refused() {
        let refines = |inner: &str| {
            format!(
                r#"<sce:refines req="REF-1" src="TurnstileService.tla" spec="Spec">{inner}</sce:refines>"#
            )
        };
        let paid = r#"<sce:map name="paid" expr="coins"/>"#;
        let guarantee =
            r#"<sce:guarantee><sce:always req="TURN-1" cond="!In('unlocked')"/></sce:guarantee>"#;
        let control = properties_text(&format!("{guarantee}{}", refines(paid)));
        assert!(
            crate::forge::parser::parse_forge_with_imports(
                &control,
                crate::DocumentLabel::symmetric("turnstile_properties"),
            )
            .is_ok(),
            "the control: a guarantee beside a refinement is taken"
        );
        let refused = [
            (
                format!("{}{}", refines(paid), refines(paid)),
                "a second refinement",
            ),
            (
                format!(
                    "{guarantee}{}",
                    refines(paid).replace(r#"req="REF-1""#, r#"req="TURN-1""#)
                ),
                "a req a property states",
            ),
            (
                refines(r#"<sce:map name="paid" expr="coins" value="0"/>"#),
                "a map with two values",
            ),
            (
                refines(
                    r#"<sce:map name="paid" expr="coins"><sce:case when="true" expr="1"/></sce:map>"#,
                ),
                "a map with a value and cases",
            ),
            (
                refines(r#"<sce:map name="paid"><sce:case when="true" expr="1"/></sce:map>"#),
                "cases with no otherwise",
            ),
            (
                refines(r#"<sce:map name="paid"><sce:otherwise expr="1"/></sce:map>"#),
                "an otherwise with no case",
            ),
            (
                refines(
                    r#"<sce:map name="paid"><sce:case when="true" expr="1"/><sce:otherwise expr="1"/><sce:otherwise expr="2"/></sce:map>"#,
                ),
                "two otherwise",
            ),
            (
                refines(
                    r#"<sce:map name="paid"><sce:case when="true"/><sce:otherwise expr="1"/></sce:map>"#,
                ),
                "a case with no value",
            ),
            (refines(""), "no map"),
            (
                refines(r#"<sce:map name="1paid" expr="coins"/>"#),
                "a name that is no identifier",
            ),
            (refines(&format!("{paid}{paid}")), "a name mapped twice"),
            (
                refines(&format!(
                    r#"{paid}<sce:prophecy id="p" predicts="true"/><sce:prophecy id="p" predicts="true"/>"#
                )),
                "a prophecy declared twice",
            ),
            (
                refines(&format!(
                    r#"{paid}<sce:clause action="Pay"/><sce:clause action="Pay"/>"#
                )),
                "a clause declared twice",
            ),
            (
                refines(paid).replace(r#" spec="Spec""#, ""),
                "a refinement with no spec",
            ),
            (String::new(), "neither a guarantee nor a refinement"),
        ];
        for (body, what) in refused {
            let parsed = crate::forge::parser::parse_forge_with_imports(
                &properties_text(&body),
                crate::DocumentLabel::symmetric("turnstile_properties"),
            );
            assert!(parsed.is_err(), "{what} must be refused");
        }
    }

    /// docs/adr/0115, D15: an exploration of properties that assume the
    /// environment waits names its events and no most. Turns red if `most` is
    /// required again, or if a written most stops being read.
    #[test]
    fn an_exploration_may_name_its_events_without_a_most() {
        let ForgeDocument::Exploration(open) = forge(
            &EXPLORATION.replace(r#"<sce:outside most="3">"#, "<sce:outside>"),
            "turnstile_exploration",
        ) else {
            panic!("an exploration document");
        };
        assert_eq!(open.most, None);
        assert_eq!(open.outside, ["coin", "push"]);
        let ForgeDocument::Exploration(counted) = forge(EXPLORATION, "turnstile_exploration")
        else {
            panic!("an exploration document");
        };
        assert_eq!(counted.most, Some(3));
    }

    /// docs/adr/0115, D15: an exploration names the data an event from
    /// outside may carry, the values a `<data>` the deployment supplies may
    /// hold and the values an input may hold, each a JSON value as written,
    /// and the records a payload a host verifies may read as, by the schema
    /// (docs/adr/0170, the amendment of 2026-12-09, item 9). Turns red if a
    /// value is dropped, read out of order or kept where it is no JSON value,
    /// or if a deployed or sampled `<data>` of no value, a schema of no
    /// record, or one named twice, is taken.
    #[test]
    fn an_exploration_names_the_values_the_environment_gives() {
        let valued = EXPLORATION
            .replace(
                r#"<sce:event name="coin"/>"#,
                r#"<sce:event name="coin"><sce:value>{"cents": 25}</sce:value>
                    <sce:value> {"frame": {"hex": "023e80"}} </sce:value></sce:event>"#,
            )
            .replace(
                "</sce:outside>",
                r#"</sce:outside>
                <sce:deployed data="limit"><sce:value>3</sce:value></sce:deployed>
                <sce:sampled data="ready"><sce:value>true</sce:value>
                    <sce:value>false</sce:value></sce:sampled>
                <sce:decoded schema="Note"><sce:value>{"serial": 7}</sce:value></sce:decoded>"#,
            );
        let ForgeDocument::Exploration(explored) = forge(&valued, "turnstile_exploration") else {
            panic!("an exploration document");
        };
        let named = |values: &[crate::forge::model::ExploredValues]| -> Vec<(String, Vec<String>)> {
            values
                .iter()
                .map(|held| (held.name.clone(), held.values.clone()))
                .collect()
        };
        assert_eq!(
            named(&explored.payloads),
            [(
                "coin".to_string(),
                vec![
                    r#"{"cents": 25}"#.to_string(),
                    r#"{"frame": {"hex": "023e80"}}"#.to_string()
                ]
            )]
        );
        assert_eq!(
            named(&explored.deployed),
            [("limit".to_string(), vec!["3".to_string()])]
        );
        assert_eq!(
            named(&explored.sampled),
            [(
                "ready".to_string(),
                vec!["true".to_string(), "false".to_string()]
            )]
        );
        assert_eq!(
            named(&explored.decoded),
            [("Note".to_string(), vec![r#"{"serial": 7}"#.to_string()])]
        );
        assert_eq!(explored.outside, ["coin", "push"]);
        for (text, what) in [
            (
                valued.replace("<sce:value>3</sce:value>", "<sce:value>{3}</sce:value>"),
                "a value that is no JSON value",
            ),
            (
                valued.replace(
                    r#"<sce:deployed data="limit"><sce:value>3</sce:value></sce:deployed>"#,
                    r#"<sce:deployed data="limit"/>"#,
                ),
                "a deployed <data> of no value",
            ),
            (
                valued.replace(
                    "</sce:sampled>",
                    r#"</sce:sampled><sce:sampled data="ready"><sce:value>true</sce:value></sce:sampled>"#,
                ),
                "a sampled <data> named twice",
            ),
            (
                valued.replace(
                    r#"<sce:decoded schema="Note"><sce:value>{"serial": 7}</sce:value></sce:decoded>"#,
                    r#"<sce:decoded schema="Note"/>"#,
                ),
                "a schema of no record",
            ),
            (
                valued.replace(
                    "</sce:decoded>",
                    r#"</sce:decoded><sce:decoded schema="Note"><sce:value>{}</sce:value></sce:decoded>"#,
                ),
                "a schema named twice",
            ),
        ] {
            let parsed = crate::forge::parser::parse_forge_with_imports(
                &text,
                crate::DocumentLabel::symmetric("turnstile_exploration"),
            );
            assert!(parsed.is_err(), "{what} must be refused");
        }
    }

    /// docs/adr/0261, D4: an exploration names what may come to each child
    /// session apart from what comes to the machine, by the path of the ids of
    /// the `<invoke>`s, with the most that come. Turns red if a child's events
    /// are read as the machine's or dropped, or if a path with an empty id, a
    /// child named twice, a child given no event, an origin, or a second
    /// `<sce:outside>` of the machine is taken.
    #[test]
    fn an_exploration_names_what_may_come_to_each_child() {
        let with =
            |child: &str| EXPLORATION.replace("</sce:outside>", &format!("</sce:outside>{child}"));
        let two = r#"<sce:outside invoke="list" most="1"><sce:event name="change">
                <sce:value>{"by": 2}</sce:value></sce:event></sce:outside>
            <sce:outside invoke="list/log"><sce:event name="entry"/></sce:outside>"#;
        let ForgeDocument::Exploration(explored) = forge(&with(two), "turnstile_exploration")
        else {
            panic!("an exploration document");
        };
        assert_eq!(explored.outside, ["coin", "push"]);
        assert_eq!(explored.most, Some(3));
        let children: Vec<(&str, Vec<&str>, Option<u32>, usize)> = explored
            .children
            .iter()
            .map(|child| {
                (
                    child.invoke.as_str(),
                    child.outside.iter().map(String::as_str).collect(),
                    child.most,
                    child.payloads.len(),
                )
            })
            .collect();
        assert_eq!(
            children,
            [
                ("list", vec!["change"], Some(1), 1),
                ("list/log", vec!["entry"], None, 0),
            ]
        );
        for (child, what) in [
            (
                r#"<sce:outside invoke="list/" most="1"><sce:event name="e"/></sce:outside>"#,
                "a path with an empty id",
            ),
            (
                r#"<sce:outside invoke="list" most="1"><sce:event name="e"/></sce:outside>
                    <sce:outside invoke="list" most="1"><sce:event name="f"/></sce:outside>"#,
                "a child named twice",
            ),
            (r#"<sce:outside invoke="list"/>"#, "a child given no event"),
            (
                r#"<sce:outside invoke="list" most="1"><sce:event name="e">
                    <sce:origin>mesh://phone/1</sce:origin></sce:event></sce:outside>"#,
                "an origin of an event that comes to a child",
            ),
            (
                r#"<sce:outside most="1"><sce:event name="e"/></sce:outside>"#,
                "a second block of the machine",
            ),
        ] {
            let parsed = crate::forge::parser::parse_forge_with_imports(
                &with(child),
                crate::DocumentLabel::symmetric("turnstile_exploration"),
            );
            assert!(parsed.is_err(), "{what} must be refused");
        }
    }

    /// docs/adr/0115, D15: an exploration names the variant of the machine it
    /// explores by the features the machine is built with, and only an
    /// exploration does. Turns red if the list is read otherwise than
    /// written, if no list and an empty one are read alike, or if a name
    /// outside the grammar, a name written twice or a list on the machine of
    /// a properties document is taken.
    #[test]
    fn an_exploration_names_the_features_the_machine_is_built_with() {
        let built = |features: &str| {
            EXPLORATION.replace(
                r#"<sce:machine src="turnstile.scxml"/>"#,
                &format!(r#"<sce:machine src="turnstile.scxml" features="{features}"/>"#),
            )
        };
        let features_of = |text: &str| match forge(text, "turnstile_exploration") {
            ForgeDocument::Exploration(explored) => explored.features,
            _ => panic!("an exploration document"),
        };
        assert_eq!(features_of(EXPLORATION), None);
        assert_eq!(features_of(&built("")), Some(Vec::new()));
        assert_eq!(
            features_of(&built(" alarm  fast-close ")),
            Some(vec!["alarm".to_string(), "fast-close".to_string()])
        );
        let properties = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="turnstile_properties">
            <sce:machine src="turnstile.scxml" features="alarm"/>
            <sce:guarantee><sce:always req="TURN-1" cond="!In('unlocked')"/></sce:guarantee>
            </scxml>"#;
        for (text, label, what) in [
            (
                built("Alarm"),
                "turnstile_exploration",
                "a name outside the grammar",
            ),
            (
                built("alarm alarm"),
                "turnstile_exploration",
                "a name written twice",
            ),
            (
                properties.to_string(),
                "turnstile_properties",
                "a list on the properties' machine",
            ),
        ] {
            let parsed = crate::forge::parser::parse_forge_with_imports(
                &text,
                crate::DocumentLabel::symmetric(label),
            );
            assert!(parsed.is_err(), "{what} must be refused");
        }
        assert!(
            crate::forge::parser::parse_forge_with_imports(
                &properties.replace(r#" features="alarm""#, ""),
                crate::DocumentLabel::symmetric("turnstile_properties"),
            )
            .is_ok(),
            "the control: the properties without the list are taken"
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S14: an event from outside
    /// names the origins it may come with, one `<sce:origin>` each, the empty
    /// origin written `<sce:origin/>`, in document order and beside its
    /// values. Turns red if an origin is read otherwise than written, an event
    /// that names none is given an entry, the empty origin is dropped, or an
    /// origin written twice is taken.
    #[test]
    fn an_event_from_outside_names_the_origins_it_may_come_with() {
        let named = EXPLORATION.replace(
            r#"<sce:event name="coin"/>"#,
            r#"<sce:event name="coin">
                <sce:origin>mesh://phone/1</sce:origin>
                <sce:value>{}</sce:value>
                <sce:origin/>
            </sce:event>"#,
        );
        let ForgeDocument::Exploration(explored) = forge(&named, "turnstile_exploration") else {
            panic!("an exploration document");
        };
        let origins: Vec<(&str, Vec<&str>)> = explored
            .origins
            .iter()
            .map(|named| {
                (
                    named.name.as_str(),
                    named.origins.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        assert_eq!(origins, [("coin", vec!["mesh://phone/1", ""])]);
        assert_eq!(explored.payloads.len(), 1, "the values beside the origins");
        let ForgeDocument::Exploration(unnamed) = forge(EXPLORATION, "turnstile_exploration")
        else {
            panic!("an exploration document");
        };
        assert!(unnamed.origins.is_empty());
        let twice = EXPLORATION.replace(
            r#"<sce:event name="push"/>"#,
            r#"<sce:event name="push"><sce:origin>a</sce:origin><sce:origin> a </sce:origin></sce:event>"#,
        );
        assert!(crate::forge::parser::parse_forge_with_imports(
            &twice,
            crate::DocumentLabel::symmetric("turnstile_exploration")
        )
        .is_err());
    }

    /// docs/adr/0214, D7 and D8: a properties document and an exploration
    /// may be of a deployment of machines in place of one machine, and an
    /// exploration of one then names the machines of the product, each with
    /// the exploration it is judged alone with, the most a wire holds, the
    /// most entries a journal a member follows holds (D5), the most changes
    /// a causal group holds (D6), and the sessions of a member held as a
    /// family (the amendment of 2026-12-09, S1). Turns red if the deployment,
    /// a member, its sessions, the wire's most, the journal's or the group's
    /// is read otherwise than written, or if a document of both a machine and
    /// a deployment, a member, a wire, a journal or a group in an exploration
    /// of one machine, an event from outside in an exploration of a
    /// deployment, a product of no member, a member named twice, a family of
    /// no session or of no count, a second wire, journal or group, or one
    /// that holds nothing is taken.
    #[test]
    fn a_document_may_be_of_a_deployment_of_machines() {
        const PRODUCT: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="exploration"
                name="hall_exploration">
            <sce:deployment src="hall.yaml"/>
            <sce:member machine="first" exploration="first_exploration.scxml"/>
            <sce:member machine="ledger" exploration="ledger_exploration.scxml"/>
            <sce:wire most="2"/>
            </scxml>"#;
        let ForgeDocument::Exploration(product) = forge(PRODUCT, "hall_exploration") else {
            panic!("an exploration document");
        };
        assert_eq!(
            product.subject(),
            Some(JudgedSubject::Deployment("hall.yaml"))
        );
        assert_eq!(product.machine, None);
        let members: Vec<(&str, &str)> = product
            .members
            .iter()
            .map(|member| (member.machine.as_str(), member.exploration.as_str()))
            .collect();
        assert_eq!(
            members,
            [
                ("first", "first_exploration.scxml"),
                ("ledger", "ledger_exploration.scxml")
            ]
        );
        // A member that names no sessions is the one session of D6; one that
        // names them is a family of that many (the amendment of 2026-12-09,
        // S1).
        assert!(product
            .members
            .iter()
            .all(|member| member.sessions.is_none()));
        let ForgeDocument::Exploration(family) = forge(
            &PRODUCT.replace(
                r#"exploration="ledger_exploration.scxml"/>"#,
                r#"exploration="ledger_exploration.scxml" sessions="3"/>"#,
            ),
            "hall_exploration",
        ) else {
            panic!("an exploration document");
        };
        let sessions: Vec<Option<u32>> = family
            .members
            .iter()
            .map(|member| member.sessions)
            .collect();
        assert_eq!(sessions, [None, Some(3)]);
        assert_eq!(product.wire, Some(2));
        assert_eq!(product.journal, None);
        assert_eq!(product.group, None);
        assert!(product.outside.is_empty());
        let ForgeDocument::Exploration(followed) = forge(
            &PRODUCT.replace(
                r#"<sce:wire most="2"/>"#,
                r#"<sce:wire most="2"/><sce:journal most="3"/>"#,
            ),
            "hall_exploration",
        ) else {
            panic!("an exploration document");
        };
        assert_eq!((followed.wire, followed.journal), (Some(2), Some(3)));
        let ForgeDocument::Exploration(unbound) = forge(
            &PRODUCT.replace(r#"<sce:wire most="2"/>"#, r#"<sce:journal most="1"/>"#),
            "hall_exploration",
        ) else {
            panic!("an exploration document");
        };
        assert_eq!((unbound.wire, unbound.journal), (None, Some(1)));
        let ForgeDocument::Exploration(grouped) = forge(
            &PRODUCT.replace(
                r#"<sce:wire most="2"/>"#,
                r#"<sce:wire most="2"/><sce:group most="4"/>"#,
            ),
            "hall_exploration",
        ) else {
            panic!("an exploration document");
        };
        assert_eq!(
            (grouped.wire, grouped.journal, grouped.group),
            (Some(2), None, Some(4))
        );
        let ForgeDocument::Exploration(unwired) = forge(
            &PRODUCT.replace(r#"<sce:wire most="2"/>"#, ""),
            "hall_exploration",
        ) else {
            panic!("an exploration document");
        };
        assert_eq!(unwired.wire, None);
        // The control: an exploration of one machine is of that machine, and
        // has no member and no wire.
        let ForgeDocument::Exploration(alone) = forge(EXPLORATION, "turnstile_exploration") else {
            panic!("an exploration document");
        };
        assert_eq!(
            alone.subject(),
            Some(JudgedSubject::Machine("turnstile.scxml"))
        );
        assert_eq!(alone.deployment, None);
        assert!(alone.members.is_empty());
        assert_eq!(alone.wire, None);
        assert_eq!(alone.journal, None);
        assert_eq!(alone.group, None);

        const PROMISED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="hall_properties">
            <sce:deployment src="hall.yaml"/>
            <sce:guarantee><sce:always req="HALL-1" cond="!first.In('holding')"/></sce:guarantee>
            </scxml>"#;
        let ForgeDocument::Properties(promised) = forge(PROMISED, "hall_properties") else {
            panic!("a properties document");
        };
        assert_eq!(
            promised.subject(),
            Some(JudgedSubject::Deployment("hall.yaml"))
        );
        assert_eq!(promised.machine, None);

        let machine = r#"<sce:machine src="turnstile.scxml"/>"#;
        let deployment = r#"<sce:deployment src="hall.yaml"/>"#;
        let first = r#"<sce:member machine="first" exploration="first_exploration.scxml"/>"#;
        let ledger = r#"<sce:member machine="ledger" exploration="ledger_exploration.scxml"/>"#;
        let wire = r#"<sce:wire most="2"/>"#;
        let journal = r#"<sce:journal most="3"/>"#;
        let group = r#"<sce:group most="2"/>"#;
        for (text, label, what) in [
            (
                PRODUCT.replace(deployment, &format!("{deployment}{machine}")),
                "hall_exploration",
                "an exploration of a machine and of a deployment",
            ),
            (
                PROMISED.replace(deployment, &format!("{machine}{deployment}")),
                "hall_properties",
                "properties of a machine and of a deployment",
            ),
            (
                PRODUCT.replace(deployment, &format!("{deployment}{deployment}")),
                "hall_exploration",
                "a second deployment",
            ),
            (
                PRODUCT.replace(deployment, r#"<sce:deployment src=""/>"#),
                "hall_exploration",
                "a deployment of no src",
            ),
            (
                EXPLORATION.replace(machine, &format!("{machine}{first}")),
                "turnstile_exploration",
                "a member in an exploration of one machine",
            ),
            (
                EXPLORATION.replace(machine, &format!("{machine}{wire}")),
                "turnstile_exploration",
                "a wire in an exploration of one machine",
            ),
            (
                PRODUCT.replace(
                    wire,
                    r#"<sce:outside most="1"><sce:event name="coin"/></sce:outside>"#,
                ),
                "hall_exploration",
                "an event from outside in an exploration of a deployment",
            ),
            (
                PRODUCT.replace(first, "").replace(ledger, ""),
                "hall_exploration",
                "a product of no member",
            ),
            (
                PRODUCT.replace(ledger, first),
                "hall_exploration",
                "a member named twice",
            ),
            (
                PRODUCT.replace(first, r#"<sce:member machine="first"/>"#),
                "hall_exploration",
                "a member of no exploration",
            ),
            (
                PRODUCT.replace(wire, &format!("{wire}{wire}")),
                "hall_exploration",
                "a second wire",
            ),
            (
                PRODUCT.replace(
                    ledger,
                    r#"<sce:member machine="ledger" exploration="ledger_exploration.scxml" sessions="0"/>"#,
                ),
                "hall_exploration",
                "a family of no session",
            ),
            (
                PRODUCT.replace(
                    ledger,
                    r#"<sce:member machine="ledger" exploration="ledger_exploration.scxml" sessions="some"/>"#,
                ),
                "hall_exploration",
                "a family of no count",
            ),
            (
                PRODUCT.replace(wire, r#"<sce:wire most="0"/>"#),
                "hall_exploration",
                "a wire that holds nothing",
            ),
            (
                PRODUCT.replace(wire, "<sce:wire/>"),
                "hall_exploration",
                "a wire of no most",
            ),
            (
                EXPLORATION.replace(machine, &format!("{machine}{journal}")),
                "turnstile_exploration",
                "a journal in an exploration of one machine",
            ),
            (
                PRODUCT.replace(wire, &format!("{wire}{journal}{journal}")),
                "hall_exploration",
                "a second journal",
            ),
            (
                PRODUCT.replace(wire, &format!(r#"{wire}<sce:journal most="0"/>"#)),
                "hall_exploration",
                "a journal that holds nothing",
            ),
            (
                PRODUCT.replace(wire, &format!("{wire}<sce:journal/>")),
                "hall_exploration",
                "a journal of no most",
            ),
            (
                EXPLORATION.replace(machine, &format!("{machine}{group}")),
                "turnstile_exploration",
                "a group in an exploration of one machine",
            ),
            (
                PRODUCT.replace(wire, &format!("{wire}{group}{group}")),
                "hall_exploration",
                "a second group",
            ),
            (
                PRODUCT.replace(wire, &format!(r#"{wire}<sce:group most="0"/>"#)),
                "hall_exploration",
                "a group that holds nothing",
            ),
            (
                PRODUCT.replace(wire, &format!("{wire}<sce:group/>")),
                "hall_exploration",
                "a group of no most",
            ),
        ] {
            let parsed = crate::forge::parser::parse_forge_with_imports(
                &text,
                crate::DocumentLabel::symmetric(label),
            );
            assert!(parsed.is_err(), "{what} must be refused");
        }
    }

    /// docs/adr/0214, D9: the properties of a deployment name each machine's
    /// own properties and each discharge between two of them, and an
    /// exploration of a deployment may be composed where a wire's most would
    /// stand. Turns red if a contract, a discharge or the composition is
    /// read otherwise than written, or if a contract or a discharge in the
    /// properties of one machine, a machine of two contracts, a contract of
    /// no properties, a discharge of a machine no contract names, by the
    /// machine that assumes or written twice, a composition of one machine,
    /// a second one, or one beside a wire's most, a journal's or a causal
    /// group's is taken.
    #[test]
    fn a_deployment_names_its_contracts_and_its_discharges() {
        const ARGUED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="yard_properties">
            <sce:deployment src="yard.yaml"/>
            <sce:contract machine="post" properties="post_properties.scxml"/>
            <sce:contract machine="gate" properties="gate_properties.scxml"/>
            <sce:discharge assume="POST-ENV-1" of="post" by="GATE-1" from="gate"/>
            <sce:guarantee><sce:always req="YARD-1" cond="!post.In('shut')"/></sce:guarantee>
            </scxml>"#;
        let ForgeDocument::Properties(argued) = forge(ARGUED, "yard_properties") else {
            panic!("a properties document");
        };
        let contracts: Vec<(&str, &str)> = argued
            .contracts
            .iter()
            .map(|contract| (contract.machine.as_str(), contract.properties.as_str()))
            .collect();
        assert_eq!(
            contracts,
            [
                ("post", "post_properties.scxml"),
                ("gate", "gate_properties.scxml")
            ]
        );
        let discharges: Vec<[&str; 4]> = argued
            .discharges
            .iter()
            .map(|discharge| {
                [
                    discharge.assume.as_str(),
                    discharge.of.as_str(),
                    discharge.by.as_str(),
                    discharge.from.as_str(),
                ]
            })
            .collect();
        assert_eq!(discharges, [["POST-ENV-1", "post", "GATE-1", "gate"]]);

        const COMPOSED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="exploration"
                name="yard_exploration">
            <sce:deployment src="yard.yaml"/>
            <sce:member machine="post" exploration="post_exploration.scxml"/>
            <sce:member machine="gate" exploration="gate_exploration.scxml"/>
            <sce:composed/>
            </scxml>"#;
        let composed = "<sce:composed/>";
        let wire = r#"<sce:wire most="1"/>"#;
        let journal = r#"<sce:journal most="1"/>"#;
        let group = r#"<sce:group most="1"/>"#;
        let ForgeDocument::Exploration(explored) = forge(COMPOSED, "yard_exploration") else {
            panic!("an exploration document");
        };
        assert!(explored.composed);
        assert_eq!(explored.wire, None);
        assert_eq!(explored.members.len(), 2);
        // The controls: a product at a cutoff is not composed, and the
        // properties of one machine hold no contract and no discharge.
        let ForgeDocument::Exploration(product) =
            forge(&COMPOSED.replace(composed, wire), "yard_exploration")
        else {
            panic!("an exploration document");
        };
        assert!(!product.composed);
        assert_eq!(product.wire, Some(1));
        let ForgeDocument::Properties(alone) = forge(
            &properties_text(
                r#"<sce:guarantee><sce:always req="T-1" cond="In('locked')"/></sce:guarantee>"#,
            ),
            "turnstile_properties",
        ) else {
            panic!("a properties document");
        };
        assert!(alone.contracts.is_empty() && alone.discharges.is_empty());

        let deployment = r#"<sce:deployment src="yard.yaml"/>"#;
        let post = r#"<sce:contract machine="post" properties="post_properties.scxml"/>"#;
        let gate = r#"<sce:contract machine="gate" properties="gate_properties.scxml"/>"#;
        let discharge = r#"<sce:discharge assume="POST-ENV-1" of="post" by="GATE-1" from="gate"/>"#;
        let machine = r#"<sce:machine src="turnstile.scxml"/>"#;
        for (text, label, what, named) in [
            (
                ARGUED.replace(deployment, machine).replace(discharge, ""),
                "yard_properties",
                "a contract in the properties of one machine",
                "written in the properties of a deployment",
            ),
            (
                ARGUED
                    .replace(deployment, machine)
                    .replace(post, "")
                    .replace(gate, ""),
                "yard_properties",
                "a discharge in the properties of one machine",
                "written in the properties of a deployment",
            ),
            (
                ARGUED.replace(gate, &format!("{gate}{post}")),
                "yard_properties",
                "a machine of two contracts",
                "DuplicateId",
            ),
            (
                ARGUED.replace(post, r#"<sce:contract machine="post"/>"#),
                "yard_properties",
                "a contract of no properties",
                "<sce:contract>",
            ),
            (
                ARGUED.replace(gate, ""),
                "yard_properties",
                "a discharge by a machine no contract names",
                "a machine a <sce:contract> of the document names",
            ),
            (
                ARGUED.replace(r#"from="gate""#, r#"from="post""#),
                "yard_properties",
                "an assumption discharged by the machine that assumes it",
                "another machine than the one that assumes",
            ),
            (
                ARGUED.replace(
                    discharge,
                    &format!("{discharge}{}", discharge.replace("GATE-1", "GATE-2")),
                ),
                "yard_properties",
                "an assumption discharged twice by one machine",
                "one discharge of an assumption by one machine",
            ),
            (
                ARGUED.replace(
                    discharge,
                    r#"<sce:discharge assume="POST-ENV-1" of="post"/>"#,
                ),
                "yard_properties",
                "a discharge that names no guarantee",
                "<sce:discharge>",
            ),
            (
                EXPLORATION.replace(machine, &format!("{machine}{composed}")),
                "turnstile_exploration",
                "a composition in an exploration of one machine",
                "written in an exploration of a deployment",
            ),
            (
                COMPOSED.replace(composed, &format!("{composed}{composed}")),
                "yard_exploration",
                "a second composition",
                "at most one <sce:composed> per exploration document",
            ),
            (
                COMPOSED.replace(composed, &format!("{wire}{composed}")),
                "yard_exploration",
                "a composition beside a wire's most",
                "written with no <sce:wire>",
            ),
            (
                COMPOSED.replace(composed, &format!("{journal}{composed}")),
                "yard_exploration",
                "a composition beside a journal's most",
                "written with no <sce:journal>",
            ),
            (
                COMPOSED.replace(composed, &format!("{group}{composed}")),
                "yard_exploration",
                "a composition beside a causal group's most",
                "written with no <sce:group>",
            ),
        ] {
            match crate::forge::parser::parse_forge_with_imports(
                &text,
                crate::DocumentLabel::symmetric(label),
            ) {
                Err(refused) => {
                    let refused = format!("{refused:?}");
                    assert!(
                        refused.contains(named),
                        "{what} is refused for another reason: {refused}"
                    );
                }
                Ok(_) => panic!("{what} must be refused"),
            }
        }
    }

    /// docs/adr/0151, D7 and D10: a guarantee states noninterference of a
    /// view, by the alias the machine imports it under, and of the machine,
    /// each named by its `sce:req`, and may state nothing else. Turns red if a
    /// statement is read otherwise than written, if a guarantee of statements
    /// alone is refused, or if a statement in the properties of a deployment,
    /// a second of one view, a second of the machine, one that shares its name
    /// with a property, or one of an empty view is taken.
    #[test]
    fn a_guarantee_states_noninterference_of_a_view_and_of_the_machine() {
        let ni = |req: &str, view: Option<&str>| match view {
            Some(view) => format!(r#"<sce:noninterference req="{req}" view="{view}"/>"#),
            None => format!(r#"<sce:noninterference req="{req}"/>"#),
        };
        let guarantee =
            |body: String| properties_text(&format!("<sce:guarantee>{body}</sce:guarantee>"));
        let both = format!("{}{}", ni("NI-1", Some("Board")), ni("NI-2", None));
        let ForgeDocument::Properties(stated) = forge(&guarantee(both), "turnstile_properties")
        else {
            panic!("a properties document");
        };
        assert!(stated.guarantees.is_empty());
        let read: Vec<(&str, Option<&str>)> = stated
            .noninterference
            .iter()
            .map(|statement| (statement.req.as_str(), statement.view.as_deref()))
            .collect();
        assert_eq!(read, [("NI-1", Some("Board")), ("NI-2", None)]);
        assert!(stated
            .noninterference
            .iter()
            .all(|statement| statement.line.is_some()));

        let of_deployment = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="yard_properties">
            <sce:deployment src="yard.yaml"/>
            <sce:guarantee>{}</sce:guarantee>
            </scxml>"#,
            ni("NI-1", None)
        );
        for (text, label, what, named) in [
            (
                of_deployment,
                "yard_properties",
                "a statement in the properties of a deployment",
                "written in the properties of one machine",
            ),
            (
                guarantee(format!(
                    "{}{}",
                    ni("NI-1", Some("Board")),
                    ni("NI-3", Some("Board"))
                )),
                "turnstile_properties",
                "a second statement of one view",
                "one statement of each view and one of the machine",
            ),
            (
                guarantee(format!("{}{}", ni("NI-1", None), ni("NI-3", None))),
                "turnstile_properties",
                "a second statement of the machine",
                "one statement of each view and one of the machine",
            ),
            (
                guarantee(format!(
                    r#"<sce:always req="NI-1" cond="In('locked')"/>{}"#,
                    ni("NI-1", None)
                )),
                "turnstile_properties",
                "a statement named as a property is",
                "DuplicateId",
            ),
            (
                guarantee(ni("NI-1", Some(""))),
                "turnstile_properties",
                "a statement of an empty view",
                "EmptyValue",
            ),
        ] {
            match crate::forge::parser::parse_forge_with_imports(
                &text,
                crate::DocumentLabel::symmetric(label),
            ) {
                Err(refused) => {
                    let refused = format!("{refused:?}");
                    assert!(
                        refused.contains(named),
                        "{what} is refused for another reason: {refused}"
                    );
                }
                Ok(_) => panic!("{what} must be refused"),
            }
        }
    }

    /// docs/adr/0151, D7 and D10, step 4 of its order: each statement of two
    /// runs is an invariant of the self-composition of the desk, a view's of
    /// the variable that holds it and the machine's of the machine, checked
    /// under the specification of its statement over the module of the
    /// properties' environment, with the viewers drawn from the machine's
    /// literals and one it never meets. Turns red if a statement is judged as
    /// another form or by another operator, if the self-composition or its
    /// environment is not written, if the viewers lose a literal or the
    /// identity no one names, or if the run of a statement reads another
    /// specification or leaves a part of the plan out.
    #[test]
    fn a_statement_of_two_runs_is_judged_on_the_self_composition() {
        let written = written_of("view_desk_properties.scxml", "view_desk_exploration.scxml");
        let judged: Vec<(&str, &str, Judged, &str)> = written
            .guarantees
            .iter()
            .map(|guarantee| {
                (
                    guarantee.req.as_str(),
                    guarantee.form,
                    guarantee.judged,
                    guarantee.operator.as_str(),
                )
            })
            .collect();
        assert_eq!(
            judged,
            [
                (
                    "DESK-1",
                    NONINTERFERENCE_FORM,
                    Judged::Noninterference,
                    "ViewNoninterference_desk"
                ),
                (
                    "DESK-2",
                    NONINTERFERENCE_FORM,
                    Judged::Noninterference,
                    "MachineNoninterference"
                ),
            ]
        );
        let composed = written.composed.as_ref().expect("a self-composition");
        assert_eq!(
            composed.module.module,
            format!("{}SelfComposed", written.machine.module)
        );
        assert_eq!(composed.environment, format!("{}Composed", written.module));
        assert!(
            composed
                .text
                .contains(&format!("\nEXTENDS {}\n", composed.module.module)),
            "{}",
            composed.text
        );
        assert_eq!(
            written.machine.tables.literals,
            BTreeSet::from([1, 2]),
            "the literals of view_desk.scxml"
        );
        assert!(
            composed.text.contains("\nPropViewers == {0, 1, 2}\n"),
            "{}",
            composed.text
        );
        assert!(
            composed
                .text
                .contains("\nPropOutside == {Variant(\"Ev_setup\", UNIT)}\nPropMaxOutside == 1\n"),
            "{}",
            composed.text
        );
        let view = written.composed_config("ViewNoninterference_desk");
        assert!(
            view.starts_with("SPECIFICATION ViewSpec_desk\nCONSTANTS\n"),
            "{view}"
        );
        assert!(
            view.ends_with(
                "    FilterFirst = TRUE\n    JoinOnViewers = TRUE\n    Viewers <- PropViewers\n\
                 INVARIANTS\n    ViewNoninterference_desk\n    SelfComposedNoOverflow\n\
                 CHECK_DEADLOCK FALSE\n"
            ),
            "{view}"
        );
        let machine = written.composed_config("MachineNoninterference");
        assert!(
            machine.starts_with("SPECIFICATION MachineSpec\n"),
            "{machine}"
        );
        // The leak states the same two of its own desk, which TLC is to find
        // the second of broken (docs/formal/models.json, ViewLeakSelfComposed).
        let leak = written_of("view_leak_properties.scxml", "view_leak_exploration.scxml");
        let operators: Vec<&str> = leak
            .guarantees
            .iter()
            .map(|guarantee| guarantee.operator.as_str())
            .collect();
        assert_eq!(
            operators,
            ["ViewNoninterference_desk", "MachineNoninterference"]
        );
        assert!(leak.composed.is_some());
        assert!(
            machine.contains("INVARIANTS\n    MachineNoninterference\n"),
            "{machine}"
        );
    }

    /// docs/adr/0194, D9: the statement of a view read by pages is judged as that of
    /// any other, by the operator that compares every page, one searched by the members
    /// of a JSON object among them (the amendment of 2026-12-31). Turns red if a machine
    /// that holds such a view is refused.
    #[test]
    fn a_statement_of_a_view_read_by_pages_is_judged_on_its_pages() {
        for (of, operator) in [
            ("view_pages", "ViewNoninterference_pages"),
            ("label_desk", "ViewNoninterference_labelled"),
            ("price_desk", "ViewNoninterference_priced"),
        ] {
            let written = written_of(
                &format!("{of}_properties.scxml"),
                &format!("{of}_exploration.scxml"),
            );
            let operators: Vec<&str> = written
                .guarantees
                .iter()
                .map(|guarantee| guarantee.operator.as_str())
                .collect();
            assert_eq!(operators, [operator]);
            assert!(written.composed.is_some());
        }
    }

    /// docs/adr/0194, the amendment of 2026-12-31, B2 and B5: a page of a view searched
    /// by the members of a JSON object is asked of every row of its binding, which the
    /// object selects none of, and is read with each object the labels of the tasks
    /// make. Turns red if the rows a read looks at are cut to those that have every
    /// member, since where a read ends is told by the others too; if the object of a
    /// row is not the column the plan carries; or if the bound of the rows looked at,
    /// or of the members an object is drawn with, is another.
    #[test]
    fn a_view_searched_by_members_is_compared_by_every_object_the_rows_make() {
        let desk = written_of(
            "label_desk_properties.scxml",
            "label_desk_exploration.scxml",
        );
        let (_, pages) = &desk.machine.tables.views[0];
        assert!(pages.paged);
        let object = "VwName(row, << \"t\", \"row\", \"labels\" >>)";
        for written in [
            format!("\"_param_labels\", {object})"),
            "View_labelled_Object(row) == VwAt(row, \"_param_labels\")\n".to_string(),
            "LET p == VwSearchPage(View_labelled_".to_string(),
            "View_labelled_Object, a[1], after, limit, 1, 2, View_labelled_Result, \
             View_labelled_After)\n"
                .to_string(),
            "IN VwRecord(<< <<\"rows\", p.rows>>, <<\"next\", p.next>> >>)\n".to_string(),
            format!("IN VwSearched({{{object} : row \\in rows}}, 2)\n"),
        ] {
            assert!(
                pages.text.contains(&written),
                "missing {written:?} in\n{}",
                pages.text
            );
        }
        assert!(
            !pages.text.contains("Asked(row)"),
            "the object selects no row before the page is read:\n{}",
            pages.text
        );
        let composed = desk.composed.expect("a self-composition");
        assert!(
            composed.module.text.contains(&pages.text),
            "{}",
            composed.module.text
        );
    }

    /// docs/adr/0162, D11 and D13: a page of a view of decimals is read from every
    /// price the rows tell apart, each row holds its price at the scale of its type,
    /// and a fee is rounded once by the mode the plan names. Turns red if a price is
    /// drawn or held as an integer, or if the fee is computed in another way.
    #[test]
    fn a_view_of_decimals_is_compared_by_every_price_the_rows_make() {
        let desk = written_of(
            "price_desk_properties.scxml",
            "price_desk_exploration.scxml",
        );
        let (_, pages) = &desk.machine.tables.views[0];
        assert!(pages.paged);
        let price = "VwName(row, << \"t\", \"row\", \"price\" >>)";
        for written in [
            format!("VwHolds(VwGe({price}, a[1]))"),
            format!("IN VwBounds({{{price} : row \\in rows}}, VwDecimal(2, 0))\n"),
            format!("VwToDecimal(6, 2, VwRoundingMul(4, 2, VwInt(0), {price}, VwDecimal(3, 125)))"),
            "<<\"price\", VwDecimal(2, d.tasks[i][2].price)>>".to_string(),
        ] {
            assert!(
                pages.text.contains(&written),
                "missing {written:?} in\n{}",
                pages.text
            );
        }
        assert!(desk.composed.is_some());
    }

    /// docs/adr/0151, D7: a statement of a view names it by the alias the
    /// machine imports it under, and a machine with no view with a viewer has
    /// no self-composition. Turns red if a statement of an alias the machine
    /// holds no view under is judged, or if a statement of a machine that
    /// holds no view with a viewer is judged rather than refused by what its
    /// self-composition lacks.
    #[test]
    fn a_statement_of_two_runs_is_of_a_view_the_machine_holds() {
        let mut documents = read(
            &fixture("view_desk_properties.scxml"),
            &fixture("view_desk_exploration.scxml"),
            document_model::Reading::default(),
        )
        .expect("the documents");
        let text = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
            xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
            name="view_desk_properties">
            <sce:machine src="view_desk.scxml"/>
            <sce:guarantee><sce:noninterference req="DESK-9" view="Elsewhere"/></sce:guarantee>
            </scxml>"#;
        let ForgeDocument::Properties(properties) = forge(text, "view_desk_properties") else {
            panic!("a properties document");
        };
        documents.properties.model = properties;
        documents.properties.text = text.to_string();
        match write(&documents) {
            Err(FormalError::PropertyRefused { refusals, .. }) => assert!(
                refusals.iter().any(|refusal| refusal.contains("`DESK-9`")
                    && refusal.contains("no view with a viewer under the alias `Elsewhere`")),
                "{refusals:?}"
            ),
            other => panic!("a statement of no view held must be refused: {other:?}"),
        }

        let viewless =
            desk_with(r#"<sce:guarantee><sce:noninterference req="NI-1"/></sce:guarantee>"#);
        match write(&viewless) {
            Err(FormalError::NoTranslation { refusals, .. }) => assert!(
                refusals
                    .iter()
                    .any(|refusal| refusal.contains("holds no view with a viewer")),
                "{refusals:?}"
            ),
            other => panic!("a machine with no view held must be refused: {other:?}"),
        }
    }

    /// docs/adr/0194, A2: a view whose viewer is a principal of two kinds, named by
    /// a text, is judged for each text the machine may hold and one it never
    /// meets, of each kind. Turns red if the run is not given the texts, if one
    /// the machine holds is not among them, or if a viewer of a kind is left out.
    #[test]
    fn a_view_of_principals_is_judged_for_each_kind_of_each_text() {
        let written = written_of("kind_desk_properties.scxml", "kind_desk_exploration.scxml");
        let texts = &written.machine.tables.texts;
        for held in ["7", "a", "b", "user", "license"] {
            assert!(texts.contains(held), "{held} is not in {texts:?}");
        }
        let composed = written.composed.as_ref().expect("a self-composition");
        let points: Vec<String> = texts
            .iter()
            .map(|text| static_terms::code_points(text))
            .collect();
        let viewers: Vec<String> = (0..2 * (texts.len() + 1)).map(|v| v.to_string()).collect();
        for stated in [
            format!("PropViewerTexts == << {} >>\n", points.join(", ")),
            format!("PropViewers == {{{}}}\n", viewers.join(", ")),
        ] {
            assert!(
                composed.text.contains(&stated),
                "missing {stated:?} in\n{}",
                composed.text
            );
        }
        let run = written.composed_config("ViewNoninterference_desk");
        assert!(
            run.contains("    ViewerTexts <- PropViewerTexts\n    Viewers <- PropViewers\n"),
            "{run}"
        );
    }

    /// docs/adr/0151, step 4 of its order: the viewers of a self-composition
    /// are every integer the exploration names in an event's data, at any
    /// depth of it, and every literal of the machine, with the least integer
    /// from 0 named in neither. Turns red if a nested integer, a literal or
    /// the identity no one names is lost, if a text or a boolean is read as an
    /// integer, if a viewer is kept for one kind of several, or if a view whose
    /// viewers a text names is judged of none of the machine's texts.
    #[test]
    fn the_viewers_are_the_identities_named_and_one_never_met() {
        let payloads = [crate::forge::model::ExploredValues {
            name: "grant".to_string(),
            values: vec![
                r#"{"seat": 3, "who": [5, {"id": 7}], "name": "9", "on": true}"#.to_string(),
            ],
            line: None,
        }];
        let tables = |literals: &[i128], forms: &[(usize, bool)]| document_model::ModelTables {
            literals: literals.iter().copied().collect(),
            texts: ["ann", "bo"].map(str::to_string).into(),
            views: forms
                .iter()
                .map(|(kinds, texts)| {
                    let translated = super::super::view_model::Translated {
                        numbered: Some(super::super::view_model::Numbered {
                            kinds: *kinds,
                            texts: *texts,
                        }),
                        ..Default::default()
                    };
                    ("held".to_string(), translated)
                })
                .collect(),
            ..document_model::ModelTables::default()
        };
        let kept = |numbers: &[i128], texts: Option<&[&str]>| Kept {
            numbers: numbers.iter().copied().collect(),
            texts: texts.map(|texts| texts.iter().map(|text| text.to_string()).collect()),
        };
        assert_eq!(
            Kept::of(&payloads, &tables(&[0, 1], &[(1, false)])),
            kept(&[0, 1, 2, 3, 5, 7], None)
        );
        assert_eq!(
            Kept::of(&[], &tables(&[], &[])),
            kept(&[0], None),
            "one viewer of a view that asks no relation"
        );
        // Each identity once for each kind: 1 and the unnamed 0, of two kinds.
        assert_eq!(
            Kept::of(&[], &tables(&[1], &[(2, false)])),
            kept(&[0, 1, 2, 3], None)
        );
        // The place 0 is the text never met, whatever the texts are.
        assert_eq!(
            Kept::of(&payloads, &tables(&[0, 1], &[(1, true)])),
            kept(&[0, 1, 2], Some(&["ann", "bo"]))
        );
        // Two views of two forms are judged for the viewers of both.
        assert_eq!(
            Kept::of(&[], &tables(&[40], &[(2, true), (1, false)])),
            kept(&[0, 1, 2, 3, 4, 5, 40], Some(&["ann", "bo"]))
        );
    }

    /// docs/adr/0214, D9: judged alone as a machine of a deployment, a
    /// machine is read by the name the deployment gives it as it is read by
    /// none: its states, its `<data>` and what it sent. Turns red if a
    /// condition that names the machine is written otherwise than the one
    /// that does not, or if a machine judged under no such name, or under
    /// another, is read by one.
    #[test]
    fn a_machine_is_read_by_the_name_its_deployment_gives_it() {
        let always = |cond: &str| {
            format!(r#"<sce:guarantee><sce:always req="S-1" cond="{cond}"/></sce:guarantee>"#)
        };
        let stated = |written: &PropertiesModule| -> String {
            written
                .text
                .split("\\* S-1\nGuarantee1 ==\n")
                .nth(1)
                .and_then(|after| after.split("\n\n").next())
                .unwrap_or_else(|| panic!("no S-1 in\n{}", written.text))
                .to_string()
        };
        let bare = write(&desk_with(&always(
            "!In('idle') || !sent('#clerk', 'desk.answer', {granted: true}) || seat &lt;= 1",
        )))
        .expect("a module");
        let named = always(
            "!desk.In('idle') || !desk.sent('#clerk', 'desk.answer', {granted: true}) || \
             desk.seat &lt;= 1",
        );
        let mut deployed = desk_with(&named);
        deployed.deployed_as = Some("desk".to_string());
        let read = write(&deployed).expect("a module");
        assert_eq!(stated(&read), stated(&bare));
        assert_eq!(read.contract.kept, bare.contract.kept);
        assert_eq!(
            bare.contract
                .kept
                .iter()
                .map(|(req, _)| req.as_str())
                .collect::<Vec<_>>(),
            ["S-1"]
        );
        // Each part is still made stronger, named as the document writes it.
        let parts = |written: &PropertiesModule| -> Vec<String> {
            written.guarantees[0]
                .strengthened
                .iter()
                .map(|made| made.part.clone())
                .collect()
        };
        assert_eq!(parts(&read).len(), parts(&bare).len());
        assert_eq!(parts(&bare)[0], "In('idle')");
        assert_eq!(parts(&read)[0], "desk.In('idle')");

        for name in [None, Some("clerk")] {
            let mut other = desk_with(&named);
            other.deployed_as = name.map(str::to_string);
            let (kind, refusals) = refusals_of(write(&other));
            assert_eq!(kind, "no-translation");
            assert!(
                !refusals.is_empty()
                    && refusals
                        .iter()
                        .all(|refusal| refusal.starts_with("`S-1` (<sce:always>): ")),
                "{refusals:?}"
            );
        }
    }

    /// docs/adr/0214, D8: the documents of a deployment are read as its
    /// product by `read_subject`, and are no documents of one machine: the two
    /// must be of the same thing, and what judges one machine refuses a
    /// deployment by name. Turns red if properties of a deployment are read
    /// with an exploration of one machine, or if `read` hands a deployment's
    /// documents to a judge of one machine.
    #[test]
    fn the_documents_of_a_deployment_are_read_as_its_product() {
        let properties = fixture("holders_properties.scxml");
        match read_subject(
            &properties,
            &fixture("holders_exploration.scxml"),
            document_model::Reading::default(),
        ) {
            Ok(Subject::Deployment(documents)) => {
                let members: Vec<(&str, Option<&str>)> = documents
                    .members
                    .iter()
                    .map(|member| (member.name.as_str(), member.one_of))
                    .collect();
                assert_eq!(
                    members,
                    [("first", None), ("second", None), ("ledger", None)]
                );
                let machines: Vec<&str> = documents
                    .members
                    .iter()
                    .map(|member| member.documents.machine.model.name.as_str())
                    .collect();
                assert_eq!(machines, ["holders_desk", "holders_desk", "holders_ledger"]);
            }
            other => panic!(
                "the documents of a deployment, and not {:?}",
                other.map(|_| "those of one machine")
            ),
        }
        match read(
            &properties,
            &fixture("holders_exploration.scxml"),
            document_model::Reading::default(),
        ) {
            Err(Unread::Formal(FormalError::Declaration { problems, .. })) => assert_eq!(
                problems,
                ["is of a deployment of machines (docs/adr/0214, D8), which `sce-codegen formal \
                  properties` judges, and what is asked here is of one machine"]
            ),
            other => panic!(
                "a declaration's problem, and not {:?}",
                other.map(|_| "documents")
            ),
        }
        match read_subject(
            &properties,
            &fixture("holders_first_exploration.scxml"),
            document_model::Reading::default(),
        ) {
            Err(Unread::Formal(FormalError::Declaration { problems, .. })) => {
                assert_eq!(problems.len(), 1, "{problems:?}");
                assert!(
                    problems[0].starts_with("explores the machine ")
                        && problems[0].contains("holders_desk.scxml, and the properties ")
                        && problems[0].contains(" are of the deployment ")
                        && problems[0].ends_with("holders_deploy.yaml"),
                    "{problems:?}"
                );
            }
            other => panic!(
                "a declaration's problem, and not {:?}",
                other.map(|_| "documents")
            ),
        }
    }

    /// docs/adr/0214, D6: the members of a product are the machines of the
    /// deployment its documents name, so a deployment the command is given
    /// is refused by name before a member is read. Turns red if the refusal
    /// in `read_subject` is taken away, so each member is read as the machine
    /// the command's deployment places its document as.
    #[test]
    fn a_product_is_given_no_deployment_by_the_command() {
        let given = fixture("holders_deploy.yaml");
        match read_subject(
            &fixture("holders_properties.scxml"),
            &fixture("holders_exploration.scxml"),
            document_model::Reading {
                deployment: Some(given.as_path()),
                ..document_model::Reading::default()
            },
        ) {
            Err(Unread::Formal(FormalError::Declaration { problems, .. })) => {
                assert_eq!(problems.len(), 1, "{problems:?}");
                assert!(
                    problems[0].starts_with("is of the deployment ")
                        && problems[0].contains("holders_deploy.yaml, which it names itself")
                        && problems[0].ends_with("is of the judgement of one machine"),
                    "{problems:?}"
                );
            }
            other => panic!(
                "a declaration's problem, and not {:?}",
                other.map(|_| "documents")
            ),
        }
    }

    /// docs/adr/0172, D6: a machine's own model is written with what the
    /// exploration of it names (`sce-codegen model --exploration`), read as
    /// the properties judge reads the two: as the build the exploration names,
    /// and only of the machine it explores. Turns red if `read_explored`
    /// reads a machine the exploration does not explore, takes the
    /// exploration of a deployment for one machine's, reads a machine written
    /// against a feature model with no variant named, or drops the moments
    /// the exploration names.
    #[test]
    fn a_machine_is_read_with_the_exploration_of_it_alone() {
        let watch = read_explored(
            &fixture("watch.scxml"),
            &fixture("watch_exploration.scxml"),
            document_model::Reading::default(),
        )
        .expect("the watch and its exploration");
        assert_eq!(watch.machine.model.name, "watch");
        assert_eq!(watch.exploration.model.features, Some(Vec::new()));
        assert!(
            watch.exploration.model.sampled.iter().any(|given| {
                given.name == crate::forge::expr::TURN_INSTANT && given.values.len() == 4
            }),
            "{:?}",
            watch.exploration.model.sampled
        );
        let refused = |machine: &str, exploration: &str| -> Vec<String> {
            match read_explored(
                &fixture(machine),
                &fixture(exploration),
                document_model::Reading::default(),
            ) {
                Err(Unread::Formal(FormalError::Declaration { problems, .. })) => problems,
                other => panic!(
                    "a declaration's problem, and not {:?}",
                    other.map(|_| "documents")
                ),
            }
        };
        let other = refused("door.scxml", "watch_exploration.scxml");
        assert_eq!(other.len(), 1, "{other:?}");
        assert!(
            other[0].starts_with("explores ")
                && other[0].contains("watch.scxml, and the model asked is of ")
                && other[0].ends_with("door.scxml"),
            "{other:?}"
        );
        let deployment = refused("holders_desk.scxml", "holders_exploration.scxml");
        assert_eq!(deployment.len(), 1, "{deployment:?}");
        assert!(
            deployment[0].starts_with("explores the deployment ")
                && deployment[0].ends_with("holders_desk.scxml"),
            "{deployment:?}"
        );
        let unselected = refused("door.scxml", "door_unselected_exploration.scxml");
        assert_eq!(unselected.len(), 1, "{unselected:?}");
        assert!(
            unselected[0].contains("and names no variant of it"),
            "{unselected:?}"
        );
    }

    /// The fixture the gate judges as written and under each of its
    /// deployments (`scripts/gates/formal-models.sh`): the volley, whose
    /// document declares no capacity, is read at the bound of the search as
    /// written, and at its deployment's capacity, a declared one, as placed.
    /// Turns red if `read` stops giving the machine the deployment of its
    /// reading (`built_as` dropping it), or if a deployment of the fixture
    /// stops placing the machine at the capacity the gate's verdicts are of.
    #[test]
    fn the_volley_is_read_at_the_capacity_of_the_deployment_that_places_it() {
        let external = |deployment: Option<&str>| -> Capacity {
            let deployment = deployment.map(fixture);
            let volley = read(
                &fixture("volley_properties.scxml"),
                &fixture("volley_exploration.scxml"),
                document_model::Reading {
                    deployment: deployment.as_deref(),
                    ..document_model::Reading::default()
                },
            )
            .expect("the volley is read");
            let written = write(&volley).expect("a module");
            *written
                .capacities
                .iter()
                .find(|capacity| capacity.queue == Queue::External)
                .expect("the capacity of the external queue")
        };
        assert_eq!(
            external(None),
            Capacity {
                queue: Queue::External,
                most: SEARCHED_CAPACITY,
                declared: false,
                deployed: false,
            }
        );
        for (deployment, most) in [("volley_deploy.yaml", 2), ("volley_tight_deploy.yaml", 1)] {
            assert_eq!(
                external(Some(deployment)),
                Capacity {
                    queue: Queue::External,
                    most,
                    declared: true,
                    deployed: true,
                },
                "{deployment}"
            );
        }
    }

    /// A document of the fixture the properties judge is run on.
    fn fixture(name: &str) -> PathBuf {
        Path::new(crate::PACKAGE_DIR)
            .join("tests/fixtures/formal_properties")
            .join(name)
    }

    /// The door's properties, read with the exploration `exploration`.
    fn read_door(exploration: &str) -> Result<Documents, Unread> {
        read(
            &fixture("door_properties.scxml"),
            &fixture(exploration),
            document_model::Reading::default(),
        )
    }

    /// The row of the door's one transition that only `alarm` keeps.
    const TAMPER: &str = r#"{<<"tamper">>}"#;

    /// docs/adr/0115, D15: the machine judged is the variant the exploration
    /// names, read through the projection `generate --features` reads. Turns
    /// red if the features are not given the projection: the transition only
    /// `alarm` keeps would then be in both models, or in neither.
    #[test]
    fn the_model_is_of_the_variant_the_exploration_names() {
        let alarmed = write(&read_door("door_alarm_exploration.scxml").expect("the documents"))
            .expect("a module");
        assert!(
            alarmed.machine.flat.contains(TAMPER),
            "{}",
            alarmed.machine.flat
        );
        let plain =
            write(&read_door("door_exploration.scxml").expect("the documents")).expect("a module");
        assert!(
            !plain.machine.flat.contains(TAMPER),
            "{}",
            plain.machine.flat
        );
    }

    /// docs/adr/0156, D17: the counter the properties judge holds within
    /// `integer-range`, a `uint32` that counts past TLC's integers, is
    /// written with its addition checked at its width and its properties with
    /// the cut, and writes no literal TLC cannot hold, so TLC runs it. Turns
    /// red if the counter's model is refused, its addition is written
    /// unchecked, its properties lack `WithinIntegerRange`, or its start is
    /// a literal past TLC's integers.
    #[test]
    fn the_counter_past_tlcs_integers_is_written_with_its_cut() {
        let written = write(
            &read(
                &fixture("static_counter_properties.scxml"),
                &fixture("static_counter_exploration.scxml"),
                document_model::Reading::default(),
            )
            .expect("the documents"),
        )
        .expect("a module");
        assert!(written.cuts());
        assert_eq!(written.most, 3);
        assert_eq!(written.machine.tables.past_tlc, Vec::<i128>::new());
        let model = format!("{}{}", written.machine.text, written.machine.flat);
        assert!(model.contains("Add(\"uint32\", data.count, 1)"), "{model}");
        assert!(
            written.text.contains("WithinIntegerRange == ~CutHere\n"),
            "{}",
            written.text
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S14: an event from outside
    /// of a document that reads `_event.origin` comes with each origin its
    /// exploration names, `<sce:origin>` under its `<sce:event>`, and the
    /// empty one where it writes `<sce:origin/>`: the events the environment
    /// gives are the event once per origin, a bound the judgement names.
    /// Turns red if the origins the exploration names are dropped on the way
    /// from the document to the module, one is given that it does not name,
    /// or the empty one is lost.
    #[test]
    fn an_event_from_outside_comes_with_each_origin_its_exploration_names() {
        let written = write(
            &read(
                &fixture("knock_properties.scxml"),
                &fixture("knock_exploration.scxml"),
                document_model::Reading::default(),
            )
            .expect("the documents"),
        )
        .expect("a module");
        let mut knocks: Vec<String> = ["mesh://phone/1", ""]
            .into_iter()
            .map(|origin| {
                format!(
                    "Variant(\"Ev_knock\", [data |-> UNIT, origin |-> {}])",
                    static_terms::code_points(origin)
                )
            })
            .collect();
        knocks.sort();
        assert!(knocks
            .iter()
            .any(|knock| knock.ends_with(&format!("{NO_ORIGIN}])"))));
        let outside = written
            .text
            .lines()
            .find(|line| line.starts_with("PropOutside == "))
            .unwrap_or_else(|| panic!("no events from outside in\n{}", written.text));
        assert_eq!(outside, format!("PropOutside == {{{}}}", knocks.join(", ")));
        assert!(
            written.machine.tables.bounds.contains(
                &"the origins of the event `knock` the exploration names (2)".to_string()
            ),
            "{:?}",
            written.machine.tables.bounds
        );
    }

    /// docs/adr/0156, D17: the shapes the properties judge holds within their
    /// bound, a record, a union and an optional value each built where it is
    /// declared, read and written in place, are written in their forms and
    /// with no literal TLC cannot hold, so TLC runs them. Turns red if the
    /// shapes' model is refused, the late case is built or read as another
    /// form, a value stored where the optional value is held is stored bare,
    /// or `??` drops its fallback.
    #[test]
    fn the_shapes_are_written_in_their_forms_for_tlc() {
        let written = write(
            &read(
                &fixture("static_shapes_properties.scxml"),
                &fixture("static_shapes_exploration.scxml"),
                document_model::Reading::default(),
            )
            .expect("the documents"),
        )
        .expect("a module");
        assert_eq!(written.most, 4);
        assert_eq!(written.machine.tables.past_tlc, Vec::<i128>::new());
        let model = format!("{}{}", written.machine.text, written.machine.flat);
        for expected in [
            "Variant(\"Case_late\", [last |-> 5])",
            "EXCEPT !.due = Present(DocThen",
            "VariantGetUnsafe(\"Case_late\", DocThen",
            "(IF IsPresent(data.due) THEN VariantGetUnsafe(\"Present\", data.due) ELSE 0)",
        ] {
            assert!(model.contains(expected), "missing {expected:?} in\n{model}");
        }
    }

    /// docs/adr/0163, D15, "A violation through a lift": the gauge and the
    /// shelf the properties judge finds LEVEL-1 and RELEASE-1 broken of, one
    /// lifting by a schema and one through a text codec, are written with
    /// every text their explorations name read exactly, so the run that
    /// breaks each takes no choice of the model's and is judged. The gauge's
    /// texts are those printed of the readings named for its variable and the
    /// two written to be refused; the shelf's are the text its grammar prints
    /// of the release named, those written to be refused, and the two more
    /// its exploration names, read by the codec's plan. Turns red if either
    /// model is refused, if a text an event carries is left to the choice, or
    /// if the text that breaks the property is read as another value.
    #[test]
    fn a_lift_is_written_to_read_each_text_its_exploration_names() {
        let written = |stem: &str| {
            write(
                &read(
                    &fixture(&format!("{stem}_properties.scxml")),
                    &fixture(&format!("{stem}_exploration.scxml")),
                    document_model::Reading::default(),
                )
                .expect("the documents"),
            )
            .expect("a module")
        };
        let gauge = written("lift_level");
        assert_eq!(gauge.most, 1);
        let readings = gauge
            .machine
            .tables
            .lifts
            .get("_x_lift_reading")
            .expect("what the lifts into `reading` read");
        assert_eq!(
            readings.known,
            ["{\"height\":3}", "{\"height\":9}", "", "[1]"]
        );
        assert!(readings.through.is_empty(), "{:#?}", readings.through);
        let model = format!("{}{}", gauge.machine.text, gauge.machine.flat);
        for expected in [
            // The text of the reading of height 9, and what it reads as.
            " = <<123, 34, 104, 101, 105, 103, 104, 116, 34, 58, 57, 125>>",
            "!.reading = Present([height |-> 9]), !.why = Absent])",
        ] {
            assert!(model.contains(expected), "missing {expected:?} in\n{model}");
        }
        let shelf = written("lift_release");
        assert_eq!(shelf.most, 1);
        let readings = shelf
            .machine
            .tables
            .lifts
            .get("_x_lift_version")
            .expect("what the lifts into `version` read");
        assert!(readings.known.is_empty(), "{:#?}", readings.known);
        assert_eq!(
            readings.through.get("ReleaseText"),
            Some(&document_model::CodecTexts {
                written: vec!["1.4".to_string(), String::new(), "256.4".to_string()],
                named: 2,
            })
        );
        let model = format!("{}{}", shelf.machine.text, shelf.machine.flat);
        for expected in [
            // The text `2.0`, which the exploration names and the codec's
            // plan reads, and what it reads as.
            " = <<50, 46, 48>>",
            "!.version = Present([major |-> 2, minor |-> 0]), !.why = Absent])",
            // The text `2`, refused where it ends, in the release itself.
            " = <<50>>",
        ] {
            assert!(model.contains(expected), "missing {expected:?} in\n{model}");
        }
    }

    /// docs/adr/0115, D15 and docs/adr/0156, D17: the connection of ISO
    /// 15765-2 transport the properties judge holds CANTP-1 to CANTP-4 of is
    /// written for TLC: its frames the eight the exploration names, its
    /// deployment chosen at the start from the two named, its input at every
    /// turn from both values, each a bound of the verdicts named as the gate
    /// reads them, and the algorithms its conditions and blocks call written
    /// as operators the calls answer. The variant built with
    /// `relay-every-request` keeps the row that hands on a second request,
    /// and the one built with no feature on does not. Turns red if the
    /// connection's model is refused, a bound is named otherwise than the
    /// gate's lines say, a value the environment gives is chosen at another
    /// moment, a call is written as anything but its operator's answer, or
    /// the features are not given the projection.
    #[test]
    fn the_connection_of_can_transport_is_written_for_tlc() {
        let written = |exploration: &str| {
            write(
                &read(
                    &fixture("cantp_properties.scxml"),
                    &fixture(exploration),
                    document_model::Reading::default(),
                )
                .expect("the documents"),
            )
            .expect("a module")
        };
        let plain = written("cantp_exploration.scxml");
        assert_eq!(plain.most, 3);
        assert_eq!(plain.machine.tables.past_tlc, Vec::<i128>::new());
        assert_eq!(
            plain.machine.tables.bounds,
            [
                "the data of the event `cantp.frame` the exploration names (8)",
                "the values of `config` the exploration names (2)",
            ]
        );
        assert_eq!(
            plain.machine.tables.chosen,
            [
                ("config".to_string(), document_model::Chosen::Deployed),
                ("listening".to_string(), document_model::Chosen::Sampled),
            ]
        );
        let model = format!("{}{}", plain.machine.text, plain.machine.flat);
        for expected in [
            "DocAlgorithm_cantp_pci_type(",
            "DocAlgorithm_cantp_tester_present(",
            "Fail(LoopPasses)",
        ] {
            assert!(model.contains(expected), "missing {expected:?} in\n{model}");
        }
        // Each block that sends a flow control frame assigns before it calls,
        // so the call reads the datamodel those assignments left (`DocThen`),
        // never the one the block started from.
        let call = "DocAlgorithm_cantp_flow_control(0, DocThen";
        let arguments: Vec<&str> = model
            .match_indices(call)
            .filter_map(|(at, _)| model[at + call.len()..].split(')').next())
            .collect();
        assert_eq!(arguments.len(), 2, "{model}");
        assert!(
            arguments
                .iter()
                .all(|argument| argument.ends_with(".block")),
            "{arguments:?}"
        );
        let relayed = "Add(\"uint8\", data.pending, 1)";
        assert!(!model.contains(relayed), "{model}");
        let relay = written("cantp_relay_exploration.scxml");
        let model = format!("{}{}", relay.machine.text, relay.machine.flat);
        assert!(model.contains(relayed), "missing {relayed:?} in\n{model}");
    }

    /// The module of the fixture's `properties`, read with `exploration`.
    fn written_of(properties: &str, exploration: &str) -> PropertiesModule {
        write(
            &read(
                &fixture(properties),
                &fixture(exploration),
                document_model::Reading::default(),
            )
            .expect("the documents"),
        )
        .expect("a module")
    }

    /// docs/adr/0230, D3: a run is staged with the definitions of the
    /// properties module that what it reads names, each of those the kept
    /// ones name, and the text around them, in the module's order: a run of
    /// one guarantee holds none of another's. A module whose text was written
    /// over is staged whole. Turns red if a definition a run names is left
    /// out (SANY would refuse the run), one it does not name is kept (its
    /// key would move with a guarantee it does not read), or a module
    /// written over is sliced by places that no longer hold its definitions.
    #[test]
    fn a_run_is_staged_with_the_definitions_it_reads_alone() {
        let written = written_of("turnstile_properties.scxml", "turnstile_exploration.scxml");
        let operator = |req: &str| {
            written
                .guarantees
                .iter()
                .find(|guarantee| guarantee.req == req)
                .map(|guarantee| guarantee.operator.clone())
                .expect("the guarantee")
        };
        let (first, fourth) = (operator("TURN-1"), operator("TURN-4"));
        let config = written.config(Spec::Live, Check::Property(&fourth));
        let sliced = written.text_read_by(&[config.as_str()]);
        let defines = |text: &str, operator: &str| text.contains(&format!("\n{operator} ==\n"));
        assert!(defines(&written.text, &first) && defines(&written.text, &fourth));
        assert!(defines(&sliced, &fourth), "{sliced}");
        assert!(!defines(&sliced, &first), "{sliced}");
        assert!(sliced.starts_with(&written.text[..written.definitions[0].at.start]));
        assert!(
            sliced.ends_with("====\n") || sliced.ends_with("===="),
            "{sliced}"
        );
        let every: Vec<&str> = written
            .definitions
            .iter()
            .map(|definition| definition.operator.as_str())
            .collect();
        let named = every.join(" ");
        assert_eq!(
            written.text_read_by(&[named.as_str()]),
            written.text,
            "a run that names every definition is staged with the module whole"
        );
        let mut over = written.clone();
        over.text = format!("\\* written over\n{}", written.text);
        assert_eq!(
            over.text_read_by(&[config.as_str()]),
            over.text,
            "a module written over is staged whole"
        );
    }

    /// docs/adr/0156, D17: an enum value and a list of union values are sent
    /// as the fields of an event whose schema imports the enum's and the
    /// union's documents under other aliases than the machine's, and the
    /// machine reads the mark back. An enum and a union are each one kind by
    /// its document, as every lane's judge holds it, so the machine has its
    /// model; the gate judges the fixture under TLC too. Turns red if
    /// `Held`'s equality or `same_one_value` reads an enum's or a union's
    /// alias again, so the send is refused for a field of another kind.
    #[test]
    fn an_enum_and_a_union_sent_under_other_aliases_of_their_documents_have_their_model() {
        let module = written_of(
            "aliased_kinds_properties.scxml",
            "aliased_kinds_exploration.scxml",
        );
        let model = format!("{}{}", module.machine.text, module.machine.flat);
        assert!(model.contains("\"late\""), "{model}");
    }

    /// docs/adr/0162, D13: a desk that keeps a share rounded once to two
    /// fraction digits and judges it against its target has its model, its
    /// shares named by the exploration as decimal texts, and its properties
    /// read each decimal as the number it is, at the scale its type gives it.
    /// The gate judges the pair under TLC, and its twin that truncates. Turns
    /// red if a decimal has no kind a property reads, if one is compared with
    /// an integer by its coefficient, or if a rounding loses its mode.
    #[test]
    fn a_property_reads_a_decimal_as_the_number_it_is() {
        let module = written_of(
            "decimal_target_properties.scxml",
            "decimal_target_exploration.scxml",
        );
        for expected in [
            // The tie, 94.995, named in the exploration by its text.
            "Variant(\"Ev_share_2emeasured\", [share |-> 94995])",
            // The two of one scale by their coefficients, and the mean with an
            // integer, a decimal of no fraction digits.
            "((obs.data.share < obs.data.least) \\/ obs.data.met)",
            "(DecimalOrder(0, 2, obs.data.mean, 100) <= 0)",
        ] {
            assert!(
                module.text.contains(expected),
                "missing {expected:?} in\n{}",
                module.text
            );
        }
        let model = format!("{}{}", module.machine.text, module.machine.flat);
        for expected in [
            "InDecimal(5, d.kept)",
            "DecimalQuantize(6, 0, 1, DocThen9.share, \"ties_to_even\")",
            "(<<107, 101, 112, 116, 32>> \\o CoefficientText(2, DocThen22.kept))",
        ] {
            assert!(model.contains(expected), "missing {expected:?} in\n{model}");
        }
    }

    /// docs/adr/0156, D17: a timer whose delay is a text computed at run
    /// time, a count the deployment supplies joined to its unit
    /// (`cfg.ms + 'ms'`), has its model: the deployment chosen from the two
    /// the exploration names, the delay the text the count's digits and the
    /// unit spell, and, the count being signed, tested as a time before the
    /// send. The gate's run of this fixture is what makes TLC read Values.tla
    /// through that test. Turns red if the delay is refused, spelled other
    /// than by DecimalText, sent without the test, or the deployment is no
    /// bound of the verdicts.
    #[test]
    fn a_delay_the_deployment_counts_is_spelled_and_tested_as_a_time() {
        let module = written_of(
            "deployed_delay_properties.scxml",
            "deployed_delay_exploration.scxml",
        );
        assert_eq!(
            module.machine.tables.bounds,
            ["the values of `cfg` the exploration names (2)"]
        );
        let model = format!("{}{}", module.machine.text, module.machine.flat);
        for expected in [
            "CountIsTime(data.cfg.ms, <<109, 115>>)",
            "DecimalText(data.cfg.ms) \\o <<109, 115>>",
        ] {
            assert!(model.contains(expected), "missing {expected:?} in\n{model}");
        }
    }

    /// The alarm of the fixture read with its exploration, judged by the
    /// properties whose guarantees, assumptions and invariants are `body`.
    fn deployed_reads_with(body: &str) -> Documents {
        let mut documents = read(
            &fixture("deployed_reads_properties.scxml"),
            &fixture("deployed_reads_exploration.scxml"),
            document_model::Reading::default(),
        )
        .expect("the documents");
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="deployed_reads_properties">
            <sce:machine src="deployed_reads.scxml"/>
            {body}
            </scxml>"#
        );
        let ForgeDocument::Properties(properties) = forge(&text, "deployed_reads_properties")
        else {
            panic!("a properties document");
        };
        documents.properties.model = properties;
        documents.properties.text = text;
        documents
    }

    /// docs/adr/0115, D15, the amendment of 2026-12-12: a property reads a
    /// value the deployment supplies, which the machine does not publish, as
    /// it reads one the machine publishes: the record the alarm's deployment
    /// supplies, a constant of the run, read by a possibility asked from where
    /// its integer field is above a threshold and its enum field is a
    /// variant, and by an `<sce:always>` that ties a state to the same, each
    /// field written as the model holds it. Turns red if a value the
    /// deployment supplies is no data a property reads (`readable_data`
    /// keeping what the machine publishes alone, so the module is refused),
    /// or a field of it is written otherwise than the model holds it.
    #[test]
    fn a_property_reads_a_value_the_deployment_supplies() {
        let module = written_of(
            "deployed_reads_properties.scxml",
            "deployed_reads_exploration.scxml",
        );
        for expected in [
            "Guarantee1From ==\n    (obs.made /\\ (",
            "obs.data.limits.floor > 0",
            "obs.data.limits.level = \"high\"",
        ] {
            assert!(
                module.text.contains(expected),
                "missing {expected:?} in\n{}",
                module.text
            );
        }
        assert_eq!(module.guarantees.len(), 2);
        assert_eq!(module.guarantees[0].from.as_deref(), Some("Guarantee1From"));
        assert_eq!(
            module.machine.tables.bounds,
            ["the values of `limits` the exploration names (3)"]
        );
    }

    /// docs/adr/0115, D15 and D16, the amendment of 2026-12-12: every form
    /// that reads an observation reads a value the deployment supplies by the
    /// one rule (`readable_data`), the observation before included, and an
    /// invariant of the machine's own state reads it too. An assumption is of
    /// the event that comes alone, and one that reads such a value is refused
    /// as one about the machine. Turns red if a form reads a value the
    /// deployment supplies by a rule of its own, refusing it where another
    /// reads it, or if an assumption reads one.
    #[test]
    fn every_form_reads_a_value_the_deployment_supplies_but_an_assumption() {
        let body = r#"<sce:guarantee>
                <sce:always req="EACH-1" cond="!In('watch') || limits.floor &gt; 0"/>
                <sce:step req="EACH-2" cond="previous(limits.floor) === limits.floor"/>
                <sce:leads-to req="EACH-3"
                    from="In('watch') &amp;&amp; limits.level === Level.high" to="In('alarm')"/>
                <sce:recurs req="EACH-4" cond="In('alarm')" unless="limits.floor === 0"/>
                <sce:possible req="EACH-5" from="limits.floor &gt; 0" cond="In('watch')"/>
            </sce:guarantee>
            <sce:invariant id="armed" cond="!In('alarm') || limits.level === Level.high"/>"#;
        let module = write(&deployed_reads_with(body)).expect("a module");
        assert_eq!(module.guarantees.len(), 5);
        for expected in [
            "before.observation.data.limits.floor",
            "obs.data.limits.floor > 0",
            "obs.data.limits.level = \"high\"",
            "\\* armed\nInvariant1 ==\n",
        ] {
            assert!(
                module.text.contains(expected),
                "missing {expected:?} in\n{}",
                module.text
            );
        }
        let assumed = r#"<sce:assume>
                <sce:always req="ENV-1" cond="limits.floor &gt; 0"/>
            </sce:assume>
            <sce:guarantee>
                <sce:always req="EACH-1" cond="!In('watch') || limits.floor &gt; 0"/>
            </sce:guarantee>"#;
        let (code, found) = refusals_of(write(&deployed_reads_with(assumed)));
        assert_eq!(code, "property-refused", "{found:?}");
        assert!(
            found.iter().any(|refusal| refusal.starts_with(
                "`ENV-1` (<sce:always>): an assumption about the machine itself: it reads \
                 `limits`"
            )),
            "{found:?}"
        );
    }

    /// docs/adr/0115, D15, the amendment of 2026-12-12, and docs/adr/0109,
    /// D12: a property reads a value the deployment supplies as a constant
    /// because the machine never writes it, and a machine that writes one is
    /// refused where its document is read, before any property, by the
    /// statement that writes it. Turns red if the judge of properties reads
    /// a document that writes a value the deployment supplies, or refuses it
    /// by anything but that statement.
    #[test]
    fn a_machine_that_writes_a_value_the_deployment_supplies_is_refused_by_the_statement() {
        match read(
            &fixture("deployed_reads_written_properties.scxml"),
            &fixture("deployed_reads_written_exploration.scxml"),
            document_model::Reading::default(),
        ) {
            Err(Unread::Document(refused)) => match &refused.error {
                ForgeError::Validation(error) => match &**error {
                    crate::forge::error::ValidationError::DeploymentValueAssigned {
                        element,
                        attr,
                        location,
                        value,
                    } => assert_eq!(
                        [
                            element.as_str(),
                            attr.as_str(),
                            location.as_str(),
                            value.as_str()
                        ],
                        ["<assign>", "location", "limits.floor", "limits"]
                    ),
                    other => panic!("expected the write refused, got {other:?}"),
                },
                other => panic!("expected the write refused, got {other:?}"),
            },
            other => panic!("expected the machine refused, got {other:?}"),
        }
    }

    /// docs/adr/0156, D17, amended 2026-12-09: a machine whose 19 `<log>`s
    /// each join texts with a field of the record the deployment supplies,
    /// a variable or a checked operation of them has its model, each log a
    /// step that changes nothing and computes each operation it joins, at the
    /// width it is typed at, for its failure. The gate judges the fixture
    /// under TLC too. Turns red if a log that joins texts is refused again,
    /// or an operation a log joins is not computed.
    #[test]
    fn a_machine_that_logs_joined_texts_has_its_model() {
        let module = written_of(
            "logged_joins_properties.scxml",
            "logged_joins_exploration.scxml",
        );
        let model = format!("{}{}", module.machine.text, module.machine.flat);
        for expected in [
            "Add(\"uint8\", data.n, 250)",
            "Quot(\"uint8\", data.cfg.id, 2)",
            "Sub(\"uint8\", data.cfg.id, data.n)",
            "Add(\"uint8\", data.cfg.id, data.n)",
            "Mul(\"uint8\", data.n, 50)",
        ] {
            assert!(model.contains(expected), "missing {expected:?} in\n{model}");
        }
    }

    /// docs/adr/0156, D17: a machine whose values the lanes hold has its
    /// model whole. An algorithm's constants are the values the build folds
    /// them to; a record local's text field is written from a parameter's
    /// text field and from a literal; a `<data>` of a record whose one field
    /// is a list starts with the list empty, as every lane starts it; and a
    /// list of records of one schema is sent as the field of an event whose
    /// schema imports that document under another alias. The gate judges the
    /// fixture under TLC too. Turns red if a constant is refused or folded to
    /// another value (`Translator::constants`), a record's text field read as
    /// a value is refused again (`Body::text_written`), the bag is refused or
    /// started otherwise (`Writer::bind`, `FieldStart::of`), or two aliases of
    /// one schema are two kinds again (`Held`'s equality).
    #[test]
    fn a_machine_that_holds_constants_text_fields_and_one_schema_twice_has_its_model() {
        let module = written_of(
            "held_values_properties.scxml",
            "held_values_exploration.scxml",
        );
        let model = format!("{}{}", module.machine.text, module.machine.flat);
        for expected in [
            " == 604800\n",
            " == 1209600\n",
            " == <<0, 60, 120, 180>>\n",
            " EXCEPT !.vars.out = [name |-> ",
            ".vars.a.name, rank |-> ",
            " EXCEPT !.vars.out.name = ",
            ".vars.b.name])",
            "bag |-> [ranks |-> <<>>]",
        ] {
            assert!(model.contains(expected), "missing {expected:?} in\n{model}");
        }
    }

    /// The locker of the fixture read with its exploration, judged by the
    /// properties whose guarantees are `body`.
    fn published_values_with(body: &str) -> Documents {
        let mut documents = read(
            &fixture("published_values_text_properties.scxml"),
            &fixture("published_values_exploration.scxml"),
            document_model::Reading::default(),
        )
        .expect("the documents");
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="published_values_properties">
            <sce:machine src="published_values.scxml"/>
            {body}
            </scxml>"#
        );
        let ForgeDocument::Properties(properties) = forge(&text, "published_values_properties")
        else {
            panic!("a properties document");
        };
        documents.properties.model = properties;
        documents.properties.text = text;
        documents
    }

    /// docs/adr/0115, D15; docs/adr/0156, D17: a property reads a text the
    /// machine publishes in the form its model holds a text, its code points:
    /// a string compared with it is a text of its code points and not an
    /// event's name, and `len()` of it is its UTF-8 bytes as the model
    /// measures a text of the machine's own. Turns red if a text `<data>` is
    /// no data a property reads (`Facts` of a `sce-static` machine keeping
    /// its integers and booleans alone), a string compared with it is read as
    /// an event's name, or its length is written other than as `Utf8Length`.
    #[test]
    fn a_property_reads_a_text_the_machine_publishes() {
        let module = written_of(
            "published_values_text_properties.scxml",
            "published_values_exploration.scxml",
        );
        for expected in [
            "(obs.data.holder = <<97, 110, 110>>)",
            "(obs.data.holder # <<97, 110, 110>>)",
            "Utf8Length(obs.data.holder) <= 3",
        ] {
            assert!(
                module.text.contains(expected),
                "missing {expected:?} in\n{}",
                module.text
            );
        }
    }

    /// docs/adr/0163, "Amendment (2026-12-27)", V5: a machine that holds a JSON
    /// object of no schema has its model, each value the function of its
    /// members' canonical texts, and a property reads a member of the one it
    /// publishes as the machine does. Turns red if the kind has no
    /// translation, `member()` is read otherwise in either, an optional object
    /// is read where it is absent, or the text of a member is stored in `due`
    /// without the check of its 16 bytes (`fitted_value`).
    #[test]
    fn a_machine_that_holds_a_json_object_of_no_schema_has_its_model() {
        let module = written_of(
            "open_shape_properties.scxml",
            "open_shape_exploration.scxml",
        );
        let model = format!("{}{}", module.machine.text, module.machine.flat);
        for expected in ["IsJsonObject(", ".extra, <<100, 117, 101>>)", "StoreText("] {
            assert!(model.contains(expected), "missing {expected:?} in\n{model}");
        }
        for expected in [
            // The events told, of the object of no member and of {"due":null}.
            "JsonObjectOf(<<>>)",
            "JsonObjectOf(<<<<<<100, 117, 101>>, <<110, 117, 108, 108>>>>>>)",
            "IsPresent(obs.data.last)",
            "JsonMember(VariantGetUnsafe(\"Present\", obs.data.last), <<100, 117, 101>>)",
        ] {
            assert!(
                module.text.contains(expected),
                "missing {expected:?} in\n{}",
                module.text
            );
        }
        assert_eq!(module.unexplored_members(), []);
    }

    /// docs/adr/0163, "Amendment (2026-12-27)", V5: each member the machine or
    /// a property reads is named with every shape of it no object of the
    /// exploration has. Turns red if a read of either is not gathered, or a
    /// shape is said to be judged that no object has.
    #[test]
    fn a_shape_of_a_member_no_object_explored_has_is_named() {
        let module = written_of(
            "open_shape_partial_properties.scxml",
            "open_shape_partial_exploration.scxml",
        );
        let lack = |of: &str| UnexploredMember {
            member: "due".to_string(),
            of: of.to_string(),
            missing: vec![json_object::Shape::Null, json_object::Shape::Nested],
        };
        assert_eq!(
            module.unexplored_members(),
            [lack("_event.data.extra"), lack("last")]
        );
    }

    /// docs/adr/0151, D2; docs/adr/0187, D1: a text is compared with a text
    /// alone and by equality alone, and `len()` takes one value that has a
    /// length, each refused by name as the machine's own expressions are.
    /// Turns red if texts are ordered, a text is compared with an integer,
    /// or `len()` of two values or of a boolean is written.
    #[test]
    fn a_text_is_compared_with_a_text_by_equality_alone() {
        let body = r#"<sce:guarantee>
                <sce:always req="TEXT-1" cond="holder &lt; 'bob'"/>
                <sce:always req="TEXT-2" cond="holder === 3"/>
                <sce:always req="TEXT-3" cond="len(holder, holder) === 3"/>
                <sce:always req="TEXT-4" cond="len(In('held')) === 0"/>
            </sce:guarantee>"#;
        let (code, found) = refusals_of(write(&published_values_with(body)));
        assert_eq!(code, "no-translation", "{found:?}");
        let found = found.join("\n");
        for expected in [
            "`TEXT-1` (<sce:always>): orders texts, an order (docs/adr/0151, D2) no translation \
             of the model writes yet",
            "`TEXT-2` (<sce:always>): compares a string[8] with an integer, which are of no one \
             type",
            "`TEXT-3` (<sce:always>): `len()` of other than one value",
            "`TEXT-4` (<sce:always>): `len()` of a value that is no byte string, text, list, \
             map or set the model holds",
        ] {
            assert!(found.contains(expected), "missing {expected:?} in\n{found}");
        }
    }

    /// docs/adr/0115, D15; docs/adr/0156, D17: a property reads the value of
    /// an enum the machine publishes in the form its model holds one, its
    /// variant's name: a variant named by the alias the machine imports the
    /// enum under is that name, and an integer literal compared with it is
    /// the variant carried as that integer, as the model compares a value of
    /// the enum of the machine's own. Turns red if an enum `<data>` is no
    /// data a property reads, `Mode.busy` is read as no variant (`Facts`
    /// keeping no enums), or `0` is compared with the name as an integer.
    #[test]
    fn a_property_reads_a_value_of_an_enum_the_machine_publishes() {
        let module = written_of(
            "published_values_enum_properties.scxml",
            "published_values_exploration.scxml",
        );
        for expected in ["(obs.data.mode = \"busy\")", "(obs.data.mode = \"idle\")"] {
            assert!(
                module.text.contains(expected),
                "missing {expected:?} in\n{}",
                module.text
            );
        }
    }

    /// docs/adr/0156, D17: a value of an enum is compared by equality alone,
    /// with a value of the same enum or a literal of the integer a variant
    /// is carried as; a variant the enum does not declare and a string,
    /// which is an event's name, are refused by name. Turns red if values of
    /// an enum are ordered, compared with a text or with an event's name, or
    /// a variant the enum does not declare is read.
    #[test]
    fn a_value_of_an_enum_is_compared_with_its_enum_by_equality_alone() {
        let body = r#"<sce:guarantee>
                <sce:always req="ENUM-1" cond="mode &lt; Mode.busy"/>
                <sce:always req="ENUM-2" cond="mode === holder"/>
                <sce:always req="ENUM-3" cond="mode === Mode.gone"/>
                <sce:always req="ENUM-4" cond="mode === 'busy'"/>
            </sce:guarantee>"#;
        let (code, found) = refusals_of(write(&published_values_with(body)));
        assert_eq!(code, "no-translation", "{found:?}");
        let found = found.join("\n");
        for expected in [
            "`ENUM-1` (<sce:always>): orders values of the enum `Mode`, which the model \
             compares by equality alone",
            "`ENUM-2` (<sce:always>): compares a value of the enum `Mode` with a string[8], \
             which are of no one type",
            "`ENUM-3` (<sce:always>): `Mode.gone` is no variant of the enum",
            "`ENUM-4` (<sce:always>): compares a value of the enum `Mode` with an event name, \
             which are of no one type",
        ] {
            assert!(found.contains(expected), "missing {expected:?} in\n{found}");
        }
    }

    /// docs/adr/0115, D15; docs/adr/0156, D17: a property reads a field of a
    /// record the machine publishes as the model reads a field of a record
    /// of the machine's own, of the type its kind is read as, through the
    /// record's name and through `previous()` of it. Turns red if a record
    /// `<data>` is no data a property reads, a member of a `<data>` is read
    /// as one of an observer, or a field of what is no name is refused.
    #[test]
    fn a_property_reads_a_field_of_a_record_the_machine_publishes() {
        let module = written_of(
            "published_values_record_properties.scxml",
            "published_values_exploration.scxml",
        );
        for expected in [
            "obs.data.slot.number <= 2",
            "obs.data.slot.open",
            "before.observation.data.slot.number <= obs.data.slot.number",
        ] {
            assert!(
                module.text.contains(expected),
                "missing {expected:?} in\n{}",
                module.text
            );
        }
    }

    /// docs/adr/0156, D17: a field is read of a record alone and by a name
    /// its schema declares, and a record is compared with a record alone.
    /// Turns red if a field the schema does not declare or a field of a text
    /// is read, or a record is compared with an integer.
    #[test]
    fn a_field_is_read_of_a_record_by_a_name_its_schema_declares() {
        let body = r#"<sce:guarantee>
                <sce:always req="REC-1" cond="slot.width === 0"/>
                <sce:always req="REC-2" cond="holder.size === 0"/>
                <sce:always req="REC-3" cond="slot === 0"/>
            </sce:guarantee>"#;
        let (code, found) = refusals_of(write(&published_values_with(body)));
        assert_eq!(code, "no-translation", "{found:?}");
        let found = found.join("\n");
        for expected in [
            "`REC-1` (<sce:always>): `width` is no field of the record `Slot`",
            "`REC-2` (<sce:always>): `.size` of a string[8], and a property reads a field of \
             a record alone",
            "`REC-3` (<sce:always>): compares a record `Slot` with an integer, which are of \
             no one type",
        ] {
            assert!(found.contains(expected), "missing {expected:?} in\n{found}");
        }
    }

    /// docs/adr/0055; docs/adr/0156, D17: a property reads an optional value
    /// the machine publishes as the model holds one: `null` compared with
    /// it is whether it is absent, and a value compared with it is present
    /// and equal, each written as the model compares an optional value of
    /// the machine's own. Turns red if `null` is refused where an optional
    /// value is compared with it, `!== null` is written as a negation of a
    /// negation, or a present value is compared without `IsPresent`.
    #[test]
    fn a_property_reads_an_optional_value_the_machine_publishes() {
        let module = written_of(
            "published_values_optional_properties.scxml",
            "published_values_exploration.scxml",
        );
        for expected in [
            "(~IsPresent(obs.data.since))",
            "IsPresent(obs.data.since)",
            "(IsPresent(obs.data.since) /\\ (VariantGetUnsafe(\"Present\", obs.data.since) = \
             obs.data.slot.number))",
        ] {
            assert!(
                module.text.contains(expected),
                "missing {expected:?} in\n{}",
                module.text
            );
        }
        assert!(!module.text.contains("~(~IsPresent"), "{}", module.text);
    }

    /// docs/adr/0055: `null` is the absent value of an optional value alone,
    /// and an optional value is compared by equality alone with a value of
    /// the kind it holds. Turns red if an optional value is ordered or
    /// compared with a text, or `null` is compared with what is no optional
    /// value.
    #[test]
    fn null_is_compared_with_an_optional_value_alone() {
        let body = r#"<sce:guarantee>
                <sce:always req="OPT-1" cond="since &lt; 3"/>
                <sce:always req="OPT-2" cond="holder === null"/>
                <sce:always req="OPT-3" cond="since === holder"/>
                <sce:always req="OPT-4" cond="null === null"/>
            </sce:guarantee>"#;
        let (code, found) = refusals_of(write(&published_values_with(body)));
        assert_eq!(code, "no-translation", "{found:?}");
        let found = found.join("\n");
        for expected in [
            "`OPT-1` (<sce:always>): orders an optional value, which the model compares by \
             equality alone",
            "`OPT-2` (<sce:always>): compares a string[8] with null, the absent value of an \
             optional value alone",
            "`OPT-3` (<sce:always>): compares an optional uint8 with a string[8], which are \
             of no one type",
            "`OPT-4` (<sce:always>): null or undefined, which the model's data do not hold",
        ] {
            assert!(found.contains(expected), "missing {expected:?} in\n{found}");
        }
    }

    /// docs/adr/0115, D16: an invariant reads every <data> of the machine,
    /// published or not, is stated as an <sce:always> is with each part made
    /// stronger, and is written apart from the guarantees and from what
    /// composition reads. Turns red if an invariant is dropped, read only
    /// through the published data, listed among the guarantees or the
    /// contract's kept guarantees, or written with no stronger parts.
    #[test]
    fn an_invariant_reads_every_data_of_the_machine() {
        let module = written_of(
            "published_values_invariant_properties.scxml",
            "published_values_exploration.scxml",
        );
        let guarantees: Vec<&str> = module.guarantees.iter().map(|g| g.req.as_str()).collect();
        assert_eq!(guarantees, ["HELD-1"]);
        let invariants: Vec<(&str, &str, &str)> = module
            .invariants
            .iter()
            .map(|invariant| {
                (
                    invariant.req.as_str(),
                    invariant.form,
                    invariant.operator.as_str(),
                )
            })
            .collect();
        assert_eq!(
            invariants,
            [
                ("takes_counted", "invariant", "Invariant1"),
                ("taken_where_held", "invariant", "Invariant2"),
            ]
        );
        for invariant in &module.invariants {
            assert_eq!(invariant.judged, Judged::Invariant);
            assert!(!invariant.strengthened.is_empty(), "{invariant:?}");
        }
        assert!(
            module
                .text
                .contains("\\* takes_counted\nInvariant1 ==\n    obs.made => ("),
            "{}",
            module.text
        );
        assert!(module.text.contains("obs.data.takes"), "{}", module.text);
        let kept: Vec<&str> = module
            .contract
            .kept
            .iter()
            .map(|(req, _)| req.as_str())
            .collect();
        assert_eq!(kept, ["HELD-1"]);
    }

    /// docs/adr/0115, D16: a guarantee reads no <data> the machine does not
    /// publish, and an invariant reads nothing but the machine's states and
    /// its <data>: the event, the sends, the calls and the observation before
    /// are each refused by name. Turns red if a guarantee reads an
    /// unpublished <data>, or an invariant reads `_event`, `sent()`,
    /// `called()`, `previous()` or a count (`PropertyScope::count`).
    #[test]
    fn an_invariant_reads_a_state_alone() {
        let body = r#"<sce:guarantee>
                <sce:always req="HELD-1" cond="takes &lt;= 3"/>
            </sce:guarantee>
            <sce:invariant id="by_event" cond="_event.name !== 'take' || takes &gt;= 1"/>
            <sce:invariant id="by_sends" cond="!sent('#peer', 'x')"/>
            <sce:invariant id="by_previous" cond="takes &gt;= previous(takes)"/>
            <sce:invariant id="by_count" cond="sentCount('#peer', 'x') === 0"/>
            <sce:invariant id="by_calls" cond="!called('x')"/>"#;
        let (code, found) = refusals_of(write(&published_values_with(body)));
        assert_eq!(code, "no-translation", "{found:?}");
        let found = found.join("\n");
        let alone = "in an invariant, which reads the machine's states and its <data> alone: \
                     what came before or around a state is a guarantee's to read";
        for expected in [
            "`HELD-1` (<sce:always>): `takes` is a <data> the machine does not publish".to_string(),
            format!("`by_event` (<sce:invariant>): _event.name {alone}"),
            format!("`by_sends` (<sce:invariant>): sent() {alone}"),
            format!("`by_previous` (<sce:invariant>): previous() {alone}"),
            format!("`by_count` (<sce:invariant>): sentCount() {alone}"),
            format!("`by_calls` (<sce:invariant>): called() {alone}"),
        ] {
            assert!(
                found.contains(&expected),
                "missing {expected:?} in\n{found}"
            );
        }
    }

    /// The desk of the fixture read with its exploration, judged by the
    /// properties whose guarantees and assumptions are `body`.
    fn desk_with(body: &str) -> Documents {
        let mut documents = read(
            &fixture("sends_properties.scxml"),
            &fixture("sends_exploration.scxml"),
            document_model::Reading::default(),
        )
        .expect("the documents");
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="sends_properties">
            <sce:machine src="sends_desk.scxml"/>
            {body}
            </scxml>"#
        );
        let ForgeDocument::Properties(properties) = forge(&text, "sends_properties") else {
            panic!("a properties document");
        };
        documents.properties.model = properties;
        documents.properties.text = text;
        documents
    }

    /// docs/adr/0214, D1 and D4: a machine that sends out of its session
    /// tells each send as an output of the step that makes it, the history
    /// variable `sending` gathers those the steps of a macrostep tell, the
    /// observation at its end holds them (`sent`), and `sent()` reads one by
    /// where it goes, its event and a field of its data. A delayed send out
    /// of the session that comes due is observed where the machine is at
    /// rest, and gathered with the macrostep's where it is not. Turns red if
    /// the desk's sends are refused or put on its own queue, an arrival
    /// moves what was gathered, a delayed send coming due is not observed or
    /// observes an event taken, a macrostep's sends are carried into the
    /// next, or `sent()` reads a send by less than its destination, its
    /// event and the field written.
    #[test]
    fn an_observation_holds_the_sends_its_macrostep_told() {
        let desk = written_of("sends_properties.scxml", "sends_exploration.scxml");
        let sent = |to: &str, event: &str| Sent {
            to: to.to_string(),
            via: String::new(),
            event: event.to_string(),
        };
        assert_eq!(
            desk.machine.tables.sends,
            BTreeSet::from([
                sent("#clerk", "desk.answer"),
                sent("#ledger", "ledger.reserve"),
                Sent {
                    to: String::new(),
                    via: "sce:journal".to_string(),
                    event: "desk.settled".to_string(),
                },
            ])
        );
        let model = format!("{}{}", desk.machine.text, desk.machine.flat);
        for expected in [
            "Variant(\"Send\", [to |-> \"#ledger\", via |-> \"\", event |-> ",
            "Variant(\"Send\", [to |-> \"#clerk\", via |-> \"\", event |-> ",
            "Variant(\"Send\", [to |-> \"\", via |-> \"sce:journal\", event |-> ",
            "Send({to: Str, via: Str, event: $event})",
        ] {
            assert!(model.contains(expected), "missing {expected:?} in\n{model}");
        }
        let text = &desk.text;
        for expected in [
            "VARIABLES taking, obs, before, observers, sending\n",
            "pvars == <<vars, taking, obs, before, observers, sending>>\n",
            "NoObservation == [made |-> FALSE, event |-> DocNoEvent, conf |-> {}, data |-> \
             DocData0, sent |-> {}]\n",
            "StepSends ==\n    {VariantGetUnsafe(\"Send\", told'.called[i]) :\n        i \\in {j \
             \\in DOMAIN told'.called : VariantTag(told'.called[j]) = \"Send\"}}\n",
            "                    data |-> datamodel', sent |-> sending \\cup StepSends]\n         \
             /\\ observers' = ObserversTaking(observers, taking')\n         /\\ sending' = \
             {}\n    ELSE /\\ UNCHANGED <<obs, before, observers>>\n         /\\ sending' = \
             sending \\cup StepSends\n",
            "    /\\ sending = {}\n",
            "PArrive(e) == Arrive(e) /\\ Assumed(e) /\\ UNCHANGED <<taking, obs, before, \
             observers, sending>>\n",
            "PDue(i) == Due(i) /\\ ObserveDue /\\ UNCHANGED <<taking>>\n",
            "DueObserved == StepSends # {} /\\ AtRestAfter\n",
            "ObserveDue ==\n    IF DueObserved\n    THEN /\\ before' = [observation |-> obs, \
             observers |-> observers]\n         /\\ obs' = [obs EXCEPT !.event = DocNoEvent, \
             !.sent = sending \\cup StepSends]\n         /\\ sending' = {}\n         /\\ \
             UNCHANGED observers\n    ELSE /\\ UNCHANGED <<obs, before, observers>>\n         \
             /\\ sending' = sending \\cup StepSends\n",
            "(\\E sentOut1 \\in obs.sent : <<sentOut1.to, sentOut1.via>> \\in {<<\"#ledger\", \
             \"\">>} /\\ VariantTag(sentOut1.event) = \"Ev_ledger_2ereserve\" /\\ \
             (VariantGetUnsafe(\"Ev_ledger_2ereserve\", sentOut1.event).seat = obs.data.seat))",
            "(\\E sentOut1 \\in obs.sent : <<sentOut1.to, sentOut1.via>> \\in {<<\"#clerk\", \
             \"\">>} /\\ VariantTag(sentOut1.event) = \"Ev_desk_2eanswer\" /\\ \
             (VariantGetUnsafe(\"Ev_desk_2eanswer\", sentOut1.event).seat = 1))",
            // D5: a fact said into the journal is read by the journal's
            // processor, the send naming no target.
            "(\\E sentOut1 \\in obs.sent : <<sentOut1.to, sentOut1.via>> \\in {<<\"\", \
             \"sce:journal\">>} /\\ VariantTag(sentOut1.event) = \"Ev_desk_2esettled\" /\\ \
             (VariantGetUnsafe(\"Ev_desk_2esettled\", sentOut1.event).seat = 1) /\\ \
             (VariantGetUnsafe(\"Ev_desk_2esettled\", sentOut1.event).granted = \
             obs.data.granted))",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // The control: a machine that sends nothing out keeps no such
        // variable, and its observation is as it was.
        let shapes = written_of(
            "static_shapes_properties.scxml",
            "static_shapes_exploration.scxml",
        );
        assert!(shapes.machine.tables.sends.is_empty());
        assert!(
            shapes.text.contains("VARIABLES taking, obs, observers\n"),
            "{}",
            shapes.text
        );
        assert!(!shapes.text.contains("sending"), "{}", shapes.text);
    }

    /// docs/adr/0172, D3: where the machine reads the turn's instant and
    /// makes a send with a delay, the module holds one clock. The history
    /// variable `dueAt` keeps, by the mark of each send pending, the instant
    /// the send may come due from: the instant of the turn that made it and
    /// its delay in whole milliseconds, one past the last moment where no
    /// moment the exploration names reaches it. Every step of the
    /// interpreter gives `dueAt` the sends it leaves pending, a send comes
    /// due only in a turn whose instant has reached its own, an arrival
    /// leaves the clock as it is, and a behaviour that ends where the
    /// model's time does breaks no progress guarantee. Turns red if a step
    /// leaves `dueAt` unsaid, a send comes due with no word of the instant,
    /// the delay is measured from another instant than the turn's, a send
    /// that waits past the last moment is taken for a machine that waits
    /// for ever, or a machine with no clock is given one.
    #[test]
    fn a_send_with_a_delay_comes_due_against_the_instant_the_machine_reads() {
        let watch = written_of("watch_properties.scxml", "watch_exploration.scxml");
        assert!(watch.machine.tables.delays);
        assert_eq!(watch.machine.tables.last_moment, Some(300));
        assert_eq!(
            watch.machine.tables.bounds,
            ["the moments of `_x.now_ms` the exploration names (4)"]
        );
        let text = &watch.text;
        for expected in [
            "VARIABLES taking, obs, observers, dueAt\n",
            "pvars == <<vars, taking, obs, observers, dueAt>>\n",
            "LastMoment == 300\n",
            "NoneDue == [p_n \\in {} |-> 0]\n",
            "DueFrom(p_now, p_t) ==\n    LET p_wait == MillisUpTo(p_t, LastMoment)\n    IN  IF \
             p_now + p_wait > LastMoment THEN LastMoment + 1 ELSE p_now + p_wait\n",
            "DueAfter(p_r) ==\n    [p_n \\in PendingMarks(DelayedSeq(p_r.m.delayed)) |->\n        \
             IF p_n \\in DOMAIN dueAt THEN dueAt[p_n]\n        ELSE \
             DueFrom(datamodel._x_now_ms, MadeDelay(p_r.m.made, p_n))]\n",
            "DueOnClock(i) ==\n    LET p_n == DelayedAt(delayed, i).mark\n    IN  /\\ \
             datamodel'._x_now_ms >= dueAt[p_n]\n        /\\ dueAt' = [p_k \\in DOMAIN dueAt \\ \
             {p_n} |-> dueAt[p_k]]\n",
            "TimeEnded == \\E p_n \\in DOMAIN dueAt : dueAt[p_n] > LastMoment\n",
            "    /\\ dueAt = NoneDue\n",
            "PStart == Start /\\ taking' = Taking /\\ Observe /\\ dueAt' = DueAfter(StartResult)\n",
            "PEventless == Eventless /\\ taking' = Taking /\\ Observe /\\ dueAt' = \
             DueAfter(EventlessResult)\n",
            "PInternal == Internal /\\ taking' = Taking /\\ Observe /\\ dueAt' = \
             DueAfter(InternalResult)\n",
            "PExternal == External /\\ taking' = Taking /\\ Observe /\\ dueAt' = \
             DueAfter(ExternalResult)\n",
            "PStop == Stop /\\ taking' = Taking /\\ Observe /\\ dueAt' = DueAfter(StopResult)\n",
            "PArrive(e) == Arrive(e) /\\ Assumed(e) /\\ UNCHANGED <<taking, obs, observers, \
             dueAt>>\n",
            "PDue(i) == Due(i) /\\ DueOnClock(i) /\\ UNCHANGED <<taking, obs, observers>>\n",
            "BoundReached == <>[]BoundRefuses \\/ <>[]CutHere \\/ <>[]TimeEnded\n",
            "Guarantee4 ==\n    BoundReached \\/ (",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // The machine's own model reads the instant in the delay it computes:
        // the count the document joins to its unit, as the build reads it.
        let model = format!("{}{}", watch.machine.text, watch.machine.flat);
        for expected in [
            "RaisedLater(",
            "DecimalText(",
            " \\o <<109, 115>>)",
            "Cancelled(",
            "data._x_now_ms",
        ] {
            assert!(model.contains(expected), "missing {expected:?} in\n{model}");
        }
        // The controls: a machine whose sends wait and which reads no
        // instant has no clock, and is written as it was.
        let timer = written_of(
            "internal_timer_properties.scxml",
            "internal_timer_exploration.scxml",
        );
        assert!(timer.machine.tables.delays);
        assert_eq!(timer.machine.tables.last_moment, None);
        for unexpected in ["dueAt", "LastMoment", "TimeEnded"] {
            assert!(
                !timer.text.contains(unexpected),
                "{unexpected:?} in\n{}",
                timer.text
            );
        }
        assert!(
            timer
                .text
                .contains("PDue(i) == Due(i) /\\ UNCHANGED <<taking, obs, observers>>\n"),
            "{}",
            timer.text
        );
    }

    /// docs/adr/0172, D3: a machine has a clock where its model holds the
    /// instant and it makes a send with a delay, and nowhere else; a last
    /// moment past what a delay is read up to within TLC's integers is a
    /// problem of the exploration that names it, said by the moment. Turns
    /// red if a clock is given a machine with no delay or no instant, kept
    /// from one that has both, or written over a moment its delays cannot be
    /// read up to.
    #[test]
    fn a_clock_is_of_a_machine_that_reads_the_instant_and_delays_a_send() {
        let tables = |delays: bool, last_moment: Option<i128>| document_model::ModelTables {
            delays,
            last_moment,
            ..Default::default()
        };
        assert_eq!(Clock::of(&tables(false, None)), Ok(None));
        assert_eq!(Clock::of(&tables(true, None)), Ok(None));
        assert_eq!(Clock::of(&tables(false, Some(300))), Ok(None));
        assert_eq!(
            Clock::of(&tables(true, Some(300))),
            Ok(Some(Clock { last: 300 }))
        );
        assert_eq!(
            Clock::of(&tables(true, Some(MOST_LAST_MOMENT))),
            Ok(Some(Clock {
                last: MOST_LAST_MOMENT
            }))
        );
        assert_eq!(
            Clock::of(&tables(false, Some(MOST_LAST_MOMENT + 1))),
            Ok(None)
        );
        let past = Clock::of(&tables(true, Some(MOST_LAST_MOMENT + 1)))
            .expect_err("a moment no delay is read up to");
        assert!(
            past.starts_with("names the moment 214748363 for `_x.now_ms`, "),
            "{past}"
        );
        assert!(past.ends_with("at most 214748362"), "{past}");

        // The same moment named for the watch is a problem of its
        // exploration, and the watch then has no module.
        let mut documents = read(
            &fixture("watch_properties.scxml"),
            &fixture("watch_exploration.scxml"),
            document_model::Reading::default(),
        )
        .expect("the documents");
        let text = documents.exploration.text.replace(
            "<sce:value>300</sce:value>",
            "<sce:value>214748363</sce:value>",
        );
        let ForgeDocument::Exploration(explored) = forge(&text, "watch_exploration") else {
            panic!("an exploration document");
        };
        documents.exploration.model = explored;
        documents.exploration.text = text;
        match write(&documents) {
            Err(FormalError::Declaration { problems, .. }) => {
                assert_eq!(problems, [past]);
            }
            other => panic!(
                "a declaration's problem, and not {:?}",
                other.map(|_| "a module")
            ),
        }
    }

    /// docs/adr/0214, D4: `sent()` reads a send the machine makes, by a
    /// field of its data compared as a condition compares a value of its
    /// kind, in a guarantee; each other use is refused by what is wrong with
    /// it. Turns red if a send the machine never makes is read as one never
    /// told (which would pass for nothing), a field the event does not carry
    /// is read or one is held to a value of another kind, or an assumption
    /// reads what the machine sent.
    #[test]
    fn sent_reads_a_send_the_machine_makes_and_nothing_else() {
        let always = |conds: &[&str]| {
            let properties: Vec<String> = conds
                .iter()
                .enumerate()
                .map(|(at, cond)| format!(r#"<sce:always req="S-{}" cond="{cond}"/>"#, at + 1))
                .collect();
            format!("<sce:guarantee>{}</sce:guarantee>", properties.join(""))
        };
        let granted = write(&desk_with(&always(&[
            "!In('idle') || !sent('#clerk', 'desk.answer', {granted: true}) || seat &lt;= 1",
        ])))
        .expect("a module");
        assert!(
            granted.text.contains(
                "(VariantGetUnsafe(\"Ev_desk_2eanswer\", sentOut1.event).granted = TRUE))"
            ),
            "{}",
            granted.text
        );
        let (kind, refusals) = refusals_of(write(&desk_with(&always(&[
            "sent('#nobody', 'ledger.reserve')",
            "sent('#ledger', 'ledger.reserve', {row: 1})",
            "sent('#ledger', 'ledger.reserve', {seat: true})",
            "sent('#ledger')",
        ]))));
        assert_eq!(kind, "no-translation");
        assert_eq!(
            refusals,
            [
                "`S-1` (<sce:always>): the machine makes no send of `ledger.reserve` to \
                 `#nobody`, so sent() of it reads nothing",
                "`S-2` (<sce:always>): `row` is no field of the data the event \
                 `ledger.reserve` carries",
                "`S-3` (<sce:always>): the field `seat` of the event `ledger.reserve`: compares \
                 an integer with a boolean, which ECMAScript converts",
                "`S-4` (<sce:always>): sent() takes where a send goes and its event, each \
                 written as a string, and after them the fields its data must have, written \
                 as an object",
            ]
        );
        let assumed = format!(
            r#"<sce:assume><sce:always req="ENV-1" cond="sent('#ledger', 'ledger.reserve')"/></sce:assume>{}"#,
            always(&["seat &lt;= 1"])
        );
        let (kind, refusals) = refusals_of(write(&desk_with(&assumed)));
        assert_eq!(kind, "property-refused");
        assert_eq!(refusals.len(), 1, "{refusals:?}");
        assert!(
            refusals[0].contains(
                "an assumption about the machine itself: it reads sent('#ledger', \
                 'ledger.reserve')"
            ),
            "{refusals:?}"
        );
    }

    /// The machine that keeps a common cause, read with the exploration that
    /// waits for it to settle, judged by the properties whose guarantees and
    /// assumptions are `body`.
    fn common_cause_with(body: &str) -> Documents {
        let mut documents = read(
            &fixture("common_cause_properties.scxml"),
            &fixture("common_cause_exploration.scxml"),
            document_model::Reading::default(),
        )
        .expect("the documents");
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="common_cause_properties">
            <sce:machine src="common_cause.scxml"/>
            {body}
            </scxml>"#
        );
        let ForgeDocument::Properties(properties) = forge(&text, "common_cause_properties") else {
            panic!("a properties document");
        };
        documents.properties.model = properties;
        documents.properties.text = text;
        documents
    }

    /// docs/adr/0214, the amendment of 2026-12-14: a machine whose condition
    /// reads a call of the host gathers, in the history variable `calling`,
    /// the calls of that operation the steps of a macrostep tell, the
    /// observation at its end holds them (`called`), and `called()` reads
    /// one by its operation. The call is made on entering reinit, a state
    /// passed inside the macrostep a fault starts, and read where it ends.
    /// Turns red if `called()` is refused or read of the last step alone, a
    /// macrostep's calls are carried into the next or left out of the
    /// observation at its end, an arrival moves what was gathered, or a
    /// machine that reads no call keeps the variable.
    #[test]
    fn an_observation_holds_the_calls_its_macrostep_made() {
        let cause = written_of(
            "common_cause_properties.scxml",
            "common_cause_exploration.scxml",
        );
        assert_eq!(
            cause.machine.tables.calls,
            BTreeSet::from(["reinit_deserializer".to_string()])
        );
        assert!(cause.machine.tables.sends.is_empty());
        let text = &cause.text;
        for expected in [
            "VARIABLES taking, obs, observers, calling\n",
            "NoObservation == [made |-> FALSE, event |-> DocNoEvent, conf |-> {}, data |-> \
             DocData0, called |-> {}]\n",
            "StepCalls ==\n    {told'.called[i] :\n        i \\in {j \\in DOMAIN told'.called : \
             VariantTag(told'.called[j]) \\in {\"Call_reinit__deserializer\"}}}\n",
            "                    data |-> datamodel', called |-> calling \\cup StepCalls]\n         \
             /\\ observers' = ObserversTaking(observers, taking')\n         /\\ calling' = \
             {}\n    ELSE /\\ UNCHANGED <<obs, observers>>\n         /\\ calling' = \
             calling \\cup StepCalls\n",
            "    /\\ calling = {}",
            "UNCHANGED <<taking, obs, observers, calling>>",
            "(\\E calledOut1 \\in obs.called : VariantTag(calledOut1) = \
             \"Call_reinit__deserializer\")",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // The machine sends nothing out of its session, so nothing comes due
        // that an observation says.
        for absent in ["sending", "StepSends", "ObserveDue"] {
            assert!(!text.contains(absent), "{absent} in\n{text}");
        }
        // The control: the same machine judged by a property that reads no
        // call keeps no such variable, and its observation is as it was.
        let unread = write(&common_cause_with(
            r#"<sce:assume><sce:arrival when="settled"/></sce:assume>
            <sce:guarantee><sce:possible req="CAUSE-2" cond="In('held')"/></sce:guarantee>"#,
        ))
        .expect("a module");
        assert!(
            unread.text.contains("VARIABLES taking, obs, observers\n"),
            "{}",
            unread.text
        );
        for absent in ["calling", "StepCalls", "called |->"] {
            assert!(
                !unread.text.contains(absent),
                "{absent} in\n{}",
                unread.text
            );
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-14: `called()` of an
    /// operation the machine calls no more is refused by name, never read as
    /// a call no step made (which would let a possibility over it fail, or a
    /// guarantee pass, for nothing). Turns red if `Observed::called` reads an
    /// operation the model's calls do not hold.
    #[test]
    fn called_of_an_operation_the_machine_no_longer_calls_is_refused_by_name() {
        let mut documents = read(
            &fixture("common_cause_properties.scxml"),
            &fixture("common_cause_exploration.scxml"),
            document_model::Reading::default(),
        )
        .expect("the documents");
        documents
            .machine
            .model
            .states
            .get_mut("reinit")
            .expect("the state reinit")
            .on_entry_blocks
            .clear();
        let (kind, refusals) = refusals_of(write(&documents));
        assert_eq!(kind, "no-translation");
        assert_eq!(refusals.len(), 1, "{refusals:?}");
        assert!(
            refusals[0].starts_with("`CAUSE-1` (<sce:possible>)"),
            "{refusals:?}"
        );
        assert!(
            refusals[0].ends_with(
                "the machine makes no call of the host's operation `reinit_deserializer`, so \
                 called() of it reads nothing"
            ),
            "{refusals:?}"
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-14, D25: `In()` of a state
    /// the machine leaves in the macrostep that enters it holds of no
    /// observation, and is refused by name wherever a condition reads it,
    /// never read as a state never reached (which would let a possibility
    /// over it fail, or a guarantee that it is never held pass, for
    /// nothing). Turns red if `Facts::passing` leaves out a state an
    /// eventless transition with no condition leaves (reinit, and cause_gate,
    /// which another eventless transition leaves under a condition), or
    /// counts one only an event leaves (held), or if `Observed::state` reads
    /// such a state.
    #[test]
    fn in_of_a_state_the_machine_never_rests_in_is_refused_by_name() {
        let cause = written_of(
            "common_cause_properties.scxml",
            "common_cause_exploration.scxml",
        );
        assert_eq!(
            cause.facts.passing,
            BTreeSet::from(["cause_gate".to_string(), "reinit".to_string()])
        );
        let (kind, refusals) = refusals_of(write(&common_cause_with(
            r#"<sce:assume><sce:arrival when="settled"/></sce:assume>
            <sce:guarantee>
                <sce:possible req="P-1" cond="In('reinit')"/>
                <sce:always req="P-2" cond="!In('cause_gate') || In('held')"/>
                <sce:possible req="P-3" cond="In('held')"/>
            </sce:guarantee>
            <sce:invariant id="stays" cond="!In('reinit')"/>"#,
        )));
        assert_eq!(kind, "no-translation", "{refusals:?}");
        let never = |state: &str| {
            format!(
                "`{state}` is a state the machine leaves in the macrostep that enters it, by a \
                 transition that waits for no event and no condition, and an observation is made \
                 only where the machine is at rest, so In() of it holds of none: what the machine \
                 does on the way is read by sent() and called()"
            )
        };
        assert_eq!(refusals.len(), 3, "{refusals:?}");
        for expected in [
            format!("`P-1` (<sce:possible>): {}", never("reinit")),
            format!("`P-2` (<sce:always>): {}", never("cause_gate")),
            format!("`stays` (<sce:invariant>): {}", never("reinit")),
        ] {
            assert!(
                refusals.contains(&expected),
                "missing {expected:?} in\n{refusals:#?}"
            );
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-14: `called()` reads a call
    /// the machine makes, by its operation and the arguments it carries, in a
    /// guarantee; each other use is refused by what is wrong with it, and a
    /// count of calls has no translation. Turns red if an operation the
    /// machine never calls is read as one never called, an argument the call
    /// does not carry is read, `called()` without an operation is taken,
    /// `calledCount()` is read, or an assumption reads what the machine
    /// called.
    #[test]
    fn called_reads_a_call_the_machine_makes_and_nothing_else() {
        let settled = r#"<sce:assume><sce:arrival when="settled"/></sce:assume>"#;
        let always = |conds: &[&str]| {
            let properties: Vec<String> = conds
                .iter()
                .enumerate()
                .map(|(at, cond)| format!(r#"<sce:always req="C-{}" cond="{cond}"/>"#, at + 1))
                .collect();
            format!(
                "{settled}<sce:guarantee>{}</sce:guarantee>",
                properties.join("")
            )
        };
        let (kind, refusals) = refusals_of(write(&common_cause_with(&always(&[
            "!called('nobody')",
            "!called('reinit_deserializer', {mode: 1})",
            "!called()",
            "calledCount('reinit_deserializer') === 0",
        ]))));
        assert_eq!(kind, "no-translation");
        assert_eq!(
            refusals,
            [
                "`C-1` (<sce:always>): the machine makes no call of the host's operation \
                 `nobody`, so called() of it reads nothing"
                    .to_string(),
                "`C-2` (<sce:always>): `mode` is no argument of the call of \
                 `reinit_deserializer`"
                    .to_string(),
                "`C-3` (<sce:always>): called() takes the name of an operation of the host, \
                 written as a string, and after it the arguments its call must carry, written \
                 as an object"
                    .to_string(),
                format!("`C-4` (<sce:always>): {CALLS_UNCOUNTED}"),
            ]
        );
        let assumed = r#"<sce:assume><sce:arrival when="settled"/>
            <sce:always req="ENV-1" cond="called('reinit_deserializer')"/></sce:assume>
            <sce:guarantee><sce:possible req="CAUSE-2" cond="In('held')"/></sce:guarantee>"#;
        let (kind, refusals) = refusals_of(write(&common_cause_with(assumed)));
        assert_eq!(kind, "property-refused");
        assert_eq!(refusals.len(), 1, "{refusals:?}");
        assert!(
            refusals[0].contains(
                "an assumption about the machine itself: it reads called('reinit_deserializer')"
            ),
            "{refusals:?}"
        );
    }

    /// docs/adr/0214, D12: an assumption may tie what comes to what the
    /// machine sent by counts of what crossed its interface, and a guarantee
    /// may bound what it sent by what had come. Three history variables hold
    /// the counts: a step of the interpreter counts the sends it tells, one
    /// that begins a macrostep keeps what had come by then, a send coming
    /// due counts what it tells, and an arrival counts the event that comes
    /// after the assumptions read what came before it. Turns red if an
    /// assumption reads what came with the event now coming, a guarantee
    /// reads what came by the end of its macrostep, a kind of step leaves a
    /// count out, a count of what was sent is not held one past the most
    /// events that come, or a send is counted by less than where it goes and
    /// its event.
    #[test]
    fn counts_of_what_crossed_the_interface_take_every_step() {
        let body = r#"<sce:assume>
                <sce:always req="ENV-1"
                    cond="_event.name != 'ledger.reserved' || cameCount('ledger.reserved') &lt; sentCount('#ledger', 'ledger.reserve')"/>
            </sce:assume>
            <sce:guarantee>
                <sce:always req="S-1"
                    cond="sentCount('#clerk', 'desk.answer') &lt;= cameCount('ledger.reserved')"/>
            </sce:guarantee>"#;
        let written = write(&desk_with(body)).expect("a module");
        assert_eq!(
            written.contract.counted,
            Counted {
                sent: vec![
                    ("#ledger".to_string(), "ledger.reserve".to_string()),
                    ("#clerk".to_string(), "desk.answer".to_string()),
                ],
                came: vec!["ledger.reserved".to_string()],
            }
        );
        assert_eq!(
            written.contract.assumed_counts,
            BTreeSet::from(["ENV-1".to_string()])
        );
        assert_eq!(
            written.contract.kept_counts,
            BTreeSet::from(["S-1".to_string()])
        );
        let text = &written.text;
        for expected in [
            ", sentSoFar, cameSoFar, cameBefore\n\npvars == <<vars, ",
            "CountedSends == <<[made |-> {<<\"#ledger\", \"\">>}, tag |-> \"Ev_ledger_2ereserve\"], \
             [made |-> {<<\"#clerk\", \"\">>}, tag |-> \"Ev_desk_2eanswer\"]>>\n",
            "CameTags == <<\"Ev_ledger_2ereserved\">>\n",
            "IF sentSoFar[p_i] + StepCounted(p_i) > PropMaxOutside THEN PropMaxOutside + 1\n",
            "/\\ cameBefore' = IF CanStart \\/ CanExternal THEN cameSoFar ELSE cameBefore\n",
            "/\\ CountsAtStart\n",
            "PStart == Start /\\ taking' = Taking /\\ Observe /\\ CountStep\n",
            "PEventless == Eventless /\\ taking' = Taking /\\ Observe /\\ CountStep\n",
            "PInternal == Internal /\\ taking' = Taking /\\ Observe /\\ CountStep\n",
            "PExternal == External /\\ taking' = Taking /\\ Observe /\\ CountStep\n",
            "PStop == Stop /\\ taking' = Taking /\\ Observe /\\ CountStep\n",
            "PArrive(e) == Arrive(e) /\\ Assumed(e) /\\ CountArrival(e) /\\ UNCHANGED <<",
            "PDue(i) == Due(i) /\\ ObserveDue /\\ CountDue /\\ UNCHANGED <<taking>>\n",
            "cameSoFar[1] < sentSoFar[1]",
            "sentSoFar[2] <= cameBefore[1]",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        assert!(text.contains(", Integers\n"), "{text}");
        // docs/adr/0214, D16: a module that reads no order of sends keeps no
        // counts as a step began.
        assert!(!text.contains("sentBefore"), "{text}");
        assert!(!written.reads_order_of_sends());
    }

    /// docs/adr/0214, D12 and D16: a count is read only compared with another
    /// count, in the condition of an <sce:always>, of a send the machine
    /// makes, by an event's name; two counts of what came are compared in an
    /// assumption alone, the order it is given, and two counts of what was
    /// sent in a guarantee alone, the order it sends in, which then reads
    /// nothing else. Each other use is refused by what is wrong with it.
    /// Turns red if a count compared with a number, one in another form, or
    /// one of a send the machine never makes is written, since those leave
    /// the counts unbounded or read a count that never moves; if an order of
    /// sends is assumed, an order of what came guaranteed, or an order of
    /// sends read with what came; or if an order of what came assumed (`ENV-3`)
    /// or of sends guaranteed (`S-2`) is refused.
    #[test]
    fn an_order_is_compared_where_its_moment_reads_both_counts() {
        let body = r#"<sce:assume>
                <sce:recurs req="ENV-1"
                    cond="cameCount('ledger.reserved') &lt; sentCount('#ledger', 'ledger.reserve')"/>
                <sce:always req="ENV-2"
                    cond="sentCount('#clerk', 'desk.answer') &lt;= sentCount('#ledger', 'ledger.reserve')"/>
                <sce:always req="ENV-3"
                    cond="cameCount('ledger.reserved') &lt;= cameCount('desk.request')"/>
            </sce:assume>
            <sce:guarantee>
                <sce:always req="S-1" cond="cameCount('ledger.reserved') &lt; 2"/>
                <sce:always req="S-2"
                    cond="sentCount('#clerk', 'desk.answer') &lt;= sentCount('#ledger', 'ledger.reserve')"/>
                <sce:step req="S-3"
                    cond="sentCount('#clerk', 'desk.answer') &lt;= cameCount('ledger.reserved')"/>
                <sce:always req="S-4"
                    cond="sentCount('#nobody', 'desk.answer') &lt;= cameCount('ledger.reserved')"/>
                <sce:always req="S-5"
                    cond="cameCount(1) &gt;= sentCount('#clerk', 'desk.answer')"/>
                <sce:always req="S-6"
                    cond="sentCount('#clerk') &lt;= cameCount('ledger.reserved')"/>
                <sce:always req="S-7"
                    cond="cameCount('ledger.reserved') &lt;= cameCount('desk.request')"/>
                <sce:always req="S-8"
                    cond="sentCount('#clerk', 'desk.answer') &lt;= sentCount('#ledger', 'ledger.reserve') || sentCount('#clerk', 'desk.answer') &lt;= cameCount('ledger.reserved')"/>
            </sce:guarantee>"#;
        let (kind, refusals) = refusals_of(write(&desk_with(body)));
        assert_eq!(kind, "no-translation");
        assert_eq!(
            refusals,
            [
                format!("`ENV-1` (<sce:recurs>): {COUNTS_ALWAYS}"),
                format!("`ENV-2` (<sce:always>): {ORDER_SENT_ASSUMED}"),
                format!("`S-1` (<sce:always>): {COUNT_COMPARED}"),
                format!("`S-3` (<sce:step>): {COUNTS_ALWAYS}"),
                "`S-4` (<sce:always>): the machine makes no send of `desk.answer` to \
                 `#nobody`, so sentCount() of it counts nothing"
                    .to_string(),
                "`S-5` (<sce:always>): cameCount() takes the name of an event, written as a \
                 string"
                    .to_string(),
                "`S-6` (<sce:always>): sentCount() takes where a send goes and its event, \
                 each written as a string"
                    .to_string(),
                format!("`S-7` (<sce:always>): {ORDER_CAME_KEPT}"),
                format!("`S-8` (<sce:always>): {ORDER_ALONE}"),
            ]
        );
    }

    /// A guarantee of the desk of the order it sends in, and an assumption of
    /// the order the events that come to it came in (docs/adr/0214, D16).
    const ORDER_OF_SENDS: &str = r#"<sce:assume>
                <sce:always req="ENV-1"
                    cond="_event.name != 'ledger.reserved' || cameCount('ledger.reserved') &lt; cameCount('desk.request')"/>
            </sce:assume>
            <sce:guarantee>
                <sce:always req="S-1"
                    cond="sentCount('#clerk', 'desk.answer') &lt;= sentCount('#ledger', 'ledger.reserve')"/>
            </sce:guarantee>"#;

    /// docs/adr/0214, D16: a guarantee that compares two counts of what the
    /// machine sent is read at each send out of the session the step last
    /// taken told, after the counts as that step began, which a history
    /// variable keeps, and the sends that step told up to that one, where no
    /// count it compares is held; and an assumption may compare what came of
    /// two events. Turns red if the guarantee is read where a macrostep ends
    /// (`obs.made`) or over the counts so far, if the counts as a step began
    /// are not kept by every step that counts sends and left by an arrival,
    /// if a send is read past the hold, or if the order is kept among the
    /// guarantees a discharge or a statement of several machines reads as a
    /// bound.
    #[test]
    fn an_order_of_sends_is_read_at_each_send_it_tells() {
        let written = write(&desk_with(ORDER_OF_SENDS)).expect("a module");
        assert!(written.reads_order_of_sends());
        assert_eq!(
            written.contract.assumed_counts,
            BTreeSet::from(["ENV-1".to_string()])
        );
        assert!(written.contract.kept.is_empty());
        assert!(written.contract.kept_counts.is_empty());
        assert_eq!(written.contract.kept_order.len(), 1);
        assert_eq!(written.contract.kept_order[0].0, "S-1");
        assert!(
            written.contract.kept_order[0]
                .1
                .contains("p_sent[1] <= p_sent[2]"),
            "{:?}",
            written.contract.kept_order
        );
        let text = &written.text;
        for expected in [
            ", sentSoFar, cameSoFar, cameBefore, sentBefore\n\npvars == <<vars, ",
            "/\\ cameBefore = [p_i \\in 1..2 |-> 0]\n    /\\ sentBefore = [p_i \\in 1..2 |-> 0]\n",
            "ELSE sentSoFar[p_i] + StepCounted(p_i)]\n    /\\ sentBefore' = sentSoFar\n",
            "/\\ UNCHANGED <<sentSoFar, sentBefore, cameBefore>>\n",
            "SentOut(p_c) == VariantTag(p_c) = ",
            "IN  Len(SelectSeq(p_calls, p_counted))\n",
            "SentAt(p_j) ==\n    [p_i \\in DOMAIN sentBefore |->\n        \
             SentHeld(sentBefore[p_i] + CountedAmong(SubSeq(told.called, 1, p_j), p_i))]\n",
            "SentCountsUnheld == \\A p_i \\in {1, 2} : sentSoFar[p_i] <= PropMaxOutside\n",
            "\\* S-1\nGuarantee1 ==\n    \\A p_j \\in 1..Len(told.called) :\n        \
             SentOut(told.called[p_j]) =>\n            (LET p_sent == SentAt(p_j) IN \
             ((p_sent[1] <= PropMaxOutside /\\ p_sent[2] <= PropMaxOutside) => (",
            "Guarantee1Stronger1 ==\n    \\A p_j \\in 1..Len(told.called) :\n",
            "cameSoFar[1] < cameSoFar[2]",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let guarantee = &text[text.find("Guarantee1 ==").expect("the guarantee")..];
        let guarantee = &guarantee[..guarantee.find("\n\n").expect("its end")];
        assert!(!guarantee.contains("obs.made"), "{guarantee}");
        assert!(!guarantee.contains("sentSoFar"), "{guarantee}");
    }

    /// The operators `text` defines at the left margin, by their names.
    pub(super) fn defined(text: &str) -> BTreeSet<&str> {
        text.lines()
            .filter_map(|line| {
                let end = line
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(line.len());
                let (name, rest) = line.split_at(end);
                let rest = match rest.strip_prefix('(') {
                    Some(parameters) => &parameters[parameters.find(')')? + 1..],
                    None => rest,
                };
                (!name.is_empty() && rest.trim_start().starts_with("==")).then_some(name)
            })
            .collect()
    }

    /// docs/adr/0214, D16: the module of a guarantee of the order of sends
    /// defines no operator a module of the semantics its machine's flat
    /// module extends defines, which SANY refuses as a symbol defined twice.
    /// Turns red if an operator the counts or the order of sends write takes
    /// a name of those modules, as `Held` of `Checked.tla` would.
    #[test]
    fn an_order_of_sends_defines_no_operator_of_the_semantics() {
        let written = write(&desk_with(ORDER_OF_SENDS)).expect("a module");
        let ours = defined(&written.text);
        for operator in [
            "SentOut",
            "SentHeld",
            "CountedAmong",
            "SentAt",
            "Guarantee1",
        ] {
            assert!(ours.contains(operator), "{operator} in {ours:?}");
        }
        // The flat module extends DocumentTables and Effects, which extends
        // Map, Decimal, Checked and Values in turn.
        let extended = [
            "DocumentTables",
            "Values",
            "Checked",
            "Decimal",
            "Map",
            "Effects",
        ];
        for (module, text) in document_model::SEMANTICS_MODULES {
            if !extended.contains(&module) {
                continue;
            }
            let theirs = defined(text);
            let shared: Vec<&str> = ours.intersection(&theirs).copied().collect();
            assert!(shared.is_empty(), "{module} defines {shared:?} as well");
        }
    }

    /// docs/adr/0115, D15: a condition reads the name of an event apart from
    /// the data the event carries. The desk's `ledger.reserved` carries a
    /// seat and whether it was granted, so the event that comes is the
    /// variant of its name over that record, and its name is its tag. Turns
    /// red if an assumption or a guarantee reads such an event whole: it
    /// would equal no name, the assumption would let every answer come and
    /// the guarantee would hold of no macrostep that took one.
    #[test]
    fn an_events_name_is_read_apart_from_the_data_it_carries() {
        let body = r#"<sce:assume>
                <sce:always req="ENV-1" cond="_event.name != 'ledger.reserved'"/>
            </sce:assume>
            <sce:guarantee>
                <sce:always req="S-1" cond="_event.name != 'desk.request' || seat &lt;= 1"/>
            </sce:guarantee>"#;
        let written = write(&desk_with(body)).expect("a module");
        for expected in [
            "Assumed(e) == (Variant(VariantTag(e), UNIT) # Variant(\"Ev_ledger_2ereserved\", UNIT))\n",
            "(Variant(VariantTag(obs.event), UNIT) # Variant(\"Ev_desk_2erequest\", UNIT))",
            // The answer that comes is no event of its name alone.
            "Variant(\"Ev_ledger_2ereserved\", [",
        ] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
        assert_eq!(written.assumptions, ["ENV-1"]);
    }

    /// docs/adr/0214, D3: whoever a machine sends to is its environment and
    /// may answer with any event the machine takes, so each event the
    /// machine takes that the exploration gives none of is a bound a verdict
    /// that holds names. Turns red if such an event is passed over in
    /// silence, as an answer assumed not to come, if an event the
    /// exploration gives or one the platform raises is named, or if a
    /// machine that sends nothing out gains the bound.
    #[test]
    fn an_event_the_exploration_gives_none_of_is_a_bound_of_a_machine_that_sends() {
        let alone = written_of(
            "sends_alone_properties.scxml",
            "sends_alone_exploration.scxml",
        );
        assert_eq!(
            alone.machine.tables.bounds,
            [
                "the data of the event `desk.request` the exploration names (2)",
                "the events the machine takes that the exploration gives none of \
                 (`desk.settled`, `ledger.reserved`)",
            ]
        );
        // The fact the desk says into its journal is an event it takes, and
        // one a peer could send it as well: no run gives it from outside.
        let desk = written_of("sends_properties.scxml", "sends_exploration.scxml");
        assert_eq!(
            desk.machine.tables.bounds,
            [
                "the data of the event `desk.request` the exploration names (2)",
                "the data of the event `ledger.reserved` the exploration names (2)",
                "the events the machine takes that the exploration gives none of \
                 (`desk.settled`)",
            ]
        );
        let takes = statechart(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                    datamodel="null" name="takes" initial="s">
                <state id="s">
                    <transition event="a b.*" target="s"/>
                    <transition event="error.execution done.invoke.x" target="s"/>
                    <transition event="*" target="s"/>
                </state>
            </scxml>"#,
            "takes",
        )
        .model;
        assert_eq!(ungiven_events(&takes, &["b.c".to_string()]), ["a"]);
        assert_eq!(ungiven_events(&takes, &[]), ["*", "a", "b"]);
        // The control: the turnstile sends nothing out, and names no such
        // bound though its exploration could give fewer events than it takes.
        let quiet = write(&documents(
            r#"<sce:guarantee><sce:always req="TURN-1" cond="!In('unlocked')"/></sce:guarantee>"#,
            false,
            &EXPLORATION.replace(r#"<sce:event name="push"/>"#, ""),
        ))
        .expect("a module");
        assert!(
            quiet.machine.tables.bounds.is_empty(),
            "{:?}",
            quiet.machine.tables.bounds
        );
    }

    /// docs/adr/0214, D2: an exploration names the processors the host of
    /// the machine's build is declared to serve, as it names the features
    /// the machine is built with, and only an exploration does. Turns red if
    /// the list is read otherwise than written, if a type SCE keeps for its
    /// own processors, a type written twice or a list on the machine of a
    /// properties document is taken.
    #[test]
    fn an_exploration_names_the_processors_the_host_is_declared_to_serve() {
        let served = |types: &str| {
            EXPLORATION.replace(
                r#"<sce:machine src="turnstile.scxml"/>"#,
                &format!(r#"<sce:machine src="turnstile.scxml" host-processors="{types}"/>"#),
            )
        };
        let processors_of = |text: &str| match forge(text, "turnstile_exploration") {
            ForgeDocument::Exploration(explored) => explored.host_processors,
            _ => panic!("an exploration document"),
        };
        assert!(processors_of(EXPLORATION).is_empty());
        assert!(processors_of(&served("")).is_empty());
        assert_eq!(
            processors_of(&served(" x-desk-console  http://example.test/#Pager ")),
            ["x-desk-console", "http://example.test/#Pager"]
        );
        let properties = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="properties"
                name="turnstile_properties">
            <sce:machine src="turnstile.scxml" host-processors="x-desk-console"/>
            <sce:guarantee><sce:always req="TURN-1" cond="!In('unlocked')"/></sce:guarantee>
            </scxml>"#;
        for (text, label, what) in [
            (
                served("x-desk-console sce:mesh"),
                "turnstile_exploration",
                "a type SCE keeps for itself",
            ),
            (
                served("x-desk-console x-desk-console"),
                "turnstile_exploration",
                "a type written twice",
            ),
            (
                properties.to_string(),
                "turnstile_properties",
                "a list on the properties' machine",
            ),
        ] {
            let parsed = crate::forge::parser::parse_forge_with_imports(
                &text,
                crate::DocumentLabel::symmetric(label),
            );
            assert!(parsed.is_err(), "{what} must be refused");
        }
        assert!(
            crate::forge::parser::parse_forge_with_imports(
                &properties.replace(r#" host-processors="x-desk-console""#, ""),
                crate::DocumentLabel::symmetric("turnstile_properties"),
            )
            .is_ok(),
            "the control: the properties without the list are taken"
        );
    }

    /// docs/adr/0214, D2 and D4: a send by a processor the exploration says
    /// the host serves is an output of the machine by that processor, and
    /// `sent()` reads it by its target where it names one and by the
    /// processor where it names none. Read as a build whose host is declared
    /// to serve nothing, the same machine has no model, each such send
    /// refused as the type it is. Turns red if the exploration's declaration
    /// does not reach the machine's model, if `sent()` reads such a send by
    /// less than its target and its processor, or if a send no host is
    /// declared to serve is taken for an output.
    #[test]
    fn a_send_by_a_processor_the_exploration_declares_is_read_by_sent() {
        let desk = written_of("console_properties.scxml", "console_exploration.scxml");
        let sent = |to: &str, event: &str| Sent {
            to: to.to_string(),
            via: "x-desk-console".to_string(),
            event: event.to_string(),
        };
        assert_eq!(
            desk.machine.tables.sends,
            BTreeSet::from([sent("", "console.answer"), sent("board", "console.note")])
        );
        // The desk takes no event its exploration gives none of, so the
        // bounds are the values the exploration names and no more.
        assert_eq!(
            desk.machine.tables.bounds,
            [
                "the data of the event `policy.answer` the exploration names (2)",
                "the data of the event `desk.note` the exploration names (1)",
            ]
        );
        for expected in [
            "(\\E sentOut1 \\in obs.sent : <<sentOut1.to, sentOut1.via>> \\in {<<\"\", \
             \"x-desk-console\">>} /\\ VariantTag(sentOut1.event) = \"Ev_console_2eanswer\" /\\ \
             (VariantGetUnsafe(\"Ev_console_2eanswer\", sentOut1.event).seat = obs.data.seat))",
            "(\\E sentOut1 \\in obs.sent : <<sentOut1.to, sentOut1.via>> \\in {<<\"board\", \
             \"x-desk-console\">>} /\\ VariantTag(sentOut1.event) = \"Ev_console_2enote\" /\\ \
             (VariantGetUnsafe(\"Ev_console_2enote\", sentOut1.event).seat = 1))",
        ] {
            assert!(
                desk.text.contains(expected),
                "missing {expected:?} in\n{}",
                desk.text
            );
        }

        let mut undeclared = read(
            &fixture("console_properties.scxml"),
            &fixture("console_exploration.scxml"),
            document_model::Reading::default(),
        )
        .expect("the documents");
        let no_feature: Vec<String> = Vec::new();
        undeclared.machine = read_statechart(
            &fixture("console_desk.scxml"),
            document_model::Reading::default().with_features(Some(&no_feature)),
        )
        .expect("the desk");
        let (kind, mut refusals) = refusals_of(write(&undeclared));
        refusals.sort();
        assert_eq!(kind, "no-translation");
        assert_eq!(refusals.len(), 2, "{refusals:?}");
        for (refusal, state) in refusals.iter().zip(["answered", "waiting"]) {
            assert!(
                refusal.starts_with(&format!(
                    "transition 0 of state `{state}`: a <send> of type `x-desk-console`, a \
                     processor no host of the build is declared to serve"
                )),
                "{refusal}"
            );
        }
    }

    /// docs/adr/0115, D15: a machine written against a feature model is
    /// judged only as a variant its exploration names, and a feature its
    /// model does not declare names none. Turns red if an exploration that
    /// names no variant is taken, or refused without the features the
    /// conditions name (and only those), or if an undeclared feature is
    /// taken.
    #[test]
    fn a_variant_not_named_or_not_declared_is_refused() {
        match read_door("door_unselected_exploration.scxml") {
            Err(Unread::Formal(FormalError::Declaration { manifest, problems })) => {
                assert!(
                    manifest.ends_with("door_unselected_exploration.scxml"),
                    "{manifest}"
                );
                assert_eq!(problems.len(), 1, "{problems:?}");
                assert!(
                    problems[0].contains(
                        "written against the feature model `door_features` whose conditions \
                         name `alarm`, and names no variant of it"
                    ),
                    "{problems:?}"
                );
                assert!(!problems[0].contains("chime"), "{problems:?}");
            }
            other => panic!("expected the exploration refused, got {other:?}"),
        }
        match read_door("door_unknown_exploration.scxml") {
            Err(Unread::Document(refused)) => assert!(
                matches!(
                    &refused.error,
                    ForgeError::Validation(error) if matches!(
                        **error,
                        crate::forge::error::ValidationError::FeatureSelectionUndeclared { .. }
                    )
                ),
                "{refused:?}"
            ),
            other => panic!("expected the selection refused, got {other:?}"),
        }
    }

    /// docs/adr/0115, D15: a verdict is of exactly one machine, and two
    /// variants of one document are two machines. Turns red if the machine's
    /// digest stops covering the features it is built with.
    #[test]
    fn the_verdict_is_of_the_variant_judged() {
        let digest = |exploration: &str| {
            let documents = read_door(exploration).expect("the documents");
            super::super::verdicts::Digests::of("a generator", &documents).machine
        };
        assert_ne!(
            digest("door_alarm_exploration.scxml"),
            digest("door_exploration.scxml")
        );
    }

    /// The turnstile of the static data model: its count a `uint32`, whose
    /// increment is checked at its width (docs/adr/0156, D17).
    const STATIC_TURNSTILE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" name="turnstile" initial="locked">
        <datamodel><data id="coins" sce:type="uint32" expr="0"/></datamodel>
        <state id="locked">
            <transition event="coin" target="unlocked">
                <assign location="coins" expr="coins + 1"/>
            </transition>
        </state>
        <state id="unlocked">
            <transition event="push" target="locked"/>
        </state>
    </scxml>"#;

    /// The documents [`documents`] gives, unobserved, of the turnstile of the
    /// static data model.
    fn static_documents(body: &str, exploration: &str) -> Documents {
        Documents {
            machine: statechart(STATIC_TURNSTILE, "turnstile"),
            ..documents(body, false, exploration)
        }
    }

    /// A guarantee of safety and one of progress, over the configuration
    /// alone.
    const SAFE_AND_LIVE: &str = r#"<sce:guarantee>
            <sce:always req="TURN-1" cond="!(In('locked') &amp;&amp; In('unlocked'))"/>
            <sce:leads-to req="TURN-2" from="In('unlocked')" to="In('locked')"/>
        </sce:guarantee>"#;

    /// The turnstile of the static data model whose state `unlocked` starts
    /// the child `kid`, which tells it `tick` as it starts.
    const INVOKING_TURNSTILE: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" name="turnstile" initial="locked">
        <datamodel><data id="coins" sce:type="uint32" expr="0"/></datamodel>
        <state id="locked">
            <transition event="coin" target="unlocked">
                <assign location="coins" expr="coins + 1"/>
            </transition>
        </state>
        <state id="unlocked">
            <invoke id="kid" type="scxml" src="kid.scxml"/>
            <transition event="push" target="locked"/>
            <transition event="tick"/>
        </state>
    </scxml>"##;

    /// The child [`INVOKING_TURNSTILE`] starts.
    const KID: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" name="kid" initial="run">
        <state id="run">
            <onentry><send target="#_parent" event="tick"/></onentry>
        </state>
    </scxml>"##;

    /// docs/adr/0214, the amendment of 2026-12-09, S20 to S26: the properties
    /// module of a machine that starts a child holds the copy beside its
    /// histories; each step of the machine's own waits while the child works
    /// or a hand-off waits and makes the hand-offs of its step; an arrival
    /// leaves the copy as it is; the steps inside the machine are a step of
    /// the module, owed their turns, the machine's own owed only where
    /// nothing below it works; a behaviour that ends at a hand-off withheld
    /// judges nothing; and every run holds the copy's queues to their slots.
    /// Turns red if any of those lines is written otherwise, the child is not
    /// composed, or the run does not check `CopiesNoOverflow`.
    #[test]
    fn a_machine_that_starts_a_child_waits_for_it_and_owes_it_its_turns() {
        let documents = Documents {
            machine: statechart(INVOKING_TURNSTILE, "turnstile"),
            children: vec![ReadChild {
                id: "kid".to_string(),
                parent: None,
                path: PathBuf::from("kid.scxml"),
                document: Some(statechart(KID, "kid")),
            }],
            ..documents(SAFE_AND_LIVE, false, EXPLORATION)
        };
        let written = write(&documents).expect("a module");
        assert_eq!(written.children.len(), 1);
        assert!(written.cuts());
        for expected in [
            "VARIABLES handing, c1_active",
            "pvars == <<vars, cvars, ",
            "/\\ C1!Init\n    /\\ handing = <<>>",
            "PStart == Clear /\\ Start /\\ taking' = Taking",
            " /\\ MachineAfter(FALSE)\n\nPEventless == Clear /\\ Eventless",
            "PDue(i) == Clear /\\ Due(i)",
            " /\\ MachineAfter(TRUE)\n",
            " /\\ (ArriveSettled => Clear) /\\ UNCHANGED cvars\n",
            "\\/ \\E e \\in Outside : PArrive(e)\n    \\/ PInside\n",
            "([]<>(~PStepEnabled) \\/ []<><<PStep>>_pvars)",
            "    /\\ ChildrenFair\n",
            "<>[]~WithinHandOffs",
            "WithinIntegerRange == ~AnyCut\n",
        ] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
        let config = written.config(Spec::Live, Check::Property(MACROSTEPS_END));
        assert!(
            config.contains("INVARIANT\n    NoOverflow\n    CopiesNoOverflow\n"),
            "{config}"
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S20 and docs/adr/0156,
    /// D17, amended 2026-12-09: a machine judged alone whose model composes
    /// a child normalises the texts the child sends it `#_parent`, read in
    /// the child's document: `Kid`, and the empty text. Turns red if a
    /// machine judged alone with children reads no parties (`write_as`),
    /// the child's send to `#_parent` is not among the machine's senders
    /// (`children::parties`), or the data of the child's event is refused
    /// as wired (`WIRED_DATA` given the parties).
    #[test]
    fn a_machine_normalises_the_texts_its_child_sends_it() {
        let documents = read(
            &fixture("names_parent_properties.scxml"),
            &fixture("names_parent_exploration.scxml"),
            document_model::Reading::default(),
        )
        .expect("the documents");
        assert_eq!(documents.children.len(), 1);
        let written = write(&documents).expect("a module");
        let model = format!("{}{}", written.machine.text, written.machine.flat);
        for arm in [
            "TextFormArg = <<>> -> <<>>",
            "TextFormArg = <<75, 105, 100>> -> <<75, 105, 100>>",
        ] {
            assert!(model.contains(arm), "missing {arm:?} in\n{model}");
        }
    }

    /// docs/adr/0086, section 15 and docs/adr/0156, D17: the tray of tray.scxml
    /// is filled from outside with a list of a lower count, given by each value
    /// the exploration names, and the send that hands it on holds the count
    /// the tray does not prove. Turns red if the event carries no data the
    /// model holds, or the send writes the list with no check.
    #[test]
    fn a_tray_is_filled_and_handed_on_by_lists_of_a_lower_count() {
        let tray = written_of("tray_properties.scxml", "tray_exploration.scxml");
        let written = format!("{}{}", tray.text, tray.machine.flat);
        for expected in [
            "HoldsAtLeast(1, data.held)",
            "[things |-> <<7>>]",
            "[things |-> <<7, 8>>]",
        ] {
            assert!(
                written.contains(expected),
                "missing {expected:?} in\n{written}"
            );
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S21: the desk
    /// teller_desk.scxml is told what its child answers by a target the child
    /// computes: the answer is an event of the desk's own table, and the
    /// child's step puts it on the desk's queue. The child starts as the desk
    /// enters its first state, which leaves that state to invoke. Turns red if
    /// a declared `#_parent` is refused, its event is no event of the parent,
    /// or the flat module's entry leaves no child to start.
    #[test]
    fn a_desk_is_told_what_its_child_answers_by_a_target_it_computes() {
        let desk = written_of(
            "teller_desk_properties.scxml",
            "teller_desk_exploration.scxml",
        );
        let events = &desk.machine.tables.events;
        assert!(events.iter().any(|event| event == "told"), "{events:?}");
        assert!(
            desk.text.contains("QueueCat(externalQueue, Up1(c1_told')"),
            "{}",
            desk.text
        );
        assert!(
            desk.machine
                .flat
                .contains("!.conf.s_open = TRUE, !.inv = @ \\cup {\"open\"}"),
            "{}",
            desk.machine.flat
        );
    }

    /// docs/adr/0261, D1 to D3: the placard holds the standard record list as a
    /// copy of the document of its name, started at the `announce` it hands;
    /// the element of `taking` the list assigns whole is the element at its
    /// index; the events it tells its parent are its parent's; and its sends
    /// to its peers leave the events a peer may give it named as a bound,
    /// those its parent gives it not among them. Turns red if the document of
    /// the library is refused, the element is read as another or not checked
    /// against the list's length, or the bound is lost or names an event the
    /// placard sends.
    #[test]
    fn a_placard_holds_the_standard_record_list_as_a_copy() {
        let placard = written_of("placard_properties.scxml", "placard_exploration.scxml");
        assert_eq!(placard.children.len(), 1);
        let list = &placard.children[0];
        assert_eq!(list.invoke.src, "sce:std/shared/record_list.scxml");
        for expected in [
            "!.announce = TRUE]",
            "Computed(data, ElementAt(data.taking, data.took), DocGot",
        ] {
            assert!(list.model.flat.contains(expected), "missing {expected:?}");
        }
        assert!(
            list.ungiven
                .iter()
                .any(|event| event == "record_list.change"),
            "{:?}",
            list.ungiven
        );
        for given in ["record_list.join", "record_list.edit"] {
            assert!(
                !list.ungiven.iter().any(|event| event == given),
                "{given}: {:?}",
                list.ungiven
            );
        }
        assert!(
            placard.machine.tables.bounds.iter().any(|bound| {
                bound.starts_with("the events the child `list` takes that nothing gives it (")
                    && bound.contains("`record_list.change`")
            }),
            "{:#?}",
            placard.machine.tables.bounds
        );
    }

    /// docs/adr/0261, D4: the change placard_peer_exploration.scxml gives the
    /// list comes to the copy from outside while it runs, onto its own queue
    /// and by a step of its own, which is no step inside the machine; the
    /// most of it bounds the search and is a bound of a verdict, as the data
    /// named for it is; and the event is no longer one nothing gives. Turns
    /// red if the copy is given nothing, the arrival is left out of `PNext`,
    /// is fair, or comes to a copy that does not run, or the bound is not
    /// asked or not named.
    #[test]
    fn what_a_peer_sends_a_child_comes_to_its_copy() {
        let placard = written_of(
            "placard_peer_properties.scxml",
            "placard_peer_exploration.scxml",
        );
        for expected in [
            "OutsideOfChild1 == {Variant(\"Ev_record__list_2echange\", [by |-> 2, wallTime |-> 10,",
            "Outside <- OutsideOfChild1,\n    MaxOutside <- 1,\n    ArriveSettled <- ArriveSettled,",
            "PChildArrive1(e) ==\n    /\\ Running1\n    \
             /\\ (ArriveSettled => Settled /\\ Clear)\n    /\\ C1!Arrive(e)\n    \
             /\\ UNCHANGED <<",
            "    \\/ PInside\n    \\/ \\E e \\in OutsideOfChild1 : PChildArrive1(e)\n",
            "WithinMostOfChild1 == c1_arrived < 1\n",
            "    \\/ arrived = MaxOutside /\\ phase = \"loop\" /\\ \\E e \\in Outside : Assumed(e)\n    \
             \\/ BoundRefusesChild1\n",
        ] {
            assert!(
                placard.text.contains(expected),
                "missing {expected:?} in\n{}",
                placard.text
            );
        }
        assert_eq!(placard.text.matches("PChildArrive1").count(), 2);
        assert_eq!(
            placard.child_bounds().collect::<Vec<_>>(),
            [(
                "WithinMostOfChild1",
                "the most events from outside to a session of the child `list` (1)".to_string()
            )]
        );
        let bounds = &placard.machine.tables.bounds;
        assert!(
            bounds.contains(
                &"of the child `list`, the data of the event `record_list.change` the \
                  exploration names (1)"
                    .to_string()
            ),
            "{bounds:#?}"
        );
        assert!(
            bounds.iter().any(|bound| bound
                .starts_with("the events the child `list` takes that nothing gives it (")
                && !bound.contains("`record_list.change`")),
            "{bounds:#?}"
        );
    }

    /// docs/adr/0261, D4: what an exploration names of a child the machine
    /// does not start, of one that sends to no peer, of an event the child
    /// does not take, and a count where the environment waits or none where it
    /// does not, are problems of the exploration; the model of one document
    /// alone, which composes no child, refuses such an exploration. Turns red
    /// if any is taken unsaid.
    #[test]
    fn what_no_peer_could_send_a_child_is_a_problem_of_the_exploration() {
        type Alter<'a> = &'a dyn Fn(&mut crate::forge::model::ExploredChild);
        let placard = (
            "placard_peer_properties.scxml",
            "placard_peer_exploration.scxml",
        );
        let read_pair = |(properties, exploration): (&str, &str)| {
            read(
                &fixture(properties),
                &fixture(exploration),
                document_model::Reading::default(),
            )
            .expect("the documents")
        };
        let problems = |pair: (&str, &str), alter: Alter| {
            let mut child = read_pair(placard).exploration.model.children.remove(0);
            alter(&mut child);
            let mut documents = read_pair(pair);
            documents.exploration.model.children = vec![child];
            let (kind, problems) = refusals_of(write(&documents));
            assert_eq!(kind, "declaration", "{problems:#?}");
            problems
        };
        let found = problems(placard, &|child| child.invoke = "lists".to_string());
        assert!(
            found.len() == 1 && found[0].contains("starts no child by that path of ids"),
            "{found:#?}"
        );
        let found = problems(placard, &|child| {
            child.outside.push("nothing.takes".to_string())
        });
        assert!(
            found.len() == 1
                && found[0].starts_with("the event `nothing.takes` is taken by no transition"),
            "{found:#?}"
        );
        let found = problems(placard, &|child| child.most = None);
        assert!(
            found.len() == 1 && found[0].starts_with("names no most of the events"),
            "{found:#?}"
        );
        // The hall's clerk answers its parent alone, and its environment waits.
        let found = problems(
            ("hall_properties.scxml", "hall_exploration.scxml"),
            &|child| {
                child.invoke = "early".to_string();
                child.outside = vec!["ask".to_string()];
                child.payloads.clear();
            },
        );
        assert_eq!(found.len(), 2, "{found:#?}");
        assert!(found[0].starts_with("names the most events"), "{found:#?}");
        assert!(found[1].contains("which sends to no peer"), "{found:#?}");

        let refused = read_explored(
            &fixture("placard.scxml"),
            &fixture("placard_peer_exploration.scxml"),
            document_model::Reading::default(),
        );
        let Err(Unread::Formal(FormalError::Declaration { problems, .. })) = refused else {
            panic!("the exploration is refused by what it names");
        };
        assert!(
            problems.len() == 1 && problems[0].contains("which composes no child"),
            "{problems:#?}"
        );
    }

    /// docs/adr/0261, D5: an event that came from outside to a child is an
    /// input of the scenario that names the child by the ids of the invokes
    /// from the machine to it, with its data in the saved form of the schema
    /// the child's own document imports for it. Turns red if it is said as
    /// the machine's, is read off another queue or by the machine's kinds, or
    /// the child of a child is named by its own id alone.
    #[test]
    fn a_scenario_names_the_child_an_event_came_to() {
        use crate::formal::tlc::said;
        let placard = written_of(
            "placard_peer_properties.scxml",
            "placard_peer_exploration.scxml",
        );
        let mut children = placard.children;
        let mut inner = children[0].clone();
        inner.number = 2;
        inner.parent = Some(1);
        inner.invoke.id = "log".to_string();
        children.push(inner);
        let state = |number: usize, action: &str, queued: [&str; 2]| {
            let queue = |events: &str| {
                let held = usize::from(!events.is_empty());
                format!("[len |-> {held}, over |-> FALSE{events}]")
            };
            said::state(
                number,
                action,
                &format!(
                    "/\\ active = [s_holding |-> TRUE]\n\
                     /\\ told = [exited |-> <<>>, fired |-> <<1>>, entered |-> <<\"holding\">>, \
                     called |-> <<>>]\n\
                     /\\ c1_externalQueue = {}\n/\\ c2_externalQueue = {}",
                    queue(queued[0]),
                    queue(queued[1])
                ),
            )
        };
        let change = ", s1 |-> [Ev_record__list_2echange |-> [by |-> 2, wallTime |-> 10, \
                      counter |-> 0, ops |-> <<[kind |-> 0, id |-> 1, field |-> 1, value |-> 9, \
                      text |-> <<>>, wallTime |-> 0, counter |-> 0, nodeId |-> 0]>>]]";
        let output = format!(
            "{}{}{}{}{}{}",
            said::invariant_violated("G"),
            said::behaviour_follows(),
            state(1, "<Initial predicate>", ["", ""]),
            state(
                2,
                "<PStart line 1, col 1 to line 1, col 9 of module M>",
                ["", ""]
            ),
            state(
                3,
                "<PChildArrive1 line 2, col 1 to line 2, col 9 of module M>",
                [change, ""]
            ),
            state(
                4,
                "<PChildArrive2 line 3, col 1 to line 3, col 9 of module M>",
                [change, change]
            ),
        );
        let behaviour = crate::formal::behaviour::read(&output).expect("a behaviour");
        let scenario = |children: &[ChildModel]| {
            crate::formal::behaviour::scenario(
                &behaviour,
                &[],
                &document_model::ModelTables::default(),
                children,
            )
        };
        let run = scenario(&children).expect("a scenario");
        assert_eq!(run.steps.len(), 1, "{run:?}");
        let data = serde_json::json!({
            "by": "2", "wallTime": "10", "counter": 0,
            "ops": [{"kind": 0, "id": 1, "field": 1, "value": "9", "text": "",
                     "wallTime": "0", "counter": 0, "nodeId": "0"}]
        });
        let came: Vec<_> = run
            .inputs
            .iter()
            .map(|input| (input.invoke.as_deref(), input.after, input.event.as_str()))
            .collect();
        assert_eq!(
            came,
            [
                (Some("list"), 1, "record_list.change"),
                (Some("list/log"), 1, "record_list.change"),
            ]
        );
        assert!(
            run.inputs
                .iter()
                .all(|input| input.data.as_ref() == Some(&data)),
            "{:#?}",
            run.inputs
        );
        assert_eq!(
            crate::run_trace::RunTrace::from_json(&run.to_json()).expect("the scenario reads"),
            run
        );
        let why = scenario(&children[..1]).expect_err("no second child is composed");
        assert!(why.contains("composes no such child"), "{why}");
    }

    /// docs/adr/0214, S21, amended 2027-01-02, and docs/adr/0098: the hall
    /// hall.scxml starts the one document hall_clerk.scxml twice, and each copy
    /// starts at the values its own `<invoke>` hands it, the `<data>` that reads
    /// one among them, and at the document's own where none is handed. Turns
    /// red if a literal is refused, a copy starts at the document's value or
    /// at the other copy's, or `left` is computed of the limit written in the
    /// child.
    #[test]
    fn each_clerk_of_a_hall_starts_at_the_values_it_is_handed() {
        let hall = written_of("hall_properties.scxml", "hall_exploration.scxml");
        let starts: Vec<&str> = hall
            .children
            .iter()
            .map(|clerk| {
                clerk
                    .model
                    .flat
                    .lines()
                    .find(|line| line.contains("block = \"datamodel\" ->"))
                    .expect("the block that binds the data")
            })
            .collect();
        assert_eq!(starts.len(), 2);
        for (start, limit, announce) in [(starts[0], "1", "FALSE"), (starts[1], "2", "TRUE")] {
            for bound in [
                format!("!.limit = {limit}]"),
                format!("!.announce = {announce}]"),
                "!.left = DocThen2.limit]".to_string(),
            ] {
                assert!(start.contains(&bound), "missing {bound:?} in\n{start}");
            }
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S23 and S24: a child and its
    /// parent that hold the data of an event they hand each other by
    /// different schemas are refused by name, each way, as two members of a
    /// product are: names_apart.scxml imports `keeper.name` of at most 32
    /// bytes and its child names_apart_kid.scxml of at most 64, and each sends
    /// the other the event. Turns red if either refusal of `children::write`
    /// is lost, names another way, or the schemas are no longer compared
    /// (`held_apart`).
    #[test]
    fn a_child_and_its_parent_that_hold_an_event_by_different_schemas_are_refused() {
        let documents = read(
            &fixture("names_apart_properties.scxml"),
            &fixture("names_apart_exploration.scxml"),
            document_model::Reading::default(),
        )
        .expect("the documents");
        assert_eq!(documents.children.len(), 1);
        let (kind, refusals) = refusals_of(write(&documents));
        assert_eq!(kind, "no-translation", "{refusals:#?}");
        let apart = "the event `keeper.name`, whose data the two hold by different schemas";
        let down = refusals.iter().any(|refusal| {
            refusal.starts_with("the machine `")
                && refusal.contains("` sends the child `kid` (")
                && refusal.contains(apart)
                && refusal.ends_with("the amendment of 2026-12-09, S23)")
        });
        let up = refusals.iter().any(|refusal| {
            refusal.starts_with("the child `kid` (")
                && refusal.contains(") sends the machine `")
                && refusal.contains(apart)
                && refusal.ends_with("the amendment of 2026-12-09, S24)")
        });
        assert!(down && up, "{refusals:#?}");
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S28: a machine with
    /// children rests only where each child its steps drove has settled and
    /// no hand-off waits, whether arrivals are counted or the environment
    /// waits, so a child whose macrostep never ends breaks `MacrostepsEnd`
    /// and `SettlesAgain` rather than leaving the machine resting while it
    /// waits forever. Turns red if either property is written without
    /// `Clear` beside the machine's rest where the machine has a child.
    #[test]
    fn a_machine_with_children_rests_only_where_they_have_settled() {
        let with_kid = |body: &str, exploration: &str| Documents {
            machine: statechart(INVOKING_TURNSTILE, "turnstile"),
            children: vec![ReadChild {
                id: "kid".to_string(),
                parent: None,
                path: PathBuf::from("kid.scxml"),
                document: Some(statechart(KID, "kid")),
            }],
            ..documents(body, false, exploration)
        };
        let counted = write(&with_kid(SAFE_AND_LIVE, EXPLORATION)).expect("a module");
        let ends = "MacrostepsEnd == []<>((AtRest /\\ Clear) \\/ phase = \"end\") \\/ <>[]AnyCut \\/ <>[]~WithinHandOffs\n";
        assert!(
            counted.text.contains(ends),
            "missing {ends:?} in\n{}",
            counted.text
        );

        let open = EXPLORATION.replace(r#"<sce:outside most="3">"#, "<sce:outside>");
        let waits =
            format!(r#"<sce:assume><sce:arrival when="settled"/></sce:assume>{SAFE_AND_LIVE}"#);
        let settled = write(&with_kid(&waits, &open)).expect("a module");
        assert!(settled.arrives_settled);
        for expected in [
            ends,
            "SettlesAgain == []<>((Settled /\\ Clear) \\/ phase = \"end\")\n",
        ] {
            assert!(
                settled.text.contains(expected),
                "missing {expected:?} in\n{}",
                settled.text
            );
        }
    }

    /// docs/adr/0156, D17: where a step of the machine is withheld because
    /// what it would compute leaves TLC's integers, the module states
    /// `WithinIntegerRange`, and a behaviour that ends at the cut breaks
    /// neither a progress guarantee nor `MacrostepsEnd`, whether arrivals are
    /// counted or the environment waits; a machine of another data model,
    /// whose steps are never cut, is written as before. Turns red if the
    /// invariant is not written, or not as `~CutHere`, if `BoundReached` or
    /// `MacrostepsEnd` lacks the cut's escape, if a progress guarantee of
    /// the environment that waits is written without `BoundReached`, if a
    /// guarantee of safety takes the escape, or if a machine of another data
    /// model is given any of it (`PropertiesModule::cuts`).
    #[test]
    fn a_step_cut_at_tlcs_integers_is_a_bound_of_its_own() {
        let progress = "Guarantee2 ==\n    BoundReached \\/ ((obs.made /\\ (\"unlocked\" \\in obs.conf)) ~> (obs.made /\\ (\"locked\" \\in obs.conf)))\n";
        let safety = "Guarantee1 ==\n    obs.made => (";
        let counted = write(&static_documents(SAFE_AND_LIVE, EXPLORATION)).expect("a module");
        assert!(counted.cuts());
        for expected in [
            "MacrostepsEnd == []<>(AtRest \\/ phase = \"end\") \\/ <>[]CutHere\n",
            "WithinIntegerRange == ~CutHere\n",
            "BoundReached == <>[]BoundRefuses \\/ <>[]CutHere\n",
            progress,
            safety,
        ] {
            assert!(
                counted.text.contains(expected),
                "missing {expected:?} in\n{}",
                counted.text
            );
        }

        let open = EXPLORATION.replace(r#"<sce:outside most="3">"#, "<sce:outside>");
        let waits =
            format!(r#"<sce:assume><sce:arrival when="settled"/></sce:assume>{SAFE_AND_LIVE}"#);
        let settled = write(&static_documents(&waits, &open)).expect("a module");
        assert!(settled.cuts() && settled.arrives_settled);
        for expected in [
            "MacrostepsEnd == []<>(AtRest \\/ phase = \"end\") \\/ <>[]CutHere\n",
            "WithinIntegerRange == ~CutHere\n",
            "BoundReached == <>[]CutHere\n",
            progress,
            safety,
        ] {
            assert!(
                settled.text.contains(expected),
                "missing {expected:?} in\n{}",
                settled.text
            );
        }
        assert!(!settled.text.contains("BoundRefuses"), "{}", settled.text);

        let uncut = write(&documents(SAFE_AND_LIVE, false, EXPLORATION)).expect("a module");
        assert!(!uncut.cuts());
        assert!(
            !uncut.text.contains("CutHere") && !uncut.text.contains(WITHIN_INTEGER_RANGE),
            "{}",
            uncut.text
        );
        assert!(
            uncut
                .text
                .contains("MacrostepsEnd == []<>(AtRest \\/ phase = \"end\")\n"),
            "{}",
            uncut.text
        );
        let uncut_waits = write(&documents(&waits, false, &open)).expect("a module");
        assert!(
            !uncut_waits.text.contains("BoundReached"),
            "{}",
            uncut_waits.text
        );
    }

    /// A properties body that assumes the environment waits for the machine
    /// to settle, with an event that keeps coming and a wait for it.
    const WAITS: &str = r#"<sce:assume>
            <sce:arrival when="settled"/>
            <sce:recurs req="ENV-1" cond="_event.name == 'push'"/>
        </sce:assume>
        <sce:guarantee>
            <sce:always req="TURN-1" cond="!(In('locked') &amp;&amp; In('unlocked'))"/>
            <sce:leads-to req="TURN-2" from="In('unlocked')" to="In('locked')"/>
        </sce:guarantee>"#;

    /// docs/adr/0115, D15: an exploration of a document that assumes the
    /// environment waits names no count of arrivals, and one of a document
    /// that does not names one where events come. Turns red if either
    /// exploration is taken, or refused without saying why.
    #[test]
    fn an_exploration_names_a_count_exactly_where_arrivals_are_counted() {
        let open = EXPLORATION.replace(r#"<sce:outside most="3">"#, "<sce:outside>");
        let (code, found) = refusals_of(write(&documents(WAITS, false, EXPLORATION)));
        assert_eq!(code, "declaration", "{found:?}");
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with(&format!(
                "names the most events that come from outside (3), and turnstile_properties.scxml \
                 assume {ARRIVAL_SETTLED}"
            )),
            "{found:?}"
        );
        let counted = WAITS.replace(r#"<sce:arrival when="settled"/>"#, "");
        let (code, found) = refusals_of(write(&documents(&counted, false, &open)));
        assert_eq!(code, "declaration", "{found:?}");
        assert!(
            found[0].starts_with(
                "names no most of the events that come from outside, and \
                 turnstile_properties.scxml do not assume"
            ),
            "{found:?}"
        );
        assert!(write(&documents(WAITS, false, &open)).is_ok());
        assert!(write(&documents(&counted, false, EXPLORATION)).is_ok());
    }

    /// docs/adr/0115, D15: under the environment that waits the model is run
    /// with ArriveSettled and no count, its queues are bounded by their
    /// capacities, every step of the interpreter is held within them, the
    /// machine is held to settling again, and the assumption is listed with
    /// the others. Turns red if the configuration counts arrivals or leaves
    /// ArriveSettled out, if a count, a bound of arrivals or its escape is
    /// written, if a step may pass a capacity, if the settling is dropped, or
    /// if the element goes unlisted.
    #[test]
    fn the_environment_that_waits_is_written_with_its_capacities() {
        let open = EXPLORATION.replace(r#"<sce:outside most="3">"#, "<sce:outside>");
        let written = write(&documents(WAITS, false, &open)).expect("a module");
        let text = &written.text;
        let config = written.config(Spec::Live, Check::Property(SETTLES_AGAIN));
        assert!(
            config.contains(
                "    Outside <- PropOutside\n    MaxOutside = 0\n    ArriveSettled = TRUE\n"
            ),
            "{config}"
        );
        for expected in [
            "PropOutside == {Variant(\"Ev_coin\", UNIT), Variant(\"Ev_push\", UNIT)}\n",
            "PropDelayedCapacity == 2 \\* no sce:scheduler-capacity declared: a bound of the search\n",
            "PropQueueCapacity == 2 \\* no sce:capacity declared: a bound of the search\n",
            "InCapacity == delayed.len <= PropDelayedCapacity /\\ externalQueue.len <= PropQueueCapacity\n",
            "    \\/ CanExternal /\\ Passed(ExternalResult)\n",
            "DelayedKept == ~StepPasses(DelayedPassed)\n",
            "QueueKept == ~StepPasses(QueuePassed)\n",
            "PStart == Start /\\ taking' = Taking /\\ Observe /\\ InCapacity'\n",
            "PExternal == External /\\ taking' = Taking /\\ Observe /\\ InCapacity'\n",
            "PStop == Stop /\\ taking' = Taking /\\ Observe /\\ InCapacity'\n",
            "SettlesAgain == []<>(Settled \\/ phase = \"end\")\n",
            "MacrostepsEnd == []<>(AtRest \\/ phase = \"end\")\n",
            "Guarantee2 ==\n    (obs.made /\\ (\"unlocked\" \\in obs.conf)) ~> (obs.made /\\ (\"locked\" \\in obs.conf))\n",
            "    /\\ SF_pvars(\\E e \\in Outside : Recurring1(e) /\\ PArrive(e))\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        for absent in [
            "PropMaxOutside",
            "WithinMost ==",
            "BoundRefuses",
            "BoundReached",
        ] {
            assert!(!text.contains(absent), "{absent:?} written in\n{text}");
        }
        assert!(written.arrives_settled);
        assert_eq!(written.most, 0);
        assert_eq!(written.assumptions, [ARRIVAL_SETTLED, "ENV-1"]);
        assert_eq!(
            written.capacities,
            [
                Capacity {
                    queue: Queue::Delayed,
                    most: SEARCHED_CAPACITY,
                    declared: false,
                    deployed: false,
                },
                Capacity {
                    queue: Queue::External,
                    most: SEARCHED_CAPACITY,
                    declared: false,
                    deployed: false,
                },
            ]
        );
        assert_eq!(
            written.capacities[0].bound(),
            "the delayed sends waiting (2)"
        );

        let counted = WAITS.replace(r#"<sce:arrival when="settled"/>"#, "");
        let written = write(&documents(&counted, false, EXPLORATION)).expect("a module");
        let config = written.config(Spec::Live, Check::Property(MACROSTEPS_END));
        assert!(
            config.contains(
                "    Outside <- PropOutside\n    MaxOutside <- PropMaxOutside\n    ArriveSettled = FALSE\n"
            ),
            "{config}"
        );
        assert!(!written.text.contains("SettlesAgain"), "{}", written.text);
        assert!(!written.text.contains("InCapacity"), "{}", written.text);
        assert!(written.capacities.is_empty());
        assert_eq!(written.assumptions, ["ENV-1"]);
    }

    /// docs/adr/0115, D15: a capacity the document declares bounds its queue
    /// in the search, and passing it is the machine's violation. Turns red if
    /// a declared capacity is read as the search's bound, or not read.
    #[test]
    fn a_declared_capacity_bounds_its_queue() {
        let open = EXPLORATION.replace(r#"<sce:outside most="3">"#, "<sce:outside>");
        let mut read = documents(WAITS, false, &open);
        read.machine = statechart(
            &TURNSTILE.replace(
                r#"name="turnstile""#,
                r#"name="turnstile" xmlns:sce="http://sce.dev/ext" sce:scheduler-capacity="3" sce:capacity="5""#,
            ),
            "turnstile",
        );
        let written = write(&read).expect("a module");
        assert_eq!(
            written.capacities,
            [
                Capacity {
                    queue: Queue::Delayed,
                    most: 3,
                    declared: true,
                    deployed: false,
                },
                Capacity {
                    queue: Queue::External,
                    most: 5,
                    declared: true,
                    deployed: false,
                },
            ]
        );
        for expected in [
            "PropDelayedCapacity == 3 \\* declared by sce:scheduler-capacity\n",
            "PropQueueCapacity == 5 \\* declared by sce:capacity\n",
        ] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
        // The machine's flat module is run at the capacities it declares.
        let config = written.config(Spec::Safe, Check::Invariant("Guarantee1"));
        assert!(
            config.contains("    QueueCapacity = 5\n    DelayedCapacity = 3\n"),
            "{config}"
        );
    }

    /// The capacity a deployment gives the event queue of a machine whose
    /// document declares none bounds the queue as one the document declares
    /// does, so a step that would pass it is the machine's violation, and the
    /// module names it the deployment's. Turns red if it is read as a bound of
    /// the search (`Capacity::of`), or written as the document's
    /// `sce:capacity` (the first arm of `capacities_text`).
    #[test]
    fn a_capacity_the_deployment_gives_bounds_the_queue_as_a_declared_one() {
        let open = EXPLORATION.replace(r#"<sce:outside most="3">"#, "<sce:outside>");
        let mut read = documents(WAITS, false, &open);
        read.machine.model.event_queue_capacity = Some(1);
        read.machine.model.event_queue_capacity_deployed = true;
        let written = write(&read).expect("a module");
        assert_eq!(
            written.capacities,
            [
                Capacity {
                    queue: Queue::Delayed,
                    most: SEARCHED_CAPACITY,
                    declared: false,
                    deployed: false,
                },
                Capacity {
                    queue: Queue::External,
                    most: 1,
                    declared: true,
                    deployed: true,
                },
            ]
        );
        let expected = "PropQueueCapacity == 1 \\* the deployment's \
                        scheduler.default_event_queue_capacity: no sce:capacity declared\n";
        assert!(
            written.text.contains(expected),
            "missing {expected:?} in\n{}",
            written.text
        );
        // The machine's flat module is run at the capacity it is deployed with.
        let config = written.config(Spec::Safe, Check::Invariant("Guarantee1"));
        assert!(config.contains("    QueueCapacity = 1\n"), "{config}");
    }

    /// Turns red if an observer's semantics is instantiated with the
    /// environment that waits, which no observer has: it takes each
    /// observation as its event.
    #[test]
    fn an_observer_never_waits_for_arrivals() {
        let written = write(&documents(EVERY_FORM, true, EXPLORATION)).expect("a module");
        assert!(
            written
                .text
                .contains("    MaxOutside <- 0,\n    ArriveSettled <- FALSE,\n"),
            "{}",
            written.text
        );
    }

    /// Turns red if a form is written as another formula, a condition stops
    /// reading the observation it names, or the observation before stops
    /// being `before`.
    #[test]
    fn each_form_is_its_formula_over_the_observation() {
        let written = write(&documents(EVERY_FORM, true, EXPLORATION)).expect("a module");
        let text = &written.text;
        for expected in [
            "---- MODULE turnstileProperties ----\n",
            "EXTENDS turnstile",
            "\\* TURN-1\nGuarantee1 ==\n    obs.made => (~((\"locked\" \\in obs.conf) /\\ (\"unlocked\" \\in obs.conf)))\n",
            "Guarantee2 ==\n    (obs.made /\\ before.observation.made) => (obs.data.coins >= before.observation.data.coins)\n",
            "Guarantee3 ==\n    BoundReached \\/ ((obs.made /\\ (\"unlocked\" \\in obs.conf)) ~> (obs.made /\\ (\"locked\" \\in obs.conf)))\n",
            "Guarantee4 ==\n    (obs.made /\\ (\"unlocked\" \\in obs.conf))\n",
            "Guarantee5 ==\n    obs.made => ((~(\"unlocked\" \\in obs.conf)) \\/ (\"paid\" \\in observers[1].conf))\n",
            "Assumed(e) == (Variant(VariantTag(e), UNIT) # Variant(\"Ev_kick\", UNIT))\n",
            "PropOutside == {Variant(\"Ev_coin\", UNIT), Variant(\"Ev_push\", UNIT)}\n",
            "PropMaxOutside == 3\n",
            "Guarantee4Unseen == ~Guarantee4\n",
            "====\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let witnesses: Vec<Option<&str>> = written
            .guarantees
            .iter()
            .map(|g| g.witness.as_deref())
            .collect();
        assert_eq!(
            witnesses,
            [None, None, None, Some("Guarantee4Unseen"), None],
            "only a possibility has a witness to find"
        );
        let judged: Vec<(&str, Judged)> = written
            .guarantees
            .iter()
            .map(|g| (g.req.as_str(), g.judged))
            .collect();
        assert_eq!(
            judged,
            [
                ("TURN-1", Judged::Invariant),
                ("TURN-2", Judged::Invariant),
                ("TURN-3", Judged::Temporal),
                ("TURN-4", Judged::Possible),
                ("TURN-5", Judged::Invariant),
            ]
        );
        assert_eq!(written.assumptions, ["ENV-1"]);
    }

    /// Turns red if a part is made stronger the wrong way: false where it
    /// stands under an even count of negations (the `to` of a leads-to),
    /// true elsewhere (its `from`, a part under one negation).
    #[test]
    fn each_part_is_made_stronger_by_its_polarity() {
        let written = write(&documents(EVERY_FORM, true, EXPLORATION)).expect("a module");
        let text = &written.text;
        for expected in [
            "Guarantee1Stronger1 ==\n    obs.made => (~(TRUE /\\ (\"unlocked\" \\in obs.conf)))\n",
            "Guarantee1Stronger2 ==\n    obs.made => (~((\"locked\" \\in obs.conf) /\\ TRUE))\n",
            "Guarantee3Stronger1 ==\n    BoundReached \\/ ((obs.made /\\ (TRUE)) ~> (obs.made /\\ (\"locked\" \\in obs.conf)))\n",
            "Guarantee3Stronger2 ==\n    BoundReached \\/ ((obs.made /\\ (\"unlocked\" \\in obs.conf)) ~> (obs.made /\\ (FALSE)))\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let leads_to = &written.guarantees[2];
        assert_eq!(
            leads_to
                .strengthened
                .iter()
                .map(|s| (s.part.as_str(), s.by))
                .collect::<Vec<_>>(),
            [("In('unlocked')", true), ("In('locked')", false)]
        );
    }

    /// docs/adr/0115, D9, the amendment of 2026-12-11: a possibility asked
    /// from a condition states the condition by an operator of its own, of
    /// the observation as its `cond` is. A part of its `cond` made stronger
    /// keeps that condition; a part of the condition made stronger, true
    /// since the guarantee is stronger asked from more states, makes one of
    /// its own. Turns red if the condition is not written, is written into
    /// the guarantee's own operator, is made stronger the wrong way, or a
    /// part made stronger is asked from another condition than its own.
    #[test]
    fn a_possibility_asked_from_a_condition_states_it_apart() {
        let body = r#"<sce:guarantee>
            <sce:possible req="TURN-6" from="coins &gt; 0" cond="In('locked')"/>
        </sce:guarantee>"#;
        let written = write(&documents(body, false, EXPLORATION)).expect("a module");
        let text = &written.text;
        for expected in [
            "\\* TURN-6\nGuarantee1 ==\n    (obs.made /\\ (\"locked\" \\in obs.conf))\n",
            "Guarantee1From ==\n    (obs.made /\\ (obs.data.coins > 0))\n",
            "Guarantee1Stronger1 ==\n    (obs.made /\\ (FALSE))\n",
            "Guarantee1Stronger2From ==\n    (obs.made /\\ (TRUE))\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let possible = &written.guarantees[0];
        assert_eq!(possible.from.as_deref(), Some("Guarantee1From"));
        assert_eq!(
            possible
                .strengthened
                .iter()
                .map(|s| (s.part.as_str(), s.by, s.from.as_deref()))
                .collect::<Vec<_>>(),
            [
                ("In('locked')", false, Some("Guarantee1From")),
                ("coins > 0", true, Some("Guarantee1Stronger2From")),
            ]
        );
    }

    /// The conjuncts `TimeGoesOn` is written as in a module, where it owes
    /// the first send pending of each kind of the machine's (`by_kind`
    /// names each kind's first).
    fn owed_by_kind(by_kind: &[&str]) -> String {
        let conjuncts: Vec<String> = by_kind
            .iter()
            .map(|first| {
                format!(
                    "    /\\ ([]<><<PMarkAt({first})' # PMarkAt({first})>>_pvars \\/ \
                     <>[](~ENABLED <<PDueAt({first})>>_pvars))"
                )
            })
            .collect();
        format!("TimeGoesOn ==\n{}\n\n", conjuncts.join("\n"))
    }

    /// docs/adr/0115, the amendments of 2026-12-11 and 2026-12-14: a machine
    /// that makes a send with a delay owes each send pending its coming due,
    /// strongly fair to the first send pending of each kind, those to the
    /// internal queue and the rest, and one that makes none owes nothing: its
    /// `TimeGoesOn` is true, and its live specification conjoins it as every
    /// machine's does. Turns red if `time_goes_on` writes anything of sends
    /// for a machine that makes no delayed send; if a machine that makes one
    /// is owed less, a kind of its sends is left out, or its sends are owed
    /// by their marks, whose every one doubles the disjunctive normal form
    /// TLC takes of a temporal property until, at 64 marks, TLC ends the run
    /// with no verdict; if its live specification leaves the obligation out;
    /// or if the tables of a document of another data model than
    /// `sce-static` forget the send with a delay it makes, so that it is
    /// owed nothing.
    #[test]
    fn a_send_is_owed_its_coming_due_only_where_one_can_wait() {
        let owed = owed_by_kind(&["PFirstInternal", "PFirstOther"]);
        let mark_at = "PMarkAt(fp_i) == IF fp_i = 0 THEN 0 ELSE DelayedAt(delayed, fp_i).mark\n";
        let due_at = "PDueAt(fp_i) == fp_i # 0 /\\ PDue(fp_i)\n";
        let internal = "PFirstInternal ==\n    LET fp_at == {fp_i \\in 1..DelayedCapacity : \
                        fp_i <= delayed.len /\\ DelayedAt(delayed, fp_i).internal}\n    \
                        IN  IF fp_at = {} THEN 0 ELSE CHOOSE fp_i \\in fp_at : \
                        \\A fp_j \\in fp_at : fp_i <= fp_j\n";
        let other = "PFirstOther ==\n    LET fp_at == {fp_i \\in 1..DelayedCapacity : \
                     fp_i <= delayed.len /\\ ~DelayedAt(delayed, fp_i).internal}\n";
        let nothing_owed = "\nTimeGoesOn == TRUE\n";
        let turnstile = write(&documents(EVERY_FORM, true, EXPLORATION)).expect("a module");
        assert!(!turnstile.machine.tables.delays);
        let text = &turnstile.text;
        assert!(text.contains(nothing_owed), "{text}");
        for absent in ["PFirst", "PMarkAt(", "PDueAt(", "PMarkHeld(", "PDueMarked("] {
            assert!(!text.contains(absent), "{absent:?} written in\n{text}");
        }
        assert_eq!(
            turnstile.statement("PLiveSpec").as_deref(),
            Some(
                "PLiveSpec == /\\ PSpec\n    /\\ ([]<>(~StepEnabled) \\/ []<><<PStep>>_pvars)\n    \
                 /\\ TimeGoesOn"
            ),
            "{text}"
        );
        let timer = written_of(
            "internal_timer_properties.scxml",
            "internal_timer_exploration.scxml",
        );
        assert!(timer.machine.tables.delays);
        let text = &timer.text;
        for expected in [owed.as_str(), mark_at, due_at, internal, other] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        for absent in [
            nothing_owed,
            "PMarkHeld(",
            "PDueMarked(",
            "2 * DelayedCapacity",
        ] {
            assert!(!text.contains(absent), "{absent:?} written in\n{text}");
        }
        let live = timer
            .statement("PLiveSpec")
            .expect("the live specification");
        assert!(live.contains("\n    /\\ TimeGoesOn"), "{live}");
        // The turnstile of the fixture, an `ecmascript` document, locks
        // itself again after a delay: it makes a send with one as surely as a
        // `sce-static` document does, and is owed its coming due.
        let relocking = written_of("turnstile_properties.scxml", "turnstile_exploration.scxml");
        assert!(relocking.machine.tables.delays);
        let text = &relocking.text;
        for expected in [owed.as_str(), mark_at, due_at, internal, other] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0115, the amendment of 2026-12-14: what a machine that makes
    /// a send with a delay owes its sends is written alike at every capacity
    /// of them, one conjunct by kind of send and none by send or mark, so the
    /// disjunctive normal form TLC takes of a temporal property judged under
    /// it, which each strong fairness doubles, is as large at every capacity:
    /// the same text at a capacity of 2 and of 32, and the same live
    /// specification, the run given its capacity as a constant alone. Turns
    /// red if `time_goes_on` or `Pending::written` writes a conjunct by
    /// send or by mark, a number of the capacity into what is owed, or any
    /// number of conjuncts but one by kind.
    #[test]
    fn time_goes_on_is_written_alike_at_every_capacity() {
        let at = |capacity: u32| {
            let mut read = documents(EVERY_FORM, true, EXPLORATION);
            read.machine = statechart(
                &TURNSTILE
                    .replace(
                        r#"name="turnstile""#,
                        &format!(
                            r#"name="turnstile" xmlns:sce="http://sce.dev/ext" sce:scheduler-capacity="{capacity}""#
                        ),
                    )
                    .replace(
                        r#"<state id="unlocked">"#,
                        r#"<state id="unlocked"><onentry><send event="push" delay="5s"/></onentry>"#,
                    ),
                "turnstile",
            );
            write(&read).expect("a module")
        };
        // From the first definition of what the sends are owed to the end of
        // TimeGoesOn.
        let owed = |written: &PropertiesModule| -> String {
            let text = &written.text;
            let from = text
                .find("\\* The mark of the send pending at the place fp_i")
                .unwrap_or_else(|| panic!("no send is owed in\n{text}"));
            let definition = text
                .find("\nTimeGoesOn ==\n")
                .unwrap_or_else(|| panic!("no TimeGoesOn in\n{text}"));
            let end = text[definition + 1..]
                .find("\n\n")
                .map(|at| definition + 1 + at)
                .unwrap_or_else(|| panic!("TimeGoesOn does not end in\n{text}"));
            text[from..end].to_string()
        };
        let (two, many) = (at(2), at(32));
        assert!(two.machine.tables.delays);
        assert_eq!(two.machine.tables.capacities.delayed.slots, 2);
        assert_eq!(many.machine.tables.capacities.delayed.slots, 32);
        let written = owed(&two);
        assert_eq!(written, owed(&many));
        assert!(
            written.ends_with(owed_by_kind(&["PFirstInternal", "PFirstOther"]).trim_end()),
            "{written}"
        );
        assert_eq!(two.statement("PLiveSpec"), many.statement("PLiveSpec"));
        let config =
            |module: &PropertiesModule| module.config(Spec::Live, Check::Property(MACROSTEPS_END));
        let (two, many) = (config(&two), config(&many));
        assert!(two.contains("    DelayedCapacity = 2\n"), "{two}");
        assert_eq!(
            two.replace("    DelayedCapacity = 2\n", "    DelayedCapacity = 32\n"),
            many
        );
    }

    /// docs/adr/0115, the amendment of 2026-12-14; docs/adr/0172, D3: a
    /// machine whose sends come due against the turn's instant owes the first
    /// send pending of each kind the clock tells apart too, of each queue's:
    /// those whose instant the turn's has reached, and those a moment the
    /// exploration names reaches that open a turn. Turns red if
    /// `Pending::by_queue_and_clock` leaves a kind out, reads a send's
    /// instant otherwise than `DueOnClock` does, or the clocked machine is
    /// owed its sends as one with no clock is.
    #[test]
    fn a_send_on_the_clock_is_owed_by_the_first_of_each_kind_the_clock_tells_apart() {
        let watch = written_of("watch_properties.scxml", "watch_exploration.scxml");
        assert!(watch.machine.tables.delays);
        let text = &watch.text;
        assert!(text.contains("\nDueOnClock(i) ==\n"), "{text}");
        let instant = static_terms::INSTANT_DATA;
        let send = "DelayedAt(delayed, fp_i)";
        let first = |name: &str, holds: &str| {
            format!(
                "{name} ==\n    LET fp_at == {{fp_i \\in 1..DelayedCapacity : \
                 fp_i <= delayed.len /\\ {holds}}}\n"
            )
        };
        let reached = format!("datamodel.{instant} >= dueAt[{send}.mark]");
        let reachable = format!("{send}.out = <<>> /\\ dueAt[{send}.mark] <= LastMoment");
        for expected in [
            first(
                "PFirstInternalReached",
                &format!("{send}.internal /\\ {reached}"),
            ),
            first(
                "PFirstOtherReached",
                &format!("~{send}.internal /\\ {reached}"),
            ),
            first(
                "PFirstInternalReachable",
                &format!("{send}.internal /\\ {reachable}"),
            ),
            first(
                "PFirstOtherReachable",
                &format!("~{send}.internal /\\ {reachable}"),
            ),
            owed_by_kind(&[
                "PFirstInternalReached",
                "PFirstOtherReached",
                "PFirstInternalReachable",
                "PFirstOtherReachable",
            ]),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        for absent in ["PFirstInternal ==", "PFirstOther ==", "PMarkHeld("] {
            assert!(!text.contains(absent), "{absent:?} written in\n{text}");
        }
    }

    /// Turns red if a kind of step loses the name TLC reports it by, or a row
    /// of the transitions is named otherwise than a run trace names it.
    #[test]
    fn each_kind_of_step_is_an_action_of_its_own_name() {
        let written = write(&documents(EVERY_FORM, true, EXPLORATION)).expect("a module");
        let text = &written.text;
        for expected in [
            "PStart == Start /\\ taking' = Taking /\\ Observe\n",
            "PEventless == Eventless /\\ taking' = Taking /\\ Observe\n",
            "PInternal == Internal /\\ taking' = Taking /\\ Observe\n",
            "PExternal == External /\\ taking' = Taking /\\ Observe\n",
            "PStop == Stop /\\ taking' = Taking /\\ Observe\n",
            "PStep == PStart \\/ PEventless \\/ PInternal \\/ PExternal \\/ PStop\n",
            "PDueAny == \\E i \\in 1..DelayedCapacity : PDue(i)\n",
            "    \\/ PDueAny\n    \\/ \\E e \\in Outside : PArrive(e)\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        for (name, _) in crate::formal::behaviour::ACTIONS {
            assert!(
                text.contains(&format!("\n{name} ==")) || text.contains(&format!("\n{name}(")),
                "the action {name} a behaviour is read by is not written in\n{text}"
            );
        }
        let fired = |source: &str, index: u32| {
            Some(Fired {
                source: source.to_string(),
                index,
            })
        };
        assert_eq!(
            written.rows,
            [fired("locked", 0), fired("unlocked", 0), None],
            "the written transitions by state, then the document's own"
        );
    }

    /// The event a macrostep took is the document's event with no name where
    /// the interpreter starts, written out. Turns red if a part of the module
    /// is written as a plain string again, which leaves the name of the
    /// prefix in braces where TLC reads a set (`{DOCUMENT_PREFIX}NoEvent`).
    #[test]
    fn the_event_a_start_takes_is_the_documents_event_with_no_name() {
        let written = write(&documents(EVERY_FORM, true, EXPLORATION)).expect("a module");
        let text = &written.text;
        assert!(
            text.contains(
                "Taking == IF CanStart THEN DocNoEvent ELSE IF CanExternal THEN \
                 externalQueue.s1 ELSE taking\n"
            ),
            "{text}"
        );
        assert!(!text.contains("DOCUMENT_PREFIX"), "{text}");
    }

    /// No module the properties judge writes, and no configuration of its
    /// runs, holds the name of a constant in braces: the placeholder of a
    /// format string that a part pushed as a plain string left as it is.
    /// Turns red if a part of any of them is written so again, as `Taking` was
    /// (`{DOCUMENT_PREFIX}NoEvent`, which SANY refused), of the documents the
    /// tests here read: the turnstile with every form, with and without the
    /// paths' history, and the door, the counter, the shapes, the
    /// connection of CAN transport and the holder of payloads of the fixture.
    #[test]
    fn no_module_the_properties_judge_writes_holds_a_name_left_in_braces() {
        let every_form = documents(EVERY_FORM, true, EXPLORATION);
        let mut written = vec![
            (
                "every form".to_string(),
                write(&every_form).expect("a module"),
            ),
            (
                "every form, with the paths' history".to_string(),
                write_meeting(&every_form, &[Met::Rows]).expect("the paths' module"),
            ),
        ];
        for (properties, exploration) in [
            ("door_properties.scxml", "door_exploration.scxml"),
            ("door_properties.scxml", "door_alarm_exploration.scxml"),
            (
                "static_counter_properties.scxml",
                "static_counter_exploration.scxml",
            ),
            (
                "static_shapes_properties.scxml",
                "static_shapes_exploration.scxml",
            ),
            ("cantp_properties.scxml", "cantp_exploration.scxml"),
            ("cantp_properties.scxml", "cantp_relay_exploration.scxml"),
            (
                "blob_holder_properties.scxml",
                "blob_holder_exploration.scxml",
            ),
            ("sends_properties.scxml", "sends_exploration.scxml"),
            ("sends_properties.scxml", "sends_silent_exploration.scxml"),
            (
                "sends_alone_properties.scxml",
                "sends_alone_exploration.scxml",
            ),
            ("console_properties.scxml", "console_exploration.scxml"),
            (
                "console_properties.scxml",
                "console_silent_exploration.scxml",
            ),
            ("watch_properties.scxml", "watch_exploration.scxml"),
            ("watch_properties.scxml", "watch_unarmed_exploration.scxml"),
            ("watch_properties.scxml", "watch_stale_exploration.scxml"),
        ] {
            let documents = read(
                &fixture(properties),
                &fixture(exploration),
                document_model::Reading::default(),
            )
            .expect("the documents");
            written.push((
                format!("{properties} with {exploration}"),
                write(&documents).expect("a module"),
            ));
        }
        for (document, module) in &written {
            let mut texts: Vec<(String, String)> = [
                ("the properties module", &module.text),
                ("the machine's module", &module.machine.text),
                ("the machine's flat module", &module.machine.flat),
                ("the machine's timed module", &module.machine.timed),
                ("the machine's assumptions", &module.machine.assumptions),
            ]
            .into_iter()
            .map(|(what, text)| (what.to_string(), text.clone()))
            .collect();
            let operators: Vec<&str> = module
                .guarantees
                .iter()
                .map(|guarantee| guarantee.operator.as_str())
                .collect();
            texts.push(module.carrying_module(&operators));
            texts.push((
                "the configuration of every invariant together".to_string(),
                module.config(Spec::Live, Check::Invariants(&operators)),
            ));
            for (name, text) in module
                .refinement
                .iter()
                .flat_map(|refinement| &refinement.modules)
            {
                texts.push((name.clone(), text.clone()));
            }
            for spec in [Spec::Safe, Spec::Live, Spec::Possible, Spec::Refine] {
                texts.push((
                    format!("the configuration of {spec:?}"),
                    module.config(spec, Check::Nothing),
                ));
            }
            for (what, text) in &texts {
                let left = crate::formal::unsubstituted_placeholders(text);
                assert!(
                    left.is_empty(),
                    "{document}: {what} holds {left:?}:\n{text}"
                );
            }
        }
    }

    /// Turns red if the observer stops being a statechart of its own over
    /// Appendix D, taken a macrostep at a time.
    #[test]
    fn an_observer_is_the_semantics_over_its_own_tables() {
        let written = write(&documents(EVERY_FORM, true, EXPLORATION)).expect("a module");
        let text = &written.text;
        for expected in [
            "Obs1States == {",
            "Obs1Guard(cond, data, event, conf) == Holds(FALSE)\n",
            "Observer1 == INSTANCE AppendixD WITH\n    Root <- Root,\n    States <- Obs1States,\n",
            "    ExitOneByOne <- TRUE,\n    EntryUpToActive <- TRUE,\n    HistoryEntryInactive <- TRUE,\n    \
             CallsComplete <- TRUE\n",
            "    EventName <- Obs1EventName,\n",
            "RECURSIVE Obs1Settle(_)\n",
            "    IF m.phase # \"loop\" \\/ Observer1!MacrostepDone(m) THEN m\n",
            "    ELSE Obs1Settle(Observer1!NextInMacrostep(m).m)\n",
            "    IF e = DocNoEvent \\/ m.phase # \"loop\" THEN m\n",
            "Obs1Take(m, e) ==\n",
            "ObserversAtStart == <<Obs1Start>>\n",
            "ObserversTaking(os, e) == <<Obs1Take(os[1], e)>>\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// The fields of the record Appendix D defines the operator `name` as
    /// (`name == [field |-> value, ...]`), each with the value written, in the
    /// order written.
    fn record_of(semantics: &str, name: &str) -> Vec<(String, String)> {
        let head = format!("\n{name} == [");
        let start = semantics
            .find(&head)
            .unwrap_or_else(|| panic!("Appendix D defines {name} as a record"));
        let mut parts = Vec::new();
        let mut depth = 0usize;
        let mut part = String::new();
        for c in semantics[start + head.len()..].chars() {
            match c {
                ']' if depth == 0 => break,
                ',' if depth == 0 => {
                    parts.push(std::mem::take(&mut part));
                    continue;
                }
                '[' | '{' | '(' => depth += 1,
                ']' | '}' | ')' => depth -= 1,
                _ => {}
            }
            part.push(c);
        }
        parts.push(part);
        parts
            .iter()
            .map(|written| {
                let (field, value) = written
                    .split_once("|->")
                    .unwrap_or_else(|| panic!("{written:?} of {name} is no field"));
                (field.trim().to_string(), value.trim().to_string())
            })
            .collect()
    }

    /// docs/adr/0115, D15: an observer starts from the record Appendix D's own
    /// start is, `Unstarted`, which has every field of `Machine`. Turns red
    /// if an observer's start is written as a record of its own again, which
    /// a field Appendix D adds to `Machine` leaves without it (`calls`, for
    /// ADR 0156 D17, left TLC unable to evaluate any observed judgement), if
    /// `Unstarted` lacks a field `Machine` has, or if `Init` gives a
    /// variable a value `Unstarted` does not hold, the datamodel one of those
    /// `Sample` gives of `Unstarted`'s.
    #[test]
    fn an_observer_starts_from_the_record_appendix_d_starts_from() {
        let written = write(&documents(EVERY_FORM, true, EXPLORATION)).expect("a module");
        let text = &written.text;
        assert!(
            text.contains("Obs1Start == Obs1Settle(Observer1!StartFrom(Observer1!Unstarted).m)\n"),
            "{text}"
        );
        assert!(
            !text.contains("intq |->"),
            "a machine record written apart in\n{text}"
        );

        let semantics = crate::formal::document_model::SEMANTICS_MODULES[0].1;
        let machine = record_of(semantics, "Machine");
        let unstarted = record_of(semantics, "Unstarted");
        let fields = |record: &[(String, String)]| -> BTreeSet<String> {
            record.iter().map(|(field, _)| field.clone()).collect()
        };
        assert!(
            fields(&machine).contains("conf") && fields(&machine).contains("calls"),
            "the control: Machine is read as the record it is: {machine:?}"
        );
        assert_eq!(fields(&unstarted), fields(&machine));
        // `calls`, `cut`, `armed` and `made` are no variable: what a step has
        // made so far, whether it was cut, the sends pending as it began, and
        // the sends it made with their delays.
        for (field, variable) in machine
            .iter()
            .filter(|(field, _)| !["calls", "cut", "armed", "made"].contains(&field.as_str()))
        {
            // The datamodel is the variable the environment gives values of
            // as the session starts (docs/adr/0115, D15, its amendment of
            // 2026-12-07): `Sample` chooses it among those it makes of the
            // one `Unstarted` holds, which is that one alone where the
            // document reads nothing the environment gives.
            let given = if field == "data" {
                format!("    /\\ {variable} \\in Sample(TRUE, Unstarted.{field})\n")
            } else {
                format!("    /\\ {variable} = Unstarted.{field}\n")
            };
            assert!(semantics.contains(&given), "Init does not say {given:?}");
        }
    }

    /// Turns red if an assumption may read the machine, which would excuse it
    /// of anything, or is refused without its name.
    #[test]
    fn an_assumption_about_the_machine_itself_is_refused_by_name() {
        let body = r#"<sce:assume>
                <sce:always req="ENV-1" cond="!In('unlocked') || _event.name == 'coin'"/>
                <sce:recurs req="ENV-2" cond="coins &lt; 3"/>
            </sce:assume>
            <sce:guarantee>
                <sce:leads-to req="TURN-1" from="In('unlocked')" to="In('locked')"/>
            </sce:guarantee>"#;
        let (code, found) = refusals_of(write(&documents(body, false, EXPLORATION)));
        assert_eq!(code, "property-refused", "{found:?}");
        let found = found.join("\n");
        for expected in [
            "`ENV-1` (<sce:always>): an assumption about the machine itself: it reads In('unlocked')",
            "`ENV-2` (<sce:recurs>): an assumption about the machine itself: it reads `coins`",
        ] {
            assert!(found.contains(expected), "missing {expected:?} in\n{found}");
        }
    }

    /// Turns red if a construct with no translation is translated in part,
    /// dropped in silence, or refused alone while the others go unnamed.
    #[test]
    fn every_construct_without_a_translation_is_refused_by_name() {
        let body = r#"<sce:assume>
                <sce:leads-to req="ENV-1" from="_event.name == 'coin'" to="_event.name == 'push'"/>
            </sce:assume>
            <sce:guarantee>
                <sce:always req="TURN-1" cond="_event.data.amount == 1"/>
                <sce:always req="TURN-2" cond="previous(coins) == 0"/>
                <sce:always req="TURN-3" cond="In('nowhere')"/>
                <sce:always req="TURN-4" cond="since.In('paid')"/>
                <sce:recurs req="TURN-5" cond="coins"/>
                <sce:step req="TURN-6" cond="previous(previous(coins)) == coins"/>
            </sce:guarantee>"#;
        let (code, found) = refusals_of(write(&documents(body, false, EXPLORATION)));
        assert_eq!(code, "no-translation", "{found:?}");
        let found = found.join("\n");
        for expected in [
            "`ENV-1` (<sce:leads-to>): an assumption in this form, which has no translation",
            "`TURN-1` (<sce:always>): a member of _event other than its name",
            "`TURN-2` (<sce:always>): previous() reads the observation before, which only an <sce:step> condition reads",
            "`TURN-3` (<sce:always>): `nowhere` is no state of the machine",
            "`TURN-4` (<sce:always>): `since` is no observer of the properties",
            "`TURN-5` (<sce:recurs>): a condition that is an integer",
            "`TURN-6` (<sce:step>): previous() inside previous()",
        ] {
            assert!(found.contains(expected), "missing {expected:?} in\n{found}");
        }
    }

    /// Turns red if an observer may send, which would make it more than a
    /// history of what the machine did.
    #[test]
    fn an_observer_that_sends_is_refused_by_name() {
        let body = r#"<sce:guarantee>
                <sce:always req="TURN-1" cond="!In('unlocked') || since.In('paid')"/>
            </sce:guarantee>"#;
        let mut read = documents(body, true, EXPLORATION);
        read.observers[0].document = statechart(
            &SINCE.replace(
                r#"<transition event="coin" target="paid"/>"#,
                r#"<transition event="coin" target="paid"><send event="told"/></transition>"#,
            ),
            "since",
        );
        let (code, found) = refusals_of(write(&read));
        assert_eq!(code, "no-translation", "{found:?}");
        assert!(
            found
                .iter()
                .any(|r| r.starts_with("the observer `since` (since.scxml): ")
                    && r.contains("an observer sends nothing")),
            "{found:?}"
        );
    }

    /// Turns red if a guarantee that reads nothing of the machine is judged,
    /// where it can only pass for nothing.
    #[test]
    fn a_guarantee_that_reads_nothing_is_refused_as_vacuous() {
        let body = r#"<sce:guarantee>
                <sce:always req="TURN-1" cond="true"/>
            </sce:guarantee>"#;
        let (code, found) = refusals_of(write(&documents(body, false, EXPLORATION)));
        assert_eq!(code, "property-refused", "{found:?}");
        assert_eq!(
            found,
            ["`TURN-1` (<sce:always>): its condition reads nothing of the machine, so it passes for nothing"]
        );
    }

    /// Turns red if an exploration may name an event the machine takes on no
    /// transition, which is no value of its alphabet.
    #[test]
    fn an_exploration_names_only_events_the_machine_takes() {
        let body = r#"<sce:guarantee>
                <sce:always req="TURN-1" cond="!In('unlocked')"/>
            </sce:guarantee>"#;
        let exploration = EXPLORATION.replace(
            r#"<sce:event name="push"/>"#,
            r#"<sce:event name="push"/><sce:event name="kick"/>"#,
        );
        let (code, found) = refusals_of(write(&documents(body, false, &exploration)));
        assert_eq!(code, "declaration", "{found:?}");
        assert_eq!(
            found,
            ["the event `kick` is taken by no transition of turnstile.scxml, so it is no event of its alphabet"]
        );
    }

    /// docs/adr/0115, D15: a behaviour that ends at a bound is neither proof
    /// nor violation of a progress property, whatever the assumptions say.
    /// Turns red if a progress guarantee may be broken by a behaviour that
    /// ends where the most events have come, with an assumption that an event
    /// keeps coming or with none; if a safety guarantee is excused at the
    /// bound; if the bound excuses a behaviour in which it refuses no arrival
    /// (the session has ended, or the assumptions let nothing come); if an
    /// exploration with nothing from outside excuses anything; or if the
    /// escape the judge asks whether the bound decides every fair behaviour
    /// by is given another guarantee than one of progress of a bounded search.
    #[test]
    fn a_progress_behaviour_that_ends_at_a_bound_breaks_nothing() {
        let guarantees = r#"<sce:guarantee>
                <sce:always req="TURN-1" cond="!(In('locked') &amp;&amp; In('unlocked'))"/>
                <sce:leads-to req="TURN-2" from="In('unlocked')" to="In('locked')"/>
            </sce:guarantee>"#;
        let recurring = format!(
            r#"<sce:assume>
                <sce:recurs req="ENV-1" cond="_event.name == 'push'"/>
            </sce:assume>
            {guarantees}"#
        );
        let escaped =
            "Guarantee2 ==\n    BoundReached \\/ ((obs.made /\\ (\"unlocked\" \\in obs.conf)) ~> ";
        for (body, assumed) in [(guarantees, false), (recurring.as_str(), true)] {
            let written = write(&documents(body, false, EXPLORATION)).expect("a module");
            let text = &written.text;
            for expected in [
                "BoundRefuses == arrived = MaxOutside /\\ phase = \"loop\" /\\ \\E e \\in Outside : Assumed(e)\n",
                "BoundReached == <>[]BoundRefuses\n",
                "Guarantee1 ==\n    obs.made => (",
                escaped,
            ] {
                assert!(text.contains(expected), "missing {expected:?} in\n{text}");
            }
            let fair = "    /\\ SF_pvars(\\E e \\in Outside : Recurring1(e) /\\ PArrive(e))\n";
            assert_eq!(text.contains(fair), assumed, "{text}");
            // docs/adr/0115, D15, the amendment of 2026-12-20: the escape the
            // judge asks of whether the bound decides every fair behaviour
            // is the progress guarantee's alone.
            let escapes: Vec<Option<&str>> = written
                .guarantees
                .iter()
                .map(|guarantee| guarantee.escape)
                .collect();
            assert_eq!(escapes, [None, Some(BOUND_REACHED)]);
            assert!(text.contains(&format!("{BOUND_REACHED} == ")), "{text}");
        }
        let quiet = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="exploration"
                name="turnstile_exploration">
            <sce:machine src="turnstile.scxml"/>
        </scxml>"#;
        let written = write(&documents(guarantees, false, quiet)).expect("a module");
        let text = &written.text;
        assert!(text.contains("PropMaxOutside == 0\n"), "{text}");
        assert!(
            text.contains(
                "Guarantee2 ==\n    (obs.made /\\ (\"unlocked\" \\in obs.conf)) ~> (obs.made /\\ (\"locked\" \\in obs.conf))\n"
            ),
            "nothing comes from outside, so no bound cuts and nothing is excused:\n{text}"
        );
        assert!(
            written
                .guarantees
                .iter()
                .all(|guarantee| guarantee.escape.is_none()),
            "{:?}",
            written.guarantees
        );
    }

    /// Turns red if a run is configured otherwise than over the exploration's
    /// bounds and every part of Appendix D in, if it gives a table or an
    /// operator, which the machine's module substitutes into every instance
    /// of the semantics itself, if a run of any kind does not check that no
    /// queue passes its capacity, or if a run of invariants together lists a
    /// temporal property (docs/adr/0115, D15, "Each progress check a search
    /// of its own").
    #[test]
    fn a_run_is_configured_over_the_tables_and_the_exploration() {
        let written = write(&documents(EVERY_FORM, true, EXPLORATION)).expect("a module");
        let config = written.config(Spec::Live, Check::Property("Guarantee3"));
        for expected in [
            "SPECIFICATION PLiveSpec\nCONSTANTS\n    Root = \"scxml\"\n    Outside <- PropOutside\n",
            "    Outside <- PropOutside\n    MaxOutside <- PropMaxOutside\n",
            "    RunToCompletion = TRUE\n",
            "    ExitOneByOne = TRUE\n",
            "    FailureEndsBlock = TRUE\n",
            "    CutToTLC = TRUE\n    QueueCapacity = 64\n    DelayedCapacity = 32\n",
            "INVARIANT\n    NoOverflow\nPROPERTY\n    Guarantee3\nCHECK_DEADLOCK FALSE\n",
        ] {
            assert!(
                config.contains(expected),
                "missing {expected:?} in\n{config}"
            );
        }
        let safe = written.config(Spec::Safe, Check::Invariant("Guarantee1"));
        assert!(
            safe.ends_with("INVARIANTS\n    Guarantee1\n    NoOverflow\nCHECK_DEADLOCK FALSE\n"),
            "{safe}"
        );
        let graph = written.config(Spec::Possible, Check::Nothing);
        assert!(
            graph.ends_with("INVARIANT\n    NoOverflow\nCHECK_DEADLOCK FALSE\n"),
            "{graph}"
        );
        for given in [
            "Guard <-",
            "Execute <-",
            "States <-",
            "Kind <-",
            "Structure <-",
        ] {
            assert!(
                !config.contains(given),
                "the machine's module substitutes its tables and operators itself:\n{config}"
            );
        }
        let (name, possible) = written.carrying_module(&["Guarantee4", "Guarantee4Stronger1"]);
        assert_eq!(name, "turnstilePropertiesPossible");
        for expected in [
            "\nVARIABLES sce_holds_1, sce_holds_2\n",
            "\nPossibleInit ==\n    /\\ PInit\n",
            "\nPossibleNext ==\n    /\\ PNext\n",
            "\nPossibleSpec == PossibleInit /\\ [][PossibleNext]_<<pvars, sce_holds_1, sce_holds_2>>\n",
        ] {
            assert!(possible.contains(expected), "{expected} in\n{possible}");
        }
        // Each label is given the predicate of every variable the run's
        // state holds: the flat module's and the properties' own.
        let instance = possible
            .lines()
            .find(|line| line.starts_with("PossibleAt("))
            .unwrap_or_else(|| panic!("an instance in\n{possible}"));
        for variable in [
            "active",
            "datamodel",
            "phase",
            "taking",
            "obs",
            "before",
            "observers",
        ] {
            assert!(
                instance.contains(&format!(" {variable} <- sce_at_")),
                "{variable} in {instance}"
            );
        }
        assert!(
            possible.contains("\n        /\\ sce_holds_2' = PossibleAt(sce_next_1, "),
            "{possible}"
        );
        assert!(
            possible.contains("\n    /\\ \\E sce_next_1 \\in {active'}, "),
            "{possible}"
        );
        assert!(possible.contains(")!Guarantee4Stronger1\n"), "{possible}");
        let together = written.config(
            Spec::Safe,
            Check::Invariants(&["WithinMost", "Guarantee1", "Guarantee1Stronger1"]),
        );
        assert!(
            together.starts_with("SPECIFICATION PSpec\n")
                && together.ends_with(
                    "INVARIANTS\n    WithinMost\n    Guarantee1\n    Guarantee1Stronger1\n    \
                     NoOverflow\nCHECK_DEADLOCK FALSE\n"
                ),
            "{together}"
        );
        assert!(!together.contains("PROPERTIES"), "{together}");
        let alone = written.config(Spec::Live, Check::Property(MACROSTEPS_END));
        assert!(
            alone.starts_with("SPECIFICATION PLiveSpec\n")
                && alone.ends_with(
                    "INVARIANT\n    NoOverflow\nPROPERTY\n    MacrostepsEnd\nCHECK_DEADLOCK FALSE\n"
                ),
            "{alone}"
        );
    }

    /// docs/adr/0115, D15, "What a search keeps": the history variable
    /// `before`, the observation before the last, is written only where a
    /// guarantee reads it, an `<sce:step>` (`previous()` is read in no
    /// other form). A module whose properties hold no step has no such
    /// variable, and every observation leaves it out; one whose properties
    /// hold a step sets it at the start and keeps the observation it
    /// replaces at each. Turns red if `before` is
    /// written where nothing reads it, or left out where a step reads it.
    #[test]
    fn the_observation_before_is_kept_only_where_a_step_reads_it() {
        let unread = written_of(
            "static_shapes_properties.scxml",
            "static_shapes_exploration.scxml",
        );
        assert!(
            unread
                .guarantees
                .iter()
                .all(|guarantee| guarantee.form != "step"),
            "the control holds no step"
        );
        assert!(
            unread.text.contains("VARIABLES taking, obs, observers\n"),
            "{}",
            unread.text
        );
        for absent in [
            "before'",
            "/\\ before =",
            "before.observation",
            "obs, before",
        ] {
            assert!(
                !unread.text.contains(absent),
                "{absent:?} in\n{}",
                unread.text
            );
        }
        let read = written_of("turnstile_properties.scxml", "turnstile_exploration.scxml");
        for expected in [
            "taking, obs, before, observers",
            "    /\\ before = [observation |-> NoObservation, observers |-> ObserversAtStart]\n",
            "    THEN /\\ before' = [observation |-> obs, observers |-> observers]\n         \
             /\\ obs' = [made |-> TRUE, ",
            "before.observation.made",
        ] {
            assert!(
                read.text.contains(expected),
                "missing {expected:?} in\n{}",
                read.text
            );
        }
    }

    /// docs/adr/0156, D16: the history variable `met` is written only where
    /// paths are chosen, so the module the properties judge reads is the same
    /// with or without them. Turns red if `write` writes `met`, if a step of
    /// the interpreter, an arrival or a due send does not keep what it meets,
    /// if `met` starts with something met or is not reset where the machine
    /// is quiet, or if anything else of the module moves where it is written.
    #[test]
    fn the_paths_history_is_written_only_where_paths_are_chosen() {
        let documents = documents(EVERY_FORM, true, EXPLORATION);
        let judged = write(&documents).expect("the properties are written");
        let chosen = write_meeting(&documents, &[Met::Rows]).expect("the paths' module is written");
        for absent in ["observers, met", "Meet", QUIET] {
            assert!(
                !judged.text.contains(absent),
                "the judged module writes {absent:?}:\n{}",
                judged.text
            );
        }
        for line in [
            "VARIABLES taking, obs, before, observers, met",
            "pvars == <<vars, taking, obs, before, observers, met>>",
            "Quiet == Settled \\/ phase = \"end\"",
            "StepMeets == [rows |-> {told'.fired[i] : i \\in 1..Len(told'.fired)}]",
            "Meet == met' = IF Quiet THEN StepMeets ELSE [rows |-> met.rows \\cup StepMeets.rows]",
            "    /\\ met = [rows |-> {}]",
            "PStart == Start /\\ taking' = Taking /\\ Observe /\\ Meet",
            "PEventless == Eventless /\\ taking' = Taking /\\ Observe /\\ Meet",
            "PInternal == Internal /\\ taking' = Taking /\\ Observe /\\ Meet",
            "PExternal == External /\\ taking' = Taking /\\ Observe /\\ Meet",
            "PStop == Stop /\\ taking' = Taking /\\ Observe /\\ Meet",
            "PArrive(e) == Arrive(e) /\\ Assumed(e) /\\ Meet /\\ UNCHANGED <<taking, obs, before, observers>>",
            "PDue(i) == Due(i) /\\ Meet /\\ UNCHANGED <<taking, obs, before, observers>>",
        ] {
            assert!(
                chosen.text.lines().any(|written| written == line),
                "missing {line:?} in\n{}",
                chosen.text
            );
        }
        let (definitions, at_start) = meeting_text(&[Met::Rows]);
        let unmet = chosen
            .text
            .replace(&definitions, "")
            .replace(&at_start, "")
            .replace(" /\\ Meet", "")
            .replace("observers, met", "observers");
        assert_eq!(
            unmet, judged.text,
            "the paths' module moves more than `met`"
        );
        assert_eq!(chosen.rows, judged.rows);
    }
}
