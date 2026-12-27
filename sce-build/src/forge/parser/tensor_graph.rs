// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The reader of a `sce:kind="tensor-graph"` document (docs/adr/0177, D5):
//! its profile, its inputs and outputs, and its operators in static single
//! assignment form, each held to what TOSA 1.1.0's integer profile admits (D2,
//! D4) and to the order of its values. What needs a constant's values, the
//! digest of a constant's file and each operator's check, is asked where the
//! document's directory is known ([`crate::forge::tensor_graph::check`]).

use crate::document_source::DocumentLabel;
use std::collections::{BTreeMap, BTreeSet};

use sce_tensor_graph_reference::admission::{
    self, Admission, AttributeType, Role, ADMITTED_OPERATORS, ADMITTED_TYPES,
};
use sce_tensor_graph_reference::{tensor_size, DType, Operator};

use crate::forge::error::{ForgeError, Located, ValidationError};
use crate::forge::model::{
    parse_int_literal, ForgeKind, TensorArgument, TensorArgumentValue, TensorConstant,
    TensorDomain, TensorGraphModel, TensorOp, TensorPort,
};
use crate::forge::value_type::is_parameter_name;

use super::{
    data_children, find_child, forge_source_location_of, located, require_attr, row_of, sce_attr,
    sce_children_among,
};

type Refused = Located<ForgeError>;

/// The element a refusal of the document as a whole names.
const ROOT: &str = "<scxml sce:kind=\"tensor-graph\">";

/// The attributes of an `<sce:op>` that are no argument of its operator.
const OP_ATTRIBUTES: [&str; 6] = ["operator", "output", "dtype", "shape", "src", "sha256"];

/// The grammar of a value's name, which is an identifier in every language a
/// graph is lowered to.
const NAME_RULE: &str = "a name of letters, digits and _ that does not begin with a digit";

/// The grammar of a static shape.
const SHAPE_RULE: &str =
    "a static shape, its dimensions in decimal between brackets, [1, 4, 8], and [] for rank 0";

/// The grammar of a bound `<sce:requires>` writes.
const BOUND_RULE: &str =
    "one integer of the input's data type, the bound of every element, or one per element in \
     row-major order, written in decimal, 0x hex or 0b binary";

/// What defines a value of the graph.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Definer {
    /// A graph input.
    Input,
    /// The operator whose output it is.
    Operator(Operator),
}

/// A value of the graph as its definition declares it.
struct Value {
    dtype: DType,
    shape: Vec<usize>,
    definer: Definer,
}

/// Which way a `<data>` of a tensor graph faces.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    In,
    Out,
}

/// Read a `sce:kind="tensor-graph"` document into a [`TensorGraphModel`]: its
/// declared profile, its inputs and outputs from its `<datamodel>`, and its
/// `<sce:op>` elements in document order, each reading only the values
/// defined above it.
pub(super) fn parse_tensor_graph(
    root: &roxmltree::Node,
    label: DocumentLabel<'_>,
) -> Result<TensorGraphModel, Refused> {
    let doc = label.diagnostic_label;
    let profile = read_profile(root, doc)?;
    let mut values: BTreeMap<String, Value> = BTreeMap::new();
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    if let Some(datamodel) = find_child(root, "datamodel") {
        for data in data_children(&datamodel) {
            let (port, direction, dtype) = read_port(&data, doc)?;
            match direction {
                Direction::In => {
                    define(
                        &mut values,
                        &data,
                        doc,
                        &port_element(&port.name),
                        &port.name,
                        Value {
                            dtype,
                            shape: port.shape.clone(),
                            definer: Definer::Input,
                        },
                    )?;
                    inputs.push(port);
                }
                Direction::Out => outputs.push((port, dtype)),
            }
        }
    }
    let mut extensions = BTreeSet::new();
    let mut ops = Vec::new();
    for node in sce_children_among(root, &["op"]) {
        ops.push(read_op(&node, doc, &mut values, &mut extensions)?);
    }
    if ops.is_empty() {
        return Err(located(
            root,
            doc,
            ValidationError::EmptyCollection {
                kind: ForgeKind::TensorGraph,
                what: "<sce:op> (a tensor graph computes its outputs by its operators)".into(),
            },
        ));
    }
    if outputs.is_empty() {
        return Err(located(
            root,
            doc,
            ValidationError::EmptyCollection {
                kind: ForgeKind::TensorGraph,
                what: "output, a <data sce:direction=\"out\"> (a tensor graph is a function of \
                       its outputs)"
                    .into(),
            },
        ));
    }
    for (port, dtype) in &outputs {
        hold_output(port, *dtype, &values, doc)?;
    }
    Ok(TensorGraphModel {
        name: label.identifier.to_string(),
        profile,
        extensions: extensions.into_iter().map(str::to_string).collect(),
        inputs,
        outputs: outputs.into_iter().map(|(port, _)| port).collect(),
        ops,
        source_location: forge_source_location_of(root, doc),
    })
}

/// The profile the root declares, `sce:tosa-profile`: PRO-INT, the one
/// admitted (docs/adr/0177, D2).
fn read_profile(root: &roxmltree::Node, doc: &str) -> Result<String, Refused> {
    let Some(written) = sce_attr(root, "tosa-profile") else {
        return Err(located(
            root,
            doc,
            ValidationError::MissingAttribute {
                element: ROOT.into(),
                attr: "sce:tosa-profile".into(),
            },
        ));
    };
    let refusal = match admission::profile(written.trim()) {
        Admission::Admitted(profile) => return Ok(profile.to_string()),
        Admission::FloatingPoint => ValidationError::TensorGraphProfileNotAdmitted {
            element: ROOT.into(),
            written,
        },
        Admission::Experimental(_) | Admission::NotYetAdmitted | Admission::Unknown => {
            ValidationError::InvalidAttribute {
                element: ROOT.into(),
                attr: "sce:tosa-profile".into(),
                value: written,
                allowed: vec!["PRO-INT".into()],
            }
        }
    };
    Err(located(root, doc, refusal))
}

/// How a refusal names the `<data>` of the value `name`.
fn port_element(name: &str) -> String {
    format!("<data id=\"{name}\">")
}

/// Read one `<data>` of the datamodel: an input or an output of the graph,
/// its data type and its static shape.
fn read_port(data: &roxmltree::Node, doc: &str) -> Result<(TensorPort, Direction, DType), Refused> {
    let name = require_attr(data, "id", "<data>", doc)?;
    let element = port_element(&name);
    hold_name(data, doc, &element, "id", &name)?;
    for attr in ["expr", "src"] {
        if let Some(value) = data.attribute(attr) {
            return Err(located(
                data,
                doc,
                ValidationError::AttributeRuleViolated {
                    element,
                    attr: attr.into(),
                    value: value.into(),
                    rule: "omitted: a graph input takes its value from the caller, and a graph \
                           output from the operator that defines it (docs/adr/0177, D5)"
                        .into(),
                },
            ));
        }
    }
    let direction = match required_sce(data, doc, &element, "direction")?.as_str() {
        "in" => Direction::In,
        "out" => Direction::Out,
        other => {
            return Err(located(
                data,
                doc,
                ValidationError::InvalidAttribute {
                    element,
                    attr: "sce:direction".into(),
                    value: other.into(),
                    allowed: vec!["in".into(), "out".into()],
                },
            ))
        }
    };
    let ty = required_sce(data, doc, &element, "type")?;
    if ty.trim() != "tensor" {
        return Err(located(
            data,
            doc,
            ValidationError::InvalidAttribute {
                element,
                attr: "sce:type".into(),
                value: ty,
                allowed: vec!["tensor".into()],
            },
        ));
    }
    let written = required_sce(data, doc, &element, "dtype")?;
    let dtype = read_dtype(data, doc, &element, "sce:dtype", &written)?;
    if dtype == DType::Shape {
        return Err(located(
            data,
            doc,
            ValidationError::AttributeRuleViolated {
                element,
                attr: "sce:dtype".into(),
                value: written,
                rule: "a graph's inputs and outputs are tensors, never of shape_t, which is a \
                       compile time constant a CONST_SHAPE defines"
                    .into(),
            },
        ));
    }
    let written = required_sce(data, doc, &element, "shape")?;
    let shape = read_shape(data, doc, &element, "sce:shape", &written)?;
    let requires = read_requires(data, doc, &element, dtype, &shape)?;
    if direction == Direction::Out && requires.is_some() {
        return Err(located(
            data,
            doc,
            ValidationError::AttributeRuleViolated {
                element,
                attr: "<sce:requires>".into(),
                value: String::new(),
                rule: "omitted: only an input has a domain, and an output's values are those of \
                       the operator that defines it (docs/adr/0177, D7)"
                    .into(),
            },
        ));
    }
    Ok((
        TensorPort {
            name,
            dtype: dtype.name().into(),
            shape,
            requires,
            source_line: Some(row_of(data)),
        },
        direction,
        dtype,
    ))
}

/// The domain the `<sce:requires>` of a `<data>` narrows its input to
/// (docs/adr/0177, D7): `least` and `most`, each one bound of every element
/// or one per element in row-major order, a bound not written the data type's
/// own, and each element's least no more than its most. `None` where the
/// `<data>` has none.
fn read_requires(
    data: &roxmltree::Node,
    doc: &str,
    element: &str,
    dtype: DType,
    shape: &[usize],
) -> Result<Option<TensorDomain>, Refused> {
    let found: Vec<_> = sce_children_among(data, &["requires"]).collect();
    let requires = match found.as_slice() {
        [] => return Ok(None),
        [requires] => *requires,
        [_, second, ..] => {
            return Err(located(
                second,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: element.into(),
                    attr: format!("<sce:requires> count {}", found.len()),
                    value: String::new(),
                    rule: "at most one <sce:requires> per input".into(),
                },
            ))
        }
    };
    let refuse = |attr: &str, value: &str, rule: &str| {
        located(
            &requires,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.into(),
                attr: attr.into(),
                value: value.into(),
                rule: rule.into(),
            },
        )
    };
    for attribute in requires.attributes() {
        if attribute.namespace().is_some() || !matches!(attribute.name(), "least" | "most") {
            return Err(refuse(
                attribute.name(),
                attribute.value(),
                "an attribute of <sce:requires>, least or most, written with no namespace",
            ));
        }
    }
    if requires.attribute("least").is_none() && requires.attribute("most").is_none() {
        return Err(refuse(
            "<sce:requires>",
            "",
            "least, most or both: a domain that narrows nothing is not written",
        ));
    }
    let size = tensor_size(shape);
    let bound = |attr: &str, absent: i64| -> Result<Vec<i64>, Refused> {
        let Some(written) = requires.attribute(attr) else {
            return Ok(vec![absent]);
        };
        let mut values = Vec::new();
        for token in written.split_whitespace() {
            match parse_int_literal(token).and_then(|n| i64::try_from(n).ok()) {
                Some(value) if dtype.holds(value) => values.push(value),
                _ => return Err(refuse(attr, written, BOUND_RULE)),
            }
        }
        if values.len() == 1 || (!values.is_empty() && Some(values.len()) == size) {
            Ok(values)
        } else {
            Err(refuse(attr, written, BOUND_RULE))
        }
    };
    let least = bound("least", dtype.minimum_s())?;
    let most = bound("most", dtype.maximum_s())?;
    let of = |bounds: &[i64], offset: usize| {
        if bounds.len() == 1 {
            bounds[0]
        } else {
            bounds[offset]
        }
    };
    if (0..least.len().max(most.len())).any(|offset| of(&least, offset) > of(&most, offset)) {
        return Err(refuse(
            "least",
            requires.attribute("least").unwrap_or_default(),
            "no more than most, element by element: the domain of each element holds a value",
        ));
    }
    Ok(Some(TensorDomain { least, most }))
}

/// The `sce:` attribute `local` of `node`, which a tensor graph requires.
fn required_sce(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    local: &str,
) -> Result<String, Refused> {
    sce_attr(node, local).ok_or_else(|| {
        located(
            node,
            doc,
            ValidationError::MissingAttribute {
                element: element.into(),
                attr: format!("sce:{local}"),
            },
        )
    })
}

/// Hold the name of a value to [`NAME_RULE`].
fn hold_name(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    attr: &str,
    name: &str,
) -> Result<(), Refused> {
    if is_parameter_name(name) {
        return Ok(());
    }
    Err(located(
        node,
        doc,
        ValidationError::AttributeRuleViolated {
            element: element.into(),
            attr: attr.into(),
            value: name.into(),
            rule: NAME_RULE.into(),
        },
    ))
}

/// The data type `written` names, refused by the profile or the extension it
/// is of when the graph does not admit it (docs/adr/0177, D2).
fn read_dtype(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    attr: &str,
    written: &str,
) -> Result<DType, Refused> {
    let refusal = match admission::data_type(written.trim()) {
        Admission::Admitted(dtype) => return Ok(dtype),
        Admission::FloatingPoint => ValidationError::TensorGraphProfileNotAdmitted {
            element: element.into(),
            written: written.into(),
        },
        Admission::Experimental(extension) => ValidationError::TensorGraphExtensionNotAdmitted {
            element: element.into(),
            written: written.into(),
            extension: extension.into(),
        },
        Admission::NotYetAdmitted | Admission::Unknown => ValidationError::InvalidAttribute {
            element: element.into(),
            attr: attr.into(),
            value: written.into(),
            allowed: ADMITTED_TYPES
                .iter()
                .map(|dtype| dtype.name().into())
                .collect(),
        },
    };
    Err(located(node, doc, refusal))
}

/// The static shape `written` writes, `[1, 4, 8]`.
fn read_shape(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    attr: &str,
    written: &str,
) -> Result<Vec<usize>, Refused> {
    let dimensions = written
        .trim()
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .map(str::trim)
        .and_then(|inner| {
            if inner.is_empty() {
                return Some(Vec::new());
            }
            inner
                .split(',')
                .map(|dimension| {
                    let dimension = dimension.trim();
                    if dimension.bytes().all(|b| b.is_ascii_digit()) {
                        dimension.parse::<usize>().ok()
                    } else {
                        None
                    }
                })
                .collect::<Option<Vec<usize>>>()
        });
    dimensions.ok_or_else(|| {
        located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.into(),
                attr: attr.into(),
                value: written.into(),
                rule: SHAPE_RULE.into(),
            },
        )
    })
}

/// Put the value `name` into `values`; refused when it is defined already.
fn define(
    values: &mut BTreeMap<String, Value>,
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    name: &str,
    value: Value,
) -> Result<(), Refused> {
    if values.contains_key(name) {
        return Err(located(
            node,
            doc,
            ValidationError::TensorGraphValueRedefined {
                element: element.into(),
                value: name.into(),
            },
        ));
    }
    values.insert(name.to_string(), value);
    Ok(())
}

/// Read one `<sce:op>`: its operator, the value it defines and that value's
/// type, and its arguments in the order its operator's table states them,
/// each input a value defined above it; and add the extensions its mode and
/// its rounding mode require to `extensions`.
fn read_op(
    node: &roxmltree::Node,
    doc: &str,
    values: &mut BTreeMap<String, Value>,
    extensions: &mut BTreeSet<&'static str>,
) -> Result<TensorOp, Refused> {
    let output = require_attr(node, "output", "<sce:op>", doc)?;
    let element = format!("<sce:op output=\"{output}\">");
    hold_name(node, doc, &element, "output", &output)?;
    let written = require_attr(node, "operator", &element, doc)?;
    let operator = read_operator(node, doc, &element, &written)?;
    let written = require_attr(node, "dtype", &element, doc)?;
    let dtype = read_dtype(node, doc, &element, "dtype", &written)?;
    let written = require_attr(node, "shape", &element, doc)?;
    let shape = read_shape(node, doc, &element, "shape", &written)?;
    hold_attributes(node, doc, &element, operator)?;

    let mut arguments = Vec::new();
    let mut mode = (operator == Operator::Const).then_some(dtype);
    for argument in operator.arguments() {
        if argument.optional && node.attribute(argument.name).is_none() {
            continue;
        }
        let written = || require_attr(node, argument.name, &element, doc);
        let value = match argument.role {
            Role::Attribute(AttributeType::Values) => continue,
            Role::Input | Role::ConstantInput | Role::ShapeInput => {
                let name = written()?;
                let Some(read) = values.get(&name) else {
                    return Err(located(
                        node,
                        doc,
                        ValidationError::TensorGraphNotAcyclic {
                            element,
                            value: name,
                        },
                    ));
                };
                let definer = match argument.role {
                    Role::ConstantInput => Some(Operator::Const),
                    Role::ShapeInput => Some(Operator::ConstShape),
                    _ => None,
                };
                if let Some(definer) =
                    definer.filter(|&definer| read.definer != Definer::Operator(definer))
                {
                    return Err(located(
                        node,
                        doc,
                        ValidationError::TensorGraphArgumentNotConstant {
                            element,
                            argument: argument.name.into(),
                            value: name,
                            definer: definer.name().into(),
                        },
                    ));
                }
                if argument.role == Role::Input && mode.is_none() {
                    mode = Some(read.dtype);
                } else if admission::mode_arguments(operator).contains(&argument.name) {
                    extensions.extend(admission::extension_of_mode(operator, read.dtype));
                }
                TensorArgumentValue::Value(name)
            }
            Role::InputList => {
                let text = written()?;
                let Some(names) = read_name_list(&text) else {
                    return Err(located(
                        node,
                        doc,
                        ValidationError::AttributeRuleViolated {
                            element,
                            attr: argument.name.into(),
                            value: text,
                            rule: "a list of the names of values defined above, [a, b]".into(),
                        },
                    ));
                };
                for name in &names {
                    let Some(read) = values.get(name) else {
                        return Err(located(
                            node,
                            doc,
                            ValidationError::TensorGraphNotAcyclic {
                                element,
                                value: name.clone(),
                            },
                        ));
                    };
                    if mode.is_none() {
                        mode = Some(read.dtype);
                    }
                }
                TensorArgumentValue::Values(names)
            }
            Role::Attribute(AttributeType::Bool) => match written()?.trim() {
                "true" => TensorArgumentValue::Bool(true),
                "false" => TensorArgumentValue::Bool(false),
                other => {
                    return Err(located(
                        node,
                        doc,
                        ValidationError::InvalidAttribute {
                            element,
                            attr: argument.name.into(),
                            value: other.into(),
                            allowed: vec!["true".into(), "false".into()],
                        },
                    ))
                }
            },
            Role::Attribute(AttributeType::I32) => {
                let text = written()?;
                match parse_int_literal(text.trim()).and_then(|n| i32::try_from(n).ok()) {
                    Some(n) => TensorArgumentValue::Integer(i64::from(n)),
                    None => {
                        return Err(integer_refused(
                            node,
                            doc,
                            element,
                            argument.name,
                            text,
                            "i32_t",
                        ))
                    }
                }
            }
            Role::Attribute(AttributeType::I32List) => {
                let text = written()?;
                match read_i32_list(&text) {
                    Some(values) => TensorArgumentValue::Integers(values),
                    None => {
                        return Err(located(
                            node,
                            doc,
                            ValidationError::AttributeRuleViolated {
                                element,
                                attr: argument.name.into(),
                                value: text,
                                rule: "a list of integers of i32_t, [1, 0], each written in \
                                       decimal, 0x hex or 0b binary"
                                    .into(),
                            },
                        ))
                    }
                }
            }
            Role::Attribute(AttributeType::InOut) => {
                let text = written()?;
                match parse_int_literal(text.trim()).and_then(|n| i64::try_from(n).ok()) {
                    Some(n) => TensorArgumentValue::Integer(n),
                    None => {
                        return Err(integer_refused(
                            node,
                            doc,
                            element,
                            argument.name,
                            text,
                            "the operator's in_out_t",
                        ))
                    }
                }
            }
            Role::Attribute(AttributeType::ResizeMode) => {
                let text = written()?;
                if !matches!(admission::resize_mode(text.trim()), Admission::Admitted(_)) {
                    return Err(located(
                        node,
                        doc,
                        ValidationError::InvalidAttribute {
                            element,
                            attr: argument.name.into(),
                            value: text,
                            allowed: vec!["NEAREST_NEIGHBOR".into(), "BILINEAR".into()],
                        },
                    ));
                }
                TensorArgumentValue::ResizeMode(text.trim().into())
            }
            Role::Attribute(AttributeType::RoundingMode) => {
                let text = written()?;
                let refusal = match admission::rounding_mode(text.trim()) {
                    Admission::Admitted(rounding) => {
                        extensions.extend(admission::extension_of_rounding(rounding));
                        arguments.push(TensorArgument {
                            name: argument.name.into(),
                            value: TensorArgumentValue::RoundingMode(text.trim().into()),
                        });
                        continue;
                    }
                    Admission::Experimental(extension) => {
                        ValidationError::TensorGraphExtensionNotAdmitted {
                            element,
                            written: text,
                            extension: extension.into(),
                        }
                    }
                    Admission::FloatingPoint | Admission::NotYetAdmitted | Admission::Unknown => {
                        ValidationError::InvalidAttribute {
                            element,
                            attr: argument.name.into(),
                            value: text,
                            allowed: vec!["SINGLE_ROUND".into(), "DOUBLE_ROUND".into()],
                        }
                    }
                };
                return Err(located(node, doc, refusal));
            }
        };
        arguments.push(TensorArgument {
            name: argument.name.into(),
            value,
        });
    }
    let constant = read_constant(node, doc, &element, operator)?;
    if let Some(mode) = mode {
        extensions.extend(admission::extension_of_mode(operator, mode));
    }
    define(
        values,
        node,
        doc,
        &element,
        &output,
        Value {
            dtype,
            shape: shape.clone(),
            definer: Definer::Operator(operator),
        },
    )?;
    Ok(TensorOp {
        operator: operator.name().into(),
        output,
        dtype: dtype.name().into(),
        shape,
        arguments,
        constant,
        source_line: Some(row_of(node)),
    })
}

/// The operator `written` names, refused when the accepted set does not hold
/// it (docs/adr/0177, D4) or it is of an experimental extension (D2).
fn read_operator(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    written: &str,
) -> Result<Operator, Refused> {
    let refusal = match admission::operator(written.trim()) {
        Admission::Admitted(operator) => return Ok(operator),
        Admission::Experimental(extension) => ValidationError::TensorGraphExtensionNotAdmitted {
            element: element.into(),
            written: written.into(),
            extension: extension.into(),
        },
        Admission::FloatingPoint | Admission::NotYetAdmitted | Admission::Unknown => {
            ValidationError::TensorGraphOperatorNotAdmitted {
                element: element.into(),
                operator: written.into(),
                admitted: ADMITTED_OPERATORS
                    .iter()
                    .map(|operator| operator.name().into())
                    .collect(),
            }
        }
    };
    Err(located(node, doc, refusal))
}

/// Refuse an attribute of an `<sce:op>` that is no argument of its operator,
/// and a file of values on any operator but CONST.
fn hold_attributes(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    operator: Operator,
) -> Result<(), Refused> {
    let written: Vec<&str> = operator
        .arguments()
        .iter()
        .filter(|argument| argument.role != Role::Attribute(AttributeType::Values))
        .map(|argument| argument.name)
        .collect();
    for attribute in node.attributes() {
        let name = attribute.name();
        let rule = if attribute.namespace().is_some() {
            Some(format!(
                "an argument of {} is written with no namespace",
                operator.name()
            ))
        } else if matches!(name, "src" | "sha256") && operator != Operator::Const {
            Some("omitted: only a CONST names the file of its values' bytes".into())
        } else if OP_ATTRIBUTES.contains(&name) || written.contains(&name) {
            None
        } else if written.is_empty() {
            Some(format!(
                "{} takes no argument written as an attribute",
                operator.name()
            ))
        } else {
            Some(format!(
                "an argument of {}: {}",
                operator.name(),
                written.join(", ")
            ))
        };
        if let Some(rule) = rule {
            return Err(located(
                node,
                doc,
                ValidationError::AttributeRuleViolated {
                    element: element.into(),
                    attr: name.into(),
                    value: attribute.value().into(),
                    rule,
                },
            ));
        }
    }
    Ok(())
}

/// The names the list `written` writes, `[a, b]`, or `None` where it is no
/// such list.
fn read_name_list(written: &str) -> Option<Vec<String>> {
    let inner = written.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    inner
        .split(',')
        .map(|name| {
            let name = name.trim();
            (!name.is_empty()).then(|| name.to_string())
        })
        .collect()
}

/// The integers of `i32_t` the list `written` writes, `[1, 0]`, or `None`
/// where it is no such list.
fn read_i32_list(written: &str) -> Option<Vec<i64>> {
    let inner = written.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    inner
        .split(',')
        .map(|element| {
            parse_int_literal(element.trim())
                .and_then(|n| i32::try_from(n).ok())
                .map(i64::from)
        })
        .collect()
}

/// The refusal of an attribute that is no integer of `of`.
fn integer_refused(
    node: &roxmltree::Node,
    doc: &str,
    element: String,
    attr: &str,
    value: String,
    of: &str,
) -> Refused {
    located(
        node,
        doc,
        ValidationError::AttributeRuleViolated {
            element,
            attr: attr.into(),
            value,
            rule: format!("an integer of {of}, written in decimal, 0x hex or 0b binary"),
        },
    )
}

/// A CONST's values: its text, the elements in row-major order separated by
/// white space, or the file `src` names with its `sha256`, one of the two; a
/// CONST_SHAPE's, its text, which names no file; `None` for every other
/// operator, whose text is empty.
fn read_constant(
    node: &roxmltree::Node,
    doc: &str,
    element: &str,
    operator: Operator,
) -> Result<Option<TensorConstant>, Refused> {
    let text: String = node
        .children()
        .filter(|child| child.is_text())
        .filter_map(|child| child.text())
        .collect();
    let text = text.trim();
    let refuse = |attr: &str, value: &str, rule: &str| {
        located(
            node,
            doc,
            ValidationError::AttributeRuleViolated {
                element: element.into(),
                attr: attr.into(),
                value: value.into(),
                rule: rule.into(),
            },
        )
    };
    if !matches!(operator, Operator::Const | Operator::ConstShape) {
        if text.is_empty() {
            return Ok(None);
        }
        return Err(refuse(
            "values",
            text,
            "omitted: only a CONST or a CONST_SHAPE holds values, written as its text",
        ));
    }
    let Some(src) = node.attribute("src") else {
        if let Some(sha256) = node.attribute("sha256") {
            return Err(refuse(
                "sha256",
                sha256,
                "omitted: a digest is of the file src names, and these values are written",
            ));
        }
        let mut values = Vec::new();
        for token in text.split_whitespace() {
            match parse_int_literal(token).and_then(|n| i64::try_from(n).ok()) {
                Some(value) => values.push(value),
                None => {
                    return Err(refuse(
                        "values",
                        token,
                        "an integer of the operator's type, written in decimal, 0x hex or 0b \
                         binary",
                    ))
                }
            }
        }
        return Ok(Some(TensorConstant::Inline { values }));
    };
    if !text.is_empty() {
        return Err(refuse(
            "src",
            src,
            "omitted: a CONST writes its values as its text or names the file of their bytes, \
             not both",
        ));
    }
    let Some(sha256) = node.attribute("sha256") else {
        return Err(located(
            node,
            doc,
            ValidationError::MissingAttribute {
                element: element.into(),
                attr: "sha256".into(),
            },
        ));
    };
    if sha256.len() != 64
        || !sha256
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(refuse(
            "sha256",
            sha256,
            "the SHA-256 of the file's bytes, 64 lowercase hexadecimal digits",
        ));
    }
    if src.trim().is_empty() {
        return Err(located(
            node,
            doc,
            ValidationError::EmptyValue {
                element: element.into(),
                attr: "src".into(),
            },
        ));
    }
    Ok(Some(TensorConstant::File {
        src: src.into(),
        sha256: sha256.into(),
    }))
}

/// Hold a graph output to the value it names: the output of an operator, of
/// the output's type and shape (docs/adr/0177, D5).
fn hold_output(
    port: &TensorPort,
    dtype: DType,
    values: &BTreeMap<String, Value>,
    doc: &str,
) -> Result<(), Refused> {
    let element = port_element(&port.name);
    let at =
        |error: ValidationError| Located::new(ForgeError::from(error), doc, port.source_line, None);
    match values.get(&port.name) {
        Some(value) if matches!(value.definer, Definer::Operator(_)) => {
            if value.dtype != dtype || value.shape != port.shape {
                return Err(at(ValidationError::TensorGraphShapeMismatch {
                    element,
                    condition: "the graph output is of the type and the shape of the value it \
                                names"
                        .into(),
                }));
            }
            Ok(())
        }
        _ => Err(at(ValidationError::TensorGraphNotAcyclic {
            element,
            value: port.name.clone(),
        })),
    }
}
