// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The plan of a view as the reference evaluator evaluates it: the build's plan
//! (`sce-build`, `forge::view::plan`) with each table, each type and each
//! expression in the form this crate reads, and nothing the evaluation does
//! not read (its sizes, its keys, its state's terms). The build lowers its plan
//! into this one; the operators, their order and what each reads are the
//! build's, one for one.

use std::collections::{BTreeMap, BTreeSet};

use crate::expr::{BinaryOp, Expr};
use crate::float::Format;
use crate::lifted::Step;
use crate::types::{Records, Type};

/// The plan of one view document.
#[derive(Debug, Clone)]
pub struct Plan {
    pub view: String,
    /// Who a viewer is, where the view has a viewer (D6).
    pub viewer: Option<Viewer>,
    /// Every record the view's tables, its result and its nests are of.
    pub records: Records,
    /// The plans of the views it reads, each by the alias it imports it under.
    pub reads: Vec<(String, Plan)>,
    pub body: Body,
}

/// Who a viewer of a view is, as a relation tuple names its subject: by a type and an
/// identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Viewer {
    /// A principal of this type, `person` or `instance`, given by its identity.
    Of(String),
    /// A principal of one of these types (docs/adr/0194, the amendment of
    /// 2026-12-27, A2), given as a record of its `kind` and its `id`.
    Principal { kinds: BTreeSet<String> },
}

/// A query's plan, or a document of relations'.
#[derive(Debug, Clone)]
pub enum Body {
    Query(Box<Query>),
    Relations(Relations),
}

/// The operators of a query, each reading only operators before it.
#[derive(Debug, Clone)]
pub struct Query {
    /// Whether it is lifted over the table of viewers (D6).
    pub lifted: bool,
    pub tables: Vec<Table>,
    pub operators: Vec<Operator>,
    /// The operator whose rows are the value: the cut of the total order, or the
    /// order uncut where the view is read by pages (docs/adr/0194, D5).
    pub output: usize,
    /// The fields of the result's record, in the order it declares them.
    pub result_fields: Vec<String>,
    /// The view's parameters, in the order it declares them (docs/adr/0194, D2
    /// and D3); none where it declares none.
    pub parameters: Vec<Parameter>,
    /// How the view is read by pages, where it is (docs/adr/0194, D4).
    pub page: Option<Page>,
}

/// What a parameter asks of its column (docs/adr/0194, D2; the amendment of
/// 2026-12-31, B1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Test {
    /// The column, on the left, stands in the operator to the value: `Eq` for a
    /// lookup, and `Lt`, `Le`, `Gt` or `Ge` for a seek bound.
    Compared(BinaryOp),
    /// The column, a JSON object of no schema, has every member of the value.
    Contains,
}

/// A parameter of a view (docs/adr/0194, D2 and D3): the query with its value in
/// place selects, after the operator `at`, the rows whose `column` passes
/// `test` with the value; the plan the build makes keeps every value at once,
/// the column carried into the result as `carried`.
#[derive(Debug, Clone)]
pub struct Parameter {
    pub name: String,
    /// The type of its value: its column's, or, of a search, one of a JSON object
    /// too.
    pub ty: Type,
    pub at: usize,
    pub column: Expr,
    pub test: Test,
    /// The column of the result that holds `column`: the carried column of a
    /// lookup or of a search, and the seek column a seek bound bounds.
    pub carried: String,
    /// The relation a viewer must stand in to the value it names, where one is
    /// stated.
    pub visible: Option<ParameterVisibility>,
}

/// The relation `relation` of the document of relations read as `relations`, of the
/// objects of `object_type`, a viewer must stand in to the value it names of a
/// parameter (docs/adr/0194, the amendment of 2026-12-27, A4).
#[derive(Debug, Clone)]
pub struct ParameterVisibility {
    pub relations: String,
    pub relation: String,
    pub object_type: String,
}

/// How a view is read by pages (docs/adr/0194, D4): the record a page is and the
/// record of the seek key it is read after, by their aliases; the order's
/// first `fixed` keys, the viewer and the lookups' columns, which a binding
/// fixes, then the `written` keys the document writes and the result key's
/// columns the order does not name, which together are the seek key; and the
/// most rows a page holds, the result's bound.
#[derive(Debug, Clone)]
pub struct Page {
    pub record: String,
    pub after: String,
    pub fixed: usize,
    pub written: usize,
    pub bound: u32,
    /// The most rows a read looks at, of a view a parameter of which asks for the
    /// members of a JSON object (the amendment of 2026-12-31, B2).
    pub examines: Option<u32>,
}

/// An input table of a query.
#[derive(Debug, Clone)]
pub struct Table {
    pub name: String,
    pub source: Source,
    pub visibility: Visibility,
}

/// What a table's rows are.
#[derive(Debug, Clone)]
pub enum Source {
    /// A map: a row is a key and its value.
    Map { key: Type, value: Type },
    /// A set: a row is a key.
    Set { key: Type },
    /// The result of the view read under the alias `view`: a row is a record of it.
    View { view: String },
}

/// Who may read a row of a table (D6).
#[derive(Debug, Clone)]
pub enum Visibility {
    Public,
    /// The rows are the value of a view of the same viewer, for that viewer.
    PassedOn,
    /// The viewers that stand in `relation` to the object of the type
    /// `object_type` that `object` names, read of the row's `key` and `row`,
    /// the relation derived by the document of relations read as `relations`;
    /// and none where the row's `at` is above the position those relations
    /// were followed to.
    Relation {
        relations: String,
        relation: String,
        object_type: String,
        object: Expr,
        at: Option<Expr>,
    },
}

/// One operator of a query (D1).
#[derive(Debug, Clone)]
pub enum Operator {
    /// Every row of the table at `table`, named by `alias`.
    Scan {
        table: usize,
        alias: String,
    },
    /// The rows of `input` each viewer may read as rows of the table at `table`.
    Filter {
        input: usize,
        table: usize,
    },
    /// The pairs of rows `on` holds of; a left join (`outer`) keeps a left row
    /// no right row meets, its right side absent.
    Join {
        left: usize,
        right: usize,
        outer: bool,
        on: Expr,
        on_viewers: bool,
    },
    Where {
        input: usize,
        cond: Expr,
    },
    /// One row per value of `by`.
    Group {
        input: usize,
        by: Vec<Expr>,
        outputs: Vec<Aggregate>,
    },
    /// One row per row, of the columns `fields` give.
    Select {
        input: usize,
        fields: Vec<(String, Expr)>,
    },
    /// The rows in the total order of `by`.
    Order {
        input: usize,
        by: Vec<OrderKey>,
    },
    /// The first `bound` rows, and the count of them all.
    Cut {
        input: usize,
        bound: u32,
    },
}

impl Operator {
    /// The operator as the viewer's rules read it.
    pub fn step(&self) -> Step {
        match self {
            Self::Scan { table, .. } => Step::Scan { table: *table },
            Self::Filter { input, table } => Step::Filter {
                input: *input,
                table: *table,
            },
            Self::Join {
                left,
                right,
                on_viewers,
                ..
            } => Step::Join {
                left: *left,
                right: *right,
                on_viewers: *on_viewers,
            },
            Self::Where { input, .. }
            | Self::Group { input, .. }
            | Self::Select { input, .. }
            | Self::Order { input, .. }
            | Self::Cut { input, .. } => Step::Local { input: *input },
        }
    }
}

/// What a sum adds, and so what it is exact in (docs/adr/0151, D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Summed {
    /// Integers, exactly.
    Integer,
    /// Floating numbers, in a long accumulator rounded once into the format.
    Floating(Format),
    /// Decimals of `scale` fraction digits, exactly: the sum of their
    /// coefficients, at that scale (docs/adr/0162, D11).
    Decimal { scale: u8 },
}

/// A column a group gives.
#[derive(Debug, Clone)]
pub enum Aggregate {
    /// A value the group's `by` determines.
    Field {
        name: String,
        expr: Expr,
    },
    /// The group's rows.
    Count {
        name: String,
    },
    Sum {
        name: String,
        expr: Expr,
        of: Summed,
    },
    Min {
        name: String,
        expr: Expr,
    },
    Max {
        name: String,
        expr: Expr,
    },
    /// The group's rows, each a record of `fields`, in the order `order`, cut at
    /// `bound`, with the count of them all.
    Nest {
        name: String,
        fields: Vec<(String, Expr)>,
        order: Vec<OrderKey>,
        bound: u32,
    },
}

/// One key of a total order, by D2's comparison.
#[derive(Debug, Clone)]
pub struct OrderKey {
    pub expr: Expr,
    pub descending: bool,
    /// Whether an absent value is before every present one, `desc` applied.
    pub absent_first: bool,
}

/// A relation, by its object type and its name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RelationId {
    pub object: String,
    pub name: String,
}

/// A document of relations (D5): its table of tuples, its rules, and the strata
/// they are evaluated in.
#[derive(Debug, Clone)]
pub struct Relations {
    /// The name of the table of tuples.
    pub tuples: String,
    /// The alias of the record a tuple is.
    pub record: String,
    /// Each field of a tuple that names a type or a relation as a value of an
    /// enum, with the name of each number its enum declares.
    pub names: BTreeMap<String, BTreeMap<i128, String>>,
    pub rules: Vec<Rule>,
    /// Each relation once, a relation after every one it excludes.
    pub strata: Vec<Vec<RelationId>>,
}

/// One relation and its rewrite.
#[derive(Debug, Clone)]
pub struct Rule {
    pub id: RelationId,
    pub rewrite: Rewrite,
}

/// A rewrite: its terms united, or intersected, less what `excluded` derives.
#[derive(Debug, Clone)]
pub struct Rewrite {
    pub intersect: bool,
    pub terms: Vec<Term>,
    pub excluded: Option<Box<Rewrite>>,
}

/// One term of a rewrite (Zanzibar's `_this`, computed userset and tuple to
/// userset, and an intersection).
#[derive(Debug, Clone)]
pub enum Term {
    /// The subjects of this relation's tuples on the object, a set of
    /// principals expanded through one of `subjects`, and, where `everyone`,
    /// every principal there is, of a tuple whose subject says so
    /// (docs/adr/0194, the amendment of 2026-12-27, A3).
    Direct {
        subjects: Vec<RelationId>,
        everyone: bool,
    },
    /// The subjects of another relation of the same object.
    Computed { relation: String },
    /// The subjects of the relation `then` of each object the tuples of
    /// `relation` on this object name.
    Through { relation: String, then: String },
    /// The subjects every one of its terms derives.
    All(Rewrite),
}

/// What a plan is evaluated over: the rows of each table, by its name (a table
/// of an imported view by the import's alias, a dot, and its name), the viewers
/// kept, and the position each document of relations was followed to, by its
/// alias.
#[derive(Debug, Clone, Default)]
pub struct Input {
    /// Each row of a map a record of `key` and `row`, of a set a record of `key`.
    pub tables: BTreeMap<String, Vec<crate::value::Value>>,
    pub viewers: Vec<crate::value::Value>,
    pub followed: BTreeMap<String, u64>,
}
