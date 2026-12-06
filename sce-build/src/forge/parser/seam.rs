// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The reader of a `sce:kind="seam"` document (docs/adr/0170, D1 and its
//! amendment of order step 2): its world, its abstract state, its init and its
//! operations, each type held to the bounded types of a seam and each name to
//! the scope its contract reads it in. What needs the imported enumerations,
//! and the typing of every contract, is asked where the imports are read
//! ([`crate::forge::seam::check`]).

use std::collections::BTreeMap;

use crate::forge::error::{ForgeError, Located, ValidationError};
use crate::forge::model::{
    AlgorithmValueType, ContractClause, ForgeKind, NumericLiteral, SceType, SeamBelow, SeamCall,
    SeamFailure, SeamField, SeamHandle, SeamInit, SeamLiteral, SeamModel, SeamOperation, SeamParam,
    SeamType, SeamWorld, SCE_NAMESPACE,
};
use crate::forge::seam::{admits, HANDLE_TYPES, RECORD_RESULT, RESERVED, VALUE_TYPES};
use crate::forge::value_type::{is_parameter_name, TypeOf, ValueType};
use crate::DocumentLabel;

use super::{
    forge_source_location_of, located, parse_duration_to_us, read_contract_clause,
    read_resolved_type, required_text, row_of, sce_children, sce_children_among, OptionalElems,
};

type Refused = Located<ForgeError>;

/// Where a type is written in a seam, which decides what it may be
/// (docs/adr/0170, the amendment of order step 2, item 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    /// A field, or a parameter or a result of the init or an operation: a
    /// bounded value type.
    Value,
    /// A parameter or the result of a world call: a bounded value type, or a
    /// handle the world gives and takes back.
    WorldCall,
    /// The result of an operation: a bounded value type, or a record of
    /// fields of the scalar ones, an outcome and the value it answers with
    /// (docs/adr/0170, D1, "a record of both"; the amendment in order step
    /// 5). Its fields are judged where the imports are read
    /// ([`crate::forge::seam::check`]).
    OperationResult,
}

/// The names one scope of a seam's contract reads, each with what holds it,
/// as a refusal of a second use names it.
#[derive(Debug, Clone)]
struct Scope {
    names: BTreeMap<String, String>,
}

impl Scope {
    /// A scope holding the names every contract reserves: `result`, `world`
    /// and `old`.
    fn reserved() -> Self {
        Self {
            names: RESERVED
                .iter()
                .map(|(name, what)| ((*name).to_string(), (*what).to_string()))
                .collect(),
        }
    }

    /// Put `name`, held by `what`, into the scope; refused when the scope
    /// holds it already.
    fn take(
        &mut self,
        node: &roxmltree::Node,
        doc: &str,
        element: &str,
        name: &str,
        what: String,
    ) -> Result<(), Refused> {
        if let Some(taken_by) = self.names.get(name) {
            return Err(located(
                node,
                doc,
                ValidationError::SeamNameTaken {
                    element: element.to_string(),
                    name: name.to_string(),
                    taken_by: taken_by.clone(),
                },
            ));
        }
        self.names.insert(name.to_string(), what);
        Ok(())
    }
}

/// Read a `sce:kind="seam"` document into a [`SeamModel`]: at most one
/// `<sce:world>`, one `<sce:state>` and one `<sce:init>`, and one
/// `<sce:operation>` or more, in document order.
pub(super) fn parse_seam(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<SeamModel, Refused> {
    let doc = label.diagnostic_label;
    let mut world_node = None;
    let mut state_node = None;
    let mut init_node = None;
    let mut operation_nodes = Vec::new();
    for node in sce_children_among(root, &["world", "state", "init", "operation"]) {
        let local = node.tag_name().name();
        let slot = match local {
            "world" => &mut world_node,
            "state" => &mut state_node,
            "init" => &mut init_node,
            _ => {
                operation_nodes.push(node);
                continue;
            }
        };
        if slot.is_some() {
            return Err(located(
                &node,
                doc,
                ValidationError::DuplicateId {
                    kind: ForgeKind::Seam,
                    what: format!("<sce:{local}>"),
                    id: format!("sce:{local}"),
                },
            ));
        }
        *slot = Some(node);
    }

    let world = match &world_node {
        Some(node) => read_world(node, doc)?,
        None => SeamWorld::default(),
    };
    let handle_names: Vec<&str> = world.handles.iter().map(|h| h.name.as_str()).collect();
    let below = read_below(root, doc, &world)?;

    // The abstract state's fields are one scope, which every operation's
    // contract reads them in by name; a handle's name is no field's.
    let mut state_scope = Scope::reserved();
    for handle in &handle_names {
        state_scope.names.insert(
            (*handle).to_string(),
            format!("the handle type '{handle}' of the world"),
        );
    }
    let mut state = Vec::new();
    if let Some(node) = &state_node {
        for field_node in sce_children(node, "field") {
            let field = read_field(&field_node, doc)?;
            state_scope.take(
                &field_node,
                doc,
                &field_element(&field.name),
                &field.name,
                format!("the field '{}' of the abstract state", field.name),
            )?;
            state.push(field);
        }
    }

    let init = match &init_node {
        Some(node) => Some(read_init(node, doc, &world)?),
        None => None,
    };

    let mut operations: Vec<SeamOperation> = Vec::new();
    let mut operation_names = Scope {
        names: BTreeMap::from([(
            "init".to_string(),
            "the initialisation, <sce:init>, whose generated function is named `init`".to_string(),
        )]),
    };
    for node in &operation_nodes {
        let operation = read_operation(node, doc, &state_scope)?;
        operation_names.take(
            node,
            doc,
            &operation_element(&operation.name),
            &operation.name,
            format!("the operation '{}'", operation.name),
        )?;
        operations.push(operation);
    }
    if operations.is_empty() {
        return Err(located(
            root,
            doc,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Seam,
                what: "<sce:operation name> (a seam declares the operations its users call)".into(),
            },
        ));
    }

    Ok(SeamModel {
        name: label.identifier.to_string(),
        world,
        state,
        init,
        operations,
        below,
        source_location: forge_source_location_of(root, doc),
    })
}

/// The seams below the seam `root` is (docs/adr/0170, the amendment for the
/// first seam written above another, item 2): each `<sce:import kind="seam">`
/// of the document, by its alias, in document order. A seam below is world
/// state its contracts read as `world.<alias>` and a world call its body makes
/// through `world.<alias>()`, so its alias is a name of the world's scope:
/// none of `result`, `world` and `old`, and no handle's, field's or call's of
/// the world.
fn read_below(
    root: &roxmltree::Node,
    doc: &str,
    world: &SeamWorld,
) -> Result<Vec<SeamBelow>, Refused> {
    let mut scope = Scope::reserved();
    for handle in &world.handles {
        scope.names.insert(
            handle.name.clone(),
            format!("the handle type '{}' of the world", handle.name),
        );
    }
    for field in &world.state {
        scope.names.insert(
            field.name.clone(),
            format!("the field '{}' of the world state", field.name),
        );
    }
    for call in &world.calls {
        scope
            .names
            .insert(call.name.clone(), format!("the world call '{}'", call.name));
    }
    let mut below = Vec::new();
    for node in root.children().filter(|c| {
        c.is_element()
            && c.tag_name().name() == "import"
            && c.tag_name().namespace() == Some(SCE_NAMESPACE)
            && c.attribute("kind") == Some(ForgeKind::Seam.as_attr())
    }) {
        // An import without its alias is refused where every import is read
        // (`parse_imports`).
        let Some(alias) = node.attribute("as") else {
            continue;
        };
        scope.take(
            &node,
            doc,
            &format!("<sce:import kind=\"seam\" as=\"{alias}\">"),
            alias,
            format!("the seam '{alias}' below"),
        )?;
        below.push(SeamBelow {
            alias: alias.to_string(),
            source_line: Some(row_of(&node)),
        });
    }
    Ok(below)
}

/// `<sce:field name="n">`, as a refusal names it.
fn field_element(name: &str) -> String {
    format!("<sce:field name=\"{name}\">")
}

/// `<sce:operation name="n">`, as a refusal names it.
fn operation_element(name: &str) -> String {
    format!("<sce:operation name=\"{name}\">")
}

/// The `name` of `node`, an identifier: what every generated interface
/// names the declaration by.
fn read_name(node: &roxmltree::Node, doc: &str, element: &str) -> Result<String, Refused> {
    let name = required_text(node, element, "name", doc)?;
    if !is_parameter_name(&name) {
        return Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: "name".into(),
                value: name,
                rule: "an identifier: a letter or `_`, then letters, digits and `_`, the name \
                       every generated interface gives it (docs/adr/0170, D2)"
                    .into(),
            },
        ));
    }
    Ok(name)
}

/// The `<sce:world>` of a seam: its handles, its world state and its calls.
fn read_world(node: &roxmltree::Node, doc: &str) -> Result<SeamWorld, Refused> {
    let mut world = SeamWorld::default();
    let mut state_node = None;
    let mut call_nodes = Vec::new();
    // The handles and the world state's fields are one scope: a world call's
    // contract reads the fields by name, and a handle is named by a type.
    let mut scope = Scope::reserved();
    for child in sce_children_among(node, &["handle", "world-state", "call"]) {
        match child.tag_name().name() {
            "handle" => {
                let name = read_name(&child, doc, "<sce:handle>")?;
                scope.take(
                    &child,
                    doc,
                    &format!("<sce:handle name=\"{name}\">"),
                    &name,
                    format!("the handle type '{name}' of the world"),
                )?;
                world.handles.push(SeamHandle {
                    name,
                    source_line: Some(row_of(&child)),
                });
            }
            "world-state" => {
                if state_node.is_some() {
                    return Err(located(
                        &child,
                        doc,
                        ValidationError::DuplicateId {
                            kind: ForgeKind::Seam,
                            what: "<sce:world-state>".into(),
                            id: "sce:world-state".into(),
                        },
                    ));
                }
                state_node = Some(child);
            }
            _ => call_nodes.push(child),
        }
    }
    if let Some(state_node) = &state_node {
        for field_node in sce_children(state_node, "field") {
            let field = read_field(&field_node, doc)?;
            scope.take(
                &field_node,
                doc,
                &field_element(&field.name),
                &field.name,
                format!("the field '{}' of the world state", field.name),
            )?;
            world.state.push(field);
        }
    }
    let mut call_names = Scope {
        names: BTreeMap::new(),
    };
    for child in &call_nodes {
        let call = read_call(child, doc, &world, &scope)?;
        call_names.take(
            child,
            doc,
            &format!("<sce:call name=\"{}\">", call.name),
            &call.name,
            format!("the world call '{}'", call.name),
        )?;
        world.calls.push(call);
    }
    Ok(world)
}

/// One `<sce:field name type initial>` of the abstract state or the world
/// state: a bounded value type and its initial value.
fn read_field(node: &roxmltree::Node, doc: &str) -> Result<SeamField, Refused> {
    let name = read_name(node, doc, "<sce:field>")?;
    let element = field_element(&name);
    let sce_type = read_value_type(node, doc, &element, "type")?;
    let Some(written) = node.attribute("initial") else {
        return Err(located(
            node,
            doc,
            ValidationError::MissingAttribute {
                element,
                attr: "initial".into(),
            },
        ));
    };
    let initial = literal(written, &sce_type).map_err(|rule| {
        located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.clone(),
                attr: "initial".into(),
                value: written.to_string(),
                rule,
            },
        )
    })?;
    Ok(SeamField {
        name,
        sce_type,
        initial,
        source_line: Some(row_of(node)),
    })
}

/// `text` as a literal of `ty` (docs/adr/0170, the amendment of order step
/// 2, item 3), or the rule a literal of it keeps. A variant's name is held to
/// its enumeration where the imports are read.
fn literal(text: &str, ty: &ValueType) -> Result<SeamLiteral, String> {
    let trimmed = text.trim();
    match ty {
        TypeOf::Scalar(SceType::Bool) => match trimmed {
            "true" => Ok(SeamLiteral::Bool(true)),
            "false" => Ok(SeamLiteral::Bool(false)),
            _ => Err("`true` or `false`".into()),
        },
        TypeOf::Scalar(SceType::Enum(reference)) => {
            if is_parameter_name(trimmed) {
                Ok(SeamLiteral::Variant(trimmed.to_string()))
            } else {
                Err(format!(
                    "the name of a variant of the enumeration `{}`",
                    reference.alias
                ))
            }
        }
        TypeOf::Scalar(scalar) => match scalar.numeric_literal(trimmed) {
            Ok(NumericLiteral::Int(n)) => Ok(SeamLiteral::Int(n)),
            Ok(NumericLiteral::Float(_)) => Err(format!("an integer of {}", scalar.as_attr())),
            Err(rule) => Err(rule),
        },
        TypeOf::Bytes { .. } => {
            if text.is_empty() {
                Ok(SeamLiteral::EmptyBytes)
            } else {
                Err(
                    "the empty byte string alone: a contract names no byte string, so the \
                     values it explores a byte string over may be few (docs/adr/0170, the \
                     amendment of order step 2, item 3)"
                        .into(),
                )
            }
        }
        // A text is explored as the byte string of its UTF-8 bytes, and starts
        // empty for the same reason.
        TypeOf::Text { .. } => {
            if text.is_empty() {
                Ok(SeamLiteral::EmptyText)
            } else {
                Err(
                    "the empty text alone: a contract names no text, so the values it \
                     explores a text over may be few (docs/adr/0170, the amendment of order \
                     step 2, item 3)"
                        .into(),
                )
            }
        }
        TypeOf::List { elem, max } => {
            let parts: Vec<&str> = trimmed.split(',').collect();
            if parts.len() != max.max as usize {
                return Err(format!(
                    "{} literals of `{elem}`, separated by commas",
                    max.max
                ));
            }
            parts
                .iter()
                .map(|part| literal(part, elem))
                .collect::<Result<Vec<_>, _>>()
                .map(SeamLiteral::Array)
        }
        other => Err(format!(
            "a literal of `{other}`, which a seam does not take"
        )),
    }
}

/// A type written at a place that takes a bounded value type alone.
fn read_value_type(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    attr: &str,
) -> Result<ValueType, Refused> {
    match read_type(node, doc, element, attr, Slot::Value, &[])? {
        SeamType::Value(ty) => Ok(ty),
        // `read_type` gives a handle at a world call's slot alone.
        SeamType::Handle { .. } | SeamType::OptionalHandle { .. } => {
            unreachable!("a value slot reads no handle")
        }
    }
}

/// The type the `attr` of `node` writes, held to what `slot` takes: one of
/// the bounded types of a seam, or at a world call's slot a handle the world
/// declares (docs/adr/0170, the amendment of order step 2, item 2). A named
/// bound (`bytes[frame_max=64]`) is read at the number the deployment gives
/// its name, as every document's is (the amendment for the first seam written
/// above another, item 4).
fn read_type(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    attr: &str,
    slot: Slot,
    handles: &[SeamHandle],
) -> Result<SeamType, Refused> {
    let text = required_text(node, element, attr, doc)?;
    let admitted = || -> Vec<String> {
        let handles: &[&str] = match slot {
            Slot::Value => &[],
            Slot::WorldCall => HANDLE_TYPES,
            Slot::OperationResult => &[RECORD_RESULT],
        };
        VALUE_TYPES
            .iter()
            .chain(handles)
            .map(|s| (*s).to_string())
            .collect()
    };
    let refused = || {
        located(
            node,
            doc,
            ValidationError::SeamTypeUnbounded {
                element: element.to_string(),
                written: text.clone(),
                admitted: admitted(),
            },
        )
    };
    if let Some((optional, name)) = handle_form(&text) {
        if slot != Slot::WorldCall {
            return Err(refused());
        }
        if !handles.iter().any(|h| h.name == name) {
            return Err(located(
                node,
                doc,
                ValidationError::InvalidAttribute {
                    element: element.to_string(),
                    attr: attr.into(),
                    value: text.clone(),
                    allowed: handles
                        .iter()
                        .flat_map(|h| {
                            [
                                format!("{}{}", SeamType::HANDLE_PREFIX, h.name),
                                format!("optional<{}{}>", SeamType::HANDLE_PREFIX, h.name),
                            ]
                        })
                        .collect(),
                },
            ));
        }
        return Ok(if optional {
            SeamType::OptionalHandle {
                optional_handle: name.to_string(),
            }
        } else {
            SeamType::Handle {
                handle: name.to_string(),
            }
        });
    }
    let written = read_resolved_type(node, doc, element, attr, &text, OptionalElems::Scalar)?;
    let ty = written.bounded().map_err(|_| refused())?;
    let record = slot == Slot::OperationResult && matches!(ty, TypeOf::Record { .. });
    if !record && !admits(&ty) {
        return Err(refused());
    }
    Ok(SeamType::Value(ty))
}

/// `handle:<name>` as `(false, name)` and `optional<handle:<name>>` as
/// `(true, name)`; `None` for every other type.
fn handle_form(text: &str) -> Option<(bool, &str)> {
    let text = text.trim();
    if let Some(name) = text.strip_prefix(SeamType::HANDLE_PREFIX) {
        return Some((false, name.trim()));
    }
    AlgorithmValueType::optional_inner(text)?
        .trim()
        .strip_prefix(SeamType::HANDLE_PREFIX)
        .map(|name| (true, name.trim()))
}

/// The `<sce:param name type>` children of `node`, each put into `scope`.
fn read_params(
    node: &roxmltree::Node,
    doc: &str,
    owner: &str,
    slot: Slot,
    handles: &[SeamHandle],
    scope: &mut Scope,
) -> Result<Vec<SeamParam>, Refused> {
    let mut params = Vec::new();
    for child in sce_children(node, "param") {
        let name = read_name(&child, doc, "<sce:param>")?;
        let element = format!("<sce:param name=\"{name}\">");
        let sce_type = read_type(&child, doc, &element, "type", slot, handles)?;
        scope.take(
            &child,
            doc,
            &element,
            &name,
            format!("the parameter '{name}' of {owner}"),
        )?;
        params.push(SeamParam {
            name,
            sce_type,
            source_line: Some(row_of(&child)),
        });
    }
    Ok(params)
}

/// The optional `result` of `node`.
fn read_result(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    slot: Slot,
    handles: &[SeamHandle],
) -> Result<Option<SeamType>, Refused> {
    if node.attribute("result").is_none() {
        return Ok(None);
    }
    read_type(node, doc, element, "result", slot, handles).map(Some)
}

/// The `<sce:require cond>` and `<sce:ensure cond>` children of `node`.
fn read_contract(
    node: &roxmltree::Node,
    doc: &str,
) -> Result<(Vec<ContractClause>, Vec<ContractClause>), Refused> {
    let requires = sce_children(node, "require")
        .map(|child| read_contract_clause(&child, "<sce:require>", doc))
        .collect::<Result<Vec<_>, _>>()?;
    let ensures = sce_children(node, "ensure")
        .map(|child| read_contract_clause(&child, "<sce:ensure>", doc))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((requires, ensures))
}

/// The `<sce:fails outcome>` children of `node`: each names a variant of the
/// result's enumeration, which is judged against the enumeration where the
/// imports are read; a result that is no enumeration declares none
/// (docs/adr/0170, the amendment of order step 2, item 6).
fn read_fails(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    result: Option<&SeamType>,
) -> Result<Vec<SeamFailure>, Refused> {
    let mut fails: Vec<SeamFailure> = Vec::new();
    for child in sce_children(node, "fails") {
        let outcome = required_text(&child, "<sce:fails>", "outcome", doc)?;
        if result.and_then(SeamType::enum_alias).is_none() {
            return Err(located(
                &child,
                doc,
                ValidationError::SeamOutcomeUndeclared {
                    element: element.to_string(),
                    outcome,
                    result: result.map_or_else(|| "none".to_string(), ToString::to_string),
                },
            ));
        }
        if fails.iter().any(|f| f.outcome == outcome) {
            return Err(located(
                &child,
                doc,
                ValidationError::DuplicateId {
                    kind: ForgeKind::Seam,
                    what: "declared failure".into(),
                    id: outcome,
                },
            ));
        }
        fails.push(SeamFailure {
            outcome,
            source_line: Some(row_of(&child)),
        });
    }
    Ok(fails)
}

/// One `<sce:call>` of the world: its contract reads its parameters,
/// `result` and the world state's fields by name (`world_scope`).
fn read_call(
    node: &roxmltree::Node,
    doc: &str,
    world: &SeamWorld,
    world_scope: &Scope,
) -> Result<SeamCall, Refused> {
    let name = read_name(node, doc, "<sce:call>")?;
    let element = format!("<sce:call name=\"{name}\">");
    let owner = format!("the world call '{name}'");
    let mut scope = world_scope.clone();
    let params = read_params(
        node,
        doc,
        &owner,
        Slot::WorldCall,
        &world.handles,
        &mut scope,
    )?;
    let result = read_result(node, doc, &element, Slot::WorldCall, &world.handles)?;
    let (requires, ensures) = read_contract(node, doc)?;
    Ok(SeamCall {
        name,
        params,
        result,
        requires,
        ensures,
        source_line: Some(row_of(node)),
    })
}

/// The `<sce:init>`: its result is an enumeration (docs/adr/0170, the
/// amendment of order step 2, item 6), and its contract reads its parameters,
/// `result` and `world.<field>`.
fn read_init(node: &roxmltree::Node, doc: &str, world: &SeamWorld) -> Result<SeamInit, Refused> {
    let element = "<sce:init>";
    let mut scope = Scope::reserved();
    let params = read_params(
        node,
        doc,
        "the init",
        Slot::Value,
        &world.handles,
        &mut scope,
    )?;
    let result = read_type(node, doc, element, "result", Slot::Value, &world.handles)?;
    if result.enum_alias().is_none() {
        return Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.into(),
                attr: "result".into(),
                value: result.to_string(),
                rule: "enum:<alias>: the init's result is an enumeration whose variants but one \
                       are declared failures (docs/adr/0170, the amendment of order step 2, \
                       item 6)"
                    .into(),
            },
        ));
    }
    let fails = read_fails(node, doc, element, Some(&result))?;
    let (requires, ensures) = read_contract(node, doc)?;
    Ok(SeamInit {
        params,
        result,
        fails,
        requires,
        ensures,
        source_line: Some(row_of(node)),
    })
}

/// One `<sce:operation>`: its contract reads its parameters, `result`, the
/// abstract state's fields by name (`state_scope`) and `world.<field>`.
fn read_operation(
    node: &roxmltree::Node,
    doc: &str,
    state_scope: &Scope,
) -> Result<SeamOperation, Refused> {
    let name = read_name(node, doc, "<sce:operation>")?;
    let element = operation_element(&name);
    let owner = format!("the operation '{name}'");
    let mut scope = state_scope.clone();
    let params = read_params(node, doc, &owner, Slot::Value, &[], &mut scope)?;
    let result = read_result(node, doc, &element, Slot::OperationResult, &[])?;
    let fails = read_fails(node, doc, &element, result.as_ref())?;
    let mut returns_within_us = None;
    for child in sce_children(node, "returns") {
        if returns_within_us.is_some() {
            return Err(located(
                &child,
                doc,
                ValidationError::DuplicateId {
                    kind: ForgeKind::Seam,
                    what: "<sce:returns>".into(),
                    id: "sce:returns".into(),
                },
            ));
        }
        let within = required_text(&child, "<sce:returns>", "within", doc)?;
        let us = parse_duration_to_us(&within)
            .ok()
            .filter(|us| *us > 0)
            .ok_or_else(|| {
                located(
                    &child,
                    doc,
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:returns>".into(),
                        attr: "within".into(),
                        value: within.clone(),
                        rule: "a positive duration with its unit, us, ms, s or m, as a timer \
                               writes one (docs/adr/0170, the amendment of order step 2, \
                               item 7)"
                            .into(),
                    },
                )
            })?;
        returns_within_us = Some(us);
    }
    let (requires, ensures) = read_contract(node, doc)?;
    Ok(SeamOperation {
        name,
        params,
        result,
        fails,
        returns_within_us,
        requires,
        ensures,
        source_line: Some(row_of(node)),
    })
}
