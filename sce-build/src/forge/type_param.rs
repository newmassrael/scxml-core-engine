// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The parameters a generic document declares, and the arguments an import
//! passes them (docs/adr/0166, D1 to D3 and D6).
//!
//! A document of the `algorithm`, `event-schema` or `union` kind, or a
//! `codec` of `sce:encoding="cbor"`, may declare type parameters
//! (`<sce:type-param name of>`), bound parameters (`<sce:bound-param name
//! min>`) and, an algorithm alone, algorithm parameters
//! (`<sce:algorithm-param name>` holding a `<sce:signature>`), as the first
//! children of its root. A use writes the parameter with the sigil `$`: a
//! type as `$E` wherever the grammar takes a type, a bound as `[$N]`, and an
//! algorithm by its name where an imported algorithm's alias is called.
//!
//! An import of a generic gives each parameter exactly one argument
//! (`<sce:type-arg name type>`, `<sce:bound-arg name bound>`,
//! `<sce:algorithm-arg name ref>`). `sce-codegen`'s `--type-arg`,
//! `--bound-arg` and `--algorithm-arg` give the root document's, read as an
//! import's are ([`scope`]).
//!
//! What this module holds is the reading: the declarations, the arguments, the
//! documents the arguments name ([`resolve_argument_documents`]), and the rules
//! a reader decides alone. A generic generates nothing of its own: each
//! instance is the document its arguments make (D5), made and judged where an
//! import of the generic is read ([`crate::forge::instance`]), and generated
//! as its own unit (D6): a set generates each instance its imports name once,
//! and the command line names the instance of a generic root ([`hold_root`]).
//! Every lane generates the unit, since the instance is a written document,
//! and the Interpreter lowers it as it lowers one.

use crate::rows::Placed as _;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::cli_error::CliError;
use crate::forge::error::{ForgeError, ImportError, Located, SourceLocation, ValidationError};
use crate::forge::instance::{GenericDocument, Instance, InstanceImport};
use crate::forge::model::{AlgorithmSignature, ForgeImport, ForgeKind, ParsedForge, SCE_NAMESPACE};
use crate::forge::parser::{located, sce_children, sce_children_among};
use crate::forge::value_type::{is_parameter_name, Bound, WrittenType};

/// The kinds that take parameters, as a refusal names them (D1).
pub const PARAMETRIC_KINDS: &str =
    "an algorithm, an event schema, a union or a codec of sce:encoding=\"cbor\"";

/// The elements that declare a parameter, in the order D1 lists them.
pub(crate) const DECLARATIONS: &[&str] = &["type-param", "bound-param", "algorithm-param"];

/// What a contract on an algorithm parameter is written with, refused until a
/// signature carries one (D2).
const CONTRACTS: &[&str] = &["require", "ensure"];

/// A class a type parameter's `of=` names (D2): a structural predicate the
/// build decides of every type, so a type holds a class in one way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum TypeClass {
    /// Not an `optional` at its top.
    Present,
    /// Holds no map and no set at any depth.
    Wire,
    /// A key a body compares with `===`.
    Key,
    /// What one field of a record an algorithm takes holds.
    Entry,
    /// A fixed-width number, `bool` or an enum.
    Scalar,
    /// A type that writes no bound at its top.
    Fixed,
    /// A record type.
    Record,
    /// A record type whose fields a generic walks and builds (docs/adr/0209, D1).
    Product,
    /// A type that has its one deterministic CBOR form.
    Cbor,
    /// The eight integer types.
    Integer,
    /// `uint8` to `uint64`.
    Unsigned,
    /// `int8` to `int64`.
    Signed,
    /// `float32` and `float64`.
    Float,
}

impl TypeClass {
    /// Every class, in the order D2's table lists them.
    pub const ALL: [Self; 13] = [
        Self::Present,
        Self::Wire,
        Self::Key,
        Self::Entry,
        Self::Scalar,
        Self::Fixed,
        Self::Record,
        Self::Product,
        Self::Cbor,
        Self::Integer,
        Self::Unsigned,
        Self::Signed,
        Self::Float,
    ];

    /// The class as `of=` spells it.
    pub fn as_attr(self) -> &'static str {
        match self {
            Self::Present => "present",
            Self::Wire => "wire",
            Self::Key => "key",
            Self::Entry => "entry",
            Self::Scalar => "scalar",
            Self::Fixed => "fixed",
            Self::Record => "record",
            Self::Product => "product",
            Self::Cbor => "cbor",
            Self::Integer => "integer",
            Self::Unsigned => "unsigned",
            Self::Signed => "signed",
            Self::Float => "float",
        }
    }

    /// The class `word` spells, or `None` for a word that is none.
    pub fn from_attr(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|class| class.as_attr() == word)
    }
}

/// `<sce:type-param name of>`: a type the document does not fix, ranging over
/// the types that hold every class of `classes` (every type where it is
/// empty).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TypeParameter {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<TypeClass>,
    /// The declaration's line, where a refusal of it is placed.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// `<sce:bound-param name min>`: a bound of at least `min` and at most
/// 2^32 - 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct BoundParameter {
    pub name: String,
    pub min: u32,
    #[serde(skip)]
    pub line: Option<u32>,
}

/// `<sce:algorithm-param name>`: an algorithm of the declared signature, given
/// at each import, called by its name.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct AlgorithmParameter {
    pub name: String,
    pub signature: AlgorithmSignature,
    #[serde(skip)]
    pub line: Option<u32>,
}

/// The sort of a parameter: what its argument is and where it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    Type,
    Bound,
    Algorithm,
}

impl Sort {
    /// The sort as a refusal names it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Type => "type",
            Self::Bound => "bound",
            Self::Algorithm => "algorithm",
        }
    }
}

/// The parameters one document declares (D1), each name unique among them.
#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Parameters {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<TypeParameter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bounds: Vec<BoundParameter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub algorithms: Vec<AlgorithmParameter>,
    /// The operations of an algorithm's body the check once reached through a
    /// place an import types, judged where the document's imports are read
    /// ([`crate::forge::check_once::check_imports`]).
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub(crate) residual: Vec<crate::forge::check_once::Residual>,
    /// The forms of a generic that holds a static statement, each as it was
    /// read (docs/adr/0209, D5; `crate::forge::field_walk::check`): what each
    /// form's imports pass is judged where the document's imports are read,
    /// beside the document's own.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub forms: Vec<ParsedForge>,
}

impl Parameters {
    /// Whether the document declares none: a written document, not a generic.
    pub fn is_empty(&self) -> bool {
        self.types.is_empty() && self.bounds.is_empty() && self.algorithms.is_empty()
    }

    /// The sort of the parameter `name` names, or `None` for a name no
    /// parameter has.
    pub fn sort_of(&self, name: &str) -> Option<Sort> {
        if self.types.iter().any(|p| p.name == name) {
            Some(Sort::Type)
        } else if self.bounds.iter().any(|p| p.name == name) {
            Some(Sort::Bound)
        } else if self.algorithms.iter().any(|p| p.name == name) {
            Some(Sort::Algorithm)
        } else {
            None
        }
    }

    /// Every parameter's name, sort and line, in declaration order by sort.
    pub fn each(&self) -> Vec<(&str, Sort, Option<u32>)> {
        let types = self
            .types
            .iter()
            .map(|p| (p.name.as_str(), Sort::Type, p.line));
        let bounds = self
            .bounds
            .iter()
            .map(|p| (p.name.as_str(), Sort::Bound, p.line));
        let algorithms = self
            .algorithms
            .iter()
            .map(|p| (p.name.as_str(), Sort::Algorithm, p.line));
        types.chain(bounds).chain(algorithms).collect()
    }
}

/// `<sce:type-arg name type>`: the type a parameter is given, in the
/// importer's names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TypeArgument {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: WrittenType,
    #[serde(skip)]
    pub line: Option<u32>,
}

/// `<sce:bound-arg name bound>`: a number, a named limit of the importer, or
/// a bound parameter of a generic importer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct BoundArgument {
    pub name: String,
    pub bound: Bound,
    #[serde(skip)]
    pub line: Option<u32>,
}

/// `<sce:algorithm-arg name ref>`: the alias of an algorithm the importer
/// imports, or an algorithm parameter of a generic importer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct AlgorithmArgument {
    pub name: String,
    #[serde(rename = "ref")]
    pub alias: String,
    #[serde(skip)]
    pub line: Option<u32>,
}

/// The arguments one import passes (D3), or the command line passes the root
/// document (D6).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Arguments {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<TypeArgument>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bounds: Vec<BoundArgument>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub algorithms: Vec<AlgorithmArgument>,
    /// The documents the arguments name by the importer's aliases, each with
    /// what the importer's import of it passes in turn
    /// ([`resolve_argument_documents`]): what an instance is made of (D5).
    /// The importer's reading of its own imports, written nowhere, so it does
    /// not cross the forge-AST.
    #[serde(skip)]
    pub documents: Vec<ArgumentDocument>,
    /// The `<sce:import>` that passes the arguments, where a refusal of the
    /// instance they make is reached from (SCE_ERROR_CONTRACT §2.4); `None`
    /// where none is passed, and for the command line's.
    #[serde(skip)]
    pub site: Option<SourceLocation>,
}

/// A document an argument names by an alias of its importer (D3): the
/// importer's import of it, with the arguments that import passes in turn,
/// each with the documents it names. Read where the importer's imports are
/// read ([`resolve_argument_documents`]), so an instance is made of what its
/// importer wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ArgumentDocument {
    /// The importer's alias, as an argument writes it.
    pub alias: String,
    pub kind: ForgeKind,
    /// The import's `src`, read from the importer's directory.
    pub src: String,
    /// The member an import of an inductive document names (docs/adr/0164,
    /// D1).
    pub member: Option<String>,
    /// What the importer's import of the document passes it.
    pub arguments: Arguments,
}

impl Arguments {
    /// Whether no argument is passed.
    pub fn is_empty(&self) -> bool {
        self.types.is_empty() && self.bounds.is_empty() && self.algorithms.is_empty()
    }

    /// Each document the arguments name, at any depth, by its `src` as the
    /// arguments hold it: of arguments read anywhere ([`read_anywhere`]) or
    /// written on the command line, its identity. What an instance is
    /// generated from beside its generic (D6).
    pub fn named_documents(&self) -> Vec<PathBuf> {
        self.documents
            .iter()
            .flat_map(|document| {
                std::iter::once(PathBuf::from(&document.src))
                    .chain(document.arguments.named_documents())
            })
            .collect()
    }

    /// The aliases of the importer the arguments name, each once, in the
    /// order they are written: each record, union, enum, member of an
    /// inductive document and comparison of a map's order a type argument
    /// names, then each algorithm an algorithm argument names.
    pub fn aliases(&self) -> Vec<&str> {
        let types = self
            .types
            .iter()
            .flat_map(|argument| type_aliases(&argument.ty));
        let algorithms = self.algorithms.iter().map(|argument| argument.alias.trim());
        let mut out: Vec<&str> = Vec::new();
        for alias in types.chain(algorithms) {
            if !out.contains(&alias) {
                out.push(alias);
            }
        }
        out
    }

    /// Every argument's name and sort, in the order of the sorts.
    pub fn each(&self) -> Vec<(&str, Sort)> {
        let types = self.types.iter().map(|a| (a.name.as_str(), Sort::Type));
        let bounds = self.bounds.iter().map(|a| (a.name.as_str(), Sort::Bound));
        let algorithms = self
            .algorithms
            .iter()
            .map(|a| (a.name.as_str(), Sort::Algorithm));
        types.chain(bounds).chain(algorithms).collect()
    }
}

/// The aliases of the importer `ty`, a type written in its names, names:
/// each record, union, enum and member of an inductive document, and each
/// comparison a map or a set is walked in the order of (docs/adr/0207, D1), in
/// the order of the sorts, each sort in the order it is written.
pub(crate) fn type_aliases(ty: &WrittenType) -> Vec<&str> {
    let mut out = ty.record_aliases();
    out.extend(ty.union_aliases());
    out.extend(ty.enum_aliases());
    out.extend(ty.member_uses().into_iter().map(|member| member.alias));
    out.extend(
        ty.ordered_maps()
            .into_iter()
            .map(|ordered| ordered.comparison),
    );
    out
}

/// The 1-based line `node` starts on.
pub(crate) fn line_of(node: &roxmltree::Node) -> Option<u32> {
    Some(node.document().place_at(node.range().start).row)
}

/// `node`'s attribute `attr`, or the refusal of its absence.
fn required<'a>(
    node: &roxmltree::Node<'a, '_>,
    element: &str,
    attr: &str,
    doc_name: &str,
) -> Result<&'a str, Located<ForgeError>> {
    node.attribute(attr).ok_or_else(|| {
        located(
            node,
            doc_name,
            ValidationError::MissingAttribute {
                element: element.to_string(),
                attr: attr.to_string(),
            },
        )
    })
}

/// A parameter's or an argument's `name`, held to the spelling a use writes
/// after its sigil.
pub(crate) fn read_name(
    node: &roxmltree::Node,
    element: &str,
    doc_name: &str,
) -> Result<String, Located<ForgeError>> {
    let name = required(node, element, "name", doc_name)?;
    if !is_parameter_name(name) {
        return Err(located(
            node,
            doc_name,
            ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: "name".into(),
                value: name.to_string(),
                rule: "a parameter's name is spelled as an alias is, a letter or `_` and then \
                       letters, digits and `_` (docs/adr/0166, D1)"
                    .into(),
            },
        ));
    }
    Ok(name.to_string())
}

/// What a document of `kind` is, as a refusal of a declaration names it, and
/// whether it takes type and bound parameters (D1).
fn takes_parameters(root: &roxmltree::Node, kind: ForgeKind) -> (String, bool) {
    match kind {
        ForgeKind::Algorithm | ForgeKind::EventSchema | ForgeKind::Union => {
            (kind.as_attr().to_string(), true)
        }
        ForgeKind::Codec => match root.attribute((SCE_NAMESPACE, "encoding")) {
            Some("cbor") => (kind.as_attr().to_string(), true),
            Some(other) => (format!("codec of sce:encoding=\"{other}\""), false),
            None => ("codec of the binary encoding".to_string(), false),
        },
        _ => (kind.as_attr().to_string(), false),
    }
}

/// The parameters `root` declares, a document of `kind` (D1 and D2): every
/// forge document is read through here, so a kind that takes none refuses a
/// declaration by name, before anything reads a type of it.
pub(crate) fn read_parameters(
    root: &roxmltree::Node,
    kind: ForgeKind,
    doc_name: &str,
) -> Result<Parameters, Located<ForgeError>> {
    hold_declarations_first(root, doc_name)?;
    let (kind_text, parametric) = takes_parameters(root, kind);
    let mut parameters = Parameters::default();
    let mut names: BTreeSet<String> = BTreeSet::new();
    for node in sce_children_among(root, DECLARATIONS) {
        let local = node.tag_name().name();
        let element = format!("<sce:{local}>");
        let name = read_name(&node, &element, doc_name)?;
        let written = format!("<sce:{local} name=\"{name}\">");
        let admitted = if local == "algorithm-param" {
            kind == ForgeKind::Algorithm
        } else {
            parametric
        };
        if !admitted {
            let takes = if local == "algorithm-param" {
                "an algorithm"
            } else {
                PARAMETRIC_KINDS
            };
            return Err(located(
                &node,
                doc_name,
                ValidationError::KindNotParametric {
                    element: written,
                    kind: kind_text,
                    takes: takes.to_string(),
                },
            ));
        }
        if !names.insert(name.clone()) {
            return Err(located(
                &node,
                doc_name,
                ValidationError::DuplicateId {
                    kind,
                    what: "parameter".into(),
                    id: name,
                },
            ));
        }
        let line = line_of(&node);
        match local {
            "type-param" => {
                let classes = read_classes(&node, &written, doc_name)?;
                parameters.types.push(TypeParameter {
                    name,
                    classes,
                    line,
                });
            }
            "bound-param" => {
                let min = read_min(&node, &written, doc_name)?;
                parameters.bounds.push(BoundParameter { name, min, line });
            }
            _ => {
                if let Some(contract) = sce_children_among(&node, CONTRACTS).next() {
                    return Err(located(
                        &contract,
                        doc_name,
                        ValidationError::AlgorithmParamContract {
                            name,
                            contract: format!("<sce:{}>", contract.tag_name().name()),
                        },
                    ));
                }
                let Some(signature) = sce_children(&node, "signature").next() else {
                    return Err(located(
                        &node,
                        doc_name,
                        ValidationError::MissingElement {
                            kind: ForgeKind::Algorithm,
                            element: "sce:signature".into(),
                        },
                    ));
                };
                let signature =
                    crate::forge::parser::parse_algorithm_signature(&signature, doc_name)?;
                parameters.algorithms.push(AlgorithmParameter {
                    name,
                    signature,
                    line,
                });
            }
        }
    }
    Ok(parameters)
}

/// The classes `node`, a `<sce:type-param>` a refusal names as `written`,
/// declares by its `of` (D2), each once, in the order written. The one reader
/// of a document's type parameters and of an arm's type variables
/// (docs/adr/0209, D3).
pub(crate) fn read_classes(
    node: &roxmltree::Node,
    written: &str,
    doc_name: &str,
) -> Result<Vec<TypeClass>, Located<ForgeError>> {
    let mut classes = Vec::new();
    for word in node.attribute("of").unwrap_or_default().split_whitespace() {
        let Some(class) = TypeClass::from_attr(word) else {
            return Err(located(
                node,
                doc_name,
                ValidationError::InvalidAttribute {
                    element: written.to_string(),
                    attr: "of".into(),
                    value: word.to_string(),
                    allowed: TypeClass::ALL
                        .iter()
                        .map(|class| class.as_attr().to_string())
                        .collect(),
                },
            ));
        };
        if !classes.contains(&class) {
            classes.push(class);
        }
    }
    Ok(classes)
}

/// The fewest `node`, a `<sce:bound-param>` a refusal names as `written`,
/// ranges over (D2): its `min`, or 1. The one reader of a document's bound
/// parameters and of an arm's bound variables (docs/adr/0209, D3).
pub(crate) fn read_min(
    node: &roxmltree::Node,
    written: &str,
    doc_name: &str,
) -> Result<u32, Located<ForgeError>> {
    match node.attribute("min") {
        None => Ok(1),
        Some(text) => match text.trim().parse::<u32>() {
            Ok(min) if min > 0 => Ok(min),
            _ => Err(located(
                node,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: written.to_string(),
                    attr: "min".into(),
                    value: text.to_string(),
                    rule: "the fewest a bound parameter ranges over, a positive integer that \
                           fits in 32 bits (docs/adr/0166, D2)"
                        .into(),
                },
            )),
        },
    }
}

/// Whether `node` is an arm of a `<sce:shape>`, a `<sce:when>`
/// (docs/adr/0209, D3).
pub(crate) fn is_arm(node: &roxmltree::Node) -> bool {
    node.is_element()
        && node.tag_name().namespace() == Some(SCE_NAMESPACE)
        && node.tag_name().name() == "when"
}

/// What a use written in `arm` is held to (docs/adr/0209, D3): the
/// document's `parameters` and the variables the arm declares, each by its
/// name and its sort. Their classes and their `min` are the arm's reader's
/// (`crate::forge::field_walk`), which also refuses a name declared twice.
fn with_arm_variables(parameters: &Parameters, arm: &roxmltree::Node) -> Parameters {
    let mut scope = parameters.clone();
    for node in arm.children().filter(is_declaration) {
        let Some(name) = node.attribute("name") else {
            continue;
        };
        let line = line_of(&node);
        match node.tag_name().name() {
            "type-param" => scope.types.push(TypeParameter {
                name: name.to_string(),
                classes: Vec::new(),
                line,
            }),
            "bound-param" => scope.bounds.push(BoundParameter {
                name: name.to_string(),
                min: 1,
                line,
            }),
            _ => {}
        }
    }
    scope
}

/// Whether `node` declares a parameter.
pub(crate) fn is_declaration(node: &roxmltree::Node) -> bool {
    node.tag_name().namespace() == Some(SCE_NAMESPACE)
        && DECLARATIONS.contains(&node.tag_name().name())
}

/// The declarations are the first children of the root, before its imports
/// (D1): one place a reader of the document finds every parameter.
fn hold_declarations_first(
    root: &roxmltree::Node,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    let mut other = None;
    for child in root.children().filter(roxmltree::Node::is_element) {
        if !is_declaration(&child) {
            if other.is_none() {
                other = Some(child);
            }
        } else if let Some(before) = other {
            return Err(located(
                &child,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:{}>", child.tag_name().name()),
                    attr: "(element)".into(),
                    value: String::new(),
                    rule: format!(
                        "a document declares its parameters as the first children of its \
                         <scxml> root, and this one follows <{}> (docs/adr/0166, D1)",
                        before.tag_name().name()
                    ),
                },
            ));
        }
    }
    Ok(())
}

/// A statechart declares no parameter (D1: its types reach the events it takes
/// and sends, and an event's name names one schema), and names none.
pub(crate) fn refuse_in_statechart(
    root: &roxmltree::Node,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    if let Some(node) = root
        .children()
        .find(|child| child.is_element() && is_declaration(child))
    {
        let local = node.tag_name().name();
        let name = node.attribute("name").unwrap_or_default();
        return Err(located(
            &node,
            doc_name,
            ValidationError::KindNotParametric {
                element: format!("<sce:{local} name=\"{name}\">"),
                kind: ForgeKind::Statechart.as_attr().to_string(),
                takes: PARAMETRIC_KINDS.to_string(),
            },
        ));
    }
    hold_uses(root, &Parameters::default(), doc_name, Uses::TypesOnly)
}

/// The arguments `import`, an `<sce:import>`, passes (D3).
pub(crate) fn read_arguments(
    import: &roxmltree::Node,
    doc_name: &str,
) -> Result<Arguments, Located<ForgeError>> {
    let mut arguments = Arguments::default();
    let mut names: BTreeSet<String> = BTreeSet::new();
    for node in sce_children_among(import, &["type-arg", "bound-arg", "algorithm-arg"]) {
        let local = node.tag_name().name();
        let element = format!("<sce:{local}>");
        let name = read_name(&node, &element, doc_name)?;
        let written = format!("<sce:{local} name=\"{name}\">");
        if !names.insert(name.clone()) {
            return Err(located(
                &node,
                doc_name,
                ValidationError::AttributeRuleViolated {
                    element: written,
                    attr: "name".into(),
                    value: name,
                    rule: "each parameter takes exactly one argument at an import \
                           (docs/adr/0166, D3)"
                        .into(),
                },
            ));
        }
        let line = line_of(&node);
        match local {
            "type-arg" => {
                let text = required(&node, &written, "type", doc_name)?;
                let ty = WrittenType::read(text).map_err(|refusal| {
                    located(
                        &node,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: written.clone(),
                            attr: "type".into(),
                            value: text.to_string(),
                            rule: refusal.rule(),
                        },
                    )
                })?;
                // docs/adr/0207, D1 and D6: a map or a set walked in the order
                // of a comparison names the comparison by the importer's alias
                // of it, as it names a record, and the instance imports that
                // document under an alias of its own ([`type_aliases`]).
                arguments.types.push(TypeArgument { name, ty, line });
            }
            "bound-arg" => {
                let text = required(&node, &written, "bound", doc_name)?;
                let bound = Bound::read(text).map_err(|refusal| {
                    located(
                        &node,
                        doc_name,
                        ValidationError::AttributeRuleViolated {
                            element: written.clone(),
                            attr: "bound".into(),
                            value: text.to_string(),
                            rule: refusal.rule(),
                        },
                    )
                })?;
                arguments.bounds.push(BoundArgument { name, bound, line });
            }
            _ => {
                let alias = required(&node, &written, "ref", doc_name)?.to_string();
                arguments
                    .algorithms
                    .push(AlgorithmArgument { name, alias, line });
            }
        }
    }
    if !arguments.is_empty() {
        arguments.site = Some(SourceLocation {
            file: doc_name.to_string(),
            line: line_of(import),
            col: None,
        });
    }
    Ok(arguments)
}

/// The documents the arguments of each of `imports`, the imports of one
/// document, name by its aliases ([`Arguments::documents`]), and the refusal
/// of arguments that name each other in a cycle (`type-param/argument-cycle`,
/// D3). Run where a document's imports are read, so every reader of them
/// holds the documents an instance is made of.
///
/// The imports whose arguments name another import's alias are a graph, and
/// the documents are filled in an order of it: an import after every import
/// its arguments name, so each document carries what its own import passes,
/// filled in turn. A cycle has no such order: `A` given `record:B` beside `B`
/// given `record:A` would be a type that holds itself, and an identity of
/// no end. It is refused at the import on it written first, naming the
/// aliases on it.
pub(crate) fn resolve_argument_documents(
    imports: &mut [ForgeImport],
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    let named: Vec<Vec<usize>> = imports
        .iter()
        .map(|import| {
            import
                .arguments
                .aliases()
                .into_iter()
                .filter_map(|alias| imports.iter().position(|other| other.alias == alias))
                .collect()
        })
        .collect();
    let order = argument_order(&named).map_err(|cycle| {
        let first = cycle[0];
        Located::new(
            ImportError::ArgumentCycle {
                cycle: cycle
                    .iter()
                    .chain(std::iter::once(&first))
                    .map(|at| imports[*at].alias.clone())
                    .collect(),
            }
            .into(),
            doc_name,
            imports[first].line,
            None,
        )
    })?;
    for at in order {
        let documents: Vec<ArgumentDocument> = named[at]
            .iter()
            .map(|other| {
                let import = &imports[*other];
                ArgumentDocument {
                    alias: import.alias.clone(),
                    kind: import.kind,
                    src: import.src.clone(),
                    member: import.member.clone(),
                    arguments: import.arguments.clone(),
                }
            })
            .collect();
        imports[at].arguments.documents = documents;
    }
    Ok(())
}

/// Where a walk of the graph of [`argument_order`] stands at an import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Visit {
    Unvisited,
    OnPath,
    Ordered,
}

/// An order of the imports in which each comes after every import `named`
/// says its arguments name, or, where there is none, a cycle of them, each
/// naming the next, starting at the one written first.
fn argument_order(named: &[Vec<usize>]) -> Result<Vec<usize>, Vec<usize>> {
    let mut marks = vec![Visit::Unvisited; named.len()];
    let mut path: Vec<usize> = Vec::new();
    let mut order: Vec<usize> = Vec::with_capacity(named.len());
    for at in 0..named.len() {
        visit_arguments(at, named, &mut marks, &mut path, &mut order)?;
    }
    Ok(order)
}

/// The depth-first walk of [`argument_order`] from the import `at`: `path`
/// holds the imports on the way to it, and `order` each import whose every
/// named import is already in it.
fn visit_arguments(
    at: usize,
    named: &[Vec<usize>],
    marks: &mut [Visit],
    path: &mut Vec<usize>,
    order: &mut Vec<usize>,
) -> Result<(), Vec<usize>> {
    match marks[at] {
        Visit::Ordered => return Ok(()),
        Visit::OnPath => {
            let from = path.iter().position(|on| *on == at).unwrap_or(0);
            let mut cycle = path[from..].to_vec();
            let first = cycle
                .iter()
                .enumerate()
                .min_by_key(|(_, import)| **import)
                .map_or(0, |(position, _)| position);
            cycle.rotate_left(first);
            return Err(cycle);
        }
        Visit::Unvisited => {}
    }
    marks[at] = Visit::OnPath;
    path.push(at);
    for next in &named[at] {
        visit_arguments(*next, named, marks, path, order)?;
    }
    path.pop();
    marks[at] = Visit::Ordered;
    order.push(at);
    Ok(())
}

/// Which uses [`hold_uses`] reads: a statechart's `sce:type` alone, whose
/// expressions may spell `$` as an ECMAScript name does, or every use a
/// generic writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Uses {
    TypesOnly,
    Every,
}

/// The parameter names `text` reads after `prefix` (`_x.limits.$`,
/// `_x.types.$`): what an expression reads a bound's number or a numeric
/// type's width by (D2).
fn read_after<'t>(text: &'t str, prefix: &str) -> Vec<&'t str> {
    text.match_indices(prefix)
        .map(|(at, _)| {
            let rest = &text[at + prefix.len()..];
            let len = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            &rest[..len]
        })
        .collect()
}

/// Every use of a parameter in `root` names one the document declares, of
/// the sort written there (`type-param/unknown-parameter`), and every
/// parameter has a use (`type-param/parameter-unused`), D1: a parameter no
/// slot, type or call names would make an instance's identity hang on an
/// argument that changes none of its values.
///
/// A use written in an arm of a `<sce:shape>` names a parameter of the
/// document or a variable of that arm (docs/adr/0209, D3). A form of a generic
/// that holds a static statement is a part of it, so a parameter another form
/// names is not unused in it (D5 there): the whole generic is judged of that.
pub(crate) fn hold_uses(
    root: &roxmltree::Node,
    parameters: &Parameters,
    doc_name: &str,
    uses: Uses,
) -> Result<(), Located<ForgeError>> {
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut arms: HashMap<roxmltree::NodeId, Parameters> = HashMap::new();
    for node in root.descendants().filter(roxmltree::Node::is_element) {
        let scope: &Parameters = match node.ancestors().find(is_arm) {
            Some(arm) => &*arms
                .entry(arm.id())
                .or_insert_with(|| with_arm_variables(parameters, &arm)),
            None => parameters,
        };
        let sce_element = node.tag_name().namespace() == Some(SCE_NAMESPACE);
        let local = node.tag_name().name();
        for attr in node.attributes() {
            let value = attr.value();
            let place = format!("<{local}> {}=\"{value}\"", attr.name());
            let mut met = |name: &str, sort: Sort| -> Result<(), Located<ForgeError>> {
                match scope.sort_of(name) {
                    Some(declared) if declared == sort => {
                        used.insert(name.to_string());
                        Ok(())
                    }
                    found => Err(located(
                        &node,
                        doc_name,
                        ValidationError::UnknownParameter {
                            place: place.clone(),
                            written: format!("${name}"),
                            reason: match found {
                                Some(declared) => format!(
                                    "names the {} parameter `{name}` where a {} is written",
                                    declared.word(),
                                    sort.word()
                                ),
                                None => "names no parameter of the document".to_string(),
                            },
                        },
                    )),
                }
            };
            let holds_a_type = attr.name() == "type"
                && (attr.namespace() == Some(SCE_NAMESPACE)
                    || (sce_element && attr.namespace().is_none()));
            if holds_a_type && value.contains(['$', '+', '*', '/', '(']) {
                if let Ok(ty) = WrittenType::read(value) {
                    for bound in ty.stated_bounds() {
                        hold_expression(bound, scope, &place)
                            .map_err(|refused| located(&node, doc_name, refused))?;
                    }
                    for name in ty.type_params() {
                        met(name, Sort::Type)?;
                    }
                    for name in ty.bound_params() {
                        met(name, Sort::Bound)?;
                    }
                }
            }
            if uses == Uses::TypesOnly {
                continue;
            }
            // A budget of a generic's bound parameters (docs/adr/0169, D2
            // item 5) uses each it names.
            if sce_element && local == "budget" && attr.name() == "ticks" {
                for name in crate::forge::budget::DeclaredBudget::parameters_in(value) {
                    met(name, Sort::Bound)?;
                }
            }
            if holds_a_bound(local, sce_element, &attr) {
                if let Ok(bound) = Bound::read(value) {
                    hold_expression(&bound, scope, &place)
                        .map_err(|refused| located(&node, doc_name, refused))?;
                    for name in bound.parameters() {
                        met(name, Sort::Bound)?;
                    }
                }
            }
            // A union's case may be a type parameter (D2), whose argument the
            // check once holds to the class `record`.
            if sce_element && local == "case" && attr.name() == "record" {
                if let Some(name) = value.trim().strip_prefix('$') {
                    met(name, Sort::Type)?;
                }
            }
            for name in read_after(value, "_x.limits.$") {
                met(name, Sort::Bound)?;
            }
            for name in read_after(value, "_x.types.$") {
                met(name, Sort::Type)?;
            }
            // An algorithm parameter is used where it is called, by an
            // expression or a `<sce:call target>`, handed on to an import, or
            // named as the order of a map or a set.
            if parameters.algorithms.is_empty() {
                continue;
            }
            for callee in algorithms_called(local, sce_element, &attr) {
                if parameters.algorithms.iter().any(|p| p.name == callee) {
                    used.insert(callee);
                }
            }
            // docs/adr/0207, D1: and where the type of a map or a set names
            // it as the order its keys are walked in, which a put of an
            // absent key calls it for.
            if holds_a_type {
                if let Ok(ty) = WrittenType::read(value) {
                    for ordered in ty.ordered_maps() {
                        if parameters
                            .algorithms
                            .iter()
                            .any(|p| p.name == ordered.comparison)
                        {
                            used.insert(ordered.comparison.to_string());
                        }
                    }
                }
            }
        }
    }
    if crate::forge::field_walk::in_form() {
        return Ok(());
    }
    if let Some((name, _, line)) = parameters
        .each()
        .into_iter()
        .find(|(name, _, _)| !used.contains(*name))
    {
        let sort = parameters.sort_of(name).unwrap_or(Sort::Type);
        return Err(Located::new(
            ValidationError::ParameterUnused {
                element: format!("<sce:{}-param name=\"{name}\">", sort.word()),
                name: name.to_string(),
            }
            .into(),
            doc_name,
            line,
            None,
        ));
    }
    Ok(())
}

/// Whether `attr`, on an element named `local` (an `sce:` one where
/// `sce_element`), holds a bound written alone, as a type's bracket writes one:
/// the `bound` of an `<sce:bound-arg>` (D3) and the `max-iter` of an
/// `<sce:while>` (docs/adr/0169, D2), each a number or an expression of the
/// document's bound parameters (docs/adr/0192, D1) that an instance writes as
/// its number (D4).
pub(crate) fn holds_a_bound(local: &str, sce_element: bool, attr: &roxmltree::Attribute) -> bool {
    sce_element
        && matches!(
            (local, attr.name()),
            ("bound-arg", "bound") | ("while", "max-iter")
        )
}

/// `bound`, written at `place`, where it is an expression of bound parameters
/// (docs/adr/0192, D1): refused in a document that declares no bound parameter
/// (`bound-expr/no-parameter`), whose bound is a number or `name=N`, and
/// where it names no parameter (`bound-expr/constant`), since it is then a
/// number and is written as one. A parameter alone is no expression, and the
/// parameters an expression names are each met as a bound parameter's use.
fn hold_expression(
    bound: &Bound,
    parameters: &Parameters,
    place: &str,
) -> Result<(), Box<ValidationError>> {
    let Some(expr) = &bound.expr else {
        return Ok(());
    };
    if expr.lone_parameter().is_some() {
        return Ok(());
    }
    if parameters.bounds.is_empty() {
        return Err(Box::new(ValidationError::BoundExprNoParameter {
            place: place.to_string(),
            written: expr.to_string(),
        }));
    }
    if expr.parameters().is_empty() {
        return Err(Box::new(ValidationError::BoundExprConstant {
            place: place.to_string(),
            value: expr.constant(),
        }));
    }
    Ok(())
}

/// The names `attr`, on an element named `local` (an `sce:` one where
/// `sce_element`), calls or hands on as an algorithm: the target of a
/// `<sce:call>`, the `ref` of an `<sce:algorithm-arg>`, or a name an
/// expression calls. Where such a name is an algorithm parameter, it is a use
/// of the parameter (D1) and a call of it (D7).
pub(crate) fn algorithms_called(
    local: &str,
    sce_element: bool,
    attr: &roxmltree::Attribute,
) -> Vec<String> {
    let value = attr.value();
    let mut callees: Vec<String> = Vec::new();
    if sce_element
        && ((local == "call" && attr.name() == "target")
            || (local == "algorithm-arg" && attr.name() == "ref"))
    {
        callees.push(value.trim().to_string());
    } else if let Ok((whole, others)) = crate::forge::expr::called_names(value) {
        callees.extend(whole);
        callees.extend(others);
    }
    callees
}

/// Each parameter of `parameters` has exactly one argument in `arguments`,
/// of its sort, and each argument names a parameter (D3). `site` says where
/// the arguments are written, `document` names the generic.
pub fn hold_arguments(
    parameters: &Parameters,
    arguments: &Arguments,
    site: &str,
    document: &str,
) -> Result<(), ImportError> {
    for (name, sort) in arguments.each() {
        let reason = match parameters.sort_of(name) {
            Some(declared) if declared == sort => continue,
            Some(declared) => format!(
                "gives the {} parameter `{name}` of `{document}` a {} argument",
                declared.word(),
                sort.word()
            ),
            None if parameters.is_empty() => {
                format!("is given to `{document}`, which declares no parameter")
            }
            None => format!(
                "names no parameter of `{document}`, whose parameters are {}",
                parameters
                    .each()
                    .iter()
                    .map(|(name, _, _)| format!("`{name}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        return Err(ImportError::ArgumentUnknown {
            site: site.to_string(),
            argument: format!("the {} argument `{name}`", sort.word()),
            reason,
        });
    }
    let given: BTreeSet<&str> = arguments.each().into_iter().map(|(name, _)| name).collect();
    if let Some((name, sort, _)) = parameters
        .each()
        .into_iter()
        .find(|(name, _, _)| !given.contains(name))
    {
        return Err(ImportError::ArgumentMissing {
            site: site.to_string(),
            sort: sort.word().to_string(),
            parameter: name.to_string(),
            document: document.to_string(),
        });
    }
    Ok(())
}

/// The document an import reads, `parsed`, held to the arguments the import
/// passes it (D3): every parameter has its argument and every argument its
/// parameter. A written document that is passed no argument is read as it
/// always was, and a generic given every argument is read as its instance
/// ([`crate::forge::instance::read`]).
pub fn hold_import(
    parsed: &ParsedForge,
    src: &str,
    arguments: &Arguments,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    if parsed.parameters.is_empty() && arguments.is_empty() {
        return Ok(());
    }
    let document = parsed.document.name().to_string();
    let site = format!("<sce:import src=\"{src}\">");
    hold_arguments(&parsed.parameters, arguments, &site, &document)
        .map_err(|refused| Located::new(refused.into(), doc_name, None, None))
}

thread_local! {
    static ROOT: RefCell<Arguments> = RefCell::new(Arguments::default());
}

/// The arguments `sce-codegen`'s `--type-arg`, `--bound-arg` and
/// `--algorithm-arg` give the root document, for a thread's run, until the
/// guard is dropped (D6): the one document generated, never a set, which
/// refuses them (`type-param/argument-flag-in-a-set`).
pub struct Scope {
    before: Option<Arguments>,
}

impl Drop for Scope {
    fn drop(&mut self) {
        if let Some(before) = self.before.take() {
            ROOT.with(|root| *root.borrow_mut() = before);
        }
    }
}

/// Run under `arguments` as the root document's, until the guard is dropped.
pub fn scope(arguments: &Arguments) -> Scope {
    let before = ROOT.with(|root| root.replace(arguments.clone()));
    Scope {
        before: Some(before),
    }
}

/// The arguments the command line gives the root document, read as an input of
/// the generation (docs/adr/0189, D1): the read is recorded in the recordings
/// open on the thread ([`crate::query::Read::RootArguments`]), so a fact
/// computed from them is given again only while they are the same. The one way
/// the root's arguments are read.
pub fn root_arguments() -> Arguments {
    let arguments = ROOT.with(|root| root.borrow().clone());
    crate::query::record_with(|| crate::query::Read::RootArguments {
        arguments: arguments_text(&arguments),
    });
    arguments
}

/// The root document's arguments as [`root_arguments`] records them, read
/// without recording anything: how a kept fact's read of them is verified.
pub(crate) fn root_arguments_text() -> String {
    ROOT.with(|root| arguments_text(&root.borrow()))
}

/// `arguments` written out field by field, each argument's line and a bound's
/// limit name included, so two texts are equal exactly when the arguments are.
pub fn arguments_text(arguments: &Arguments) -> String {
    format!("{arguments:?}")
}

/// The root document a command generates, `parsed`, read from `text` and
/// labelled `doc_name` in `base_dir`, held to the arguments the command line
/// gives it (D6), read as an import's are. A written document given none is
/// generated as it always was (`None`). A generic with a parameter given no
/// argument generates nothing of its own (`type-param/uninstantiated`, on the
/// declaration of that parameter). A generic given every argument is
/// generated as the instance they make ([`crate::forge::instance::read`]),
/// on every lane.
pub fn hold_root(
    parsed: &ParsedForge,
    text: &str,
    doc_name: &str,
    base_dir: &Path,
) -> Result<Option<Instance>, Located<ForgeError>> {
    let arguments = root_arguments();
    if parsed.parameters.is_empty() && arguments.is_empty() {
        return Ok(None);
    }
    let document = parsed.document.name().to_string();
    hold_arguments(
        &parsed.parameters,
        &arguments,
        "the command line (--type-arg, --bound-arg, --algorithm-arg)",
        &document,
    )
    .map_err(|refused| match refused {
        // A parameter the command line gives no argument is declared in this
        // document, so the refusal is placed on its declaration, the line that
        // writes its name (the record's `actual`, SCE_ERROR_CONTRACT.md §2.2).
        ImportError::ArgumentMissing {
            sort, parameter, ..
        } => {
            let line = parsed
                .parameters
                .each()
                .into_iter()
                .find(|(name, _, _)| *name == parameter.as_str())
                .and_then(|(_, _, line)| line);
            Located::<ForgeError>::new(
                CliError::Uninstantiated {
                    document: document.clone(),
                    sort,
                    parameter,
                }
                .into(),
                doc_name,
                line,
                None,
            )
        }
        // An argument the line gives is written on no line of the document.
        refused => Located::<ForgeError>::new(refused.into(), doc_name, None, None),
    })?;
    crate::forge::instance::read(
        GenericDocument {
            path: Path::new(doc_name),
            text,
            parsed,
        },
        InstanceImport {
            src: doc_name,
            arguments: &arguments,
            base_dir,
        },
    )
    .map(Some)
}

/// A document about to be generated, `parsed`, refused where it is a generic
/// (D6): a route that generates a document as it was written holds no
/// arguments for it, and a generic generates nothing of its own. A generic
/// the command line or a set names an instance of reaches a generator as
/// that instance ([`hold_root`]), which declares no parameter.
pub fn hold_written(parsed: &ParsedForge, doc_name: &str) -> Result<(), Located<ForgeError>> {
    let parameters = parsed.parameters.each();
    let Some((parameter, sort, line)) = parameters.first() else {
        return Ok(());
    };
    Err(Located::new(
        CliError::Uninstantiated {
            document: parsed.document.name().to_string(),
            sort: sort.word().to_string(),
            parameter: parameter.to_string(),
        }
        .into(),
        doc_name,
        *line,
        None,
    ))
}

/// `arguments`, written in a document whose directory is `base_dir`, with
/// each document they name, at any depth, named by its identity
/// ([`crate::forge::stdlib::identity`]) and no site: arguments that read as
/// the same wherever they are read from. A set generates the instance an
/// import names under them as the root document's (D6), as the command line
/// generates a generic root's.
pub fn read_anywhere(arguments: &Arguments, base_dir: &Path) -> Arguments {
    let mut read = arguments.clone();
    read.site = None;
    for document in &mut read.documents {
        document.src =
            crate::forge::stdlib::identity(&crate::forge::stdlib::resolve(base_dir, &document.src));
        document.arguments = read_anywhere(&document.arguments, base_dir);
    }
    read
}

/// The arguments the command line writes, each `NAME=VALUE` read as the
/// import's element of its sort reads its attribute (D6), or the sentence of
/// the first that is not one.
pub fn arguments_from_flags(
    types: &[String],
    bounds: &[String],
    algorithms: &[String],
) -> Result<Arguments, String> {
    fn split<'t>(flag: &str, text: &'t str) -> Result<(&'t str, &'t str), String> {
        match text.split_once('=') {
            Some((name, value)) if is_parameter_name(name.trim()) => Ok((name.trim(), value)),
            _ => Err(format!(
                "{flag} {text}: expected NAME=VALUE, NAME a parameter's name (docs/adr/0166, D6)"
            )),
        }
    }
    let mut arguments = Arguments::default();
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut claim = |flag: &str, name: &str| {
        if names.insert(name.to_string()) {
            Ok(())
        } else {
            Err(format!("{flag} {name}: the parameter is given twice"))
        }
    };
    for text in types {
        let (name, value) = split("--type-arg", text)?;
        claim("--type-arg", name)?;
        let ty = WrittenType::read(value)
            .map_err(|refusal| format!("--type-arg {text}: {}", refusal.rule()))?;
        arguments.types.push(TypeArgument {
            name: name.to_string(),
            ty,
            line: None,
        });
    }
    for text in bounds {
        // A bound's own spelling holds `=` (`name=N`): the parameter's name is
        // what comes before the first.
        let (name, value) = split("--bound-arg", text)?;
        claim("--bound-arg", name)?;
        let bound = Bound::read(value)
            .map_err(|refusal| format!("--bound-arg {text}: {}", refusal.rule()))?;
        // The command line declares no bound parameter, so a bound it gives is a
        // number or `name=N` (docs/adr/0192, D1).
        if bound.expr.is_some() {
            return Err(format!(
                "--bound-arg {text}: the command line declares no bound parameter, so its bound \
                 is a number or name=N (docs/adr/0166, D6; docs/adr/0192, D1)"
            ));
        }
        arguments.bounds.push(BoundArgument {
            name: name.to_string(),
            bound,
            line: None,
        });
    }
    for text in algorithms {
        let (name, value) = split("--algorithm-arg", text)?;
        claim("--algorithm-arg", name)?;
        arguments.algorithms.push(AlgorithmArgument {
            name: name.to_string(),
            alias: value.to_string(),
            line: None,
        });
        // The document the flag names, by its identity: an argument the
        // command line writes is read from the working directory, wherever
        // the generic is.
        arguments.documents.push(ArgumentDocument {
            alias: value.to_string(),
            kind: ForgeKind::Algorithm,
            src: crate::forge::stdlib::identity(Path::new(value)),
            member: None,
            arguments: Arguments::default(),
        });
    }
    Ok(arguments)
}
