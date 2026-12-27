// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The behaviour of each test component a suite reaches, as the definitions
//! of the behaviour module (docs/SCE_TEST_PROFILE.md §9.2 E4 to E13, §9.5),
//! and the module parameters it reads.
//!
//! - **E4.** Each component is a component type: its ports, each of its port
//!   type; its timers, each with its default duration; its variables, each
//!   with its initial value. A variable that is a module parameter is no
//!   variable of the type: it is the suite's `modulepar` of the same name,
//!   which every expression reads in its place.
//! - **E5.** Its statechart is one function that `runs on` the type, named
//!   `f_<component>`. A component that invokes a PTC applies the connects
//!   and maps of the configuration it runs in as it creates one (P9), so its
//!   behaviour depends on the configuration, and it has one function for each
//!   configuration that holds it, `f_<component>_in_<configuration>`. Where a
//!   map of a PTC of that configuration hands the system adapter parameters
//!   (docs/adr/0247, D12), the function has the configuration's system
//!   component type as its `system` (-1 §21.1.1 g), and so has every function
//!   of the configuration that creates a PTC, since each is started from
//!   another or called by the test case (-1 §6.3.2.7).
//! - **E6, E7.** Each atomic state that is no top-level `<final>` is a label.
//!   After the label come the checks of the eventless transitions of the
//!   state and its ancestors, in the order of P3, each a `goto` when taken;
//!   then the start of the invocations of the state and its ancestors that
//!   are pending, outermost first, as the engine starts them; then an `alt`
//!   whose alternatives are the branches of the state and of each ancestor,
//!   in the order of P3.
//! - **E8.** A branch's block is what taking it does, in the order the engine
//!   does it ([`super::macrostep`]): each exited state's onexit and the kill
//!   of its PTCs, the transition's content, each entered state's onentry and
//!   a default entry's initial content; then a `goto` to the atomic state the
//!   machine is left in, or, where that is a top-level `<final>`, the exit of
//!   it and a `return` (E12).
//! - **E9, E10, E13.** A send is `p.send(t)`, a timer's start `T.start(d)` with
//!   `d` the exact decimal of its seconds, its stop `T.stop`, a verdict
//!   `setverdict(v, reason)`, a log `log(…)`.
//! - **E11.** A PTC is held in a reference local to the function, `v_<id>`,
//!   `null` while it is not created. Its creation is pending exactly while
//!   the reference is `null` and the invoking state is active: entering the
//!   state sets nothing, the start at a label creates it alive, applies each
//!   connect and map of the configuration that names it, and starts its
//!   function; leaving the state kills it and sets the reference to `null`.
//!
//! Every view carries the construct it was translated from and the rule that
//! translated it ([`Source`]), so the correspondence witness of §9.4 is a
//! serialization of these views. Every name written is held to the name
//! contract ([`super::names`]); an expression is written by
//! [`super::expression`].

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::expression::{self, octetstring, Reading};
use super::macrostep::{Content, Machine, Step, Taken};
use super::names::{written, Declared, Namespace, Origin, Row, Scope};
use super::reach::{Reach, Reached, ReachedComponent};
use super::types::{type_expr, Site, TypeExpr};
use crate::forge::error::{ForgeError, Located};
use crate::forge::expr::{ExprKind, TypedExpr};
use crate::forge::model::{
    ForgeDocument, ForgeKind, SceType, TestConfigurationModel, TestMap, TestMapValue,
    TestSuiteModel,
};
use crate::forge::type_ctx::{StaticEnum, StaticEnumSpelling, StaticScope};
use crate::forge::types::InferredType;
use crate::forge::value_type::{TypeOf, TypeScope, ValueType};
use crate::model::{Action, AuthoredPositions, BlockRole, NestedBlock, State, Transition};
use crate::test_component::{TemplateUse, TestInvocation, TestStatement, Verdict};

/// The prefix of the event a done branch names (docs/SCE_TEST_PROFILE.md
/// §4.2).
const DONE_INVOKE_PREFIX: &str = "done.invoke.";

/// Where a definition or a statement of the behaviour module comes from: the
/// rule of §9.2 that wrote it, the document and the node of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Source {
    /// The rule of docs/SCE_TEST_PROFILE.md §9.2, `E4` to `E15`.
    pub rule: &'static str,
    /// The document, by the label its refusals carry: its path.
    pub document: String,
    /// The node: an element by its kind and id, and a child by its position
    /// from 1, as `state 'requesting' / transition 1 / send 2`.
    pub node: String,
    /// The row the node is written on, where the model keeps one.
    pub line: Option<u32>,
    /// The file of that row, by its path, where it is not the document: an
    /// `<xi:include>` of the document brought the node.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

impl Source {
    /// The node `node` of the document labelled `document`, written on
    /// `row`, that `rule` translates.
    pub(super) fn new(rule: &'static str, document: &str, node: String, row: Option<&Row>) -> Self {
        Self {
            rule,
            document: document.to_string(),
            node,
            line: row.map(|row| row.line),
            file: row.and_then(|row| row.file.clone()),
        }
    }

    /// The construct the rule translated: this source without its rule.
    pub fn construct(&self) -> Construct {
        Construct {
            document: self.document.clone(),
            node: self.node.clone(),
            line: self.line,
            file: self.file.clone(),
        }
    }
}

/// A construct of a document, named as a [`Source`] names it: the document,
/// the node, and the row of the node with the file it is in. A state is the
/// node `state 'id'`, or `final 'id'` where it is a `<final>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Construct {
    pub document: String,
    pub node: String,
    pub line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// A module parameter of the behaviour module, as
/// `modulepar T name := value;` (-1 §8.2.1): one the suite declares (§11.8),
/// with its default where it has one, or the one of a feature of the suite's
/// feature model (E15), which has none. The value of one with no default is
/// the caller's.
#[derive(Debug, Clone, Serialize)]
pub struct ModuleParameterView {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: TypeExpr,
    /// The default, as a literal of the type, where it has one.
    pub value: Option<String>,
    /// What the value is, the suite's words to the person who gives it, where
    /// it has some.
    pub description: Option<String>,
    pub source: Source,
}

/// A component type (E4).
#[derive(Debug, Clone, Serialize)]
pub struct ComponentTypeView {
    pub name: String,
    pub ports: Vec<PortView>,
    pub timers: Vec<TimerView>,
    pub variables: Vec<VariableView>,
    pub source: Source,
}

/// A port of a component type, of its port type.
#[derive(Debug, Clone, Serialize)]
pub struct PortView {
    pub name: String,
    pub port_type: String,
    pub source: Source,
}

/// A timer of a component type, with its default duration in seconds.
#[derive(Debug, Clone, Serialize)]
pub struct TimerView {
    pub name: String,
    pub duration: Option<String>,
    pub source: Source,
}

/// A variable of a component type, with its initial value.
#[derive(Debug, Clone, Serialize)]
pub struct VariableView {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: TypeExpr,
    pub init: String,
    pub source: Source,
}

/// A component's behaviour (E5): a function that `runs on` its type.
#[derive(Debug, Clone, Serialize)]
pub struct FunctionView {
    pub name: String,
    /// The component type it runs on.
    pub component: String,
    /// The configuration it is written for, where the behaviour depends on
    /// it.
    pub configuration: Option<String>,
    /// The system component type it names, where a map of a PTC of that
    /// configuration hands the system adapter parameters.
    pub system: Option<String>,
    pub locals: Vec<LocalView>,
    pub body: Vec<Statement>,
    pub source: Source,
}

/// A variable local to a function: a reference to a PTC, `null` until it is
/// created, or the message a receive branch stores, unbound until it does.
#[derive(Debug, Clone, Serialize)]
pub struct LocalView {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: TypeExpr,
    /// Whether it starts at `null`: a reference to a PTC does.
    pub starts_null: bool,
    pub source: Source,
}

/// An alternative, and the message it stores, where it stores one: the
/// variable, the record, and the row of the branch.
struct Alternative {
    branch: Branch,
    stored: Option<(String, String, Option<Row>)>,
}

/// A template as a send or a receive names it, with the variables bound to
/// its formal parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TemplateCall {
    pub name: String,
    pub args: Vec<String>,
}

/// A `connect` or a `map` of a configuration, applied as a PTC is created:
/// `when`, where it is written, is a reference to a PTC that must be created
/// for the operation to have two ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConnectionView {
    pub operation: &'static str,
    pub left: String,
    pub left_port: String,
    pub right: String,
    pub right_port: String,
    pub when: Option<String>,
    /// What a `map` hands the system adapter (docs/adr/0247, D12): an actual
    /// parameter for each the type of its system port declares, in the order
    /// that type declares them. A `connect` hands none.
    pub params: Vec<ActualParameterView>,
}

/// One actual parameter of a `map`, `name := value` (-1 §5.4.2): the formal
/// parameter's name, and a literal of its type or the name of a module
/// parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActualParameterView {
    pub name: String,
    pub value: String,
}

/// One statement of a function's body.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Statement {
    Label {
        name: String,
        source: Source,
    },
    Goto {
        label: String,
        source: Source,
    },
    Return {
        source: Source,
    },
    Send {
        port: String,
        template: TemplateCall,
        source: Source,
    },
    StartTimer {
        timer: String,
        duration: Option<String>,
        source: Source,
    },
    StopTimer {
        timer: String,
        source: Source,
    },
    Setverdict {
        verdict: &'static str,
        reason: Option<String>,
        source: Source,
    },
    Log {
        items: Vec<String>,
        source: Source,
    },
    Assign {
        location: String,
        value: String,
        source: Source,
    },
    If {
        condition: String,
        then: Vec<Statement>,
        otherwise: Vec<Statement>,
        source: Source,
    },
    /// The start of a pending invocation: created alive while its reference
    /// is `null`, connected and mapped, then started.
    Create {
        reference: String,
        component_type: String,
        ptc: String,
        connections: Vec<ConnectionView>,
        function: String,
        source: Source,
    },
    /// The kill of a PTC as its invoking state is exited, where it was
    /// created.
    Kill {
        reference: String,
        source: Source,
    },
    Alt {
        branches: Vec<Branch>,
        source: Source,
    },
}

impl Statement {
    /// The construct the statement was translated from, and its rule.
    pub fn source(&self) -> &Source {
        match self {
            Statement::Label { source, .. }
            | Statement::Goto { source, .. }
            | Statement::Return { source }
            | Statement::Send { source, .. }
            | Statement::StartTimer { source, .. }
            | Statement::StopTimer { source, .. }
            | Statement::Setverdict { source, .. }
            | Statement::Log { source, .. }
            | Statement::Assign { source, .. }
            | Statement::If { source, .. }
            | Statement::Create { source, .. }
            | Statement::Kill { source, .. }
            | Statement::Alt { source, .. } => source,
        }
    }
}

/// One alternative of an `alt` (E7, E8).
#[derive(Debug, Clone, Serialize)]
pub struct Branch {
    pub guard: Option<String>,
    pub event: BranchEvent,
    pub block: Vec<Statement>,
    /// The states taking the branch from its atomic state exits, in the
    /// order the block exits them: the exit set the core computed.
    pub exited: Vec<Construct>,
    /// The states it enters, in the order the block enters them: the entry
    /// set the core computed.
    pub entered: Vec<Construct>,
    pub source: Source,
}

/// What taking a transition from an atomic state writes: the statements of
/// its block, and the states it exits and enters, each in the order the
/// block does so.
struct Block {
    statements: Vec<Statement>,
    exited: Vec<Construct>,
    entered: Vec<Construct>,
}

/// What an alternative waits for (P2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum BranchEvent {
    Receive {
        port: String,
        template: Option<TemplateCall>,
        redirect: Option<String>,
    },
    Timeout {
        timer: String,
    },
    Done {
        reference: String,
    },
}

/// The behaviour of a suite: every component type and function, in the order
/// of their names.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Behaviour {
    pub component_types: Vec<ComponentTypeView>,
    pub functions: Vec<FunctionView>,
}

/// docs/SCE_TEST_PROFILE.md §9.2 E10: the argument of `T.start` a start's
/// `durationexpr` is, its fraction in TTCN-3's integers
/// ([`crate::test_component::duration::ttcn3`]), which reads each module
/// parameter by its name.
fn duration_expression(written: &str, site: &Site) -> Result<String, Located<ForgeError>> {
    use crate::test_component::duration;
    duration::parse(written)
        .map(|term| duration::ttcn3(&duration::ratio(&term)))
        .map_err(|why| site.refuse(format!("'{written}' is no expression of a duration: {why}")))
}

/// A duration in microseconds as the exact decimal of its seconds, as TTCN-3
/// writes a `float` (`2.0`, `0.5`, `0.000001`): never rounded, since every
/// duration of the profile is a whole number of microseconds (§4.7).
pub(super) fn seconds(us: u64) -> String {
    let mut fraction = format!("{:06}", us % 1_000_000);
    while fraction.len() > 1 && fraction.ends_with('0') {
        fraction.pop();
    }
    format!("{}.{fraction}", us / 1_000_000)
}

/// The value `text`, a literal of §11.4, as TTCN-3 writes a value of `ty`.
fn literal(ty: &ValueType, text: &str) -> Option<String> {
    match ty {
        TypeOf::Scalar(SceType::Bool) => match text.trim() {
            "true" => Some("true".to_string()),
            "false" => Some("false".to_string()),
            _ => None,
        },
        TypeOf::Scalar(SceType::Enum(_)) => Some(text.trim().to_string()),
        TypeOf::Scalar(scalar) if scalar.int_bit_width().is_some() => {
            crate::forge::test_profile::decimal_integer(text).map(|n| n.to_string())
        }
        TypeOf::Text { .. } | TypeOf::Regexp { .. } => {
            Some(crate::filters::ttcn3_charstring(text.to_string()))
        }
        TypeOf::Bytes { .. } => Some(format!("'{}'O", text.trim().to_ascii_uppercase())),
        TypeOf::Scalar(_)
        | TypeOf::Optional { .. }
        | TypeOf::Record { .. }
        | TypeOf::Union { .. }
        | TypeOf::List { .. }
        | TypeOf::Map { .. }
        | TypeOf::Set { .. }
        | TypeOf::Decimal(_)
        | TypeOf::Param { .. }
        | TypeOf::JsonObject(_)
        | TypeOf::Inductive { .. } => None,
    }
}

/// Each module parameter `suite` declares, read in `scope`, every name
/// entered in `names`; `at` is the suite, and `positions` its text.
pub(super) fn module_parameters(
    suite: &TestSuiteModel,
    scope: &TypeScope,
    at: &Origin,
    positions: &AuthoredPositions,
    names: &mut Namespace,
) -> Result<Vec<ModuleParameterView>, Located<ForgeError>> {
    let mut views = Vec::new();
    for parameter in &suite.module_parameters {
        let origin = at.at(parameter.source_line);
        names.definition(
            &parameter.id,
            Declared::read("the module parameter", origin.clone()),
        )?;
        let site = Site {
            origin: origin.clone(),
            subject: format!(
                "test-suite '{}': the module parameter '{}'",
                suite.name, parameter.id
            ),
        };
        let ty = type_expr(&parameter.parameter_type, scope, &site)?;
        let value = parameter
            .value
            .as_ref()
            .map(|value| {
                literal(&parameter.parameter_type, value)
                    .ok_or_else(|| site.refuse(format!("'{value}' is no literal of its type")))
            })
            .transpose()?;
        let row = site.row(positions, parameter.source_line, parameter.source_col)?;
        views.push(ModuleParameterView {
            name: parameter.id.clone(),
            ty,
            value,
            description: parameter.description.clone(),
            source: Source::new(
                "E15",
                &at.label,
                format!("sce:module-parameter '{}'", parameter.id),
                row.as_ref(),
            ),
        });
    }
    Ok(views)
}

/// A configuration the suite reaches, its components resolved.
pub(super) struct Configuration<'r> {
    pub(super) name: String,
    /// The document it is read from.
    pub(super) document: &'r Reached,
    pub(super) model: &'r TestConfigurationModel,
    pub(super) mtc: &'r ReachedComponent,
    /// Each PTC by its id, with its component.
    ptcs: Vec<(String, &'r ReachedComponent)>,
    /// Each map in document order, with what it hands the system adapter.
    maps: Vec<(&'r TestMap, Vec<ActualParameterView>)>,
}

impl<'r> Configuration<'r> {
    /// Whether the component `component` takes part in this configuration.
    fn holds(&self, component: &ReachedComponent) -> bool {
        self.mtc.identity == component.identity
            || self
                .ptcs
                .iter()
                .any(|(_, c)| c.identity == component.identity)
    }

    /// The name `component` is known by here: `mtc`, or its PTC's id. A
    /// component that invokes a PTC is in a configuration once (§11.6: each
    /// PTC is created by exactly one invocation).
    fn name_of(&self, component: &ReachedComponent) -> String {
        if self.mtc.identity == component.identity {
            return TestConfigurationModel::MTC.to_string();
        }
        self.ptcs
            .iter()
            .find(|(_, c)| c.identity == component.identity)
            .map(|(id, _)| id.clone())
            .unwrap_or_default()
    }

    fn ptc(&self, id: &str) -> Option<&'r ReachedComponent> {
        self.ptcs.iter().find(|(p, _)| p == id).map(|(_, c)| *c)
    }

    /// Each map of a port of `component`, in document order, as the
    /// behaviour that applies it, which names the component `reference`,
    /// writes it (E11, E14).
    pub(super) fn maps_of(&self, component: &str, reference: &str) -> Vec<ConnectionView> {
        self.maps
            .iter()
            .filter(|(map, _)| map.component == component)
            .map(|(map, params)| ConnectionView {
                operation: "map",
                left: reference.to_string(),
                left_port: map.port.clone(),
                right: "system".to_string(),
                right_port: map.system_port.clone(),
                when: None,
                params: params.clone(),
            })
            .collect()
    }

    /// Whether a map of a port of a PTC hands the system adapter parameters.
    fn hands_params_for_a_ptc(&self) -> bool {
        self.maps
            .iter()
            .any(|(map, params)| map.component != TestConfigurationModel::MTC && !params.is_empty())
    }
}

/// What `map`, of the configuration `model` read from `document`, hands the
/// system adapter (docs/adr/0247, D12): each parameter the type of its system
/// port declares, in the order that type declares them, given a module
/// parameter by its name or a literal as TTCN-3 writes one of its type. A map
/// that gives none maps a port whose type declares none (§11.6).
fn handed(
    document: &Reached,
    model: &TestConfigurationModel,
    map: &TestMap,
    reach: &Reach,
) -> Result<Vec<ActualParameterView>, Located<ForgeError>> {
    if map.params.is_empty() {
        return Ok(Vec::new());
    }
    let site = Site {
        origin: document.origin().at(map.source_line),
        subject: format!(
            "test-configuration '{}': the <sce:map> of the port '{}' of '{}'",
            model.name, map.port, map.component
        ),
    };
    let port_type = model
        .system_ports
        .iter()
        .find(|port| port.id == map.system_port)
        .and_then(|port| {
            document
                .parsed
                .imports
                .iter()
                .find(|i| i.alias == port.port_type && i.kind == ForgeKind::TestPortType)
        })
        .and_then(|import| reach.imported(&document.dir, import))
        .and_then(|reached| match &reached.parsed.document {
            ForgeDocument::TestPortType(port_type) => Some(port_type),
            _ => None,
        })
        .ok_or_else(|| {
            site.refuse(format!(
                "'{}' names no system port of a port type the suite reaches",
                map.system_port
            ))
        })?;
    let mut params = Vec::new();
    for formal in &port_type.map_parameters {
        let given = map
            .params
            .iter()
            .find(|param| param.name == formal.id)
            .ok_or_else(|| site.refuse(format!("it gives no '{}'", formal.id)))?;
        let value = match &given.given {
            TestMapValue::ModuleParameter(id) => id.clone(),
            TestMapValue::Value(value) => literal(&formal.parameter_type, value)
                .ok_or_else(|| site.refuse(format!("'{value}' is no literal of its type")))?,
        };
        params.push(ActualParameterView {
            name: formal.id.clone(),
            value,
        });
    }
    Ok(params)
}

/// Every configuration the suite reaches, in the order of their names.
pub(super) fn configurations(reach: &Reach) -> Result<Vec<Configuration<'_>>, Located<ForgeError>> {
    let mut configurations = Vec::new();
    for document in reach.sorted() {
        let ForgeDocument::TestConfiguration(model) = &document.parsed.document else {
            continue;
        };
        let component = |alias: &str| {
            document
                .parsed
                .imports
                .iter()
                .find(|i| i.alias == alias && i.kind == ForgeKind::TestComponent)
                .and_then(|import| reach.component(&document.dir, import))
                .ok_or_else(|| unread(document, alias))
        };
        let mtc = component(&model.mtc)?;
        let mut ptcs = Vec::new();
        for ptc in &model.ptcs {
            ptcs.push((ptc.id.clone(), component(&ptc.component)?));
        }
        let mut maps = Vec::new();
        for map in &model.maps {
            maps.push((map, handed(document, model, map, reach)?));
        }
        configurations.push(Configuration {
            name: document.name.clone(),
            document,
            model,
            mtc,
            ptcs,
            maps,
        });
    }
    Ok(configurations)
}

fn unread(document: &Reached, alias: &str) -> Located<ForgeError> {
    Site {
        origin: document.origin(),
        subject: format!(
            "{} '{}'",
            document.parsed.document.kind(),
            document.parsed.document.name()
        ),
    }
    .refuse(format!("'{alias}' names no document the suite reaches"))
}

/// The behaviour of every component the suite reaches, every name it writes
/// entered in `names`.
pub(super) fn behaviour(
    reach: &Reach,
    names: &mut Namespace,
) -> Result<Behaviour, Located<ForgeError>> {
    let configurations = configurations(reach)?;
    let mut behaviour = Behaviour::default();
    let mut writers = Vec::new();
    for component in reach.components() {
        let writer = Writer::new(reach, component)?;
        let mut scope = Scope::default();
        behaviour
            .component_types
            .push(writer.component_type(names, &mut scope)?);
        writers.push((writer, scope));
    }
    for (writer, scope) in &writers {
        let holding: Vec<&Configuration<'_>> = configurations
            .iter()
            .filter(|c| c.holds(writer.component))
            .collect();
        if writer.invocations().is_empty() {
            behaviour
                .functions
                .push(writer.function(names, scope, None)?);
            continue;
        }
        for configuration in holding {
            behaviour
                .functions
                .push(writer.function(names, scope, Some(configuration))?);
        }
    }
    behaviour.functions.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(behaviour)
}

/// The name of the function `component` runs in `configuration`.
pub(super) fn function_name(
    component: &ReachedComponent,
    configuration: &Configuration<'_>,
) -> String {
    let invokes = component
        .model
        .test_component
        .as_ref()
        .is_some_and(|p| !p.invocations.is_empty());
    if invokes {
        format!("f_{}_in_{}", component.name, configuration.name)
    } else {
        format!("f_{}", component.name)
    }
}

/// The message a receive branch stores: the variable, and the schema
/// `_event.data` is typed by.
struct Message {
    variable: String,
    record: String,
    schema: Option<String>,
    read: Cell<bool>,
}

/// What one component's behaviour is written with.
struct Writer<'r> {
    reach: &'r Reach,
    component: &'r ReachedComponent,
    machine: Machine<'r>,
    scope: StaticScope,
    enums: Vec<StaticEnum>,
    /// Every variable and module parameter, by id: what an expression reads.
    readable: BTreeSet<String>,
    /// The variables of the component type, each with its type.
    variables: BTreeMap<String, ValueType>,
    received: BTreeMap<String, String>,
}

impl<'r> Writer<'r> {
    fn new(reach: &'r Reach, component: &'r ReachedComponent) -> Result<Self, Located<ForgeError>> {
        let model = &component.model;
        let site = Site {
            origin: component.origin(None),
            subject: format!("test-component '{}'", model.name),
        };
        let machine = Machine::of(model).map_err(|why| site.refuse(why))?;
        let scope = StaticScope::of(model)
            .ok_or_else(|| site.refuse("it declares no sce-static data model"))?;
        let enums = StaticEnum::from_imports(&model.imported_enums, |alias, _| {
            StaticEnumSpelling::unlowered(alias)
        });
        let parameters: BTreeSet<&str> = model
            .test_component
            .iter()
            .flat_map(|p| p.module_parameters.iter().map(String::as_str))
            .collect();
        let mut readable = BTreeSet::new();
        let mut variables = BTreeMap::new();
        for variable in &scope.variables {
            readable.insert(variable.id.clone());
            if parameters.contains(variable.id.as_str()) {
                continue;
            }
            let site = Site {
                origin: component.origin(component.row(&variable.source_location)?.as_ref()),
                subject: format!(
                    "test-component '{}': the variable '{}'",
                    model.name, variable.id
                ),
            };
            let ty = variable
                .value_type
                .clone()
                .ok_or_else(|| site.refuse("it declares no type"))?
                .bounded()
                .map_err(|why| site.refuse(why.rule()))?;
            let scalar = match &ty {
                TypeOf::Scalar(scalar) => !scalar.is_float(),
                TypeOf::Text { .. } | TypeOf::Regexp { .. } | TypeOf::Bytes { .. } => true,
                TypeOf::Optional { .. }
                | TypeOf::Record { .. }
                | TypeOf::Union { .. }
                | TypeOf::List { .. }
                | TypeOf::Map { .. }
                | TypeOf::Set { .. }
                | TypeOf::Decimal(_)
                | TypeOf::Param { .. }
                | TypeOf::JsonObject(_)
                | TypeOf::Inductive { .. } => false,
            };
            if !scalar {
                return Err(site.refuse(format!(
                    "it is of {ty}: a component variable the export writes is a number, a bool, \
                     a variant of an enum, a text or a byte string"
                )));
            }
            variables.insert(variable.id.clone(), ty);
        }
        Ok(Self {
            reach,
            component,
            machine,
            scope,
            enums,
            readable,
            variables,
            received: model.received_events(),
        })
    }

    fn invocations(&self) -> &[TestInvocation] {
        self.component
            .model
            .test_component
            .as_ref()
            .map_or(&[], |p| p.invocations.as_slice())
    }

    fn source(&self, rule: &'static str, node: String, row: Option<&Row>) -> Source {
        Source::new(rule, &self.component.label, node, row)
    }

    fn site(&self, node: &str, row: Option<&Row>) -> Site {
        Site {
            origin: self.component.origin(row),
            subject: format!("test-component '{}': {node}", self.component.model.name),
        }
    }

    /// The name of the document the component imports as `alias`, of `kind`.
    fn imported(&self, alias: &str, kind: ForgeKind) -> Option<String> {
        let import = self
            .component
            .model
            .forge_imports
            .iter()
            .find(|i| i.alias == alias && i.kind == kind)?;
        self.reach
            .imported(&self.component.dir, import)
            .map(|document| document.name.clone())
    }

    fn template_call(
        &self,
        used: &TemplateUse,
        site: &Site,
    ) -> Result<TemplateCall, Located<ForgeError>> {
        let alias = used
            .template
            .as_deref()
            .ok_or_else(|| site.refuse("it names no template"))?;
        let name = self
            .imported(alias, ForgeKind::TestTemplate)
            .ok_or_else(|| site.refuse(format!("'{alias}' names no template the suite reaches")))?;
        for arg in &used.args {
            if !self.readable.contains(arg) {
                return Err(site.refuse(format!("'{arg}' is no variable of the component")));
            }
        }
        Ok(TemplateCall {
            name,
            args: used.args.clone(),
        })
    }

    /// The component type (E4), each name of it entered in `scope`.
    fn component_type(
        &self,
        names: &mut Namespace,
        scope: &mut Scope,
    ) -> Result<ComponentTypeView, Located<ForgeError>> {
        let component = self.component;
        let model = &component.model;
        names.definition(
            &component.name,
            Declared::read("the component type", component.origin(None)),
        )?;
        let profile = model.test_component.clone().unwrap_or_default();
        let mut ports = Vec::new();
        for port in &profile.ports {
            let row = self.component.row(&port.source_location)?;
            let row = row.as_ref();
            names.local(
                &[],
                scope,
                &port.id,
                Declared::read("the port", component.origin(row)),
            )?;
            let node = format!("sce:test-port '{}'", port.id);
            let port_type = self
                .imported(&port.port_type, ForgeKind::TestPortType)
                .ok_or_else(|| {
                    self.site(&node, row).refuse(format!(
                        "'{}' names no port type the suite reaches",
                        port.port_type
                    ))
                })?;
            ports.push(PortView {
                name: port.id.clone(),
                port_type,
                source: self.source("E4", node, row),
            });
        }
        let mut timers = Vec::new();
        for timer in &profile.timers {
            let row = self.component.row(&timer.source_location)?;
            let row = row.as_ref();
            names.local(
                &[],
                scope,
                &timer.id,
                Declared::read("the timer", component.origin(row)),
            )?;
            let node = format!("sce:test-timer '{}'", timer.id);
            let duration = timer
                .duration
                .as_deref()
                .map(|d| self.duration(d, &self.site(&node, row)))
                .transpose()?;
            timers.push(TimerView {
                name: timer.id.clone(),
                duration,
                source: self.source("E4", node, row),
            });
        }
        let mut variables = Vec::new();
        for variable in &self.scope.variables {
            let Some(ty) = self.variables.get(&variable.id) else {
                continue;
            };
            let row = self.component.row(&variable.source_location)?;
            let row = row.as_ref();
            names.local(
                &[],
                scope,
                &variable.id,
                Declared::read("the variable", component.origin(row)),
            )?;
            let node = format!("data '{}'", variable.id);
            let site = self.site(&node, row);
            let init = self.value_for(ty, &variable.expr, None, &site)?;
            variables.push(VariableView {
                name: variable.id.clone(),
                ty: type_expr(ty, &model.imported_type_scope, &site)?,
                init,
                source: self.source("E4", node, row),
            });
        }
        Ok(ComponentTypeView {
            name: component.name.clone(),
            ports,
            timers,
            variables,
            source: self.source("E4", "scxml".to_string(), None),
        })
    }

    fn duration(&self, written_duration: &str, site: &Site) -> Result<String, Located<ForgeError>> {
        crate::forge::test_profile::duration_us(written_duration)
            .map(seconds)
            .map_err(|_| {
                site.refuse(format!(
                    "'{written_duration}' is no whole number of microseconds"
                ))
            })
    }

    /// `text` typed against the component's scope, the received message's
    /// fields in it where `message` is one, and written as TTCN-3.
    fn expression(
        &self,
        text: &str,
        message: Option<&Message>,
        site: &Site,
    ) -> Result<(TypedExpr, String), Located<ForgeError>> {
        let paths = self.scope.paths(message.and_then(|m| m.schema.as_deref()));
        let ctx = self.scope.ctx(&paths, &self.enums);
        let typed = crate::forge::expr::resolve(text, &ctx).map_err(|refusal| {
            site.refuse(format!(
                "`{text}` has no TTCN-3 form the export writes: {}",
                refusal.error
            ))
        })?;
        let reading = Reading {
            names: &self.readable,
            enums: &self.component.model.imported_enums,
            message: message.map(|m| m.variable.as_str()),
        };
        let printed = expression::print(&typed, &reading)
            .map_err(|why| site.refuse(format!("`{text}` has no TTCN-3 form: {why}")))?;
        if let (Some(message), true) = (message, printed.reads_message) {
            message.read.set(true);
        }
        Ok((typed, printed.text))
    }

    /// `text` as a `<log>` writes it: the marker of the strongest mark it reads
    /// in its place where it reads a field a schema marks (`sce:sensitivity`),
    /// as every lane of the machine writes it (docs/adr/0109, Open question 9;
    /// [`crate::forge::sensitivity`]), and the expression itself otherwise.
    fn logged(
        &self,
        text: &str,
        message: Option<&Message>,
        site: &Site,
    ) -> Result<String, Located<ForgeError>> {
        let paths = self.scope.paths(message.and_then(|m| m.schema.as_deref()));
        let ctx = self.scope.ctx(&paths, &self.enums);
        let marks = crate::forge::sensitivity::Marks::of_statechart(&self.component.model);
        let marker = crate::forge::sensitivity::logged_marker(text, &ctx, &marks);
        Ok(self
            .expression(marker.as_deref().unwrap_or(text), message, site)?
            .1)
    }

    /// `text` as the value a place of type `place` takes. A text or a byte
    /// string is taken from a literal alone, whose bound the data model has
    /// held already: from anything else, `sce-static` fails an assignment
    /// past the place's bound, and TTCN-3 bounds neither. An integer is taken
    /// from a value of a type the place holds every value of, for the same
    /// reason.
    fn value_for(
        &self,
        place: &ValueType,
        text: &str,
        message: Option<&Message>,
        site: &Site,
    ) -> Result<String, Located<ForgeError>> {
        let (typed, value) = self.expression(text, message, site)?;
        match place {
            TypeOf::Text { .. } | TypeOf::Regexp { .. }
                if !matches!(typed.kind, ExprKind::StringLit { .. }) =>
            {
                Err(site.refuse(format!(
                    "`{text}` is a text whose length the place may not hold, which sce-static \
                     fails at run time and a TTCN-3 universal charstring does not bound"
                )))
            }
            TypeOf::Bytes { .. } => match &typed.kind {
                ExprKind::BytesLit { bytes } => Ok(octetstring(bytes)),
                ExprKind::StringLit { value } => Ok(octetstring(value.as_bytes())),
                _ => Err(site.refuse(format!(
                    "`{text}` is a byte string whose length the place may not hold, which \
                     sce-static fails at run time and a TTCN-3 octetstring does not bound"
                ))),
            },
            TypeOf::Scalar(scalar) => {
                if let (Some((low, high)), InferredType::Int { signed, bits }) =
                    (scalar.int_value_range(), typed.ty)
                {
                    let (from, to) = if signed {
                        let half = 1i128 << (bits - 1);
                        (-half, half - 1)
                    } else {
                        (0, (1i128 << bits) - 1)
                    };
                    if from < low || to > high {
                        return Err(site.refuse(format!(
                            "`{text}` may be a number {} does not hold, which sce-static fails \
                             at run time and TTCN-3 refuses as an error",
                            scalar.as_attr()
                        )));
                    }
                }
                Ok(value)
            }
            TypeOf::Text { .. }
            | TypeOf::Regexp { .. }
            | TypeOf::Optional { .. }
            | TypeOf::Record { .. }
            | TypeOf::Union { .. }
            | TypeOf::List { .. }
            | TypeOf::Map { .. }
            | TypeOf::Set { .. }
            | TypeOf::Decimal(_)
            | TypeOf::Param { .. }
            | TypeOf::JsonObject(_)
            | TypeOf::Inductive { .. } => Ok(value),
        }
    }

    /// The statements of `actions`, the executable content at `node`.
    fn actions(
        &self,
        actions: &[Action],
        message: Option<&Message>,
        node: &str,
        row: Option<&Row>,
    ) -> Result<Vec<Statement>, Located<ForgeError>> {
        let mut statements = Vec::new();
        for (position, action) in actions.iter().enumerate() {
            let node = format!("{node} / {} {}", action.action_type, position + 1);
            let site = self.site(&node, row);
            if let Some(statement) = &action.test_statement {
                statements.push(self.test_statement(statement, message, &node, row, &site)?);
                continue;
            }
            match action.action_type.as_str() {
                "assign" => {
                    let place = self.variables.get(&action.location).ok_or_else(|| {
                        site.refuse(format!(
                            "'{}' is no variable of the component the export writes",
                            action.location
                        ))
                    })?;
                    statements.push(Statement::Assign {
                        location: action.location.clone(),
                        value: self.value_for(place, &action.expr, message, &site)?,
                        source: self.source("E8", node, row),
                    });
                }
                "log" => {
                    let mut items = Vec::new();
                    let value = if action.expr.trim().is_empty() {
                        None
                    } else {
                        Some(self.logged(&action.expr, message, &site)?)
                    };
                    match (&value, action.label.is_empty()) {
                        (Some(_), false) => items.push(crate::filters::ttcn3_charstring(format!(
                            "{}: ",
                            action.label
                        ))),
                        (None, _) => {
                            items.push(crate::filters::ttcn3_charstring(action.label.clone()))
                        }
                        (Some(_), true) => {}
                    }
                    items.extend(value);
                    statements.push(Statement::Log {
                        items,
                        source: self.source("E13", node, row),
                    });
                }
                "send" => {
                    let used = action
                        .test_template
                        .as_ref()
                        .ok_or_else(|| site.refuse("a send names a template of the profile"))?;
                    statements.push(Statement::Send {
                        port: action.target.clone(),
                        template: self.template_call(used, &site)?,
                        source: self.source("E9", node, row),
                    });
                }
                "if" => statements.push(self.conditional(action, message, &node, row)?),
                other => {
                    return Err(
                        site.refuse(format!("<{other}> has no TTCN-3 form the export writes"))
                    )
                }
            }
        }
        Ok(statements)
    }

    /// An `<if>`, its `<elseif>`s as `if`s nested in the `else` before them.
    /// The blocks are read through [`Action::nested_blocks`], the one
    /// definition of what lies inside an action.
    fn conditional(
        &self,
        action: &Action,
        message: Option<&Message>,
        node: &str,
        row: Option<&Row>,
    ) -> Result<Statement, Located<ForgeError>> {
        let site = self.site(node, row);
        let blocks = action.nested_blocks();
        let mut then: &[Action] = &[];
        let mut elseifs: Vec<&NestedBlock<'_>> = Vec::new();
        let mut otherwise: &[Action] = &[];
        for block in &blocks {
            match block.role {
                BlockRole::Then => then = block.actions,
                BlockRole::ElseIf => elseifs.push(block),
                BlockRole::Else => otherwise = block.actions,
                BlockRole::Body if block.actions.is_empty() => {}
                BlockRole::Body => return Err(site.refuse("an <if> holds no loop body")),
            }
        }
        let mut otherwise = self.actions(otherwise, message, &format!("{node} / else"), row)?;
        for (position, branch) in elseifs.iter().enumerate().rev() {
            let branch_node = format!("{node} / elseif {}", position + 1);
            let cond = branch
                .cond
                .ok_or_else(|| site.refuse("an <elseif> holds its condition"))?;
            otherwise = vec![Statement::If {
                condition: self.expression(cond, message, &site)?.1,
                then: self.actions(branch.actions, message, &branch_node, row)?,
                otherwise,
                source: self.source("E8", branch_node, row),
            }];
        }
        Ok(Statement::If {
            condition: self.expression(&action.cond, message, &site)?.1,
            then: self.actions(then, message, node, row)?,
            otherwise,
            source: self.source("E8", node.to_string(), row),
        })
    }

    fn test_statement(
        &self,
        statement: &TestStatement,
        message: Option<&Message>,
        node: &str,
        row: Option<&Row>,
        site: &Site,
    ) -> Result<Statement, Located<ForgeError>> {
        Ok(match statement {
            TestStatement::Setverdict { verdict, reason } => Statement::Setverdict {
                verdict: match verdict {
                    Verdict::Pass => "pass",
                    Verdict::Inconclusive => "inconc",
                    Verdict::Fail => "fail",
                    Verdict::None => "none",
                },
                reason: reason
                    .as_deref()
                    .map(|reason| self.expression(reason, message, site).map(|(_, text)| text))
                    .transpose()?,
                source: self.source("E13", node.to_string(), row),
            },
            TestStatement::StartTimer {
                timer,
                duration,
                durationexpr,
            } => Statement::StartTimer {
                timer: timer.clone(),
                duration: match durationexpr {
                    Some(written) => Some(duration_expression(written, site)?),
                    None => duration
                        .as_deref()
                        .map(|d| self.duration(d, site))
                        .transpose()?,
                },
                source: self.source("E10", node.to_string(), row),
            },
            TestStatement::StopTimer { timer } => Statement::StopTimer {
                timer: timer.clone(),
                source: self.source("E10", node.to_string(), row),
            },
            // The lowering writes it for a generated machine, after the
            // export has read the document: TTCN-3's `replace` raises it
            // itself (P13).
            TestStatement::DynamicError { .. } => {
                return Err(site.refuse(
                    "a dynamic error is no statement a document writes: the lowering \
                     writes it for a <sce:replace> past the end of its value",
                ))
            }
        })
    }

    fn state(&self, id: &str) -> Option<&'r State> {
        self.component.model.states.get(id)
    }

    /// The node of the state `id`: the element by its kind and id,
    /// `final 'id'` for a `<final>` and `state 'id'` for every other state.
    fn state_node(&self, id: &str) -> String {
        if self.state(id).is_some_and(|state| state.is_final) {
            format!("final '{id}'")
        } else {
            format!("state '{id}'")
        }
    }

    /// The state `id` as a construct of the component.
    fn state_construct(&self, id: &str) -> Result<Construct, Located<ForgeError>> {
        let row = match self.state(id) {
            Some(state) => self.component.row(&state.source_location)?,
            None => None,
        };
        Ok(Construct {
            document: self.component.label.clone(),
            node: self.state_node(id),
            line: row.as_ref().map(|row| row.line),
            file: row.and_then(|row| row.file),
        })
    }

    /// `leaf` and each of its ancestors, innermost first.
    fn chain(&self, leaf: &str) -> Vec<&'r State> {
        let mut chain: Vec<&'r State> =
            crate::transition_function::configuration(&self.component.model, leaf)
                .iter()
                .filter_map(|id| self.state(id))
                .collect();
        chain.reverse();
        chain
    }

    /// The message a receive branch of `transition` stores, when its content
    /// may read one.
    fn message(&self, transition: &Transition) -> Option<Message> {
        let branch = transition.test_branch.as_ref()?;
        branch.receive.as_ref()?;
        let template = branch.template.template.as_ref()?;
        let record_alias = self.component.model.received_records.get(template)?;
        // The record a template is of: an event schema's, or a codec's record
        // view (docs/adr/0102, section 1.1), named by the codec's unit name.
        let record = self
            .imported(record_alias, ForgeKind::EventSchema)
            .or_else(|| self.imported(record_alias, ForgeKind::Codec))?;
        let schema = self
            .component
            .model
            .imported_event_schemas
            .get(transition.payload_event(&self.received))
            .map(|schema| schema.name.clone());
        Some(Message {
            variable: format!("v_{record}"),
            record,
            schema,
            read: Cell::new(false),
        })
    }

    /// The statements of `steps`, the transition the content of which reads
    /// `message` where one is.
    fn steps(
        &self,
        steps: &[Step],
        message: Option<&Message>,
    ) -> Result<Vec<Statement>, Located<ForgeError>> {
        let mut statements = Vec::new();
        for step in steps {
            match step {
                Step::Exit(id) => {
                    let Some(state) = self.state(id) else {
                        continue;
                    };
                    let row = self.component.row(&state.source_location)?;
                    let row = row.as_ref();
                    for (position, block) in state.on_exit_blocks.iter().enumerate() {
                        let node = format!("{} / onexit {}", self.state_node(id), position + 1);
                        statements.extend(self.actions(block, None, &node, row)?);
                    }
                    for invocation in self.invocations().iter().filter(|i| &i.state == id) {
                        let ptc = invocation.id.clone().unwrap_or_default();
                        let row = self.component.row(&invocation.source_location)?;
                        statements.push(Statement::Kill {
                            reference: format!("v_{ptc}"),
                            source: self.source("E11", format!("invoke '{ptc}'"), row.as_ref()),
                        });
                    }
                }
                Step::Content(Content::Written { state, index }) => {
                    let Some(transition) =
                        self.state(state).and_then(|s| s.transitions.get(*index))
                    else {
                        continue;
                    };
                    let node = format!("{} / transition {}", self.state_node(state), index + 1);
                    let row = self.component.row(&transition.source_location)?;
                    let row = row.as_ref();
                    statements.extend(self.actions(&transition.actions, message, &node, row)?);
                }
                Step::Content(Content::Initial(id)) => {
                    if let Some(state) = self.state(id) {
                        let node = format!("{} / initial", self.state_node(id));
                        let row = self.component.row(&state.source_location)?;
                        let row = row.as_ref();
                        statements.extend(self.actions(
                            &state.initial_transition_actions,
                            None,
                            &node,
                            row,
                        )?);
                    }
                }
                Step::Content(Content::Document) => {}
                Step::Enter { state: id, default } => {
                    let Some(state) = self.state(id) else {
                        continue;
                    };
                    let row = self.component.row(&state.source_location)?;
                    let row = row.as_ref();
                    for (position, block) in state.on_entry_blocks.iter().enumerate() {
                        let node = format!("{} / onentry {}", self.state_node(id), position + 1);
                        statements.extend(self.actions(block, None, &node, row)?);
                    }
                    if *default {
                        let node = format!("{} / initial", self.state_node(id));
                        statements.extend(self.actions(
                            &state.initial_transition_actions,
                            None,
                            &node,
                            row,
                        )?);
                    }
                }
            }
        }
        Ok(statements)
    }

    /// The statements that end a macrostep that left the machine in
    /// `taken.leaf`: a `goto` its label, or, for a top-level `<final>`, its
    /// exit and a `return` (E12).
    fn ending(
        &self,
        taken: &Taken,
        node: &str,
        row: Option<&Row>,
    ) -> Result<Vec<Statement>, Located<ForgeError>> {
        if self.machine.is_top_level_final(&taken.leaf) {
            let mut statements = self.steps(&self.machine.halt(&taken.leaf), None)?;
            let row = match self.state(&taken.leaf) {
                Some(state) => self.component.row(&state.source_location)?,
                None => None,
            };
            let row = row.as_ref();
            statements.push(Statement::Return {
                source: self.source("E12", self.state_node(&taken.leaf), row),
            });
            return Ok(statements);
        }
        Ok(vec![Statement::Goto {
            label: taken.leaf.clone(),
            source: self.source("E8", node.to_string(), row),
        }])
    }

    /// What taking the `index`-th transition of `state` from `leaf` does:
    /// the block, and the states it exits and enters on the way, as the
    /// core computed them. The exits of a halt that follows the entry of a
    /// top-level `<final>` are E12's, and are not among them.
    fn take(
        &self,
        leaf: &str,
        state: &State,
        index: usize,
        message: Option<&Message>,
    ) -> Result<Block, Located<ForgeError>> {
        let node = format!("{} / transition {}", self.state_node(&state.id), index + 1);
        let row = self
            .component
            .row(&state.transitions[index].source_location)?;
        let row = row.as_ref();
        let taken = self.machine.take(leaf, &state.id, index).ok_or_else(|| {
            self.site(&node, row)
                .refuse("it is no transition of the tables")
        })?;
        let mut statements = self.steps(&taken.steps, message)?;
        statements.extend(self.ending(&taken, &node, row)?);
        let mut exited = Vec::new();
        let mut entered = Vec::new();
        for step in &taken.steps {
            match step {
                Step::Exit(id) => exited.push(self.state_construct(id)?),
                Step::Enter { state: id, .. } => entered.push(self.state_construct(id)?),
                Step::Content(_) => {}
            }
        }
        Ok(Block {
            statements,
            exited,
            entered,
        })
    }

    /// The function the component runs in `configuration`, or in every
    /// configuration when it invokes no PTC (E5), every name of it entered in
    /// `names` with the component type's `component_scope` outside it.
    fn function(
        &self,
        names: &mut Namespace,
        component_scope: &Scope,
        configuration: Option<&Configuration<'_>>,
    ) -> Result<FunctionView, Located<ForgeError>> {
        let component = self.component;
        let model = &component.model;
        let name = match configuration {
            Some(configuration) => format!("f_{}_in_{}", component.name, configuration.name),
            None => format!("f_{}", component.name),
        };
        names.definition(
            &name,
            Declared::made("the function", component.origin(None)),
        )?;
        let mut scope = Scope::default();
        let mut locals = Vec::new();
        for invocation in self.invocations() {
            let row = self.component.row(&invocation.source_location)?;
            let row = row.as_ref();
            let ptc = invocation.id.clone().unwrap_or_default();
            written(&ptc, &Declared::read("the PTC", component.origin(row)))?;
            let reference = format!("v_{ptc}");
            names.local(
                &[component_scope],
                &mut scope,
                &reference,
                Declared::made("the reference to the PTC", component.origin(row)),
            )?;
            let site = self.site(&format!("invoke '{ptc}'"), row);
            let ptc_component = configuration
                .and_then(|c| c.ptc(&ptc))
                .ok_or_else(|| site.refuse("no configuration of the suite declares the PTC"))?;
            locals.push(LocalView {
                name: reference,
                ty: TypeExpr::Ref {
                    name: ptc_component.name.clone(),
                },
                starts_null: true,
                source: self.source("E11", format!("invoke '{ptc}'"), row),
            });
        }

        let mut body = Vec::new();
        let start = self.machine.start();
        body.extend(self.steps(&start.steps, None)?);
        body.extend(self.ending(&start, "scxml", None)?);
        let mut messages: BTreeMap<String, (String, Option<Row>)> = BTreeMap::new();
        let mut labels = Vec::new();
        let mut leaves: Vec<&State> = model
            .states
            .values()
            .filter(|s| s.children.is_empty() && !s.is_parallel)
            .filter(|s| !self.machine.is_top_level_final(&s.id))
            .collect();
        leaves.sort_by_key(|s| s.document_order);
        for leaf in leaves {
            let row = self.component.row(&leaf.source_location)?;
            let row = row.as_ref();
            labels.push((leaf.id.clone(), row.cloned()));
            body.push(Statement::Label {
                name: leaf.id.clone(),
                source: self.source("E6", self.state_node(&leaf.id), row),
            });
            let chain = self.chain(&leaf.id);
            let mut ended = false;
            'eventless: for state in &chain {
                for (index, transition) in state.transitions.iter().enumerate() {
                    if !transition.event.is_empty() || transition.test_branch.is_some() {
                        continue;
                    }
                    let block = self.take(&leaf.id, state, index, None)?.statements;
                    let node = format!("{} / transition {}", self.state_node(&state.id), index + 1);
                    let own = self.component.row(&transition.source_location)?;
                    let own = own.as_ref();
                    if transition.cond.trim().is_empty() {
                        body.extend(block);
                        ended = true;
                        break 'eventless;
                    }
                    let site = self.site(&node, own);
                    body.push(Statement::If {
                        condition: self.expression(&transition.cond, None, &site)?.1,
                        then: block,
                        otherwise: Vec::new(),
                        source: self.source("E6", node, own),
                    });
                }
            }
            if ended {
                continue;
            }
            for state in chain.iter().rev() {
                for invocation in self.invocations().iter().filter(|i| i.state == state.id) {
                    body.push(self.create(invocation, configuration)?);
                }
            }
            let mut branches = Vec::new();
            for state in &chain {
                for (index, transition) in state.transitions.iter().enumerate() {
                    if let Some(alternative) = self.branch(&leaf.id, state, index, transition)? {
                        if let Some((variable, record, row)) = alternative.stored {
                            messages.insert(variable, (record, row));
                        }
                        branches.push(alternative.branch);
                    }
                }
            }
            body.push(Statement::Alt {
                branches,
                source: self.source("E7", self.state_node(&leaf.id), row),
            });
        }
        for (variable, (record, row)) in &messages {
            names.local(
                &[component_scope],
                &mut scope,
                variable,
                Declared::made(
                    "the variable a received message is stored in",
                    component.origin(row.as_ref()),
                ),
            )?;
            locals.push(LocalView {
                name: variable.clone(),
                ty: TypeExpr::Ref {
                    name: record.clone(),
                },
                starts_null: false,
                source: self.source("E8", format!("received {record}"), row.as_ref()),
            });
        }
        for (label, row) in &labels {
            names.local(
                &[component_scope],
                &mut scope,
                label,
                Declared::read("the state", component.origin(row.as_ref())),
            )?;
        }
        Ok(FunctionView {
            name,
            component: component.name.clone(),
            configuration: configuration.map(|c| c.name.clone()),
            system: configuration
                .filter(|c| c.hands_params_for_a_ptc())
                .map(|c| c.name.clone()),
            locals,
            body,
            source: self.source("E5", "scxml".to_string(), None),
        })
    }

    /// The alternative the `index`-th transition of `state` is from `leaf`,
    /// when it is a branch, with the message it stores, if it stores one.
    fn branch(
        &self,
        leaf: &str,
        state: &State,
        index: usize,
        transition: &Transition,
    ) -> Result<Option<Alternative>, Located<ForgeError>> {
        let node = format!("{} / transition {}", self.state_node(&state.id), index + 1);
        let row = self.component.row(&transition.source_location)?;
        let row = row.as_ref();
        let site = self.site(&node, row);
        let profile_branch = transition.test_branch.as_ref();
        let done = transition.event.strip_prefix(DONE_INVOKE_PREFIX);
        if profile_branch.is_none() && done.is_none() {
            return Ok(None);
        }
        let message = self.message(transition);
        let taken = self.take(leaf, state, index, message.as_ref())?;
        let guard = if transition.cond.trim().is_empty() {
            None
        } else {
            Some(self.expression(&transition.cond, None, &site)?.1)
        };
        let event = match (profile_branch, done) {
            (Some(branch), _) if branch.receive.is_some() => BranchEvent::Receive {
                port: branch.receive.clone().unwrap_or_default(),
                template: if branch.template.template.is_some() {
                    Some(self.template_call(&branch.template, &site)?)
                } else {
                    None
                },
                redirect: value_redirect(
                    message
                        .as_ref()
                        .filter(|m| m.read.get())
                        .map(|m| m.variable.as_str()),
                    &branch.redirects(),
                ),
            },
            (Some(branch), _) => BranchEvent::Timeout {
                timer: branch.timeout.clone().unwrap_or_default(),
            },
            (None, Some(ptc)) => BranchEvent::Done {
                reference: format!("v_{ptc}"),
            },
            (None, None) => return Ok(None),
        };
        let stored = message
            .filter(|m| m.read.get())
            .map(|m| (m.variable, m.record, row.cloned()));
        Ok(Some(Alternative {
            branch: Branch {
                guard,
                event,
                block: taken.statements,
                exited: taken.exited,
                entered: taken.entered,
                source: self.source("E8", node, row),
            },
            stored,
        }))
    }

    /// The start of `invocation` (E11): created alive, joined by every
    /// connect and map of `configuration` that names it, then started.
    fn create(
        &self,
        invocation: &TestInvocation,
        configuration: Option<&Configuration<'_>>,
    ) -> Result<Statement, Located<ForgeError>> {
        let ptc = invocation.id.clone().unwrap_or_default();
        let row = self.component.row(&invocation.source_location)?;
        let row = row.as_ref();
        let node = format!("invoke '{ptc}'");
        let site = self.site(&node, row);
        let configuration = configuration
            .ok_or_else(|| site.refuse("no configuration of the suite declares the PTC"))?;
        let created = configuration
            .ptc(&ptc)
            .ok_or_else(|| site.refuse("the configuration declares no such PTC"))?;
        let me = configuration.name_of(self.component);
        let siblings: BTreeSet<String> = self
            .invocations()
            .iter()
            .filter_map(|i| i.id.clone())
            .collect();
        let reference = format!("v_{ptc}");
        // The other end of a connect, as the creator names it: the MTC, the
        // creator itself, the PTC, or another PTC the creator creates, which
        // must be created for the connect to have two ends; a PTC the
        // creator holds no reference to is named by none of these
        // (-1 §21.3.1: a reference outside its scope of creation is passed
        // to the component that uses it).
        let end = |component: &str| -> Result<(String, Option<String>), Located<ForgeError>> {
            if component == ptc {
                Ok((reference.clone(), None))
            } else if component == TestConfigurationModel::MTC {
                Ok(("mtc".to_string(), None))
            } else if component == me {
                Ok(("self".to_string(), None))
            } else if siblings.contains(component) {
                let other = format!("v_{component}");
                Ok((other.clone(), Some(other)))
            } else {
                Err(site.refuse(format!(
                    "the configuration '{}' connects it to '{component}', which its creator \
                     holds no reference to: the export applies a PTC's connects as its creator \
                     creates it, naming the other end by `mtc`, `self` or a PTC the creator \
                     creates",
                    configuration.name
                )))
            }
        };
        let mut connections = Vec::new();
        for connect in &configuration.model.connects {
            let [first, second] = connect.endpoints.as_slice() else {
                continue;
            };
            let (named, other) = if first.component == ptc {
                (first, second)
            } else if second.component == ptc {
                (second, first)
            } else {
                continue;
            };
            let (other_ref, when) = end(&other.component)?;
            connections.push(ConnectionView {
                operation: "connect",
                left: other_ref,
                left_port: other.port.clone(),
                right: reference.clone(),
                right_port: named.port.clone(),
                when,
                params: Vec::new(),
            });
        }
        connections.extend(configuration.maps_of(&ptc, &reference));
        Ok(Statement::Create {
            reference,
            component_type: created.name.clone(),
            ptc,
            connections,
            // The PTC's own behaviour, in the same configuration.
            function: function_name(created, configuration),
            source: self.source("E11", node, row),
        })
    }
}

/// What a receive stores of the message it takes (ES 201 873-1 §22.2.2,
/// `-> value`): the variable the whole message is stored in, where the
/// branch's content reads it, and each field the branch stores in a variable
/// of the component (`sce:value-redirect`), as TTCN-3 writes the list of
/// them, `(v_msg, cookie := messages[0].initiation.cookie)`; `None` where it
/// stores nothing.
fn value_redirect(
    message: Option<&str>,
    redirects: &[crate::test_component::redirect::ValueRedirect],
) -> Option<String> {
    match (message, redirects) {
        (None, []) => None,
        (Some(message), []) => Some(message.to_string()),
        (message, redirects) => {
            let parts: Vec<String> = message
                .map(str::to_string)
                .into_iter()
                .chain(redirects.iter().map(ToString::to_string))
                .collect();
            Some(format!("({})", parts.join(", ")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ES 201 873-1 §22.2.2: a receive stores the whole message where its
    /// block reads it, and each part a value redirect stores as an assignment
    /// beside it, the list in parentheses; nothing where it stores neither.
    /// Turns red if `value_redirect` drops the message beside the parts, or
    /// writes a list without the parentheses TTCN-3 reads it in.
    #[test]
    fn a_value_redirect_is_written_as_ttcn3_lists_its_assignments() {
        let redirects = crate::test_component::redirect::ValueRedirect::read_all(
            "cookie := messages[1].initiation.cookie",
        )
        .expect("a value redirect");
        assert_eq!(value_redirect(None, &[]), None);
        assert_eq!(value_redirect(Some("v_msg"), &[]).as_deref(), Some("v_msg"));
        assert_eq!(
            value_redirect(None, &redirects).as_deref(),
            Some("(cookie := messages[1].initiation.cookie)")
        );
        assert_eq!(
            value_redirect(Some("v_msg"), &redirects).as_deref(),
            Some("(v_msg, cookie := messages[1].initiation.cookie)")
        );
    }

    #[test]
    fn a_duration_is_the_exact_decimal_of_its_seconds() {
        assert_eq!(seconds(2_000_000), "2.0");
        assert_eq!(seconds(500_000), "0.5");
        assert_eq!(seconds(10_000), "0.01");
        assert_eq!(seconds(100), "0.0001");
        assert_eq!(seconds(1), "0.000001");
        assert_eq!(seconds(1_234_567), "1.234567");
        assert_eq!(seconds(0), "0.0");
    }
}
