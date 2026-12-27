// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The check once (docs/adr/0166, D4): a generic document is judged where it
//! is read, with its parameters abstract, so a refusal is reported at the
//! generic's own line and needs no instance.
//!
//! Four readings of the decision, each a part of [`check`]:
//!
//! - Positions ([`RULES`]). Every rule of the language that admits a type by
//!   a condition states the condition in one table, and at a parameter the
//!   rule admits it only where the parameter's declared classes entail the
//!   condition ([`entailed`], the column "Implies" of D2): the generic is
//!   judged by assuming the worst of what a parameter may be, as Ada judges a
//!   generic body (ISO/IEC 8652:2012, clause 12.3(11)). A position the table
//!   does not list states no condition.
//! - Operations. A value of a parameter's type is moved, compared where
//!   `key` holds and computed on where a numeric class holds; any other
//!   operation on it is one no class grants ([`grants`]). A literal written
//!   where a value of the parameter's type stands is a constant of the type,
//!   which only a numeric class grants. An operation reached through a place
//!   an import types is judged where the imports are read ([`Residual`]).
//! - Orders. The comparison the type of a map or a set names as its order
//!   (docs/adr/0207, D1) is held where it is an algorithm parameter, by the
//!   signature the parameter declares, and refused where it names nothing of
//!   the generic ([`Generic::orders`]).
//! - Numeric classes. A parameter of `integer`, `unsigned`, `signed` or `float`
//!   is judged at each member of its class, and several such parameters at
//!   each combination of their members: the document with each written as
//!   its member is read again by every rule a written document is read by,
//!   and an algorithm's body is judged as the lowerings judge it before any of
//!   them renders it. A refusal there is the member document's own, with a
//!   `reached-from` site at each parameter's declaration naming the member it
//!   was judged at.
//!
//! What an import passes a generic is judged where the importer's imports are
//! read for generation ([`check_imports`]): an argument outside its
//! parameter's classes, a bound below its `min`, an algorithm whose signature
//! does not fit, and, at an import inside a generic, the rules an argument
//! that is the importer's own parameter meets there.

use crate::document_source::DocumentLabel;
use crate::forge::algorithm_types::AlgorithmTypes;
use crate::rows::Placed as _;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::attribute_spelling::AttributeSpelling;
use crate::forge::error::{
    ForgeError, ImportError, Located, RelatedRole, RelatedSite, SourceLocation, ValidationError,
};
use crate::forge::expr::{
    argument_ranges, parse_to_ast, BinOp, Expected, ExprKind, TypedExpr, UnaryOp,
};
use crate::forge::expression_site::ExpressionSite;

use crate::forge::import_source::ImportSource;
use crate::forge::instance::Substitution;
use crate::forge::model::{
    AlgorithmModel, AlgorithmSignature, AlgorithmStmt, ForgeDocument, ForgeImport, ForgeKind,
    ParsedForge, SceType, SCE_NAMESPACE,
};
use crate::forge::parser::located;
use crate::forge::type_param::{
    Arguments, BoundArgument, Parameters, TypeArgument, TypeClass, TypeParameter,
};
use crate::forge::types::{InferredType, TypeCtx};
use crate::forge::value_type::{bound_order, Bound, BoundOrder, TypeOf, TypeScope, WrittenType};

// ── The classes ─────────────────────────────────────────────────────────────

/// What a class implies (docs/adr/0166, D2, the column "Implies").
fn implied(class: TypeClass) -> &'static [TypeClass] {
    match class {
        TypeClass::Present | TypeClass::Wire => &[],
        TypeClass::Key | TypeClass::Entry | TypeClass::Fixed => {
            &[TypeClass::Present, TypeClass::Wire]
        }
        TypeClass::Scalar => &[TypeClass::Entry, TypeClass::Fixed],
        TypeClass::Record => &[TypeClass::Fixed],
        // docs/adr/0209, D1: the predicate is `record`'s, the grant another.
        TypeClass::Product => &[TypeClass::Record],
        TypeClass::Cbor => &[TypeClass::Wire],
        TypeClass::Integer => &[TypeClass::Key, TypeClass::Scalar],
        TypeClass::Unsigned | TypeClass::Signed => &[TypeClass::Integer],
        TypeClass::Float => &[TypeClass::Scalar],
    }
}

/// The classes `declared` entails: each one declared and, to the end, what
/// each implies. A class is held of a parameter exactly where its declaration
/// entails it (Jones 1994a's entailment of predicates).
pub fn entailed(declared: &[TypeClass]) -> BTreeSet<TypeClass> {
    let mut held = BTreeSet::new();
    let mut pending = declared.to_vec();
    while let Some(class) = pending.pop() {
        if held.insert(class) {
            pending.extend_from_slice(implied(class));
        }
    }
    held
}

// ── The table of rules ──────────────────────────────────────────────────────

/// A position of the language whose rule admits a type by a condition
/// (docs/adr/0166, D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    /// The value of an `optional<…>`.
    Optional,
    /// A map's key or a set's element.
    Key,
    /// A field of an event schema, at any depth.
    SchemaField,
    /// An entry of a CBOR codec, at any depth.
    CborEntry,
    /// A type inside another type of an algorithm's slot.
    Nested,
    /// The return of an algorithm that does not declare `may-fail`.
    TotalReturn,
    /// A field of a record an algorithm names.
    RecordField,
    /// The element of a list an algorithm holds.
    ListElement,
    /// A local initialised or assigned whole.
    WholeLocal,
    /// A value of an algorithm's parameter declared `$T`, a view, where a
    /// value of `$T` is held.
    ViewInPlace,
    /// A value a body returns where its signature returns `$T`.
    ReturnedValue,
    /// A union's case.
    UnionCase,
    /// The type a CBOR codec is imported at.
    CborImport,
    /// A CBOR codec whose entry holds a parameter, which declares
    /// `sce:encode-may-fail`.
    CborCodec,
}

/// One rule of [`RULES`]: where it stands, and what meets it.
#[derive(Debug, Clone, Copy)]
pub struct Rule {
    pub site: Site,
    /// The position, as a refusal names it.
    pub position: &'static str,
    /// The classes any one of which entails the condition; none where no
    /// class does, and a declaration of the document meets it.
    pub needs: &'static [TypeClass],
    /// Where the language states the condition.
    pub basis: &'static str,
}

/// The table of rules the check once reads (docs/adr/0166, D4): every rule of
/// the language that admits a type by a condition, with the classes that
/// entail the condition. A class joins D2 when a rule needs one none of its
/// classes entails; a rule joins this table where the language states it.
pub const RULES: &[Rule] = &[
    Rule {
        site: Site::Optional,
        position: "the value of an optional<…>",
        needs: &[TypeClass::Present],
        basis: "docs/adr/0086: no optional holds an optional",
    },
    Rule {
        site: Site::Key,
        position: "a map's key or a set's element",
        needs: &[TypeClass::Key],
        basis: "docs/adr/0108, D1",
    },
    Rule {
        site: Site::SchemaField,
        position: "a field of an event schema",
        needs: &[TypeClass::Wire],
        basis: "docs/adr/0108, D7: no map stands in an event's data",
    },
    Rule {
        site: Site::CborEntry,
        position: "an entry of a CBOR codec",
        needs: &[TypeClass::Wire],
        basis: "docs/adr/0108, D7: no map stands in a codec's entry",
    },
    Rule {
        site: Site::Nested,
        position: "a type inside another type of an algorithm's slot",
        needs: &[TypeClass::Wire],
        basis: "docs/adr/0108, D7: a map stands at the top of a slot alone",
    },
    Rule {
        site: Site::TotalReturn,
        position: "the return of an algorithm that does not declare may-fail",
        needs: &[TypeClass::Wire],
        basis: "SCE_FORGE.md section 4.12: a map return declares may-fail",
    },
    Rule {
        site: Site::RecordField,
        position: "a field of a record an algorithm names",
        needs: &[TypeClass::Entry],
        basis: "SCE_FORGE.md section 4.12: such a record holds entries",
    },
    Rule {
        site: Site::ListElement,
        position: "the element of a list an algorithm holds",
        needs: &[TypeClass::Scalar, TypeClass::Record],
        basis: "SCE_FORGE.md section 4.12: a text is no element there",
    },
    Rule {
        site: Site::WholeLocal,
        position: "a local initialised or assigned whole",
        needs: &[TypeClass::Scalar],
        basis: "SCE_FORGE.md section 4.12: a record local is built by <sce:set> alone",
    },
    Rule {
        site: Site::ViewInPlace,
        position: "a parameter's value held where a value of its type is held",
        needs: &[TypeClass::Fixed],
        basis: "docs/adr/0166, D3: an algorithm's parameter is a view of its argument",
    },
    Rule {
        site: Site::ReturnedValue,
        position: "a value returned where the signature returns the parameter's type",
        needs: &[TypeClass::Fixed, TypeClass::Entry, TypeClass::Key],
        basis: "SCE_FORGE.md section 4.12: a byte string or a list is returned as the buffer \
                its body builds",
    },
    Rule {
        site: Site::UnionCase,
        position: "a union's case",
        needs: &[TypeClass::Record],
        basis: "docs/adr/0092, section 1: a case is a record or none",
    },
    Rule {
        site: Site::CborImport,
        position: "the type a CBOR codec is imported at",
        needs: &[TypeClass::Cbor],
        basis: "docs/adr/0101, section 1: one deterministic form per type",
    },
    Rule {
        site: Site::CborCodec,
        position: "a CBOR codec whose entry holds a parameter, which declares \
                   sce:encode-may-fail=\"true\"",
        needs: &[],
        basis: "docs/adr/0101, section 5.2: whether an encode can refuse is decided per type \
                and per backend",
    },
];

/// The rule at `site`, or `None` where the language states no condition
/// there.
pub fn rule(site: Site) -> Option<&'static Rule> {
    RULES.iter().find(|rule| rule.site == site)
}

/// The rule at `site` where the classes `held` do not entail its condition,
/// or `None` where they do or no rule stands there.
fn unmet(site: Site, held: &BTreeSet<TypeClass>) -> Option<&'static Rule> {
    let rule = rule(site)?;
    (!rule.needs.iter().any(|class| held.contains(class))).then_some(rule)
}

/// What meets a rule, as a refusal says it.
fn requirement(needs: &[TypeClass], basis: &str) -> String {
    match needs {
        [] => format!("a declaration no class entails ({basis})"),
        [one] => format!(
            "the class `{}`, which its classes do not entail; add it to of= ({basis})",
            one.as_attr()
        ),
        many => format!(
            "one of the classes {}, none of which its classes entail; add one to of= ({basis})",
            many.iter()
                .map(|class| format!("`{}`", class.as_attr()))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

// ── The operations a class grants ───────────────────────────────────────────

/// An operation on a value of a parameter's type (docs/adr/0166, D2, the
/// column "Grants").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// `===` and `!==`.
    Equality,
    /// The arithmetic, the comparisons of order and the bit operations of a
    /// number.
    Arithmetic,
    /// `_x.types.$W.bits`.
    Width,
    /// `_x.types.$W.min` and `.max`.
    Extremes,
    /// A literal written where a value of the parameter's type stands: a
    /// constant of the type, which a numeric class grants, each member then
    /// judged against the literal.
    Literal,
    /// Anything else: a field read, an index, a condition, an argument of a
    /// builtin.
    Ungranted,
}

impl Operation {
    /// The classes any one of which grants the operation, as a refusal names
    /// them; none where no class does.
    fn granted_by(self) -> &'static [TypeClass] {
        match self {
            Self::Equality => &[TypeClass::Key],
            Self::Arithmetic | Self::Width | Self::Extremes => &[TypeClass::Integer],
            Self::Literal => &[TypeClass::Integer, TypeClass::Float],
            Self::Ungranted => &[],
        }
    }
}

/// Which type parameters' values a walk of an algorithm's body follows
/// ([`Generic::reach`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Followed {
    /// Those of no numeric class: the check once judges a numeric parameter's
    /// values at each member of its class instead (docs/adr/0166, D4).
    NonNumeric,
    /// Every type parameter's: the condition of data independence counts
    /// every operation on a value (D7).
    Every,
}

/// One operation that reaches a value of a type parameter, where it is
/// written ([`Generic::reach`]).
#[derive(Debug, Clone)]
pub(crate) struct Reached<'a, 'input> {
    /// The element that writes it.
    pub node: roxmltree::Node<'a, 'input>,
    /// The attribute's text that writes it.
    pub(crate) text: String,
    /// The operation, as a refusal names it.
    pub what: String,
    pub operation: Operation,
    /// The value it reaches.
    pub(crate) value: Value,
}

/// What a walk reaches as a value of a type parameter ([`Reached`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    /// A value of the document's own type parameter, by name.
    Param(String),
    /// A value at a place whose type an import writes: whether it is a value
    /// of a type parameter is known only where the import is read
    /// ([`imported_parameter`]).
    Imported(ImportedValue),
}

/// A value at a place an import types, as [`Value::Imported`] holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportedValue {
    pub(crate) place: ImportedPlace,
    /// Whether a place of `optional<$T>` holds a value of `$T` too: a
    /// literal other than `null` written there is a constant of `$T`, and
    /// an operation reaches a value of `$T` only at a place of `$T` whole.
    pub optional: bool,
}

/// A place of an algorithm's body whose type an import of the algorithm
/// writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImportedPlace {
    /// The parameter at `index` of the algorithm imported as `alias`.
    Argument { alias: String, index: usize },
    /// The return of the algorithm imported as `alias`.
    Returned { alias: String },
    /// The field `field` of a value of `owner`, an imported record or
    /// union. `written` are the fields the same `<sce:var>` sets, each by
    /// name with its expression: the one that sets a union's tag names its
    /// case.
    Field {
        owner: WrittenType,
        field: String,
        written: Vec<(String, String)>,
    },
}

/// The type of a place an expression is written at, as far as a value of a
/// type parameter goes ([`Scope::type_of`]).
enum Typed<'t> {
    /// A type the document writes itself.
    Known(&'t WrittenType),
    /// A type an import writes.
    Imported(ImportedPlace),
}

/// An operation the check once reached through a place an import types,
/// judged where the importer's imports are read ([`check_imports`]). The
/// parse keeps each with the document's parameters
/// ([`Parameters::residual`]).
#[derive(Debug, Clone)]
pub(crate) struct Residual {
    line: Option<u32>,
    col: Option<u32>,
    /// Where it is written, as a refusal names it.
    place: String,
    what: String,
    operation: Operation,
    value: ImportedValue,
}

/// A literal, as a place of a type parameter's type takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Literal {
    /// `null`: the absent value of an optional, and no value of a type
    /// parameter's but where the place is the parameter whole.
    Null,
    /// Any other literal: a constant of the type of the place it stands at.
    Constant,
}

/// The literal `tree` is, if it is one: a number, a text, a byte string, a
/// bool or `null`, a sign before a constant, and a conditional either of
/// whose branches is one, a constant before `null`.
fn literal_of(tree: &TypedExpr) -> Option<Literal> {
    match &tree.kind {
        ExprKind::NumberLit(_)
        | ExprKind::StringLit { .. }
        | ExprKind::BytesLit { .. }
        | ExprKind::BoolLit(_) => Some(Literal::Constant),
        ExprKind::NullLit => Some(Literal::Null),
        ExprKind::Unary {
            op: UnaryOp::Neg | UnaryOp::Pos,
            operand,
        } => literal_of(operand).filter(|literal| *literal == Literal::Constant),
        ExprKind::Conditional {
            consequent,
            alternate,
            ..
        } => match (literal_of(consequent), literal_of(alternate)) {
            (Some(Literal::Constant), _) | (_, Some(Literal::Constant)) => Some(Literal::Constant),
            (Some(Literal::Null), _) | (_, Some(Literal::Null)) => Some(Literal::Null),
            (None, None) => None,
        },
        _ => None,
    }
}

/// The type parameter a value of `ty` is, at its top: `$T`, and, where
/// `optional` holds, `optional<$T>`.
fn param_of(ty: &WrittenType, optional: bool) -> Option<&str> {
    match ty {
        TypeOf::Param { name } => Some(name.as_str()),
        TypeOf::Optional { elem } if optional => match elem.as_ref() {
            TypeOf::Param { name } => Some(name.as_str()),
            _ => None,
        },
        _ => None,
    }
}

/// Where `text`, an attribute's, is written on `node`, as a refusal names
/// it.
fn place_of(node: &roxmltree::Node, text: &str) -> String {
    format!("<{}> \"{}\"", node.tag_name().name(), text.trim())
}

/// Whether the classes `held` grant `operation` (docs/adr/0166, D2): equality
/// where `key` holds, and a number's operations where a numeric class does.
fn grants(operation: Operation, held: &BTreeSet<TypeClass>) -> bool {
    let numeric = held.contains(&TypeClass::Integer) || held.contains(&TypeClass::Float);
    match operation {
        Operation::Equality => held.contains(&TypeClass::Key) || numeric,
        Operation::Arithmetic | Operation::Width | Operation::Literal => numeric,
        Operation::Extremes => held.contains(&TypeClass::Integer),
        Operation::Ungranted => false,
    }
}

// ── The members of a numeric class ──────────────────────────────────────────

/// Which sort of fixed-width number a member is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NumberSort {
    Unsigned,
    Signed,
    Float,
}

/// A member of a numeric class: a type the whole judgement runs at, with what
/// `_x.types.$W.bits`, `.min` and `.max` are at it (docs/adr/0166, D2). An
/// instance writes them so where its argument is the member
/// (`crate::forge::instance`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Member {
    spelling: &'static str,
    sort: NumberSort,
    bits: u32,
    min: &'static str,
    max: &'static str,
}

impl Member {
    /// Whether the member holds `class` (docs/adr/0166, D2).
    fn holds(self, class: TypeClass) -> bool {
        match class {
            TypeClass::Present
            | TypeClass::Wire
            | TypeClass::Entry
            | TypeClass::Scalar
            | TypeClass::Fixed
            | TypeClass::Cbor => true,
            TypeClass::Record | TypeClass::Product => false,
            TypeClass::Key | TypeClass::Integer => self.sort != NumberSort::Float,
            TypeClass::Unsigned => self.sort == NumberSort::Unsigned,
            TypeClass::Signed => self.sort == NumberSort::Signed,
            TypeClass::Float => self.sort == NumberSort::Float,
        }
    }

    /// The literal `_x.types.$W.<read>` is written as at this member, or
    /// `None` for a read the member has no value of.
    fn literal(self, read: &str) -> Option<String> {
        match read {
            "bits" => Some(self.bits.to_string()),
            "min" if self.sort == NumberSort::Signed => Some(format!("({})", self.min)),
            "min" if self.sort == NumberSort::Unsigned => Some(self.min.to_string()),
            "max" if self.sort != NumberSort::Float => Some(self.max.to_string()),
            _ => None,
        }
    }
}

/// The fixed-width numbers, each sort narrowest first.
const NUMBERS: &[Member] = &[
    Member {
        spelling: "uint8",
        sort: NumberSort::Unsigned,
        bits: 8,
        min: "0",
        max: "255",
    },
    Member {
        spelling: "uint16",
        sort: NumberSort::Unsigned,
        bits: 16,
        min: "0",
        max: "65535",
    },
    Member {
        spelling: "uint32",
        sort: NumberSort::Unsigned,
        bits: 32,
        min: "0",
        max: "4294967295",
    },
    Member {
        spelling: "uint64",
        sort: NumberSort::Unsigned,
        bits: 64,
        min: "0",
        max: "18446744073709551615",
    },
    Member {
        spelling: "int8",
        sort: NumberSort::Signed,
        bits: 8,
        min: "-128",
        max: "127",
    },
    Member {
        spelling: "int16",
        sort: NumberSort::Signed,
        bits: 16,
        min: "-32768",
        max: "32767",
    },
    Member {
        spelling: "int32",
        sort: NumberSort::Signed,
        bits: 32,
        min: "-2147483648",
        max: "2147483647",
    },
    Member {
        spelling: "int64",
        sort: NumberSort::Signed,
        bits: 64,
        min: "-9223372036854775808",
        max: "9223372036854775807",
    },
    Member {
        spelling: "float32",
        sort: NumberSort::Float,
        bits: 32,
        min: "",
        max: "",
    },
    Member {
        spelling: "float64",
        sort: NumberSort::Float,
        bits: 64,
        min: "",
        max: "",
    },
];

/// The member `ty` is, where it is a fixed-width number: what an instance
/// whose argument it is writes `_x.types.$W.*` as.
pub(crate) fn member_of(ty: &WrittenType) -> Option<Member> {
    let TypeOf::Scalar(scalar) = ty else {
        return None;
    };
    let spelling = scalar.as_attr();
    NUMBERS
        .iter()
        .copied()
        .find(|member| member.spelling == spelling)
}

/// The members `parameter` ranges over where it holds a numeric class: the
/// numbers that hold every class it declares. `None` for a parameter of no
/// numeric class, which is typed as a type of its own, equal only to itself.
fn members(parameter: &TypeParameter) -> Option<Vec<Member>> {
    let held = entailed(&parameter.classes);
    if !(held.contains(&TypeClass::Integer) || held.contains(&TypeClass::Float)) {
        return None;
    }
    let members: Vec<Member> = NUMBERS
        .iter()
        .copied()
        .filter(|member| parameter.classes.iter().all(|class| member.holds(*class)))
        .collect();
    Some(members)
}

/// One member for each numeric parameter of a document.
type Combination<'p> = Vec<(&'p TypeParameter, Member)>;

/// Every combination of the members of `numeric`, each parameter at one of
/// its members: their product (docs/adr/0166, D4).
fn combinations<'p>(numeric: &[(&'p TypeParameter, Vec<Member>)]) -> Vec<Combination<'p>> {
    numeric.iter().fold(
        vec![Vec::new()],
        |made: Vec<Combination<'p>>, (parameter, members)| {
            made.iter()
                .flat_map(|combination| {
                    members.iter().map(move |member| {
                        let mut next = combination.clone();
                        next.push((*parameter, *member));
                        next
                    })
                })
                .collect()
        },
    )
}

/// `content`, a generic whose root is `root`, written at `combination`: each
/// numeric parameter's declaration blanked (its rows kept, so every line is
/// the generic's), each `_x.types.$W.bits`, `.min` and `.max` written as the
/// member's literal, and each use `$W` as the member.
fn written_at(
    content: &str,
    root: &roxmltree::Node,
    combination: &[(&TypeParameter, Member)],
) -> String {
    let mut text = content.to_string();
    for node in root.children().filter(roxmltree::Node::is_element) {
        let declares = node.tag_name().namespace() == Some(SCE_NAMESPACE)
            && node.tag_name().name() == "type-param"
            && node
                .attribute("name")
                .is_some_and(|name| combination.iter().any(|(p, _)| p.name == name));
        if !declares {
            continue;
        }
        let range = node.range();
        let blank = blanked(&content[range.clone()]);
        text.replace_range(range, &blank);
    }
    for (parameter, member) in combination {
        text = write_reads(&text, &parameter.name, *member);
        text = write_uses(&text, &parameter.name, member.spelling);
    }
    text
}

/// `text` with every byte but a line break written as a space: a
/// declaration taken out of a document whose every other node keeps its row
/// and its offset.
pub(crate) fn blanked(text: &str) -> String {
    text.bytes()
        .map(|byte| if byte == b'\n' { '\n' } else { ' ' })
        .collect()
}

/// `text` with each `_x.types.$<name>.bits`, `.min` and `.max` written as the
/// literal it is at `member`; any other read is left as written.
pub(crate) fn write_reads(text: &str, name: &str, member: Member) -> String {
    let at = format!("_x.types.${name}.");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find(&at) {
        out.push_str(&rest[..found]);
        let after = &rest[found + at.len()..];
        let len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        match member.literal(&after[..len]) {
            Some(literal) => {
                out.push_str(&literal);
                rest = &after[len..];
            }
            None => {
                out.push_str(&at);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `text` with each use `$<name>` that does not begin a longer name written as
/// `spelling`.
fn write_uses(text: &str, name: &str, spelling: &str) -> String {
    write_word(text, &format!("${name}"), spelling)
}

/// `text` with each `word` that does not begin a longer name written as
/// `spelling`: a use `$W`, or a read `_x.limits.$N` an instance writes as its
/// number.
pub(crate) fn write_word(text: &str, word: &str, spelling: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find(word) {
        let after = &rest[found + word.len()..];
        let longer = after
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        out.push_str(&rest[..found]);
        out.push_str(if longer { word } else { spelling });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// `refused`, a refusal of the document written at `combination`, with a
/// `reached-from` site at each parameter's declaration naming the member it
/// was judged at.
fn reached_at(
    refused: Located<ForgeError>,
    combination: &[(&TypeParameter, Member)],
    label: DocumentLabel<'_>,
) -> Located<ForgeError> {
    combination
        .iter()
        .fold(refused, |refused, (parameter, member)| {
            refused.related_to(RelatedSite {
                role: RelatedRole::ReachedFrom,
                location: SourceLocation {
                    file: label.diagnostic_label.to_string(),
                    line: parameter.line,
                    col: None,
                },
                actual: Some(format!("${} = {}", parameter.name, member.spelling)),
            })
        })
}

/// The whole judgement at each combination of the members of the numeric
/// parameters of `parameters` (docs/adr/0166, D4): the document written at
/// it is read again, and an algorithm's body that imports nothing is judged
/// as the lowerings judge it. The body of an algorithm that imports is judged
/// so by each instance, where its imports are read (D5).
fn judge_at_members(
    root: &roxmltree::Node,
    content: &str,
    label: DocumentLabel<'_>,
    parameters: &Parameters,
) -> Result<(), Located<ForgeError>> {
    let numeric: Vec<(&TypeParameter, Vec<Member>)> = parameters
        .types
        .iter()
        .filter_map(|parameter| Some((parameter, members(parameter)?)))
        .collect();
    if numeric.is_empty() {
        return Ok(());
    }
    for combination in combinations(&numeric) {
        let text = written_at(content, root, &combination);
        let parsed = crate::forge::parser::parse_forge_with_imports(&text, label)
            .map_err(|refused| reached_at(refused, &combination, label))?;
        let Some(parsed) = parsed else {
            continue;
        };
        if let ForgeDocument::Algorithm(algorithm) = &parsed.document {
            if parsed.imports.is_empty() && parsed.parameters.is_empty() {
                judge_body(algorithm, label.diagnostic_label)
                    .map_err(|refused| reached_at(refused, &combination, label))?;
            }
        }
    }
    Ok(())
}

/// The body of `algorithm`, a written algorithm that imports nothing, judged
/// as the lowerings judge it before any of them renders it: each value landed
/// in the place it is declared for, and the judges every backend asks
/// (`crate::judge_algorithm_body`). The empty imports it is judged with are
/// its own, all of them: [`judge_at_members`] asks it only of a body whose
/// document imports nothing, so no call of it is of another document's
/// algorithm, whose cost would be read as nothing here. A body that imports is
/// judged by each instance, where its imports are read and each callee's cost
/// with them (docs/adr/0169, D2 item 5).
fn judge_body(algorithm: &AlgorithmModel, file: &str) -> Result<(), Located<ForgeError>> {
    let types = AlgorithmTypes::collect(algorithm, &[])
        .map_err(|refused| Located::in_file(refused, file))?;
    let ctx = types.type_ctx(algorithm, &[]);
    land_values(
        &algorithm.body,
        algorithm.signature.return_type.as_ref(),
        &ctx,
    )
    .map_err(|refused| Located::in_file(refused, file))?;
    crate::forge::algorithm_judgement::judge_algorithm_body(algorithm, &[])
        .map_err(|refused| Located::in_file(refused, file))
}

/// Each local's `init` and each returned value of `body` judged against the
/// scalar it lands in: a literal its type cannot hold is refused there. A
/// return of the buffer the body builds lands nothing: it names the buffer,
/// which is no value ([`TypeCtx::names_buffer`]).
fn land_values(
    body: &[AlgorithmStmt],
    returns: Option<&WrittenType>,
    ctx: &TypeCtx<'_>,
) -> Result<(), ForgeError> {
    for statement in body {
        match statement {
            AlgorithmStmt::Var {
                sce_type,
                init: Some(init),
                init_spelling,
                ..
            } => {
                if let Some(place) = sce_type.scalar() {
                    land(init, init_spelling.as_ref(), place, ctx)?;
                }
            }
            AlgorithmStmt::Return {
                expr: Some(expr),
                expr_spelling,
            } if !ctx.names_buffer(expr) => {
                if let Some(place) = returns.and_then(WrittenType::scalar) {
                    land(expr, expr_spelling.as_ref(), place, ctx)?;
                }
            }
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                land_values(then_body, returns, ctx)?;
                if let Some(else_body) = else_body {
                    land_values(else_body, returns, ctx)?;
                }
            }
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                land_values(body, returns, ctx)?;
            }
            AlgorithmStmt::Var { init: None, .. }
            | AlgorithmStmt::Return { .. }
            | AlgorithmStmt::RecordVar { .. }
            | AlgorithmStmt::RecordFromCall { .. }
            | AlgorithmStmt::UnionVar { .. }
            | AlgorithmStmt::UnionCopied { .. }
            | AlgorithmStmt::Assign { .. }
            | AlgorithmStmt::Append { .. }
            | AlgorithmStmt::Put { .. }
            | AlgorithmStmt::Remove { .. }
            | AlgorithmStmt::Clear { .. }
            | AlgorithmStmt::Call { .. }
            | AlgorithmStmt::Require { .. }
            // docs/adr/0165, amendment of 2026-12-22: a statement over a graph
            // writes each result whole, of the type its statement writes.
            | AlgorithmStmt::Graph(_)
            | AlgorithmStmt::GraphSearch(_)
            // docs/adr/0209, D5: a form holds the statements in its place.
            | AlgorithmStmt::Static(_) => {}
        }
    }
    Ok(())
}

/// `expr`, written at `spelling`, landed in a place of `place`.
fn land(
    expr: &str,
    spelling: Option<&AttributeSpelling>,
    place: &SceType,
    ctx: &TypeCtx<'_>,
) -> Result<(), ForgeError> {
    crate::forge::expr::judge_into(
        expr,
        ctx,
        Expected::Slot(InferredType::from_sce_type(place)),
    )
    .map(|_| ())
    .map_err(|refusal| ExpressionSite::new(expr, spelling).place(refusal))
}

// ── The check of a generic where it is read ─────────────────────────────────

/// The check once of the document `root` (whose text is `content`), of
/// `kind`, declaring `parameters` (docs/adr/0166, D4): its positions, its
/// lesser counts, its revisions, the orders of an algorithm's maps, the
/// operations of an algorithm's body, and the whole judgement at each member
/// of a numeric class. A written document, which declares none, is not read
/// here. What it answers is each operation of an algorithm's body reached
/// through a place an import types, which [`check_imports`] judges where the
/// imports are read.
pub(crate) fn check(
    root: &roxmltree::Node,
    content: &str,
    label: DocumentLabel<'_>,
    kind: ForgeKind,
    parameters: &Parameters,
) -> Result<Vec<Residual>, Located<ForgeError>> {
    if parameters.is_empty() {
        return Ok(Vec::new());
    }
    let generic = Generic::new(parameters, label.diagnostic_label);
    generic.positions(root, kind)?;
    generic.lower_counts(root)?;
    if kind == ForgeKind::EventSchema {
        generic.revisions(root)?;
    }
    if kind == ForgeKind::Algorithm {
        generic.orders(root)?;
    }
    let residual = if kind == ForgeKind::Algorithm {
        generic.operations(root)?
    } else {
        Vec::new()
    };
    judge_at_members(root, content, label, parameters)?;
    Ok(residual)
}

/// Where a type is written in a document of one of the four kinds, as the
/// table of rules tells its positions apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Slot {
    /// A field of an event schema, or a union's tag.
    Field,
    /// An entry of a CBOR codec.
    Entry,
    /// A parameter of an algorithm's signature, or of an algorithm
    /// parameter's.
    Param,
    /// A signature's return; `total` where it declares no `may-fail`.
    Return { total: bool },
    /// A local or a constant of an algorithm's body.
    Local,
}

/// The slot the type attribute of `node`, in a document of `kind`, writes, or
/// `None` for an element whose type is no position of the document: an
/// import's argument is the imported generic's.
pub(crate) fn slot_of(kind: ForgeKind, node: &roxmltree::Node, sce_element: bool) -> Option<Slot> {
    let local = node.tag_name().name();
    match kind {
        ForgeKind::EventSchema | ForgeKind::Union if local == "data" => Some(Slot::Field),
        ForgeKind::Codec if local == "data" => Some(Slot::Entry),
        ForgeKind::Algorithm if sce_element => match local {
            "param" => Some(Slot::Param),
            "return" if node.attribute("type").is_some() => Some(Slot::Return {
                total: !matches!(
                    node.attribute("may-fail").map(str::trim),
                    Some("true" | "1")
                ),
            }),
            "var" | "const" => Some(Slot::Local),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `attr`, on an element (an `sce:` one where `sce_element`), writes a
/// type: the reading `crate::forge::type_param::hold_uses` makes of it.
pub(crate) fn holds_a_type(attr: &roxmltree::Attribute, sce_element: bool) -> bool {
    attr.name() == "type"
        && (attr.namespace() == Some(SCE_NAMESPACE) || (sce_element && attr.namespace().is_none()))
}

/// Each type parameter `ty`, written in `slot`, holds, with each site of the
/// table of rules it stands at, in the order the check once meets them: the
/// site of the constructor it stands in, then the site its slot puts a type at
/// its depth (docs/adr/0166, D4). What the check once holds to the rules, and
/// where the condition of data independence finds a parameter a map or a set
/// tells apart by equality (D7, [`crate::forge::data_independence`]).
pub(crate) fn sites(ty: &WrittenType, slot: Slot) -> Vec<(&str, Site)> {
    fn at<'t>(
        ty: &'t WrittenType,
        slot: Slot,
        depth: usize,
        from: Option<Site>,
        found: &mut Vec<(&'t str, Site)>,
    ) {
        let algorithm_slot = matches!(slot, Slot::Param | Slot::Return { .. } | Slot::Local);
        match ty {
            TypeOf::Param { name } => {
                let at_slot = match (slot, depth) {
                    (Slot::Field, _) => Some(Site::SchemaField),
                    (Slot::Entry, _) => Some(Site::CborEntry),
                    (Slot::Return { total: true }, 0) => Some(Site::TotalReturn),
                    (Slot::Local, 0) => Some(Site::WholeLocal),
                    (Slot::Param | Slot::Return { .. }, 0) => None,
                    (Slot::Param | Slot::Return { .. } | Slot::Local, _) => Some(Site::Nested),
                };
                for site in from.into_iter().chain(at_slot) {
                    found.push((name.as_str(), site));
                }
            }
            TypeOf::Optional { elem } => at(elem, slot, depth + 1, Some(Site::Optional), found),
            TypeOf::List { elem, .. } => {
                let from = algorithm_slot.then_some(Site::ListElement);
                at(elem, slot, depth + 1, from, found);
            }
            TypeOf::Map { key, value, .. } => {
                at(key, slot, depth + 1, Some(Site::Key), found);
                at(value, slot, depth + 1, None, found);
            }
            TypeOf::Set { key, .. } => at(key, slot, depth + 1, Some(Site::Key), found),
            TypeOf::Scalar(_)
            | TypeOf::Text { .. }
            | TypeOf::Regexp { .. }
            | TypeOf::Bytes { .. }
            | TypeOf::Record { .. }
            | TypeOf::Union { .. }
            | TypeOf::Decimal(_)
            | TypeOf::JsonObject(_)
            | TypeOf::Inductive { .. } => {}
        }
    }
    let mut found = Vec::new();
    at(ty, slot, 0, None, &mut found);
    found
}

/// Each `_x.types.$<name>.<read>` `text` writes, as the name and the read.
fn type_reads(text: &str) -> Vec<(&str, &str)> {
    const AT: &str = "_x.types.$";
    let word = |rest: &str| {
        rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len())
    };
    text.match_indices(AT)
        .filter_map(|(at, _)| {
            let rest = &text[at + AT.len()..];
            let name = &rest[..word(rest)];
            let read = rest[name.len()..].strip_prefix('.')?;
            Some((name, &read[..word(read)]))
        })
        .collect()
}

/// The `sce:` elements of the body of the algorithm `root`, `<sce:body>`
/// among them, in document order.
fn body_elements<'a, 'input>(
    root: &roxmltree::Node<'a, 'input>,
) -> impl Iterator<Item = roxmltree::Node<'a, 'input>> {
    root.descendants().filter(|node| {
        node.is_element() && node.tag_name().namespace() == Some(SCE_NAMESPACE) && in_body(node)
    })
}

/// What the expressions of an algorithm's body are typed in, as far as a
/// parameter's values go: each name's declared type, each algorithm
/// parameter's return, and the names called with arguments that are moved.
#[derive(Default)]
pub(crate) struct Scope {
    /// Each parameter, local and loop item by name, with its declared type.
    names: BTreeMap<String, WrittenType>,
    /// Each algorithm parameter by name, with its return.
    returns: BTreeMap<String, Option<WrittenType>>,
    /// Each name called whose arguments are moved, not read: an algorithm
    /// parameter and an imported algorithm's alias.
    callees: BTreeSet<String>,
    /// Each parameter of the signature declared `$T` at its top, a view, with
    /// the type parameter it views.
    views: BTreeMap<String, String>,
    /// The type parameter the signature's return is, at its top.
    returned: Option<String>,
    /// The signature's return.
    return_type: Option<WrittenType>,
    /// Each algorithm parameter by name, with the type of each of its
    /// parameters.
    takes: BTreeMap<String, Vec<WrittenType>>,
    /// Each algorithm the document imports, by its alias.
    imported: BTreeSet<String>,
}

impl Scope {
    /// The scope of the algorithm `root`, declaring `parameters`.
    pub(crate) fn of(root: &roxmltree::Node, parameters: &Parameters) -> Self {
        let mut scope = Self::default();
        let sce = |node: &roxmltree::Node, local: &str| {
            node.tag_name().namespace() == Some(SCE_NAMESPACE) && node.tag_name().name() == local
        };
        let read = |node: &roxmltree::Node| {
            node.attribute("type")
                .and_then(|text| WrittenType::read(text).ok())
        };
        for signature in root.children().filter(|node| sce(node, "signature")) {
            for node in signature.children().filter(roxmltree::Node::is_element) {
                let Some(ty) = read(&node) else {
                    continue;
                };
                let viewed = match &ty {
                    TypeOf::Param { name } => Some(name.clone()),
                    _ => None,
                };
                if sce(&node, "param") {
                    if let Some(name) = node.attribute("name") {
                        if let Some(viewed) = viewed {
                            scope.views.insert(name.to_string(), viewed);
                        }
                        scope.names.insert(name.to_string(), ty);
                    }
                } else if sce(&node, "return") {
                    scope.returned = viewed;
                    scope.return_type = Some(ty);
                }
            }
        }
        for import in root.children().filter(|node| sce(node, "import")) {
            if let Some(alias) = import.attribute("as") {
                let alias = alias.trim().to_string();
                if import.attribute("kind") == Some("algorithm") {
                    scope.imported.insert(alias.clone());
                }
                scope.callees.insert(alias);
            }
        }
        for algorithm in &parameters.algorithms {
            scope.returns.insert(
                algorithm.name.clone(),
                algorithm.signature.return_type.clone(),
            );
            scope.takes.insert(
                algorithm.name.clone(),
                algorithm
                    .signature
                    .params
                    .iter()
                    .map(|param| param.sce_type.clone())
                    .collect(),
            );
            scope.callees.insert(algorithm.name.clone());
        }
        for node in root.descendants().filter(roxmltree::Node::is_element) {
            if sce(&node, "var") {
                if let (Some(name), Some(ty)) = (node.attribute("name"), read(&node)) {
                    scope.names.insert(name.to_string(), ty);
                }
            } else if sce(&node, "foreach") {
                let element = node
                    .attribute("in")
                    .and_then(|list| scope.names.get(list.trim()))
                    .and_then(|ty| ty.list_elem())
                    .cloned();
                if let (Some(item), Some(element)) = (node.attribute("item"), element) {
                    scope.names.insert(item.to_string(), element);
                }
            }
        }
        scope
    }

    /// The type of the place `tree` reads, as far as a value of a type
    /// parameter goes: a name's declared type, a list's element and an
    /// algorithm parameter's return, and, where an import writes it, a field
    /// of an imported record or union and an imported algorithm's return.
    fn type_of(&self, tree: &TypedExpr) -> Option<Typed<'_>> {
        match &tree.kind {
            ExprKind::Ident(name) => self.names.get(name).map(Typed::Known),
            ExprKind::Index { object, .. } => match &object.kind {
                ExprKind::Ident(name) => self.names.get(name)?.list_elem().map(Typed::Known),
                _ => None,
            },
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Ident(name) => match self.returns.get(name) {
                    Some(returned) => returned.as_ref().map(Typed::Known),
                    None => self.imported.contains(name).then(|| {
                        Typed::Imported(ImportedPlace::Returned {
                            alias: name.clone(),
                        })
                    }),
                },
                _ => None,
            },
            ExprKind::Member { object, property } => match &object.kind {
                ExprKind::Ident(name) => match self.names.get(name)? {
                    owner @ (TypeOf::Record { .. } | TypeOf::Union { .. }) => {
                        Some(Typed::Imported(ImportedPlace::Field {
                            owner: owner.clone(),
                            field: property.clone(),
                            written: Vec::new(),
                        }))
                    }
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }

    /// The type of the parameter at `index` of the algorithm `callee`
    /// names: an algorithm parameter's, or, for an imported algorithm, the
    /// place its import types.
    fn argument_of(&self, callee: &str, index: usize) -> Option<Typed<'_>> {
        match self.takes.get(callee) {
            Some(params) => params.get(index).map(Typed::Known),
            None => self.imported.contains(callee).then(|| {
                Typed::Imported(ImportedPlace::Argument {
                    alias: callee.to_string(),
                    index,
                })
            }),
        }
    }
}

/// A generic document's parameters, with the classes each type parameter
/// holds, as the check once reads them.
pub(crate) struct Generic<'p> {
    parameters: &'p Parameters,
    held: BTreeMap<&'p str, BTreeSet<TypeClass>>,
    doc: &'p str,
}

impl<'p> Generic<'p> {
    pub(crate) fn new(parameters: &'p Parameters, doc: &'p str) -> Self {
        let held = parameters
            .types
            .iter()
            .map(|parameter| (parameter.name.as_str(), entailed(&parameter.classes)))
            .collect();
        Self {
            parameters,
            held,
            doc,
        }
    }

    /// The classes the type parameter `name` holds, or `None` for a name no
    /// type parameter has, which is refused where the use is read.
    fn held(&self, name: &str) -> Option<&BTreeSet<TypeClass>> {
        self.held.get(name)
    }

    /// Whether the type parameter `name` holds a numeric class, and so is
    /// judged at each member rather than as a type of its own.
    fn numeric(&self, name: &str) -> bool {
        self.held(name).is_some_and(|held| {
            held.contains(&TypeClass::Integer) || held.contains(&TypeClass::Float)
        })
    }

    /// The declaration of the type parameter `name`, as a refusal names it.
    fn declared(&self, name: &str) -> String {
        let classes: Vec<&str> = self
            .parameters
            .types
            .iter()
            .find(|parameter| parameter.name == name)
            .map(|parameter| {
                parameter
                    .classes
                    .iter()
                    .map(|class| class.as_attr())
                    .collect()
            })
            .unwrap_or_default();
        if classes.is_empty() {
            "declared with no class".to_string()
        } else {
            format!("of=\"{}\"", classes.join(" "))
        }
    }

    /// The refusal of `rule` at the type parameter `parameter`, written at
    /// `place`.
    fn class_not_held(&self, place: String, rule: &Rule, parameter: &str) -> ValidationError {
        ValidationError::ClassNotHeld {
            place,
            rule: rule.position.to_string(),
            parameter: parameter.to_string(),
            declared: self.declared(parameter),
            requirement: requirement(rule.needs, rule.basis),
            classes: rule
                .needs
                .iter()
                .map(|class| class.as_attr().to_string())
                .collect(),
        }
    }

    /// The refusal of `operation`, written as `what` in `text` on `node`, at
    /// the type parameter `parameter`.
    fn operation_refused(
        &self,
        node: &roxmltree::Node,
        text: &str,
        what: String,
        operation: Operation,
        parameter: &str,
    ) -> Located<ForgeError> {
        located(
            node,
            self.doc,
            self.operation_refusal(place_of(node, text), what, operation, parameter),
        )
    }

    /// The refusal of `operation`, written as `what` at `place`, at the type
    /// parameter `parameter`: a literal is named as a literal of the
    /// parameter's type.
    fn operation_refusal(
        &self,
        place: String,
        what: String,
        operation: Operation,
        parameter: &str,
    ) -> ValidationError {
        const BASIS: &str = "docs/adr/0166, D2";
        let granted = operation.granted_by();
        let (requirement, classes) = if granted.is_empty() {
            (
                format!(
                    "an operation no class grants: a value of a parameter's type is moved, \
                     compared where `key` holds and computed on where a numeric class holds, \
                     and read otherwise only through an algorithm parameter ({BASIS})"
                ),
                Vec::new(),
            )
        } else {
            (
                requirement(granted, BASIS),
                granted
                    .iter()
                    .map(|class| class.as_attr().to_string())
                    .collect(),
            )
        };
        let rule = match operation {
            Operation::Literal => format!("a literal of `${parameter}`"),
            _ => what,
        };
        ValidationError::ClassNotHeld {
            place,
            rule,
            parameter: parameter.to_string(),
            declared: self.declared(parameter),
            requirement,
            classes,
        }
    }

    /// Every type the document writes held to the rules of its position, and
    /// a union's case and a CBOR codec to theirs.
    fn positions(
        &self,
        root: &roxmltree::Node,
        kind: ForgeKind,
    ) -> Result<(), Located<ForgeError>> {
        let mut entry_parameter: Option<(roxmltree::Node, String)> = None;
        for node in root.descendants().filter(roxmltree::Node::is_element) {
            let sce_element = node.tag_name().namespace() == Some(SCE_NAMESPACE);
            let local = node.tag_name().name();
            if sce_element && local == "case" {
                let Some(name) = node
                    .attribute("record")
                    .and_then(|record| record.trim().strip_prefix('$'))
                else {
                    continue;
                };
                if let Some(rule) = self
                    .held(name)
                    .and_then(|held| unmet(Site::UnionCase, held))
                {
                    let place = format!("<sce:case record=\"${name}\">");
                    return Err(located(
                        &node,
                        self.doc,
                        self.class_not_held(place, rule, name),
                    ));
                }
                continue;
            }
            let Some(slot) = slot_of(kind, &node, sce_element) else {
                continue;
            };
            for attr in node.attributes() {
                if !holds_a_type(&attr, sce_element) || !attr.value().contains('$') {
                    continue;
                }
                let Ok(ty) = WrittenType::read(attr.value()) else {
                    continue;
                };
                let place = format!("<{local}> type=\"{}\"", attr.value());
                self.walk(&node, &place, &ty, slot)?;
                if slot == Slot::Entry && entry_parameter.is_none() {
                    if let Some(name) = ty.type_params().first() {
                        entry_parameter = Some((node, name.to_string()));
                    }
                }
            }
        }
        // A CBOR codec whose entry holds a parameter declares that its encode
        // may refuse a value: whether it can is decided per type and per
        // backend, and no class entails that it cannot.
        let declares = matches!(
            root.attribute((SCE_NAMESPACE, "encode-may-fail"))
                .map(str::trim),
            Some("true" | "1")
        );
        if let (Some((node, name)), false, Some(rule)) =
            (entry_parameter, declares, rule(Site::CborCodec))
        {
            let place = format!("<data> sce:type holding ${name}");
            return Err(located(
                &node,
                self.doc,
                self.class_not_held(place, rule, &name),
            ));
        }
        Ok(())
    }

    /// `ty`, written at `place` on `node` in `slot`, held at each parameter it
    /// holds to the rule of each site it stands at ([`sites`]).
    fn walk(
        &self,
        node: &roxmltree::Node,
        place: &str,
        ty: &WrittenType,
        slot: Slot,
    ) -> Result<(), Located<ForgeError>> {
        for (name, site) in sites(ty, slot) {
            if let Some(rule) = self.held(name).and_then(|held| unmet(site, held)) {
                return Err(located(
                    node,
                    self.doc,
                    self.class_not_held(place.to_string(), rule, name),
                ));
            }
        }
        Ok(())
    }

    /// Each order the type of a map or a set of the algorithm `root` names
    /// (docs/adr/0207, D1 and D2), held as far as the generic alone decides
    /// it. An order that names an algorithm parameter is held to that
    /// parameter's declared signature, a comparison of the map's key
    /// ([`crate::forge::map_order::declared`]): each instance imports the
    /// parameter's argument under the parameter's name, and an argument fits
    /// the signature (D3), so the order of every instance is then a
    /// comparison of its key. One that names neither a parameter nor an
    /// algorithm the generic imports names no comparison in any instance. The
    /// fit of an algorithm the generic imports is read of that import, and is
    /// judged where each instance reads its imports
    /// ([`crate::forge::map_order::check_algorithm`]).
    fn orders(&self, root: &roxmltree::Node) -> Result<(), Located<ForgeError>> {
        use crate::forge::map_order;
        let imported: BTreeMap<&str, &str> = root
            .children()
            .filter(|node| {
                node.tag_name().namespace() == Some(SCE_NAMESPACE)
                    && node.tag_name().name() == "import"
            })
            .filter_map(|node| Some((node.attribute("as")?.trim(), node.attribute("kind")?.trim())))
            .collect();
        let least = |name: &str| -> u64 {
            self.parameters
                .bounds
                .iter()
                .find(|declared| declared.name == name)
                .map_or(1, |declared| u64::from(declared.min))
        };
        for node in root.descendants().filter(roxmltree::Node::is_element) {
            let sce_element = node.tag_name().namespace() == Some(SCE_NAMESPACE);
            if slot_of(ForgeKind::Algorithm, &node, sce_element).is_none() {
                continue;
            }
            let local = node.tag_name().name();
            for attr in node.attributes() {
                if !holds_a_type(&attr, sce_element) {
                    continue;
                }
                let Ok(ty) = WrittenType::read(attr.value()) else {
                    continue;
                };
                for ordered in ty.ordered_maps() {
                    let alias = ordered.comparison;
                    let parameter = self
                        .parameters
                        .algorithms
                        .iter()
                        .find(|parameter| parameter.name == alias);
                    let why = match (parameter, imported.get(alias).copied()) {
                        (Some(parameter), _) => map_order::refusal(
                            &map_order::declared(&parameter.signature, ordered.key, &least),
                            ordered.key,
                        ),
                        (None, Some("algorithm")) => None,
                        (None, Some(kind)) => {
                            Some(format!("it is imported as a {kind}, not an algorithm"))
                        }
                        (None, None) => Some(map_order::UNDECLARED.to_string()),
                    };
                    let Some(why) = why else {
                        continue;
                    };
                    let element = match node.attribute("name") {
                        Some(name) => format!("<sce:{local} name=\"{name}\">"),
                        None => format!("<sce:{local}>"),
                    };
                    return Err(located(
                        &node,
                        self.doc,
                        ValidationError::MapOrderComparison {
                            element,
                            attr: "type".into(),
                            value: attr.value().to_string(),
                            rule: map_order::rule(alias, ordered.map, ordered.key, &why),
                        },
                    ));
                }
            }
        }
        Ok(())
    }

    /// Each lesser count `J` of a `[J..$N]` held to `J <= min` (docs/adr/0166,
    /// D4): the generic knows of `$N` only that it is at least its `min`.
    fn lower_counts(&self, root: &roxmltree::Node) -> Result<(), Located<ForgeError>> {
        for node in root.descendants().filter(roxmltree::Node::is_element) {
            for attr in node.attributes() {
                if attr.name() != "type" || !attr.value().contains('$') {
                    continue;
                }
                let Ok(ty) = WrittenType::read(attr.value()) else {
                    continue;
                };
                let Some((count, parameter, min)) = self.count_past_min(&ty) else {
                    continue;
                };
                return Err(located(
                    &node,
                    self.doc,
                    ValidationError::AttributeRuleViolated {
                        element: format!("<{}>", node.tag_name().name()),
                        attr: "type".into(),
                        value: attr.value().to_string(),
                        rule: format!(
                            "a lesser count of at most {min}, the min of ${parameter}, which the \
                             generic knows only to be at least that; this one writes {count} \
                             (docs/adr/0166, D4)"
                        ),
                    },
                ));
            }
        }
        Ok(())
    }

    /// The first lesser count of `ty` past the `min` of the bound parameter it
    /// counts up to, the parameter and its `min`.
    fn count_past_min(&self, ty: &WrittenType) -> Option<(u32, String, u32)> {
        let past = |bound: &Option<Bound>| {
            let bound = bound.as_ref()?;
            let parameter = bound.lone_parameter()?;
            let min = self
                .parameters
                .bounds
                .iter()
                .find(|declared| declared.name == parameter)?
                .min;
            (bound.min > min).then(|| (bound.min, parameter.to_string(), min))
        };
        match ty {
            TypeOf::Text { max } | TypeOf::Regexp { max } | TypeOf::Bytes { max } => past(max),
            TypeOf::List { elem, max } => past(max).or_else(|| self.count_past_min(elem)),
            TypeOf::Map {
                key, value, max, ..
            } => past(max)
                .or_else(|| self.count_past_min(key))
                .or_else(|| self.count_past_min(value)),
            TypeOf::Set { key, max, .. } => past(max).or_else(|| self.count_past_min(key)),
            TypeOf::Optional { elem } => self.count_past_min(elem),
            TypeOf::Scalar(_)
            | TypeOf::Record { .. }
            | TypeOf::Union { .. }
            | TypeOf::Decimal(_)
            | TypeOf::Param { .. }
            | TypeOf::JsonObject(_)
            | TypeOf::Inductive { .. } => None,
        }
    }

    /// The revisions of a generic event schema (docs/adr/0166, D3): a field a
    /// later revision adds names no parameter the first revision's fields do
    /// not (`type-param/revision-changes-parameters`), and one whose type holds
    /// a type parameter is read by a reader of an earlier record without a
    /// literal, or, at a parameter of a numeric class, by a literal every
    /// member holds, which the judgement at each member reads
    /// (`type-param/added-field-without-default`).
    fn revisions(&self, root: &roxmltree::Node) -> Result<(), Located<ForgeError>> {
        let fields: Vec<(roxmltree::Node, WrittenType, bool)> = root
            .descendants()
            .filter(|node| node.is_element() && node.tag_name().name() == "data")
            .filter_map(|node| {
                let ty = WrittenType::read(node.attribute((SCE_NAMESPACE, "type"))?).ok()?;
                let added = node.attribute((SCE_NAMESPACE, "since")).is_some();
                Some((node, ty, added))
            })
            .collect();
        let first: BTreeSet<String> = fields
            .iter()
            .filter(|(_, _, added)| !added)
            .flat_map(|(_, ty, _)| {
                ty.type_params()
                    .into_iter()
                    .chain(ty.bound_params())
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .collect();
        for (node, ty, added) in &fields {
            if !added {
                continue;
            }
            let field = node.attribute("id").unwrap_or_default().to_string();
            if let Some(parameter) = ty
                .type_params()
                .into_iter()
                .chain(ty.bound_params())
                .find(|name| !first.contains(*name))
            {
                return Err(located(
                    node,
                    self.doc,
                    ValidationError::RevisionChangesParameters {
                        field,
                        parameter: parameter.to_string(),
                    },
                ));
            }
            let Some(parameter) = ty.type_params().first().map(|name| name.to_string()) else {
                continue;
            };
            let read_without_literal = matches!(ty, TypeOf::Optional { .. } | TypeOf::List { .. });
            let literal_at_each_member = matches!(ty, TypeOf::Param { name } if self.numeric(name))
                && node.attribute((SCE_NAMESPACE, "default")).is_some();
            if read_without_literal || literal_at_each_member {
                continue;
            }
            return Err(located(
                node,
                self.doc,
                ValidationError::AddedFieldWithoutDefault {
                    field,
                    written: ty.to_string(),
                    parameter,
                },
            ));
        }
        Ok(())
    }

    /// The operations of an algorithm's body on values of its type parameters
    /// (docs/adr/0166, D2 and D4), and each value returned where the
    /// signature returns `$T`: a parameter declared `$T`, a view
    /// ([`Generic::view_returned`]), and any value at all
    /// ([`Generic::value_returned`]). Each operation reached through a place
    /// an import types is answered, to be judged where the imports are read.
    fn operations(&self, root: &roxmltree::Node) -> Result<Vec<Residual>, Located<ForgeError>> {
        let scope = Scope::of(root, self.parameters);
        let mut residual = Vec::new();
        for Reached {
            node,
            text,
            what,
            operation,
            value,
        } in self.reach(root, &scope, Followed::NonNumeric)
        {
            match value {
                Value::Param(parameter) => {
                    if self
                        .held(&parameter)
                        .is_some_and(|held| !grants(operation, held))
                    {
                        return Err(
                            self.operation_refused(&node, &text, what, operation, &parameter)
                        );
                    }
                }
                Value::Imported(value) => {
                    let position = node.document().place_at(node.range().start);
                    residual.push(Residual {
                        line: Some(position.row),
                        col: Some(position.col),
                        place: place_of(&node, &text),
                        what,
                        operation,
                        value,
                    });
                }
            }
        }
        for node in body_elements(root) {
            if node.tag_name().name() != "return" {
                continue;
            }
            let Some(text) = node.attribute("expr") else {
                continue;
            };
            let Ok(tree) = parse_to_ast(text.trim()) else {
                continue;
            };
            self.view_returned(&scope, &node, text, &tree)?;
            self.value_returned(&scope, &node, text)?;
        }
        Ok(residual)
    }

    /// Every operation on a value of a type parameter `followed` follows in
    /// the body of the algorithm `root` (whose names `scope` types), and
    /// every read of `_x.types.$W.bits`, `.min` and `.max` anywhere in it,
    /// each where it is written: the reads first, then the body's operations,
    /// each in document order. A literal written where a value of a type
    /// parameter stands is one ([`Operation::Literal`]). What the check once
    /// holds to the classes (docs/adr/0166, D4), and what the condition of
    /// data independence is computed from (D7,
    /// [`crate::forge::data_independence`]): one walk, so the two read the
    /// same operations.
    pub(crate) fn reach<'a, 'input>(
        &self,
        root: &roxmltree::Node<'a, 'input>,
        scope: &Scope,
        followed: Followed,
    ) -> Vec<Reached<'a, 'input>> {
        let mut reached = Vec::new();
        for node in root.descendants().filter(roxmltree::Node::is_element) {
            for attr in node.attributes() {
                for (name, read) in type_reads(attr.value()) {
                    let operation = match read {
                        "bits" => Operation::Width,
                        "min" | "max" => Operation::Extremes,
                        _ => continue,
                    };
                    if self.held(name).is_some() {
                        reached.push(Reached {
                            node,
                            text: attr.value().to_string(),
                            what: format!("`_x.types.${name}.{read}`"),
                            operation,
                            value: Value::Param(name.to_string()),
                        });
                    }
                }
            }
        }
        for node in body_elements(root) {
            if node.tag_name().name() == "foreach" {
                if let Some(list) = node.attribute("in") {
                    if let Some(value) = self.value_named(scope, list.trim(), followed) {
                        reached.push(Reached {
                            node,
                            text: list.to_string(),
                            what: "a <sce:foreach> over it".to_string(),
                            operation: Operation::Ungranted,
                            value,
                        });
                    }
                }
            }
            self.statement(scope, followed, node, &mut reached);
            for attr in BODY_EXPRESSIONS.iter().copied() {
                let Some(text) = node.attribute(attr) else {
                    continue;
                };
                let Ok(tree) = parse_to_ast(text.trim()) else {
                    continue;
                };
                if attr == "cond" {
                    if let Some(value) = self.value_of(scope, &tree, followed) {
                        reached.push(Reached {
                            node,
                            text: text.to_string(),
                            what: "a condition".to_string(),
                            operation: Operation::Ungranted,
                            value,
                        });
                    }
                }
                self.expression(scope, followed, node, text, &tree, &mut reached);
            }
        }
        reached
    }

    /// Each literal the statement `node` writes into a place of its own,
    /// added to `reached`: a local's `init`, an `<sce:assign>`'s value, a
    /// `<sce:return>`'s, an `<sce:append>`'s, an `<sce:put>`'s key and value,
    /// an `<sce:remove>`'s key, each argument of an `<sce:call>`, and the
    /// field of an imported record or union an `<sce:set>` writes. The
    /// arguments of an `<sce:call>` are read for their operations too.
    fn statement<'a, 'input>(
        &self,
        scope: &Scope,
        followed: Followed,
        node: roxmltree::Node<'a, 'input>,
        reached: &mut Vec<Reached<'a, 'input>>,
    ) {
        let attr = |name: &str| {
            let text = node.attribute(name)?;
            parse_to_ast(text.trim()).ok().map(|tree| (text, tree))
        };
        let target = || {
            node.attribute("target")
                .and_then(|text| scope.names.get(text.trim()))
        };
        match node.tag_name().name() {
            "var" => {
                let declared = node
                    .attribute("type")
                    .and_then(|text| WrittenType::read(text).ok());
                if let (Some(ty), Some((text, tree))) = (declared.as_ref(), attr("init")) {
                    reached.extend(self.literal_reached(
                        node,
                        text,
                        Some(Typed::Known(ty)),
                        &tree,
                        followed,
                    ));
                }
            }
            "assign" => {
                if let (Some((_, place)), Some((text, tree))) = (attr("target"), attr("expr")) {
                    reached.extend(self.literal_reached(
                        node,
                        text,
                        scope.type_of(&place),
                        &tree,
                        followed,
                    ));
                }
            }
            "return" => {
                if let Some((text, tree)) = attr("expr") {
                    reached.extend(self.literal_reached(
                        node,
                        text,
                        scope.return_type.as_ref().map(Typed::Known),
                        &tree,
                        followed,
                    ));
                }
            }
            "append" => {
                if let (Some(list), Some((text, tree))) = (target(), attr("expr")) {
                    reached.extend(self.literal_reached(
                        node,
                        text,
                        list.list_elem().map(Typed::Known),
                        &tree,
                        followed,
                    ));
                }
            }
            "put" | "remove" => {
                let Some(map) = target() else {
                    return;
                };
                for (name, ty) in [("key", map.map_key()), ("expr", map.map_value())] {
                    if let Some((text, tree)) = attr(name) {
                        reached.extend(self.literal_reached(
                            node,
                            text,
                            ty.map(Typed::Known),
                            &tree,
                            followed,
                        ));
                    }
                }
            }
            "call" => {
                let (Some(callee), Some(list)) = (node.attribute("target"), node.attribute("args"))
                else {
                    return;
                };
                let Ok(ranges) = argument_ranges(list) else {
                    return;
                };
                for (index, range) in ranges.into_iter().enumerate() {
                    let Some(Ok(tree)) = list.get(range).map(|text| parse_to_ast(text.trim()))
                    else {
                        continue;
                    };
                    reached.extend(self.literal_reached(
                        node,
                        list,
                        scope.argument_of(callee.trim(), index),
                        &tree,
                        followed,
                    ));
                    self.expression(scope, followed, node, list, &tree, reached);
                }
            }
            "set" => {
                let Some(parent) = node.parent_element() else {
                    return;
                };
                let owner = parent
                    .attribute("type")
                    .and_then(|text| WrittenType::read(text).ok());
                let (
                    Some(owner @ (TypeOf::Record { .. } | TypeOf::Union { .. })),
                    Some(field),
                    Some((text, tree)),
                ) = (owner, node.attribute("name"), attr("expr"))
                else {
                    return;
                };
                let written = parent
                    .children()
                    .filter(|child| child.is_element() && child.tag_name().name() == "set")
                    .filter_map(|set| {
                        Some((
                            set.attribute("name")?.trim().to_string(),
                            set.attribute("expr")?.trim().to_string(),
                        ))
                    })
                    .collect();
                let place = ImportedPlace::Field {
                    owner,
                    field: field.trim().to_string(),
                    written,
                };
                reached.extend(self.literal_reached(
                    node,
                    text,
                    Some(Typed::Imported(place)),
                    &tree,
                    followed,
                ));
            }
            _ => {}
        }
    }

    /// The literal `tree`, written as `text` on `node` at a place of
    /// `typed`, as an operation on the value of a type parameter `followed`
    /// follows it stands as: a constant at a place of `$T` or
    /// `optional<$T>`, and `null` at a place of `$T` whole. `None` where
    /// `tree` is no literal or the place holds no such value.
    fn literal_reached<'a, 'input>(
        &self,
        node: roxmltree::Node<'a, 'input>,
        text: &str,
        typed: Option<Typed<'_>>,
        tree: &TypedExpr,
        followed: Followed,
    ) -> Option<Reached<'a, 'input>> {
        let literal = literal_of(tree)?;
        let value = self.value_in(typed?, literal == Literal::Constant, followed)?;
        Some(Reached {
            node,
            text: text.to_string(),
            what: "a literal".to_string(),
            operation: Operation::Literal,
            value,
        })
    }

    /// Whether a walk that follows `followed` follows the values of the type
    /// parameter `name`.
    fn follows(&self, followed: Followed, name: &str) -> bool {
        match followed {
            Followed::NonNumeric => !self.numeric(name),
            Followed::Every => true,
        }
    }

    /// The value a place of `typed` holds, where it is a value of a type
    /// parameter `followed` follows, or a place an import types; where
    /// `optional` holds, a place of `optional<$T>` holds a value of `$T`.
    fn value_in(&self, typed: Typed<'_>, optional: bool, followed: Followed) -> Option<Value> {
        match typed {
            Typed::Known(ty) => param_of(ty, optional)
                .filter(|name| self.follows(followed, name))
                .map(|name| Value::Param(name.to_string())),
            Typed::Imported(place) => Some(Value::Imported(ImportedValue { place, optional })),
        }
    }

    /// The value of a type parameter `followed` follows that the name
    /// `name` holds, if it holds one.
    fn value_named(&self, scope: &Scope, name: &str, followed: Followed) -> Option<Value> {
        self.value_in(Typed::Known(scope.names.get(name)?), false, followed)
    }

    /// The value of a type parameter `followed` follows that `tree` is, if
    /// it is one ([`Scope::type_of`]): a name declared `$T`, an element of a
    /// list of `$T`, a call of an algorithm parameter that returns `$T`, or
    /// a branch of a conditional that is one; or a field of an imported
    /// record or union, or a call of an imported algorithm, whose import
    /// tells.
    fn value_of(&self, scope: &Scope, tree: &TypedExpr, followed: Followed) -> Option<Value> {
        if let ExprKind::Conditional {
            consequent,
            alternate,
            ..
        } = &tree.kind
        {
            return self
                .value_of(scope, consequent, followed)
                .or_else(|| self.value_of(scope, alternate, followed));
        }
        self.value_in(scope.type_of(tree)?, false, followed)
    }

    /// Each operation of `tree`, written as `text` on `node`, on a value of a
    /// type parameter `followed` follows, added to `reached` in the order
    /// the tree is written: a literal beside a value an operator reads, and
    /// one given as an argument where the callee's parameter is a value,
    /// after the operation.
    fn expression<'a, 'input>(
        &self,
        scope: &Scope,
        followed: Followed,
        node: roxmltree::Node<'a, 'input>,
        text: &str,
        tree: &TypedExpr,
        reached: &mut Vec<Reached<'a, 'input>>,
    ) {
        let found: Option<(Operation, String, Value)> = match &tree.kind {
            ExprKind::Binary { op, left, right } => self
                .value_of(scope, left, followed)
                .or_else(|| self.value_of(scope, right, followed))
                .map(|value| {
                    let operation = match op {
                        BinOp::StrictEq | BinOp::StrictNeq => Operation::Equality,
                        BinOp::And | BinOp::Or | BinOp::Coalesce => Operation::Ungranted,
                        BinOp::Add
                        | BinOp::Sub
                        | BinOp::Mul
                        | BinOp::Div
                        | BinOp::Mod
                        | BinOp::Lt
                        | BinOp::Gt
                        | BinOp::LtEq
                        | BinOp::GtEq
                        | BinOp::BitAnd
                        | BinOp::BitOr
                        | BinOp::BitXor
                        | BinOp::Shl
                        | BinOp::Shr
                        | BinOp::UShr => Operation::Arithmetic,
                    };
                    (operation, format!("`{}`", op.token()), value)
                }),
            ExprKind::Unary { op, operand } => {
                self.value_of(scope, operand, followed).map(|value| {
                    let (operation, token) = match op {
                        UnaryOp::Not => (Operation::Ungranted, "!"),
                        UnaryOp::Neg => (Operation::Arithmetic, "-"),
                        UnaryOp::Pos => (Operation::Arithmetic, "+"),
                        UnaryOp::BitNot => (Operation::Arithmetic, "~"),
                    };
                    (operation, format!("`{token}`"), value)
                })
            }
            ExprKind::Member { object, property } => {
                self.value_of(scope, object, followed).map(|value| {
                    (
                        Operation::Ungranted,
                        format!("a read of `.{property}`"),
                        value,
                    )
                })
            }
            ExprKind::Index { object, .. } => self
                .value_of(scope, object, followed)
                .map(|value| (Operation::Ungranted, "an index".to_string(), value)),
            ExprKind::Call { callee, args, .. } => {
                let (called, moved) = match &callee.kind {
                    ExprKind::Ident(callee) => (callee.as_str(), scope.callees.contains(callee)),
                    ExprKind::Member { .. } => ("a member", true),
                    _ => ("a function", false),
                };
                if moved {
                    None
                } else {
                    args.iter()
                        .find_map(|arg| self.value_of(scope, arg, followed))
                        .map(|value| {
                            (
                                Operation::Ungranted,
                                format!("an argument of `{called}`"),
                                value,
                            )
                        })
                }
            }
            _ => None,
        };
        if let Some((operation, what, value)) = found {
            reached.push(Reached {
                node,
                text: text.to_string(),
                what,
                operation,
                value,
            });
        }
        match &tree.kind {
            ExprKind::Binary { left, right, .. } => {
                for (literal, beside) in [(right, left), (left, right)] {
                    reached.extend(self.literal_reached(
                        node,
                        text,
                        scope.type_of(beside),
                        literal,
                        followed,
                    ));
                }
            }
            ExprKind::Call { callee, args, .. } => {
                if let ExprKind::Ident(callee) = &callee.kind {
                    for (index, arg) in args.iter().enumerate() {
                        reached.extend(self.literal_reached(
                            node,
                            text,
                            scope.argument_of(callee, index),
                            arg,
                            followed,
                        ));
                    }
                }
            }
            _ => {}
        }
        for child in tree.children() {
            self.expression(scope, followed, node, text, child, reached);
        }
    }

    /// A `<sce:return>` of a parameter declared `$T`, a view, where the
    /// signature returns `$T`: the view stands in a place of `$T` only where
    /// `fixed` holds (docs/adr/0166, D3). A conditional returns the value of
    /// one of its branches and `??` the value of one of its operands, so a
    /// view either holds is returned as well, and judged alike.
    fn view_returned(
        &self,
        scope: &Scope,
        node: &roxmltree::Node,
        text: &str,
        tree: &TypedExpr,
    ) -> Result<(), Located<ForgeError>> {
        let name = match &tree.kind {
            ExprKind::Ident(name) => name,
            ExprKind::Conditional {
                consequent,
                alternate,
                ..
            } => {
                self.view_returned(scope, node, text, consequent)?;
                return self.view_returned(scope, node, text, alternate);
            }
            ExprKind::Binary {
                op: BinOp::Coalesce,
                left,
                right,
            } => {
                self.view_returned(scope, node, text, left)?;
                return self.view_returned(scope, node, text, right);
            }
            _ => return Ok(()),
        };
        let (Some(viewed), Some(returned)) = (scope.views.get(name), scope.returned.as_ref())
        else {
            return Ok(());
        };
        if viewed != returned {
            return Ok(());
        }
        match self
            .held(viewed)
            .and_then(|held| unmet(Site::ViewInPlace, held))
        {
            Some(rule) => {
                let place = format!("<return> expr=\"{}\"", text.trim());
                Err(located(
                    node,
                    self.doc,
                    self.class_not_held(place, rule, viewed),
                ))
            }
            None => Ok(()),
        }
    }

    /// A `<sce:return>` of a value where the signature returns `$T`. An
    /// algorithm returns a byte string or a list only as the buffer its body
    /// builds (SCE_FORGE.md section 4.12), and a body builds none of `$T`: a
    /// local of `$T` is initialised whole ([`Site::WholeLocal`]). So whatever
    /// the expression is, the instance at a byte string or a list returns a
    /// value that is no buffer of its body, and the value is returned only
    /// where a class of `$T` says it is neither at its top. A view returned
    /// by name is refused first, by the rule of its own
    /// ([`Generic::view_returned`]).
    fn value_returned(
        &self,
        scope: &Scope,
        node: &roxmltree::Node,
        text: &str,
    ) -> Result<(), Located<ForgeError>> {
        let Some(returned) = scope.returned.as_ref() else {
            return Ok(());
        };
        match self
            .held(returned)
            .and_then(|held| unmet(Site::ReturnedValue, held))
        {
            Some(rule) => {
                let place = format!("<return> expr=\"{}\"", text.trim());
                Err(located(
                    node,
                    self.doc,
                    self.class_not_held(place, rule, returned),
                ))
            }
            None => Ok(()),
        }
    }
}

/// The attributes of an element of an algorithm's body that hold an
/// expression the check once types.
pub(crate) const BODY_EXPRESSIONS: &[&str] = &["expr", "init", "cond", "key"];

/// Whether `node` is in an algorithm's `<sce:body>`.
pub(crate) fn in_body(node: &roxmltree::Node) -> bool {
    node.ancestors().any(|ancestor| {
        ancestor.tag_name().namespace() == Some(SCE_NAMESPACE)
            && ancestor.tag_name().name() == "body"
    })
}

/// The typing the check once gives the values of an algorithm's body
/// (docs/adr/0166, D2): the type parameter a value is of, read by the walk
/// of the body ([`Generic::value_of`]), a place an import types read through
/// the import, as the generic it names ([`imported_parameter`]). What an
/// instance reads to write a key's comparison in the form D2 gives it
/// (`crate::forge::instance`), so the comparisons it writes so are the ones
/// the check once judged as a key's.
pub(crate) struct BodyTyping<'p> {
    generic: Generic<'p>,
    scope: Scope,
    imports: &'p [ForgeImport],
    base_dir: &'p Path,
}

impl<'p> BodyTyping<'p> {
    /// The typing of the body of the algorithm `root`, declaring
    /// `parameters` and importing `imports`, written relative to
    /// `base_dir`.
    pub(crate) fn of(
        root: &roxmltree::Node,
        parameters: &'p Parameters,
        imports: &'p [ForgeImport],
        base_dir: &'p Path,
    ) -> Self {
        Self {
            generic: Generic::new(parameters, ""),
            scope: Scope::of(root, parameters),
            imports,
            base_dir,
        }
    }

    /// The type parameter whose value `tree` compares with `===` or `!==`,
    /// and whether it is `!==`; `None` where `tree` is no such comparison.
    pub(crate) fn compared(&self, tree: &TypedExpr) -> Option<(String, bool)> {
        let ExprKind::Binary { op, left, right } = &tree.kind else {
            return None;
        };
        let negated = match op {
            BinOp::StrictEq => false,
            BinOp::StrictNeq => true,
            _ => return None,
        };
        let parameter = [left, right].into_iter().find_map(|operand| {
            match self
                .generic
                .value_of(&self.scope, operand, Followed::Every)?
            {
                Value::Param(name) => Some(name),
                Value::Imported(value) => imported_parameter(self.imports, self.base_dir, &value),
            }
        })?;
        Some((parameter, negated))
    }
}

/// Whether `ty`, a type that names no parameter, written in the names of
/// `scope`, holds `class` (docs/adr/0166, D2): the predicate an argument is
/// held to, asked of a type no import passes. What decides whether the type
/// of a record's field is one a variable of an arm stands for
/// (docs/adr/0209, D3).
pub(crate) fn holds_class(ty: &WrittenType, class: TypeClass, scope: &TypeScope) -> bool {
    let none = Parameters::default();
    Generic::new(&none, "").misfit(ty, class, scope).is_none()
}

// ── The arguments an import passes ──────────────────────────────────────────

/// Every import of `importer` (read from `base_dir`) that passes arguments, held
/// to the generic it names (docs/adr/0166, D3 and D4): each parameter has its
/// one argument, each type argument holds its parameter's classes, each bound
/// is at least its parameter's `min`, each algorithm's signature fits, and an
/// argument that is the importer's own parameter meets the rules of the
/// position the import puts it in. Run where the importer's imports are read
/// for generation, before any of them is read as an instance.
///
/// Then each operation of the importer's body the check once reached through
/// a place an import types, held to the classes as the body's
/// own operations are, now the imports tell whether the place is a value of
/// a type parameter.
pub fn check_imports(
    importer: &ParsedForge,
    base_dir: &Path,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    // docs/adr/0209, D5: what an arm's imports pass is judged in the arm's
    // form, where they are the form's own imports.
    for form in &importer.parameters.forms {
        check_imports(form, base_dir, doc_name)?;
    }
    let generic = Generic::new(&importer.parameters, doc_name);
    if importer
        .imports
        .iter()
        .any(|import| !import.arguments.is_empty())
    {
        let scope = crate::forge::import_source::type_scope(&importer.imports, base_dir);
        for import in &importer.imports {
            if import.arguments.is_empty() {
                continue;
            }
            // A missing or unreadable document is the import pass's to report.
            let Ok(source) = ImportSource::read(base_dir, import) else {
                continue;
            };
            let Some(imported) =
                crate::forge::parser::parse_forge_with_imports(&source.content, source.label())?
            else {
                continue;
            };
            generic.arguments(importer, import, &imported, &scope, base_dir)?;
        }
    }
    generic.residuals(importer, base_dir)
}

/// An import read as the generic it names ([`read_import`]).
struct ImportRead<'i> {
    import: &'i ForgeImport,
    parsed: ParsedForge,
    /// The directory the imported document's own imports are written
    /// relative to.
    dir: PathBuf,
}

/// The import of `imports` aliased `alias`, of `kind`, read from `base_dir`
/// and parsed as the generic it names, never as the instance its arguments
/// make. `None` where it is missing, unreadable or refused, which the import
/// pass reports.
fn read_import<'i>(
    imports: &'i [ForgeImport],
    base_dir: &Path,
    alias: &str,
    kind: ForgeKind,
) -> Option<ImportRead<'i>> {
    let import = imports
        .iter()
        .find(|import| import.alias == alias && import.kind == kind)?;
    let source = ImportSource::read(base_dir, import).ok()?;
    let parsed =
        crate::forge::parser::parse_forge_with_imports(&source.content, source.label()).ok()??;
    let dir = source
        .path
        .parent()
        .map_or_else(|| base_dir.to_path_buf(), Path::to_path_buf);
    Some(ImportRead {
        import,
        parsed,
        dir,
    })
}

/// The type of `place`, which an import of `imports` (written relative to
/// `base_dir`) types, in the importing document's names: what the imported
/// document declares there, each of its parameters written as the argument
/// the import gives it. `None` where an import cannot be read.
pub(crate) fn imported_type(
    imports: &[ForgeImport],
    base_dir: &Path,
    place: &ImportedPlace,
) -> Option<WrittenType> {
    match place {
        ImportedPlace::Argument { alias, .. } | ImportedPlace::Returned { alias } => {
            let read = read_import(imports, base_dir, alias, ForgeKind::Algorithm)?;
            let ForgeDocument::Algorithm(model) = &read.parsed.document else {
                return None;
            };
            let ty = match place {
                ImportedPlace::Argument { index, .. } => {
                    &model.signature.params.get(*index)?.sce_type
                }
                _ => model.signature.return_type.as_ref()?,
            };
            Some(substitute(ty, &read.import.arguments.types))
        }
        ImportedPlace::Field {
            owner,
            field,
            written,
        } => field_type(imports, base_dir, owner, field, written),
    }
}

/// The type of the field `field` of a value of `owner`, a record or a union
/// `imports` (written relative to `base_dir`) names, in the importing
/// document's names: the record's field, at the arguments its import gives;
/// for a union, the field of the case `written` sets the tag to, or, where
/// it sets none, of the first case whose record declares the field.
fn field_type(
    imports: &[ForgeImport],
    base_dir: &Path,
    owner: &WrittenType,
    field: &str,
    written: &[(String, String)],
) -> Option<WrittenType> {
    match owner {
        TypeOf::Record { alias } => {
            let read = read_import(imports, base_dir, alias, ForgeKind::EventSchema)?;
            let ForgeDocument::EventSchema(schema) = &read.parsed.document else {
                return None;
            };
            let ty = schema
                .fields
                .iter()
                .find(|declared| declared.id == field)?
                .sce_type
                .written();
            Some(substitute(&ty, &read.import.arguments.types))
        }
        TypeOf::Union { alias } => {
            let read = read_import(imports, base_dir, alias, ForgeKind::Union)?;
            let ForgeDocument::Union(model) = &read.parsed.document else {
                return None;
            };
            let named = written
                .iter()
                .find(|(name, _)| *name == model.tag)
                .and_then(|(_, expr)| expr.rsplit('.').next())
                .and_then(|variant| model.case(variant));
            let cases: Vec<_> = match named {
                Some(case) => vec![case],
                None => model.cases.iter().collect(),
            };
            cases
                .into_iter()
                .filter_map(|case| case.record.as_deref())
                .find_map(|record| match record.strip_prefix('$') {
                    // A case that is the union's parameter holds the record
                    // the import gives it, in the importing document's names.
                    Some(parameter) => {
                        let given = substitute(
                            &TypeOf::Param {
                                name: parameter.to_string(),
                            },
                            &read.import.arguments.types,
                        );
                        match given {
                            TypeOf::Record { .. } => {
                                field_type(imports, base_dir, &given, field, &[])
                            }
                            _ => None,
                        }
                    }
                    None => field_type(
                        &read.parsed.imports,
                        &read.dir,
                        &TypeOf::Record {
                            alias: record.to_string(),
                        },
                        field,
                        &[],
                    )
                    .map(|ty| substitute(&ty, &read.import.arguments.types)),
                })
        }
        _ => None,
    }
}

/// The type parameter of the importing document `value` is a value of, read
/// through its imports (written relative to `base_dir`), if it is one.
pub(crate) fn imported_parameter(
    imports: &[ForgeImport],
    base_dir: &Path,
    value: &ImportedValue,
) -> Option<String> {
    let ty = imported_type(imports, base_dir, &value.place)?;
    param_of(&ty, value.optional).map(str::to_string)
}

impl Generic<'_> {
    /// Each operation of `importer`'s body the check once reached through a
    /// place an import types ([`Residual`]), read from `base_dir`: where the
    /// place is a value of a type parameter of no numeric class, refused
    /// where no class of the parameter grants the operation. A numeric
    /// parameter's is judged at each member.
    fn residuals(
        &self,
        importer: &ParsedForge,
        base_dir: &Path,
    ) -> Result<(), Located<ForgeError>> {
        for residual in &self.parameters.residual {
            let Some(parameter) = imported_parameter(&importer.imports, base_dir, &residual.value)
            else {
                continue;
            };
            if !self.follows(Followed::NonNumeric, &parameter) {
                continue;
            }
            if self
                .held(&parameter)
                .is_some_and(|held| !grants(residual.operation, held))
            {
                let refusal = self.operation_refusal(
                    residual.place.clone(),
                    residual.what.clone(),
                    residual.operation,
                    &parameter,
                );
                return Err(Located::new(
                    ForgeError::from(refusal),
                    self.doc,
                    residual.line,
                    residual.col,
                ));
            }
        }
        Ok(())
    }

    /// The arguments `import`, of `importer`, passes `imported`.
    fn arguments(
        &self,
        importer: &ParsedForge,
        import: &ForgeImport,
        imported: &ParsedForge,
        scope: &TypeScope,
        base_dir: &Path,
    ) -> Result<(), Located<ForgeError>> {
        let at = |error: ForgeError| Located::new(error, self.doc, import.line, None);
        let site = format!("<sce:import src=\"{}\">", import.src);
        let document = imported.document.name().to_string();
        crate::forge::type_param::hold_arguments(
            &imported.parameters,
            &import.arguments,
            &site,
            &document,
        )
        .map_err(|refused| at(refused.into()))?;
        let outside = |argument: String, reason: String| {
            at(ImportError::ArgumentOutsideClass {
                site: site.clone(),
                argument,
                reason,
            }
            .into())
        };
        for argument in &import.arguments.types {
            let Some(declared) = imported
                .parameters
                .types
                .iter()
                .find(|parameter| parameter.name == argument.name)
            else {
                continue;
            };
            let misfit = declared
                .classes
                .iter()
                .find_map(|class| Some((*class, self.misfit(&argument.ty, *class, scope)?)));
            if let Some((class, why)) = misfit {
                return Err(outside(
                    format!("the type argument `{}`", argument.name),
                    format!(
                        "is `{}`, which does not hold the class `{}` the type parameter `{}` \
                         of `{document}` declares: {why}",
                        argument.ty,
                        class.as_attr(),
                        declared.name
                    ),
                ));
            }
        }
        for argument in &import.arguments.bounds {
            let Some(declared) = imported
                .parameters
                .bounds
                .iter()
                .find(|parameter| parameter.name == argument.name)
            else {
                continue;
            };
            // An argument of the importer's own bound parameters, alone or an
            // expression of them, is at least its value where each is at its
            // `min` (docs/adr/0192, D2); one the importer does not declare is
            // the importer's own refusal (`type-param/unknown-parameter`).
            let least = match &argument.bound.expr {
                Some(expr) => {
                    let declared = |name: &str| {
                        self.parameters
                            .bounds
                            .iter()
                            .find(|own| own.name == name)
                            .map(|own| own.min)
                    };
                    if argument
                        .bound
                        .parameters()
                        .iter()
                        .any(|name| declared(name).is_none())
                    {
                        continue;
                    }
                    expr.least(&|name| declared(name).map_or(1, u64::from))
                }
                None => u64::from(argument.bound.max),
            };
            if least < u64::from(declared.min) {
                return Err(outside(
                    format!("the bound argument `{}`", argument.name),
                    format!(
                        "is at least {least}, below the min {} the bound parameter `{}` of \
                         `{document}` declares",
                        declared.min, declared.name
                    ),
                ));
            }
        }
        for argument in &import.arguments.algorithms {
            let Some(declared) = imported
                .parameters
                .algorithms
                .iter()
                .find(|parameter| parameter.name == argument.name)
            else {
                continue;
            };
            let name = format!("the algorithm argument `{}`", argument.name);
            let Some(given) = self.algorithm_named(importer, &argument.alias, base_dir) else {
                return Err(outside(
                    name,
                    format!(
                        "names `{}`, which is no algorithm the importer imports or declares",
                        argument.alias
                    ),
                ));
            };
            if let Some(why) = signature_misfit(&declared.signature, &given, &import.arguments) {
                return Err(outside(
                    name,
                    format!(
                        "names `{}`, whose signature does not fit the one `{}` of `{document}` \
                         declares: {why}",
                        argument.alias, declared.name
                    ),
                ));
            }
        }
        self.rules_at_import(importer, import, imported)
    }

    /// The rules an argument that is the importer's own type parameter meets
    /// at the position the import puts it in (docs/adr/0166, D4): a CBOR
    /// codec imported at it, and a field of a record an algorithm names.
    fn rules_at_import(
        &self,
        importer: &ParsedForge,
        import: &ForgeImport,
        imported: &ParsedForge,
    ) -> Result<(), Located<ForgeError>> {
        let refuse = |rule: &Rule, parameter: &str| -> Located<ForgeError> {
            let place = format!("<sce:import src=\"{}\">", import.src);
            Located::new(
                ForgeError::from(self.class_not_held(place, rule, parameter)),
                self.doc,
                import.line,
                None,
            )
        };
        let named_by_an_algorithm = importer.document.kind() == ForgeKind::Algorithm;
        for argument in &import.arguments.types {
            if import.kind == ForgeKind::Codec {
                for name in argument.ty.type_params() {
                    if let Some(rule) = self
                        .held(name)
                        .and_then(|held| unmet(Site::CborImport, held))
                    {
                        return Err(refuse(rule, name));
                    }
                }
            }
            let (true, TypeOf::Param { name: own }, ForgeDocument::EventSchema(schema)) =
                (named_by_an_algorithm, &argument.ty, &imported.document)
            else {
                continue;
            };
            let holds_a_field = schema.fields.iter().any(
                |field| matches!(&field.sce_type, TypeOf::Param { name } if *name == argument.name),
            );
            if !holds_a_field {
                continue;
            }
            if let Some(rule) = self
                .held(own)
                .and_then(|held| unmet(Site::RecordField, held))
            {
                return Err(refuse(rule, own));
            }
        }
        Ok(())
    }

    /// The signature of the algorithm `alias` names in `importer`: an algorithm
    /// parameter it declares, or an algorithm it imports.
    fn algorithm_named(
        &self,
        importer: &ParsedForge,
        alias: &str,
        base_dir: &Path,
    ) -> Option<AlgorithmSignature> {
        let alias = alias.trim();
        if let Some(parameter) = self.parameters.algorithms.iter().find(|p| p.name == alias) {
            return Some(parameter.signature.clone());
        }
        let read = read_import(&importer.imports, base_dir, alias, ForgeKind::Algorithm)?;
        match read.parsed.document {
            // An algorithm given arguments of its own is read as the generic
            // it names, its signature written at the arguments the import
            // passes, in the importer's names, its own parameters among them
            // (docs/adr/0166, D3).
            ForgeDocument::Algorithm(model) => {
                Some(signature_at(&model.signature, &read.import.arguments))
            }
            _ => None,
        }
    }

    /// Why `ty`, an argument written in the importer's names, does not hold
    /// `class` (docs/adr/0166, D2), or `None` where it does. A record is read
    /// in `scope`, the importer's.
    fn misfit(&self, ty: &WrittenType, class: TypeClass, scope: &TypeScope) -> Option<String> {
        if let TypeOf::Param { name } = ty {
            return match self.held(name) {
                Some(held) if held.contains(&class) => None,
                Some(_) => Some(format!(
                    "the importer's parameter `${name}` is {}, which does not entail it",
                    self.declared(name)
                )),
                None => Some(format!("`${name}` names no type parameter of the importer")),
            };
        }
        let integer = |t: &SceType| {
            matches!(
                t,
                SceType::Uint8
                    | SceType::Uint16
                    | SceType::Uint32
                    | SceType::Uint64
                    | SceType::Int8
                    | SceType::Int16
                    | SceType::Int32
                    | SceType::Int64
            )
        };
        let unsigned = |t: &SceType| {
            matches!(
                t,
                SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64
            )
        };
        let float = |t: &SceType| matches!(t, SceType::Float32 | SceType::Float64);
        let no = |what: &str| Some(format!("`{ty}` is {what}"));
        match class {
            TypeClass::Present => match ty {
                TypeOf::Optional { .. } => no("an optional value, which may be absent"),
                _ => None,
            },
            TypeClass::Wire | TypeClass::Cbor => self.holds_a_map(ty, class),
            TypeClass::Key => match ty {
                TypeOf::Scalar(t) if float(t) => no("a float, which is no key"),
                TypeOf::Scalar(_) | TypeOf::Text { .. } | TypeOf::Regexp { .. } => None,
                TypeOf::Record { alias } => flat_record(alias, scope),
                _ => no("no integer, bool, enum, bounded text or flat record"),
            },
            TypeClass::Entry => match ty {
                TypeOf::Scalar(_) | TypeOf::Text { .. } | TypeOf::Regexp { .. } => None,
                _ => no("no fixed-width number, bool, enum or bounded text"),
            },
            TypeClass::Scalar => match ty {
                TypeOf::Scalar(_) => None,
                _ => no("no fixed-width number, bool or enum"),
            },
            TypeClass::Fixed => match ty {
                TypeOf::Scalar(_) | TypeOf::Record { .. } | TypeOf::Union { .. } => None,
                _ => no("no number, bool, enum, record or union, and writes a bound at its top"),
            },
            TypeClass::Record | TypeClass::Product => match ty {
                TypeOf::Record { .. } => None,
                _ => no("no record"),
            },
            TypeClass::Integer => match ty {
                TypeOf::Scalar(t) if integer(t) => None,
                _ => no("none of the eight integer types"),
            },
            TypeClass::Unsigned => match ty {
                TypeOf::Scalar(t) if unsigned(t) => None,
                _ => no("none of uint8 to uint64"),
            },
            TypeClass::Signed => match ty {
                TypeOf::Scalar(t) if integer(t) && !unsigned(t) => None,
                _ => no("none of int8 to int64"),
            },
            TypeClass::Float => match ty {
                TypeOf::Scalar(t) if float(t) => None,
                _ => no("neither float32 nor float64"),
            },
        }
    }

    /// Why `ty` does not hold `class`, `wire` or `cbor`: a map or a set it
    /// holds, or a parameter of the importer's it holds that is not declared
    /// of the class.
    fn holds_a_map(&self, ty: &WrittenType, class: TypeClass) -> Option<String> {
        match ty {
            TypeOf::Map { .. } | TypeOf::Set { .. } => Some(format!(
                "`{ty}` is a map or a set, which stands in no event's data and has no one CBOR \
                 form"
            )),
            TypeOf::Param { name } => match self.held(name) {
                Some(held) if held.contains(&class) => None,
                _ => Some(format!(
                    "it holds `${name}`, which the importer does not declare of `{}`",
                    class.as_attr()
                )),
            },
            TypeOf::Optional { elem } | TypeOf::List { elem, .. } => self.holds_a_map(elem, class),
            TypeOf::Scalar(_)
            | TypeOf::Text { .. }
            | TypeOf::Regexp { .. }
            | TypeOf::Bytes { .. }
            | TypeOf::Record { .. }
            | TypeOf::Union { .. }
            | TypeOf::Decimal(_)
            | TypeOf::JsonObject(_)
            | TypeOf::Inductive { .. } => None,
        }
    }
}

/// Why the record `alias` names in `scope` is no flat record, a key's: one
/// whose every field is an integer, a bool, an enum or a bounded text
/// (docs/adr/0166, D2). `None` where it is one.
fn flat_record(alias: &str, scope: &TypeScope) -> Option<String> {
    let Some(record) = scope.records.get(alias) else {
        return Some(format!(
            "`record:{alias}` names no event schema the importer imports"
        ));
    };
    record
        .fields
        .iter()
        .find(|(_, ty)| match ty {
            TypeOf::Scalar(SceType::Float32 | SceType::Float64) => true,
            TypeOf::Scalar(_) | TypeOf::Text { .. } | TypeOf::Regexp { .. } => false,
            _ => true,
        })
        .map(|(field, ty)| {
            format!(
                "its field `{field}` is `{ty}`, and a key's record is flat, each field an \
                 integer, a bool, an enum or a bounded text"
            )
        })
}

/// `ty` with each type parameter `arguments` gives written as its argument,
/// every other part as written: the substitution an instance makes
/// (`crate::forge::instance::substituted`), at the type arguments alone.
fn substitute(ty: &WrittenType, arguments: &[TypeArgument]) -> WrittenType {
    crate::forge::instance::substituted(
        ty,
        &Substitution {
            param: &|name: &str| {
                arguments
                    .iter()
                    .find(|argument| argument.name == name)
                    .map(|argument| argument.ty.clone())
            },
            bound: &|bound: &Bound| bound.clone(),
            alias: &|alias: &str| alias.to_string(),
        },
    )
}

/// `signature`, a generic algorithm's, with each of its type and bound
/// parameters written as the argument `arguments` passes it; a written
/// algorithm's, which declares none, as it is.
fn signature_at(signature: &AlgorithmSignature, arguments: &Arguments) -> AlgorithmSignature {
    let at = |ty: &WrittenType| {
        crate::forge::instance::substituted(
            ty,
            &Substitution {
                param: &|name: &str| {
                    arguments
                        .types
                        .iter()
                        .find(|argument| argument.name == name)
                        .map(|argument| argument.ty.clone())
                },
                bound: &|bound: &Bound| bound_at(bound, &arguments.bounds),
                alias: &|alias: &str| alias.to_string(),
            },
        )
    };
    let mut signature = signature.clone();
    for param in &mut signature.params {
        // A parameter of `$T` states the bound its argument brings, as the
        // instance writes it (docs/adr/0169, D2.4): the substituted type's
        // outermost bound is the parameter's, beside the view it is passed as.
        let (view, brought) = at(&param.sce_type).split_outer_bound();
        param.sce_type = view;
        param.bound = param
            .bound
            .as_ref()
            .map(|bound| bound_at(bound, &arguments.bounds))
            .or(brought);
    }
    signature.return_type = signature.return_type.as_ref().map(at);
    signature
}

/// `bound` with each bound parameter `arguments` gives written as its
/// argument ([`Bound::at`]). An expression whose value there is no bound (0,
/// or past 2^32 - 1) is held at the nearest one, 1 or 2^32 - 1: the instance
/// it stands in is refused as a number where it is made (docs/adr/0192, D4),
/// so the check once reads no further into it.
fn bound_at(bound: &Bound, arguments: &[BoundArgument]) -> Bound {
    let given = |name: &str| {
        arguments
            .iter()
            .find(|argument| argument.name == name)
            .map(|argument| argument.bound.clone())
    };
    bound.at(&given).unwrap_or_else(|value| Bound {
        max: value.map_or(u32::MAX, |value| {
            u32::try_from(value).unwrap_or(u32::MAX).max(1)
        }),
        limit: None,
        min: bound.min,
        expr: None,
        open: None,
    })
}

/// Why `given` does not fit `declared` at the arguments `arguments`
/// (docs/adr/0166, D3), or `None` where it fits: each parameter of the
/// declared parameter's type (a parameter is a view, its outermost bound the
/// most its argument holds), the return the declared return, and `may-fail` only where the
/// declared signature declares it. A parameter of `given` that states a bound
/// takes only an argument that fits it, so the declared parameter states one
/// that fits it in turn (docs/adr/0192, D3): every argument a call of the
/// declared signature passes is then one `given` takes.
fn signature_misfit(
    declared: &AlgorithmSignature,
    given: &AlgorithmSignature,
    arguments: &Arguments,
) -> Option<String> {
    let declared = signature_at(declared, arguments);
    if declared.params.len() != given.params.len() {
        return Some(format!(
            "it takes {} parameters where the declared signature takes {}",
            given.params.len(),
            declared.params.len()
        ));
    }
    for (want, have) in declared.params.iter().zip(&given.params) {
        let want_type = want.sce_type.without_outer_bound();
        let have_type = have.sce_type.without_outer_bound();
        if want_type != have_type {
            return Some(format!(
                "its parameter `{}` is `{have_type}` where the declared signature takes \
                 `{want_type}`",
                have.name
            ));
        }
        if let Some(have_bound) = &have.bound {
            let held = want.bound.as_ref().is_some_and(|want_bound| {
                bound_order(want_bound, have_bound, &|_| 1) == BoundOrder::Fits
            });
            if !held {
                let declared_bound = want.bound.as_ref().map_or_else(
                    || "states no bound".to_string(),
                    |bound| format!("states `{bound}`, which does not fit it"),
                );
                return Some(format!(
                    "its parameter `{}` takes an argument of at most `{have_bound}`, and the \
                     declared signature's {declared_bound}: a call of the declared signature \
                     may pass more",
                    have.name
                ));
            }
        }
    }
    let want_return = declared.return_type.clone();
    if want_return != given.return_type {
        let spell = |ty: &Option<WrittenType>| {
            ty.as_ref()
                .map_or_else(|| "nothing".to_string(), |ty| format!("`{ty}`"))
        };
        return Some(format!(
            "it returns {} where the declared signature returns {}",
            spell(&given.return_type),
            spell(&want_return)
        ));
    }
    if given.may_fail && !declared.may_fail {
        return Some("it declares may-fail where the declared signature does not".to_string());
    }
    None
}
