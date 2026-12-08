// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The static statements of a generic as an instance writes them
//! (docs/adr/0209, D6): each walk and each build replaced, on its row, by the
//! statements the record its parameter is given makes.
//!
//! For each field of the record, in the order its schema declares them, the
//! body is written once: each shape as the statements of the arm the field's
//! type has (D3), under what the arm's variables stand for; the walk's item as
//! the read of the field; each local and each loop's item and key the copy
//! declares under a prefix of the copy's own, which the generic's text does
//! not hold; and a build's give as a local of the field's type, the record
//! built from those locals after the last field (D4). A field whose type has
//! the pattern of no arm is `type-param/field-shape-unmatched`.
//!
//! An arm's imports are the instance's, each written once however many copies
//! name it: two copies that import one document at the same arguments share
//! the import, since a unit names each unit it imports once. The alias is the
//! instance's own, under the same prefix.
//!
//! The rules that make the instances end are held here, of every arm of the
//! generic, whichever arms the record takes (D8): an arm's import of the
//! document that holds it passes names alone, and no other import of an arm
//! reaches that document again.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{canonical_bound, At, GenericDocument, NotWritten, PastRange, Recursions, Walked};
use crate::forge::check_once::{self, BodyTyping};
use crate::forge::error::{ForgeError, Located, ValidationError};
use crate::forge::expr::{tokenize_spanned, LexMode, Token};
use crate::forge::field_walk::{self, is_sce, ReadArm};
use crate::forge::import_source::{label_of, ImportSource};
use crate::forge::model::{ForgeImport, ForgeKind, SCE_NAMESPACE};
use crate::forge::stdlib;
use crate::forge::type_param::{
    is_arm, is_declaration, line_of, type_aliases, Arguments, TypeClass,
};
use crate::forge::value_type::{TypeOf, WrittenType};
use crate::parser::escape_xml_attribute;

/// The attributes of a statement that hold names of the body: an expression,
/// a place, a source or a list of arguments. A copy writes each name it
/// declares, the walk's item and each alias of its arm as the copy's own.
const NAMING: &[&str] = &[
    "expr", "init", "cond", "key", "target", "in", "args", "outcome",
];

/// One import the copies of the arms hold, written once: the element up to
/// its alias, the alias, and the element after it.
struct Shared {
    head: String,
    tail: String,
    alias: String,
}

/// The arm a field's type has, of one shape: the element that writes it, what
/// the instance writes each parameter and each of the arm's variables as, and
/// where the arm's form stands among the generic's.
struct ArmCopy<'a, 'input> {
    arm: roxmltree::Node<'a, 'input>,
    at: At,
    form: Option<usize>,
}

/// One field's copy of the body of a walk or a build: its shapes, each with
/// the arm the field's type has, the name each name of the body is written
/// as, and, in a build, the local the field is given as and its type.
struct FieldCopy<'c, 'a, 'input> {
    shapes: &'c [roxmltree::Node<'a, 'input>],
    arms: &'c [ArmCopy<'a, 'input>],
    names: &'c BTreeMap<String, String>,
    given: &'c str,
    ty: &'c str,
}

/// The expansion of the static statements of one generic at one instance's
/// arguments.
pub(super) struct Expansion<'e> {
    at: &'e At,
    generic: GenericDocument<'e>,
    /// The prefix the generic's root gives the SCE namespace, its `:`
    /// included.
    ns: &'e str,
    /// The typing of each form of the generic, the skeleton first, where a
    /// comparison of a key's values is written field by field.
    typings: &'e [Option<BodyTyping<'e>>],
    label: &'e str,
    dir: &'e Path,
    /// The prefix of every name the expansion adds: `walk0_`, or the first
    /// `walkN_` the generic's text does not hold.
    prefix: String,
    /// The name a build's give is written as in each copy, under the copy's
    /// prefix.
    given: String,
    shared: Vec<Shared>,
    recursions: Recursions,
}

/// `refused` as the reason an instance's text is not written.
fn refused(refused: Located<ForgeError>) -> NotWritten {
    NotWritten::Refused(Box::new(refused))
}

/// The identity of the document `src` names, read from `dir`.
fn identity_at(dir: &Path, src: &str) -> String {
    stdlib::identity(&stdlib::resolve(dir, src))
}

/// Whether `arguments` name a parameter of the document that writes them, at
/// any depth of the arguments the documents they name are passed in turn.
fn open(arguments: &Arguments) -> bool {
    arguments.types.iter().any(|argument| {
        !argument.ty.type_params().is_empty() || !argument.ty.bound_params().is_empty()
    }) || arguments
        .bounds
        .iter()
        .any(|argument| argument.bound.expr.is_some())
        || arguments
            .documents
            .iter()
            .any(|document| open(&document.arguments))
}

/// Whether the document `src` names, read from `dir`, is the document of
/// identity `target` or reaches it through the imports of documents and of
/// arms, each document read as it is written. `way` is then the names of
/// the documents on the way, the one `src` names first; `seen` holds every
/// document already walked.
fn reaches(
    dir: &Path,
    src: &str,
    target: &str,
    seen: &mut BTreeSet<String>,
    way: &mut Vec<String>,
) -> bool {
    let identity = identity_at(dir, src);
    if identity == target {
        return true;
    }
    if !seen.insert(identity) {
        return false;
    }
    // A document that cannot be read or is refused is the instance's own
    // read's to report, where it imports it.
    let Ok(source) = ImportSource::read_src(dir, src) else {
        return false;
    };
    let Ok(Some(parsed)) =
        crate::forge::parser::parse_forge_with_imports(&source.content, source.label())
    else {
        return false;
    };
    let below = source.path.parent().unwrap_or(dir);
    way.push(parsed.document.name().to_string());
    let reached = parsed
        .imports
        .iter()
        .chain(
            parsed
                .parameters
                .forms
                .iter()
                .flat_map(|form| form.imports.iter()),
        )
        .any(|import| reaches(below, &import.src, target, seen, way));
    if !reached {
        way.pop();
    }
    reached
}

/// Each name `within` declares for a value of its body: a local, and a
/// loop's item and key. Outside every arm where `outside_arms`, which is
/// what a walk's body declares beside its shapes.
fn declared(within: &roxmltree::Node, outside_arms: bool) -> Vec<String> {
    let mut names = Vec::new();
    for node in within.descendants().skip(1) {
        if !node.is_element() || node.tag_name().namespace() != Some(SCE_NAMESPACE) {
            continue;
        }
        let in_an_arm = node
            .ancestors()
            .take_while(|ancestor| ancestor != within)
            .any(|ancestor| is_arm(&ancestor));
        if outside_arms && in_an_arm {
            continue;
        }
        let attrs: &[&str] = match node.tag_name().name() {
            "var" => &["name"],
            "foreach" => &["item", "key"],
            _ => &[],
        };
        for attr in attrs {
            if let Some(name) = node.attribute(*attr) {
                names.push(name.trim().to_string());
            }
        }
    }
    names
}

/// Whether `attr` of the statement `local` declares a name of the body.
fn declares(local: &str, attr: &str) -> bool {
    matches!((local, attr), ("var", "name") | ("foreach", "item" | "key"))
}

/// `text`, an attribute that holds names of the body, with each name of
/// `names` written as `names` gives it: each identifier no `.` comes
/// before. As written where it is no expression of the language, which the
/// instance's own read refuses.
fn renamed(text: &str, names: &BTreeMap<String, String>) -> String {
    let Ok((tokens, spans)) = tokenize_spanned(text, LexMode::Forge) else {
        return text.to_string();
    };
    let mut out = String::new();
    let mut at = 0usize;
    let mut after_dot = false;
    for (token, span) in tokens.iter().zip(&spans) {
        if let Token::Ident(name) = token {
            if let Some(written) = names.get(name).filter(|_| !after_dot) {
                out.push_str(&text[at..span.start]);
                out.push_str(written);
                at = span.end;
            }
        }
        after_dot = *token == Token::Dot;
    }
    out.push_str(&text[at..]);
    out
}

impl<'e> Expansion<'e> {
    /// The expansion of `generic`, whose root is `root`, at what `at` writes
    /// each parameter as. Refused where an arm's import breaks a rule that
    /// makes the instances end (D8).
    pub(super) fn new(
        at: &'e At,
        generic: GenericDocument<'e>,
        root: &roxmltree::Node,
        ns: &'e str,
        typings: &'e [Option<BodyTyping<'e>>],
    ) -> Result<Self, NotWritten> {
        let mut number = 0usize;
        let prefix = loop {
            let prefix = format!("walk{number}_");
            if !generic.text.contains(&prefix) {
                break prefix;
            }
            number += 1;
        };
        let expansion = Self {
            at,
            generic,
            ns,
            typings,
            label: label_of(generic.path).diagnostic_label,
            dir: generic.path.parent().unwrap_or_else(|| Path::new(".")),
            prefix,
            given: field_walk::fresh_name(generic.text),
            shared: Vec::new(),
            recursions: Vec::new(),
        };
        for shape in root.descendants().filter(|node| is_sce(node, "shape")) {
            for (_, arm) in expansion.arms(&shape)? {
                for import in &arm.imports {
                    expansion.ends(import)?;
                }
            }
        }
        Ok(expansion)
    }

    /// The imports the copies hold, on no row of their own, and of them the
    /// ones that import the generic itself.
    pub(super) fn imports(self) -> (String, Recursions) {
        let written = self
            .shared
            .iter()
            .map(|shared| format!("{}{}{}", shared.head, shared.alias, shared.tail))
            .collect();
        (written, self.recursions)
    }

    /// The arms of `shape`, as the generic's reader read them.
    fn arms<'a, 'input>(
        &self,
        shape: &roxmltree::Node<'a, 'input>,
    ) -> Result<Vec<ReadArm<'a, 'input>>, NotWritten> {
        field_walk::read_arms(shape, self.label).map_err(refused)
    }

    /// Whether `import`, an arm's, names the generic itself.
    fn own(&self, import: &ForgeImport) -> bool {
        identity_at(self.dir, &import.src) == stdlib::identity(self.generic.path)
    }

    /// `import`, an arm's, held to the rules that make the instances end
    /// (D8). An import of the generic itself passes each type parameter one
    /// parameter or one variable of the arm alone, or a type that names
    /// neither, and each bound parameter one alone or a number: the arguments
    /// of every instance reached are then parts of the first one's or what
    /// the generic writes, and they are finitely many. Any other import
    /// names a document that does not reach the generic again.
    fn ends(&self, import: &ForgeImport) -> Result<(), NotWritten> {
        if !self.own(import) {
            let target = stdlib::identity(self.generic.path);
            let mut seen = BTreeSet::new();
            let mut way = Vec::new();
            if !reaches(self.dir, &import.src, &target, &mut seen, &mut way) {
                return Ok(());
            }
            let name = self.generic.parsed.document.name().to_string();
            let mut cycle = vec![name.clone()];
            cycle.extend(way);
            cycle.push(name);
            return Err(refused(Located::<ForgeError>::new(
                ValidationError::CrossKindCircularDependency { cycle }.into(),
                self.label,
                import.line,
                None,
            )));
        }
        let wraps = import.arguments.types.iter().find_map(|argument| {
            let alone = matches!(argument.ty, TypeOf::Param { .. });
            let names_none = argument.ty.type_params().is_empty()
                && argument.ty.bound_params().is_empty()
                && !type_aliases(&argument.ty).iter().any(|alias| {
                    import
                        .arguments
                        .documents
                        .iter()
                        .any(|document| document.alias == *alias && open(&document.arguments))
                });
            (!alone && !names_none).then(|| {
                format!(
                    "the type parameter `{}` is given `{}`",
                    argument.name, argument.ty
                )
            })
        });
        let computes = import.arguments.bounds.iter().find_map(|argument| {
            let expr = argument.bound.expr.as_ref()?;
            expr.lone_parameter()
                .is_none()
                .then(|| format!("the bound parameter `{}` is given `{expr}`", argument.name))
        });
        match wraps.or(computes) {
            Some(given) => Err(refused(Located::<ForgeError>::new(
                ValidationError::AttributeRuleViolated {
                    element: "<sce:import>".into(),
                    attr: "as".into(),
                    value: import.alias.clone(),
                    rule: format!(
                        "an import of the document that holds the arm that passes each type \
                         parameter one parameter or one variable of the arm alone \
                         (`type=\"$E\"`), or a type that names neither, and each bound \
                         parameter one alone or a number: {given}, and the instances such \
                         an import makes need not end (docs/adr/0209, D8)"
                    ),
                }
                .into(),
                self.label,
                import.line,
                None,
            ))),
            None => Ok(()),
        }
    }

    /// The expansion of `holder`, the walk or the build that stands
    /// `number`th in the generic: its body once for each field of the record
    /// its parameter is given, and, after the last field of a build, the
    /// record built from what each field was given.
    pub(super) fn holder(
        &mut self,
        number: usize,
        holder: &roxmltree::Node,
    ) -> Result<String, NotWritten> {
        let at = self.at;
        // A walk or a build reads a parameter given a record, which the read
        // of the records held before any text was written.
        let Some(parameter) = field_walk::record_of(holder) else {
            return Ok(String::new());
        };
        let Some(walked) = at.walked.get(&parameter) else {
            return Ok(String::new());
        };
        let build = is_sce(holder, "build");
        let shapes: Vec<roxmltree::Node> = holder
            .descendants()
            .filter(|node| is_sce(node, "shape"))
            .collect();
        let mut read = Vec::with_capacity(shapes.len());
        for shape in &shapes {
            read.push(self.arms(shape)?);
        }
        let outer = declared(holder, true);
        let item = holder
            .attribute("item")
            .filter(|_| !build)
            .map(|item| item.trim().to_string());
        let of = holder.attribute("of").unwrap_or_default().trim();
        let mut out = String::new();
        let mut gives: Vec<(&str, String)> = Vec::new();
        for (position, (field, ty)) in walked.fields.iter().enumerate() {
            let prefix = format!("{}{number}_{position}_", self.prefix);
            let mut names: BTreeMap<String, String> = outer
                .iter()
                .map(|name| (name.clone(), format!("{prefix}{name}")))
                .collect();
            if let Some(item) = &item {
                names.insert(item.clone(), format!("{of}.{field}"));
            }
            let mut arms = Vec::with_capacity(shapes.len());
            for (shape, read) in shapes.iter().zip(&read) {
                let copy = self.chosen(walked, shape, read, field, ty)?;
                for name in declared(&copy.arm, false) {
                    let written = format!("{prefix}{name}");
                    names.insert(name, written);
                }
                for (alias, shared) in &copy.at.aliases {
                    names.insert(alias.clone(), shared.clone());
                }
                arms.push(copy);
            }
            let given = format!("{prefix}{}", self.given);
            let written = walked.named(ty).to_string();
            let copy = FieldCopy {
                shapes: &shapes,
                arms: &arms,
                names: &names,
                given: &given,
                ty: &written,
            };
            for child in holder.children() {
                self.statement(&child, at, Some(0), &copy, &mut out)?;
            }
            gives.push((field.as_str(), given));
        }
        if build {
            let name = holder.attribute("name").unwrap_or_default().trim();
            let record = at
                .types
                .get(&parameter)
                .map(ToString::to_string)
                .unwrap_or_default();
            out.push_str(&format!(
                "<{}var name=\"{}\" type=\"{}\">",
                self.ns,
                escape_xml_attribute(name),
                escape_xml_attribute(&record)
            ));
            for (field, given) in gives {
                out.push_str(&format!(
                    "<{}set name=\"{}\" expr=\"{given}\"/>",
                    self.ns,
                    escape_xml_attribute(field)
                ));
            }
            out.push_str(&format!("</{}var>", self.ns));
        }
        Ok(out)
    }

    /// The arm of `shape`, one of `arms`, that `ty`, the type of `field` of
    /// the record `walked`, has the pattern of (D3), with what the instance
    /// writes in a copy of it: each parameter as its argument, each variable
    /// of the arm as what it stands for in `ty`, and each alias of the arm's
    /// imports as the instance's own. Refused where `ty` has the pattern of
    /// no arm (`type-param/field-shape-unmatched`).
    fn chosen<'a, 'input>(
        &mut self,
        walked: &Walked,
        shape: &roxmltree::Node<'a, 'input>,
        arms: &[ReadArm<'a, 'input>],
        field: &str,
        ty: &WrittenType,
    ) -> Result<ArmCopy<'a, 'input>, NotWritten> {
        let holds = |held: &WrittenType, class: TypeClass| {
            check_once::holds_class(held, class, &walked.scope)
        };
        let Some((arm, model, bindings)) = arms.iter().find_map(|(arm, model)| {
            field_walk::has_pattern(model, ty, &holds).map(|bindings| (arm, model, bindings))
        }) else {
            return Err(refused(Located::<ForgeError>::new(
                ValidationError::FieldShapeUnmatched {
                    generic: self.generic.parsed.document.name().to_string(),
                    record: walked.name.clone(),
                    field: field.to_string(),
                    ty: ty.to_string(),
                    arms: arms
                        .iter()
                        .map(|(arm, _)| {
                            format!("`{}`", arm.attribute("type").unwrap_or_default().trim())
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                }
                .into(),
                self.label,
                line_of(shape),
                None,
            )));
        };
        let mut at = At {
            types: self.at.types.clone(),
            bounds: self.at.bounds.clone(),
            fields: self.at.fields.clone(),
            imports: String::new(),
            added: Vec::new(),
            walked: BTreeMap::new(),
            aliases: BTreeMap::new(),
        };
        for (variable, stands_for) in &bindings.types {
            let written = walked.named(stands_for);
            if let TypeOf::Record { alias } = &written {
                if let Some(record) = walked.records.get(alias) {
                    at.fields.insert(variable.clone(), record.clone());
                }
            }
            at.types.insert(variable.clone(), written);
        }
        at.bounds.extend(
            bindings
                .bounds
                .iter()
                .map(|(variable, number)| (variable.clone(), *number)),
        );
        self.share(&mut at, &model.imports)?;
        Ok(ArmCopy {
            arm: *arm,
            form: field_walk::form_of(&shape.document().root_element(), arm),
            at,
        })
    }

    /// The alias the instance imports each of `imports`, an arm's, under in a
    /// copy that writes its variables as `at` says, put in `at`. An import
    /// another copy already made of the same document at the same arguments
    /// is that one; any other is the instance's next. An import whose
    /// arguments name another of the arm's is written after it.
    fn share(&mut self, at: &mut At, imports: &[ForgeImport]) -> Result<(), NotWritten> {
        let mut pending: Vec<&ForgeImport> = imports.iter().collect();
        while !pending.is_empty() {
            let before = pending.len();
            let mut later = Vec::new();
            for import in pending {
                let waits = import.arguments.aliases().iter().any(|alias| {
                    !at.aliases.contains_key(*alias)
                        && imports.iter().any(|other| other.alias == *alias)
                });
                if waits {
                    later.push(import);
                    continue;
                }
                let (head, tail) = self.written(at, import)?;
                let alias = match self
                    .shared
                    .iter()
                    .find(|shared| shared.head == head && shared.tail == tail)
                {
                    Some(shared) => shared.alias.clone(),
                    None => {
                        let alias = format!("{}i{}", self.prefix, self.shared.len());
                        if self.own(import) {
                            self.recursions.push((alias.clone(), import.line));
                        }
                        self.shared.push(Shared {
                            head,
                            tail,
                            alias: alias.clone(),
                        });
                        alias
                    }
                };
                at.aliases.insert(import.alias.clone(), alias);
            }
            // Imports that name each other in a cycle have no order, and the
            // arm's reader refused them (`type-param/argument-cycle`).
            if later.len() == before {
                break;
            }
            pending = later;
        }
        Ok(())
    }

    /// `import`, an arm's, as the instance writes it in a copy that writes
    /// its variables as `at` says: the element up to its alias, and after
    /// it. Its source is the document's identity and its arguments are in the
    /// order of their parameters' names, so two copies that import one
    /// document at the same arguments write the same text.
    fn written(&self, at: &At, import: &ForgeImport) -> Result<(String, String), NotWritten> {
        let ns = self.ns;
        let placed = |past: PastRange, element: &str, written: String, line: Option<u32>| {
            NotWritten::PastRange(PastRange {
                place: format!("<sce:{element}> {written}"),
                line: line.or(import.line),
                ..past
            })
        };
        let mut types: Vec<_> = import.arguments.types.iter().collect();
        types.sort_by(|a, b| a.name.cmp(&b.name));
        let mut bounds: Vec<_> = import.arguments.bounds.iter().collect();
        bounds.sort_by(|a, b| a.name.cmp(&b.name));
        let mut algorithms: Vec<_> = import.arguments.algorithms.iter().collect();
        algorithms.sort_by(|a, b| a.name.cmp(&b.name));
        let mut children = String::new();
        for argument in types {
            let ty = at.substituted(&argument.ty).map_err(|refused| {
                placed(
                    refused,
                    "type-arg",
                    format!("type=\"{}\"", argument.ty),
                    argument.line,
                )
            })?;
            children.push_str(&format!(
                "<{ns}type-arg name=\"{}\" type=\"{}\"/>",
                argument.name,
                escape_xml_attribute(&ty.to_string())
            ));
        }
        for argument in bounds {
            let bracket = argument.bound.to_string();
            let spelled = bracket.trim_start_matches('[').trim_end_matches(']');
            let bound = at.bound_at(&argument.bound).map_err(|refused| {
                placed(
                    refused,
                    "bound-arg",
                    format!("bound=\"{spelled}\""),
                    argument.line,
                )
            })?;
            // The number the bound is in this build, as an argument's
            // document is given it, so two copies that pass one number by two
            // spellings write one import.
            let written = if bound.expr.is_none() {
                canonical_bound(&bound).max.to_string()
            } else {
                spelled.to_string()
            };
            children.push_str(&format!(
                "<{ns}bound-arg name=\"{}\" bound=\"{}\"/>",
                argument.name,
                escape_xml_attribute(&written)
            ));
        }
        for argument in algorithms {
            let alias = argument.alias.trim();
            children.push_str(&format!(
                "<{ns}algorithm-arg name=\"{}\" ref=\"{}\"/>",
                argument.name,
                at.aliases.get(alias).map_or(alias, String::as_str)
            ));
        }
        let member = import
            .member
            .as_ref()
            .map(|member| format!(" member=\"{}\"", escape_xml_attribute(member)))
            .unwrap_or_default();
        let head = format!(
            "<{ns}import kind=\"{}\" src=\"{}\" as=\"",
            import.kind.as_attr(),
            escape_xml_attribute(&identity_at(self.dir, &import.src))
        );
        let tail = if children.is_empty() {
            format!("\"{member}/>")
        } else {
            format!("\"{member}>{children}</{ns}import>")
        };
        Ok((head, tail))
    }

    /// `node`, a child of a walk, a build, an arm or a statement of one, as
    /// `copy` writes it, added to `out`: a shape as the statements of the arm
    /// the field's type has, a give as the local the field is given as, and
    /// any other statement with each attribute written under `at`, as the
    /// instance writes an attribute outside a static statement, and then in
    /// the copy's names. `form` is where the form the statement was judged
    /// in stands among the generic's.
    fn statement(
        &self,
        node: &roxmltree::Node,
        at: &At,
        form: Option<usize>,
        copy: &FieldCopy<'_, '_, '_>,
        out: &mut String,
    ) -> Result<(), NotWritten> {
        if !node.is_element() || node.tag_name().namespace() != Some(SCE_NAMESPACE) {
            return Ok(());
        }
        if is_sce(node, "shape") {
            let Some(chosen) = copy
                .shapes
                .iter()
                .position(|shape| shape == node)
                .and_then(|position| copy.arms.get(position))
            else {
                return Ok(());
            };
            for child in chosen.arm.children() {
                if is_declaration(&child) || is_sce(&child, "import") {
                    continue;
                }
                self.statement(&child, &chosen.at, chosen.form, copy, out)?;
            }
            return Ok(());
        }
        let typing = form
            .and_then(|form| self.typings.get(form))
            .and_then(Option::as_ref);
        let kind = self.generic.parsed.document.kind();
        let local = node.tag_name().name();
        if local == "give" {
            let Some(expr) = node
                .attributes()
                .find(|attr| attr.namespace().is_none() && attr.name() == "expr")
            else {
                return Ok(());
            };
            let written = self.value(kind, node, &expr, at, typing)?;
            out.push_str(&format!(
                "<{}var name=\"{}\" type=\"{}\" init=\"{}\"/>",
                self.ns,
                copy.given,
                escape_xml_attribute(copy.ty),
                escape_xml_attribute(&renamed(&written, copy.names))
            ));
            return Ok(());
        }
        out.push('<');
        out.push_str(self.ns);
        out.push_str(local);
        for attr in node.attributes() {
            let written = self.value(kind, node, &attr, at, typing)?;
            let plain = attr.namespace().is_none();
            let written = if plain && declares(local, attr.name()) {
                copy.names
                    .get(attr.value().trim())
                    .cloned()
                    .unwrap_or(written)
            } else if plain && NAMING.contains(&attr.name()) {
                renamed(&written, copy.names)
            } else {
                written
            };
            out.push_str(&format!(
                " {}=\"{}\"",
                &self.generic.text[attr.range_qname()],
                escape_xml_attribute(&written)
            ));
        }
        let mut inner = String::new();
        for child in node.children() {
            self.statement(&child, at, form, copy, &mut inner)?;
        }
        if inner.is_empty() {
            out.push_str("/>");
        } else {
            out.push('>');
            out.push_str(&inner);
            out.push_str(&format!("</{}{local}>", self.ns));
        }
        Ok(())
    }

    /// `attr` of `node` as an instance that writes its parameters as `at`
    /// says writes it ([`At::attribute`]), in the generic's names.
    fn value(
        &self,
        kind: ForgeKind,
        node: &roxmltree::Node,
        attr: &roxmltree::Attribute,
        at: &At,
        typing: Option<&BodyTyping<'_>>,
    ) -> Result<String, NotWritten> {
        let written = at
            .attribute(kind, node, attr, typing)
            .map_err(|past| NotWritten::PastRange(past.placed(node, attr)))?;
        Ok(written.unwrap_or_else(|| attr.value().to_string()))
    }
}
