// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The reader of a `sce:kind="seam"` document (docs/adr/0170, D1 and its
//! amendment of order step 2): its world, its abstract state, its init and its
//! operations, each type held to the bounded types of a seam and each name to
//! the scope its contract reads it in. What needs the imported enumerations,
//! and the typing of every contract, is asked where the imports are read
//! ([`crate::forge::seam::check`]).

use crate::document_source::DocumentLabel;
use std::collections::BTreeMap;

use crate::forge::contract::{OLD, RESULT};
use crate::forge::error::{ForgeError, GenerateError, Located, ValidationError};
use crate::forge::model::{
    AlgorithmValueType, ContractClause, ForgeKind, NumericLiteral, SceType, SeamBelow, SeamCall,
    SeamFailure, SeamField, SeamHandle, SeamInit, SeamLiteral, SeamModel, SeamModifies,
    SeamOperation, SeamParam, SeamPull, SeamType, SeamWorld, SCE_NAMESPACE,
};
use crate::forge::seam::{
    admits, admits_in_function, fixed, CALL_HANDLE, CONTRACT_OPERATIONS, FUNCTION_TYPES,
    HANDLE_TYPES, PULL_CURSOR, PULL_CURSOR_LIMIT, RECORD_RESULT, RESERVED, VALUE_TYPES, WORLD,
};
use crate::forge::value_type::{is_parameter_name, json_object_unlowered, TypeOf, ValueType};

use super::{
    forge_source_location_of, located, parse_duration_to_us, read_contract_clause,
    read_resolved_type, required_text, row_of, sce_children, sce_children_among, OptionalElems,
};

type Refused = Located<ForgeError>;

/// The literal of no value, as an `initial` of a value that may be absent
/// writes it and as the expression language does (docs/adr/0055).
const NULL: &str = "null";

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
    /// A parameter or the result of a function of the world: a `bool`, a
    /// fixed-width integer, a byte string or a text (docs/adr/0170, the
    /// amendment of 2026-12-07).
    Function,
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

    // An operation that waits is handed the identity of its call as the
    // world's handle `call` (docs/adr/0243, D1), which the world holds
    // before any handle the document declares.
    let waits = operation_nodes
        .iter()
        .any(|node| node.attribute(WAITS) == Some("true"));
    let world = match &world_node {
        Some(node) => read_world(node, doc, waits)?,
        None => SeamWorld {
            handles: waits.then(call_handle).into_iter().collect(),
            ..SeamWorld::default()
        },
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
        Some(node) => Some(read_init(node, doc, &world, &state, &below)?),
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
        let operation = read_operation(node, doc, &state_scope, &state, &world, &below)?;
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
        let what = if call.function {
            format!("the function '{}' of the world", call.name)
        } else {
            format!("the world call '{}'", call.name)
        };
        scope.names.insert(call.name.clone(), what);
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

/// The attribute of an `<sce:operation>` that declares its call ends off the
/// engine's thread (docs/adr/0243, D1).
const WAITS: &str = "waits";

/// The handle the identity of a call of an operation that waits is handed to
/// the body as (docs/adr/0243, D1), which no element of the document writes.
fn call_handle() -> SeamHandle {
    SeamHandle {
        name: CALL_HANDLE.to_string(),
        source_line: None,
    }
}

/// The `<sce:world>` of a seam: its handles, its world state and its calls.
/// `waits`: an operation of the seam waits, so the world holds the handle
/// [`CALL_HANDLE`] first, and a handle, a field or a call of that name the
/// document declares is refused as taken.
fn read_world(node: &roxmltree::Node, doc: &str, waits: bool) -> Result<SeamWorld, Refused> {
    let mut world = SeamWorld::default();
    let mut state_node = None;
    let mut call_nodes = Vec::new();
    // The handles and the world state's fields are one scope: a world call's
    // contract reads the fields by name, and a handle is named by a type.
    let mut scope = Scope::reserved();
    if waits {
        scope.names.insert(
            CALL_HANDLE.to_string(),
            format!(
                "the handle type '{CALL_HANDLE}' of the world, the identity of a call of an \
                 operation that waits (docs/adr/0243, D1)"
            ),
        );
        world.handles.push(call_handle());
    }
    for child in sce_children_among(node, &["handle", "world-state", "call", "function"]) {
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
    // The world makes the handle of a call's identity by a method of that
    // name, which a body never calls.
    if waits {
        call_names.names.insert(
            CALL_HANDLE.to_string(),
            "the world's making of the handle of a call's identity (docs/adr/0243, D1)".to_string(),
        );
    }
    // A call and a function are one scope: a body calls each by its name on
    // the world, and a function is a call of no contract.
    for child in &call_nodes {
        let (call, element, what) = if child.tag_name().name() == "function" {
            let function = read_function(child, doc, &scope)?;
            let element = format!("<sce:function name=\"{}\">", function.name);
            let what = format!("the function '{}' of the world", function.name);
            (function, element, what)
        } else {
            let call = read_call(child, doc, &world, &scope)?;
            let element = format!("<sce:call name=\"{}\">", call.name);
            let what = format!("the world call '{}'", call.name);
            (call, element, what)
        };
        call_names.take(child, doc, &element, &call.name, what)?;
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
///
/// A value that may be absent is `null`, or a literal of the value it holds;
/// a list of a count is the empty string, the list of no value, or at most as
/// many literals as its count where its elements are scalars (the amendment
/// for a value that may be absent, item 3).
fn literal(text: &str, ty: &ValueType) -> Result<SeamLiteral, String> {
    let trimmed = text.trim();
    match ty {
        TypeOf::Optional { elem } => {
            if trimmed == NULL {
                Ok(SeamLiteral::Null)
            } else {
                literal(text, elem).map_err(|rule| format!("`{NULL}`, or {rule}"))
            }
        }
        TypeOf::List { elem, max } if !fixed(max) => {
            if trimmed.is_empty() {
                return Ok(SeamLiteral::Array(Vec::new()));
            }
            if matches!(
                elem.as_ref(),
                TypeOf::Bytes { .. } | TypeOf::Text { .. } | TypeOf::Regexp { .. }
            ) {
                return Err(format!(
                    "the empty list alone: a contract names no byte string and no text, so \
                     a list of `{elem}` starts with none"
                ));
            }
            let parts: Vec<&str> = trimmed.split(',').collect();
            if parts.len() > max.max as usize {
                return Err(format!(
                    "at most {} literals of `{elem}`, separated by commas",
                    max.max
                ));
            }
            parts
                .iter()
                .map(|part| literal(part, elem))
                .collect::<Result<Vec<_>, _>>()
                .map(SeamLiteral::Array)
        }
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
        TypeOf::Text { .. } | TypeOf::Regexp { .. } => {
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
        let (values, more): (&[&str], &[&str]) = match slot {
            Slot::Value => (VALUE_TYPES, &[]),
            Slot::WorldCall => (VALUE_TYPES, HANDLE_TYPES),
            Slot::OperationResult => (VALUE_TYPES, &[RECORD_RESULT]),
            Slot::Function => (FUNCTION_TYPES, &[]),
        };
        values
            .iter()
            .chain(more)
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
    // A JSON object of no schema is refused as what it is, by the places that
    // hold one, a change of a page among them (docs/adr/0163, "Amendment
    // (2026-12-25)", A1).
    if let Some(object) = ty.json_object_inside() {
        return Err(located(
            node,
            doc,
            GenerateError::unsupported(format!(
                "{element}: {}",
                json_object_unlowered(&object.to_string())
            )),
        ));
    }
    let record = slot == Slot::OperationResult && matches!(ty, TypeOf::Record { .. });
    let admitted_here = match slot {
        Slot::Function => admits_in_function(&ty),
        Slot::Value | Slot::WorldCall | Slot::OperationResult => admits(&ty),
    };
    if !record && !admitted_here {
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
    let modifies = read_modifies(
        node,
        doc,
        &FrameScope {
            framed: Framed::Call,
            element: &element,
            params: &params,
            state: &[],
            world: &world.state,
            below: &[],
        },
    )?;
    Ok(SeamCall {
        name,
        params,
        result,
        requires,
        ensures,
        modifies,
        function: false,
        source_line: Some(row_of(node)),
    })
}

/// One `<sce:function name result>` of the world (docs/adr/0170, the amendment
/// of 2026-12-07): an uninterpreted function of its `<sce:param>`s, each and
/// its result a `bool`, a fixed-width integer, a byte string or a text. It
/// states no contract and no frame: what it answers is what the contracts of
/// the init and the operations say of its application, and it answers the
/// same for the same arguments. Its name is no operation a contract applies
/// by name already (`len`, `slice`, `old`), and its parameters are named
/// in the world's scope, as a call's are.
fn read_function(
    node: &roxmltree::Node,
    doc: &str,
    world_scope: &Scope,
) -> Result<SeamCall, Refused> {
    let name = read_name(node, doc, "<sce:function>")?;
    let element = format!("<sce:function name=\"{name}\">");
    if let Some((_, taken_by)) = CONTRACT_OPERATIONS.iter().find(|(op, _)| *op == name) {
        return Err(located(
            node,
            doc,
            ValidationError::SeamNameTaken {
                element,
                name,
                taken_by: (*taken_by).to_string(),
            },
        ));
    }
    let owner = format!("the function '{name}' of the world");
    let mut scope = world_scope.clone();
    let params = read_params(node, doc, &owner, Slot::Function, &[], &mut scope)?;
    let Some(result) = read_result(node, doc, &element, Slot::Function, &[])? else {
        return Err(located(
            node,
            doc,
            ValidationError::MissingAttribute {
                element,
                attr: "result".into(),
            },
        ));
    };
    Ok(SeamCall {
        name,
        params,
        result: Some(result),
        requires: Vec::new(),
        ensures: Vec::new(),
        modifies: Vec::new(),
        function: true,
        source_line: Some(row_of(node)),
    })
}

/// The `<sce:init>`: its result is an enumeration (docs/adr/0170, the
/// amendment of order step 2, item 6), its contract reads its parameters,
/// `result` and `world.<field>`, and its frame names fields of the world
/// alone, of its world state (`world`) and of the seams `below` (the
/// amendment that states the frame, item 1).
fn read_init(
    node: &roxmltree::Node,
    doc: &str,
    world: &SeamWorld,
    state: &[SeamField],
    below: &[SeamBelow],
) -> Result<SeamInit, Refused> {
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
    let modifies = read_modifies(
        node,
        doc,
        &FrameScope {
            framed: Framed::Init,
            element,
            params: &params,
            state,
            world: &world.state,
            below,
        },
    )?;
    Ok(SeamInit {
        params,
        result,
        fails,
        requires,
        ensures,
        modifies,
        source_line: Some(row_of(node)),
    })
}

/// One `<sce:operation>`: its contract reads its parameters, `result`, the
/// abstract state's fields by name (`state_scope`) and `world.<field>`, and
/// its frame names fields of the abstract state (`state`), of the world state
/// (`world`) and of the seams `below` (the amendment that states the frame,
/// item 1).
fn read_operation(
    node: &roxmltree::Node,
    doc: &str,
    state_scope: &Scope,
    state: &[SeamField],
    world: &SeamWorld,
    below: &[SeamBelow],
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
    let waits = read_waits(node, doc, &element)?;
    let pull = read_pull(node, doc, &element, waits, &params)?;
    let (requires, ensures) = read_contract(node, doc)?;
    let modifies = read_modifies(
        node,
        doc,
        &FrameScope {
            framed: Framed::Operation,
            element: &element,
            params: &params,
            state,
            world: &world.state,
            below,
        },
    )?;
    Ok(SeamOperation {
        name,
        params,
        result,
        fails,
        returns_within_us,
        waits,
        pull,
        requires,
        ensures,
        modifies,
        source_line: Some(row_of(node)),
    })
}

/// `waits` of the `<sce:operation>` `node` (docs/adr/0243, D1): `true` or
/// `false`, and `false` where it is not written.
fn read_waits(node: &roxmltree::Node, doc: &str, element: &str) -> Result<bool, Refused> {
    match node.attribute(WAITS) {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        Some(other) => Err(located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: WAITS.into(),
                value: other.to_string(),
                rule: "`true` or `false`: whether a call of the operation ends off the \
                       engine's thread (docs/adr/0243, D1)"
                    .into(),
            },
        )),
    }
}

/// The attribute of an `<sce:operation>` that declares it pulls the changes
/// of another system (docs/adr/0243, D2).
const PULL: &str = "pull";

/// The attribute of an `<sce:operation>` that pulls that names the records a
/// change of its page may be (docs/adr/0243, D2).
const PAGE: &str = "page";

/// `pull` and `page` of the `<sce:operation>` `node` (docs/adr/0243, D2),
/// whose `waits` is `waits` and whose parameters are `params`: `None` where
/// `pull` is `false` or not written, and then no `page` is written; where it
/// is `true`, the operation waits, its first parameter is `cursor`, a
/// `bytes[journal_cursor]`, and `page` names each record a change may be,
/// each once. That each is an event schema the seam imports, and that the
/// result is the library's `pulled`, is judged where the imports are read
/// (`crate::forge::seam::check`).
fn read_pull(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    waits: bool,
    params: &[SeamParam],
) -> Result<Option<SeamPull>, Refused> {
    let refuse = |attr: &str, value: &str, rule: String| {
        located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: attr.into(),
                value: value.to_string(),
                rule,
            },
        )
    };
    match node.attribute(PULL) {
        None | Some("false") => {
            return match node.attribute(PAGE) {
                Some(page) => Err(refuse(
                    PAGE,
                    page,
                    "the records a change of the page of an operation that pulls may be; \
                     write pull=\"true\" on an operation that pulls (docs/adr/0243, D2)"
                        .to_string(),
                )),
                None => Ok(None),
            };
        }
        Some("true") => {}
        Some(other) => {
            return Err(refuse(
                PULL,
                other,
                "`true` or `false`: whether the operation pulls the changes of another \
                 system into an observed stream (docs/adr/0243, D2)"
                    .to_string(),
            ));
        }
    }
    if !waits {
        return Err(refuse(
            PULL,
            "true",
            "an operation that pulls waits on its source, off the engine's thread: write \
             waits=\"true\" beside it (docs/adr/0243, D2)"
                .to_string(),
        ));
    }
    let cursor_first = params.first().is_some_and(|param| {
        param.name == PULL_CURSOR
            && matches!(
                &param.sce_type,
                SeamType::Value(TypeOf::Bytes { max }) if max.limit.as_deref() == Some(PULL_CURSOR_LIMIT)
            )
    });
    if !cursor_first {
        return Err(refuse(
            PULL,
            "true",
            format!(
                "the first parameter of an operation that pulls is the cursor the platform \
                 keeps, <sce:param name=\"{PULL_CURSOR}\" type=\"bytes[{PULL_CURSOR_LIMIT}=1024]\"/> \
                 (docs/adr/0243, D2)"
            ),
        ));
    }
    if let Some(again) = params
        .iter()
        .skip(1)
        .find(|param| param.name == PULL_CURSOR)
    {
        return Err(refuse(
            PULL,
            "true",
            format!(
                "the parameter '{}' is the cursor's, which the platform gives once \
                 (docs/adr/0243, D2)",
                again.name
            ),
        ));
    }
    let written = node.attribute(PAGE).unwrap_or("");
    let mut page: Vec<String> = Vec::new();
    for alias in written.split_whitespace() {
        if page.iter().any(|held| held == alias) {
            return Err(refuse(
                PAGE,
                written,
                format!(
                    "each record a change of the page may be is named once, and '{alias}' \
                     is named twice (docs/adr/0243, D2)"
                ),
            ));
        }
        page.push(alias.to_string());
    }
    if page.is_empty() {
        return Err(refuse(
            PULL,
            "true",
            "an operation that pulls names each record a change of its page may be, by the \
             alias of the event schema the seam imports it as: page=\"<alias> ...\" \
             (docs/adr/0243, D2)"
                .to_string(),
        ));
    }
    Ok(Some(SeamPull { page }))
}

/// The element a frame is of, which decides what it names (docs/adr/0170,
/// the amendment that states the frame, item 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Framed {
    /// A world call: the world state's fields, by their names.
    Call,
    /// The init: fields of the world alone, as `world.<field>`,
    /// `world.<alias>.<field>` and `world.<alias>.world.<field>`; its abstract
    /// state is set whole to its initial value.
    Init,
    /// An operation: the abstract state's fields by their names, and the
    /// world's as the init names them.
    Operation,
}

/// What a frame names its fields against: the element it is of, as a
/// refusal names it, its parameters, and the fields in its scope.
struct FrameScope<'s> {
    framed: Framed,
    element: &'s str,
    params: &'s [SeamParam],
    /// The abstract state's fields.
    state: &'s [SeamField],
    /// The world state's fields.
    world: &'s [SeamField],
    /// The seams below.
    below: &'s [SeamBelow],
}

/// Why a frame's name is refused (docs/adr/0170, the amendment that states the
/// frame, item 4), with the reason the refusal gives.
enum Unframed {
    /// `validation/seam-modifies-not-a-field`.
    NotAField(String),
    /// `validation/seam-modifies-undeclared`.
    Undeclared(String),
}

/// The reason a `world.` field of a seam that declares no world state is
/// refused for.
const NO_WORLD_STATE: &str = "the seam declares no world state";

impl FrameScope<'_> {
    /// Whether `field` names a whole field in the scope, refused as what it is
    /// where it does not. A field of a seam below passes here and is held to
    /// that seam where the imports are read ([`crate::forge::seam::check`]).
    fn judge(&self, field: &str) -> Result<(), Unframed> {
        let path: Vec<&str> = field.split('.').collect();
        let first = path[0];
        let is_old = first == OLD
            || field
                .strip_prefix(OLD)
                .is_some_and(|rest| rest.trim_start().starts_with('('));
        if is_old {
            return Err(Unframed::NotAField(
                "`old(e)` names the value a field had before the call".to_string(),
            ));
        }
        if !path.iter().all(|segment| is_parameter_name(segment)) {
            return Err(Unframed::NotAField(
                "an expression or a part of a field, and a frame lists fields whole".to_string(),
            ));
        }
        if first == RESULT {
            return Err(Unframed::NotAField(
                "`result` is the answer of the call".to_string(),
            ));
        }
        if self.params.iter().any(|p| p.name == first) {
            return Err(Unframed::NotAField(format!("`{first}` is a parameter")));
        }
        if first == WORLD {
            if self.framed == Framed::Call {
                return Err(Unframed::Undeclared(
                    "a world call's frame names the fields of the world state by their names, as \
                     its contract reads them"
                        .to_string(),
                ));
            }
            return self.judge_world(&path[1..]);
        }
        match self.framed {
            Framed::Init => Err(Unframed::Undeclared(if declares(self.state, first) {
                format!(
                    "`{first}` is a field of the abstract state, which the init sets whole to \
                     its initial value: the init's frame names fields of the world alone, as \
                     `{WORLD}.<field>`"
                )
            } else {
                format!("the init's frame names fields of the world alone, as `{WORLD}.<field>`")
            })),
            Framed::Call => whole(&path, self.world, "").unwrap_or_else(|| {
                Err(Unframed::Undeclared(if self.world.is_empty() {
                    NO_WORLD_STATE.to_string()
                } else {
                    format!("the world state declares no field `{first}`")
                }))
            }),
            Framed::Operation => whole(&path, self.state, "").unwrap_or_else(|| {
                let mut reason = if self.state.is_empty() {
                    "the seam declares no abstract state".to_string()
                } else {
                    format!("the abstract state declares no field `{first}`")
                };
                if declares(self.world, first) {
                    reason.push_str(&format!(
                        "; the field of the world state is named `{WORLD}.{first}`"
                    ));
                }
                Err(Unframed::Undeclared(reason))
            }),
        }
    }

    /// `world.<rest>`, in the frame of the init or of an operation: a field of
    /// the world state, or a field of a seam below.
    fn judge_world(&self, rest: &[&str]) -> Result<(), Unframed> {
        let Some(&name) = rest.first() else {
            return Err(Unframed::NotAField(format!("`{WORLD}` is the whole world")));
        };
        if let Some(judged) = whole(rest, self.world, &format!("{WORLD}.")) {
            return judged;
        }
        if self.below.iter().any(|one| one.alias == name) {
            if rest.len() == 1 {
                return Err(Unframed::NotAField(format!(
                    "`{WORLD}.{name}` is the whole seam below: list the fields of it that may \
                     change"
                )));
            }
            return Ok(());
        }
        let mut reason = if self.world.is_empty() {
            NO_WORLD_STATE.to_string()
        } else {
            format!("the world state declares no field `{name}`")
        };
        if !self.below.is_empty() {
            reason.push_str(&format!(", and no seam below is imported as `{name}`"));
        }
        Err(Unframed::Undeclared(reason))
    }
}

/// `Some` where `declared` holds the field `path` starts with: that field
/// whole, or a part of it, which a frame does not name. `prefix` is what the
/// frame writes before the field's name.
fn whole(path: &[&str], declared: &[SeamField], prefix: &str) -> Option<Result<(), Unframed>> {
    if !declares(declared, path[0]) {
        return None;
    }
    Some(if path.len() == 1 {
        Ok(())
    } else {
        Err(Unframed::NotAField(format!(
            "a part of the field `{prefix}{}`, and a frame lists a field whole",
            path[0]
        )))
    })
}

/// Whether `declared` holds a field named `name`.
fn declares(declared: &[SeamField], name: &str) -> bool {
    declared.iter().any(|field| field.name == name)
}

/// The `<sce:modifies field>` children of `node`, its frame (docs/adr/0170,
/// the amendment that states the frame, items 1 and 4): each names a whole
/// field in `scope`, and none twice. An element with none changes nothing.
fn read_modifies(
    node: &roxmltree::Node,
    doc: &str,
    scope: &FrameScope<'_>,
) -> Result<Vec<SeamModifies>, Refused> {
    let mut modifies: Vec<SeamModifies> = Vec::new();
    for child in sce_children(node, "modifies") {
        let field = required_text(&child, "<sce:modifies>", "field", doc)?;
        let element = scope.element.to_string();
        if let Err(unframed) = scope.judge(&field) {
            let error = match unframed {
                Unframed::NotAField(reason) => ValidationError::SeamModifiesNotAField {
                    element,
                    field,
                    reason,
                },
                Unframed::Undeclared(reason) => ValidationError::SeamModifiesUndeclared {
                    element,
                    field,
                    reason,
                },
            };
            return Err(located(&child, doc, error));
        }
        if modifies.iter().any(|named| named.field == field) {
            return Err(located(
                &child,
                doc,
                ValidationError::SeamModifiesRepeated { element, field },
            ));
        }
        modifies.push(SeamModifies {
            field,
            source_line: Some(row_of(&child)),
        });
    }
    Ok(modifies)
}
