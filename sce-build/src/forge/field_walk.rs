// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The static statements of a generic over a `product` record (docs/adr/0209): the
//! reading of each where it is written, with its rules of form, and the check
//! once of the generic that holds them, form by form.
//!
//! A static statement is one an instance decides and no lane meets (D2):
//!
//! - `<sce:fields of item field-type>` writes its body once for each field of
//!   the record its parameter holds, in the schema's order;
//! - `<sce:shape of>` chooses, of its `<sce:when type>` arms, the one whose
//!   pattern the field's type has (D3);
//! - `<sce:build name type field-type>` makes a record by one shape whose every
//!   arm gives the field once (`<sce:give expr>`, D4).
//!
//! The rules of form are decided here from the document's tree, before any
//! judgement of a body: where each statement stands, what its names are, what a
//! pattern may write, and that no type has the patterns of two arms of one
//! shape (`type-param/shape-arms-overlap`, coherence).
//!
//! A walk's body is a family of bodies, one per arm, each under what its
//! pattern says of the field's type. So the check once of a generic that holds
//! a static statement (docs/adr/0166, D4) is the check of its forms (D5):
//! documents derived from its text by blanking, never written to disk, each
//! read and judged as a generic is ([`check`]). Each form keeps every node of
//! the generic on its row, so a refusal of a form names the generic's line.

use crate::document_source::DocumentLabel;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::ops::Range;

use crate::attribute_spelling::AttributeSpelling;
use crate::forge::check_once::{blanked, entailed};
use crate::forge::error::{ForgeError, Located, RelatedRole, ValidationError};
use crate::forge::expr::{tokenize_as, LexMode, Token};
use crate::forge::model::{
    AlgorithmStmt, ForgeImport, ForgeKind, ParsedForge, SceType, ShapeArm, StaticStmt,
    SCE_NAMESPACE,
};
use crate::forge::parser::{
    located, parse_algorithm_body, parse_algorithm_stmt, parse_imports, related_at, require_attr,
    unexpected_child,
};
use crate::forge::type_param::{
    is_arm, is_declaration, line_of, read_classes, read_min, read_name, resolve_argument_documents,
    BoundParameter, TypeClass, TypeParameter,
};
use crate::forge::value_type::{is_parameter_name, Bound, TypeOf, WrittenType};
use crate::read_ledger;

// ── The reading of a form ───────────────────────────────────────────────────

thread_local! {
    /// Whether the thread is reading a form of a generic ([`check`]).
    static IN_FORM: Cell<bool> = const { Cell::new(false) };
}

/// The reading of forms on a thread, until the guard is dropped.
pub(crate) struct FormScope {
    before: bool,
}

impl Drop for FormScope {
    fn drop(&mut self) {
        IN_FORM.with(|form| form.set(self.before));
    }
}

/// Read what the thread parses as forms of a generic, until the guard is
/// dropped (D5): a form is a part of a document, so the rules that are of a
/// whole document (`type-param/parameter-unused`, a body that holds a
/// statement) are the generic's and not the form's. The judgement of a form at
/// each member of a numeric class reads it again and is a form's too.
pub(crate) fn form_scope() -> FormScope {
    FormScope {
        before: IN_FORM.with(|form| form.replace(true)),
    }
}

/// Whether the thread is reading a form of a generic ([`form_scope`]). A parse
/// is kept by this beside its text
/// (`crate::forge::parser::parse_forge_with_imports`), so the parse of a form
/// is never given for a document of the same text.
pub(crate) fn in_form() -> bool {
    IN_FORM.with(Cell::get)
}

// ── Where a statement stands ────────────────────────────────────────────────

/// The elements a static statement is written with, an arm among them.
pub(crate) const STATEMENTS: &[&str] = &["fields", "shape", "when", "build", "give"];

/// The children of a walk, a build or an arm that are no statement of a body:
/// an arm's declarations, its imports and what an import holds.
const NOT_STATEMENTS: &[&str] = &[
    "type-param",
    "bound-param",
    "algorithm-param",
    "import",
    "type-arg",
    "bound-arg",
    "algorithm-arg",
    "variant-dispatch",
    "flag-bind",
];

/// Whether `node` is the SCE element `local`.
pub(crate) fn is_sce(node: &roxmltree::Node, local: &str) -> bool {
    node.is_element()
        && node.tag_name().namespace() == Some(SCE_NAMESPACE)
        && node.tag_name().name() == local
}

/// Whether `node` is written with one of [`STATEMENTS`].
fn is_static(node: &roxmltree::Node) -> bool {
    node.is_element()
        && node.tag_name().namespace() == Some(SCE_NAMESPACE)
        && STATEMENTS.contains(&node.tag_name().name())
}

/// Whether the document whose root is `root` holds a static statement.
pub(crate) fn holds(root: &roxmltree::Node) -> bool {
    root.descendants().any(|node| is_static(&node))
}

/// Whether `node` is a walk or a build: a static statement that stands in a
/// body and holds the others (D2 and D4).
pub(crate) fn is_holder(node: &roxmltree::Node) -> bool {
    is_sce(node, "fields") || is_sce(node, "build")
}

/// The type parameter whose record `holder`, a walk or a build, reads the
/// fields of: the one a walk's `of` is declared as in the signature (`$R`),
/// and the one a build's `type` writes. `None` where it names none, which
/// the statement's reader refuses.
pub(crate) fn record_of(holder: &roxmltree::Node) -> Option<String> {
    let written = if is_sce(holder, "build") {
        holder.attribute("type")?
    } else {
        let of = holder.attribute("of")?.trim();
        holder
            .document()
            .root_element()
            .children()
            .find(|child| is_sce(child, "signature"))?
            .children()
            .find(|param| {
                is_sce(param, "param") && param.attribute("name").map(str::trim) == Some(of)
            })?
            .attribute("type")?
    };
    written.trim().strip_prefix('$').map(str::to_string)
}

/// The nearest static statement `node` stands in.
pub(crate) fn enclosing<'a, 'input>(
    node: &roxmltree::Node<'a, 'input>,
) -> Option<roxmltree::Node<'a, 'input>> {
    node.ancestors().skip(1).find(is_static)
}

/// The refusal of a rule of form `node` breaks, at its attribute `attr`
/// (`validation/attribute-rule-violated`, D9).
fn refused(
    node: &roxmltree::Node,
    doc_name: &str,
    attr: &str,
    rule: impl Into<String>,
) -> Located<ForgeError> {
    located(
        node,
        doc_name,
        ValidationError::AttributeRuleViolated {
            element: format!("<sce:{}>", node.tag_name().name()),
            attr: attr.to_string(),
            value: node.attribute(attr).unwrap_or_default().to_string(),
            rule: rule.into(),
        },
    )
}

// ── The names a document declares ───────────────────────────────────────────

/// Every name the document whose root is `root` declares for a value: a
/// parameter of its signature, a constant, an algorithm parameter, an import's
/// alias, a local, a loop's item and key, a walk's item and a build's record.
fn value_names(root: &roxmltree::Node) -> Vec<String> {
    let mut names = Vec::new();
    let mut named = |node: &roxmltree::Node, attr: &str| {
        if let Some(name) = node.attribute(attr) {
            names.push(name.trim().to_string());
        }
    };
    for node in root.descendants().filter(roxmltree::Node::is_element) {
        if node.tag_name().namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        let of_the_document = node.parent_element() == Some(*root);
        match node.tag_name().name() {
            "param" => {
                let of_the_signature = node.parent_element().is_some_and(|signature| {
                    is_sce(&signature, "signature") && signature.parent_element() == Some(*root)
                });
                if of_the_signature {
                    named(&node, "name");
                }
            }
            "const" | "algorithm-param" if of_the_document => named(&node, "name"),
            "import" => named(&node, "as"),
            "var" | "build" => named(&node, "name"),
            "foreach" => {
                named(&node, "item");
                named(&node, "key");
            }
            "fields" => named(&node, "item"),
            _ => {}
        }
    }
    names
}

/// Every name the document whose root is `root` declares for a type or a
/// bound: a type or bound parameter, a variable of an arm, and the field type
/// of a walk or a build.
fn type_names(root: &roxmltree::Node) -> Vec<String> {
    let mut names = Vec::new();
    for node in root.descendants().filter(roxmltree::Node::is_element) {
        if node.tag_name().namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        let attr = match node.tag_name().name() {
            "type-param" | "bound-param" => "name",
            "fields" | "build" => "field-type",
            _ => continue,
        };
        if let Some(name) = node.attribute(attr) {
            names.push(name.trim().to_string());
        }
    }
    names
}

/// `name`, which `node` declares by `attr`, is spelled as a name is and is
/// declared once among `names`, the names of its sort the document declares
/// (D2 and D3).
fn declared_once(
    node: &roxmltree::Node,
    doc_name: &str,
    attr: &str,
    name: &str,
    names: &[String],
) -> Result<(), Located<ForgeError>> {
    if !is_parameter_name(name) {
        return Err(refused(
            node,
            doc_name,
            attr,
            "a name, spelled as an alias is: a letter or `_` and then letters, digits and `_` \
             (docs/adr/0209, D2)",
        ));
    }
    if names.iter().filter(|other| other.as_str() == name).count() > 1 {
        return Err(refused(
            node,
            doc_name,
            attr,
            format!(
                "declared once in the document, and another declaration names `{name}` too \
                 (docs/adr/0209, D2)"
            ),
        ));
    }
    Ok(())
}

/// Whether `name` is a type parameter of the document whose root is `root`
/// that holds `product` (D1).
fn holds_product(root: &roxmltree::Node, name: &str) -> bool {
    root.children()
        .filter(|node| is_sce(node, "type-param"))
        .any(|node| {
            let classes: Vec<TypeClass> = node
                .attribute("of")
                .unwrap_or_default()
                .split_whitespace()
                .filter_map(TypeClass::from_attr)
                .collect();
            node.attribute("name") == Some(name) && entailed(&classes).contains(&TypeClass::Product)
        })
}

/// The names `text`, an attribute's value, writes outside a member read: each
/// identifier no `.` comes before. None for a text that is no expression of
/// the language, which its own reader refuses.
pub(crate) fn free_names(text: &str) -> Vec<String> {
    let Ok(tokens) = tokenize_as(text, LexMode::Forge) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    let mut after_dot = false;
    for token in tokens {
        let dot = token == Token::Dot;
        if let Token::Ident(name) = token {
            if !after_dot {
                names.push(name);
            }
        }
        after_dot = dot;
    }
    names
}

/// The first statement in `within`, a walk or a build, that names `name`, with
/// the attribute that does: outside every arm where `outside_arms`, anywhere
/// otherwise.
fn reads<'a, 'input>(
    within: &roxmltree::Node<'a, 'input>,
    name: &str,
    outside_arms: bool,
) -> Option<(roxmltree::Node<'a, 'input>, String)> {
    for node in within.descendants().skip(1) {
        if !node.is_element()
            || node.tag_name().namespace() != Some(SCE_NAMESPACE)
            || NOT_STATEMENTS.contains(&node.tag_name().name())
        {
            continue;
        }
        let in_an_arm = node
            .ancestors()
            .take_while(|ancestor| ancestor != within)
            .any(|ancestor| is_arm(&ancestor));
        if outside_arms && in_an_arm {
            continue;
        }
        for attr in node.attributes() {
            if free_names(attr.value()).iter().any(|free| free == name) {
                return Some((node, attr.name().to_string()));
            }
        }
    }
    None
}

// ── The reading of a statement ──────────────────────────────────────────────

/// The static statement `node` writes, an SCE element of [`STATEMENTS`] met
/// where a statement of an algorithm's body is read, held to its rules of
/// form.
pub(crate) fn read(
    node: &roxmltree::Node,
    doc_name: &str,
) -> Result<StaticStmt, Located<ForgeError>> {
    match node.tag_name().name() {
        "fields" => read_walk(node, doc_name),
        "shape" => read_shape(node, doc_name),
        "build" => read_build(node, doc_name),
        "give" => read_give(node, doc_name),
        _ => Err(refused(
            node,
            doc_name,
            "type",
            "an arm stands only in a <sce:shape>, one of the patterns the shape chooses among \
             (docs/adr/0209, D3)",
        )),
    }
}

/// `<sce:fields of item field-type>` (D2).
fn read_walk(node: &roxmltree::Node, doc_name: &str) -> Result<StaticStmt, Located<ForgeError>> {
    if enclosing(node).is_some() {
        return Err(refused(
            node,
            doc_name,
            "of",
            "a walk stands in no other static statement: not in a walk, a build or an arm \
             (docs/adr/0209, D2)",
        ));
    }
    let of = require_attr(node, "of", "<sce:fields>", doc_name)?
        .trim()
        .to_string();
    let item = require_attr(node, "item", "<sce:fields>", doc_name)?
        .trim()
        .to_string();
    let field_type = require_attr(node, "field-type", "<sce:fields>", doc_name)?
        .trim()
        .to_string();
    let root = node.document().root_element();
    if !record_of(node).is_some_and(|parameter| holds_product(&root, &parameter)) {
        return Err(refused(
            node,
            doc_name,
            "of",
            "a parameter of the algorithm's signature declared `$R`, `R` a type parameter of \
             the document that holds `product`: a walk reads a view, never a local, a field \
             or an expression (docs/adr/0209, D2)",
        ));
    }
    declared_once(node, doc_name, "item", &item, &value_names(&root))?;
    declared_once(
        node,
        doc_name,
        "field-type",
        &field_type,
        &type_names(&root),
    )?;
    let body = parse_algorithm_body(node, doc_name)?;
    if body.is_empty() {
        return Err(located(
            node,
            doc_name,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Algorithm,
                what: "statement of a <sce:fields>".into(),
            },
        ));
    }
    if let Some((reader, attr)) = reads(node, &item, true) {
        return Err(refused(
            &reader,
            doc_name,
            &attr,
            format!(
                "the walk's item `{item}` is read only inside an arm of a <sce:shape \
                 of=\"${field_type}\">, where its type is known (docs/adr/0209, D2)"
            ),
        ));
    }
    Ok(StaticStmt::Fields {
        of,
        item,
        field_type,
        body,
    })
}

/// `<sce:shape of>` and its arms (D3), coherence among them.
fn read_shape(node: &roxmltree::Node, doc_name: &str) -> Result<StaticStmt, Located<ForgeError>> {
    let of = require_attr(node, "of", "<sce:shape>", doc_name)?;
    let Some(holder) =
        enclosing(node).filter(|holder| is_sce(holder, "fields") || is_sce(holder, "build"))
    else {
        return Err(refused(
            node,
            doc_name,
            "of",
            "a shape stands in the body of a <sce:fields>, outside every arm, or is the one \
             child of a <sce:build> (docs/adr/0209, D3)",
        ));
    };
    let field_type = holder.attribute("field-type").unwrap_or_default().trim();
    if of.trim().strip_prefix('$') != Some(field_type) {
        return Err(refused(
            node,
            doc_name,
            "of",
            format!(
                "the field type of the <sce:{}> the shape stands in, `${field_type}` \
                 (docs/adr/0209, D3)",
                holder.tag_name().name()
            ),
        ));
    }
    let in_build = is_sce(&holder, "build");
    // Every child is judged below: an arm or a refusal.
    read_ledger::closed(node);
    let mut arms: Vec<(roxmltree::Node, String, ShapeArm)> = Vec::new();
    for child in node.children().filter(roxmltree::Node::is_element) {
        if !is_sce(&child, "when") {
            return Err(unexpected_child(
                &child,
                doc_name,
                "<sce:shape>".to_string(),
                &["when"],
            ));
        }
        let written = child.attribute("type").unwrap_or_default().to_string();
        let arm = read_arm(&child, in_build, doc_name)?;
        arms.push((child, written, arm));
    }
    if arms.is_empty() {
        return Err(located(
            node,
            doc_name,
            ValidationError::EmptyCollection {
                kind: ForgeKind::Algorithm,
                what: "arm of a <sce:shape>".into(),
            },
        ));
    }
    for (at, (second_node, second_written, second)) in arms.iter().enumerate() {
        for (first_node, first_written, first) in &arms[..at] {
            let Some(both) = overlap(&first.pattern, first, &second.pattern, second) else {
                continue;
            };
            return Err(located(
                second_node,
                doc_name,
                ValidationError::ShapeArmsOverlap {
                    first: first_written.clone(),
                    second: second_written.clone(),
                    both,
                },
            )
            .related_to(related_at(
                first_node,
                doc_name,
                RelatedRole::ConflictingUse,
                Some(first_written.clone()),
            )));
        }
    }
    Ok(StaticStmt::Shape {
        of: field_type.to_string(),
        arms: arms.into_iter().map(|(_, _, arm)| arm).collect(),
    })
}

/// Which of an arm's three parts its children have reached: its declarations
/// come first, then its imports, then its statements (D3).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Declarations,
    Imports,
    Statements,
}

/// `<sce:when type>`, an arm of a shape (D3); one of a build's shape where
/// `in_build`, which gives its field exactly once (D4).
fn read_arm(
    node: &roxmltree::Node,
    in_build: bool,
    doc_name: &str,
) -> Result<ShapeArm, Located<ForgeError>> {
    // Every child is judged below: a declaration, an import or a statement.
    read_ledger::closed(node);
    let written = require_attr(node, "type", "<sce:when>", doc_name)?;
    let pattern = WrittenType::read(written.trim())
        .map_err(|refusal| refused(node, doc_name, "type", refusal.rule()))?;
    let root = node.document().root_element();
    let declared = type_names(&root);
    let mut types: Vec<TypeParameter> = Vec::new();
    let mut bounds: Vec<BoundParameter> = Vec::new();
    let mut body = Vec::new();
    let mut part = Part::Declarations;
    for child in node.children().filter(roxmltree::Node::is_element) {
        if child.tag_name().namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        let local = child.tag_name().name();
        match local {
            "type-param" | "bound-param" => {
                if part != Part::Declarations {
                    return Err(refused(
                        &child,
                        doc_name,
                        "name",
                        "an arm declares its variables as its first children, before its \
                         imports and its statements (docs/adr/0209, D3)",
                    ));
                }
                let name = read_name(&child, &format!("<sce:{local}>"), doc_name)?;
                declared_once(&child, doc_name, "name", &name, &declared)?;
                let element = format!("<sce:{local} name=\"{name}\">");
                let in_the_pattern = if local == "type-param" {
                    pattern.type_params().contains(&name.as_str())
                } else {
                    pattern.bound_params().contains(&name.as_str())
                };
                if !in_the_pattern {
                    return Err(refused(
                        &child,
                        doc_name,
                        "name",
                        format!(
                            "a variable of an arm occurs in the arm's pattern, and `${name}` \
                             does not occur in `{}` (docs/adr/0209, D3)",
                            written.trim()
                        ),
                    ));
                }
                let line = line_of(&child);
                if local == "type-param" {
                    let classes = read_classes(&child, &element, doc_name)?;
                    types.push(TypeParameter {
                        name,
                        classes,
                        line,
                    });
                } else {
                    let min = read_min(&child, &element, doc_name)?;
                    bounds.push(BoundParameter { name, min, line });
                }
            }
            "algorithm-param" => {
                return Err(refused(
                    &child,
                    doc_name,
                    "name",
                    "an arm declares no algorithm parameter: its variables are the types and \
                     the bounds its pattern is written over (docs/adr/0209, D3)",
                ));
            }
            "import" => {
                if part == Part::Statements {
                    return Err(refused(
                        &child,
                        doc_name,
                        "as",
                        "an arm's imports follow its declarations and come before its \
                         statements (docs/adr/0209, D3)",
                    ));
                }
                part = Part::Imports;
            }
            _ => {
                part = Part::Statements;
                body.push(parse_algorithm_stmt(&child, doc_name)?);
            }
        }
    }
    if let Some(why) = not_a_pattern(&pattern, &types, &bounds) {
        return Err(refused(
            node,
            doc_name,
            "type",
            format!("{why} (docs/adr/0209, D3)"),
        ));
    }
    let imports = read_arm_imports(node, &root, doc_name)?;
    if in_build {
        let gives = body
            .iter()
            .filter(|statement| matches!(statement, AlgorithmStmt::Static(StaticStmt::Give { .. })))
            .count();
        if gives != 1 {
            return Err(refused(
                node,
                doc_name,
                "type",
                format!(
                    "each arm of a build's shape gives its field exactly once, by one \
                     <sce:give> at the arm's top level, and this arm holds {gives} \
                     (docs/adr/0209, D4)"
                ),
            ));
        }
    }
    Ok(ShapeArm {
        pattern,
        types,
        bounds,
        imports,
        body,
        line: line_of(node),
    })
}

/// Why `pattern` is no pattern over the variables `types` and `bounds` of its
/// arm (D3), or `None` where it is one.
fn not_a_pattern(
    pattern: &WrittenType,
    types: &[TypeParameter],
    bounds: &[BoundParameter],
) -> Option<String> {
    let bracket = |max: &Option<Bound>| -> Option<String> {
        let bound = max.as_ref()?;
        let variable = bound
            .lone_parameter()
            .is_some_and(|name| bounds.iter().any(|variable| variable.name == name));
        let number = bound.expr.is_none() && bound.limit.is_none() && bound.open.is_none();
        if bound.min == 0 && (variable || number) {
            None
        } else {
            Some(
                "the bracket of a pattern is absent, which takes any bound, or a number, or \
                 one bound variable of the arm alone, and states no lower count"
                    .to_string(),
            )
        }
    };
    match pattern {
        TypeOf::Param { name } => {
            (!types.iter().any(|variable| variable.name == *name)).then(|| {
                format!(
                    "`${name}` is no variable of the arm, and a pattern names no parameter of \
                 the document"
                )
            })
        }
        TypeOf::Scalar(SceType::Enum(_))
        | TypeOf::Record { .. }
        | TypeOf::Union { .. }
        | TypeOf::Inductive { .. } => Some(
            "a pattern names no document: an arm is chosen by a type's form and its classes, \
             and a record, a union or an enum is taken by a variable whose classes it holds"
                .to_string(),
        ),
        TypeOf::Scalar(_) | TypeOf::Decimal(_) => None,
        TypeOf::Text { max } | TypeOf::Regexp { max } | TypeOf::Bytes { max } => bracket(max),
        TypeOf::Optional { elem } => not_a_pattern(elem, types, bounds),
        TypeOf::List { elem, max } => not_a_pattern(elem, types, bounds).or_else(|| bracket(max)),
        TypeOf::Map { .. } | TypeOf::Set { .. } => {
            Some("a pattern is no map and no set, which no record's field holds".to_string())
        }
        TypeOf::JsonObject(_) => Some(format!(
            "a pattern is no JSON object of no schema, whose record no algorithm takes ({})",
            crate::forge::value_type::JSON_OBJECT_LANDING
        )),
    }
}

/// The imports `arm` holds (D3), each with the documents its arguments name by
/// an alias of the document's or of the arm's
/// ([`resolve_argument_documents`]). An arm's alias is none of the document's:
/// an instance holds each of an arm's imports beside the document's own. An
/// arm's import is its source, its kind, its alias, the member it names and
/// its arguments, which is what the page of a document writes of it
/// (`crate::forge::pseudo`).
fn read_arm_imports(
    arm: &roxmltree::Node,
    root: &roxmltree::Node,
    doc_name: &str,
) -> Result<Vec<ForgeImport>, Located<ForgeError>> {
    let own = parse_imports(arm, doc_name)?;
    if own.is_empty() {
        return Ok(own);
    }
    if let Some(of_a_codec) = own
        .iter()
        .find(|import| import.embed_dispatch.is_some() || !import.flag_binds.is_empty())
    {
        return Err(Located::new(
            ValidationError::AttributeRuleViolated {
                element: "<sce:import>".into(),
                attr: "as".into(),
                value: of_a_codec.alias.clone(),
                rule: "an import of an arm names a document and passes it arguments, and holds \
                       no <sce:variant-dispatch> and no <sce:flag-bind>, which bind the flags \
                       of a codec and an algorithm has none (docs/adr/0209, D3)"
                    .into(),
            }
            .into(),
            doc_name,
            of_a_codec.line,
            None,
        ));
    }
    let mut all = parse_imports(root, doc_name)?;
    let outer = all.len();
    if let Some(taken) = own
        .iter()
        .find(|import| all.iter().any(|other| other.alias == import.alias))
    {
        return Err(Located::new(
            ValidationError::DuplicateId {
                kind: ForgeKind::Algorithm,
                what: "alias".into(),
                id: taken.alias.clone(),
            }
            .into(),
            doc_name,
            taken.line,
            None,
        ));
    }
    all.extend(own);
    resolve_argument_documents(&mut all, doc_name)?;
    Ok(all.split_off(outer))
}

/// `<sce:build name type field-type>` (D4).
fn read_build(node: &roxmltree::Node, doc_name: &str) -> Result<StaticStmt, Located<ForgeError>> {
    if enclosing(node).is_some() {
        return Err(refused(
            node,
            doc_name,
            "name",
            "a build stands in no other static statement: not in a walk, a build or an arm \
             (docs/adr/0209, D4)",
        ));
    }
    let name = require_attr(node, "name", "<sce:build>", doc_name)?
        .trim()
        .to_string();
    let written = require_attr(node, "type", "<sce:build>", doc_name)?;
    let field_type = require_attr(node, "field-type", "<sce:build>", doc_name)?
        .trim()
        .to_string();
    let root = node.document().root_element();
    let ty = WrittenType::read(written.trim())
        .map_err(|refusal| refused(node, doc_name, "type", refusal.rule()))?;
    let built = match &ty {
        TypeOf::Param { name: parameter } => holds_product(&root, parameter),
        _ => false,
    };
    if !built {
        return Err(refused(
            node,
            doc_name,
            "type",
            "`$R`, `R` a type parameter of the document that holds `product`: a build \
             makes a record by its fields (docs/adr/0209, D4)",
        ));
    }
    declared_once(node, doc_name, "name", &name, &value_names(&root))?;
    declared_once(
        node,
        doc_name,
        "field-type",
        &field_type,
        &type_names(&root),
    )?;
    let mut children = node.children().filter(roxmltree::Node::is_element);
    let one_shape = matches!(
        (children.next(), children.next()),
        (Some(shape), None) if is_sce(&shape, "shape")
    );
    if !one_shape {
        return Err(refused(
            node,
            doc_name,
            "name",
            "the body of a build is one <sce:shape> over its field type and nothing else \
             (docs/adr/0209, D4)",
        ));
    }
    let body = parse_algorithm_body(node, doc_name)?;
    if let Some((reader, attr)) = reads(node, &name, false) {
        return Err(refused(
            &reader,
            doc_name,
            &attr,
            format!(
                "inside a build its record `{name}` is not read: it is a value once every \
                 field is given (docs/adr/0209, D4)"
            ),
        ));
    }
    Ok(StaticStmt::Build {
        name,
        ty,
        field_type,
        body,
    })
}

/// `<sce:give expr>` (D4).
fn read_give(node: &roxmltree::Node, doc_name: &str) -> Result<StaticStmt, Located<ForgeError>> {
    let of_a_build = node
        .parent_element()
        .filter(is_arm)
        .and_then(|arm| enclosing(&arm))
        .and_then(|shape| enclosing(&shape))
        .is_some_and(|holder| is_sce(&holder, "build"));
    if !of_a_build {
        return Err(refused(
            node,
            doc_name,
            "expr",
            "a give stands at the top level of an arm of a <sce:build>'s shape, where it gives \
             the field its value, and nowhere else (docs/adr/0209, D4)",
        ));
    }
    Ok(StaticStmt::Give {
        expr: require_attr(node, "expr", "<sce:give>", doc_name)?,
        expr_spelling: AttributeSpelling::of(node, None, "expr"),
    })
}

// ── Coherence ───────────────────────────────────────────────────────────────

/// What a field's type is at its top: the forms a variable of an arm stands
/// for, by its classes (D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    Uint8,
    Uint16,
    Uint32,
    Uint64,
    Int8,
    Int16,
    Int32,
    Int64,
    Float32,
    Float64,
    Bool,
    Enum,
    Text,
    Bytes,
    Optional,
    List,
    Record,
    Union,
    Decimal,
    Inductive,
}

impl Form {
    /// Every form a field of a record an algorithm takes has: no map and no
    /// set, which no record holds, and no JSON object of no schema, whose
    /// record no algorithm takes (docs/adr/0163, "Amendment (2026-12-25)", A1).
    const ALL: [Form; 20] = [
        Form::Uint8,
        Form::Uint16,
        Form::Uint32,
        Form::Uint64,
        Form::Int8,
        Form::Int16,
        Form::Int32,
        Form::Int64,
        Form::Float32,
        Form::Float64,
        Form::Bool,
        Form::Enum,
        Form::Text,
        Form::Bytes,
        Form::Optional,
        Form::List,
        Form::Record,
        Form::Union,
        Form::Decimal,
        Form::Inductive,
    ];

    /// The form as a refusal names a type of it.
    fn word(self) -> &'static str {
        match self {
            Form::Uint8 => "`uint8`",
            Form::Uint16 => "`uint16`",
            Form::Uint32 => "`uint32`",
            Form::Uint64 => "`uint64`",
            Form::Int8 => "`int8`",
            Form::Int16 => "`int16`",
            Form::Int32 => "`int32`",
            Form::Int64 => "`int64`",
            Form::Float32 => "`float32`",
            Form::Float64 => "`float64`",
            Form::Bool => "`bool`",
            Form::Enum => "an enum",
            Form::Text => "a text",
            Form::Bytes => "a byte string",
            Form::Optional => "an optional value",
            Form::List => "a list",
            Form::Record => "a record",
            Form::Union => "a union",
            Form::Decimal => "a decimal",
            Form::Inductive => "a value of an inductive type",
        }
    }

    fn unsigned(self) -> bool {
        matches!(
            self,
            Form::Uint8 | Form::Uint16 | Form::Uint32 | Form::Uint64
        )
    }

    fn signed(self) -> bool {
        matches!(self, Form::Int8 | Form::Int16 | Form::Int32 | Form::Int64)
    }

    fn float(self) -> bool {
        matches!(self, Form::Float32 | Form::Float64)
    }

    /// Whether some type of the form holds `class`: the predicate of
    /// docs/adr/0166, D2 (`check_once`'s misfit of an argument) read of a
    /// form, a class that hangs on a type's parts (`wire`, `cbor`, a `key`
    /// record) held by the form whose parts may hold it.
    fn may_hold(self, class: TypeClass) -> bool {
        let integer = self.unsigned() || self.signed();
        let scalar = integer || self.float() || matches!(self, Form::Bool | Form::Enum);
        match class {
            TypeClass::Present => self != Form::Optional,
            TypeClass::Wire | TypeClass::Cbor => true,
            TypeClass::Key => {
                integer || matches!(self, Form::Bool | Form::Enum | Form::Text | Form::Record)
            }
            TypeClass::Entry => scalar || self == Form::Text,
            TypeClass::Scalar => scalar,
            TypeClass::Fixed => scalar || matches!(self, Form::Record | Form::Union),
            TypeClass::Record | TypeClass::Product => self == Form::Record,
            TypeClass::Integer => integer,
            TypeClass::Unsigned => self.unsigned(),
            TypeClass::Signed => self.signed(),
            TypeClass::Float => self.float(),
        }
    }

    /// The form of `pattern` at its top, or `None` for a variable, which
    /// stands for several, and for what no pattern writes.
    fn of(pattern: &WrittenType) -> Option<Form> {
        Some(match pattern {
            TypeOf::Scalar(scalar) => match scalar {
                SceType::Uint8 => Form::Uint8,
                SceType::Uint16 => Form::Uint16,
                SceType::Uint32 => Form::Uint32,
                SceType::Uint64 => Form::Uint64,
                SceType::Int8 => Form::Int8,
                SceType::Int16 => Form::Int16,
                SceType::Int32 => Form::Int32,
                SceType::Int64 => Form::Int64,
                SceType::Float32 => Form::Float32,
                SceType::Float64 => Form::Float64,
                SceType::Bool => Form::Bool,
                SceType::String => Form::Text,
                SceType::Bytes => Form::Bytes,
                SceType::Enum(_) => Form::Enum,
            },
            TypeOf::Text { .. } | TypeOf::Regexp { .. } => Form::Text,
            TypeOf::Bytes { .. } => Form::Bytes,
            TypeOf::Optional { .. } => Form::Optional,
            TypeOf::List { .. } => Form::List,
            TypeOf::Record { .. } => Form::Record,
            TypeOf::Union { .. } => Form::Union,
            TypeOf::Decimal(_) => Form::Decimal,
            TypeOf::Inductive { .. } => Form::Inductive,
            TypeOf::Param { .. }
            | TypeOf::Map { .. }
            | TypeOf::Set { .. }
            | TypeOf::JsonObject(_) => return None,
        })
    }
}

/// The forms a type that has `pattern`, written in `arm`, may be at its top:
/// a variable's by its classes, any other pattern's own.
fn forms_of(pattern: &WrittenType, arm: &ShapeArm) -> Vec<Form> {
    let TypeOf::Param { name } = pattern else {
        return Form::of(pattern).into_iter().collect();
    };
    let classes: &[TypeClass] = match arm.types.iter().find(|variable| variable.name == *name) {
        Some(variable) => &variable.classes,
        None => &[],
    };
    Form::ALL
        .into_iter()
        .filter(|form| classes.iter().all(|class| form.may_hold(*class)))
        .collect()
}

/// Whether some number is both bounds (D3): always, unless both are numbers
/// and differ.
fn bounds_meet(first: &Option<Bound>, second: &Option<Bound>) -> bool {
    let number = |bound: &Option<Bound>| {
        bound
            .as_ref()
            .filter(|bound| bound.expr.is_none())
            .map(|bound| bound.max)
    };
    match (number(first), number(second)) {
        (Some(first), Some(second)) => first == second,
        _ => true,
    }
}

/// A type that has both `first`, a pattern of `first_arm`, and `second`, one
/// of `second_arm`, as a refusal names it, or `None` where no type has both
/// (D3). Decided by the patterns alone: a variable stands for the forms its
/// classes admit, two patterns of one constructor overlap where their parts
/// do, and a bound overlaps another unless both are numbers and differ.
fn overlap(
    first: &WrittenType,
    first_arm: &ShapeArm,
    second: &WrittenType,
    second_arm: &ShapeArm,
) -> Option<String> {
    if matches!(first, TypeOf::Param { .. }) || matches!(second, TypeOf::Param { .. }) {
        let admitted = forms_of(second, second_arm);
        let shared = forms_of(first, first_arm)
            .into_iter()
            .find(|form| admitted.contains(form))?;
        return Some(match (first, second) {
            (TypeOf::Param { .. }, TypeOf::Param { .. }) => shared.word().to_string(),
            (TypeOf::Param { .. }, written) | (written, TypeOf::Param { .. }) => {
                format!("`{written}`")
            }
            _ => shared.word().to_string(),
        });
    }
    match (first, second) {
        (TypeOf::Scalar(one), TypeOf::Scalar(other)) => {
            (one == other).then(|| format!("`{first}`"))
        }
        (TypeOf::Decimal(one), TypeOf::Decimal(other)) => {
            (one == other).then(|| format!("`{first}`"))
        }
        (TypeOf::Text { max: one }, TypeOf::Text { max: other })
        | (TypeOf::Regexp { max: one }, TypeOf::Regexp { max: other }) => {
            bounds_meet(one, other).then(|| Form::Text.word().to_string())
        }
        (TypeOf::Bytes { max: one }, TypeOf::Bytes { max: other }) => {
            bounds_meet(one, other).then(|| Form::Bytes.word().to_string())
        }
        (TypeOf::Optional { elem: one }, TypeOf::Optional { elem: other }) => {
            overlap(one, first_arm, other, second_arm)
                .map(|inner| format!("an optional value of {inner}"))
        }
        (
            TypeOf::List {
                elem: one,
                max: one_max,
            },
            TypeOf::List {
                elem: other,
                max: other_max,
            },
        ) => {
            if !bounds_meet(one_max, other_max) {
                return None;
            }
            overlap(one, first_arm, other, second_arm).map(|inner| format!("a list of {inner}"))
        }
        _ => None,
    }
}

// ── Totality ────────────────────────────────────────────────────────────────

/// What the variables of an arm stand for in a type that has the arm's
/// pattern (D3): each type variable's type, in the names of the document that
/// writes the type, and each bound variable's number in this build.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Bindings {
    pub types: BTreeMap<String, WrittenType>,
    pub(crate) bounds: BTreeMap<String, u32>,
}

/// What the variables of `arm` stand for where `ty` has its pattern (D3), or
/// `None` where it has not. `ty` is a field's type as its record's schema
/// writes it, and `holds` says whether a type written there holds a class
/// (docs/adr/0166, D2). A type has a pattern where the two are equal
/// constructor by constructor, a variable standing for the type or the number
/// at its place, the same at each of its places; each type a variable stands
/// for holds every class the variable declares, and each number is at least
/// its `min`.
///
/// Judged where an instance is made, of each field of its record: a field
/// that has the pattern of no arm of a shape is
/// `type-param/field-shape-unmatched`. Coherence ([`overlap`]) has already
/// held that no type has the patterns of two arms.
pub(crate) fn has_pattern(
    arm: &ShapeArm,
    ty: &WrittenType,
    holds: &dyn Fn(&WrittenType, TypeClass) -> bool,
) -> Option<Bindings> {
    let mut bindings = Bindings::default();
    if !matched(&arm.pattern, ty, &mut bindings) {
        return None;
    }
    let classes_held = arm.types.iter().all(|variable| {
        bindings
            .types
            .get(&variable.name)
            .is_some_and(|stands_for| {
                variable
                    .classes
                    .iter()
                    .all(|class| holds(stands_for, *class))
            })
    });
    let counts_held = arm.bounds.iter().all(|variable| {
        bindings
            .bounds
            .get(&variable.name)
            .is_some_and(|number| *number >= variable.min)
    });
    (classes_held && counts_held).then_some(bindings)
}

/// Whether `ty` is `pattern` constructor by constructor, each variable the
/// pattern writes put in `bindings` with what it stands for, and held to what
/// it already stands for where it is written twice.
fn matched(pattern: &WrittenType, ty: &WrittenType, bindings: &mut Bindings) -> bool {
    match (pattern, ty) {
        (TypeOf::Param { name }, _) => match bindings.types.get(name) {
            Some(stands_for) => stands_for == ty,
            None => {
                bindings.types.insert(name.clone(), ty.clone());
                true
            }
        },
        (TypeOf::Scalar(one), TypeOf::Scalar(other)) => one == other,
        (TypeOf::Decimal(one), TypeOf::Decimal(other)) => one == other,
        (TypeOf::Text { max: bracket }, TypeOf::Text { max })
        | (TypeOf::Regexp { max: bracket }, TypeOf::Regexp { max })
        | (TypeOf::Bytes { max: bracket }, TypeOf::Bytes { max }) => {
            bound_matched(bracket, max, bindings)
        }
        (TypeOf::Optional { elem: inner }, TypeOf::Optional { elem }) => {
            matched(inner, elem, bindings)
        }
        (
            TypeOf::List {
                elem: inner,
                max: bracket,
            },
            TypeOf::List { elem, max },
        ) => matched(inner, elem, bindings) && bound_matched(bracket, max, bindings),
        _ => false,
    }
}

/// Whether `max`, the bound a type states, is what `bracket`, a pattern's,
/// takes (D3). A pattern that writes no bracket takes any bound. One that
/// writes a number takes that number, and one that writes a bound variable
/// takes any number, the variable standing for it; neither states a lower
/// count, so neither takes a bound that states one.
fn bound_matched(bracket: &Option<Bound>, max: &Option<Bound>, bindings: &mut Bindings) -> bool {
    let Some(bracket) = bracket else {
        return true;
    };
    let Some(max) = max
        .as_ref()
        .filter(|max| max.min == 0 && max.expr.is_none() && max.open.is_none())
    else {
        return false;
    };
    let number = crate::forge::instance::canonical_bound(max).max;
    match bracket.lone_parameter() {
        Some(name) => match bindings.bounds.get(name) {
            Some(stands_for) => *stands_for == number,
            None => {
                bindings.bounds.insert(name.to_string(), number);
                true
            }
        },
        None => bracket.max == number,
    }
}

// ── The forms ───────────────────────────────────────────────────────────────

/// One edit of a generic's text: the bytes of a range written as a text.
type Edit = (Range<usize>, String);

/// The range of `node`'s start tag in `content`: from its `<` to the first
/// `>` outside a quoted value.
fn start_tag(content: &str, node: &roxmltree::Node) -> Range<usize> {
    let range = node.range();
    let mut quote: Option<u8> = None;
    for (at, byte) in content.as_bytes()[range.clone()].iter().enumerate() {
        match (quote, *byte) {
            (Some(open), written) if written == open => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(*byte),
            (None, b'>') => return range.start..range.start + at + 1,
            (None, _) => {}
        }
    }
    range
}

/// The range of `node`'s end tag in `content`, or `None` for an element
/// written as one empty tag.
fn end_tag(content: &str, node: &roxmltree::Node) -> Option<Range<usize>> {
    let start = start_tag(content, node);
    if content[start.clone()].ends_with("/>") {
        return None;
    }
    let range = node.range();
    let open = content[..range.end].rfind("</")?;
    (open >= start.end).then_some(open..range.end)
}

/// The edit that blanks `range` of `content`, every row kept.
fn blank(content: &str, range: Range<usize>) -> Edit {
    let written = blanked(&content[range.clone()]);
    (range, written)
}

/// The edits that blank the tags of `node` and leave what it holds.
fn blank_tags(content: &str, node: &roxmltree::Node) -> Vec<Edit> {
    let mut edits = vec![blank(content, start_tag(content, node))];
    edits.extend(end_tag(content, node).map(|range| blank(content, range)));
    edits
}

/// The name `node`'s tag is written with in `content`, its prefix included.
fn tag_name<'c>(content: &'c str, node: &roxmltree::Node) -> &'c str {
    let tag = &content[node.range().start + 1..];
    let end = tag
        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .unwrap_or(tag.len());
    &tag[..end]
}

/// The prefix `node`'s tag is written with, its `:` included: what an
/// element a form adds beside it is written with.
fn prefix<'c>(content: &'c str, node: &roxmltree::Node) -> &'c str {
    let name = tag_name(content, node);
    name.find(':').map_or("", |colon| &name[..=colon])
}

/// `node`'s attribute `attr` as `content` writes it, its references kept,
/// on one row and fit to stand between double quotes.
fn raw(content: &str, node: &roxmltree::Node, attr: &str) -> String {
    node.attributes()
        .find(|written| written.namespace().is_none() && written.name() == attr)
        .map_or_else(String::new, |written| {
            content[written.range_value()]
                .replace('\n', " ")
                .replace('"', "&quot;")
        })
}

/// The edit that writes `text` as the first child of `node`, on the row its
/// start tag ends on.
fn first_child(content: &str, node: &roxmltree::Node, text: &str) -> Edit {
    let tag = start_tag(content, node);
    if content[tag.clone()].ends_with("/>") {
        (
            tag.end - 2..tag.end,
            format!(">{text}</{}>", tag_name(content, node)),
        )
    } else {
        (tag.end..tag.end, text.to_string())
    }
}

/// A name `content` does not hold: the local a form writes a give as, and
/// the one an instance writes it as in each copy.
pub(crate) fn fresh_name(content: &str) -> String {
    let mut number = 0usize;
    loop {
        let name = format!("given{number}");
        if !content.contains(&name) {
            return name;
        }
        number += 1;
    }
}

/// `content` with `edits` made, none of which overlaps another. Of two edits
/// at one place the one that replaces text is made before the one that only
/// adds, so what is added stands before what is replaced.
fn apply(content: &str, mut edits: Vec<Edit>) -> String {
    edits.sort_by_key(|(range, _)| (std::cmp::Reverse(range.start), std::cmp::Reverse(range.end)));
    let mut text = content.to_string();
    for (range, written) in edits {
        text.replace_range(range, &written);
    }
    text
}

/// The type the item of a walk is a parameter of in the form of `arm`, whose
/// pattern is written `pattern`: the pattern, and, for one that states the
/// bound of a list, a map, a set or an optional value, the pattern with that
/// bound left out. A field is read where its record holds it, as a parameter
/// reads its argument, and a parameter states an outermost bound of a text or
/// a byte string only (SCE_FORGE.md §4.12): the bound such a pattern states
/// chooses the arm and names its variable, and the form reads the item as of
/// any length.
fn viewed(arm: &roxmltree::Node, pattern: &str) -> String {
    let Some(ty) = arm
        .attribute("type")
        .and_then(|written| WrittenType::read(written).ok())
    else {
        return pattern.to_string();
    };
    if ty.stated_outer_bound().is_none()
        || matches!(
            ty,
            TypeOf::Text { .. } | TypeOf::Regexp { .. } | TypeOf::Bytes { .. }
        )
    {
        return pattern.to_string();
    }
    crate::parser::escape_xml_attribute(&ty.without_outer_bound().as_attr())
}

/// The forms of the generic whose root is `root` and whose text is `content`
/// (D5), the skeleton first and then one per arm in the order the arms are
/// written. Each is the generic's text with ranges blanked and, on rows that
/// already hold a node, text added: every node of the generic that a form
/// keeps stands on its row.
///
/// - Every form: the tags of each walk and each build blanked, and each
///   build's record a parameter of the signature of the build's type.
/// - The skeleton: each shape blanked whole.
/// - An arm's form: every other shape and every other arm of its shape
///   blanked whole; the tags of its shape and its own blanked; its
///   declarations and its imports blanked where they are and written after
///   the document's last declaration; in a walk, the item a parameter of the
///   signature of the pattern's type; in a build, the give a local of the
///   pattern's type initialised from its expression.
pub(crate) fn forms(root: &roxmltree::Node, content: &str) -> Vec<String> {
    let holders: Vec<roxmltree::Node> = root
        .descendants()
        .filter(|node| is_sce(node, "fields") || is_sce(node, "build"))
        .collect();
    let shapes: Vec<roxmltree::Node> = root
        .descendants()
        .filter(|node| is_sce(node, "shape"))
        .collect();
    let signature = root.children().find(|node| is_sce(node, "signature"));
    let last_declaration = root.children().rfind(is_declaration);
    // A document that holds a static statement declares the parameter it
    // reads and holds a signature ([`read`]).
    let (Some(signature), Some(last_declaration)) = (signature, last_declaration) else {
        return Vec::new();
    };
    let hoist_at = last_declaration.range().end;
    let slot = prefix(content, &signature);
    let mut common: Vec<Edit> = Vec::new();
    let mut built = String::new();
    for holder in &holders {
        common.extend(blank_tags(content, holder));
        if is_sce(holder, "build") {
            built.push_str(&format!(
                "<{slot}param name=\"{}\" type=\"{}\"/>",
                raw(content, holder, "name"),
                raw(content, holder, "type")
            ));
        }
    }
    let mut texts = Vec::new();
    let mut skeleton = common.clone();
    skeleton.extend(shapes.iter().map(|shape| blank(content, shape.range())));
    if !built.is_empty() {
        skeleton.push(first_child(content, &signature, &built));
    }
    texts.push(apply(content, skeleton));
    let given = fresh_name(content);
    for (holder, shape, arm) in arms(root) {
        let mut edits = common.clone();
        edits.extend(
            shapes
                .iter()
                .filter(|other| **other != shape)
                .map(|other| blank(content, other.range())),
        );
        edits.extend(blank_tags(content, &shape));
        edits.extend(
            shape
                .children()
                .filter(|other| is_arm(other) && *other != arm)
                .map(|other| blank(content, other.range())),
        );
        edits.extend(blank_tags(content, &arm));
        let mut hoisted = String::new();
        for child in arm
            .children()
            .filter(|child| is_declaration(child) || is_sce(child, "import"))
        {
            hoisted.push(' ');
            hoisted.push_str(&content[child.range()].replace('\n', " "));
            edits.push(blank(content, child.range()));
        }
        if !hoisted.is_empty() {
            edits.push((hoist_at..hoist_at, hoisted));
        }
        let pattern = raw(content, &arm, "type");
        let mut params = built.clone();
        if is_sce(&holder, "fields") {
            params.push_str(&format!(
                "<{slot}param name=\"{}\" type=\"{}\"/>",
                raw(content, &holder, "item"),
                viewed(&arm, &pattern)
            ));
        } else {
            for give in arm.children().filter(|child| is_sce(child, "give")) {
                let range = give.range();
                let rows = content[range.clone()].matches('\n').count();
                edits.push((
                    range,
                    format!(
                        "<{}var name=\"{given}\" type=\"{pattern}\" init=\"{}\"/>{}",
                        prefix(content, &give),
                        raw(content, &give, "expr"),
                        "\n".repeat(rows)
                    ),
                ));
            }
        }
        if !params.is_empty() {
            edits.push(first_child(content, &signature, &params));
        }
        texts.push(apply(content, edits));
    }
    texts
}

/// Each arm of the document whose root is `root` that a form is read of, with
/// the walk or the build it stands in and its shape, in the order of the
/// forms ([`forms`]): the shapes as they are written, and of each its arms.
fn arms<'a, 'input>(root: &roxmltree::Node<'a, 'input>) -> Vec<Arm<'a, 'input>> {
    let mut found = Vec::new();
    for shape in root.descendants().filter(|node| is_sce(node, "shape")) {
        let Some(holder) = enclosing(&shape) else {
            continue;
        };
        for arm in shape.children().filter(is_arm) {
            found.push((holder, shape, arm));
        }
    }
    found
}

/// An arm a form is read of ([`arms`]): the walk or the build it stands in,
/// its shape, and the arm.
type Arm<'a, 'input> = (
    roxmltree::Node<'a, 'input>,
    roxmltree::Node<'a, 'input>,
    roxmltree::Node<'a, 'input>,
);

/// Where the form of `arm`, an arm of the document whose root is `root`,
/// stands among the document's forms ([`forms`]), the skeleton being the
/// first; `None` for a node no form is read of.
pub(crate) fn form_of<'a, 'input>(
    root: &roxmltree::Node<'a, 'input>,
    arm: &roxmltree::Node<'a, 'input>,
) -> Option<usize> {
    arms(root)
        .iter()
        .position(|(_, _, other)| other == arm)
        .map(|at| at + 1)
}

/// An arm of a shape as it was read, with the element that writes it.
pub(crate) type ReadArm<'a, 'input> = (roxmltree::Node<'a, 'input>, ShapeArm);

/// The arms of `shape`, each with the element that writes it, read as the
/// reader of the generic read them ([`read`]), under the label `doc_name`.
pub(crate) fn read_arms<'a, 'input>(
    shape: &roxmltree::Node<'a, 'input>,
    doc_name: &str,
) -> Result<Vec<ReadArm<'a, 'input>>, Located<ForgeError>> {
    let in_build = enclosing(shape).is_some_and(|holder| is_sce(&holder, "build"));
    let mut read = Vec::new();
    for arm in shape.children().filter(is_arm) {
        let model = read_arm(&arm, in_build, doc_name)?;
        read.push((arm, model));
    }
    Ok(read)
}

/// The check once of the generic whose root is `root` and whose text is
/// `content`, one that holds a static statement (D5): each of its [`forms`]
/// read and judged as a generic is, under the generic's own label, so a
/// refusal of a form is the generic's, on the generic's line. What each form
/// read is answered, for the judgement of what its imports pass where the
/// generic's imports are read (`crate::forge::check_once::check_imports`).
pub(crate) fn check(
    root: &roxmltree::Node,
    content: &str,
    label: DocumentLabel<'_>,
) -> Result<Vec<ParsedForge>, Located<ForgeError>> {
    let texts = forms(root, content);
    let _forms = form_scope();
    let mut read = Vec::with_capacity(texts.len());
    for text in texts {
        if let Some(form) = crate::forge::parser::parse_forge_with_imports(&text, label)? {
            read.push(form);
        }
    }
    Ok(read)
}
