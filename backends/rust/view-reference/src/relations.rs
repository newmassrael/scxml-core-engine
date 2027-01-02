// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A document of relations evaluated from scratch (docs/adr/0151, D5): the
//! perfect model of its rules, the strata in order, each the least fixed point
//! of its rules over the strata before it (Apt, Blair and Walker 1988;
//! Przymusinski 1988), found by applying every rule of the stratum to what is
//! derived until nothing more is.
//!
//! A tuple says `object_type:object_id#relation@subject`, its subject a
//! principal (`subject_type:subject_id`) or a set of them
//! (`subject_type:subject_id#subject_relation`). A viewer is the principal of
//! the type its view names (`person` or `instance`) and of its identity.
//!
//! A tuple whose subject is of the type [`EVERYONE`], its identity the zero or
//! the empty value of its type, names every principal there is
//! (docs/adr/0194, the amendment of 2026-12-27, A3), where the term that reads
//! it admits it. What it derives is a fact of one principal that no viewer is,
//! carried by the rules as any other, and a viewer stands in a relation where
//! it or that principal does. No intersection and no exclusion reads one: the
//! build refuses the document, since neither is a union of facts.

use std::collections::{BTreeMap, BTreeSet};

use crate::eval::EvalError;
use crate::plan::{RelationId, Relations, Rewrite, Term};
use crate::value::Value;

/// A principal: its type and its identity.
type Principal = (String, Value);

/// The type of the subject that is every principal there is.
pub const EVERYONE: &str = "everyone";

/// Every principal there is, as a fact names it.
fn everyone() -> Principal {
    (EVERYONE.to_string(), Value::Absent)
}

/// Whether `id` is the identity `everyone` is written with: the zero or the
/// empty value of its type.
fn is_blank(id: &Value) -> bool {
    match id {
        Value::Int(number) => *number == 0,
        Value::Text(text) => text.is_empty(),
        Value::Bytes(bytes) => bytes.is_empty(),
        Value::Absent
        | Value::Bool(_)
        | Value::F32(_)
        | Value::F64(_)
        | Value::Decimal { .. }
        | Value::List(_)
        | Value::Record(_) => false,
    }
}

/// What one relation derives: each object, by its identity, with a principal
/// that stands in the relation to it.
type Pairs = BTreeSet<(Value, Principal)>;

/// One relation tuple.
#[derive(Debug, Clone)]
struct Tuple {
    object_type: String,
    object_id: Value,
    relation: String,
    subject_type: String,
    subject_id: Value,
    subject_relation: String,
}

/// The relations a document derives from its tuples.
#[derive(Debug, Clone, Default)]
pub struct Derived {
    relations: BTreeMap<RelationId, Pairs>,
}

impl Derived {
    /// Whether the principal `(viewer_type, viewer)`, or every principal there
    /// is, stands in the relation `relation` to the object
    /// `object_type:object`.
    pub fn stands(
        &self,
        viewer_type: &str,
        viewer: &Value,
        object_type: &str,
        object: &Value,
        relation: &str,
    ) -> bool {
        let id = RelationId {
            object: object_type.to_string(),
            name: relation.to_string(),
        };
        self.relations.get(&id).is_some_and(|pairs| {
            pairs.contains(&(object.clone(), (viewer_type.to_string(), viewer.clone())))
                || pairs.contains(&(object.clone(), everyone()))
        })
    }
}

/// A field of a tuple that names a type or a relation: a text, or a value of an
/// enum by the name of its variant.
fn text(plan: &Relations, tuple: &Value, field: &str) -> Result<String, EvalError> {
    match tuple.field(field) {
        Value::Text(text) => Ok(text),
        Value::Int(number) => plan
            .names
            .get(field)
            .and_then(|names| names.get(&number))
            .cloned()
            .ok_or_else(|| {
                EvalError(format!(
                    "the field {field} of a relation tuple is {number}, which names no variant \
                     of its enum"
                ))
            }),
        other => Err(EvalError(format!(
            "the field {field} of a relation tuple is {other:?}, which names no type or relation"
        ))),
    }
}

/// Derive every relation of `plan` from the rows of its table of tuples, each
/// a record of `key`, the tuple.
pub fn derive(plan: &Relations, rows: &[Value]) -> Result<Derived, EvalError> {
    let tuples = rows
        .iter()
        .map(|row| {
            let tuple = row.field("key");
            Ok(Tuple {
                object_type: text(plan, &tuple, "object_type")?,
                object_id: tuple.field("object_id"),
                relation: text(plan, &tuple, "relation")?,
                subject_type: text(plan, &tuple, "subject_type")?,
                subject_id: tuple.field("subject_id"),
                subject_relation: text(plan, &tuple, "subject_relation")?,
            })
        })
        .collect::<Result<Vec<Tuple>, EvalError>>()?;
    let mut derived = Derived::default();
    for rule in &plan.rules {
        derived.relations.insert(rule.id.clone(), Pairs::new());
    }
    for stratum in &plan.strata {
        loop {
            let mut grew = false;
            for id in stratum {
                let rule = plan
                    .rules
                    .iter()
                    .find(|rule| rule.id == *id)
                    .ok_or_else(|| EvalError(format!("the stratum names {id:?}, no relation")))?;
                let pairs = rewrite(&rule.id, &rule.rewrite, &tuples, &derived);
                if derived.relations.get(id) != Some(&pairs) {
                    derived.relations.insert(id.clone(), pairs);
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
    }
    Ok(derived)
}

/// What `rewrite` derives of the relation `id` from `tuples` and what is
/// derived so far.
fn rewrite(id: &RelationId, rewrite: &Rewrite, tuples: &[Tuple], derived: &Derived) -> Pairs {
    let mut terms = rewrite.terms.iter().map(|t| term(id, t, tuples, derived));
    let combined = if rewrite.intersect {
        match terms.next() {
            None => Pairs::new(),
            Some(first) => terms.fold(first, |kept, next| {
                kept.intersection(&next).cloned().collect()
            }),
        }
    } else {
        terms.fold(Pairs::new(), |mut all, next| {
            all.extend(next);
            all
        })
    };
    match &rewrite.excluded {
        None => combined,
        Some(excluded) => {
            let taken = self::rewrite(id, excluded, tuples, derived);
            combined.difference(&taken).cloned().collect()
        }
    }
}

/// The pairs `relation` of the objects of `object_type` holds so far.
fn held<'d>(derived: &'d Derived, object_type: &str, relation: &str) -> Option<&'d Pairs> {
    derived.relations.get(&RelationId {
        object: object_type.to_string(),
        name: relation.to_string(),
    })
}

fn term(id: &RelationId, term: &Term, tuples: &[Tuple], derived: &Derived) -> Pairs {
    let mut pairs = Pairs::new();
    match term {
        Term::All(inner) => return rewrite(id, inner, tuples, derived),
        Term::Direct {
            subjects,
            everyone: admitted,
        } => {
            for t in tuples
                .iter()
                .filter(|t| t.object_type == id.object && t.relation == id.name)
            {
                if t.subject_relation.is_empty() {
                    if t.subject_type != EVERYONE {
                        pairs.insert((
                            t.object_id.clone(),
                            (t.subject_type.clone(), t.subject_id.clone()),
                        ));
                    } else if *admitted && is_blank(&t.subject_id) {
                        pairs.insert((t.object_id.clone(), everyone()));
                    }
                    continue;
                }
                let named = subjects
                    .iter()
                    .any(|s| s.object == t.subject_type && s.name == t.subject_relation);
                if !named {
                    continue;
                }
                if let Some(set) = held(derived, &t.subject_type, &t.subject_relation) {
                    for (object, principal) in set {
                        if *object == t.subject_id {
                            pairs.insert((t.object_id.clone(), principal.clone()));
                        }
                    }
                }
            }
        }
        Term::Computed { relation } => {
            if let Some(set) = held(derived, &id.object, relation) {
                pairs.extend(set.iter().cloned());
            }
        }
        Term::Through { relation, then } => {
            for t in tuples.iter().filter(|t| {
                t.object_type == id.object
                    && t.relation == *relation
                    && t.subject_relation.is_empty()
            }) {
                if let Some(set) = held(derived, &t.subject_type, then) {
                    for (object, principal) in set {
                        if *object == t.subject_id {
                            pairs.insert((t.object_id.clone(), principal.clone()));
                        }
                    }
                }
            }
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Rule;

    fn id(object: &str, name: &str) -> RelationId {
        RelationId {
            object: object.into(),
            name: name.into(),
        }
    }

    fn tuple(object: (&str, i128), relation: &str, subject: (&str, i128), set: &str) -> Value {
        Value::Record(vec![(
            "key".into(),
            Value::Record(vec![
                ("object_type".into(), Value::Text(object.0.into())),
                ("object_id".into(), Value::Int(object.1)),
                ("relation".into(), Value::Text(relation.into())),
                ("subject_type".into(), Value::Text(subject.0.into())),
                ("subject_id".into(), Value::Int(subject.1)),
                ("subject_relation".into(), Value::Text(set.into())),
            ]),
        )])
    }

    fn union(terms: Vec<Term>) -> Rewrite {
        Rewrite {
            intersect: false,
            terms,
            excluded: None,
        }
    }

    /// The subjects of a relation's own tuples, no set of them and not everyone.
    fn direct() -> Term {
        Term::Direct {
            subjects: vec![],
            everyone: false,
        }
    }

    /// `product#open` admits everyone, `product#owner` does not, and an asset is
    /// read by whom its product is open to, its owner, or a member of a group.
    #[test]
    fn everyone_is_carried_by_the_rules_and_only_from_where_it_is_admitted() {
        let member = id("group", "member");
        let plan = Relations {
            tuples: "tuples".into(),
            record: "Tuple".into(),
            names: BTreeMap::new(),
            rules: vec![
                Rule {
                    id: member.clone(),
                    rewrite: union(vec![Term::Direct {
                        subjects: vec![],
                        everyone: true,
                    }]),
                },
                Rule {
                    id: id("product", "open"),
                    rewrite: union(vec![Term::Direct {
                        subjects: vec![],
                        everyone: true,
                    }]),
                },
                Rule {
                    id: id("product", "owner"),
                    rewrite: union(vec![direct()]),
                },
                Rule {
                    id: id("asset", "product"),
                    rewrite: union(vec![direct()]),
                },
                Rule {
                    id: id("asset", "reader"),
                    rewrite: union(vec![
                        Term::Direct {
                            subjects: vec![member.clone()],
                            everyone: false,
                        },
                        Term::Through {
                            relation: "product".into(),
                            then: "open".into(),
                        },
                        Term::Through {
                            relation: "product".into(),
                            then: "owner".into(),
                        },
                    ]),
                },
            ],
            strata: vec![vec![
                member,
                id("product", "open"),
                id("product", "owner"),
                id("asset", "product"),
                id("asset", "reader"),
            ]],
        };
        let rows = vec![
            // Product 5 is open; product 6 says it is owned by everyone, which its
            // rule does not admit; product 7 is open to an identity that is not the
            // blank one, which names nobody.
            tuple(("product", 5), "open", ("everyone", 0), ""),
            tuple(("product", 6), "owner", ("everyone", 0), ""),
            tuple(("product", 7), "open", ("everyone", 3), ""),
            tuple(("asset", 1), "product", ("product", 5), ""),
            tuple(("asset", 2), "product", ("product", 6), ""),
            tuple(("asset", 3), "product", ("product", 7), ""),
            // Asset 4 is read by one person alone, asset 5 names everyone where its
            // own rule does not, and asset 6 by a group everyone is a member of.
            tuple(("asset", 4), "reader", ("person", 7), ""),
            tuple(("asset", 5), "reader", ("everyone", 0), ""),
            tuple(("group", 1), "member", ("everyone", 0), ""),
            tuple(("asset", 6), "reader", ("group", 1), "member"),
        ];
        let derived = derive(&plan, &rows).expect("the relations derive");
        let read = |kind: &str, who: i128| -> Vec<i128> {
            (1..=6)
                .filter(|asset| {
                    derived.stands(
                        kind,
                        &Value::Int(who),
                        "asset",
                        &Value::Int(*asset),
                        "reader",
                    )
                })
                .collect()
        };
        assert_eq!(read("person", 7), [1, 4, 6]);
        assert_eq!(read("person", 8), [1, 6], "a person no tuple names");
        assert_eq!(read("license", 7), [1, 6], "whatever its kind");
    }

    #[test]
    fn nested_groups_a_parent_and_an_exclusion_are_derived() {
        let member = id("group", "member");
        let viewer = id("project", "viewer");
        let plan = Relations {
            tuples: "tuples".into(),
            record: "Tuple".into(),
            names: BTreeMap::new(),
            rules: vec![
                Rule {
                    id: member.clone(),
                    rewrite: union(vec![Term::Direct {
                        subjects: vec![member.clone()],
                        everyone: false,
                    }]),
                },
                Rule {
                    id: id("project", "parent"),
                    rewrite: union(vec![direct()]),
                },
                Rule {
                    id: id("project", "banned"),
                    rewrite: union(vec![direct()]),
                },
                Rule {
                    id: viewer.clone(),
                    rewrite: Rewrite {
                        intersect: false,
                        terms: vec![
                            Term::Direct {
                                subjects: vec![member.clone()],
                                everyone: false,
                            },
                            Term::Through {
                                relation: "parent".into(),
                                then: "viewer".into(),
                            },
                        ],
                        excluded: Some(Box::new(union(vec![Term::Computed {
                            relation: "banned".into(),
                        }]))),
                    },
                },
            ],
            strata: vec![
                vec![
                    member.clone(),
                    id("project", "parent"),
                    id("project", "banned"),
                ],
                vec![viewer.clone()],
            ],
        };
        let rows = vec![
            // Ann is in group 2, group 2 in group 1, and group 1 views project 10.
            tuple(("group", 2), "member", ("person", 7), ""),
            tuple(("group", 1), "member", ("group", 2), "member"),
            tuple(("project", 10), "viewer", ("group", 1), "member"),
            // Project 11's parent is 10; Ann is banned from 12, whose parent is 10.
            tuple(("project", 11), "parent", ("project", 10), ""),
            tuple(("project", 12), "parent", ("project", 10), ""),
            tuple(("project", 12), "banned", ("person", 7), ""),
        ];
        let derived = derive(&plan, &rows).expect("the relations derive");
        let ann = Value::Int(7);
        for (project, stands) in [(10, true), (11, true), (12, false), (13, false)] {
            assert_eq!(
                derived.stands("person", &ann, "project", &Value::Int(project), "viewer"),
                stands,
                "project {project}"
            );
        }
    }
}
