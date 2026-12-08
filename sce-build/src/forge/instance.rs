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
//! An instance is its generic and its canonical arguments
//! ([`InstanceIdentity`], D3), and it is made once per identity: the fact
//! [`INSTANCES`] is keyed by the identity and the generic's text. The instances
//! made are finitely many, and the making ends. An instance is made only where
//! an import is read ([`crate::forge::import_source::imported`]), and the imports it
//! holds are its generic's, which lie below the generic in the acyclic graph of
//! the documents' imports, and the ones it adds for its arguments, which lie
//! below the import that made it in the acyclic graph of its importer's
//! arguments (`type-param/argument-cycle`). So each import read from an instance
//! is lower in one of the two orders, and no generic reaches itself at
//! another argument.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::forge::check_once::{self, BodyTyping, Slot};
use crate::forge::diagnostic::{DiagnosticCode, SingleDiagnostic};
use crate::forge::error::{
    ForgeError, GenerateError, ImportError, Located, SourceLocation, ValidationError, XmlError,
};
use crate::forge::expr::{parse_to_ast, ExprKind, TypedExpr};
use crate::forge::import_source::{imported_src, label_of};
use crate::forge::model::{EnumRef, ForgeDocument, ForgeKind, ParsedForge, SceType, SCE_NAMESPACE};
use crate::forge::symbol_mangling::{
    encode_arguments, instance_unit_name, strict_identifiers, unit_name_within_limit,
};
use crate::forge::type_param::{is_declaration, type_aliases, ArgumentDocument, Arguments, Sort};
use crate::forge::value_type::{Bound, MapOrder, TypeOf, WrittenType};
use crate::parser::escape_xml_attribute;
use crate::DocumentLabel;

/// The kind of the fact [`read`] is (docs/adr/0189, D3), as `crate::query`
/// keeps it and `--timings` counts it: one instance per identity and generic
/// text.
pub const INSTANCES: &str = "instances";

/// The codes of D5's first kind of refusal, a number: what the arguments'
/// sizes make of an instance (its largest encodings, a bound, a literal, a
/// slot, a cost). The instance is refused by its own code, as a written
/// document of the same numbers would be; the generic is not at fault. With
/// `generate/unsupported-feature`, a lane's refusal (the second kind), these
/// are the refusals an instance keeps as they are; any other code is a rule
/// the check once holds, and the instance that breaks it is
/// `type-param/instance-breaks-its-generic` (the third).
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
    /// named `unit`.
    pub fn record(&self, unit: &str) -> InstanceRecord {
        InstanceRecord {
            generic: self.generic.clone(),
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

/// An instance as a generated tree's manifest and sourcemap name it (D6):
/// its generic's identity, its canonical arguments in the identity's order
/// (D3), and the name of its unit, shortened where the run's identifiers are
/// held to C11's limit.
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

/// An instance made and read: its identity, the document its arguments make,
/// that document read as a written one, and the aliases of the imports it
/// adds for the documents its arguments name.
#[derive(Debug, Clone)]
pub struct Instance {
    pub identity: InstanceIdentity,
    pub text: String,
    pub parsed: ParsedForge,
    pub added: Vec<String>,
}

impl Instance {
    /// The instance as the manifest and the sourcemap name it (D6): its
    /// unit is the document it reads as, named for it.
    pub fn record(&self) -> InstanceRecord {
        self.identity.record(self.parsed.document.name())
    }
}

/// What makes an imported document an instance
/// ([`crate::forge::import_source::ImportSource::instance`]): its identity as
/// one text, the aliases of the imports it adds for the documents its
/// arguments name, which a walk of its imports follows below the import that
/// made it, and the instance as a manifest names it.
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
    let (text, _) = write(generic, import, &unit)?;
    Ok((identity, text))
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
pub fn read(
    generic: GenericDocument<'_>,
    import: InstanceImport<'_>,
) -> Result<Instance, Located<ForgeError>> {
    let identity = identify(generic, import)?;
    let key = (identity.text(), generic.text.to_string());
    crate::query::get(INSTANCES, key, || {
        let unit = identity.unit_name(generic.parsed.document.name());
        let (text, added) = write(generic, import, &unit)?;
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
        Ok(Instance {
            identity,
            text,
            parsed,
            added,
        })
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
        } => TypeOf::Map {
            key: Box::new(substituted(key, at)),
            value: Box::new(substituted(value, at)),
            max: bound(max),
            order: order_at(order, at),
        },
        TypeOf::Set { key, max, order } => TypeOf::Set {
            key: Box::new(substituted(key, at)),
            max: bound(max),
            order: order_at(order, at),
        },
        TypeOf::Decimal(decimal) => TypeOf::Decimal(*decimal),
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
fn canonical_bound(bound: &Bound) -> Bound {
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
struct Resolved<'a> {
    import: InstanceImport<'a>,
    documents: BTreeMap<&'a str, &'a ArgumentDocument>,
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

    /// What the instance of `generic` writes each parameter as, and the
    /// imports it adds, each element in the namespace prefix `ns`.
    fn made(&self, generic: GenericDocument<'_>, ns: &str) -> Result<At, ForgeError> {
        // The documents the instance imports under an alias of its own: each
        // one a type argument names, and each one the arguments of a document
        // an argument names name in turn. One import per identity, its alias
        // numbered in the order of the identities, so the text is the
        // identity's whichever aliases the importer wrote.
        let mut named: BTreeSet<&str> = BTreeSet::new();
        for argument in &self.import.arguments.types {
            named.extend(type_aliases(&argument.ty));
        }
        for document in self.documents.values() {
            named.extend(document.arguments.aliases());
        }
        let mut identities: BTreeMap<&str, String> = BTreeMap::new();
        for alias in named {
            let document = self.document(alias, "an argument")?;
            identities.insert(alias, self.identity(document)?);
        }
        let prefix = fresh_prefix(generic.text);
        let distinct: Vec<&String> = identities
            .values()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let renamed: BTreeMap<&str, String> = identities
            .iter()
            .map(|(alias, identity)| {
                let number = distinct
                    .iter()
                    .position(|on| *on == identity)
                    .unwrap_or_default();
                (*alias, format!("{prefix}{number}"))
            })
            .collect();
        let name = |document: &ArgumentDocument| -> Result<String, ForgeError> {
            renamed
                .get(document.alias.as_str())
                .cloned()
                .ok_or_else(|| {
                    self.outside(
                        "an argument",
                        format!(
                            "names `{}`, which no import of the importer names",
                            document.alias
                        ),
                    )
                })
        };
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
        // One import per identity, written in the order the identities are
        // numbered in, each from the first alias that names it: the text is the
        // identity's whichever aliases the importer wrote, and in whichever
        // order.
        let mut by_identity: BTreeMap<&String, &str> = BTreeMap::new();
        for (alias, identity) in &identities {
            by_identity.entry(identity).or_insert(*alias);
        }
        let mut imports = String::new();
        let mut added = Vec::new();
        for alias in by_identity.into_values() {
            let document = self.document(alias, "an argument")?;
            let alias = name(document)?;
            imports.push_str(&self.import_element(ns, document, &alias, &name)?);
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
}

impl At {
    /// The instance's text: `generic`, whose root is `root`, with each
    /// declaration blanked, the imports added in the place of the first, each
    /// attribute that writes a parameter written at its argument, each on the
    /// row it was written on, and the root named `unit` (D6). Refused where a
    /// bound expression's value at the arguments is no bound (docs/adr/0192,
    /// D4).
    fn text(
        &self,
        generic: GenericDocument<'_>,
        root: &roxmltree::Node,
        unit: &str,
    ) -> Result<String, PastRange> {
        let content = generic.text;
        let mut edits: Vec<(Range<usize>, String)> = vec![naming(content, root, unit)];
        for (number, node) in root.children().filter(is_declaration).enumerate() {
            let range = node.range();
            let blank = check_once::blanked(&content[range.clone()]);
            let written = if number == 0 {
                format!("{}{blank}", self.imports)
            } else {
                blank
            };
            edits.push((range, written));
        }
        let base_dir = generic.path.parent().unwrap_or_else(|| Path::new("."));
        let typing = (!self.fields.is_empty()).then(|| {
            BodyTyping::of(
                root,
                &generic.parsed.parameters,
                &generic.parsed.imports,
                base_dir,
            )
        });
        let kind = generic.parsed.document.kind();
        for node in root.descendants().filter(roxmltree::Node::is_element) {
            if node.ancestors().any(|ancestor| is_declaration(&ancestor)) {
                continue;
            }
            for attr in node.attributes() {
                if node == *root && is_name(&attr) {
                    continue;
                }
                let written = self
                    .attribute(kind, &node, &attr, typing.as_ref())
                    .map_err(|past| PastRange {
                        place: format!(
                            "<{}> {}=\"{}\"",
                            node.tag_name().name(),
                            attr.name(),
                            attr.value()
                        ),
                        line: crate::forge::type_param::line_of(&node),
                        ..past
                    })?;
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
        Ok(text)
    }

    /// `attr` of `node`, in a generic of `kind`, as the instance writes it:
    /// `None` where it writes it as it is.
    fn attribute(
        &self,
        kind: ForgeKind,
        node: &roxmltree::Node,
        attr: &roxmltree::Attribute,
        typing: Option<&BodyTyping<'_>>,
    ) -> Result<Option<String>, PastRange> {
        let sce_element = node.tag_name().namespace() == Some(SCE_NAMESPACE);
        let value = attr.value();
        if check_once::holds_a_type(attr, sce_element) {
            if !value.contains('$') {
                return Ok(None);
            }
            let Ok(ty) = WrittenType::read(value) else {
                return Ok(None);
            };
            let written = self.substituted(&ty)?;
            // D3: an algorithm's parameter is a view of its argument, which
            // writes no outermost bound, seen through every `optional<…>` as
            // the reader reads a parameter: where the generic wrote none
            // (`$T`, `optional<$T>`), the bound an argument brings is not
            // written.
            let viewed = check_once::slot_of(kind, node, sce_element) == Some(Slot::Param)
                && ty.clone().split_outer_bound().1.is_none();
            let written = if viewed {
                written.without_outer_bound()
            } else {
                written
            };
            return Ok(Some(written.to_string()));
        }
        let local = node.tag_name().name();
        // The bound a generic hands its own import, a parameter or an
        // expression of them, as its number (docs/adr/0192, D1 and D4).
        if sce_element && local == "bound-arg" && attr.name() == "bound" {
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
    /// ([`Self::bound_at`]); refused where one is no bound.
    fn substituted(&self, ty: &WrittenType) -> Result<WrittenType, PastRange> {
        for bound in ty.stated_bounds() {
            self.bound_at(bound)?;
        }
        Ok(substituted(
            ty,
            &Substitution {
                param: &|name: &str| self.types.get(name).cloned(),
                bound: &|bound: &Bound| self.bound_at(bound).unwrap_or_else(|_| bound.clone()),
                alias: &|alias: &str| alias.to_string(),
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

/// The text and the added imports of the instance `import` names of
/// `generic`, named `unit` ([`At::text`]).
fn write(
    generic: GenericDocument<'_>,
    import: InstanceImport<'_>,
    unit: &str,
) -> Result<(String, Vec<String>), Located<ForgeError>> {
    let resolved = Resolved::of(import);
    let label = label_of(generic.path);
    let document = roxmltree::Document::parse(generic.text).map_err(|error| {
        Located::<ForgeError>::new(
            XmlError::from_roxmltree(&error).into(),
            label.diagnostic_label,
            None,
            None,
        )
    })?;
    let root = document.root_element();
    // docs/adr/0209, D6: an instance of a generic that holds a static
    // statement is the statements its record makes. No instance writes
    // them yet, so one is refused by name, at the generic's first static
    // statement.
    if crate::forge::field_walk::holds(&root) {
        return Err(reached(
            Located::<ForgeError>::new(
                GenerateError::unsupported(format!(
                    "`{}` holds a static statement (<sce:fields>, <sce:shape>, <sce:build>), \
                     which an instance writes as the statements its record makes, and no \
                     instance writes them yet ({})",
                    generic.parsed.document.name(),
                    crate::forge::field_walk::INSTANCE_LANDING
                ))
                .into(),
                label.diagnostic_label,
                crate::forge::field_walk::first_line(&root),
                None,
            ),
            import,
        ));
    }
    let ns = root
        .lookup_prefix(SCE_NAMESPACE)
        .map_or_else(String::new, |prefix| format!("{prefix}:"));
    let at = resolved
        .made(generic, &ns)
        .map_err(|refused| resolved.at(refused))?;
    let text = at.text(generic, &root, unit).map_err(|past| {
        reached(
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
        )
    })?;
    Ok((text, at.added))
}

/// `refused`, a refusal of the read of an instance of `generic` at
/// `arguments`, as D5 sorts it: a number ([`NUMBER_CODES`]) and a lane
/// (`generate/unsupported-feature`) as they are, and anything else, a rule
/// the check once holds, as `type-param/instance-breaks-its-generic`, naming
/// the generic, the arguments and the rule, with the refusal's own words, on
/// its line and with its related sites.
fn judged(
    refused: Located<ForgeError>,
    generic: &ParsedForge,
    arguments: &Arguments,
) -> Located<ForgeError> {
    let code = refused.error.diagnostic_payload().code;
    if code == DiagnosticCode::GenerateUnsupportedFeature || NUMBER_CODES.contains(&code) {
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
