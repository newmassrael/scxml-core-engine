// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The condition of data independence of each type parameter of a generic
//! (docs/adr/0166, D7), computed once from the generic's tree.
//!
//! The classes a parameter declares do not bound what a generic does with
//! it (D2): an algorithm parameter whose signature names it may compare or
//! compute on it, and a CBOR codec imported at it reads its bytes. So the
//! condition is computed from every operation that reaches a value of the
//! parameter:
//!
//! - the generic's own, as the check once reads them
//!   ([`crate::forge::check_once`], one walk for both), and the equality by
//!   which a map or a set the generic writes tells its keys apart where the
//!   parameter is its key or its element;
//! - every call of an algorithm parameter whose signature names it, every
//!   hand-on of one to an import, which calls it, and every map or set whose
//!   type names one as its order (docs/adr/0207, D1), which a put calls;
//! - every CBOR codec imported at an argument that holds it, and, in a CBOR
//!   codec itself, every entry that holds it;
//! - through each import of another generic at an argument that holds it, the
//!   operations that reach a value of the imported generic's parameter the
//!   argument is given to, read from that generic's own tree, and so on
//!   through its imports, an import an arm of a `<sce:shape>` holds among
//!   them (docs/adr/0209, D3);
//! - a walk over the fields of a value of the parameter and a build of one
//!   by its fields (docs/adr/0209, D1), each of which reads or gives every
//!   field as the form of its type.
//!
//! A parameter every such operation only moves meets Wolper's condition
//! (Wolper 1986); one they only move and compare for equality meets its
//! extension (Jonsson and Parrow 1993; Lazic 1999; Lazic and Nowak 2000); any
//! other operation meets neither. A literal written where a value of the
//! parameter stands is a constant of the data type, which neither condition
//! admits, so it meets neither too; a place an import types, such as a field
//! of a record imported at the parameter, holds a value of the parameter
//! where the import says so. No verdict reads the condition until ADR
//! 0156 D5 states the threshold its theorem gives.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::forge::check_once::{
    holds_a_type, imported_parameter, sites, slot_of, Followed, Generic, Operation, Scope, Site,
    Slot, Value,
};
use crate::forge::error::{ForgeError, Located, SourceLocation, XmlError};
use crate::forge::import_source::ImportSource;
use crate::forge::model::{
    AlgorithmSignature, ForgeDocument, ForgeImport, ForgeKind, ParsedForge, SCE_NAMESPACE,
};
use crate::forge::type_param::{algorithms_called, line_of};
use crate::forge::value_type::WrittenType;
use crate::DocumentLabel;

/// The condition of data independence a type parameter meets
/// (docs/adr/0166, D7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    /// Every operation that reaches a value of the parameter moves it: a
    /// few values stand for all (Wolper 1986).
    Moved,
    /// Every operation that reaches a value of the parameter moves it or
    /// compares it for equality (Jonsson and Parrow 1993; Lazic 1999; Lazic
    /// and Nowak 2000).
    MovedAndCompared,
    /// Some operation does more than move a value and compare it for
    /// equality: the first that does.
    Neither(Witness),
}

/// The operation that makes a parameter meet neither condition, where it is
/// written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Witness {
    /// The file and the line that write it: the generic's own, or, for an
    /// operation reached through an import, the imported generic's.
    pub location: SourceLocation,
    /// The operation, said as a sentence.
    pub sentence: String,
    /// Each import the operation is reached through, the generic's own first:
    /// empty for an operation the generic writes itself.
    pub through: Vec<SourceLocation>,
}

/// The condition of each type parameter the generic `parsed` declares, by
/// name (docs/adr/0166, D7); an empty map for a written document, which
/// declares none.
///
/// `content` is the text `parsed` was read from, under `label`, and its
/// imports are written relative to `base_dir`. Each generic it imports at an
/// argument that holds one of its parameters is read from its own text
/// ([`ImportSource::read`]) and parsed as every reader parses a document:
/// the condition is the generic's, so an import is read as the generic it
/// names, never as the instance its arguments make. An import that cannot be
/// read or is refused is refused here, where the condition would depend on
/// it.
pub fn conditions(
    parsed: &ParsedForge,
    content: &str,
    label: DocumentLabel<'_>,
    base_dir: &Path,
) -> Result<BTreeMap<String, Condition>, Located<ForgeError>> {
    let mut graph = Graph::default();
    let root = graph.enter(None, parsed, content, label.diagnostic_label, base_dir)?;
    Ok(parsed
        .parameters
        .types
        .iter()
        .map(|parameter| {
            (
                parameter.name.clone(),
                graph.condition(root, &parameter.name),
            )
        })
        .collect())
}

/// Every generic one computation reads, each summarised once, and the
/// imports that hand a parameter of one to a parameter of another.
///
/// The condition of a parameter is the join, in the order moved, compared,
/// neither, of what every generic does by itself with each parameter
/// reachable from it through the imports: an operation on a value of a
/// parameter an import gives the argument `$T` (or a type that holds it)
/// reaches a value of `$T`. A reachability over the pairs of a generic and
/// a parameter, so imports that reach each other end with no fixed point to
/// iterate.
#[derive(Default)]
struct Graph {
    generics: Vec<Summary>,
    /// Each imported generic by the path it was read from.
    read: BTreeMap<PathBuf, usize>,
}

/// What one generic does with each of its type parameters by itself, and
/// the imports it hands each to.
#[derive(Default)]
struct Summary {
    /// The generic's file, as its refusals name it.
    file: String,
    own: BTreeMap<String, Own>,
    handed: BTreeMap<String, Vec<Handed>>,
}

/// What a generic's own operations do with the values of one type
/// parameter.
#[derive(Default)]
struct Own {
    /// Some operation compares a value for equality.
    compared: bool,
    /// The first operation, in the order of the document's lines, that does
    /// more than move a value and compare it, with its line.
    beyond: Option<(Option<u32>, String)>,
}

impl Own {
    /// `sentence`, an operation on `line` that does more than move and
    /// compare, kept where it is the first so far.
    fn exceeded(&mut self, line: Option<u32>, sentence: String) {
        let first = match &self.beyond {
            None => true,
            Some((kept, _)) => line < *kept,
        };
        if first {
            self.beyond = Some((line, sentence));
        }
    }
}

/// An import that hands a type parameter to a parameter of the generic it
/// names.
struct Handed {
    /// The import, where it is written.
    site: SourceLocation,
    /// The imported generic, in [`Graph::generics`].
    generic: usize,
    /// The imported generic's parameter the argument is given to.
    parameter: String,
}

impl Graph {
    /// The generic `parsed`, read from `content` (at `path` where it is an
    /// import's), summarised with every generic it imports at an argument
    /// that holds one of its parameters; its index.
    fn enter(
        &mut self,
        path: Option<PathBuf>,
        parsed: &ParsedForge,
        content: &str,
        file: &str,
        base_dir: &Path,
    ) -> Result<usize, Located<ForgeError>> {
        let index = self.generics.len();
        self.generics.push(Summary::default());
        if let Some(path) = path {
            self.read.insert(path, index);
        }
        let summary = self.summarize(parsed, content, file, base_dir)?;
        self.generics[index] = summary;
        Ok(index)
    }

    /// The generic `import`, of the document `file` whose imports are
    /// written relative to `base_dir`, names: its index, or `None` where it
    /// is a statechart, which declares no parameter.
    fn imported(
        &mut self,
        import: &ForgeImport,
        file: &str,
        base_dir: &Path,
    ) -> Result<Option<usize>, Located<ForgeError>> {
        let source = ImportSource::read(base_dir, import)
            .map_err(|refused| Located::new(ForgeError::from(refused), file, import.line, None))?;
        if let Some(index) = self.read.get(&source.path) {
            return Ok(Some(*index));
        }
        let label = source.label();
        let Some(parsed) = crate::forge::parser::parse_forge_with_imports(&source.content, label)?
        else {
            return Ok(None);
        };
        let dir = source.path.parent().unwrap_or(base_dir);
        let index = self.enter(
            Some(source.path.clone()),
            &parsed,
            &source.content,
            label.diagnostic_label,
            dir,
        )?;
        Ok(Some(index))
    }

    /// What the generic `parsed` (its text `content`, its file `file`, its
    /// imports written relative to `base_dir`) does by itself with each of
    /// its type parameters, and where it hands each on.
    fn summarize(
        &mut self,
        parsed: &ParsedForge,
        content: &str,
        file: &str,
        base_dir: &Path,
    ) -> Result<Summary, Located<ForgeError>> {
        let parameters = &parsed.parameters;
        let mut summary = Summary {
            file: file.to_string(),
            own: parameters
                .types
                .iter()
                .map(|parameter| (parameter.name.clone(), Own::default()))
                .collect(),
            handed: BTreeMap::new(),
        };
        if parameters.types.is_empty() {
            return Ok(summary);
        }
        let document = roxmltree::Document::parse(content).map_err(|refused| {
            Located::new(
                ForgeError::from(XmlError::from_roxmltree(&refused)),
                file,
                None,
                None,
            )
        })?;
        let root = document.root_element();
        let kind = parsed.document.kind();
        if kind == ForgeKind::Algorithm {
            let generic = Generic::new(parameters, file);
            let scope = Scope::of(&root, parameters);
            for reached in generic.reach(&root, &scope, Followed::Every) {
                // A value at a place an import types is one of the parameter
                // the import writes there.
                let parameter = match &reached.value {
                    Value::Param(name) => name.clone(),
                    Value::Imported(value) => {
                        match imported_parameter(&parsed.imports, base_dir, value) {
                            Some(name) => name,
                            None => continue,
                        }
                    }
                };
                let Some(own) = summary.own.get_mut(&parameter) else {
                    continue;
                };
                let written = format!(
                    "in <{}> \"{}\"",
                    reached.node.tag_name().name(),
                    reached.text.trim()
                );
                match reached.operation {
                    Operation::Equality => own.compared = true,
                    // A constant of the data type, which neither condition
                    // admits.
                    Operation::Literal => own.exceeded(
                        line_of(&reached.node),
                        format!(
                            "a literal written as a value of `${parameter}`, a constant of its \
                             type, {written}"
                        ),
                    ),
                    Operation::Arithmetic
                    | Operation::Width
                    | Operation::Extremes
                    | Operation::Ungranted => own.exceeded(
                        line_of(&reached.node),
                        format!("{} on a value of `${parameter}`, {written}", reached.what),
                    ),
                }
            }
        }
        for node in root.descendants().filter(roxmltree::Node::is_element) {
            let sce_element = node.tag_name().namespace() == Some(SCE_NAMESPACE);
            let local = node.tag_name().name();
            // docs/adr/0209, D1: a walk reads each field of the record by
            // the form of its type, and a build gives each so, which is more
            // than moving the record and comparing it.
            if sce_element && matches!(local, "fields" | "build") {
                let viewed = match local {
                    "fields" => node
                        .attribute("of")
                        .and_then(|of| viewed_by(&root, of.trim())),
                    _ => node
                        .attribute("type")
                        .and_then(|written| written.trim().strip_prefix('$')),
                };
                if let Some(name) = viewed {
                    if let Some(own) = summary.own.get_mut(name) {
                        let sentence = if local == "fields" {
                            format!(
                                "a walk over the fields of a value of `${name}`, which reads \
                                 each field by the form of its type, in <fields>"
                            )
                        } else {
                            format!(
                                "a build of a value of `${name}` by its fields, which gives \
                                 each field by the form of its type, in <build>"
                            )
                        };
                        own.exceeded(line_of(&node), sentence);
                    }
                }
            }
            let slot = slot_of(kind, &node, sce_element);
            for attr in node.attributes() {
                if let Some(slot) = slot {
                    if holds_a_type(&attr, sce_element) && attr.value().contains('$') {
                        if let Ok(ty) = WrittenType::read(attr.value()) {
                            typed(&mut summary, &node, &ty, slot);
                        }
                    }
                }
                if parameters.algorithms.is_empty() {
                    continue;
                }
                // docs/adr/0207, D1 and D4: a map or a set whose type names an
                // algorithm parameter as its order calls it with two keys
                // where an absent key is put.
                if slot.is_some() && holds_a_type(&attr, sce_element) {
                    if let Ok(ty) = WrittenType::read(attr.value()) {
                        for ordered in ty.ordered_maps() {
                            let Some(algorithm) = parameters
                                .algorithms
                                .iter()
                                .find(|p| p.name == ordered.comparison)
                            else {
                                continue;
                            };
                            for name in named_by(&algorithm.signature) {
                                let Some(own) = summary.own.get_mut(name) else {
                                    continue;
                                };
                                own.exceeded(
                                    line_of(&node),
                                    format!(
                                        "the algorithm parameter `{}`, whose signature names \
                                         `${name}`, the order of `{}` in <{local}> {}=\"{}\", \
                                         which a put of an absent key calls",
                                        ordered.comparison,
                                        ordered.map,
                                        attr.name(),
                                        attr.value().trim()
                                    ),
                                );
                            }
                        }
                    }
                }
                for callee in algorithms_called(local, sce_element, &attr) {
                    let Some(algorithm) = parameters.algorithms.iter().find(|p| p.name == callee)
                    else {
                        continue;
                    };
                    for name in named_by(&algorithm.signature) {
                        let Some(own) = summary.own.get_mut(name) else {
                            continue;
                        };
                        let sentence = if sce_element && local == "algorithm-arg" {
                            format!(
                                "the algorithm parameter `{callee}`, whose signature names \
                                 `${name}`, handed to an import, which calls it"
                            )
                        } else {
                            format!(
                                "a call of the algorithm parameter `{callee}`, whose signature \
                                 names `${name}`, in <{local}> {}=\"{}\"",
                                attr.name(),
                                attr.value().trim()
                            )
                        };
                        own.exceeded(line_of(&node), sentence);
                    }
                }
            }
        }
        for import in &parsed.imports {
            self.hand_on(&mut summary, import, file, base_dir)?;
        }
        // docs/adr/0209, D3: an arm's import hands a parameter on as one of
        // the document's own does.
        if let ForgeDocument::Algorithm(algorithm) = &parsed.document {
            for import in algorithm.arm_imports() {
                self.hand_on(&mut summary, import, file, base_dir)?;
            }
        }
        Ok(summary)
    }

    /// Each argument of `import` that holds a type parameter of `summary`'s
    /// generic: an operation of its own where the import is a CBOR codec,
    /// which reads the bytes of the value, and otherwise a hand-on to the
    /// imported generic's parameter the argument is given to.
    fn hand_on(
        &mut self,
        summary: &mut Summary,
        import: &ForgeImport,
        file: &str,
        base_dir: &Path,
    ) -> Result<(), Located<ForgeError>> {
        let holding: Vec<(&str, &WrittenType, Vec<&str>)> = import
            .arguments
            .types
            .iter()
            .filter_map(|argument| {
                let held: Vec<&str> = argument
                    .ty
                    .type_params()
                    .into_iter()
                    .filter(|name| summary.own.contains_key(*name))
                    .collect();
                (!held.is_empty()).then_some((argument.name.as_str(), &argument.ty, held))
            })
            .collect();
        if holding.is_empty() {
            return Ok(());
        }
        if import.kind == ForgeKind::Codec {
            for (_, ty, held) in &holding {
                for name in held {
                    if let Some(own) = summary.own.get_mut(*name) {
                        own.exceeded(
                            import.line,
                            format!(
                                "a CBOR codec imported at `{ty}` (<sce:import src=\"{}\">), \
                                 which reads the bytes of a value of `${name}`",
                                import.src
                            ),
                        );
                    }
                }
            }
            return Ok(());
        }
        let Some(generic) = self.imported(import, file, base_dir)? else {
            return Ok(());
        };
        for (parameter, _, held) in holding {
            for name in held {
                summary
                    .handed
                    .entry(name.to_string())
                    .or_default()
                    .push(Handed {
                        site: SourceLocation {
                            file: file.to_string(),
                            line: import.line,
                            col: None,
                        },
                        generic,
                        parameter: parameter.to_string(),
                    });
            }
        }
        Ok(())
    }

    /// The condition of the type parameter `parameter` of the generic
    /// `generic`: the join of what each generic does by itself with each
    /// parameter reachable from it, the first operation that meets neither
    /// condition met in the order the imports are written, depth first.
    fn condition<'g>(&'g self, generic: usize, parameter: &'g str) -> Condition {
        let mut seen: BTreeSet<(usize, &str)> = BTreeSet::new();
        let mut pending: Vec<(usize, &str, Vec<SourceLocation>)> =
            vec![(generic, parameter, Vec::new())];
        let mut compared = false;
        let mut first: Option<Witness> = None;
        while let Some((at, name, through)) = pending.pop() {
            if !seen.insert((at, name)) {
                continue;
            }
            let summary = &self.generics[at];
            if let Some(own) = summary.own.get(name) {
                compared |= own.compared;
                if first.is_none() {
                    if let Some((line, sentence)) = &own.beyond {
                        first = Some(Witness {
                            location: SourceLocation {
                                file: summary.file.clone(),
                                line: *line,
                                col: None,
                            },
                            sentence: sentence.clone(),
                            through: through.clone(),
                        });
                    }
                }
            }
            if let Some(handed) = summary.handed.get(name) {
                for step in handed.iter().rev() {
                    let mut further = through.clone();
                    further.push(step.site.clone());
                    pending.push((step.generic, step.parameter.as_str(), further));
                }
            }
        }
        match first {
            Some(witness) => Condition::Neither(witness),
            None if compared => Condition::MovedAndCompared,
            None => Condition::Moved,
        }
    }
}

/// What the type `ty`, written on `node` in `slot`, does with each type
/// parameter of `summary`'s generic it holds: a map's key and a set's
/// element are told apart by equality (docs/adr/0108, D1), and an entry of a
/// CBOR codec is read and written as bytes (docs/adr/0101, section 1).
fn typed(summary: &mut Summary, node: &roxmltree::Node, ty: &WrittenType, slot: Slot) {
    for (name, site) in sites(ty, slot) {
        if site == Site::Key {
            if let Some(own) = summary.own.get_mut(name) {
                own.compared = true;
            }
        }
    }
    if slot != Slot::Entry {
        return;
    }
    for name in ty.type_params() {
        if let Some(own) = summary.own.get_mut(name) {
            own.exceeded(
                line_of(node),
                format!(
                    "an entry of a CBOR codec, of `{ty}`, which reads and writes the bytes of a \
                     value of `${name}`"
                ),
            );
        }
    }
}

/// The type parameter the parameter `name` of the signature of `root` views,
/// where it is declared `$R` at its top: what a `<sce:fields of>` walks
/// (docs/adr/0209, D2).
fn viewed_by<'a>(root: &roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    let sce = |node: &roxmltree::Node, local: &str| {
        node.tag_name().namespace() == Some(SCE_NAMESPACE) && node.tag_name().name() == local
    };
    root.children()
        .filter(|node| sce(node, "signature"))
        .flat_map(|signature| signature.children())
        .find(|param| sce(param, "param") && param.attribute("name").map(str::trim) == Some(name))
        .and_then(|param| param.attribute("type"))
        .and_then(|written| written.trim().strip_prefix('$'))
}

/// The type parameters `signature` names, in a parameter or its return, at
/// any depth.
fn named_by(signature: &AlgorithmSignature) -> BTreeSet<&str> {
    signature
        .params
        .iter()
        .map(|param| &param.sce_type)
        .chain(signature.return_type.as_ref())
        .flat_map(WrittenType::type_params)
        .collect()
}
