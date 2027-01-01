// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The instance of a generic document at the arguments an import passes it
//! (docs/adr/0166, D5): the document its arguments make, written by
//! substituting them into the generic's tree, and read and judged again as a
//! written document is.
//!
//! The elaboration is structural: it reads the generic's tree and rewrites the
//! slots the check once reads ([`check_once`]), never the text at large.
//! Each type a type-bearing attribute writes has each `$T` written as its
//! argument (an algorithm's parameter declared `$T` at its top as the argument
//! without its outermost bound, D3) and each `[$N]`, `[J..$N]` and expression
//! of bound parameters as its number (docs/adr/0192, D4);
//! each `_x.types.$W.bits`, `.min` and `.max` is written as the member's literal
//! and each `_x.limits.$N` as the number; a union's `record="$R"` and the
//! arguments the generic's own imports pass are written likewise; and each
//! comparison of a value of a `key` parameter whose argument is a record is
//! written as the conjunction of its fields' comparisons (D2). The order a
//! map or a set of a type argument names (docs/adr/0207, D1) is written as
//! the alias the instance imports that comparison under, and one the generic
//! writes is kept as written. A call of an algorithm parameter is left as
//! written: the instance imports the argument under the parameter's own
//! name. Each document an argument names is imported
//! by the instance under an alias of its own, from the document's identity, so
//! it is read from the generic's directory as it was from the importer's.
//!
//! Each declaration is blanked and the imports the instance adds are written in
//! the place of the first, on no row of their own, so every node of the
//! instance stands on the generic's line. A refusal of the instance names that
//! line, with a `reached-from` site at the import that made the instance and
//! at each argument it passes (SCE_ERROR_CONTRACT §2.4).
//!
//! A static statement of a generic over a `product` record (docs/adr/0209,
//! D6) is written as the statements the record makes: each walk and each build
//! is replaced, on its row, by its body once for each field of the record its
//! parameter is given ([`expansion`]). The record's schema is read where the
//! instance is made, and each document a field's type names is imported by the
//! instance as an argument's document is, from its identity. A field whose type
//! has the pattern of no arm refuses the instance by a code of its own
//! (`type-param/field-shape-unmatched`): the generic is right about every type
//! its arms name, and the record is the importer's.
//!
//! An instance is its generic and its canonical arguments
//! ([`InstanceIdentity`], D3), and it is made once per identity: the fact
//! [`INSTANCES`] is keyed by the identity and the generic's text. The instances
//! made are finitely many, and the making ends. An instance is made only where
//! an import is read ([`crate::forge::import_source::imported`]), and the imports it
//! holds are of three sorts. Its generic's lie below the generic in the acyclic
//! graph of the documents' imports. The ones it adds for its arguments, and for
//! the fields of a record it walks, lie below the import that made it in the
//! acyclic graph of its importer's arguments (`type-param/argument-cycle`) and
//! of the schemas' imports. The ones an arm of its generic holds
//! (docs/adr/0209, D8) name another generic that does not reach this one
//! again, or this generic at arguments that are parts of this instance's or
//! what the generic writes: finitely many, and an instance that imports itself
//! is refused where it is made. So no walk of an instance's imports goes on
//! for ever, and one that takes an instance by its identity
//! ([`InstanceOf::added`]) meets each once.

use crate::document_source::DocumentLabel;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::forge::check_once::{self, BodyTyping};
use crate::forge::diagnostic::{DiagnosticCode, SingleDiagnostic};
use crate::forge::error::{
    ForgeError, GenerateError, ImportError, Located, SourceLocation, ValidationError,
};
use crate::forge::expr::{parse_to_ast, ExprKind, TypedExpr};
use crate::forge::field_walk;
use crate::forge::import_source::{imported_src, label_of, type_scope};
use crate::forge::model::{EnumRef, ForgeDocument, ForgeKind, ParsedForge, SceType, SCE_NAMESPACE};
use crate::forge::symbol_mangling::{
    encode_arguments, instance_unit_name, strict_identifiers, unit_name_within_limit,
};
use crate::forge::type_param::{
    is_declaration, line_of, type_aliases, ArgumentDocument, Arguments, Sort,
};
use crate::forge::value_type::{Bound, MapOrder, TypeOf, TypeScope, WrittenType};
use crate::parser::escape_xml_attribute;

mod expansion;

/// The kind of the fact [`read`] is (docs/adr/0189, D3), as `crate::query`
/// keeps it and `--timings` counts it: one instance per identity and generic
/// text.
pub const INSTANCES: &str = "instances";

/// The codes of D5's first kind of refusal, a number: what the arguments'
/// sizes make of an instance (its largest encodings, a bound, a literal, a
/// slot, a cost). The instance is refused by its own code, as a written
/// document of the same numbers would be; the generic is not at fault. With
/// `generate/unsupported-feature`, a lane's refusal (the second kind), and
/// `type-param/field-shape-unmatched`, a record no arm of a walk takes
/// (docs/adr/0209, D3), these are the refusals an instance keeps as they are
/// ([`keeps`]); any other code is a rule the check once holds, and the
/// instance that breaks it is `type-param/instance-breaks-its-generic` (the
/// third).
pub const NUMBER_CODES: &[DiagnosticCode] = &[
    DiagnosticCode::ValidationEncodedSizeOverflow,
    DiagnosticCode::ValidationBytesMaxSizeViolation,
    DiagnosticCode::ValidationLowerCountPastBound,
    DiagnosticCode::ValidationRenderBound,
    DiagnosticCode::ValidationLiftPathBound,
    DiagnosticCode::ExpressionLiteralOutOfRange,
    DiagnosticCode::AlgorithmConstIntegerFailure,
    DiagnosticCode::AlgorithmUndeclaredIntegerFailure,
    DiagnosticCode::AlgorithmConstFoldBudgetExceeded,
    DiagnosticCode::InductiveBoundBelowLeastValue,
    DiagnosticCode::ViewAggregateMayOverflow,
    DiagnosticCode::MemPoolTooLarge,
    DiagnosticCode::TimerSlotOverflow,
    DiagnosticCode::GrammarScanTableTooLarge,
    DiagnosticCode::GrammarScannerTooLarge,
    DiagnosticCode::BoundExprValueOutOfRange,
];

/// Whether a refusal of an instance by `code` is the instance's own (D5): a
/// number its arguments' sizes make ([`NUMBER_CODES`]), a lane's
/// (`generate/unsupported-feature`), or a field of the record it walks that
/// no arm takes (`type-param/field-shape-unmatched`, docs/adr/0209, D3). The
/// generic is at fault in none of them, so each keeps its code; any other is
/// `type-param/instance-breaks-its-generic`.
pub fn keeps(code: DiagnosticCode) -> bool {
    code == DiagnosticCode::GenerateUnsupportedFeature
        || code == DiagnosticCode::TypeParamFieldShapeUnmatched
        || NUMBER_CODES.contains(&code)
}

/// One argument as an instance's identity holds it (D3): a type with each
/// record, union, enum and member of an inductive document named by its
/// document's identity and each bound by its number in this build; a bound by
/// its number; an algorithm by its document's identity. A document given
/// arguments of its own is named by its instance's identity
/// ([`InstanceIdentity::text`]), a member of an inductive document as
/// `member@identity`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanonicalArgument {
    Type { name: String, ty: WrittenType },
    Bound { name: String, value: u32 },
    Algorithm { name: String, identity: String },
}

impl CanonicalArgument {
    /// The parameter the argument is given to.
    pub fn name(&self) -> &str {
        match self {
            Self::Type { name, .. } | Self::Bound { name, .. } | Self::Algorithm { name, .. } => {
                name
            }
        }
    }
}

/// What an instance is (D3): its generic document's identity and its
/// canonical arguments, the types first, then the bounds, then the
/// algorithms, each sort in the order of its parameters' names. Two imports
/// name one instance exactly where their identities are equal, in one
/// document or in two.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceIdentity {
    pub generic: String,
    pub arguments: Vec<CanonicalArgument>,
}

impl InstanceIdentity {
    /// The identity as one text: the generic's identity, `#`, and the
    /// injective encoding of the arguments ([`encode_arguments`]), which
    /// writes no `#`, so two texts are equal exactly where the identities are.
    pub fn text(&self) -> String {
        format!("{}#{}", self.generic, encode_arguments(&self.arguments))
    }

    /// The name of the instance's unit (D6), `generic_name` being the name
    /// its generic declares ([`instance_unit_name`]), held to the limit the
    /// run's identifiers are held to ([`unit_name_within_limit`]).
    pub fn unit_name(&self, generic_name: &str) -> String {
        unit_name_within_limit(
            &instance_unit_name(generic_name, &self.arguments),
            strict_identifiers(),
        )
    }

    /// The instance as the manifest and the sourcemap name it (D6), its unit
    /// named `unit` and its generic by `generic`, the path the run read it by.
    pub fn record(&self, unit: &str, generic: &Path) -> InstanceRecord {
        InstanceRecord {
            generic: read_by(generic),
            arguments: self
                .arguments
                .iter()
                .map(|argument| match argument {
                    CanonicalArgument::Type { name, ty } => ArgumentRecord {
                        name: name.clone(),
                        sort: Sort::Type,
                        value: ty.to_string(),
                    },
                    CanonicalArgument::Bound { name, value } => ArgumentRecord {
                        name: name.clone(),
                        sort: Sort::Bound,
                        value: value.to_string(),
                    },
                    CanonicalArgument::Algorithm { name, identity } => ArgumentRecord {
                        name: name.clone(),
                        sort: Sort::Algorithm,
                        value: identity.clone(),
                    },
                })
                .collect(),
            unit: unit.to_string(),
        }
    }
}

/// What a manifest and a sourcemap name the generic at `path` by: its
/// `sce:std/...` name, or the path the run read it by, which is the one the
/// sourcemap places the instance's rows in. Never its identity, the canonical
/// path: that is where the checkout stands, and two checkouts of one tree
/// would write two sourcemaps.
fn read_by(path: &Path) -> String {
    if crate::forge::stdlib::names_standard(path) {
        crate::forge::stdlib::identity(path)
    } else {
        path.display().to_string()
    }
}

/// An instance as a generated tree's manifest and sourcemap name it (D6):
/// the path its generic was read by ([`read_by`]), its canonical arguments in
/// the identity's order (D3), and the name of its unit, shortened where the
/// run's identifiers are held to C11's limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceRecord {
    pub generic: String,
    pub arguments: Vec<ArgumentRecord>,
    pub unit: String,
}

/// One canonical argument of an [`InstanceRecord`]: the parameter it is
/// given to, its sort, and its value as the identity holds it, a type with
/// each document it names by that document's identity, a bound by its
/// number in this build, an algorithm by its document's identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArgumentRecord {
    pub name: String,
    pub sort: Sort,
    pub value: String,
}

/// A generic document an instance is made of: the path it was read from,
/// whose directory its imports are read from and whose name its refusals
/// carry, its text, and its read.
#[derive(Debug, Clone, Copy)]
pub struct GenericDocument<'a> {
    pub path: &'a Path,
    pub text: &'a str,
    pub parsed: &'a ParsedForge,
}

/// The import that names an instance: its `src`, the arguments it passes,
/// with the documents they name ([`Arguments::documents`]), and the directory
/// of the document it is written in, which those documents are read from.
#[derive(Debug, Clone, Copy)]
pub struct InstanceImport<'a> {
    pub src: &'a str,
    pub arguments: &'a Arguments,
    pub base_dir: &'a Path,
}

/// An instance made and read: its identity, the path its generic was read by,
/// the document its arguments make, that document read as a written one, and the
/// aliases of the imports it adds ([`InstanceOf::added`]).
#[derive(Debug, Clone)]
pub struct Instance {
    pub identity: InstanceIdentity,
    pub generic: PathBuf,
    pub text: String,
    pub parsed: ParsedForge,
    pub added: Vec<String>,
}

impl Instance {
    /// The instance as the manifest and the sourcemap name it (D6): its
    /// unit is the document it reads as, named for it.
    pub fn record(&self) -> InstanceRecord {
        self.identity
            .record(self.parsed.document.name(), &self.generic)
    }

    /// What makes the document the instance reads as an instance
    /// ([`InstanceOf`]).
    pub fn of(&self) -> InstanceOf {
        InstanceOf {
            identity: self.identity.text(),
            added: self.added.clone(),
            record: self.record(),
        }
    }
}

/// What makes a document an instance, held by the read of an imported
/// document ([`crate::forge::import_source::ImportSource::instance`]) and by
/// the instance's own parse ([`ParsedForge::instance`]): its identity as one
/// text, the aliases of the imports it adds, and the instance as a manifest
/// names it.
///
/// An import the instance adds names a document by its identity: one an
/// argument names, one the type of a field of a record it walks names, or its
/// own generic at other arguments, which an arm of the generic imports
/// (docs/adr/0209, D8). A walk of the instance's imports takes each of them
/// by the identity of the document it reads, so another instance of a generic
/// on the way is another document; any other import that reaches a file on
/// the way is a cycle of the documents' imports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceOf {
    pub identity: String,
    pub added: Vec<String>,
    pub record: InstanceRecord,
}

/// The identity of the instance `import` names of `generic` (D3).
pub fn identify(
    generic: GenericDocument<'_>,
    import: InstanceImport<'_>,
) -> Result<InstanceIdentity, Located<ForgeError>> {
    let resolved = Resolved::of(import);
    let arguments = resolved
        .canonical(import.arguments)
        .map_err(|refused| resolved.at(refused))?;
    Ok(InstanceIdentity {
        generic: crate::forge::stdlib::identity(generic.path),
        arguments,
    })
}

/// The document the arguments `import` passes make of `generic` (D5), with
/// its identity: each node on the generic's line, each parameter written as
/// its argument, and the documents the arguments name imported under aliases
/// of the instance's own. Refused where an argument names no document the
/// importer imports, or is the importer's own parameter, whose instance is made
/// where the importer's is.
pub fn elaborate(
    generic: GenericDocument<'_>,
    import: InstanceImport<'_>,
) -> Result<(InstanceIdentity, String), Located<ForgeError>> {
    let identity = identify(generic, import)?;
    let unit = identity.unit_name(generic.parsed.document.name());
    let written = write(generic, import, &unit)?;
    Ok((identity, written.text))
}

/// The instance `import` names of `generic` (D5), read by every rule a
/// written document is read by: made once per identity and generic text (the
/// fact [`INSTANCES`]), and refused as D5 sorts a refusal. A number
/// ([`NUMBER_CODES`]) and a lane keep their own code; a rule the check once
/// holds is [`ValidationError::InstanceBreaksItsGeneric`]. Each stands on the
/// generic's line with a `reached-from` site at the import and at each
/// argument it passes.
///
/// The instance is named for its unit (D6): its root's `name` is the unit's
/// name and it parses under that name, so every kind reads it as the
/// document it is and an importer's generated code names the unit by it.
///
/// An instance that imports itself, its own generic at its own arguments
/// through an arm (docs/adr/0209, D8), is the cycle a document that imports
/// itself is, and is refused here, before any walk of its imports reads it
/// again (`validation/cross-kind-circular-dependency`).
pub fn read(
    generic: GenericDocument<'_>,
    import: InstanceImport<'_>,
) -> Result<Instance, Located<ForgeError>> {
    let identity = identify(generic, import)?;
    let key = (identity.text(), generic.text.to_string());
    crate::query::get(INSTANCES, key, || {
        let unit = identity.unit_name(generic.parsed.document.name());
        let written = write(generic, import, &unit)?;
        let text = written.text;
        let label = DocumentLabel {
            identifier: &unit,
            diagnostic_label: label_of(generic.path).diagnostic_label,
        };
        let parsed = crate::forge::parser::parse_forge_with_imports(&text, label)
            .map_err(|refused| reached(judged(refused, generic.parsed, import.arguments), import))?
            .ok_or_else(|| {
                Located::<ForgeError>::new(
                    ImportError::NotForge {
                        src: import.src.to_string(),
                    }
                    .into(),
                    label.diagnostic_label,
                    None,
                    None,
                )
            })?;
        let dir = generic.path.parent().unwrap_or_else(|| Path::new("."));
        for (alias, line) in &written.recursions {
            let Some(held) = parsed.imports.iter().find(|held| held.alias == *alias) else {
                continue;
            };
            let again = identify(
                generic,
                InstanceImport {
                    src: &held.src,
                    arguments: &held.arguments,
                    base_dir: dir,
                },
            );
            if again.is_ok_and(|again| again == identity) {
                return Err(reached(
                    Located::<ForgeError>::new(
                        ValidationError::CrossKindCircularDependency {
                            cycle: vec![unit.clone(), unit.clone()],
                        }
                        .into(),
                        label.diagnostic_label,
                        *line,
                        None,
                    ),
                    import,
                ));
            }
        }
        let mut instance = Instance {
            identity,
            generic: generic.path.to_path_buf(),
            text,
            parsed,
            added: written.added,
        };
        instance.parsed.instance = Some(instance.of());
        Ok(instance)
    })
}

/// What [`substituted`] writes in place of each part of a type it rewrites.
pub(crate) struct Substitution<'s> {
    /// The type a type parameter `$T` is written as, or `None` to keep it.
    pub param: &'s dyn Fn(&str) -> Option<WrittenType>,
    /// The bound a stated bound is written as.
    pub bound: &'s dyn Fn(&Bound) -> Bound,
    /// The alias a record, a union, an enum, a member of an inductive
    /// document or the comparison a map or a set is walked in the order of
    /// (docs/adr/0207, D1) is named by.
    pub alias: &'s dyn Fn(&str) -> String,
}

/// `ty` with each type parameter, each stated bound and each alias written
/// as `at` says, every constructor kept: the one substitution of a type the
/// build makes, an instance's (D5) and the check once's at an import's type
/// arguments.
pub(crate) fn substituted(ty: &WrittenType, at: &Substitution<'_>) -> WrittenType {
    let bound = |max: &Option<Bound>| max.as_ref().map(|bound| (at.bound)(bound));
    match ty {
        TypeOf::Scalar(SceType::Enum(reference)) => TypeOf::Scalar(SceType::Enum(EnumRef {
            alias: (at.alias)(&reference.alias),
        })),
        TypeOf::Scalar(scalar) => TypeOf::Scalar(scalar.clone()),
        TypeOf::Text { max } => TypeOf::Text { max: bound(max) },
        TypeOf::Regexp { max } => TypeOf::Regexp { max: bound(max) },
        TypeOf::Bytes { max } => TypeOf::Bytes { max: bound(max) },
        TypeOf::Optional { elem } => TypeOf::Optional {
            elem: Box::new(substituted(elem, at)),
        },
        TypeOf::Record { alias } => TypeOf::Record {
            alias: (at.alias)(alias),
        },
        TypeOf::Union { alias } => TypeOf::Union {
            alias: (at.alias)(alias),
        },
        TypeOf::List { elem, max } => TypeOf::List {
            elem: Box::new(substituted(elem, at)),
            max: bound(max),
        },
        // docs/adr/0207, D1 and D6: an order names its comparison by an alias,
        // as a record is named by one. An order the generic writes names an
        // import of its own or an algorithm parameter, which its instance
        // imports under the parameter's name, so it is kept as written; one a
        // type argument writes names the importer's import, and is written as
        // the alias the instance imports that document under.
        TypeOf::Map {
            key,
            value,
            max,
            order,
            lookup,
        } => TypeOf::Map {
            key: Box::new(substituted(key, at)),
            value: Box::new(substituted(value, at)),
            max: bound(max),
            order: order_at(order, at),
            lookup: *lookup,
        },
        TypeOf::Set {
            key,
            max,
            order,
            lookup,
        } => TypeOf::Set {
            key: Box::new(substituted(key, at)),
            max: bound(max),
            order: order_at(order, at),
            lookup: *lookup,
        },
        TypeOf::Decimal(decimal) => TypeOf::Decimal(*decimal),
        // Its three bounds are numbers of its own text, never a parameter.
        TypeOf::JsonObject(object) => TypeOf::JsonObject(object.clone()),
        TypeOf::Param { name } => (at.param)(name).unwrap_or_else(|| ty.clone()),
        TypeOf::Inductive {
            sort,
            alias,
            nodes,
            depth,
        } => TypeOf::Inductive {
            sort: *sort,
            alias: (at.alias)(alias),
            nodes: Box::new((at.bound)(nodes)),
            depth: depth.as_ref().map(|depth| Box::new((at.bound)(depth))),
        },
    }
}

/// `order` with the alias of the comparison it names written as `at` says;
/// the put order, which names none, as it is.
fn order_at(order: &MapOrder, at: &Substitution<'_>) -> MapOrder {
    match order {
        MapOrder::Put => MapOrder::Put,
        MapOrder::By(alias) => MapOrder::By((at.alias)(alias)),
    }
}

/// `bound` as an identity holds it: its number in this build, a named
/// limit's as the build resolves it (docs/adr/0050), and no name (D3 and D8).
pub(crate) fn canonical_bound(bound: &Bound) -> Bound {
    let max = match &bound.limit {
        Some(name) => crate::limits::resolve(name, bound.max),
        None => bound.max,
    };
    Bound {
        max,
        limit: None,
        min: bound.min,
        expr: bound.expr.clone(),
        open: bound.open.clone(),
    }
}

/// The arguments of one import read against its importer: every document they
/// name, at any depth of the arguments those documents are passed in turn, by
/// the importer's alias.
///
/// The fields of a record a walk reads are read the same way against the
/// record's schema (docs/adr/0209, D6): the documents their types name, by
/// the schema's alias, read from the schema's directory ([`Schema`]).
struct Resolved<'a> {
    import: InstanceImport<'a>,
    documents: BTreeMap<&'a str, &'a ArgumentDocument>,
}

/// The record a parameter a walk or a build reads is given (docs/adr/0209,
/// D6), as its schema writes it.
struct Schema {
    /// The type parameter the record is the argument of.
    parameter: String,
    /// The schema's name, which a refusal names the record by.
    name: String,
    /// The schema's directory, which its imports are read from.
    dir: PathBuf,
    /// Each field in the schema's order: its name and its type, in the
    /// schema's names.
    fields: Vec<(String, WrittenType)>,
    /// The documents the fields' types name, by the schema's aliases, held as
    /// an import's arguments hold theirs.
    arguments: Arguments,
    /// The scope the schema's types are read in.
    scope: TypeScope,
}

/// A record a walk or a build of the instance's generic reads (docs/adr/0209,
/// D6): what the expansion writes its fields from.
struct Walked {
    /// The schema's name, which a refusal names the record by.
    name: String,
    /// Each field in the schema's order: its name and its type, in the
    /// schema's names.
    fields: Vec<(String, WrittenType)>,
    /// The scope the schema's types are read in, where the classes a field's
    /// type holds are decided.
    scope: TypeScope,
    /// The alias the instance imports each document the fields' types name
    /// under, by the schema's alias.
    aliases: BTreeMap<String, String>,
    /// The fields of each record the fields' types name, by the instance's
    /// alias: a comparison of its values is written field by field (D2).
    records: BTreeMap<String, Vec<String>>,
}

impl Walked {
    /// `ty`, a type written in the schema's names, in the instance's: each
    /// document under the alias the instance imports it by, each bound as
    /// its number in this build.
    fn named(&self, ty: &WrittenType) -> WrittenType {
        substituted(
            ty,
            &Substitution {
                param: &|_: &str| None,
                bound: &canonical_bound,
                alias: &|alias: &str| {
                    self.aliases
                        .get(alias)
                        .cloned()
                        .unwrap_or_else(|| alias.to_string())
                },
            },
        )
    }
}

/// A document the instance imports, as the scope that names it reads it: the
/// importer's arguments or a record's schema, the alias the instance gives
/// each alias of that scope, and the scope's alias of the document.
struct Named<'r, 'a> {
    scope: &'r Resolved<'a>,
    names: &'r BTreeMap<String, String>,
    alias: &'r str,
}

/// The alias the instance imports each document of `identities` under, by
/// the alias the scope names it by: `prefix` and the place of the document's
/// identity among `distinct`, every identity the instance imports, in order.
fn aliased(
    identities: &BTreeMap<&str, String>,
    distinct: &[&String],
    prefix: &str,
) -> BTreeMap<String, String> {
    identities
        .iter()
        .map(|(alias, identity)| {
            let number = distinct
                .iter()
                .position(|on| *on == identity)
                .unwrap_or_default();
            ((*alias).to_string(), format!("{prefix}{number}"))
        })
        .collect()
}

/// Every document of `documents` and of the arguments each is passed, at any
/// depth, by the importer's alias.
fn gather<'a>(
    documents: &'a [ArgumentDocument],
    into: &mut BTreeMap<&'a str, &'a ArgumentDocument>,
) {
    for document in documents {
        into.entry(document.alias.as_str()).or_insert(document);
        gather(&document.arguments.documents, into);
    }
}

impl<'a> Resolved<'a> {
    fn of(import: InstanceImport<'a>) -> Self {
        let mut documents = BTreeMap::new();
        gather(&import.arguments.documents, &mut documents);
        Self { import, documents }
    }

    /// `error` placed at the import, in its importer.
    fn at(&self, error: ForgeError) -> Located<ForgeError> {
        let site = self.import.arguments.site.clone().unwrap_or_default();
        Located::new(error, site.file, site.line, None)
    }

    /// The import as a refusal of one of its arguments names it.
    fn site(&self) -> String {
        format!("<sce:import src=\"{}\">", self.import.src)
    }

    /// The refusal of `argument`, which names a parameter of the importer or
    /// nothing the importer imports, `why` saying which: an instance is made
    /// at arguments written in its importer's own names, and one that names
    /// the importer's parameter is made where the importer's instance is made.
    fn open(&self, argument: &str, why: &str) -> ForgeError {
        GenerateError::unsupported(format!(
            "{}: {argument} {why}; an argument that is a parameter of a generic importer is \
             given where that importer's own instance is made, at its arguments \
             (docs/adr/0166, D5)",
            self.site()
        ))
        .into()
    }

    /// The refusal of `argument` for `reason`.
    fn outside(&self, argument: &str, reason: String) -> ForgeError {
        ImportError::ArgumentOutsideClass {
            site: self.site(),
            argument: argument.to_string(),
            reason,
        }
        .into()
    }

    /// The document `alias` names, which `argument` writes.
    fn document(&self, alias: &str, argument: &str) -> Result<&'a ArgumentDocument, ForgeError> {
        self.documents.get(alias).copied().ok_or_else(|| {
            self.outside(
                argument,
                format!("names `{alias}`, which no import of the importer names"),
            )
        })
    }

    /// The algorithm the algorithm argument `name` names by `alias`.
    fn algorithm(&self, alias: &str, name: &str) -> Result<&'a ArgumentDocument, ForgeError> {
        let argument = format!("the algorithm argument `{name}`");
        match self.documents.get(alias.trim()) {
            Some(document) if document.kind == ForgeKind::Algorithm => Ok(document),
            Some(document) => Err(self.outside(
                &argument,
                format!(
                    "names `{alias}`, which the importer imports as a document of the kind \
                     {}, not an algorithm",
                    document.kind.as_attr()
                ),
            )),
            None => Err(self.open(
                &argument,
                &format!(
                    "names `{}`, which no import of the importer names",
                    alias.trim()
                ),
            )),
        }
    }

    /// The comparison `alias` names as the order of a map or a set
    /// `argument` writes (docs/adr/0207, D1 and D2): an algorithm the
    /// importer imports. An alias no import of the importer goes by may be
    /// the importer's own algorithm parameter, which its instance imports.
    fn comparison(&self, alias: &str, argument: &str) -> Result<&'a ArgumentDocument, ForgeError> {
        match self.documents.get(alias) {
            Some(document) if document.kind == ForgeKind::Algorithm => Ok(document),
            Some(document) => Err(self.outside(
                argument,
                format!(
                    "names `{alias}` as the order of a map or a set, which the importer \
                     imports as a document of the kind {}, not an algorithm",
                    document.kind.as_attr()
                ),
            )),
            None => Err(self.open(
                argument,
                &format!(
                    "names `{alias}` as the order of a map or a set, which no import of the \
                     importer names"
                ),
            )),
        }
    }

    /// The number the bound argument `name`, `bound`, is in this build.
    fn number(&self, bound: &Bound, name: &str) -> Result<u32, ForgeError> {
        if let Some(expr) = &bound.expr {
            let why = match expr.lone_parameter() {
                Some(parameter) => format!("is the importer's bound parameter `${parameter}`"),
                None => format!(
                    "is `{expr}`, an expression of the importer's bound parameters \
                     (docs/adr/0192, D1)"
                ),
            };
            return Err(self.open(&format!("the bound argument `{name}`"), &why));
        }
        Ok(canonical_bound(bound).max)
    }

    /// `ty`, the type argument `argument` writes in the importer's names,
    /// with each document it names, the comparison of a map's order among
    /// them, named by `name` and each bound by its number: what an identity
    /// holds, where `name` gives a document's identity, and what the instance
    /// writes, where it gives the alias the instance imports the document
    /// under.
    fn written(
        &self,
        ty: &WrittenType,
        argument: &str,
        name: &dyn Fn(&ArgumentDocument) -> Result<String, ForgeError>,
    ) -> Result<WrittenType, ForgeError> {
        if let Some(parameter) = ty.type_params().first() {
            return Err(self.open(
                argument,
                &format!("holds the importer's type parameter `${parameter}`"),
            ));
        }
        if let Some(parameter) = ty.bound_params().first() {
            return Err(self.open(
                argument,
                &format!("holds the importer's bound parameter `${parameter}`"),
            ));
        }
        let orders: BTreeSet<&str> = ty
            .ordered_maps()
            .into_iter()
            .map(|ordered| ordered.comparison)
            .collect();
        let mut names: BTreeMap<&str, String> = BTreeMap::new();
        for alias in type_aliases(ty) {
            let document = if orders.contains(alias) {
                self.comparison(alias, argument)?
            } else {
                self.document(alias, argument)?
            };
            names.insert(alias, name(document)?);
        }
        Ok(substituted(
            ty,
            &Substitution {
                param: &|_: &str| None,
                bound: &canonical_bound,
                alias: &|alias: &str| {
                    names
                        .get(alias)
                        .cloned()
                        .unwrap_or_else(|| alias.to_string())
                },
            },
        ))
    }

    /// The identity of `document` (D3): the identity of the document at its
    /// `src`, an instance's where its import passes it arguments, and a member
    /// of an inductive document as `member@identity`.
    fn identity(&self, document: &ArgumentDocument) -> Result<String, ForgeError> {
        let path = crate::forge::stdlib::resolve(self.import.base_dir, &document.src);
        let identity = crate::forge::stdlib::identity(&path);
        let identity = if document.arguments.is_empty() {
            identity
        } else {
            InstanceIdentity {
                generic: identity,
                arguments: self.canonical(&document.arguments)?,
            }
            .text()
        };
        Ok(match &document.member {
            Some(member) => format!("{member}@{identity}"),
            None => identity,
        })
    }

    /// `arguments`, written in the importer's names, as an identity holds
    /// them (D3): the types first, then the bounds, then the algorithms, each
    /// sort in the order of its parameters' names.
    fn canonical(&self, arguments: &Arguments) -> Result<Vec<CanonicalArgument>, ForgeError> {
        let types: BTreeMap<&str, &WrittenType> = arguments
            .types
            .iter()
            .map(|argument| (argument.name.as_str(), &argument.ty))
            .collect();
        let bounds: BTreeMap<&str, &Bound> = arguments
            .bounds
            .iter()
            .map(|argument| (argument.name.as_str(), &argument.bound))
            .collect();
        let algorithms: BTreeMap<&str, &str> = arguments
            .algorithms
            .iter()
            .map(|argument| (argument.name.as_str(), argument.alias.as_str()))
            .collect();
        let mut out = Vec::new();
        for (name, ty) in types {
            let argument = format!("the type argument `{name}`");
            let ty = self.written(ty, &argument, &|document: &ArgumentDocument| {
                self.identity(document)
            })?;
            out.push(CanonicalArgument::Type {
                name: name.to_string(),
                ty,
            });
        }
        for (name, bound) in bounds {
            out.push(CanonicalArgument::Bound {
                name: name.to_string(),
                value: self.number(bound, name)?,
            });
        }
        for (name, alias) in algorithms {
            let document = self.algorithm(alias, name)?;
            out.push(CanonicalArgument::Algorithm {
                name: name.to_string(),
                identity: self.identity(document)?,
            });
        }
        Ok(out)
    }

    /// The fields of the record `document` is, in its schema's order, or
    /// `None` where it reads as no event schema, which the instance's read of
    /// its import refuses.
    fn fields_of(&self, document: &ArgumentDocument) -> Option<Vec<String>> {
        let imported =
            imported_src(self.import.base_dir, &document.src, &document.arguments).ok()?;
        match imported.parsed?.document {
            ForgeDocument::EventSchema(schema) => {
                Some(schema.fields.iter().map(|field| field.id.clone()).collect())
            }
            _ => None,
        }
    }

    /// The identity of each document `named` names by an alias of the scope
    /// (D3).
    fn identities<'n>(
        &self,
        named: BTreeSet<&'n str>,
    ) -> Result<BTreeMap<&'n str, String>, ForgeError> {
        let mut identities = BTreeMap::new();
        for alias in named {
            let document = self.document(alias, "an argument")?;
            identities.insert(alias, self.identity(document)?);
        }
        Ok(identities)
    }

    /// The alias the instance imports `document` under, `renamed` giving it
    /// for each alias of the scope.
    fn name(
        &self,
        renamed: &BTreeMap<String, String>,
        document: &ArgumentDocument,
    ) -> Result<String, ForgeError> {
        renamed.get(&document.alias).cloned().ok_or_else(|| {
            self.outside(
                "an argument",
                format!(
                    "names `{}`, which no import of the importer names",
                    document.alias
                ),
            )
        })
    }

    /// The record each parameter a walk or a build of the generic whose root
    /// is `root` reads is given (docs/adr/0209, D6), in the order of the
    /// parameters' names: its schema read as the importer's import of it
    /// reads it, with each document its fields' types name. Refused where the
    /// argument is no record, where its document is no event schema, and as
    /// the schema's own read refuses it.
    fn schemas(&self, root: &roxmltree::Node) -> Result<Vec<Schema>, Located<ForgeError>> {
        let parameters: BTreeSet<String> = root
            .descendants()
            .filter(field_walk::is_holder)
            .filter_map(|holder| field_walk::record_of(&holder))
            .collect();
        let mut schemas = Vec::new();
        for parameter in parameters {
            let Some(argument) = self
                .import
                .arguments
                .types
                .iter()
                .find(|argument| argument.name == parameter)
            else {
                continue;
            };
            // An argument that holds the importer's own parameter is refused
            // where the arguments are written in the instance's names.
            if !argument.ty.type_params().is_empty() || !argument.ty.bound_params().is_empty() {
                continue;
            }
            let label = format!("the type argument `{parameter}`");
            let TypeOf::Record { alias } = &argument.ty else {
                return Err(self.at(self.outside(
                    &label,
                    format!(
                        "is `{}`, no record: the generic reaches the fields of the record \
                         `{parameter}` is given (docs/adr/0209, D1)",
                        argument.ty
                    ),
                )));
            };
            let document = self
                .document(alias, &label)
                .map_err(|refused| self.at(refused))?;
            let imported = imported_src(self.import.base_dir, &document.src, &document.arguments)
                .map_err(|failure| failure.located(|unread| self.at(unread.into())))?;
            let dir = imported
                .source
                .path
                .parent()
                .unwrap_or(self.import.base_dir)
                .to_path_buf();
            let (schema, imports) = match imported.parsed {
                Some(ParsedForge {
                    document: ForgeDocument::EventSchema(schema),
                    imports,
                    ..
                }) => (schema, imports),
                _ => {
                    return Err(self.at(self.outside(
                        &label,
                        format!(
                            "names `{alias}`, which is no event schema: the generic reaches \
                             the fields of the record `{parameter}` is given \
                             (docs/adr/0209, D1)"
                        ),
                    )));
                }
            };
            let fields: Vec<(String, WrittenType)> = schema
                .fields
                .iter()
                .map(|field| (field.id.clone(), field.sce_type.written()))
                .collect();
            let mut documents: Vec<ArgumentDocument> = Vec::new();
            for (field, ty) in &fields {
                for named in type_aliases(ty) {
                    if documents.iter().any(|document| document.alias == named) {
                        continue;
                    }
                    let Some(held) = imports.iter().find(|import| import.alias == named) else {
                        return Err(self.at(self.outside(
                            &label,
                            format!(
                                "names the record `{}`, whose field `{field}` is `{ty}`, \
                                 and `{named}` is no import of the record's schema",
                                schema.name
                            ),
                        )));
                    };
                    documents.push(ArgumentDocument {
                        alias: held.alias.clone(),
                        kind: held.kind,
                        src: held.src.clone(),
                        member: held.member.clone(),
                        arguments: held.arguments.clone(),
                    });
                }
            }
            schemas.push(Schema {
                parameter,
                name: schema.name.clone(),
                scope: type_scope(&imports, &dir),
                dir,
                fields,
                arguments: Arguments {
                    documents,
                    ..Arguments::default()
                },
            });
        }
        Ok(schemas)
    }

    /// What the instance of `generic` writes each parameter as, and the
    /// imports it adds, each element in the namespace prefix `ns`. `schemas`
    /// is the record each parameter a walk or a build reads is given
    /// ([`Self::schemas`]).
    fn made(
        &self,
        generic: GenericDocument<'_>,
        ns: &str,
        schemas: &[Schema],
    ) -> Result<At, ForgeError> {
        // The documents the instance imports under an alias of its own: each
        // one a type argument names, each one the arguments of a document
        // an argument names name in turn, and each one the type of a field of
        // a walked record names, in the names of the record's schema. One
        // import per identity, its alias numbered in the order of the
        // identities, so the text is the identity's whichever aliases the
        // importer and the schemas wrote.
        let mut named: BTreeSet<&str> = BTreeSet::new();
        for argument in &self.import.arguments.types {
            named.extend(type_aliases(&argument.ty));
        }
        for document in self.documents.values() {
            named.extend(document.arguments.aliases());
        }
        let own = self.identities(named)?;
        let records: Vec<Resolved<'_>> = schemas
            .iter()
            .map(|schema| {
                Resolved::of(InstanceImport {
                    src: self.import.src,
                    arguments: &schema.arguments,
                    base_dir: &schema.dir,
                })
            })
            .collect();
        let mut of_records: Vec<BTreeMap<&str, String>> = Vec::with_capacity(schemas.len());
        for (schema, resolved) in schemas.iter().zip(&records) {
            let mut named: BTreeSet<&str> = BTreeSet::new();
            for (_, ty) in &schema.fields {
                named.extend(type_aliases(ty));
            }
            for document in resolved.documents.values() {
                named.extend(document.arguments.aliases());
            }
            of_records.push(resolved.identities(named)?);
        }
        let prefix = fresh_prefix(generic.text);
        let distinct: Vec<&String> = own
            .values()
            .chain(of_records.iter().flat_map(|identities| identities.values()))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let own_names = aliased(&own, &distinct, &prefix);
        let record_names: Vec<BTreeMap<String, String>> = of_records
            .iter()
            .map(|identities| aliased(identities, &distinct, &prefix))
            .collect();
        let name = |document: &ArgumentDocument| self.name(&own_names, document);
        let mut types = BTreeMap::new();
        let mut fields = BTreeMap::new();
        for argument in &self.import.arguments.types {
            let label = format!("the type argument `{}`", argument.name);
            types.insert(
                argument.name.clone(),
                self.written(&argument.ty, &label, &name)?,
            );
            let record = match &argument.ty {
                TypeOf::Record { alias } => self.fields_of(self.document(alias, &label)?),
                _ => None,
            };
            if let Some(record) = record {
                fields.insert(argument.name.clone(), record);
            }
        }
        let mut bounds = BTreeMap::new();
        for argument in &self.import.arguments.bounds {
            bounds.insert(
                argument.name.clone(),
                self.number(&argument.bound, &argument.name)?,
            );
        }
        let mut walked = BTreeMap::new();
        for ((schema, resolved), names) in schemas.iter().zip(&records).zip(&record_names) {
            let mut held = BTreeMap::new();
            for (_, ty) in &schema.fields {
                for alias in ty.record_aliases() {
                    let document = resolved.document(alias, "a field of the record")?;
                    if let (Some(name), Some(record)) =
                        (names.get(alias), resolved.fields_of(document))
                    {
                        held.insert(name.clone(), record);
                    }
                }
            }
            walked.insert(
                schema.parameter.clone(),
                Walked {
                    name: schema.name.clone(),
                    fields: schema.fields.clone(),
                    scope: schema.scope.clone(),
                    aliases: names.clone(),
                    records: held,
                },
            );
        }
        // One import per identity, written in the order the identities are
        // numbered in, each from the first alias that names it, the
        // importer's before a schema's: the text is the identity's whichever
        // aliases were written, and in whichever order.
        let mut by_identity: BTreeMap<&String, Named<'_, '_>> = BTreeMap::new();
        for (alias, identity) in &own {
            by_identity.entry(identity).or_insert(Named {
                scope: self,
                names: &own_names,
                alias,
            });
        }
        for ((identities, resolved), names) in of_records.iter().zip(&records).zip(&record_names) {
            for (alias, identity) in identities {
                by_identity.entry(identity).or_insert(Named {
                    scope: resolved,
                    names,
                    alias,
                });
            }
        }
        let mut imports = String::new();
        let mut added = Vec::new();
        for named in by_identity.into_values() {
            let document = named.scope.document(named.alias, "an argument")?;
            let name = |document: &ArgumentDocument| named.scope.name(named.names, document);
            let alias = name(document)?;
            imports.push_str(&named.scope.import_element(ns, document, &alias, &name)?);
            added.push(alias);
        }
        // An algorithm argument is imported under its parameter's name, so a
        // call of the parameter is a call of the argument as written; the
        // arguments in the order of their parameters' names, as the identity
        // holds them.
        let mut algorithms: Vec<_> = self.import.arguments.algorithms.iter().collect();
        algorithms.sort_by(|a, b| a.name.cmp(&b.name));
        for argument in algorithms {
            let document = self.algorithm(&argument.alias, &argument.name)?;
            imports.push_str(&self.import_element(ns, document, &argument.name, &name)?);
            added.push(argument.name.clone());
        }
        Ok(At {
            types,
            bounds,
            fields,
            imports,
            added,
            walked,
            aliases: BTreeMap::new(),
        })
    }

    /// The `<sce:import>` that imports `document` under `alias`, from its
    /// identity, with the arguments the importer's import of it passes written
    /// in the instance's names (`name`), on no row of its own.
    fn import_element(
        &self,
        ns: &str,
        document: &ArgumentDocument,
        alias: &str,
        name: &dyn Fn(&ArgumentDocument) -> Result<String, ForgeError>,
    ) -> Result<String, ForgeError> {
        let src = crate::forge::stdlib::identity(&crate::forge::stdlib::resolve(
            self.import.base_dir,
            &document.src,
        ));
        let member = document
            .member
            .as_ref()
            .map(|member| format!(" member=\"{}\"", escape_xml_attribute(member)))
            .unwrap_or_default();
        // Each sort in the order of its parameters' names, as an identity
        // holds them, whichever order the importer wrote them in.
        let mut types: Vec<_> = document.arguments.types.iter().collect();
        types.sort_by(|a, b| a.name.cmp(&b.name));
        let mut bounds: Vec<_> = document.arguments.bounds.iter().collect();
        bounds.sort_by(|a, b| a.name.cmp(&b.name));
        let mut algorithms: Vec<_> = document.arguments.algorithms.iter().collect();
        algorithms.sort_by(|a, b| a.name.cmp(&b.name));
        let mut children = String::new();
        for argument in types {
            let label = format!("the type argument `{}`", argument.name);
            let ty = self.written(&argument.ty, &label, name)?;
            children.push_str(&format!(
                "<{ns}type-arg name=\"{}\" type=\"{}\"/>",
                argument.name,
                escape_xml_attribute(&ty.to_string())
            ));
        }
        for argument in bounds {
            children.push_str(&format!(
                "<{ns}bound-arg name=\"{}\" bound=\"{}\"/>",
                argument.name,
                self.number(&argument.bound, &argument.name)?
            ));
        }
        for argument in algorithms {
            let given = self.algorithm(&argument.alias, &argument.name)?;
            children.push_str(&format!(
                "<{ns}algorithm-arg name=\"{}\" ref=\"{}\"/>",
                argument.name,
                name(given)?
            ));
        }
        let head = format!(
            "<{ns}import kind=\"{}\" src=\"{}\" as=\"{alias}\"{member}",
            document.kind.as_attr(),
            escape_xml_attribute(&src)
        );
        Ok(if children.is_empty() {
            format!("{head}/>")
        } else {
            format!("{head}>{children}</{ns}import>")
        })
    }
}

/// A bound the generic writes whose value at the instance's arguments is no
/// bound (docs/adr/0192, D4): `expression` as its normal form spells it, and
/// `value`, 0 or a number past 2^32 - 1, written where `place` stands, on
/// `line` of the generic.
struct PastRange {
    place: String,
    line: Option<u32>,
    expression: String,
    value: String,
}

impl PastRange {
    /// The bound as `attr` of `node` writes it, on the node's line.
    fn placed(self, node: &roxmltree::Node, attr: &roxmltree::Attribute) -> Self {
        Self {
            place: format!(
                "<{}> {}=\"{}\"",
                node.tag_name().name(),
                attr.name(),
                attr.value()
            ),
            line: line_of(node),
            ..self
        }
    }
}

/// Why an instance's text is not written: a bound of the generic that is no
/// bound at the arguments, or a refusal of what a static statement makes of
/// the record it reads (docs/adr/0209, D3 and D8), placed in the generic.
enum NotWritten {
    PastRange(PastRange),
    Refused(Box<Located<ForgeError>>),
}

/// The alias of each import an instance holds of its own generic
/// (docs/adr/0209, D8), with the line of the arm's import that writes it.
type Recursions = Vec<(String, Option<u32>)>;

/// An instance as [`write()`] writes it: its text, the aliases of the imports
/// it adds ([`InstanceOf::added`]), and of those the ones that import its own
/// generic.
struct Written {
    text: String,
    added: Vec<String>,
    recursions: Recursions,
}

/// What an instance writes each parameter as (D5).
struct At {
    /// Each type parameter's argument, in the instance's names.
    types: BTreeMap<String, WrittenType>,
    /// Each bound parameter's number.
    bounds: BTreeMap<String, u32>,
    /// Each type parameter whose argument is a record, with the record's
    /// fields in its schema's order: a comparison of its values is written
    /// field by field (D2).
    fields: BTreeMap<String, Vec<String>>,
    /// The imports the instance adds, on no row of their own.
    imports: String,
    /// Their aliases.
    added: Vec<String>,
    /// Each type parameter a walk or a build reads the record of, with that
    /// record (docs/adr/0209, D6).
    walked: BTreeMap<String, Walked>,
    /// The alias each alias the generic writes in a type is written as: in a
    /// copy of an arm, the instance's alias of each import the arm holds
    /// (docs/adr/0209, D6); none outside one.
    aliases: BTreeMap<String, String>,
}

impl At {
    /// The instance's text: `generic`, whose root is `root`, with each
    /// declaration blanked, the imports added in the place of the first, each
    /// attribute that writes a parameter written at its argument, each on the
    /// row it was written on, each walk and each build written as the
    /// statements its record makes, on its first row with the rows it spanned
    /// kept after it (docs/adr/0209, D6), and the root named `unit` (D6).
    /// With it, each import of the generic itself that the copies of its arms
    /// hold. Each element the instance adds is written with `ns`, the prefix
    /// the root gives the SCE namespace.
    ///
    /// Refused where a bound expression's value at the arguments is no bound
    /// (docs/adr/0192, D4), where a field's type has the pattern of no arm
    /// (docs/adr/0209, D3), and where an arm's import breaks a rule that
    /// makes the instances end (D8).
    fn text(
        &self,
        generic: GenericDocument<'_>,
        root: &roxmltree::Node,
        unit: &str,
        ns: &str,
    ) -> Result<(String, Recursions), NotWritten> {
        let content = generic.text;
        let mut edits: Vec<(Range<usize>, String)> = vec![naming(content, root, unit)];
        let base_dir = generic.path.parent().unwrap_or_else(|| Path::new("."));
        let holders: Vec<roxmltree::Node> =
            root.descendants().filter(field_walk::is_holder).collect();
        // A comparison of a key's values is written field by field where a
        // parameter's argument, or what a variable of an arm stands for, is
        // a record. The typing that says which comparisons are a key's is
        // the one the check once judged the statement under: the document's,
        // or, of a generic that holds a static statement, each form's.
        let typed = !self.fields.is_empty()
            || self
                .walked
                .values()
                .any(|walked| !walked.records.is_empty());
        let typings: Vec<Option<BodyTyping<'_>>> = if typed && !holders.is_empty() {
            field_walk::forms(root, content)
                .iter()
                .zip(&generic.parsed.parameters.forms)
                .map(|(text, form)| {
                    let document = crate::nesting::document(text).ok()?;
                    Some(BodyTyping::of(
                        &document.root_element(),
                        &form.parameters,
                        &form.imports,
                        base_dir,
                    ))
                })
                .collect()
        } else {
            Vec::new()
        };
        let whole = (typed && holders.is_empty()).then(|| {
            BodyTyping::of(
                root,
                &generic.parsed.parameters,
                &generic.parsed.imports,
                base_dir,
            )
        });
        let typing = whole
            .as_ref()
            .or_else(|| typings.first().and_then(Option::as_ref));
        let mut imports = self.imports.clone();
        let mut recursions = Vec::new();
        if !holders.is_empty() {
            let mut expansion = expansion::Expansion::new(self, generic, root, ns, &typings)?;
            for (number, holder) in holders.iter().enumerate() {
                let written = expansion.holder(number, holder)?;
                let range = holder.range();
                let rows = content[range.clone()].matches('\n').count();
                edits.push((range, format!("{written}{}", "\n".repeat(rows))));
            }
            let (held, own) = expansion.imports();
            imports.push_str(&held);
            recursions = own;
        }
        for (number, node) in root.children().filter(is_declaration).enumerate() {
            let range = node.range();
            let blank = check_once::blanked(&content[range.clone()]);
            let written = if number == 0 {
                format!("{imports}{blank}")
            } else {
                blank
            };
            edits.push((range, written));
        }
        for node in root.descendants().filter(roxmltree::Node::is_element) {
            if node
                .ancestors()
                .any(|ancestor| is_declaration(&ancestor) || field_walk::is_holder(&ancestor))
            {
                continue;
            }
            for attr in node.attributes() {
                if node == *root && is_name(&attr) {
                    continue;
                }
                let written = self
                    .attribute(&node, &attr, typing)
                    .map_err(|past| NotWritten::PastRange(past.placed(&node, &attr)))?;
                let Some(written) = written.filter(|written| written != attr.value()) else {
                    continue;
                };
                // Written between double quotes, whatever quoted it, and each
                // row the value spanned kept after it, so every later node
                // stays on its row.
                let range = attr.range_value();
                let rows = content[range.clone()].matches('\n').count();
                edits.push((
                    range.start - 1..range.end + 1,
                    format!(
                        "\"{}\"{}",
                        escape_xml_attribute(&written),
                        "\n".repeat(rows)
                    ),
                ));
            }
        }
        edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
        let mut text = content.to_string();
        for (range, written) in edits {
            text.replace_range(range, &written);
        }
        Ok((text, recursions))
    }

    /// `attr` of `node` in a generic, as the instance writes it: `None`
    /// where it writes it as it is.
    fn attribute(
        &self,
        node: &roxmltree::Node,
        attr: &roxmltree::Attribute,
        typing: Option<&BodyTyping<'_>>,
    ) -> Result<Option<String>, PastRange> {
        let sce_element = node.tag_name().namespace() == Some(SCE_NAMESPACE);
        let value = attr.value();
        if check_once::holds_a_type(attr, sce_element) {
            if !value.contains('$') && self.aliases.is_empty() {
                return Ok(None);
            }
            let Ok(ty) = WrittenType::read(value) else {
                return Ok(None);
            };
            // Every slot writes its argument whole, an algorithm's parameter
            // too: a parameter of `$T` or `optional<$T>` states the bound its
            // argument brings, the most a call hands it, beside the view of
            // its argument the reader makes of it (docs/adr/0169, D2.4).
            return Ok(Some(self.substituted(&ty)?.to_string()));
        }
        let local = node.tag_name().name();
        // The budget of a call a generic writes over its bound parameters, at
        // their arguments (docs/adr/0169, D2 item 5).
        if sce_element && local == "budget" && attr.name() == "ticks" {
            return Ok(crate::forge::budget::DeclaredBudget::at_arguments(
                value,
                &|name| self.bounds.get(name).copied(),
            ));
        }
        // The bound a generic hands its own import, and the most passes a
        // loop of it takes, a parameter or an expression of them, as its
        // number (docs/adr/0192, D1 and D4; docs/adr/0169, D2).
        if crate::forge::type_param::holds_a_bound(local, sce_element, attr) {
            if let Ok(bound) = Bound::read(value) {
                let at = self.bound_at(&bound)?;
                if bound.expr.is_some() && at.expr.is_none() {
                    return Ok(Some(at.max.to_string()));
                }
            }
        }
        let parameter = value.trim().strip_prefix('$');
        if sce_element && local == "case" && attr.name() == "record" {
            if let Some(ty) = parameter.and_then(|name| self.types.get(name)) {
                return Ok(Some(match ty {
                    TypeOf::Record { alias } => alias.clone(),
                    other => other.to_string(),
                }));
            }
        }
        let mut text = value.to_string();
        let in_an_expression = sce_element
            && check_once::BODY_EXPRESSIONS.contains(&attr.name())
            && check_once::in_body(node);
        if let Some(typing) = typing.filter(|_| in_an_expression) {
            text = self.comparisons(&text, typing);
        }
        for (name, ty) in &self.types {
            if let Some(member) = check_once::member_of(ty) {
                text = check_once::write_reads(&text, name, member);
            }
        }
        for (name, number) in &self.bounds {
            text =
                check_once::write_word(&text, &format!("_x.limits.${name}"), &number.to_string());
        }
        Ok(Some(text))
    }

    /// `ty`, a type the generic writes, with each parameter written as its
    /// argument, each bound of bound parameters as its value
    /// ([`Self::bound_at`]), and each alias of an arm's import as the
    /// instance's ([`Self::aliases`]); refused where a bound is no bound.
    fn substituted(&self, ty: &WrittenType) -> Result<WrittenType, PastRange> {
        for bound in ty.stated_bounds() {
            self.bound_at(bound)?;
        }
        Ok(substituted(
            ty,
            &Substitution {
                param: &|name: &str| self.types.get(name).cloned(),
                bound: &|bound: &Bound| self.bound_at(bound).unwrap_or_else(|_| bound.clone()),
                alias: &|alias: &str| {
                    self.aliases
                        .get(alias)
                        .cloned()
                        .unwrap_or_else(|| alias.to_string())
                },
            },
        ))
    }

    /// `bound`, written in the generic, at the instance's arguments: a bound of
    /// bound parameters, alone or an expression of them, as its value computed
    /// in 64-bit unsigned arithmetic, its lower count kept; every other bound,
    /// and one of a parameter the instance is given no number for, as it is
    /// (docs/adr/0192, D4). A value of 0 or past 2^32 - 1 is no bound, and the
    /// instance is refused as a number (docs/adr/0166, D5).
    fn bound_at(&self, bound: &Bound) -> Result<Bound, PastRange> {
        let Some(expr) = &bound.expr else {
            return Ok(bound.clone());
        };
        if !expr
            .parameters()
            .iter()
            .all(|name| self.bounds.contains_key(*name))
        {
            return Ok(bound.clone());
        }
        bound
            .at(&|name| self.bounds.get(name).copied().map(Bound::of))
            .map_err(|value| PastRange {
                place: String::new(),
                line: None,
                expression: expr.to_string(),
                value: value.map_or_else(|| "past 2^64 - 1".to_string(), |value| value.to_string()),
            })
    }

    /// `text`, an expression of an algorithm's body, with each comparison of
    /// a value of a type parameter whose argument is a record written as the
    /// conjunction of its fields' comparisons in the schema's order, and each
    /// `!==` as the disjunction of its fields' (D2): the relation a key's
    /// equality is, in the form a body writes. Left as written where it does
    /// not parse, which the instance's own read refuses.
    fn comparisons(&self, text: &str, typing: &BodyTyping<'_>) -> String {
        let trimmed = text.trim();
        let Ok(tree) = parse_to_ast(trimmed) else {
            return text.to_string();
        };
        let fields = |tree: &TypedExpr| {
            let (parameter, negated) = typing.compared(tree)?;
            Some((self.fields.get(&parameter)?.as_slice(), negated))
        };
        match compared_by_field(trimmed, &tree, &fields) {
            Some(written) => text.replacen(trimmed, &written, 1),
            None => text.to_string(),
        }
    }
}

/// What a comparison is compared by: the fields of the key it compares, and
/// whether it is negated (`!==`); `None` for a node that is no comparison
/// of a key written field by field.
type ComparedFields<'c, 'f> = dyn Fn(&TypedExpr) -> Option<(&'f [String], bool)> + 'c;

/// `text`, parsed as `tree`, with each comparison `fields` gives the fields
/// of written field by field, and every other part as written; `None` where
/// a node of the tree has no span.
fn compared_by_field<'f>(
    text: &str,
    tree: &TypedExpr,
    fields: &ComparedFields<'_, 'f>,
) -> Option<String> {
    let span = tree.span.clone()?;
    if let (ExprKind::Binary { left, right, .. }, Some((names, negated))) =
        (&tree.kind, fields(tree))
    {
        let left = operand(&compared_by_field(text, left, fields)?);
        let right = operand(&compared_by_field(text, right, fields)?);
        let (compare, join) = if negated {
            ("!==", " || ")
        } else {
            ("===", " && ")
        };
        let each: Vec<String> = names
            .iter()
            .map(|field| format!("{left}.{field} {compare} {right}.{field}"))
            .collect();
        return Some(format!("({})", each.join(join)));
    }
    let mut out = String::new();
    let mut at = span.start;
    for child in tree.children() {
        let written = child.span.clone()?;
        out.push_str(text.get(at..written.start)?);
        out.push_str(&compared_by_field(text, child, fields)?);
        at = written.end;
    }
    out.push_str(text.get(at..span.end)?);
    Some(out)
}

/// `operand` as the object of a field's read: as written where it is a name,
/// a read of one or an element, in parentheses otherwise.
fn operand(operand: &str) -> String {
    if operand
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '[' | ']'))
    {
        operand.to_string()
    } else {
        format!("({operand})")
    }
}

/// The prefix of the aliases the instance imports its arguments' documents
/// under: `arg0_`, or the first `argN_` the generic's text does not hold, so
/// no alias the instance adds is a name the generic writes.
fn fresh_prefix(text: &str) -> String {
    let mut number = 0usize;
    loop {
        let prefix = format!("arg{number}_");
        if !text.contains(&prefix) {
            return prefix;
        }
        number += 1;
    }
}

/// Whether `attr` is a root's `name`, the attribute an algorithm names
/// itself by.
fn is_name(attr: &roxmltree::Attribute) -> bool {
    attr.name() == "name" && attr.namespace().is_none()
}

/// The edit of `content` that names the document whose root is `root`
/// `name` (D6), on the root's own row: its `name` written as `name`, or a
/// `name` added after the root's tag where it writes none.
fn naming(content: &str, root: &roxmltree::Node, name: &str) -> (Range<usize>, String) {
    let written = escape_xml_attribute(name);
    match root.attributes().find(is_name) {
        Some(attr) => {
            let range = attr.range_value();
            (range.start - 1..range.end + 1, format!("\"{written}\""))
        }
        None => {
            let start = root.range().start;
            let tag = content[start..]
                .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
                .map_or(start, |end| start + end);
            (tag..tag, format!(" name=\"{written}\""))
        }
    }
}

/// The instance `import` names of `generic`, written and named `unit`
/// ([`At::text`]).
fn write(
    generic: GenericDocument<'_>,
    import: InstanceImport<'_>,
    unit: &str,
) -> Result<Written, Located<ForgeError>> {
    let resolved = Resolved::of(import);
    let label = label_of(generic.path);
    let document = crate::nesting::document(generic.text)
        .map_err(|error| Located::<ForgeError>::unread(&error, label.diagnostic_label))?;
    let root = document.root_element();
    let ns = root
        .lookup_prefix(SCE_NAMESPACE)
        .map_or_else(String::new, |prefix| format!("{prefix}:"));
    let schemas = resolved.schemas(&root)?;
    let at = resolved
        .made(generic, &ns, &schemas)
        .map_err(|refused| resolved.at(refused))?;
    let (text, recursions) =
        at.text(generic, &root, unit, &ns)
            .map_err(|not_written| match not_written {
                NotWritten::PastRange(past) => reached(
                    Located::<ForgeError>::new(
                        ValidationError::BoundExprValueOutOfRange {
                            place: past.place,
                            expression: past.expression,
                            arguments: spelled(import.arguments),
                            value: past.value,
                        }
                        .into(),
                        label.diagnostic_label,
                        past.line,
                        None,
                    ),
                    import,
                ),
                NotWritten::Refused(refused) => reached(*refused, import),
            })?;
    let mut added = at.added;
    added.extend(recursions.iter().map(|(alias, _)| alias.clone()));
    Ok(Written {
        text,
        added,
        recursions,
    })
}

/// `refused`, a refusal of the read of an instance of `generic` at
/// `arguments`, as D5 sorts it: a refusal that is the instance's own
/// ([`keeps`]) as it is, and anything else, a rule the check once holds, as
/// `type-param/instance-breaks-its-generic`, naming the generic, the
/// arguments and the rule, with the refusal's own words, on its line and with
/// its related sites.
fn judged(
    refused: Located<ForgeError>,
    generic: &ParsedForge,
    arguments: &Arguments,
) -> Located<ForgeError> {
    let code = refused.error.diagnostic_payload().code;
    if keeps(code) {
        return refused;
    }
    let breaks = Located::<ForgeError>::new(
        ValidationError::InstanceBreaksItsGeneric {
            generic: generic.document.name().to_string(),
            arguments: spelled(arguments),
            rule: code.as_str().to_string(),
            refusal: refused.error.to_string(),
        }
        .into(),
        refused.location.file.clone(),
        refused.location.line,
        refused.location.col,
    );
    refused
        .related()
        .iter()
        .cloned()
        .fold(breaks, Located::related_to)
}

/// `refused`, a refusal of the instance `import` names, reached from the
/// import and from each argument it passes, in the order they are written
/// (SCE_ERROR_CONTRACT §2.4).
fn reached(refused: Located<ForgeError>, import: InstanceImport<'_>) -> Located<ForgeError> {
    let Some(site) = &import.arguments.site else {
        return refused;
    };
    let refused = each_spelled(import.arguments).into_iter().rev().fold(
        refused,
        |refused, (line, actual)| {
            refused.reached_through(
                SourceLocation {
                    file: site.file.clone(),
                    line,
                    col: None,
                },
                Some(actual),
            )
        },
    );
    refused.reached_through(site.clone(), Some(import.src.to_string()))
}

/// Each argument of `arguments`, with its line, as `NAME = ARGUMENT` in the
/// importer's spelling.
fn each_spelled(arguments: &Arguments) -> Vec<(Option<u32>, String)> {
    let types = arguments.types.iter().map(|argument| {
        (
            argument.line,
            format!("{} = {}", argument.name, argument.ty),
        )
    });
    let bounds = arguments.bounds.iter().map(|argument| {
        let bracket = argument.bound.to_string();
        let bound = bracket.trim_start_matches('[').trim_end_matches(']');
        (argument.line, format!("{} = {bound}", argument.name))
    });
    let algorithms = arguments.algorithms.iter().map(|argument| {
        (
            argument.line,
            format!("{} = {}", argument.name, argument.alias),
        )
    });
    types.chain(bounds).chain(algorithms).collect()
}

/// The arguments as a refusal names them: `E = uint64, N = 1024`.
fn spelled(arguments: &Arguments) -> String {
    each_spelled(arguments)
        .into_iter()
        .map(|(_, argument)| argument)
        .collect::<Vec<_>>()
        .join(", ")
}
