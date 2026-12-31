// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What generated C++ holds on one stack at once, and the stack it is held to
//! (docs/adr/0086, section 16.12, items 4 to 6).
//!
//! C++ holds a bounded value in place, so a variable, an event's payload and an
//! algorithm's result are each as large as their bounds wherever they stand. A
//! budget is the whole stack of a thread and no one value fills it alone, so what is
//! compared with it is the sum of what can stand at the same moment:
//!
//! - the payload a host hands the machine, in the host's own frame;
//! - what the step it is handed to holds: a handler's values, its copies of the lists
//!   it walks and writes, and the algorithms it calls; or the values a child is
//!   started with; or what a child, which runs on its parent's stack, holds itself;
//! - the frames of the engine and of its host.
//!
//! A machine's own variables are no part of it: the machine stands where its host
//! placed it. The measure of a value is [`crate::forge::inline_size::in_place`]'s, what it
//! reserves at least. The widest of each part need not be of one statement, so the sum is
//! an upper bound of what one moment holds.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::forge::error::{GenerateError, StackSumOverBudget};
use crate::forge::expr::call_sites;
use crate::forge::import_source::{imported, type_scope, Imported};
use crate::forge::inline_size::in_place;
use crate::forge::model::{AlgorithmBinding, AlgorithmValueType, ForgeDocument, ForgeImport};
use crate::forge::narrowing::{walks_a_copy, Statement, Writes};
use crate::forge::static_datamodel::seed_slot;
use crate::forge::static_imports::CALLED_KINDS;
use crate::forge::type_ctx::{StaticCallee, StaticSlot};
use crate::forge::value_path::{
    payload_place, record_of, resolve, scope_at, statechart_scope, variable_place, Place,
};
use crate::forge::value_type::{enter_record, enter_union, TypeEnv, TypeScope, ValueType};
use crate::model::{Action, Invoke, NamedPlace, SCXMLModel, State, Variable};

/// The stack generated C++ is held to where no deployment states one
/// (`platform.stack_budget`): 512 KiB, the least that macOS, Windows and glibc give a
/// thread a program starts, each by its documentation.
pub const DEFAULT_STACK_BUDGET: u64 = 512 << 10;

/// What the frames of the engine and of its host are counted at. Chosen and not
/// measured: a machine run on a thread of exactly its sum is what holds it.
pub const FRAMES: u64 = 64 << 10;

/// The stack the C++ machine `model` is held to: its deployment's
/// `platform.stack_budget`, or [`DEFAULT_STACK_BUDGET`].
pub fn stack_budget(model: &SCXMLModel) -> u64 {
    model.stack_budget.unwrap_or(DEFAULT_STACK_BUDGET)
}

// ── Algorithms ───────────────────────────────────────────────

/// What one call of a document a statechart imports stands in, beside what its
/// caller holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallStands {
    /// The bytes of the deepest chain of algorithms it runs, itself included, each
    /// with its variables and its result.
    pub chain: u64,
    /// The algorithms of that chain, by name, the first called first.
    pub algorithms: Vec<String>,
    /// The bytes of its own result.
    pub result: u64,
}

/// What a call of `document`, whose own imports are `imports` written relative to
/// `base_dir`, stands in. An algorithm reads its parameters where its caller holds them,
/// so a parameter counts nothing; a document of another kind holds no variable, and
/// counts the algorithms it calls.
pub(crate) fn call_stands(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
) -> CallStands {
    call_stands_among(document, imports, base_dir, &mut BTreeMap::new())
}

/// [`call_stands`], with `known` what the walk has answered, by the identity of each
/// document. One the walk is inside answers nothing: documents that import each other
/// are refused where the imports are walked.
fn call_stands_among(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
    known: &mut BTreeMap<String, CallStands>,
) -> CallStands {
    let named = crate::forge::import_use::named_aliases(document, &[], imports).unwrap_or_default();
    let mut deepest = CallStands::default();
    for import in imports
        .iter()
        .filter(|import| CALLED_KINDS.contains(&import.kind) && named.contains(&import.alias))
    {
        let Ok(Imported {
            source,
            parsed: Some(parsed),
        }) = imported(base_dir, import)
        else {
            continue;
        };
        let identity = source.identity();
        let callee = match known.get(&identity) {
            Some(answered) => answered.clone(),
            None => {
                known.insert(identity.clone(), CallStands::default());
                let callee_base = source.path.parent().unwrap_or(base_dir);
                let callee =
                    call_stands_among(&parsed.document, &parsed.imports, callee_base, known);
                known.insert(identity, callee.clone());
                callee
            }
        };
        if callee.chain > deepest.chain {
            deepest = callee;
        }
    }
    let ForgeDocument::Algorithm(algorithm) = document else {
        return CallStands {
            result: 0,
            ..deepest
        };
    };
    let scope = type_scope(imports, base_dir);
    let reserved = |ty: &ValueType| in_place(ty, true, &scope);
    let written = |ty: &AlgorithmValueType| ty.clone().bounded().map_or(0, |ty| reserved(&ty));
    let own = algorithm
        .body_bindings()
        .into_iter()
        .map(|binding| match binding {
            AlgorithmBinding::Local { sce_type, .. } => written(sce_type),
            AlgorithmBinding::RecordLocal { alias, .. } => reserved(&ValueType::Record {
                alias: alias.to_string(),
            }),
            AlgorithmBinding::UnionLocal { alias, .. } => reserved(&ValueType::Union {
                alias: alias.to_string(),
            }),
            // An element is read where the collection holds it.
            AlgorithmBinding::ForeachItem { .. } | AlgorithmBinding::ForeachKey { .. } => 0,
        })
        .fold(0u64, u64::saturating_add);
    let result = algorithm.signature.return_type.as_ref().map_or(0, written);
    let mut algorithms = vec![algorithm.name.clone()];
    algorithms.extend(deepest.algorithms);
    CallStands {
        chain: own.saturating_add(result).saturating_add(deepest.chain),
        algorithms,
        result,
    }
}

/// The refusal of the C++ algorithm `document` whose own chain and the frames pass
/// [`DEFAULT_STACK_BUDGET`]; `None` for one that fits, and for any other document. No
/// deployment names an algorithm, so none states another budget or lets a value of it
/// grow.
pub fn algorithm_over_budget(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
) -> Option<GenerateError> {
    let ForgeDocument::Algorithm(algorithm) = document else {
        return None;
    };
    let stands = call_stands(document, imports, base_dir);
    let bytes = stands.chain.saturating_add(FRAMES);
    (bytes > DEFAULT_STACK_BUDGET).then(|| {
        GenerateError::CodegenStackSumOverBudget(Box::new(StackSumOverBudget {
            holder: format!("algorithm '{}'", algorithm.name),
            parts: format!("{}; {}", chain_text(&stands), Stood::Frames.text()),
            bytes,
            budget: DEFAULT_STACK_BUDGET,
            repair: "No deployment lets a value of an algorithm grow, so its owner narrows the \
                     bounds of its variables or of its result"
                .to_string(),
            at: None,
        }))
    })
}

/// The chain of `stands`, as a refusal says it.
fn chain_text(stands: &CallStands) -> String {
    format!(
        "{} for the variables and results of the algorithms {}",
        stands.chain,
        stands
            .algorithms
            .iter()
            .map(|name| format!("`{name}`"))
            .collect::<Vec<_>>()
            .join(" and ")
    )
}

// ── Machines ─────────────────────────────────────────────────

/// A value a stack holds of a place a deployment can name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Held {
    place: NamedPlace,
    /// The value as a refusal names it, with its type and so its bound.
    named: String,
    /// What it reserves in place, and what where the place grows.
    fixed: u64,
    grown: u64,
    grows: bool,
}

impl Held {
    /// What it reserves on the stack, in the storage its place has.
    fn bytes(&self) -> u64 {
        if self.grows {
            self.grown
        } else {
            self.fixed
        }
    }
}

/// The calls of one expression.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Calls {
    /// The call whose algorithms and lent copies reserve the most.
    deepest: CallStands,
    /// The copies that call is lent: each record, union and list of records an
    /// argument names, whose types are the algorithm's own and not the machine's.
    lent: u64,
    /// What every call of the expression answered, each held until its end.
    answers: u64,
}

impl Calls {
    fn bytes(&self) -> u64 {
        self.deepest
            .chain
            .saturating_add(self.lent)
            .saturating_add(self.answers)
    }
}

/// A variable of a machine, and whether its parent may hand it a value.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Declared {
    held: Held,
    seeded: bool,
}

/// A child a machine starts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Child {
    /// Whether it is started with values.
    handed: bool,
    /// The calls the most of which stand while one of those values is read.
    calls: Option<Calls>,
    stands: Stands,
}

/// What a machine of a document can hold on a stack, as the document says it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stands {
    machine: String,
    variables: Vec<Declared>,
    /// The payloads the machine holds, each of which a host hands it whole.
    payloads: Vec<Held>,
    /// The values its handlers make before they put them where they are held.
    made: Vec<Held>,
    /// The lists each nest of `<foreach>`s walks a copy of, the outermost first.
    copied: Vec<Vec<Held>>,
    calls: Vec<Calls>,
    children: Vec<Child>,
}

/// One thing that stands in a sum.
enum Stood<'s> {
    Payload(&'s Held),
    /// Twice: the value converted for the place, and the temporary an optional value
    /// or the case of a union is filled from.
    Made(&'s str, &'s Held),
    Copied(&'s str, &'s Held),
    /// The calls of one expression of the named machine.
    Calls(&'s str, &'s Calls),
    /// The values the named child is started with.
    Seeds(&'s str, Vec<&'s Held>),
    /// The value a variable of the named child starts at, written again once the
    /// values it is handed are known.
    Started(&'s str, &'s Held),
    Frames,
}

impl<'s> Stood<'s> {
    fn bytes(&self) -> u64 {
        match self {
            Self::Payload(held) | Self::Copied(_, held) | Self::Started(_, held) => held.bytes(),
            Self::Made(_, held) => held.bytes().saturating_mul(2),
            Self::Calls(_, calls) => calls.bytes(),
            Self::Seeds(_, seeds) => seeds
                .iter()
                .map(|held| held.bytes())
                .fold(0, u64::saturating_add),
            Self::Frames => FRAMES,
        }
    }

    /// The part as a refusal says it, its bytes first.
    fn text(&self) -> String {
        let bytes = self.bytes();
        match self {
            Self::Payload(held) => format!("{bytes} for {}, which a host hands over", held.named),
            Self::Made(machine, held) => format!(
                "{bytes} for twice {} of '{machine}', which a handler makes and then puts in place",
                held.named
            ),
            Self::Copied(machine, held) => format!(
                "{bytes} for the copy a <foreach> walks of {} of '{machine}', which its body writes",
                held.named
            ),
            Self::Calls(machine, calls) => {
                let mut text = format!("{} that '{machine}' runs", chain_text(&calls.deepest));
                if calls.lent > 0 {
                    text.push_str(&format!(", {} for the copies they are lent", calls.lent));
                }
                if calls.answers > 0 {
                    text.push_str(&format!(", {} for what they answer", calls.answers));
                }
                text
            }
            Self::Seeds(child, seeds) => format!(
                "{bytes} for the values the child '{child}' is started with ({})",
                seeds
                    .iter()
                    .map(|held| held.named.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Started(child, held) => format!(
                "{bytes} for the initial value of {} of the child '{child}'",
                held.named
            ),
            Self::Frames => format!("{bytes} for the frames of the engine and of its host"),
        }
    }

    /// The machine and the places whose growth would lower the part, each with the
    /// bytes it would lower it by.
    fn growable(&self) -> Vec<(Option<&'s str>, &'s Held, u64)> {
        let saved = |held: &Held| held.bytes().saturating_sub(held.grown);
        match self {
            Self::Payload(held) => vec![(None, *held, saved(held))],
            Self::Made(machine, held) => {
                vec![(Some(*machine), *held, saved(held).saturating_mul(2))]
            }
            Self::Copied(machine, held) | Self::Started(machine, held) => {
                vec![(Some(*machine), *held, saved(held))]
            }
            Self::Seeds(child, seeds) => seeds
                .iter()
                .map(|held| (Some(*child), *held, saved(held)))
                .collect(),
            Self::Calls(..) | Self::Frames => Vec::new(),
        }
    }
}

/// The bytes of `parts` together.
fn total(parts: &[Stood<'_>]) -> u64 {
    parts.iter().map(Stood::bytes).fold(0, u64::saturating_add)
}

/// The first of `held` that reserves the most; `None` where nothing is reserved.
fn widest<'h>(held: impl IntoIterator<Item = &'h Held>) -> Option<&'h Held> {
    let mut most: Option<&Held> = None;
    for one in held {
        if one.bytes() > most.map_or(0, Held::bytes) {
            most = Some(one);
        }
    }
    most
}

impl Stands {
    /// What the machine of `model` holds, `payloads` being the events it holds the
    /// payload of. A place grows where the model's deployment says so
    /// ([`SCXMLModel::grown`]).
    pub fn of<'e>(model: &SCXMLModel, payloads: impl IntoIterator<Item = &'e String>) -> Self {
        Reading::of(model).stands(payloads)
    }

    /// What a parent holds of its child `model`, every payload its document has a schema
    /// for among them.
    pub(crate) fn of_child(model: &SCXMLModel) -> Self {
        Self::of(model, model.imported_event_schemas.keys())
    }

    /// Let each place of the machine and of the children it starts, at any depth, grow
    /// that `grows` says does, by the name of the machine that holds it: what a
    /// deployment that places a parent says of its children.
    pub fn let_grow(&mut self, grows: &dyn Fn(&str, &NamedPlace) -> bool) {
        let machine = &self.machine;
        self.variables
            .iter_mut()
            .map(|declared| &mut declared.held)
            .chain(&mut self.payloads)
            .chain(&mut self.made)
            .chain(self.copied.iter_mut().flatten())
            .for_each(|held| held.grows = grows(machine, &held.place));
        for child in &mut self.children {
            child.stands.let_grow(grows);
        }
    }

    /// The most a step of the machine holds beside the payload it is handed.
    fn step(&self) -> Vec<Stood<'_>> {
        let reserved = |nest: &[Held]| nest.iter().map(Held::bytes).fold(0, u64::saturating_add);
        let nest = self
            .copied
            .iter()
            .reduce(|most, one| {
                if reserved(one) > reserved(most) {
                    one
                } else {
                    most
                }
            })
            .into_iter()
            .flatten();
        let calls = self.calls.iter().reduce(|most, one| {
            if one.bytes() > most.bytes() {
                one
            } else {
                most
            }
        });
        let mut most: Vec<Stood<'_>> = widest(&self.made)
            .map(|held| Stood::Made(&self.machine, held))
            .into_iter()
            .chain(nest.map(|held| Stood::Copied(&self.machine, held)))
            .chain(calls.map(|calls| Stood::Calls(&self.machine, calls)))
            .collect();
        for child in &self.children {
            let name = child.stands.machine.as_str();
            if child.handed {
                let seeds = child
                    .stands
                    .variables
                    .iter()
                    .filter(|declared| declared.seeded)
                    .map(|declared| &declared.held)
                    .collect();
                // Beside the slots stands the value read for one of them, or the
                // initial value of a variable written again; the wider is counted.
                let started = child.stands.variables.iter().map(|declared| &declared.held);
                let handed: Vec<Stood<'_>> = std::iter::once(Stood::Seeds(name, seeds))
                    .chain(widest(started).map(|held| Stood::Started(name, held)))
                    .chain(
                        child
                            .calls
                            .as_ref()
                            .map(|calls| Stood::Calls(&self.machine, calls)),
                    )
                    .collect();
                if total(&handed) > total(&most) {
                    most = handed;
                }
            }
            let runs = child.stands.step();
            if total(&runs) > total(&most) {
                most = runs;
            }
        }
        most
    }

    /// Everything that stands at the moment the most does.
    fn sum(&self) -> Vec<Stood<'_>> {
        let mut parts: Vec<Stood<'_>> = widest(&self.payloads)
            .map(Stood::Payload)
            .into_iter()
            .collect();
        parts.extend(self.step());
        parts.push(Stood::Frames);
        parts
    }

    /// What an object of the machine reserves at least, where its host places it: each
    /// variable, and the payload of each event it holds.
    pub fn object(&self) -> u64 {
        self.variables
            .iter()
            .map(|declared| &declared.held)
            .chain(&self.payloads)
            .map(Held::bytes)
            .fold(0, u64::saturating_add)
    }

    /// The refusal of the machine of `model`, whose stands these are, where its sum
    /// passes its budget: each part with its bytes, and what to write to let the place
    /// that lowers the sum most grow. A child that runs on its parent's stack is judged
    /// in its parent's sum, by the budget of the parent, and has none of its own.
    pub fn over_budget(&self, model: &SCXMLModel) -> Option<GenerateError> {
        if model.runs_on_its_parents_stack {
            return None;
        }
        let budget = stack_budget(model);
        let parts = self.sum();
        let bytes = total(&parts);
        if bytes <= budget {
            return None;
        }
        let mut lowers: Option<(Option<&str>, &Held, u64)> = None;
        for one in parts.iter().flat_map(Stood::growable) {
            if one.2 > lowers.map_or(0, |(_, _, saved)| saved) {
                lowers = Some(one);
            }
        }
        // A machine for a microcontroller allocates nothing, so none of its places grows.
        let grown = lowers
            .filter(|_| model.platform_class != Some(crate::platform_class::PlatformClass::Mcu))
            .map(|(machine, held, _)| {
                format!(
                    "Let {} grow (`{}: grown` under the machine '{}' in the deployment), lower a \
                     bound",
                    held.named,
                    held.place,
                    machine.unwrap_or(&self.machine)
                )
            })
            .unwrap_or_else(|| "Lower a bound".to_string());
        Some(GenerateError::CodegenStackSumOverBudget(Box::new(
            StackSumOverBudget {
                holder: format!("machine '{}'", self.machine),
                parts: parts
                    .iter()
                    .filter(|part| part.bytes() > 0)
                    .map(Stood::text)
                    .collect::<Vec<_>>()
                    .join("; "),
                bytes,
                budget,
                repair: format!(
                    "{grown}, or state the stack its threads are given (`platform.stack_budget`)"
                ),
                at: model.source_location.clone(),
            },
        )))
    }
}

/// A document, with what its places are read by.
struct Reading<'m> {
    model: &'m SCXMLModel,
    scope: TypeScope,
    states: Vec<&'m State>,
    variables: Vec<&'m Variable>,
    roots: BTreeMap<&'m str, Place>,
}

impl<'m> Reading<'m> {
    fn of(model: &'m SCXMLModel) -> Self {
        let mut states: Vec<&State> = model.states.values().collect();
        states.sort_by_key(|state| state.document_order);
        let variables: Vec<&Variable> = model
            .variables
            .iter()
            .chain(states.iter().flat_map(|state| state.datamodel.iter()))
            .collect();
        let roots = variables
            .iter()
            .filter_map(|var| Some((var.id.as_str(), variable_place(var)?)))
            .collect();
        Self {
            model,
            scope: statechart_scope(model),
            states,
            variables,
            roots,
        }
    }

    fn stands<'e>(&self, payloads: impl IntoIterator<Item = &'e String>) -> Stands {
        let mut stands = Stands {
            machine: self.model.name.clone(),
            ..Stands::default()
        };
        for var in &self.variables {
            if let Some(held) = self.value_at(&var.id) {
                stands.variables.push(Declared {
                    held,
                    seeded: seed_slot(var).is_some(),
                });
            }
        }
        let lent_on = crate::forge::lent::rows_lent_on(self.model);
        for event in payloads {
            let Some((held, read)) = self.payload(event, lent_on.get(event)) else {
                continue;
            };
            // An invocation of a seam is answered in a value of the handler's that starts it.
            if crate::forge::typed_invoke::is_completion_binding(event)
                && !self.model.imported_seams.is_empty()
            {
                stands.made.push(held.clone());
            }
            stands.payloads.push(held);
            stands.made.push(read);
        }
        // Built from its deployment's values, a machine writes every initial value again.
        if self.model.variables.iter().any(|var| var.from_deployment) {
            let started = stands
                .variables
                .iter()
                .map(|declared| declared.held.clone());
            stands.made.extend(started);
        }
        let mut handlers: Vec<&[Action]> = Vec::new();
        for block in self.model.content_blocks_in_document_order() {
            handlers.push(block.actions());
        }
        for state in &self.states {
            for invoke in &state.invokes {
                match invoke {
                    Invoke::Scxml(info) => handlers.push(&info.finalize_actions),
                    Invoke::Hybrid(info) => handlers.push(&info.finalize_actions),
                    Invoke::MeshRpc(_) | Invoke::Unsupported(_) => {}
                }
                stands.children.extend(self.children_of(invoke));
            }
        }
        for actions in handlers {
            for action in actions {
                action.walk(&mut |action: &Action| stands.made.extend(self.made_by(action)));
            }
            stands.copied.extend(self.copied(actions));
        }
        if !self.model.imported_callees.is_empty() {
            crate::forge::turn_sample::each_expression(self.model, &mut |written| {
                stands.calls.extend(self.calls_of(written));
            });
        }
        stands
    }

    /// What a value of `ty`, whose names are read at `scope`, reserves.
    fn reserved(&self, ty: &ValueType, scope: &[String], inline: bool) -> u64 {
        in_place(
            ty,
            inline,
            scope_at(&self.scope, scope).unwrap_or(&self.scope),
        )
    }

    /// The value the location `path`, a variable or a part of one, holds; `None` for a
    /// location of no variable, and for one whose type states no bound.
    fn value_at(&self, path: &str) -> Option<Held> {
        let path = path.trim();
        let place = resolve(Some(&self.scope), |name| self.roots.get(name), path)?;
        Some(self.held_by_variable(path, &place))
    }

    /// `place`, of or in the variable the location `path` starts at.
    fn held_by_variable(&self, path: &str, place: &Place) -> Held {
        let variable = path.split(['.', '[']).next().unwrap_or(path);
        let whole = self.roots.get(variable).is_some_and(|root| root == place);
        let (id, ty) = (NamedPlace::Variable(variable.to_string()), &place.ty);
        Held {
            named: if whole {
                format!("the variable `{variable}` (`{ty}`)")
            } else {
                format!("a `{ty}` of the variable `{variable}`")
            },
            fixed: self.reserved(ty, &place.scope, true),
            grown: self.reserved(ty, &place.scope, false),
            grows: self.model.grown.variables.contains(variable),
            place: id,
        }
    }

    /// The payload of `event`, and the widest value reading it out of text makes before
    /// it is put in the payload. A byte string the payload lends, or lends on
    /// (`lent_on`, docs/adr/0111, D7), lies in its host's slot.
    fn payload(&self, event: &str, lent_on: Option<&BTreeSet<String>>) -> Option<(Held, Held)> {
        let schema = self.model.imported_event_schemas.get(event)?;
        let place = payload_place(self.model, &schema.name)?;
        let record = record_of(Some(&self.scope), &place)?;
        let lent = |id: &str| {
            schema
                .fields
                .iter()
                .any(|field| field.lent && field.id == id)
                || lent_on.is_some_and(|fields| fields.contains(id))
        };
        let fields: Vec<&(String, ValueType)> =
            record.fields.iter().filter(|(id, _)| !lent(id)).collect();
        let sum = |inline: bool| {
            fields
                .iter()
                .map(|(_, ty)| in_place(ty, inline, &record.scope))
                .fold(0, u64::saturating_add)
        };
        let read = |inline: bool| {
            fields
                .iter()
                .map(|(_, ty)| read_apart(ty, inline, &record.scope, &mut Vec::new()))
                .max()
                .unwrap_or(0)
        };
        let mut largest: Option<(&String, &ValueType, u64)> = None;
        for (id, ty) in &fields {
            let bytes = in_place(ty, true, &record.scope);
            if largest.is_none_or(|(_, _, most)| bytes > most) {
                largest = Some((id, ty, bytes));
            }
        }
        let field = largest
            .map(|(id, ty, _)| format!(" (its largest field `{id}` is `{ty}`)"))
            .unwrap_or_default();
        let held = |named: String, fixed: u64, grown: u64| Held {
            place: NamedPlace::Event(event.to_string()),
            named,
            fixed,
            grown,
            grows: self.model.grown.events.contains(event),
        };
        Some((
            held(
                format!("the payload of `{event}`{field}"),
                sum(true),
                sum(false),
            ),
            held(
                format!("a part of the payload of `{event}`{field}"),
                read(true),
                read(false),
            ),
        ))
    }

    /// The values the statement `action` makes before it puts them in place, one for
    /// each location it writes itself. An append makes one element, and what is taken
    /// out of a collection is made nowhere.
    fn made_by(&self, action: &Action) -> Vec<Held> {
        match action.action_type.as_str() {
            "sce_clear" | "sce_remove" => Vec::new(),
            "sce_append" => {
                let path = action.location.trim();
                resolve(Some(&self.scope), |name| self.roots.get(name), path)
                    .and_then(|list| list.element())
                    .map(|element| self.held_by_variable(path, &element))
                    .into_iter()
                    .collect()
            }
            _ => {
                let mut writes = Writes::default();
                action.writes(&mut writes);
                writes
                    .paths()
                    .iter()
                    .filter_map(|path| self.value_at(path))
                    .collect()
            }
        }
    }

    /// The lists each nest of `<foreach>`s in `actions` walks a copy of, the outermost
    /// first: a list the loop's own body writes ([`walks_a_copy`]).
    fn copied(&self, actions: &[Action]) -> Vec<Vec<Held>> {
        let mut nests = Vec::new();
        for action in actions {
            let within: Vec<Vec<Held>> = action
                .blocks()
                .into_iter()
                .flat_map(|block| self.copied(block))
                .collect();
            let list = action.array.trim();
            let copy = (action.action_type == "foreach" && walks_a_copy(&action.actions, list))
                .then(|| self.value_at(list))
                .flatten();
            match copy {
                None => nests.extend(within),
                Some(copy) if within.is_empty() => nests.push(vec![copy]),
                Some(copy) => nests.extend(within.into_iter().map(|nest| {
                    std::iter::once(copy.clone())
                        .chain(nest)
                        .collect::<Vec<Held>>()
                })),
            }
        }
        nests
    }

    /// The calls of the expression `written`; `None` for one that calls nothing.
    fn calls_of(&self, written: &str) -> Option<Calls> {
        let callee = |name: &str| {
            self.model
                .imported_callees
                .iter()
                .find(|callee| callee.alias == name)
        };
        let sites = call_sites(written, &|name| callee(name).is_some()).ok()?;
        let mut calls: Option<Calls> = None;
        for callee in sites.iter().filter_map(|site| callee(&site.callee)) {
            let lent = self.lent(callee);
            let held = calls.get_or_insert_with(Calls::default);
            held.answers = held.answers.saturating_add(callee.stands.result);
            let deepest = held.deepest.chain.saturating_add(held.lent);
            if callee.stands.chain.saturating_add(lent) > deepest {
                held.deepest = callee.stands.clone();
                held.lent = lent;
            }
        }
        calls
    }

    /// The copies a call of `callee` makes of what it is lent, in the algorithm's own
    /// types: each record, union and list of records. A number, a text and a list of
    /// numbers are read where the machine holds them.
    fn lent(&self, callee: &StaticCallee) -> u64 {
        let reserved = |ty: ValueType| in_place(&ty, true, &self.scope);
        let record = |alias: &String| {
            reserved(ValueType::Record {
                alias: alias.clone(),
            })
        };
        callee
            .value
            .iter()
            .flat_map(|signature| &signature.params)
            .map(|slot| match slot {
                StaticSlot::Record(alias) | StaticSlot::OptionalRecord(alias) => record(alias),
                StaticSlot::Union(union) => reserved(ValueType::Union {
                    alias: union.alias.clone(),
                }),
                // The copy holds the most a list that can be lent holds.
                StaticSlot::RecordList(alias) => {
                    self.most_records(alias).saturating_mul(record(alias))
                }
                StaticSlot::Scalar(_)
                | StaticSlot::Optional(_)
                | StaticSlot::Decimal(_)
                | StaticSlot::OptionalDecimal(_)
                | StaticSlot::ScalarList(_)
                | StaticSlot::TextList(_)
                | StaticSlot::Map(_) => 0,
            })
            .fold(0, u64::saturating_add)
    }

    /// The most records a list of the record `alias` names holds, over the variables.
    fn most_records(&self, alias: &str) -> u64 {
        let identity = |alias: &str| {
            self.scope
                .records
                .get(alias)
                .map(|record| record.identity.as_str())
        };
        let Some(lent) = identity(alias) else {
            return 0;
        };
        self.roots
            .values()
            .filter_map(|place| match &place.ty {
                ValueType::List { elem, max } => match elem.as_ref() {
                    ValueType::Record { alias } if identity(alias) == Some(lent) => {
                        Some(u64::from(max.max))
                    }
                    _ => None,
                },
                _ => None,
            })
            .max()
            .unwrap_or(0)
    }

    /// The children `invoke` may start on this machine's stack, as the parse read them. One
    /// a deployment placed on another partition runs on that partition's.
    fn children_of(&self, invoke: &Invoke) -> Vec<Child> {
        let (arguments, children): (_, Vec<&Stands>) = match invoke {
            Invoke::Scxml(info) => (
                info.arguments(),
                info.common
                    .child_stands
                    .as_deref()
                    .filter(|_| info.remote_mesh_target.is_none())
                    .into_iter()
                    .collect(),
            ),
            Invoke::Hybrid(info) => (
                info.arguments(),
                info.candidates
                    .iter()
                    .filter_map(|candidate| candidate.child_stands.as_deref())
                    .collect(),
            ),
            Invoke::MeshRpc(_) | Invoke::Unsupported(_) => return Vec::new(),
        };
        let calls = arguments
            .iter()
            .filter_map(|argument| self.calls_of(&argument.expr))
            .reduce(|most, one| {
                if one.bytes() > most.bytes() {
                    one
                } else {
                    most
                }
            });
        children
            .into_iter()
            .map(|stands| Child {
                handed: !arguments.is_empty(),
                calls: calls.clone(),
                stands: stands.clone(),
            })
            .collect()
    }
}

/// The widest value reading a `ty` out of text makes before it is put where the value is
/// held: an element of a list, and the record of a union's case, each with what reading
/// it makes in turn. Everything else is read where it is held. `within` is the records and
/// unions the walk is inside.
fn read_apart(ty: &ValueType, inline: bool, env: &dyn TypeEnv, within: &mut Vec<String>) -> u64 {
    match ty {
        ValueType::List { elem, .. } | ValueType::Set { key: elem, .. } => {
            in_place(elem, inline, env).saturating_add(read_apart(elem, inline, env, within))
        }
        ValueType::Map { key, value, .. } => in_place(key, inline, env)
            .saturating_add(in_place(value, inline, env))
            .saturating_add(read_apart(value, inline, env, within)),
        ValueType::Optional { elem } => read_apart(elem, inline, env, within),
        ValueType::Record { alias } => {
            let Ok((fields, inner)) = enter_record(alias, env, within) else {
                return 0;
            };
            let widest = fields
                .iter()
                .map(|(_, field)| read_apart(field, inline, inner, within))
                .max()
                .unwrap_or(0);
            within.pop();
            widest
        }
        ValueType::Union { alias } => {
            let Ok(union) = enter_union(alias, env, within) else {
                return 0;
            };
            let scope: &dyn TypeEnv = &union.scope;
            let widest = union
                .cases
                .iter()
                .filter_map(|case| case.record.clone())
                .map(|alias| {
                    let record = ValueType::Record { alias };
                    in_place(&record, inline, scope)
                        .saturating_add(read_apart(&record, inline, scope, within))
                })
                .max()
                .unwrap_or(0);
            within.pop();
            widest
        }
        ValueType::Scalar(_)
        | ValueType::Decimal(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::JsonObject(_)
        | ValueType::Param { .. }
        | ValueType::Inductive { .. } => 0,
    }
}
