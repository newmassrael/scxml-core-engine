// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The refinement a properties document declares (docs/adr/0156, D6): the
//! machine, with its observations and observers, refines a promise module its
//! user writes, under a map of each of the promise's constants and variables
//! (Abadi and Lamport 1991; Lamport 2002, chapter 5).
//!
//! A map is a function of the implementation's whole state, so it reads every
//! `<data>` of the machine, published or not, as the last observation holds
//! it, the states the machine is in, its observers and the event of the
//! macrostep; it never reads the observation before, which an observer
//! remembers where a map needs it. Before the first observation a map is taken
//! of the observation not yet made, and the promise's initial predicate must
//! hold there. Each map is written as an IF/ELSE chain, its first case that
//! holds giving its value.
//!
//! A map that needs to know the future reads a prophecy (Lamport and Merz
//! 2022, the simple prophecy): a boolean chosen at the start and again at each
//! observation it predicts, which must there equal the condition it predicts.
//! It ranges over the booleans, so a right guess always exists, and a step a
//! wrong guess would break is not taken; the interpreter's fairness then
//! excludes the behaviour the wrong guess stopped.
//!
//! The module instantiates the promise as `P`, states `PRefines == P!Spec`, and
//! exports a step of each action a clause names (`Clause_<A>`, D16). A mapping no
//! step changes refines every promise whose start it meets, so `RefinementStill`
//! states that none does, and a refinement that holds where that holds too is
//! vacuous.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::ecmascript::parser::parse_expression;
use crate::forge::model::{PropertyRefinement, RefinementValue};
use crate::formal::document_model::{self, Held, Tla, Ty, Typed};
use crate::formal::isolation::{uncommented, DEFINITION};
use crate::formal::static_terms;

use super::{
    Documents, Guarantee, Judged, PropertyScope, Reading, Strengthened, Unread, World, Writer,
};

/// The header of a module, and its name.
static HEADER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^-{4,}\s*MODULE\s+([A-Za-z0-9_]+)\s*-{4,}").expect("the header's pattern")
});

/// The end of a module.
static END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^={4,}").expect("the end's pattern"));

/// A declaration at the top level of a module, by its keyword.
static DECLARATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(EXTENDS|CONSTANTS?|VARIABLES?)\b").expect("the declaration's pattern")
});

/// A module instantiated, by its name.
static INSTANCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bINSTANCE\s+([A-Za-z0-9_]+)").expect("the instance's pattern"));

/// The name the module instantiates the promise as.
const INSTANCE_NAME: &str = "P";

/// The operator that states the refinement. The properties module extends the
/// machine's module, which defines `Refines` as its own refinement of Appendix D
/// (docs/adr/0156, D17), so this one is named apart from it, as the module's
/// other operators are (`PStart`, `PLiveSpec`).
pub const REFINES: &str = "PRefines";

/// The operator that states that no step changes the mapped state.
pub const REFINEMENT_STILL: &str = "RefinementStill";

/// The tuple of the mapped variables, in the promise's order.
const MAPPED: &str = "RefinementMapped";

/// The promise module a refinement names, as it was read, with the modules
/// beside it that it extends or instantiates.
#[derive(Debug, Clone)]
pub struct ReadPromise {
    /// Where the promise module was read from.
    pub path: PathBuf,
    /// Each module a run stages for the promise, by its name and its text:
    /// the promise first, then each module beside it that the promise, or
    /// one of these, extends or instantiates, in the order they were reached.
    /// A name with no file beside it is a standard module of TLC.
    pub modules: Vec<(String, String)>,
}

impl ReadPromise {
    /// The promise module's name, as its file names it.
    pub fn name(&self) -> &str {
        self.modules.first().map_or("", |(name, _)| name.as_str())
    }
}

/// The refinement of a properties module, as the judge stages and reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refinement {
    /// The `sce:req` token it states.
    pub req: String,
    /// The promise module's name.
    pub promise: String,
    /// The modules a run stages for it ([`ReadPromise::modules`]).
    pub modules: Vec<(String, String)>,
    /// The actions of the promise a clause names, each with the operator
    /// that states a step of it of the mapped state (docs/adr/0156, D16).
    pub clauses: Vec<Clause>,
}

/// One `<sce:clause action>` as the module states it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clause {
    /// The action of the promise.
    pub action: String,
    /// `Clause_<action>`, a step of the action of the mapped state.
    pub operator: String,
}

/// Read the promise module at `path`, with each module beside it that it
/// extends or instantiates, and theirs in turn.
pub(super) fn read_promise(path: &Path) -> Result<ReadPromise, Unread> {
    let dir = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_string();
    let mut modules = vec![(name, super::read_text(path)?)];
    let mut at = 0;
    while at < modules.len() {
        let facts = ModuleFacts::of(&modules[at].1);
        at += 1;
        for used in facts.extends.into_iter().chain(facts.instances) {
            if modules.iter().any(|(known, _)| *known == used) {
                continue;
            }
            let file = dir.join(format!("{used}.tla"));
            if file.is_file() {
                let text = super::read_text(&file)?;
                modules.push((used, text));
            }
        }
    }
    Ok(ReadPromise {
        path: path.to_path_buf(),
        modules,
    })
}

/// What one module declares and defines, read from its text without its
/// comments: no more than the names a refinement is judged by, and the names
/// a product of machines gives an instance of a member's module by
/// (`super::deployment`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ModuleFacts {
    /// The name its header gives it.
    module: Option<String>,
    /// The modules it extends.
    extends: Vec<String>,
    /// The modules it instantiates.
    instances: Vec<String>,
    /// Its constants, each with whether it is an operator, which takes
    /// arguments.
    pub(super) constants: Vec<(String, bool)>,
    pub(super) variables: Vec<String>,
    /// Its definitions at the top level, each with the count of its
    /// parameters. A `LOCAL` definition is none: an instance does not export it.
    definitions: Vec<(String, usize)>,
}

impl ModuleFacts {
    pub(super) fn of(text: &str) -> Self {
        let plain = uncommented(text);
        let header = HEADER.captures(&plain);
        let module = header.as_ref().map(|found| found[1].to_string());
        let start = header
            .as_ref()
            .and_then(|found| found.get(0))
            .map_or(0, |whole| whole.end());
        let body = &plain[start..];
        let body = END.find(body).map_or(body, |end| &body[..end.start()]);
        let mut facts = ModuleFacts {
            module,
            ..ModuleFacts::default()
        };
        for found in DECLARATION.captures_iter(body) {
            let after = found.get(0).map_or(body.len(), |keyword| keyword.end());
            let listed = declared_list(&body[after..]);
            match &found[1] {
                "EXTENDS" => facts
                    .extends
                    .extend(listed.into_iter().map(|(name, _)| name)),
                "CONSTANT" | "CONSTANTS" => facts.constants.extend(listed),
                _ => facts
                    .variables
                    .extend(listed.into_iter().map(|(name, _)| name)),
            }
        }
        for found in INSTANCE.captures_iter(body) {
            facts.instances.push(found[1].to_string());
        }
        for line in body.lines() {
            if let Some(found) = DEFINITION.captures(line) {
                let arity = found
                    .get(2)
                    .map_or(0, |parameters| parameters.as_str().split(',').count());
                facts.definitions.push((found[1].to_string(), arity));
            }
        }
        facts
    }

    /// The constants, variables and definitions of the promise and of each
    /// module beside it that it extends, whose names it takes as its own.
    fn of_promise(promise: &ReadPromise) -> Self {
        let mut merged = ModuleFacts::default();
        let mut pending: Vec<&str> = promise
            .modules
            .first()
            .map(|(name, _)| name.as_str())
            .into_iter()
            .collect();
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        while let Some(name) = pending.pop() {
            if !seen.insert(name) {
                continue;
            }
            let Some((_, text)) = promise.modules.iter().find(|(known, _)| known == name) else {
                continue;
            };
            let facts = ModuleFacts::of(text);
            if merged.module.is_none() {
                merged.module = facts.module.clone();
            }
            for extended in &facts.extends {
                if let Some((known, _)) =
                    promise.modules.iter().find(|(known, _)| known == extended)
                {
                    pending.push(known.as_str());
                }
            }
            merged.constants.extend(facts.constants);
            merged.variables.extend(facts.variables);
            merged.definitions.extend(facts.definitions);
        }
        merged
    }

    /// The count of parameters of the definition `name`, where there is one.
    fn arity(&self, name: &str) -> Option<usize> {
        self.definitions
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, arity)| *arity)
    }
}

/// The names a declaration lists from the start of `text`, each with whether it
/// is an operator (`F(_, _)`): identifiers separated by commas, up to the first
/// that no comma follows.
fn declared_list(text: &str) -> Vec<(String, bool)> {
    let mut listed = Vec::new();
    let mut rest = text;
    loop {
        rest = rest.trim_start();
        let length = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        if length == 0 {
            break;
        }
        let name = rest[..length].to_string();
        rest = rest[length..].trim_start();
        let operator = rest.starts_with('(');
        if operator {
            rest = rest.find(')').map_or("", |close| &rest[close + 1..]);
        }
        listed.push((name, operator));
        match rest.trim_start().strip_prefix(',') {
            Some(next) => rest = next,
            None => break,
        }
    }
    listed
}

/// The type of a map's value: a value of the model's domain, or a text a map
/// gives by `value=`, which is of the type of any text the machine holds.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Valued {
    Typed(Ty),
    Text,
}

impl Valued {
    /// The type of a value of the model's domain; none of a text.
    fn held(&self) -> Option<Ty> {
        match self {
            Valued::Typed(ty) => Some(ty.clone()),
            Valued::Text => None,
        }
    }

    fn word(&self) -> String {
        match self {
            Valued::Typed(ty) => ty.word(),
            Valued::Text => "a text".to_string(),
        }
    }
}

/// What the refinement adds to the properties module, written.
pub(super) struct Written {
    /// The variables of the prophecies, each `prophecy_<id>`.
    pub(super) variables: Vec<String>,
    /// The definitions that choose the prophecies, which every step of the
    /// interpreter takes, and a delayed send out of the session that comes
    /// due where it is observed (`Prophesy`, of whether the step observes);
    /// empty where there is none.
    pub(super) prophecies: String,
    /// The maps, the instance of the promise, the refinement and what judges
    /// it, written after every guarantee.
    pub(super) text: String,
    /// The refinement as a guarantee of the properties.
    pub(super) guarantee: Guarantee,
    pub(super) refinement: Refinement,
}

/// `source`, an expression of a map or a prophecy, over `scope`.
fn expression(scope: &mut PropertyScope<'_>, source: &str) -> Result<Typed<Tla>, String> {
    let trimmed = source.trim();
    let expr = parse_expression(trimmed).map_err(|refusal| format!("`{trimmed}`: {refusal}"))?;
    document_model::translate(&expr, scope)
}

/// `value`, a value of a map, over `scope`, with its type. A text given by
/// `value=` is a text, written as the model holds every text, its code
/// points (docs/adr/0156, D17; docs/adr/0214, the amendment of 2026-12-11):
/// `value=""` is `<<>>`, the empty text a promise holds, and never the
/// TLA+ string `""`, which TLC refuses to compare with a sequence.
fn value_of(
    scope: &mut PropertyScope<'_>,
    value: &RefinementValue,
) -> Result<(Tla, Valued), String> {
    match value {
        RefinementValue::Expr(source) => {
            expression(scope, source).map(|typed| (typed.term.written(), Valued::Typed(typed.ty)))
        }
        RefinementValue::Text(text) => {
            Ok((Tla::atom(static_terms::code_points(text)), Valued::Text))
        }
    }
}

/// A condition of a map or a prophecy, as a boolean of `scope`.
fn condition(scope: &mut PropertyScope<'_>, source: &str) -> Result<Tla, String> {
    let typed = expression(scope, source)?;
    if typed.ty == Ty::Bool {
        Ok(typed.term.written())
    } else {
        Err(format!(
            "`{}` is {}, and a condition is a boolean",
            source.trim(),
            typed.ty.word()
        ))
    }
}

/// The scope a map or a prophecy of the refinement is read in.
fn scope<'a>(
    world: &'a World<'a>,
    reading: Reading,
    prophecies: Option<&'a [String]>,
) -> PropertyScope<'a> {
    PropertyScope {
        world,
        reading,
        about_machine: Vec::new(),
        integers: false,
        prophecies,
        undeclared: Vec::new(),
        outputs_read: 0,
        member_reads: BTreeSet::new(),
    }
}

/// The refinement `declared` of `documents` as the properties module states it, or
/// `None` with each problem of its declaration in `problems` and each construct
/// with no translation in `writer`. `taken`: the names of the modules the judge writes or
/// carries, which no module of the promise may have. `counted`: whether arrivals
/// are counted up to a most above zero, so that a behaviour may end at the bound.
pub(super) fn write(
    declared: &PropertyRefinement,
    documents: &Documents,
    world: &World<'_>,
    writer: &mut Writer,
    taken: &[&str],
    problems: &mut Vec<String>,
    counted: bool,
) -> Option<Written> {
    let place = format!("`{}` (<sce:refines>)", declared.req);
    let Some(promise) = &documents.promise else {
        problems.push(format!(
            "{place}: the promise {} was not read",
            declared.src
        ));
        return None;
    };
    let before = problems.len();
    let module = promise.name().to_string();
    let named = format!("the promise {module} ({})", promise.path.display());

    // docs/adr/0156, D6: the promise is a module TLC finds by its name, beside
    // the modules the judge writes.
    if promise
        .path
        .extension()
        .is_none_or(|extension| extension != "tla")
    {
        problems.push(format!(
            "{place}: {} is no .tla file, and a promise is a TLA+ module",
            promise.path.display()
        ));
    }
    for (name, text) in &promise.modules {
        match ModuleFacts::of(text).module {
            Some(header) if header == *name => {}
            Some(header) => problems.push(format!(
                "{place}: {name}.tla is the module `{header}`, and TLC reads a module from the \
                 file of its name"
            )),
            None => problems.push(format!("{place}: {name}.tla holds no MODULE header")),
        }
        if taken.contains(&name.as_str()) {
            problems.push(format!(
                "{place}: the module `{name}` has the name of a module the judge writes or \
                 carries"
            ));
        }
    }

    let facts = ModuleFacts::of_promise(promise);
    if facts.variables.is_empty() {
        problems.push(format!(
            "{place}: {named} declares no variable, so nothing of the machine is mapped to it"
        ));
    }
    for (constant, operator) in &facts.constants {
        if *operator {
            problems.push(format!(
                "{place}: the constant `{constant}` of {named} takes arguments, which no map \
                 gives"
            ));
        }
    }
    let constants: Vec<&str> = facts
        .constants
        .iter()
        .filter(|(_, operator)| !operator)
        .map(|(name, _)| name.as_str())
        .collect();
    let variables: Vec<&str> = facts.variables.iter().map(String::as_str).collect();
    for (kind, names) in [("constant", &constants), ("variable", &variables)] {
        for name in names.iter() {
            if !declared.maps.iter().any(|map| map.name == *name) {
                problems.push(format!(
                    "{place}: the {kind} `{name}` of {named} is given by no <sce:map>"
                ));
            }
        }
    }
    for map in &declared.maps {
        let name = map.name.as_str();
        if !constants.contains(&name) && !variables.contains(&name) {
            problems.push(format!(
                "{place}: <sce:map name=\"{name}\"> names no constant or variable of {named}"
            ));
        }
    }
    let defined = std::iter::once(("its spec", &declared.spec)).chain(
        declared
            .clauses
            .iter()
            .map(|clause| ("a clause's action", &clause.action)),
    );
    for (what, name) in defined {
        match facts.arity(name) {
            Some(0) => {}
            Some(arity) => problems.push(format!(
                "{place}: `{name}`, {what}, takes {arity} parameter(s) in {named}, and it \
                 is named with none"
            )),
            None => problems.push(format!(
                "{place}: `{name}`, {what}, is no definition of {named}"
            )),
        }
    }

    let ids: Vec<String> = declared
        .prophecies
        .iter()
        .map(|prophecy| prophecy.id.clone())
        .collect();
    let mut whole = true;
    let mut maps_text = String::new();
    for map in &declared.maps {
        let constant = constants.contains(&map.name.as_str());
        let reading = if constant {
            Reading::Constant
        } else {
            Reading::Mapping
        };
        let mut read = scope(world, reading, Some(ids.as_slice()));
        let of_map = format!("{place}: the map of `{}`", map.name);
        let mut failed: Vec<String> = Vec::new();
        let mut arms: Vec<(Tla, Tla)> = Vec::new();
        let mut types: Vec<Valued> = Vec::new();
        for case in &map.cases {
            let when = condition(&mut read, &case.when);
            let then = value_of(&mut read, &case.then);
            match (when, then) {
                (Ok(when), Ok((then, ty))) => {
                    arms.push((when, then));
                    types.push(ty);
                }
                (when, then) => failed.extend(when.err().into_iter().chain(then.err())),
            }
        }
        let otherwise = match value_of(&mut read, &map.otherwise) {
            Ok((otherwise, ty)) => {
                types.push(ty);
                Some(otherwise)
            }
            Err(why) => {
                failed.push(why);
                None
            }
        };
        writer.integers |= read.integers;
        writer.member_reads.append(&mut read.member_reads);
        if !read.undeclared.is_empty() {
            let unread: BTreeSet<&str> = read.undeclared.iter().map(String::as_str).collect();
            for id in unread {
                problems.push(format!(
                    "{of_map} reads the prophecy `{id}`, which no <sce:prophecy> declares"
                ));
            }
            continue;
        }
        if constant && !read.about_machine.is_empty() {
            problems.push(format!(
                "{of_map}, a constant of {named}, reads {}: a constant is given a value that reads \
                 nothing of the machine",
                read.about_machine.join(", ")
            ));
            continue;
        }
        if !failed.is_empty() {
            for why in failed {
                writer.refusals.push(format!("{of_map}: {why}"));
            }
            whole = false;
            continue;
        }
        // docs/adr/0156, D17: a text a map gives by `value=` is written as the
        // model holds every text, its code points (`value_of`), so where the
        // map gives a text the machine holds as well it is a value of that
        // text's type, and the map gives values of one encoding.
        if let Some(held @ Ty::Value(Held::Text { .. })) = types.iter().find_map(Valued::held) {
            for ty in types.iter_mut().filter(|ty| **ty == Valued::Text) {
                *ty = Valued::Typed(held.clone());
            }
        }
        if let Some(other) = types.iter().find(|ty| **ty != types[0]) {
            writer.refusals.push(format!(
                "{of_map}: it gives {} and {}, and a map gives values of one type",
                types[0].word(),
                other.word()
            ));
            whole = false;
            continue;
        }
        let Some(otherwise) = otherwise else {
            continue;
        };
        let body = if arms.is_empty() {
            format!(" {}", otherwise.alone())
        } else {
            let mut chain = String::new();
            for (at, (when, then)) in arms.iter().enumerate() {
                let head = if at == 0 { "IF" } else { "ELSE IF" };
                chain.push_str(&format!(
                    "\n    {head} {} THEN {}",
                    when.operand(),
                    then.operand()
                ));
            }
            chain.push_str(&format!("\n    ELSE {}", otherwise.operand()));
            chain
        };
        maps_text.push_str(&format!("RefinementMap_{} =={body}\n\n", map.name));
    }

    let mut chosen: Vec<String> = Vec::new();
    let mut definitions = String::new();
    for prophecy in &declared.prophecies {
        let of = format!("{place}: the prophecy `{}`", prophecy.id);
        let mut read = scope(world, Reading::Mapping, None);
        let predicts = condition(&mut read, &prophecy.predicts);
        let when = match &prophecy.when {
            Some(when) => condition(&mut read, when),
            None => Ok(Tla::atom("TRUE".to_string())),
        };
        writer.integers |= read.integers;
        writer.member_reads.append(&mut read.member_reads);
        let (predicts, when) = match (predicts, when) {
            (Ok(predicts), Ok(when)) => (predicts, when),
            (predicts, when) => {
                for why in predicts.err().into_iter().chain(when.err()) {
                    writer.refusals.push(format!("{of}: {why}"));
                }
                whole = false;
                continue;
            }
        };
        let id = &prophecy.id;
        definitions.push_str(&format!(
            "ProphecyWhen_{id} == {}\n\nProphecyPredicts_{id} == {}\n\n",
            when.alone(),
            predicts.alone()
        ));
        chosen.push(format!(
            "    /\\ IF p_observes /\\ ProphecyWhen_{id}'\n       \
             THEN prophecy_{id} = ProphecyPredicts_{id}' /\\ prophecy_{id}' \\in BOOLEAN\n       \
             ELSE UNCHANGED <<prophecy_{id}>>\n"
        ));
    }

    if problems.len() > before || !whole {
        return None;
    }

    let prophecies = if chosen.is_empty() {
        String::new()
    } else {
        format!(
            "\\* The prophecies the maps of the refinement read (docs/adr/0156, D6;\n\
             \\* Lamport and Merz 2022): each a boolean chosen at the start and again at\n\
             \\* each observation it predicts, where it must equal what it predicts;\n\
             \\* p_observes, whether the step makes an observation.\n\
             {definitions}Prophesy(p_observes) ==\n{}\n",
            chosen.concat()
        )
    };

    let substituted: Vec<String> = constants
        .iter()
        .chain(variables.iter())
        .map(|name| format!("    {name} <- RefinementMap_{name}"))
        .collect();
    let mapped: Vec<String> = variables
        .iter()
        .map(|name| format!("RefinementMap_{name}"))
        .collect();
    let clauses: Vec<Clause> = declared
        .clauses
        .iter()
        .map(|clause| Clause {
            action: clause.action.clone(),
            operator: format!("Clause_{}", clause.action),
        })
        .collect();
    let mut text = format!(
        "\\* The refinement {} (docs/adr/0156, D6): the machine with its observations\n\
         \\* refines {named}, each of its constants and variables given\n\
         \\* by a map of the observation (Abadi and Lamport 1991).\n\
         {maps_text}{MAPPED} == <<{}>>\n\n\
         {INSTANCE_NAME} == INSTANCE {module} WITH\n{}\n\n\
         {REFINES} == {INSTANCE_NAME}!{}\n\n\
         \\* No step changes the mapped state: a refinement that holds where this\n\
         \\* holds too passes for nothing.\n\
         {REFINEMENT_STILL} == [][{MAPPED}' = {MAPPED}]_pvars\n\n",
        declared.req,
        mapped.join(", "),
        substituted.join(",\n"),
        declared.spec
    );
    if !clauses.is_empty() {
        text.push_str(
            "\\* A step of each action of the promise a clause names, of the mapped\n\
             \\* state (docs/adr/0156, D16).\n",
        );
        for clause in &clauses {
            text.push_str(&format!(
                "{} == <<{INSTANCE_NAME}!{}>>_{MAPPED}\n\n",
                clause.operator, clause.action
            ));
        }
    }
    // docs/adr/0156, D6: [][A]_v cannot stand under a disjunction with
    // BoundReached, so a behaviour that ends at the most events from outside
    // is cut from the specification instead: TLC checks the safety part over
    // every reachable step whatever the fairness says, and the liveness part
    // over the behaviours that do not end at the bound.
    if counted {
        text.push_str(
            "\\* The specification the refinement is judged under: the behaviours that\n\
             \\* do not end at the most events from outside (docs/adr/0115, D15).\n\
             PRefineSpec == PLiveSpec /\\ []<>(~BoundRefuses)\n\n",
        );
    } else {
        text.push_str(
            "\\* The specification the refinement is judged under.\n\
             PRefineSpec == PLiveSpec\n\n",
        );
    }

    Some(Written {
        variables: declared
            .prophecies
            .iter()
            .map(|prophecy| format!("prophecy_{}", prophecy.id))
            .collect(),
        prophecies,
        text,
        guarantee: Guarantee {
            req: declared.req.clone(),
            form: "refines",
            judged: Judged::Refinement,
            operator: REFINES.to_string(),
            strengthened: vec![Strengthened {
                part: format!("every step of {module}"),
                by: false,
                operator: REFINEMENT_STILL.to_string(),
                from: None,
            }],
            witness: None,
            from: None,
            // Its part made stronger is a property of every step, which TLC
            // checks over every reachable step whatever the fairness says, so
            // no bound decides it (docs/adr/0115, D15, the amendment of
            // 2026-12-20).
            escape: None,
        },
        refinement: Refinement {
            req: declared.req.clone(),
            promise: module,
            modules: promise.modules.clone(),
            clauses,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::{RefinementCase, RefinementMap, RefinementProphecy};
    use crate::formal::properties::{read, write as write_module, Check, Spec, MACROSTEPS_END};
    use crate::formal::FormalError;

    /// A document of the fixture the properties judge is run on.
    fn fixture(name: &str) -> PathBuf {
        Path::new(crate::PACKAGE_DIR)
            .join("tests/fixtures/formal_properties")
            .join(name)
    }

    /// The documents of the properties `properties` of the fixture, explored as
    /// `exploration` is.
    fn documents_of(properties: &str, exploration: &str) -> Documents {
        read(
            &fixture(properties),
            &fixture(exploration),
            document_model::Reading::default(),
        )
        .expect("the documents")
    }

    /// The documents of the turnstile's refinement that holds.
    fn refining() -> Documents {
        documents_of(
            "turnstile_refines_properties.scxml",
            "turnstile_exploration.scxml",
        )
    }

    /// The problems of the declaration `documents` are refused for.
    fn problems_of(documents: &Documents) -> Vec<String> {
        match write_module(documents) {
            Err(FormalError::Declaration { problems, .. }) => problems,
            other => panic!("expected formal/declaration, got {other:?}"),
        }
    }

    /// The refusals of the constructs of `documents` with no translation.
    fn refusals_of(documents: &Documents) -> Vec<String> {
        match write_module(documents) {
            Err(FormalError::NoTranslation { refusals, .. }) => refusals,
            other => panic!("expected formal/no-translation, got {other:?}"),
        }
    }

    /// The part of `text` from `from` up to `to`, or to its end.
    fn between<'t>(text: &'t str, from: &str, to: &str) -> &'t str {
        let start = text
            .find(from)
            .unwrap_or_else(|| panic!("no {from:?} in\n{text}"));
        let end = text[start..]
            .find(to)
            .map_or(text.len(), |length| start + length);
        &text[start..end]
    }

    /// docs/adr/0156, D6: the refinement is the promise instantiated under
    /// the maps, each an IF/ELSE chain, with `PRefines`, the check that no step
    /// changes the mapped state, a step of each clause's action, and the
    /// specification it is judged under, and it is judged as one more
    /// guarantee over the promise staged beside the machine. Turns red if a
    /// map is written as CASE arms or reads another record, if a variable is
    /// left out of the instance or the tuple, if the clauses or the vacuity
    /// check are dropped, if a behaviour that ends at the bound may break
    /// it, or if the promise is not staged.
    #[test]
    fn a_refinement_is_written_as_an_instance_of_its_promise() {
        let written = write_module(&refining()).expect("a module");
        let text = &written.text;
        for expected in [
            "RefinementMap_open ==\n    IF (\"unlocked\" \\in obs.conf) THEN TRUE\n    ELSE FALSE\n\n",
            "RefinementMap_paid == obs.data.coins\n\n",
            "RefinementMapped == <<RefinementMap_open, RefinementMap_paid>>\n\n",
            "P == INSTANCE TurnstileService WITH\n    open <- RefinementMap_open,\n    paid <- RefinementMap_paid\n\n",
            "PRefines == P!Spec\n\n",
            "RefinementStill == [][RefinementMapped' = RefinementMapped]_pvars\n\n",
            "Clause_Pay == <<P!Pay>>_RefinementMapped\n\n",
            "Clause_Shut == <<P!Shut>>_RefinementMapped\n\n",
            "PRefineSpec == PLiveSpec /\\ []<>(~BoundRefuses)\n\n====\n",
            "VARIABLES taking, obs, observers\n\n",
            "PStart == Start /\\ taking' = Taking /\\ Observe\n\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let maps = between(text, "RefinementMap_open ==", "RefinementMapped ==");
        assert!(!maps.contains("CASE"), "{maps}");
        assert_eq!(
            written.guarantees.last(),
            Some(&Guarantee {
                req: "REF-1".to_string(),
                form: "refines",
                judged: Judged::Refinement,
                operator: REFINES.to_string(),
                strengthened: vec![Strengthened {
                    part: "every step of TurnstileService".to_string(),
                    by: false,
                    operator: REFINEMENT_STILL.to_string(),
                    from: None,
                }],
                witness: None,
                from: None,
                escape: None,
            })
        );
        let refinement = written.refinement.as_ref().expect("the refinement");
        assert_eq!(refinement.req, "REF-1");
        assert_eq!(refinement.promise, "TurnstileService");
        let staged: Vec<&str> = refinement
            .modules
            .iter()
            .map(|(module, _)| module.as_str())
            .collect();
        assert_eq!(staged, ["TurnstileService"], "Naturals is TLC's own");
        assert_eq!(
            refinement.clauses,
            [
                Clause {
                    action: "Pay".to_string(),
                    operator: "Clause_Pay".to_string(),
                },
                Clause {
                    action: "Shut".to_string(),
                    operator: "Clause_Shut".to_string(),
                },
            ]
        );
        assert!(written
            .config(Spec::Refine, Check::Property(REFINES))
            .starts_with("SPECIFICATION PRefineSpec\nCONSTANTS\n"));
    }

    /// The names a module defines at its top level.
    fn top_level_definitions(text: &str) -> BTreeSet<String> {
        uncommented(text)
            .lines()
            .filter_map(|line| DEFINITION.captures(line).map(|found| found[1].to_string()))
            .collect()
    }

    /// docs/adr/0156, D6: the properties module extends the machine's module,
    /// which states its own refinement of Appendix D as `Refines`, so no name
    /// the properties module defines may be one that module, its flat module
    /// or its assumptions define: SANY refuses a module that defines a name
    /// twice, and no run of the properties is then judged. Turns red if the
    /// refinement is stated as `Refines` again, or if any other operator of
    /// the properties module takes a name the machine's modules define.
    #[test]
    fn a_refinement_defines_no_name_the_machines_modules_define() {
        let written = write_module(&refining()).expect("a module");
        let own = top_level_definitions(&written.text);
        assert!(own.contains(REFINES), "{}", written.text);
        assert!(
            top_level_definitions(&written.machine.text).contains("Refines"),
            "{}",
            written.machine.text
        );
        for (what, text) in [
            ("the machine's module", &written.machine.text),
            ("its flat module", &written.machine.flat),
            ("its assumptions module", &written.machine.assumptions),
        ] {
            let shared: Vec<String> = top_level_definitions(text)
                .intersection(&own)
                .cloned()
                .collect();
            assert!(shared.is_empty(), "{what} defines {shared:?} as well");
        }
    }

    /// docs/adr/0156, D6: where nothing from outside is counted to a bound,
    /// no behaviour is cut from the refinement's specification. Turns red if
    /// the bound's escape is written where no bound cuts.
    #[test]
    fn a_refinement_with_nothing_from_outside_cuts_no_behaviour() {
        let written = write_module(&documents_of(
            "turnstile_refines_properties.scxml",
            "turnstile_quiet_exploration.scxml",
        ))
        .expect("a module");
        assert!(
            written.text.contains("PRefineSpec == PLiveSpec\n\n"),
            "{}",
            written.text
        );
        assert!(!written.text.contains("BoundRefuses)"), "{}", written.text);
    }

    /// docs/adr/0156, D6: each fault of a declaration is refused by its name,
    /// before anything is judged. Turns red if a promise variable no map
    /// gives, a map of a name the promise does not declare, or a prophecy no
    /// element declares is taken, or refused without its name.
    #[test]
    fn each_fault_of_a_refinement_is_refused_by_name() {
        for (properties, expected) in [
            (
                "turnstile_unmapped_refines_properties.scxml",
                "the variable `paid` of the promise TurnstileService (",
            ),
            (
                "turnstile_unknown_refines_properties.scxml",
                "<sce:map name=\"shut\"> names no constant or variable of the promise \
                 TurnstileService (",
            ),
            (
                "turnstile_unprophesied_refines_properties.scxml",
                "the map of `open` reads the prophecy `opening`, which no <sce:prophecy> \
                 declares",
            ),
        ] {
            let found = problems_of(&documents_of(properties, "turnstile_exploration.scxml"));
            assert_eq!(found.len(), 1, "{properties}: {found:?}");
            assert!(found[0].contains(expected), "{properties}: {found:?}");
        }
        let found = problems_of(&documents_of(
            "turnstile_unmapped_refines_properties.scxml",
            "turnstile_exploration.scxml",
        ));
        assert!(
            found[0].starts_with("`UNMAPPED-1` (<sce:refines>): ")
                && found[0].ends_with("is given by no <sce:map>"),
            "{found:?}"
        );
    }

    /// A promise with a constant, which bounds what may be paid.
    const LIMITED: &str = "---- MODULE TurnstileService ----\n\
        EXTENDS Naturals\n\
        CONSTANT Limit\n\
        VARIABLES open, paid\n\
        vars == <<open, paid>>\n\
        Init == open = FALSE /\\ paid = 0\n\
        Pay == paid < Limit /\\ paid' = paid + 1 /\\ open' = TRUE\n\
        Shut == open /\\ open' = FALSE /\\ paid' = paid\n\
        Spec == Init /\\ [][Pay \\/ Shut]_vars\n\
        ====\n";

    /// `documents` with the promise `text`, read from `file`.
    fn with_promise(mut documents: Documents, file: &str, text: &str) -> Documents {
        let name = file.trim_end_matches(".tla").to_string();
        documents.promise = Some(ReadPromise {
            path: PathBuf::from(file),
            modules: vec![(name, text.to_string())],
        });
        documents
    }

    /// `documents` with one more map, `name` to `expr`.
    fn mapping(mut documents: Documents, name: &str, expr: &str) -> Documents {
        documents
            .properties
            .model
            .refinement
            .as_mut()
            .expect("a refinement")
            .maps
            .push(RefinementMap {
                name: name.to_string(),
                cases: Vec::new(),
                otherwise: RefinementValue::Expr(expr.to_string()),
                line: None,
            });
        documents
    }

    /// docs/adr/0156, D6: a constant of the promise is mapped like a
    /// variable, to a value that reads nothing of the machine, and given in
    /// the instance alone. Turns red if a constant goes unmapped in silence,
    /// may read the machine, or is taken for a variable of the mapped state.
    #[test]
    fn a_constant_is_mapped_to_a_value_that_reads_nothing() {
        let limited = || with_promise(refining(), "TurnstileService.tla", LIMITED);
        let found = problems_of(&limited());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("the constant `Limit` of the promise TurnstileService"),
            "{found:?}"
        );
        let found = problems_of(&mapping(limited(), "Limit", "coins"));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("the map of `Limit`, a constant of the promise")
                && found[0].contains("reads `coins`"),
            "{found:?}"
        );
        let written = write_module(&mapping(limited(), "Limit", "4")).expect("a module");
        for expected in [
            "RefinementMap_Limit == 4\n\n",
            "P == INSTANCE TurnstileService WITH\n    Limit <- RefinementMap_Limit,\n    open <- RefinementMap_open,\n",
            "RefinementMapped == <<RefinementMap_open, RefinementMap_paid>>\n\n",
        ] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
    }

    /// docs/adr/0156, D6: a promise TLC would not find as it is named, or
    /// whose specification or clause is no definition it can be named by, is
    /// refused naming each. Turns red if a module named otherwise than its
    /// file, a module with the name of one the judge writes (the machine's
    /// flat module among them), a missing specification, a clause's action
    /// that takes parameters or is missing, or a promise with no variable is
    /// taken.
    #[test]
    fn a_promise_named_or_defined_otherwise_is_refused() {
        let other = "---- MODULE Service ----\n\
            VARIABLES open, paid\n\
            Pay(n) == paid' = paid + n /\\ open' = TRUE\n\
            ====\n";
        let found =
            problems_of(&with_promise(refining(), "TurnstileService.tla", other)).join("\n");
        for expected in [
            "TurnstileService.tla is the module `Service`, and TLC reads a module from the file \
             of its name",
            "`Spec`, its spec, is no definition of the promise TurnstileService",
            "`Pay`, a clause's action, takes 1 parameter(s) in the promise",
            "`Shut`, a clause's action, is no definition of the promise",
        ] {
            assert!(found.contains(expected), "missing {expected:?} in\n{found}");
        }
        let taken = LIMITED.replace("MODULE TurnstileService", "MODULE AppendixD");
        let found = problems_of(&mapping(
            with_promise(refining(), "AppendixD.tla", &taken),
            "Limit",
            "4",
        ));
        assert_eq!(
            found,
            [
                "`REF-1` (<sce:refines>): the module `AppendixD` has the name of a module the \
              judge writes or carries"
            ]
        );
        let flat = LIMITED.replace("MODULE TurnstileService", "MODULE turnstileFlat");
        let found = problems_of(&mapping(
            with_promise(refining(), "turnstileFlat.tla", &flat),
            "Limit",
            "4",
        ));
        assert_eq!(
            found,
            [
                "`REF-1` (<sce:refines>): the module `turnstileFlat` has the name of a module \
              the judge writes or carries"
            ]
        );
        let constant_only = "---- MODULE TurnstileService ----\nCONSTANT open, paid\nSpec == TRUE\nPay == TRUE\nShut == TRUE\n====\n";
        let found = problems_of(&with_promise(
            refining(),
            "TurnstileService.tla",
            constant_only,
        ));
        assert!(
            found.iter().any(|problem| problem
                .ends_with("declares no variable, so nothing of the machine is mapped to it")),
            "{found:?}"
        );
    }

    /// docs/adr/0156, D6: a prophecy is a boolean variable of its own,
    /// chosen at the start and at each observation it predicts, where it must
    /// equal what it predicts, and every other step leaves it as it is.
    /// Turns red if it is left out of the variables, the start or the
    /// unchanged tuples, if a step of the interpreter stops choosing it, or
    /// if a map reads it otherwise than as its variable.
    #[test]
    fn a_prophecy_is_guessed_again_at_each_observation_it_predicts() {
        let mut documents = refining();
        let declared = documents
            .properties
            .model
            .refinement
            .as_mut()
            .expect("a refinement");
        declared.prophecies.push(RefinementProphecy {
            id: "opening".to_string(),
            predicts: "In('unlocked')".to_string(),
            when: Some("_event.name == 'coin'".to_string()),
            line: None,
        });
        declared.maps[0].otherwise = RefinementValue::Expr("prophecy('opening')".to_string());
        let written = write_module(&documents).expect("a module");
        let text = &written.text;
        for expected in [
            "VARIABLES taking, obs, observers, prophecy_opening\n\n",
            "pvars == <<vars, taking, obs, observers, prophecy_opening>>\n\n",
            "    /\\ observers = ObserversAtStart\n    /\\ prophecy_opening \\in BOOLEAN\n\n",
            "ProphecyWhen_opening == Variant(VariantTag(obs.event), UNIT) = Variant(\"Ev_coin\", UNIT)\n\n",
            "ProphecyPredicts_opening == \"unlocked\" \\in obs.conf\n\n",
            "Prophesy(p_observes) ==\n    /\\ IF p_observes /\\ ProphecyWhen_opening'\n       THEN prophecy_opening = ProphecyPredicts_opening' /\\ prophecy_opening' \\in BOOLEAN\n       ELSE UNCHANGED <<prophecy_opening>>\n\n",
            "PStart == Start /\\ taking' = Taking /\\ Observe /\\ Prophesy(AtRestAfter)\n\n",
            "PExternal == External /\\ taking' = Taking /\\ Observe /\\ Prophesy(AtRestAfter)\n\n",
            "PArrive(e) == Arrive(e) /\\ Assumed(e) /\\ UNCHANGED <<taking, obs, observers, prophecy_opening>>\n\n",
            "PDue(i) == Due(i) /\\ UNCHANGED <<taking, obs, observers, prophecy_opening>>\n\n",
            "    ELSE prophecy_opening\n\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        assert!(
            text.find("Prophesy(p_observes) ==") < text.find("PInit =="),
            "Prophesy is defined before the steps that take it:\n{text}"
        );
    }

    /// docs/adr/0156, D6 and D17: a text a map gives by `value=` where the
    /// map gives a text the machine holds as well is written as the model
    /// writes that text, its code points, so the promise is given values of
    /// one encoding and a case that gives the text the machine holds equals
    /// it. Turns red if the text is written as a TLA+ string beside the
    /// code points, or the map is refused as of two types.
    #[test]
    fn a_text_a_map_gives_is_written_as_the_text_the_machine_holds() {
        let written = write_module(&documents_of(
            "published_values_refines_properties.scxml",
            "published_values_exploration.scxml",
        ))
        .expect("a module");
        let expected =
            "RefinementMap_who ==\n    IF (\"held\" \\in obs.conf) THEN <<97, 110, 110>>\n    \
                        ELSE obs.data.holder\n\n";
        assert!(
            written.text.contains(expected),
            "missing {expected:?} in\n{}",
            written.text
        );
        assert!(!written.text.contains("\"ann\""), "{}", written.text);
    }

    /// The documents of the keeper's refinement, whose maps read what it sent.
    fn keeping() -> Documents {
        documents_of(
            "keeper_refines_properties.scxml",
            "keeper_exploration.scxml",
        )
    }

    /// The field `field` of the send a map's `sent()` numbered `bound` binds,
    /// an answer of the keeper.
    fn answered(bound: usize, field: &str) -> String {
        format!("VariantGetUnsafe(\"Ev_keeper_2eanswer\", sentOut{bound}.event).{field}")
    }

    /// docs/adr/0214, D4 and the amendment of 2026-12-11; docs/adr/0156,
    /// D17: a map reads what the machine sent by a field of every kind its
    /// model holds, each compared as a condition compares a value of that
    /// kind: a text with a string as code points and with a text the machine
    /// holds, a value of an enum with the machine's and with a variant as its
    /// name, an optional text with `null` as absent and with a string as
    /// present and equal, and a record with the machine's. Turns red if
    /// `Observed::sent` holds a field to an integer or a boolean alone (the
    /// refusal "sent() reads those alone"), reads a string as an event's
    /// name, or reads a field's expression otherwise than as the map's
    /// scope, over the machine's data.
    #[test]
    fn a_map_reads_what_was_sent_by_a_field_of_every_kind() {
        let written = write_module(&keeping()).expect("a module");
        let text = &written.text;
        let reserved = "<<114, 101, 115, 101, 114, 118, 101, 100>>";
        for expected in [
            format!("({} = {reserved})", answered(1, "answer")),
            format!("({} = obs.data.holder)", answered(1, "holder_id")),
            format!("({} = obs.data.kind)", answered(1, "kind")),
            format!("({} = \"person\")", answered(1, "kind")),
            format!("({} = \"robot\")", answered(2, "kind")),
            format!("(~IsPresent({}))", answered(1, "note")),
            format!(
                "(IsPresent({note}) /\\ (VariantGetUnsafe(\"Present\", {note}) = \
                 <<97, 103, 97, 105, 110>>))",
                note = answered(1, "note")
            ),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        let to_holder = between(text, "RefinementMap_toHolder ==", "RefinementMap_fresh ==");
        for read in [answered(1, "slot"), "obs.data.slot".to_string()] {
            assert!(
                to_holder.contains(&read),
                "missing {read:?} in\n{to_holder}"
            );
        }
        assert!(
            to_holder.contains("\\E sentOut1 \\in obs.sent : "),
            "{to_holder}"
        );
    }

    /// docs/adr/0115, "Each progress check a search of its own" and the
    /// amendment of 2026-12-14; docs/adr/0156, D6: the run that judges
    /// every macrostep ending, of a machine whose refinement maps read what
    /// it sent by cases, checks that property alone under the live
    /// specification, whose fairness is the interpreter's and nothing of the
    /// refinement, and the keeper makes no delayed send, so it owes none its
    /// coming due. Turns red if the run's formula takes up a map or a case of
    /// one, if the run checks another property beside it, or if
    /// `TimeGoesOn` quantifies over the 64 marks of a machine with no delayed
    /// send, which took TLC past the disjunctive normal form it can count and
    /// ended the run with no verdict.
    #[test]
    fn every_macrostep_ending_is_judged_apart_from_the_refinement() {
        let written = write_module(&keeping()).expect("a module");
        let text = &written.text;
        assert!(!written.machine.tables.delays);
        assert!(
            text.contains("\nRefinementMap_answer ==\n    IF "),
            "the maps are cases:\n{text}"
        );
        let config = written.config(Spec::Live, Check::Property(MACROSTEPS_END));
        assert!(config.starts_with("SPECIFICATION PLiveSpec\n"), "{config}");
        assert!(
            config.ends_with("PROPERTY\n    MacrostepsEnd\nCHECK_DEADLOCK FALSE\n"),
            "{config}"
        );
        let live = written
            .statement("PLiveSpec")
            .expect("the live specification");
        assert_eq!(
            live,
            "PLiveSpec == /\\ PSpec\n    /\\ ([]<>(~StepEnabled) \\/ []<><<PStep>>_pvars)\n    \
             /\\ TimeGoesOn",
            "{text}"
        );
        let ends = text
            .lines()
            .find(|line| line.starts_with("MacrostepsEnd == "))
            .unwrap_or_else(|| panic!("no MacrostepsEnd in\n{text}"));
        assert_eq!(
            ends,
            "MacrostepsEnd == []<>(AtRest \\/ phase = \"end\") \\/ <>[]CutHere"
        );
        assert!(text.contains("\nTimeGoesOn == TRUE\n"), "{text}");
        for formula in [live.as_str(), ends] {
            for absent in ["Refinement", "sentOut", "obs.sent", "PMarkHeld"] {
                assert!(!formula.contains(absent), "{absent:?} in {formula:?}");
            }
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-11: a field of what was sent
    /// is held to a value of its own kind, and each other is refused by the
    /// field and the event, as a condition's comparison is. Turns red if a
    /// text field is compared with an integer, an enum field with a string
    /// (an event's name), or a text field that is no optional value with
    /// `null`.
    #[test]
    fn a_field_of_what_was_sent_is_held_to_a_value_of_its_kind() {
        let mut documents = keeping();
        let maps = &mut documents
            .properties
            .model
            .refinement
            .as_mut()
            .expect("a refinement")
            .maps;
        for (at, fields) in [
            (2, "answer: 1"),
            (3, "kind: 'person'"),
            (4, "holder_id: null"),
        ] {
            maps[at].cases[0].when = format!("sent('#asker', 'keeper.answer', {{{fields}}})");
        }
        let found = refusals_of(&documents).join("\n");
        for expected in [
            "`KEEPER-1` (<sce:refines>): the map of `toHolder`: the field `answer` of the \
             event `keeper.answer`: compares a string[10] with an integer, which are of no \
             one type",
            "the map of `fresh`: the field `kind` of the event `keeper.answer`: compares a \
             value of the enum `Kind` with an event name, which are of no one type",
            "the map of `renewed`: the field `holder_id` of the event `keeper.answer`: \
             compares a string[4] with null, the absent value of an optional value alone",
        ] {
            assert!(found.contains(expected), "missing {expected:?} in\n{found}");
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-14: a map reads a call of the
    /// host as a guarantee does, so `called()` of an operation the keeper
    /// never calls is refused by name in the map that reads it, never taken
    /// for a call no step made. Turns red if a map's scope refuses
    /// `called()` as a call with no translation, or reads an operation the
    /// machine does not call.
    #[test]
    fn a_map_reads_a_call_of_the_host_as_a_guarantee_does() {
        let mut documents = keeping();
        documents
            .properties
            .model
            .refinement
            .as_mut()
            .expect("a refinement")
            .maps[2]
            .cases[0]
            .when = "called('nobody')".to_string();
        let found = refusals_of(&documents).join("\n");
        let expected = "the map of `toHolder`: the machine makes no call of the host's operation \
                        `nobody`, so called() of it reads nothing";
        assert!(found.contains(expected), "missing {expected:?} in\n{found}");
    }

    /// docs/adr/0156, D6 and D17; docs/adr/0214, the amendment of
    /// 2026-12-11: a text a map gives by `value=` is a text, written as the
    /// model holds one, its code points, whether or not another case gives a
    /// text the machine holds, so `value=""` is the empty text `<<>>` a
    /// promise starts from; and `sent()` in a map reads the observation's
    /// sends, which the observation before the first one holds empty, so it is
    /// false there. Turns red if `value_of` writes a TLA+ string (`""`,
    /// which TLC refuses to compare with `<<>>` in the promise's `Init`), or
    /// the observation not yet made holds no `sent`.
    #[test]
    fn a_map_gives_the_empty_text_at_the_observation_not_yet_made() {
        let written = write_module(&keeping()).expect("a module");
        let text = &written.text;
        let answer = between(text, "RefinementMap_answer ==", "RefinementMap_toHolder ==");
        for expected in [
            "THEN <<114, 101, 115, 101, 114, 118, 101, 100>>\n",
            "THEN <<116, 97, 107, 101, 110>>\n",
            "THEN <<110, 111, 116, 95, 104, 111, 108, 100, 101, 114>>\n",
            "\n    ELSE <<>>\n\n",
        ] {
            assert!(
                answer.contains(expected),
                "missing {expected:?} in\n{answer}"
            );
        }
        for string in ["ELSE \"\"", "THEN \"reserved\""] {
            assert!(!answer.contains(string), "{string:?} in\n{answer}");
        }
        for expected in [
            ", sent |-> {}]\n",
            "    /\\ obs = NoObservation\n",
            "    answer <- RefinementMap_answer,\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D6: a map gives values of one type, its cases are
    /// conditions, and it reads the observation it maps and no history.
    /// Turns red if any of these is taken, or refused without the map's name.
    #[test]
    fn a_map_is_of_one_type_and_reads_no_history() {
        let mut mixed = refining();
        let maps = &mut mixed
            .properties
            .model
            .refinement
            .as_mut()
            .expect("a refinement")
            .maps;
        maps[1].cases.push(RefinementCase {
            when: "In('unlocked')".to_string(),
            then: RefinementValue::Expr("true".to_string()),
        });
        maps[0].cases[0].when = "coins".to_string();
        let found = refusals_of(&mixed).join("\n");
        for expected in [
            "`REF-1` (<sce:refines>): the map of `paid`: it gives a boolean and an integer, and a \
             map gives values of one type",
            "the map of `open`: `coins` is an integer, and a condition is a boolean",
        ] {
            assert!(found.contains(expected), "missing {expected:?} in\n{found}");
        }
        let mut remembering = refining();
        remembering
            .properties
            .model
            .refinement
            .as_mut()
            .expect("a refinement")
            .maps[1]
            .otherwise = RefinementValue::Expr("previous(coins)".to_string());
        let found = refusals_of(&remembering).join("\n");
        assert!(
            found.contains("the map of `paid`: previous() in a map"),
            "{found}"
        );
    }

    /// docs/adr/0156, D6: a promise is read for its names alone, without its
    /// comments, and a local definition or one inside another is none of
    /// them. Turns red if a declaration's list is cut short or runs on, if an
    /// operator constant is taken for a value, if a definition's parameters
    /// are miscounted, or if what follows the module's end is read.
    #[test]
    fn a_promise_is_read_for_its_names_alone() {
        let facts = ModuleFacts::of(
            "---- MODULE Service ----\n\
             (* a block comment that names VARIABLES ghost *)\n\
             EXTENDS Naturals, Base\n\
             \n\
             CONSTANTS\n    Limit,   \\* the most\n    F(_, _)\n\
             \n\
             VARIABLE\n    open,\n    paid\n\
             \n\
             vars == <<open, paid>>\n\
             LOCAL Hidden == 1\n\
             Spec == Init /\\ [][Next]_vars\n\
             Act(a, b) ==\n    /\\ Nested == 1\n\
             B == INSTANCE Other WITH x <- 1\n\
             ====\n\
             After == 2\n",
        );
        assert_eq!(facts.module.as_deref(), Some("Service"));
        assert_eq!(facts.extends, ["Naturals", "Base"]);
        assert_eq!(facts.instances, ["Other"]);
        assert_eq!(
            facts.constants,
            [("Limit".to_string(), false), ("F".to_string(), true)]
        );
        assert_eq!(facts.variables, ["open", "paid"]);
        let defined: Vec<(&str, usize)> = facts
            .definitions
            .iter()
            .map(|(name, arity)| (name.as_str(), *arity))
            .collect();
        assert_eq!(defined, [("vars", 0), ("Spec", 0), ("Act", 2), ("B", 0)]);
    }
}
