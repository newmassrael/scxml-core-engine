// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The plan of a view in the reference evaluator's form (docs/adr/0151, D11):
//! each expression as the tree the build typed, lowered where the build reads
//! the document, and the plan itself lowered one operator for one, each table,
//! type and relation as `sce_view_reference::plan` names it. `sce-codegen view
//! eval` answers a view by the evaluator over this form, and the build's check
//! of a plan holds it to the evaluator's own rule ([`ViewPlan::verify`]).
//!
//! An expression is lowered from its typed tree, so the evaluator reads no text
//! and types nothing: a literal is a value of its type, an enum's variant its
//! declared number (docs/adr/0047), `x.value` of an optional value proven
//! present the value itself, a shift and a ring operation of the width of their
//! type, and a value stored in a floating place a number of that place's
//! format. An operation of decimals is lowered from the steps the build settles
//! it into (docs/adr/0162, D5), each literal, operand and place at its own type,
//! so the evaluator decides no scale. A call, an index read and a construct of the
//! algorithm kind are nothing a view's expressions hold, and refused by name.

use std::collections::BTreeMap;

use sce_view_reference::expr::{BinaryOp, Expr, LatticeOp, RingOp, RoundOp, ShiftOp, UnaryOp};
use sce_view_reference::float::Format;
use sce_view_reference::plan as reference;
use sce_view_reference::plan::Summed;
use sce_view_reference::types::{Records, Type};
use sce_view_reference::Value;

use super::plan::{
    Accumulator, Operator, ParameterRole, PlanAggregate, PlanBody, PlanExpr, PlanOrderKey,
    PlanVisibility, QueryPlan, RelationsPlan, SeekOp, TableSource, ViewPlan,
};
use crate::forge::expr::decimal::{DecimalOp, ROUNDINGS};
use crate::forge::expr::decimal_lowering::{self, Step};
use crate::forge::expr::{self, BinOp, CheckedOp, ExprKind, TypedExpr};
use crate::forge::model::{
    parse_int_literal, RelationRewrite, RewriteCombine, RewriteTerm, ViewJoinKind, ViewerOf,
};
use crate::forge::ring_ops::{self, OverflowRule, TotalOp};
use crate::forge::types::InferredType;
use crate::forge::value_type::{DecimalType, TypeScope};

/// The tree of the expression `tree`, written `text`, typed in a scope whose
/// enums `types` holds, and stored in a place of the type `place` where it is
/// stored.
pub(super) fn expr(
    tree: &TypedExpr,
    text: &str,
    types: &TypeScope,
    place: Option<InferredType>,
) -> Result<Expr, String> {
    let tree = &decimal_lowering::settled(tree, place, text).map_err(|why| why.to_string())?;
    let lowered = node(tree, types)?;
    Ok(match place {
        Some(InferredType::Float { bits }) if tree.ty != (InferredType::Float { bits }) => {
            Expr::Float {
                bits,
                operand: Box::new(lowered),
            }
        }
        _ => lowered,
    })
}

/// The width and the sign of an integer of the type `ty`.
fn integer(ty: InferredType, text: &str) -> Result<(bool, u8), String> {
    match ty {
        InferredType::Int { signed, bits } => Ok((signed, bits)),
        other => Err(format!(
            "`{text}` operates on {}, which is no integer of a width",
            other.describe()
        )),
    }
}

fn node(tree: &TypedExpr, types: &TypeScope) -> Result<Expr, String> {
    let literal = |value: Value| Ok(Expr::Literal { value });
    let boxed = |inner: &TypedExpr| node(inner, types).map(Box::new);
    match &tree.kind {
        ExprKind::NumberLit(text) => number(text, tree.ty).map(|value| Expr::Literal { value }),
        ExprKind::StringLit { value } => literal(Value::Text(value.clone())),
        ExprKind::BytesLit { bytes } => literal(Value::Bytes(bytes.clone())),
        ExprKind::BoolLit(b) => literal(Value::Bool(*b)),
        ExprKind::NullLit => literal(Value::Absent),
        ExprKind::Ident(name) => Ok(Expr::name(name)),
        ExprKind::Member { object, property } => {
            if property == "value" && object.ty.is_optional() {
                return node(object, types);
            }
            let path = expr::dotted_path(tree)
                .ok_or_else(|| format!("the member `{property}` is read of no name"))?;
            // `Phase.open`, a variant of an enum the document imports: its
            // declared number.
            let variant = path.split_once('.').and_then(|(alias, variant)| {
                types
                    .enums
                    .get(alias)?
                    .variants
                    .iter()
                    .find(|v| v.name == variant)
            });
            match variant {
                Some(declared) => literal(Value::Int(declared.value)),
                None => Ok(Expr::name(&path)),
            }
        }
        ExprKind::Unary { op, operand } => Ok(Expr::Unary {
            op: match op {
                expr::UnaryOp::Neg => UnaryOp::Neg,
                expr::UnaryOp::Pos => UnaryOp::Pos,
                expr::UnaryOp::Not => UnaryOp::Not,
                expr::UnaryOp::BitNot => UnaryOp::BitNot,
            },
            operand: boxed(operand)?,
        }),
        ExprKind::Binary { op, left, right } => match binary(*op) {
            Ok(op) => Ok(Expr::Binary {
                op,
                left: boxed(left)?,
                right: boxed(right)?,
            }),
            Err(shift) => {
                let (signed, bits) = integer(left.ty, op_text(shift))?;
                Ok(Expr::Shift {
                    op: shift,
                    signed,
                    bits,
                    left: boxed(left)?,
                    right: boxed(right)?,
                })
            }
        },
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => Ok(Expr::Conditional {
            condition: boxed(condition)?,
            consequent: boxed(consequent)?,
            alternate: boxed(alternate)?,
        }),
        ExprKind::Total {
            op: TotalOp::Ring(op, rule),
            left,
            right,
        } => {
            let (signed, bits) = integer(tree.ty, op.helper())?;
            Ok(Expr::Ring {
                op: ring(*op),
                saturating: *rule == OverflowRule::Saturating,
                signed,
                bits,
                left: boxed(left)?,
                right: right.as_deref().map(boxed).transpose()?,
            })
        }
        // The greater or the lesser of two integers of one type, which is one
        // of them: no width to carry.
        ExprKind::Total {
            op: TotalOp::Lattice(op),
            left,
            right,
        } => {
            let right = right
                .as_deref()
                .ok_or_else(|| format!("the operation {} has one operand", op.helper()))?;
            Ok(Expr::Lattice {
                op: match op {
                    ring_ops::LatticeOp::Max => LatticeOp::Max,
                    ring_ops::LatticeOp::Min => LatticeOp::Min,
                },
                left: boxed(left)?,
                right: boxed(right)?,
            })
        }
        ExprKind::Decimal {
            op: DecimalOp::Settled(of, _),
            operands,
        } => step(*of, operands, tree.ty, types),
        ExprKind::Decimal { op, .. } => Err(format!(
            "{} of a decimal, which was not settled into its steps",
            op.name()
        )),
        ExprKind::Checked {
            op, left, right, ..
        } => {
            let operand = |side: &Option<Box<TypedExpr>>| {
                side.as_deref()
                    .ok_or_else(|| format!("the operation {} has one operand", op.helper()))
                    .and_then(boxed)
            };
            match op {
                CheckedOp::Narrow => node(left, types),
                CheckedOp::Neg => Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    operand: boxed(left)?,
                }),
                CheckedOp::Add
                | CheckedOp::Sub
                | CheckedOp::Mul
                | CheckedOp::Div
                | CheckedOp::Rem => Ok(Expr::Binary {
                    op: match op {
                        CheckedOp::Add => BinaryOp::Add,
                        CheckedOp::Sub => BinaryOp::Sub,
                        CheckedOp::Mul => BinaryOp::Mul,
                        CheckedOp::Div => BinaryOp::Div,
                        _ => BinaryOp::Rem,
                    },
                    left: boxed(left)?,
                    right: operand(right)?,
                }),
                CheckedOp::Shl | CheckedOp::Shr | CheckedOp::UShr => {
                    let shift = match op {
                        CheckedOp::Shl => ShiftOp::Shl,
                        CheckedOp::Shr => ShiftOp::Shr,
                        _ => ShiftOp::UShr,
                    };
                    let (signed, bits) = integer(tree.ty, op.helper())?;
                    Ok(Expr::Shift {
                        op: shift,
                        signed,
                        bits,
                        left: boxed(left)?,
                        right: operand(right)?,
                    })
                }
                CheckedOp::Index => Err("an index read, which may miss its list".to_string()),
            }
        }
        ExprKind::Call { .. } => {
            Err("a call: a view's expressions call no function the evaluator holds".to_string())
        }
        ExprKind::Index { .. } => Err("an index read, which may miss its list".to_string()),
        ExprKind::Raw(_) | ExprKind::BytesView { .. } => {
            Err("a construct of the algorithm kind, which a view's expressions hold none of".into())
        }
    }
}

/// The step `of` of a decimal's computation over `operands`, its result of the
/// type `ty` (docs/adr/0162, D5).
fn step(
    of: Step,
    operands: &[TypedExpr],
    ty: InferredType,
    types: &TypeScope,
) -> Result<Expr, String> {
    let operand = |at: usize| {
        operands
            .get(at)
            .ok_or_else(|| format!("the decimal step {} lacks an operand", of.name()))
            .and_then(|operand| node(operand, types))
            .map(Box::new)
    };
    let made = || match ty.unwrap_optional().strip_quantity() {
        InferredType::Decimal(ty) => Ok(ty),
        other => Err(format!(
            "the decimal step {} makes {}, which is no decimal",
            of.name(),
            other.describe()
        )),
    };
    let binary = |op: BinaryOp| {
        Ok(Expr::Binary {
            op,
            left: operand(0)?,
            right: operand(1)?,
        })
    };
    let float = |bits: u8| {
        Ok(Expr::Float {
            bits,
            operand: operand(0)?,
        })
    };
    let round = |op: RoundOp, pair: bool| {
        let made: DecimalType = made()?;
        Ok(Expr::Round {
            op,
            precision: made.precision(),
            scale: made.scale(),
            mode: operand(if pair { 2 } else { 1 })?,
            left: operand(0)?,
            right: if pair { Some(operand(1)?) } else { None },
        })
    };
    match of {
        Step::Literal(coefficient) => Ok(Expr::Literal {
            value: Value::Decimal {
                coefficient,
                scale: made()?.scale(),
            },
        }),
        Step::Mode(at) => Ok(Expr::Literal {
            value: Value::Int(ROUNDINGS[at].1),
        }),
        Step::ModeOf => operand(0).map(|mode| *mode),
        Step::Store | Step::FromInteger => {
            let made = made()?;
            Ok(Expr::Decimal {
                precision: made.precision(),
                scale: made.scale(),
                operand: operand(0)?,
            })
        }
        Step::ToInteger => Ok(Expr::Integer {
            operand: operand(0)?,
        }),
        Step::Negate => Ok(Expr::Unary {
            op: UnaryOp::Neg,
            operand: operand(0)?,
        }),
        Step::Sum => binary(BinaryOp::Add),
        Step::Difference => binary(BinaryOp::Sub),
        Step::Product => binary(BinaryOp::Mul),
        Step::Compare(op) => match self::binary(op) {
            Ok(op) => binary(op),
            Err(_) => Err("a shift of a decimal, which no expression holds".to_string()),
        },
        // Equality is of the numbers and of their absence alike: an absent
        // value is one value.
        Step::Same { equal: true } => binary(BinaryOp::Eq),
        Step::Same { equal: false } => binary(BinaryOp::Ne),
        Step::ToFloat64 => float(64),
        Step::ToFloat32 => float(32),
        Step::Quantize => round(RoundOp::Quantize, false),
        Step::ToDecimal => round(RoundOp::OfFloat, false),
        Step::RoundingProduct => round(RoundOp::Product, true),
        Step::RoundingQuotient => round(RoundOp::Quotient, true),
    }
}

/// The literal `text` of the type `ty`.
fn number(text: &str, ty: InferredType) -> Result<Value, String> {
    let real = |text: &str| {
        text.trim()
            .parse::<f64>()
            .map_err(|_| format!("the literal {text} is no number"))
    };
    match ty {
        InferredType::Float { bits: 32 } => real(text).map(|x| Value::f32(x as f32)),
        InferredType::Float { .. } | InferredType::UntypedFloat => real(text).map(Value::f64),
        _ => match parse_int_literal(text.trim()) {
            Some(n) => Ok(Value::Int(n)),
            None => real(text).map(Value::f64),
        },
    }
}

fn op_text(op: ShiftOp) -> &'static str {
    match op {
        ShiftOp::Shl => "<<",
        ShiftOp::Shr => ">>",
        ShiftOp::UShr => ">>>",
    }
}

/// The operator `op`, or the shift it is, which is lowered with the width of
/// its type.
fn binary(op: BinOp) -> Result<BinaryOp, ShiftOp> {
    Ok(match op {
        BinOp::Add => BinaryOp::Add,
        BinOp::Sub => BinaryOp::Sub,
        BinOp::Mul => BinaryOp::Mul,
        BinOp::Div => BinaryOp::Div,
        BinOp::Mod => BinaryOp::Rem,
        BinOp::StrictEq => BinaryOp::Eq,
        BinOp::StrictNeq => BinaryOp::Ne,
        BinOp::Lt => BinaryOp::Lt,
        BinOp::Gt => BinaryOp::Gt,
        BinOp::LtEq => BinaryOp::Le,
        BinOp::GtEq => BinaryOp::Ge,
        BinOp::And => BinaryOp::And,
        BinOp::Or => BinaryOp::Or,
        BinOp::BitAnd => BinaryOp::BitAnd,
        BinOp::BitOr => BinaryOp::BitOr,
        BinOp::BitXor => BinaryOp::BitXor,
        BinOp::Coalesce => BinaryOp::Coalesce,
        BinOp::Shl => return Err(ShiftOp::Shl),
        BinOp::Shr => return Err(ShiftOp::Shr),
        BinOp::UShr => return Err(ShiftOp::UShr),
    })
}

fn ring(op: ring_ops::RingOp) -> RingOp {
    match op {
        ring_ops::RingOp::Add => RingOp::Add,
        ring_ops::RingOp::Sub => RingOp::Sub,
        ring_ops::RingOp::Mul => RingOp::Mul,
        ring_ops::RingOp::Neg => RingOp::Neg,
    }
}

/// The plan `view` in the reference evaluator's form.
pub fn plan(view: &ViewPlan) -> Result<reference::Plan, String> {
    let mut records: Records = BTreeMap::new();
    for (alias, fields) in &view.records {
        let fields = fields
            .iter()
            .map(|column| Ok((column.name.clone(), Type::parse(&column.ty)?)))
            .collect::<Result<Vec<(String, Type)>, String>>()?;
        records.insert(alias.clone(), fields);
    }
    let reads = view
        .reads
        .iter()
        .map(|read| Ok((read.alias.clone(), plan(&read.plan)?)))
        .collect::<Result<Vec<(String, reference::Plan)>, String>>()?;
    let body = match &view.body {
        PlanBody::Query(query) => reference::Body::Query(Box::new(self::query(query, &records)?)),
        PlanBody::Relations(relations) => reference::Body::Relations(self::relations(relations)),
    };
    Ok(reference::Plan {
        view: view.view.clone(),
        viewer: view.viewer.as_ref().map(|viewer| match viewer {
            ViewerOf::Person | ViewerOf::Instance => {
                reference::Viewer::Of(viewer.as_attr().to_string())
            }
            ViewerOf::Principal { kinds } => reference::Viewer::Principal {
                kinds: kinds.clone(),
            },
        }),
        records,
        reads,
        body,
    })
}

fn tree(expr: &PlanExpr) -> Expr {
    expr.tree.clone()
}

fn order(keys: &[PlanOrderKey]) -> Vec<reference::OrderKey> {
    keys.iter()
        .map(|key| reference::OrderKey {
            expr: tree(&key.expr),
            descending: key.descending,
            absent_first: key.absent_first,
        })
        .collect()
}

fn query(query: &QueryPlan, records: &Records) -> Result<reference::Query, String> {
    let place = |table: &str| {
        query
            .tables
            .iter()
            .position(|t| t.name == table)
            .ok_or_else(|| format!("the plan declares no table {table}"))
    };
    let tables = query
        .tables
        .iter()
        .map(|table| {
            let source = match &table.source {
                TableSource::Map { key, value } => reference::Source::Map {
                    key: Type::parse(key)?,
                    value: Type::parse(value)?,
                },
                TableSource::Set { key } => reference::Source::Set {
                    key: Type::parse(key)?,
                },
                TableSource::View { view, .. } => reference::Source::View { view: view.clone() },
            };
            let visibility = match &table.visibility {
                PlanVisibility::Public => reference::Visibility::Public,
                PlanVisibility::PassedOn { .. } => reference::Visibility::PassedOn,
                PlanVisibility::Relation {
                    relations,
                    relation,
                    object_type,
                    object,
                    at,
                } => reference::Visibility::Relation {
                    relations: relations.clone(),
                    relation: relation.clone(),
                    object_type: object_type.clone(),
                    object: tree(object),
                    at: at.as_deref().map(tree),
                },
            };
            Ok(reference::Table {
                name: table.name.clone(),
                source,
                visibility,
            })
        })
        .collect::<Result<Vec<reference::Table>, String>>()?;
    let mut operators = Vec::with_capacity(query.operators.len());
    for node in &query.operators {
        operators.push(match &node.op {
            Operator::Scan { table, alias } => reference::Operator::Scan {
                table: place(table)?,
                alias: alias.clone(),
            },
            Operator::Filter { input, table } => reference::Operator::Filter {
                input: *input,
                table: place(table)?,
            },
            Operator::Join {
                left,
                right,
                kind,
                on,
                on_viewers,
                ..
            } => reference::Operator::Join {
                left: *left,
                right: *right,
                outer: *kind == ViewJoinKind::Left,
                on: tree(on),
                on_viewers: *on_viewers,
            },
            Operator::Where { input, cond } => reference::Operator::Where {
                input: *input,
                cond: tree(cond),
            },
            Operator::Group { input, by, outputs } => reference::Operator::Group {
                input: *input,
                by: by.iter().map(tree).collect(),
                outputs: outputs
                    .iter()
                    .map(|output| aggregate(output, records))
                    .collect::<Result<Vec<reference::Aggregate>, String>>()?,
            },
            Operator::Select { input, fields } => reference::Operator::Select {
                input: *input,
                fields: fields
                    .iter()
                    .map(|field| (field.name.clone(), tree(&field.expr)))
                    .collect(),
            },
            Operator::Order { input, by } => reference::Operator::Order {
                input: *input,
                by: order(by),
            },
            Operator::Cut { input, bound } => reference::Operator::Cut {
                input: *input,
                bound: bound.max,
            },
        });
    }
    let result_fields = records
        .get(&query.result.record)
        .ok_or_else(|| format!("the plan names no record {}", query.result.record))?
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    let parameters = query
        .parameters
        .iter()
        .map(|parameter| {
            let (test, carried) = match &parameter.role {
                ParameterRole::Lookup { carried } => {
                    (reference::Test::Compared(BinaryOp::Eq), carried.clone())
                }
                ParameterRole::Seek { op, seek } => (
                    reference::Test::Compared(match op {
                        SeekOp::Lt => BinaryOp::Lt,
                        SeekOp::Le => BinaryOp::Le,
                        SeekOp::Gt => BinaryOp::Gt,
                        SeekOp::Ge => BinaryOp::Ge,
                    }),
                    seek.clone(),
                ),
                ParameterRole::Contains { carried } => (reference::Test::Contains, carried.clone()),
            };
            Ok(reference::Parameter {
                name: parameter.name.clone(),
                ty: Type::parse(&parameter.ty)?,
                at: parameter.at,
                column: tree(&parameter.column),
                test,
                carried,
                visible: parameter
                    .visible
                    .as_ref()
                    .map(|visible| reference::ParameterVisibility {
                        relations: visible.relations.clone(),
                        relation: visible.relation.clone(),
                        object_type: visible.object_type.clone(),
                    }),
            })
        })
        .collect::<Result<Vec<reference::Parameter>, String>>()?;
    let page = query.page.as_ref().map(|page| reference::Page {
        record: page.record.clone(),
        after: page.after.clone(),
        fixed: page.fixed,
        written: page.written,
        bound: query.result.bound.max,
        examines: page.examines.as_ref().map(|bound| bound.max),
    });
    Ok(reference::Query {
        lifted: query.lifted,
        tables,
        operators,
        output: query.output,
        result_fields,
        parameters,
        page,
    })
}

fn aggregate(output: &PlanAggregate, records: &Records) -> Result<reference::Aggregate, String> {
    Ok(match output {
        PlanAggregate::Field(field) => reference::Aggregate::Field {
            name: field.name.clone(),
            expr: tree(&field.expr),
        },
        PlanAggregate::Count { name } => reference::Aggregate::Count { name: name.clone() },
        PlanAggregate::Sum(sum) => reference::Aggregate::Sum {
            name: sum.name.clone(),
            expr: tree(&sum.expr),
            of: match sum.accumulator {
                Accumulator::Integer { .. } => Summed::Integer,
                Accumulator::Floating { format, .. } => Summed::Floating(Format::of_bits(format)),
                Accumulator::Decimal { scale, .. } => Summed::Decimal { scale },
            },
        },
        PlanAggregate::Min(field) => reference::Aggregate::Min {
            name: field.name.clone(),
            expr: tree(&field.expr),
        },
        PlanAggregate::Max(field) => reference::Aggregate::Max {
            name: field.name.clone(),
            expr: tree(&field.expr),
        },
        PlanAggregate::Nest(nest) => {
            // A nest's row is a record of its fields in the order its schema
            // declares them.
            let declared = records
                .get(&nest.record)
                .ok_or_else(|| format!("the plan names no record {}", nest.record))?;
            let fields = declared
                .iter()
                .filter_map(|(name, _)| {
                    nest.fields
                        .iter()
                        .find(|field| field.name == *name)
                        .map(|field| (field.name.clone(), tree(&field.expr)))
                })
                .collect();
            reference::Aggregate::Nest {
                name: nest.name.clone(),
                fields,
                order: order(&nest.order),
                bound: nest.bound.max,
            }
        }
    })
}

fn relations(plan: &RelationsPlan) -> reference::Relations {
    let id = |object: &str, name: &str| reference::RelationId {
        object: object.to_string(),
        name: name.to_string(),
    };
    reference::Relations {
        tuples: plan.tuples.name.clone(),
        record: plan.tuples.record.clone(),
        names: plan
            .tuples
            .names
            .iter()
            .map(|(field, names)| (field.clone(), names.iter().cloned().collect()))
            .collect(),
        rules: plan
            .relations
            .iter()
            .map(|rule| reference::Rule {
                id: id(&rule.object, &rule.name),
                rewrite: rewrite(&rule.rewrite),
            })
            .collect(),
        strata: plan
            .strata
            .iter()
            .map(|stratum| stratum.iter().map(|r| id(&r.object, &r.name)).collect())
            .collect(),
    }
}

fn rewrite(rewrite: &RelationRewrite) -> reference::Rewrite {
    reference::Rewrite {
        intersect: rewrite.combine == RewriteCombine::Intersection,
        terms: rewrite
            .terms
            .iter()
            .map(|term| match term {
                RewriteTerm::Direct { subjects, everyone } => reference::Term::Direct {
                    subjects: subjects
                        .iter()
                        .map(|s| reference::RelationId {
                            object: s.object.clone(),
                            name: s.relation.clone(),
                        })
                        .collect(),
                    everyone: *everyone,
                },
                RewriteTerm::Computed { relation } => reference::Term::Computed {
                    relation: relation.clone(),
                },
                RewriteTerm::Through { relation, then } => reference::Term::Through {
                    relation: relation.clone(),
                    then: then.clone(),
                },
                RewriteTerm::All(inner) => reference::Term::All(self::rewrite(inner)),
            })
            .collect(),
        excluded: rewrite
            .excluded
            .as_deref()
            .map(|excluded| Box::new(self::rewrite(excluded))),
    }
}
