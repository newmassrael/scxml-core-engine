// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The kind `inductive` (docs/adr/0164): a recursive group of types declared
//! in one document, and the uses of its members in the documents that import
//! them.
//!
//! The members of a document state a system of equations, each record member
//! the product of its fields' types and each union member the sum of its
//! cases, and a member's name in a field stands for its type. Its meaning is
//! the least solution, so a value of a member is a finite tree (D2). What the
//! document alone decides is asked of it here, by the parser
//! ([`check_document`]): every member's name is its own, every member lies on
//! a cycle of the document, and every member has a finite value. The fewest
//! nodes and the fewest levels a value of each member holds, its least value
//! and its least depth, are the least fixed point of one iteration over the
//! members, each a nonterminal of a grammar whose every production counts its
//! own node (Knuth, "A generalization of Dijkstra's algorithm", Information
//! Processing Letters 6(1), 1977): a smallest tree never holds a member twice
//! on one path, so the iteration settles within one round more than the
//! members it counts.
//!
//! What needs the imported documents is asked where they are read
//! ([`check`], [`check_statechart`]): a union member's cases against its
//! tag's enum, the member an import names, and each use's node bound and
//! depth bound against the least value and the least depth of its member
//! (D3). No backend lowers a member's value yet, and each refuses an inductive
//! document by name ([`document_unlowered`], D13).

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;

use crate::forge::error::{ForgeError, GenerateError, Located, ValidationError};
use crate::forge::model::{
    ForgeDocument, ForgeImport, ForgeKind, InductiveMember, InductiveModel, MemberBody, ParsedForge,
};
use crate::forge::value_type::{
    BoundSlot, GroupBody, GroupMember, ScopedGroup, ScopedMember, TypeOf, TypeScope, ValueType,
};

/// Why a backend does not generate an inductive document or a value of one of
/// its members, as every refusal of one says it (docs/adr/0164, D13).
pub const NOT_LOWERED_YET: &str = "an inductive document declares types of the language, and \
                                   this backend does not lower a value of one yet \
                                   (docs/adr/0164, D13)";

/// The refusal of an inductive document by a backend that does not lower one:
/// the document is read and checked, and generating it is refused by name
/// (`generate/unsupported-feature`), as a union document was before its
/// lowering landed (docs/adr/0092, section 7).
pub fn document_unlowered(m: &InductiveModel) -> GenerateError {
    GenerateError::unsupported_at(
        format!("inductive '{}': {NOT_LOWERED_YET}", m.name),
        m.source_location.clone(),
    )
}

/// What the build computes of one member of an inductive document
/// (docs/adr/0164, D2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberFacts {
    /// The fewest nodes a value of the member holds; `None` when it has no
    /// finite value.
    pub least_nodes: Option<u64>,
    /// The fewest levels a value of the member holds; `None` when it has no
    /// finite value.
    pub least_depth: Option<u64>,
    /// A cycle of the document through the member, by member name, the member
    /// first and last; `None` when it lies on none.
    pub cycle: Option<Vec<String>>,
}

/// Each member's position in `model`, by its name.
fn index_of(model: &InductiveModel) -> BTreeMap<&str, usize> {
    model
        .members
        .iter()
        .enumerate()
        .map(|(i, member)| (member.name.as_str(), i))
        .collect()
}

/// The members a member names inside its document, each once, in the order
/// they are first written: its fields' records and unions at every depth, or
/// its cases' records.
fn named_by(member: &InductiveMember, index: &BTreeMap<&str, usize>) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut note = |name: &str| {
        if let Some(&i) = index.get(name) {
            if !out.contains(&i) {
                out.push(i);
            }
        }
    };
    match &member.body {
        MemberBody::Record { fields } => {
            for field in fields {
                for alias in field
                    .sce_type
                    .record_aliases()
                    .into_iter()
                    .chain(field.sce_type.union_aliases())
                {
                    note(alias);
                }
            }
        }
        MemberBody::Union(union) => {
            for record in union.cases.iter().filter_map(|case| case.record.as_deref()) {
                note(record);
            }
        }
    }
    out
}

/// How many nodes a value of `ty`, a field of a member, holds below the
/// member at the fewest: a member it names directly is a child, a list of
/// members holds at least its lower count of them, and an optional, a map, a
/// set and every type that names no member of the document hold none for
/// certain. `None` where a child it must hold has no finite value. Read with
/// `values` as the least values, it is a member's least value; read with the
/// least depths and [`depth_of`], its least depth.
fn nodes_of(ty: &ValueType, index: &BTreeMap<&str, usize>, values: &[Option<u64>]) -> Option<u64> {
    match ty {
        TypeOf::Record { alias } | TypeOf::Union { alias } => match index.get(alias.as_str()) {
            Some(&i) => values[i],
            None => Some(0),
        },
        TypeOf::List { elem, max } if max.min > 0 => {
            nodes_of(elem, index, values).map(|n| n.saturating_mul(u64::from(max.min)))
        }
        _ => Some(0),
    }
}

/// How many levels below the member a value of `ty`, one of its fields,
/// holds at the fewest: the deepest child it must hold, which a list of at
/// least one member holds as deep as one member.
fn depth_of(ty: &ValueType, index: &BTreeMap<&str, usize>, depths: &[Option<u64>]) -> Option<u64> {
    match ty {
        TypeOf::Record { alias } | TypeOf::Union { alias } => match index.get(alias.as_str()) {
            Some(&i) => depths[i],
            None => Some(0),
        },
        TypeOf::List { elem, max } if max.min > 0 => depth_of(elem, index, depths),
        _ => Some(0),
    }
}

/// A member's least value given the least values of every member: a record
/// its own node and what each field must hold, a union its smallest case. A
/// union's case holds its record in the union's own node (D2), so a case of a
/// record member is as small as that member, and a case of an imported record
/// or of none is the one node.
fn least_nodes(
    member: &InductiveMember,
    index: &BTreeMap<&str, usize>,
    values: &[Option<u64>],
) -> Option<u64> {
    match &member.body {
        MemberBody::Record { fields } => fields.iter().try_fold(1u64, |total, field| {
            Some(total.saturating_add(nodes_of(&field.sce_type, index, values)?))
        }),
        MemberBody::Union(union) => union
            .cases
            .iter()
            .filter_map(
                |case| match case.record.as_deref().and_then(|r| index.get(r)) {
                    Some(&i) => values[i],
                    None => Some(1),
                },
            )
            .min(),
    }
}

/// A member's least depth given the least depths of every member, as
/// [`least_nodes`] reads its least value.
fn least_depth(
    member: &InductiveMember,
    index: &BTreeMap<&str, usize>,
    depths: &[Option<u64>],
) -> Option<u64> {
    match &member.body {
        MemberBody::Record { fields } => fields
            .iter()
            .try_fold(0u64, |deepest, field| {
                Some(deepest.max(depth_of(&field.sce_type, index, depths)?))
            })
            .map(|deepest| deepest.saturating_add(1)),
        MemberBody::Union(union) => union
            .cases
            .iter()
            .filter_map(
                |case| match case.record.as_deref().and_then(|r| index.get(r)) {
                    Some(&i) => depths[i],
                    None => Some(1),
                },
            )
            .min(),
    }
}

/// A shortest cycle of `edges` through `start`, by the members' names, `start`
/// first and last, or `None` when `start` lies on none.
fn cycle_through(
    start: usize,
    edges: &[Vec<usize>],
    model: &InductiveModel,
) -> Option<Vec<String>> {
    let name = |i: usize| model.members[i].name.clone();
    let mut came_from: Vec<Option<usize>> = vec![None; edges.len()];
    let mut queue: VecDeque<usize> = VecDeque::new();
    queue.push_back(start);
    while let Some(at) = queue.pop_front() {
        for &next in &edges[at] {
            if next == start {
                let mut back = vec![at];
                let mut cur = at;
                while let Some(previous) = came_from[cur] {
                    back.push(previous);
                    cur = previous;
                }
                // `back` runs from `at` to `start`, which no member came from.
                back.reverse();
                back.push(start);
                return Some(back.into_iter().map(name).collect());
            }
            if came_from[next].is_none() {
                came_from[next] = Some(at);
                queue.push_back(next);
            }
        }
    }
    None
}

/// The least value, the least depth and a cycle of every member of `model`,
/// in member order (docs/adr/0164, D2).
pub fn facts(model: &InductiveModel) -> Vec<MemberFacts> {
    let index = index_of(model);
    let count = model.members.len();
    let mut values: Vec<Option<u64>> = vec![None; count];
    let mut depths: Vec<Option<u64>> = vec![None; count];
    for _ in 0..=count {
        let next_values: Vec<Option<u64>> = model
            .members
            .iter()
            .map(|member| least_nodes(member, &index, &values))
            .collect();
        let next_depths: Vec<Option<u64>> = model
            .members
            .iter()
            .map(|member| least_depth(member, &index, &depths))
            .collect();
        let settled = next_values == values && next_depths == depths;
        values = next_values;
        depths = next_depths;
        if settled {
            break;
        }
    }
    let edges: Vec<Vec<usize>> = model
        .members
        .iter()
        .map(|member| named_by(member, &index))
        .collect();
    (0..count)
        .map(|i| MemberFacts {
            least_nodes: values[i],
            least_depth: depths[i],
            cycle: cycle_through(i, &edges, model),
        })
        .collect()
}

/// The part of `member` that cannot be filled, as a refusal names it: the
/// first field that must hold a member with no finite value, or every case.
fn unfillable(
    member: &InductiveMember,
    index: &BTreeMap<&str, usize>,
    values: &[Option<u64>],
) -> String {
    match &member.body {
        MemberBody::Record { fields } => fields
            .iter()
            .find(|field| nodes_of(&field.sce_type, index, values).is_none())
            .map_or_else(
                || "a field".to_string(),
                |field| format!("the field '{}'", field.id),
            ),
        MemberBody::Union(_) => "each of its cases".to_string(),
    }
}

/// Refuse what an inductive document alone decides (docs/adr/0164, D2): a
/// member whose name another member or an alias of `imports` has
/// (`inductive/member-name-taken`), a member on no cycle of the document
/// (`inductive/member-not-recursive`), and a member with no finite value
/// (`inductive/uninhabited`), each at the member, in that order. `document`
/// labels the refusals.
pub fn check_document(
    model: &InductiveModel,
    imports: &[String],
    document: &str,
) -> Result<(), Located<ForgeError>> {
    let refuse = |member: &InductiveMember, error: ValidationError| {
        Err(Located::new(
            error.into(),
            document,
            member.source_line,
            None,
        ))
    };
    for (i, member) in model.members.iter().enumerate() {
        let taken_by = if model.members[..i].iter().any(|m| m.name == member.name) {
            Some("another member of the document")
        } else if imports.contains(&member.name) {
            Some("the alias of an import")
        } else {
            None
        };
        if let Some(taken_by) = taken_by {
            return refuse(
                member,
                ValidationError::InductiveMemberNameTaken {
                    document: model.name.clone(),
                    member: member.name.clone(),
                    taken_by: taken_by.to_string(),
                },
            );
        }
    }
    let facts = facts(model);
    for (member, fact) in model.members.iter().zip(&facts) {
        if fact.cycle.is_none() {
            return refuse(
                member,
                ValidationError::InductiveMemberNotRecursive {
                    document: model.name.clone(),
                    member: member.name.clone(),
                },
            );
        }
    }
    let index = index_of(model);
    let values: Vec<Option<u64>> = facts.iter().map(|fact| fact.least_nodes).collect();
    for (member, fact) in model.members.iter().zip(&facts) {
        if fact.least_nodes.is_none() {
            return refuse(
                member,
                ValidationError::InductiveUninhabited {
                    document: model.name.clone(),
                    member: member.name.clone(),
                    field: unfillable(member, &index, &values),
                },
            );
        }
    }
    Ok(())
}

/// The member `name` of the inductive document `model`, read at `path`, as a
/// use of it is judged and a fold meets it ([`ScopedMember`]), its document
/// read in `scope`, the scope the document's own imports name its types in;
/// `None` when the document declares no member of that name. A member the
/// document refuses has no facts to give, and a refused document is no import
/// a scope holds.
pub fn scoped_member(
    path: &Path,
    model: &InductiveModel,
    name: &str,
    scope: TypeScope,
) -> Option<ScopedMember> {
    let at = model
        .members
        .iter()
        .position(|member| member.name == name)?;
    let member = &model.members[at];
    let fact = facts(model).swap_remove(at);
    Some(ScopedMember {
        identity: format!("{}#{name}", crate::forge::stdlib::identity(path)),
        lineage: format!("{}/{name}", model.name),
        sort: member.sort(),
        least_nodes: fact.least_nodes?,
        least_depth: fact.least_depth?,
        cycle: fact.cycle?,
        map_place: map_reached(model, at),
        group: scoped_group(path, model, scope)?,
        at,
    })
}

/// The inductive document `model`, read at `path`, as the folds over a value
/// of one of its members read it ([`ScopedGroup`], docs/adr/0164, D4): each
/// record member's fields, and each union member's cases in its tag enum's
/// order, read in `scope`. `None` when a union member's tag names no enum
/// `scope` holds, which the union's check refuses
/// (`crate::forge::union_check::check_union`).
pub fn scoped_group(path: &Path, model: &InductiveModel, scope: TypeScope) -> Option<ScopedGroup> {
    let mut members = Vec::with_capacity(model.members.len());
    for member in &model.members {
        let body = match &member.body {
            MemberBody::Record { fields } => GroupBody::Record {
                fields: fields
                    .iter()
                    .map(|field| (field.id.clone(), field.sce_type.clone()))
                    .collect(),
            },
            MemberBody::Union(union) => GroupBody::Union {
                tag: union.tag.clone(),
                tag_enum: union.tag_enum.clone(),
                cases: crate::forge::import_source::cases_in_order(
                    union,
                    scope.enums.get(&union.tag_enum)?,
                ),
            },
        };
        members.push(GroupMember {
            name: member.name.clone(),
            body,
        });
    }
    Some(ScopedGroup {
        identity: crate::forge::stdlib::identity(path),
        name: model.name.clone(),
        members,
        scope,
    })
}

/// The first map or set a field of the member at `start` of `model`, or of a
/// member it reaches, holds at any depth, spelled as the field writes it; the
/// members walked in the order they are first named.
fn map_reached(model: &InductiveModel, start: usize) -> Option<String> {
    let index = index_of(model);
    let mut seen = vec![false; model.members.len()];
    let mut queue: VecDeque<usize> = VecDeque::from([start]);
    seen[start] = true;
    while let Some(at) = queue.pop_front() {
        let member = &model.members[at];
        if let MemberBody::Record { fields } = &member.body {
            if let Some(keyed) = fields.iter().find_map(|field| field.sce_type.keyed()) {
                return Some(keyed.to_string());
            }
        }
        for next in named_by(member, &index) {
            if !seen[next] {
                seen[next] = true;
                queue.push_back(next);
            }
        }
    }
    None
}

/// A position of the one type grammar: what a refusal names it by, the type
/// written there and the row it is written on, where the refusal is placed.
pub(crate) type TypedPosition<'a> = (String, &'a ValueType, Option<u32>);

/// Every position `document` holds a value of the one type grammar in, with
/// what a refusal names it by and the row the type is written on: an event
/// schema's fields, a record member's fields, a CBOR codec's entries and a
/// test template's type and parameters. Each but a member's field is a
/// position a wire form holds.
pub(crate) fn typed_positions(document: &ForgeDocument) -> Vec<TypedPosition<'_>> {
    match document {
        ForgeDocument::EventSchema(m) => m
            .fields
            .iter()
            .map(|field| (format!("field '{}'", field.id), &field.sce_type, field.line))
            .collect(),
        ForgeDocument::Inductive(m) => m
            .members
            .iter()
            .flat_map(|member| match &member.body {
                MemberBody::Record { fields } => fields
                    .iter()
                    .map(|field| {
                        (
                            format!("field '{}' of the member '{}'", field.id, member.name),
                            &field.sce_type,
                            field.line,
                        )
                    })
                    .collect(),
                MemberBody::Union(_) => Vec::new(),
            })
            .collect(),
        ForgeDocument::Codec(m) => m
            .cbor_entries
            .iter()
            .map(|entry| (format!("entry '{}'", entry.id), &entry.sce_type, entry.line))
            .collect(),
        ForgeDocument::TestTemplate(m) => std::iter::once((
            format!("test-template '{}'", m.name),
            &m.template_type,
            m.source_location.as_ref().and_then(|at| at.line),
        ))
        .chain(m.parameters.iter().map(|parameter| {
            (
                format!("parameter '{}'", parameter.id),
                &parameter.parameter_type,
                parameter.source_line,
            )
        }))
        .collect(),
        _ => Vec::new(),
    }
}

/// Refuse a use of a member `ty` holds whose bounds leave the type no value
/// (`inductive/bound-below-least-value`), or whose constructor is not its
/// member's (`validation/attribute-rule-violated`), each judged against the
/// members `scope` reads (docs/adr/0164, D3). The bounds are the numbers the
/// build holds, after a build moved them by name. `element` and `line` place
/// the refusal; a use whose alias `scope` holds no member by is the import's
/// to refuse.
pub fn check_uses<B: BoundSlot>(
    element: &str,
    ty: &TypeOf<B>,
    scope: &TypeScope,
    document: &str,
    line: Option<u32>,
) -> Result<(), Located<ForgeError>> {
    let refuse = |error: ValidationError| Err(Located::new(error.into(), document, line, None));
    for used in ty.member_uses() {
        let Some(member) = scope.members.get(used.alias) else {
            continue;
        };
        if member.sort != used.sort {
            return refuse(ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: "sce:type".into(),
                value: ty.to_string(),
                rule: format!(
                    "`{}` names the {} member '{}' of an inductive document, and a use of it \
                     is written `{}:{}[N]` (docs/adr/0164, D3)",
                    used.alias,
                    member.sort.word(),
                    member.lineage,
                    member.sort.word(),
                    used.alias
                ),
            });
        }
        let below = |bound: u32, least: u64, unit: &str| {
            (u64::from(bound) < least).then(|| ValidationError::InductiveBoundBelowLeastValue {
                element: element.to_string(),
                value: ty.to_string(),
                member: member.lineage.clone(),
                unit: unit.to_string(),
                bound,
                least,
            })
        };
        if let Some(error) = below(used.nodes.max, member.least_nodes, "nodes") {
            return refuse(error);
        }
        if let Some(error) = used
            .depth
            .and_then(|depth| below(depth.max, member.least_depth, "levels"))
        {
            return refuse(error);
        }
    }
    Ok(())
}

/// Refuse an import of an inductive document whose `member` names no member
/// of it (`validation/invalid-attribute`, with the members it declares). An
/// import that cannot be read, or reads as another kind, is the import pass's
/// to refuse.
fn check_imports(
    imports: &[ForgeImport],
    base_dir: &Path,
    document: &str,
) -> Result<(), Located<ForgeError>> {
    for import in imports.iter().filter(|i| i.kind == ForgeKind::Inductive) {
        let Some(member) = import.member.as_deref() else {
            continue;
        };
        let Some(ForgeDocument::Inductive(model)) =
            crate::forge::import_source::parse_quietly(base_dir, import).map(|p| p.document)
        else {
            continue;
        };
        if model.member(member).is_none() {
            return Err(Located::new(
                ValidationError::InvalidAttribute {
                    element: format!("<sce:import kind=\"inductive\" src=\"{}\">", import.src),
                    attr: "member".into(),
                    value: member.to_string(),
                    allowed: model.members.iter().map(|m| m.name.clone()).collect(),
                }
                .into(),
                document,
                import.line,
                None,
            ));
        }
    }
    Ok(())
}

/// Refuse what a forge document asks of the inductive documents it imports,
/// and, where it is one, of the documents its own members import
/// (docs/adr/0164, D1 to D3): each union member's cases against its tag's
/// enum, as a union document's are ([`crate::forge::union_check::check_union`]);
/// the member each inductive import names; and each use of a member against
/// its member's least value and least depth. A document that imports no
/// inductive document and is none asks nothing here.
pub fn check(
    parsed: &ParsedForge,
    base_dir: &Path,
    document: &str,
) -> Result<(), Located<ForgeError>> {
    if let ForgeDocument::Inductive(model) = &parsed.document {
        for member in &model.members {
            if let MemberBody::Union(union) = &member.body {
                crate::forge::union_check::check_union(
                    union,
                    &parsed.imports,
                    base_dir,
                    |record| member_field_ids(model, record),
                    document,
                )?;
                // D1: a union member's revision is its tag enum's, and the
                // document's revision is at least each of its members'.
                let Some(tag_enum) = crate::forge::import_source::enum_model_in(
                    &parsed.imports,
                    base_dir,
                    &union.tag_enum,
                ) else {
                    continue;
                };
                let revision = tag_enum.revision.unwrap_or(1);
                if revision > model.revision() {
                    return Err(Located::new(
                        ValidationError::AttributeRuleViolated {
                            element: format!("inductive '{}'", model.name),
                            attr: "sce:revision".into(),
                            value: model.revision().to_string(),
                            rule: format!(
                                "at least the revision of each of its members: the union member \
                                 '{}' is at revision {revision}, its tag enum `{}`'s \
                                 (docs/adr/0164, D1)",
                                member.name, union.tag_enum
                            ),
                        }
                        .into(),
                        document,
                        member.source_line,
                        None,
                    ));
                }
            }
        }
    }
    if !parsed
        .imports
        .iter()
        .any(|i| i.kind == ForgeKind::Inductive)
    {
        return Ok(());
    }
    check_imports(&parsed.imports, base_dir, document)?;
    let scope = crate::forge::import_source::type_scope(&parsed.imports, base_dir);
    let on_the_wire = !matches!(parsed.document, ForgeDocument::Inductive(_));
    for (element, ty, line) in typed_positions(&parsed.document) {
        check_uses(&element, ty, &scope, document, line)?;
        if on_the_wire {
            refuse_map_on_the_wire(&element, ty, &scope, document, line)?;
        }
    }
    Ok(())
}

/// Refuse a use of a member that holds a map or a set, at any depth, where a
/// wire form holds the value (`validation/map-in-wire-position`,
/// docs/adr/0164, D9): no wire form holds a map yet (docs/adr/0108, D7), and a
/// trie is sent, where it must be, as a value of a type without one. `line`
/// places the refusal on the row the type is written on.
fn refuse_map_on_the_wire(
    element: &str,
    ty: &ValueType,
    scope: &TypeScope,
    document: &str,
    line: Option<u32>,
) -> Result<(), Located<ForgeError>> {
    let Some(place) = ty.member_uses().into_iter().find_map(|used| {
        scope
            .members
            .get(used.alias)
            .and_then(|member| member.map_place.clone())
    }) else {
        return Ok(());
    };
    Err(Located::new(
        ValidationError::MapInWirePosition {
            element: element.to_string(),
            attr: "sce:type".to_string(),
            value: ty.to_string(),
            place,
        }
        .into(),
        document,
        line,
        None,
    ))
}

/// The ids of the fields of the record member `record` of `model`, or `None`
/// where `record` names no record member of it: what a union member's case is
/// judged by beside the tag's key.
fn member_field_ids(model: &InductiveModel, record: &str) -> Option<Vec<String>> {
    match &model.member(record)?.body {
        MemberBody::Record { fields } => Some(fields.iter().map(|f| f.id.clone()).collect()),
        MemberBody::Union(_) => None,
    }
}

/// Refuse what a statechart asks of the inductive documents it imports
/// (docs/adr/0164, D3 and D6): the member each import names, read from
/// `base_dir`, and each variable's uses of a member against the members its
/// imports read (`model.imported_type_scope`). `document` labels the
/// refusals.
pub fn check_statechart(
    model: &crate::model::SCXMLModel,
    base_dir: &Path,
    document: &str,
) -> Result<(), Located<ForgeError>> {
    if !model
        .forge_imports
        .iter()
        .any(|i| i.kind == ForgeKind::Inductive)
    {
        return Ok(());
    }
    check_imports(&model.forge_imports, base_dir, document)?;
    for variable in &model.variables {
        let Some(ty) = &variable.value_type else {
            continue;
        };
        let line = variable.source_location.as_ref().and_then(|at| at.line);
        check_uses(
            &format!("<data id=\"{}\">", variable.id),
            ty,
            &model.imported_type_scope,
            document,
            line,
        )?;
    }
    Ok(())
}
