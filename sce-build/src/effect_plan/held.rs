// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a compiled machine at rest is put down as (docs/adr/0252).
//!
//! Between two events a machine's state is its configuration, what each
//! `<history>` recorded and its variables. [`HeldPlan::of`] lays them out in
//! bits, or says which part of the state is no small value ([`NoHeld`]): the
//! one place a document's class is decided, whose sentence the generated
//! machine's documentation repeats.
//!
//! A configuration is one choice for each region, the `<scxml>` element and
//! each child of a `<parallel>`: which of the atomic states and `<parallel>`s
//! that region reaches without passing through a `<parallel>` is active. A
//! choice of `n` cases is a number below `n`, in the fewest bits that hold it,
//! and a number past the last case is read as the last, so no value of the
//! type is a configuration the document does not have.

use super::configured::members;
use super::{arms_or_cancels, Plan, StateHooks};
use crate::document_tables::{DocumentTables, StateKind};
use crate::forge::model::{AlgorithmValueType, SceType};
use crate::forge::static_lowering::{StaticEnumType, StaticField, StaticLowering};
use crate::model::SCXMLModel;

/// The layout of what a machine at rest is put down as, in the order its parts
/// are written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldPlan {
    /// The configuration, and what each `<history>` recorded.
    pub configuration: HeldConfiguration,
    /// The variables, in declaration order.
    pub variables: Vec<HeldVariable>,
    /// What the first entry leaves, for a document whose first entry does no
    /// work: no content, no event, no eventless transition, no end of the run,
    /// and every variable started at a constant.
    pub initial: Option<HeldInitial>,
}

/// How the configuration of a machine is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeldConfiguration {
    /// One path down the tree: the number of the atomic state among these, the
    /// states a run that goes on can rest in.
    Rows {
        /// The states, by `StateId`.
        states: Vec<u16>,
    },
    /// A set of states: a choice for each region, then which of the active
    /// atomic states is the current one, then each `<history>`.
    Regions {
        /// The regions, each before those of a `<parallel>` it reaches.
        regions: Vec<HeldRegion>,
        /// The most atomic states active together, which the current state's
        /// number is one below at most.
        together: usize,
        /// The `<history>` elements, by `HistoryId`.
        histories: Vec<HeldHistory>,
    },
}

/// One region, and the choice it makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldRegion {
    /// The state the region is, `None` for the `<scxml>` element.
    pub state: Option<u16>,
    /// The `<parallel>` the region is of, where that is not active in every
    /// configuration: the choice is read only where it is active.
    pub within: Option<u16>,
    /// The cases, at least one.
    pub cases: Vec<HeldCase>,
}

/// One case of a region's choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldCase {
    /// The state chosen.
    pub state: u16,
    /// The states one of which is active, or recorded, exactly in this case.
    pub known_by: u128,
    /// The states the case makes active: the chosen one and its ancestors in
    /// the region.
    pub active: u128,
}

/// What one `<history>` recorded: whether it did, and the choices of the
/// regions of its parent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldHistory {
    /// Its `HistoryId`.
    pub history: u16,
    /// The states it records of those active.
    pub records: u128,
    /// The regions of its parent; for a shallow `<history>` of a compound
    /// state, the one choice among the parent's children.
    pub regions: Vec<HeldRegion>,
}

/// One variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldVariable {
    /// The `<data id>`.
    pub id: String,
    /// The policy's field.
    pub name: String,
    /// The type of the field.
    pub ty: String,
    /// The name a host reads it by, for a variable the document publishes: the
    /// policy's reader of it.
    pub reader: Option<String>,
    /// The value it starts at, as the policy is built with it.
    pub init: String,
    /// Whether it may be absent, which takes one bit before the value's.
    pub optional: bool,
    /// The value.
    pub value: HeldValue,
}

/// A value of a variable, or the present one of an optional variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeldValue {
    /// One bit.
    Bool,
    /// An integer, in its own bits.
    Integer {
        /// Its type in Rust.
        ty: &'static str,
        /// The bits of the type.
        bits: u32,
    },
    /// A floating-point number, in the bits of its IEEE 754 representation.
    Float {
        /// Its type in Rust.
        ty: &'static str,
        /// The bits of the type.
        bits: u32,
    },
    /// A value of an enum, as the number of its variant.
    Enum {
        /// The machine's type of it.
        ty: String,
        /// Its variants, as the type names them.
        variants: Vec<String>,
    },
}

/// The configuration the first entry leaves, as the numbers it is written by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeldInitial {
    /// The number of the atomic state.
    Rows(usize),
    /// The number of each region's case, and of the current state among the
    /// active atomic ones. No `<history>` has recorded.
    Regions {
        /// One for each region.
        regions: Vec<usize>,
        /// The current state's.
        current: u32,
    },
}

/// Why a compiled machine has no small value at rest.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoHeld {
    /// A state invokes.
    #[error("it invokes, and a child that runs is a machine of its own beside it")]
    Invokes,
    /// Its content arms or cancels a delayed send.
    #[error("it sends with a delay, and a send that waits is part of what it is at rest")]
    DelayedSends,
    /// It is built from values its deployment supplies or its opener gives.
    #[error("it is built from values handed to it, which are not its own to put down")]
    GivenValues,
    /// It keeps the seed its algorithms hash under.
    #[error("it keeps a seed drawn as it is built, which every value it computed is of")]
    Seed,
    /// It holds a view.
    #[error("it holds a view, which is as large as the tables it is of")]
    View,
    /// It holds the storage of its graphs.
    #[error("it holds the working storage of its graphs")]
    Graphs,
    /// Every child of the `<scxml>` element is a `<final>`.
    #[error("its run ends as it starts, so it is never between two events")]
    NeverRests,
    /// It is built only where it lives.
    #[error("it is too large to stand on a stack for the length of one event")]
    PastTheStack,
    /// A variable is no small value.
    #[error("its variable `{id}` is a `{ty}`, and only a bool, a number, an enum or an optional one of these is a small value")]
    Variable {
        /// The `<data id>`.
        id: String,
        /// Its type, as the document writes it.
        ty: String,
    },
}

/// The fewest bits that number `cases` cases: none for one.
pub fn bits_of(cases: usize) -> u32 {
    cases.next_power_of_two().trailing_zeros()
}

impl HeldPlan {
    /// The layout of the machine of `model`, a document of the compiled class
    /// planned as `plan` over `tables` with the null event numbered
    /// `null_event`, whose data model is lowered as `lowering`; or why it has
    /// none. `fits_stack` says whether a frame may hold the machine.
    pub fn of(
        model: &SCXMLModel,
        tables: &DocumentTables,
        plan: &Plan,
        null_event: u16,
        lowering: &StaticLowering,
        fits_stack: bool,
    ) -> Result<Self, NoHeld> {
        let invoking = match plan {
            Plan::Rows(plan) => &plan.invoking,
            Plan::Configured(plan) => &plan.invoking,
        };
        if !invoking.is_empty() {
            return Err(NoHeld::Invokes);
        }
        if model
            .content_blocks()
            .iter()
            .flat_map(|block| block.actions())
            .any(arms_or_cancels)
        {
            return Err(NoHeld::DelayedSends);
        }
        if lowering.deployment.is_some() || lowering.open.is_some() {
            return Err(NoHeld::GivenValues);
        }
        if lowering.seeds_algorithms {
            return Err(NoHeld::Seed);
        }
        if !lowering.views.is_empty() {
            return Err(NoHeld::View);
        }
        if lowering.graph_store.is_some() {
            return Err(NoHeld::Graphs);
        }
        let variables = lowering
            .fields
            .iter()
            .map(|field| HeldVariable::of(field, model, &lowering.enums))
            .collect::<Result<Vec<_>, _>>()?;
        // Asked last: a machine of small values is past the stack only for the
        // depth of its queue, and a variable says more.
        if !fits_stack {
            return Err(NoHeld::PastTheStack);
        }
        let regions = Regions { tables };
        if regions
            .children(None)
            .into_iter()
            .all(|child| regions.ends_the_run(child))
        {
            return Err(NoHeld::NeverRests);
        }
        let configuration = match plan {
            Plan::Rows(plan) => HeldConfiguration::Rows {
                states: plan
                    .states
                    .iter()
                    .map(|state| state.state)
                    .filter(|&state| !regions.ends_the_run(state))
                    .collect(),
            },
            Plan::Configured(plan) => HeldConfiguration::Regions {
                regions: regions.of_the_document(),
                together: plan.capacity,
                histories: plan
                    .histories
                    .iter()
                    .map(|history| HeldHistory {
                        history: history.history,
                        records: history.records,
                        regions: regions.of_a_history(history.parent, history.deep),
                    })
                    .collect(),
            },
        };
        let initial = (entry_does_no_work(model, tables, plan, null_event)
            && starts_at_constants(&variables))
        .then(|| initial(plan, &configuration))
        .flatten();
        Ok(Self {
            configuration,
            variables,
            initial,
        })
    }

    /// The bits of the whole value.
    pub fn bits(&self) -> u32 {
        self.configuration.bits() + self.variables.iter().map(HeldVariable::bits).sum::<u32>()
    }

    /// The bytes the value is packed in.
    pub fn bytes(&self) -> u32 {
        self.bits().div_ceil(8)
    }
}

impl HeldConfiguration {
    /// The bits of the configuration, which the variables follow.
    pub fn bits(&self) -> u32 {
        match self {
            Self::Rows { states } => bits_of(states.len()),
            Self::Regions {
                regions,
                together,
                histories,
            } => {
                let of = |regions: &[HeldRegion]| -> u32 {
                    regions.iter().map(|r| bits_of(r.cases.len())).sum()
                };
                of(regions)
                    + bits_of(*together)
                    + histories
                        .iter()
                        .map(|history| 1 + of(&history.regions))
                        .sum::<u32>()
            }
        }
    }
}

impl HeldRegion {
    /// The number of the case `set` is in: the first one of whose states it
    /// holds, and the last where it holds none, as the printed choice answers.
    pub fn number(&self, set: u128) -> usize {
        self.cases
            .iter()
            .position(|case| case.known_by & set != 0)
            .unwrap_or(self.cases.len() - 1)
    }
}

impl HeldVariable {
    /// How the variable held in `field` is written, or why it is not.
    fn of(
        field: &StaticField,
        model: &SCXMLModel,
        enums: &[StaticEnumType],
    ) -> Result<Self, NoHeld> {
        let written = model
            .variables
            .iter()
            .find(|variable| variable.id == field.id)
            .and_then(|variable| variable.value_type.as_ref());
        let small = written.and_then(|ty| match ty {
            AlgorithmValueType::Optional { elem } => {
                HeldValue::of(elem, field, enums).map(|value| (true, value))
            }
            _ => HeldValue::of(ty, field, enums).map(|value| (false, value)),
        });
        let Some((optional, value)) = small else {
            return Err(NoHeld::Variable {
                id: field.id.clone(),
                ty: written.map_or_else(|| field.ty.clone(), AlgorithmValueType::as_attr),
            });
        };
        Ok(Self {
            id: field.id.clone(),
            name: field.name.clone(),
            ty: field.ty.clone(),
            reader: field.reader.clone().filter(|_| field.published),
            init: field.init.clone(),
            optional,
            value,
        })
    }

    /// The bits of the variable.
    pub fn bits(&self) -> u32 {
        u32::from(self.optional) + self.value.bits()
    }
}

impl HeldValue {
    /// How a value of `ty` is written, `None` where it is no small value.
    fn of(ty: &AlgorithmValueType, field: &StaticField, enums: &[StaticEnumType]) -> Option<Self> {
        let scalar = match ty {
            AlgorithmValueType::Scalar(scalar) => scalar,
            AlgorithmValueType::Text { .. }
            | AlgorithmValueType::Bytes { .. }
            | AlgorithmValueType::Regexp { .. }
            | AlgorithmValueType::Optional { .. }
            | AlgorithmValueType::Record { .. }
            | AlgorithmValueType::Union { .. }
            | AlgorithmValueType::List { .. }
            | AlgorithmValueType::Map { .. }
            | AlgorithmValueType::Set { .. }
            | AlgorithmValueType::Decimal(_)
            | AlgorithmValueType::Param { .. }
            | AlgorithmValueType::Inductive { .. }
            | AlgorithmValueType::JsonObject(_) => return None,
        };
        let integer = |ty, bits| Some(Self::Integer { ty, bits });
        match scalar {
            SceType::Bool => Some(Self::Bool),
            SceType::Uint8 => integer("u8", 8),
            SceType::Uint16 => integer("u16", 16),
            SceType::Uint32 => integer("u32", 32),
            SceType::Uint64 => integer("u64", 64),
            SceType::Int8 => integer("i8", 8),
            SceType::Int16 => integer("i16", 16),
            SceType::Int32 => integer("i32", 32),
            SceType::Int64 => integer("i64", 64),
            SceType::Float32 => Some(Self::Float {
                ty: "f32",
                bits: 32,
            }),
            SceType::Float64 => Some(Self::Float {
                ty: "f64",
                bits: 64,
            }),
            SceType::Enum(_) => enums
                .iter()
                .find(|declared| declared.ty == field.saved_type)
                .filter(|declared| !declared.variants.is_empty())
                .map(|declared| Self::Enum {
                    ty: declared.ty.clone(),
                    variants: declared.variants.iter().map(|v| v.ident.clone()).collect(),
                }),
            SceType::String | SceType::Bytes => None,
        }
    }

    /// The bits of the value.
    pub fn bits(&self) -> u32 {
        match self {
            Self::Bool => 1,
            Self::Integer { bits, .. } | Self::Float { bits, .. } => *bits,
            Self::Enum { variants, .. } => bits_of(variants.len()),
        }
    }
}

fn bit(state: u16) -> u128 {
    1u128 << state
}

/// The regions of a document, read from its tree.
struct Regions<'t> {
    tables: &'t DocumentTables,
}

impl Regions<'_> {
    fn kind(&self, state: u16) -> StateKind {
        self.tables.states[usize::from(state)].kind
    }

    /// The child states of `parent`, of the `<scxml>` element for `None`, in
    /// document order.
    fn children(&self, parent: Option<u16>) -> Vec<u16> {
        (0u16..)
            .zip(&self.tables.states)
            .filter(|(_, row)| row.parent == parent)
            .map(|(state, _)| state)
            .collect()
    }

    /// Whether `state` is a `<final>` child of the `<scxml>` element, which a
    /// run that goes on is not in.
    fn ends_the_run(&self, state: u16) -> bool {
        let row = &self.tables.states[usize::from(state)];
        row.kind == StateKind::Final && row.parent.is_none()
    }

    /// The atomic states of the subtree of `state`, and `state` itself.
    fn known_by(&self, state: u16) -> u128 {
        (state..=self.tables.states[usize::from(state)].last_descendant)
            .filter(|&below| match self.kind(below) {
                StateKind::Atomic | StateKind::Final => true,
                StateKind::Compound | StateKind::Parallel => false,
            })
            .fold(bit(state), |set, below| set | bit(below))
    }

    fn of_the_document(&self) -> Vec<HeldRegion> {
        let mut regions = Vec::new();
        self.gather(None, None, &mut regions);
        regions
    }

    /// The regions whose choices say what a `<history>` of `parent` recorded.
    fn of_a_history(&self, parent: u16, deep: bool) -> Vec<HeldRegion> {
        let mut regions = Vec::new();
        match (self.kind(parent), deep) {
            (StateKind::Parallel, _) => {
                for child in self.children(Some(parent)) {
                    if deep {
                        self.gather(Some(child), None, &mut regions);
                    } else {
                        regions.push(self.fixed(child));
                    }
                }
            }
            (StateKind::Compound, true) => self.gather(Some(parent), None, &mut regions),
            (StateKind::Compound, false) => regions.push(HeldRegion {
                state: Some(parent),
                within: None,
                cases: self
                    .children(Some(parent))
                    .into_iter()
                    .map(|child| HeldCase {
                        state: child,
                        known_by: bit(child),
                        active: bit(child),
                    })
                    .collect(),
            }),
            // A `<history>` is declared in a state with child states.
            (StateKind::Atomic | StateKind::Final, _) => {}
        }
        regions
    }

    /// The one case of a child of a `<parallel>`, for a shallow record of it.
    fn fixed(&self, child: u16) -> HeldRegion {
        HeldRegion {
            state: Some(child),
            within: None,
            cases: vec![HeldCase {
                state: child,
                known_by: bit(child),
                active: bit(child),
            }],
        }
    }

    /// The region `state` is, `within` the `<parallel>` it is of where that is
    /// not always active, and then the regions of each `<parallel>` it reaches.
    fn gather(&self, state: Option<u16>, within: Option<u16>, regions: &mut Vec<HeldRegion>) {
        let mut cases = Vec::new();
        match state {
            Some(state) => self.reach(state, 0, &mut cases),
            None => {
                for child in self.children(None) {
                    if !self.ends_the_run(child) {
                        self.reach(child, 0, &mut cases);
                    }
                }
            }
        }
        let always = within.is_none() && cases.len() == 1;
        let parallels: Vec<u16> = cases
            .iter()
            .map(|case| case.state)
            .filter(|&case| self.kind(case) == StateKind::Parallel)
            .collect();
        regions.push(HeldRegion {
            state,
            within,
            cases,
        });
        for parallel in parallels {
            for child in self.children(Some(parallel)) {
                self.gather(Some(child), (!always).then_some(parallel), regions);
            }
        }
    }

    /// The cases below `state`, reached through the states `above` it.
    fn reach(&self, state: u16, above: u128, cases: &mut Vec<HeldCase>) {
        let active = above | bit(state);
        match self.kind(state) {
            StateKind::Compound => {
                for child in self.children(Some(state)) {
                    self.reach(child, active, cases);
                }
            }
            StateKind::Atomic | StateKind::Final | StateKind::Parallel => cases.push(HeldCase {
                state,
                known_by: self.known_by(state),
                active,
            }),
        }
    }
}

/// Whether the first entry enters its states and does nothing else: it runs no
/// content, raises no event, enables no eventless transition and ends no run.
fn entry_does_no_work(
    model: &SCXMLModel,
    tables: &DocumentTables,
    plan: &Plan,
    null_event: u16,
) -> bool {
    let (entered, finals, invoking, goes_on, settled) = match plan {
        Plan::Rows(plan) => (
            plan.initial.entries.iter().try_fold(0u128, |set, step| {
                // A document of rows has no bound of 128 states, and one
                // past it has no constant.
                (step.state < 128).then(|| set | bit(step.state))
            }),
            &plan.finals,
            &plan.invoking,
            plan.initial.content.is_none() && !plan.initial.ends,
            plan.state(plan.initial.next)
                .is_some_and(|state| state.cells.iter().all(|cell| cell.event != null_event)),
        ),
        Plan::Configured(plan) => (
            Some(plan.initial.enter),
            &plan.finals,
            &plan.invoking,
            plan.initial.owed == 0 && plan.initial.enter & plan.top_finals == 0,
            plan.cells
                .iter()
                .filter(|cell| cell.event == null_event)
                .flat_map(|cell| &cell.asks)
                .all(|ask| plan.initial.enter & bit(ask.state) == 0),
        ),
    };
    let hooks = StateHooks {
        model,
        tables,
        finals,
        invoking,
    };
    goes_on
        && settled
        && entered.is_some_and(|entered| {
            members(entered)
                .all(|state| !hooks.enters(state) && !hooks.initial(state) && !hooks.invokes(state))
        })
}

/// Whether every variable starts at a value a constant holds: a literal, a
/// variant, a variable before it, or one of these present or negated.
fn starts_at_constants(variables: &[HeldVariable]) -> bool {
    variables.iter().all(|variable| {
        syn::parse_str::<syn::Expr>(&variable.init).is_ok_and(|init| is_constant(&init))
    })
}

fn is_constant(init: &syn::Expr) -> bool {
    match init {
        syn::Expr::Lit(_) | syn::Expr::Path(_) => true,
        syn::Expr::Paren(inner) => is_constant(&inner.expr),
        syn::Expr::Group(inner) => is_constant(&inner.expr),
        syn::Expr::Cast(cast) => is_constant(&cast.expr),
        syn::Expr::Unary(unary) => is_constant(&unary.expr),
        syn::Expr::Call(call) => {
            matches!(&*call.func, syn::Expr::Path(path) if path.path.is_ident("Some"))
                && call.args.iter().all(is_constant)
        }
        // An expression that computes is left to the machine's start.
        _ => false,
    }
}

/// The numbers of the configuration the first entry of `plan` leaves, by the
/// choices of `configuration`.
fn initial(plan: &Plan, configuration: &HeldConfiguration) -> Option<HeldInitial> {
    match (plan, configuration) {
        (Plan::Rows(plan), HeldConfiguration::Rows { states }) => states
            .iter()
            .position(|&state| state == plan.initial.next)
            .map(HeldInitial::Rows),
        (Plan::Configured(plan), HeldConfiguration::Regions { regions, .. }) => {
            let entered = plan.initial.enter;
            let atomic = entered & plan.atomic;
            let current = members(atomic & plan.initial.from).next()?;
            Some(HeldInitial::Regions {
                regions: regions
                    .iter()
                    .map(|region| region.number(entered))
                    .collect(),
                current: (atomic & (bit(current) - 1)).count_ones(),
            })
        }
        // The configuration is laid out from the plan it is asked beside.
        (Plan::Rows(_), HeldConfiguration::Regions { .. })
        | (Plan::Configured(_), HeldConfiguration::Rows { .. }) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::static_lowering::{
        lower_rust, DeploymentValues, GraphStore, OpenValues, StaticView,
    };
    use crate::parser::SCXMLParser;

    /// `body` as a document whose data is `data`, parsed and analysed as the
    /// generator receives it.
    fn model_of(data: &str, body: &str) -> SCXMLModel {
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                      version="1.0" datamodel="sce-static">
                 <datamodel>{data}</datamodel>{body}</scxml>"#
        );
        let mut model = SCXMLParser::new()
            .parse_string(&text, "held")
            .expect("parse");
        crate::analyzer::analyze(&mut model, "");
        model
    }

    /// The tables of `model`, its plan and what its machine is put down as, its
    /// data model lowered for Rust and changed by `change`.
    fn planned(
        model: &SCXMLModel,
        change: impl FnOnce(&mut StaticLowering),
        fits_stack: bool,
    ) -> (DocumentTables, Plan, Result<HeldPlan, NoHeld>) {
        let tables = DocumentTables::of(model).expect("tables");
        let events = crate::analyzer::rust_numbered_events(model);
        let selection = tables.selection(model, &events).expect("selection");
        let null_event = u16::try_from(events.len()).expect("events");
        let mut lowered = model.clone();
        let mut lowering = lower_rust(&mut lowered, "Held").expect("lowered");
        change(&mut lowering);
        let plan = Plan::of(&lowered, &tables, &selection, null_event).expect("of the class");
        let held = HeldPlan::of(&lowered, &tables, &plan, null_event, &lowering, fits_stack);
        (tables, plan, held)
    }

    fn held_of(model: &SCXMLModel) -> Result<HeldPlan, NoHeld> {
        planned(model, |_| {}, true).2
    }

    /// A document of two states that answer `go`.
    const TWO: &str = r#"
        <state id="a"><transition event="go" target="b"/></state>
        <state id="b"><transition event="go" target="a"/></state>"#;

    #[test]
    fn a_choice_takes_the_fewest_bits_that_number_its_cases() {
        for (cases, bits) in [(1, 0), (2, 1), (3, 2), (4, 2), (5, 3), (8, 3), (9, 4)] {
            assert_eq!(bits_of(cases), bits, "{cases} cases");
        }
    }

    #[test]
    fn one_path_of_states_is_the_number_of_the_atomic_one_a_run_can_rest_in() {
        // StateIds: work 0, a 1, b 2, c 3, end 4. A run does not rest in `end`.
        let held = held_of(&model_of(
            "",
            r#"<state id="work">
                 <transition event="stop" target="end"/>
                 <state id="a"><transition event="go" target="b"/></state>
                 <state id="b"><transition event="go" target="c"/></state>
                 <state id="c"/>
               </state>
               <final id="end"/>"#,
        ))
        .expect("held");
        assert_eq!(
            held.configuration,
            HeldConfiguration::Rows {
                states: vec![1, 2, 3]
            }
        );
        assert_eq!((held.bits(), held.bytes()), (2, 1));
        assert_eq!(held.initial, Some(HeldInitial::Rows(0)));
    }

    #[test]
    fn each_variable_takes_the_width_of_its_type() {
        let held = held_of(&model_of(
            r#"<data id="flag" sce:type="bool" expr="true" sce:direction="out"/>
               <data id="small" sce:type="int8" expr="-3"/>
               <data id="large" sce:type="uint64" expr="7"/>
               <data id="share" sce:type="float32" expr="0.5"/>
               <data id="maybe" sce:type="optional&lt;uint16&gt;" expr="null"/>"#,
            TWO,
        ))
        .expect("held");
        let widths: Vec<(&str, bool, u32)> = held
            .variables
            .iter()
            .map(|variable| (variable.id.as_str(), variable.optional, variable.bits()))
            .collect();
        assert_eq!(
            widths,
            [
                ("flag", false, 1),
                ("small", false, 8),
                ("large", false, 64),
                ("share", false, 32),
                ("maybe", true, 17),
            ]
        );
        assert_eq!(held.bits(), 1 + 1 + 8 + 64 + 32 + 17);
        assert_eq!(held.bytes(), 16);
        // A value read alone is one the document publishes.
        let readers: Vec<Option<&str>> = held
            .variables
            .iter()
            .map(|variable| variable.reader.as_deref())
            .collect();
        assert_eq!(readers, [Some("flag"), None, None, None, None]);
        assert!(
            held.initial.is_some(),
            "every variable starts at a constant"
        );
    }

    #[test]
    fn two_regions_flags_and_two_counts_are_thirty_bits() {
        let flags: String = (0..9)
            .map(|flag| format!(r#"<data id="flag{flag}" sce:type="bool" expr="false"/>"#))
            .collect();
        let held = held_of(&model_of(
            &format!(
                r#"{flags}<data id="one" sce:type="uint8" expr="0"/>
                   <data id="two" sce:type="uint8" expr="0"/>"#
            ),
            r#"<parallel id="both">
                 <state id="left" initial="l2">
                   <state id="l1"/>
                   <state id="l2"><transition event="go" target="l3"/></state>
                   <state id="l3"><transition event="go" target="l1"/></state>
                 </state>
                 <state id="right">
                   <state id="r1"><transition event="go" target="r2"/></state>
                   <state id="r2"><transition event="go" target="r3"/></state>
                   <state id="r3"><transition event="go" target="r4"/></state>
                   <state id="r4"/>
                 </state>
               </parallel>"#,
        ))
        .expect("held");
        assert_eq!((held.bits(), held.bytes()), (30, 4));
        let HeldConfiguration::Regions {
            regions,
            together,
            histories,
        } = &held.configuration
        else {
            panic!("a document with a <parallel>: {:?}", held.configuration)
        };
        assert_eq!((*together, histories.len()), (2, 0));
        let cases: Vec<usize> = regions.iter().map(|region| region.cases.len()).collect();
        assert_eq!(cases, [1, 3, 4], "the <scxml> element, `left` and `right`");
        assert!(
            regions.iter().all(|region| region.within.is_none()),
            "`both` is always active"
        );
        // `left` starts in the second of its cases.
        let Some(HeldInitial::Regions { regions, .. }) = &held.initial else {
            panic!("a constant first value: {:?}", held.initial)
        };
        assert_eq!(regions, &[0, 1, 0]);
    }

    /// The set of states the numbers `numbers` of `regions` are read as, as the
    /// printed door reads them.
    fn read(regions: &[HeldRegion], numbers: &[usize]) -> u128 {
        regions
            .iter()
            .zip(numbers)
            .fold(0, |set, (region, &number)| {
                let case = region.cases.get(number).or(region.cases.last());
                match (region.within, case) {
                    (Some(within), _) if set & bit(within) == 0 => set,
                    (_, Some(case)) => set | case.active,
                    (_, None) => set,
                }
            })
    }

    /// Every way of numbering `regions`, each number up to the largest its bits
    /// hold, one past the last case among them.
    fn every_number(regions: &[HeldRegion]) -> Vec<Vec<usize>> {
        regions.iter().fold(vec![Vec::new()], |all, region| {
            let most = 1usize << bits_of(region.cases.len());
            all.iter()
                .flat_map(|before| {
                    (0..most).map(move |number| {
                        let mut numbers = before.clone();
                        numbers.push(number);
                        numbers
                    })
                })
                .collect()
        })
    }

    /// StateIds: idle 0, both 1, left 2, l1 3, deep 4, d1 5, x1 6, x2 7, d2 8,
    /// y1 9, y2 10, y3 11, right 12, end 13. `deep` is a <parallel> in a region
    /// of `both`.
    const NESTED: &str = r#"
        <state id="idle"><transition event="go" target="both"/></state>
        <parallel id="both">
          <transition event="stop" target="idle"/>
          <transition event="quit" target="end"/>
          <state id="left">
            <state id="l1"><transition event="dive" target="deep"/></state>
            <parallel id="deep">
              <state id="d1">
                <state id="x1"><transition event="step" target="x2"/></state>
                <state id="x2"/>
              </state>
              <state id="d2">
                <state id="y1"><transition event="step" target="y2"/></state>
                <state id="y2"><transition event="step" target="y3"/></state>
                <state id="y3"/>
              </state>
            </parallel>
          </state>
          <state id="right"/>
        </parallel>
        <final id="end"/>"#;

    #[test]
    fn every_configuration_has_a_number_and_every_number_is_a_configuration() {
        let model = model_of("", NESTED);
        let (tables, _, held) = planned(&model, |_| {}, true);
        let held = held.expect("held");
        let HeldConfiguration::Regions {
            regions, together, ..
        } = &held.configuration
        else {
            panic!("a document with a <parallel>: {:?}", held.configuration)
        };
        assert_eq!(*together, 3, "x, y and `right`");
        let all = every_number(regions);
        let mut read_as: Vec<u128> = all.iter().map(|numbers| read(regions, numbers)).collect();
        for &set in &read_as {
            // Appendix D's legal configuration: one child of the document, of each
            // active compound state one child, and of each active <parallel> all.
            let of = Regions { tables: &tables };
            let active_children = |parent: Option<u16>| {
                let children = of.children(parent);
                let active = children
                    .iter()
                    .filter(|&&child| set & bit(child) != 0)
                    .count();
                (active, children.len())
            };
            assert_eq!(active_children(None).0, 1, "{set:#b}");
            for state in members(set) {
                let (active, children) = active_children(Some(state));
                match of.kind(state) {
                    StateKind::Compound => assert_eq!(active, 1, "{state} in {set:#b}"),
                    StateKind::Parallel => assert_eq!(active, children, "{state} in {set:#b}"),
                    StateKind::Atomic | StateKind::Final => {}
                }
                if let Some(parent) = tables.states[usize::from(state)].parent {
                    assert!(set & bit(parent) != 0, "{state} without its parent");
                }
            }
            assert!(set & bit(13) == 0, "a run does not rest in `end`");
            // Written again it is a number that is read as the same.
            let numbers: Vec<usize> = regions.iter().map(|region| region.number(set)).collect();
            assert_eq!(read(regions, &numbers), set, "{set:#b}");
        }
        read_as.sort_unstable();
        read_as.dedup();
        // `idle`; `both` with `l1`; and `both` with each of the 2 x 3 pairs of
        // `deep`.
        assert_eq!(read_as.len(), 1 + 1 + 6);
    }

    #[test]
    fn a_history_is_the_choices_of_the_regions_it_records() {
        let histories = |kind: &str| {
            // StateIds: idle 0, work 1, one 2, o1 3, o2 4, two 5.
            let held = held_of(&model_of(
                "",
                &format!(
                    r#"<state id="idle"><transition event="go" target="back"/></state>
                       <state id="work">
                         <history id="back" type="{kind}"><transition target="one"/></history>
                         <transition event="stop" target="idle"/>
                         <state id="one">
                           <state id="o1"><transition event="step" target="o2"/></state>
                           <state id="o2"><transition event="step" target="two"/></state>
                         </state>
                         <state id="two"/>
                       </state>"#
                ),
            ))
            .expect("held");
            match held.configuration {
                HeldConfiguration::Regions { histories, .. } => histories,
                HeldConfiguration::Rows { .. } => panic!("a document with a <history>"),
            }
        };
        let states = |region: &HeldRegion| -> Vec<u16> {
            region.cases.iter().map(|case| case.state).collect()
        };
        let shallow = histories("shallow");
        assert_eq!(shallow.len(), 1);
        assert_eq!(states(&shallow[0].regions[0]), [2, 5]);
        let deep = histories("deep");
        assert_eq!(states(&deep[0].regions[0]), [3, 4, 5]);
        // Each record is written as a number that is read as the same record.
        for (history, records) in [
            (&shallow[0], &[bit(2), bit(5)][..]),
            (&deep[0], &[bit(3), bit(4), bit(5)][..]),
        ] {
            for &record in records {
                let numbers: Vec<usize> = history
                    .regions
                    .iter()
                    .map(|region| region.number(record))
                    .collect();
                assert_eq!(
                    read(&history.regions, &numbers) & history.records,
                    record,
                    "{record:#b} of {history:?}"
                );
            }
        }
    }

    #[test]
    fn a_first_entry_that_does_work_leaves_no_constant() {
        let constant = |data: &str, body: &str| {
            held_of(&model_of(data, body))
                .expect("held")
                .initial
                .is_some()
        };
        let flag = r#"<data id="flag" sce:type="bool" expr="false"/>"#;
        assert!(constant(flag, TWO));
        for (what, body) in [
            (
                "an <onentry>",
                r#"<state id="a"><onentry><assign location="flag" expr="true"/></onentry></state>"#,
            ),
            (
                "the content of an <initial>",
                r#"<state id="a">
                     <initial><transition target="b"><assign location="flag" expr="true"/></transition></initial>
                     <state id="b"/>
                   </state>"#,
            ),
            (
                "an eventless transition of the state",
                r#"<state id="a"><transition cond="flag" target="b"/></state><state id="b"/>"#,
            ),
            (
                "an eventless transition of an ancestor",
                r#"<state id="up"><transition cond="flag" target="b"/><state id="a"/></state>
                   <state id="b"/>"#,
            ),
            (
                "an eventless transition of a region",
                r#"<parallel id="p">
                     <state id="a"><state id="a1"><transition cond="flag" target="a2"/></state>
                       <state id="a2"/></state>
                     <state id="b"/>
                   </parallel>"#,
            ),
            (
                "an <onentry> of a region",
                r#"<parallel id="p">
                     <state id="a"/>
                     <state id="b"><onentry><assign location="flag" expr="true"/></onentry></state>
                   </parallel>"#,
            ),
            (
                "a done event",
                r#"<state id="up"><transition event="done.state.up" target="b"/><final id="a"/></state>
                   <state id="b"/>"#,
            ),
        ] {
            assert!(!constant(flag, body), "{what}");
        }
        // Another state's work is not the first entry's.
        assert!(constant(
            flag,
            r#"<state id="a"><transition event="go" target="b"/></state>
               <state id="b"><onentry><assign location="flag" expr="true"/></onentry></state>"#
        ));
    }

    #[test]
    fn a_variable_that_starts_at_a_computed_value_leaves_no_constant() {
        for (written, constant) in [
            ("7", true),
            ("-7i16 as i16", true),
            ("Some((3u8))", true),
            ("None", true),
            ("ItemStatus::Open", true),
            ("v_before", true),
            ("v_before.saturating_add(1)", false),
            ("v_before + 1", false),
            ("compute()", false),
        ] {
            let init = syn::parse_str::<syn::Expr>(written).expect("an expression");
            assert_eq!(is_constant(&init), constant, "{written}");
        }
    }

    #[test]
    fn a_machine_whose_state_at_rest_is_more_says_what() {
        let refused = |data: &str, body: &str| {
            held_of(&model_of(data, body)).expect_err("no small value at rest")
        };
        assert_eq!(
            refused(
                "",
                r#"<state id="a">
                     <invoke type="scxml" id="job"><content>
                       <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                              datamodel="null"><state id="work"/></scxml>
                     </content></invoke>
                   </state>"#
            ),
            NoHeld::Invokes
        );
        assert_eq!(
            refused(
                "",
                r#"<state id="a"><transition event="go">
                     <send event="late" delay="1s"/></transition></state>"#
            ),
            NoHeld::DelayedSends
        );
        let text = refused(r#"<data id="label" sce:type="string[8]" expr="''"/>"#, TWO);
        assert_eq!(
            text,
            NoHeld::Variable {
                id: "label".to_string(),
                ty: "string[8]".to_string(),
            }
        );
        assert_eq!(
            text.to_string(),
            "its variable `label` is a `string[8]`, and only a bool, a number, an enum or an \
             optional one of these is a small value"
        );
        assert_eq!(refused("", r#"<final id="end"/>"#), NoHeld::NeverRests);
        assert!(matches!(
            refused(r#"<data id="items" sce:type="list&lt;uint8&gt;[4]"/>"#, TWO),
            NoHeld::Variable { .. }
        ));
    }

    #[test]
    fn a_machine_built_from_what_it_is_handed_says_so() {
        let model = model_of("", TWO);
        let refused = |change: fn(&mut StaticLowering)| {
            planned(&model, change, true)
                .2
                .expect_err("no small value at rest")
        };
        assert_eq!(
            refused(|lowering| {
                lowering.deployment = Some(DeploymentValues {
                    depth: 1,
                    path_bound: 0,
                    values: Vec::new(),
                });
            }),
            NoHeld::GivenValues
        );
        assert_eq!(
            refused(|lowering| {
                lowering.open = Some(OpenValues {
                    depth: 1,
                    path_bound: 0,
                    values: Vec::new(),
                });
            }),
            NoHeld::GivenValues
        );
        assert_eq!(
            refused(|lowering| lowering.seeds_algorithms = true),
            NoHeld::Seed
        );
        assert_eq!(
            refused(|lowering| {
                lowering.views = vec![StaticView {
                    id: String::new(),
                    field: String::new(),
                    circuit_field: String::new(),
                    circuit_type: String::new(),
                    rebuild: String::new(),
                    publish: None,
                    rows: String::new(),
                    total: String::new(),
                    row: String::new(),
                    row_lent: false,
                    tables: Vec::new(),
                    viewer: None,
                    page: None,
                }];
            }),
            NoHeld::View
        );
        assert_eq!(
            refused(|lowering| {
                lowering.graph_store = Some(GraphStore {
                    field: String::new(),
                    ty: String::new(),
                });
            }),
            NoHeld::Graphs
        );
        assert_eq!(planned(&model, |_| {}, false).2, Err(NoHeld::PastTheStack));
    }
}
