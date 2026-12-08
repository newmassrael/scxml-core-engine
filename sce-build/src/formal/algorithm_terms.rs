// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The algorithms a `sce-static` document imports and calls, each written as
//! the TLA+ operator its body computes (docs/adr/0156, D17): a call of one in a
//! condition or a block is the answer the operator gives of the arguments, as
//! every lane's function gives it, and never an oracle that answers anything.
//!
//! A body is read as every backend reads it: its imports resolved and the
//! judges every backend's route runs passed ([`static_js_algorithm::judge`]),
//! each expression typed in the scope the backends type it in
//! ([`AlgorithmTypes`]) and translated as a condition of the document is
//! ([`static_terms::computation`]). Its state is a record of TLA+: whether it
//! has returned, what it returned, and the value of each parameter and local.
//! Each statement answers the state after it (`Ok`), or the failure or
//! `Beyond` of what it computed, which ends the body; a `<sce:while>` is a
//! bounded fold (Apalache's `Repeat`) of at most one pass more than its
//! `max-iter`, the pass past it failing `loop-passes` (docs/adr/0169, D2), and a
//! `<sce:foreach>` over a byte string a fold of as many passes as the bound
//! of the string. No operator is recursive, and no fold is of a set.
//!
//! What has no translation is refused by name, never approximated: the
//! refusal is the reason a call of the algorithm gives where it is written
//! (`static_terms::computation`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::forge::expr::{self, Expected, TypedExpr};
use crate::forge::generator::{import_type_scope, AlgorithmTypes};
use crate::forge::model::{
    AlgorithmBinding, AlgorithmModel, AlgorithmStmt, AlgorithmValueType, EnumModel, ForgeDocument,
    ForgeImport, ForgeKind,
};
use crate::forge::narrowing::{self, Chain, Facts};
use crate::forge::static_js::{read_algorithm, ReadAlgorithm};
use crate::forge::static_js_algorithm::{self, Imports};
use crate::forge::types::{InferredType, TypeCtx};
use crate::forge::value_type::{TypeOf, TypeScope};
use crate::model::SCXMLModel;

use super::document_model::{fitted_value, is_tla_identifier, record_type, Held, Width};
use super::static_terms::{self, At, Computation, Printed, Printer, Reading, Unheld, Untranslated};

/// What a call of an imported algorithm is written as: the operator its body
/// becomes, and the kind of the value it returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Callee {
    pub operator: String,
    pub returns: Held,
}

/// Each algorithm a document or an algorithm imports, by the alias it calls it
/// by: the operator it is written as, or why it has none.
pub type Callees = BTreeMap<String, Result<Callee, String>>;

/// The algorithms of a document, written ([`translate`]).
#[derive(Debug, Default)]
pub struct Translated {
    /// Each algorithm the document imports, by its alias.
    pub callees: Callees,
    /// The operators, each after the ones it calls.
    pub text: String,
    /// Each integer literal of a body TLC cannot hold
    /// ([`Computation::literals_past_tlc`]).
    pub past_tlc: Vec<i128>,
    /// Each text a body writes as a literal ([`Computation::text_literals`]).
    pub texts: BTreeSet<String>,
}

/// The bound a byte string or a text a parameter takes is held within when
/// the parameter states none: it takes an argument of any bound, and no bound
/// a type states is past this one, as a text a host hands is held
/// ([`Held::of_argument`]).
const UNSTATED: u32 = u32::MAX;

/// The width of a byte.
const BYTE: Width = Width {
    signed: false,
    bits: 8,
};

/// What [`At::conf`] names in a body: nothing, since a body reads no state of
/// the machine (`In()` is refused there, `Reading::states` being empty).
const NO_CONFIGURATION: &str = "FALSE";

/// Each algorithm `model` imports, by the alias it calls it by, each document
/// read from `base_dir`, the directory of the document's own file, as the
/// parser read its imports. Every name a definition takes is `prefix` and a
/// number `fresh` counts, so no two definitions of the module share one.
pub fn translate(
    model: &SCXMLModel,
    base_dir: &Path,
    prefix: &str,
    fresh: &mut usize,
) -> Translated {
    let mut translator = Translator {
        prefix,
        fresh,
        done: BTreeMap::new(),
        visiting: Vec::new(),
        written: Translated::default(),
    };
    let mut callees = Callees::new();
    for callee in &model.imported_callees {
        let written =
            if callee.kind.is_algorithm() {
                match model.forge_imports.iter().find(|import| {
                    import.alias == callee.alias && import.kind == ForgeKind::Algorithm
                }) {
                    Some(import) => translator.imported(base_dir, import),
                    None => Err("an algorithm no <sce:import> of the document names".to_string()),
                }
            } else {
                Err(format!(
                    "an imported {}, whose body no translation of the model reads yet",
                    callee.kind.forge_kind()
                ))
            };
        callees.insert(callee.alias.clone(), written);
    }
    let mut written = translator.written;
    written.callees = callees;
    written
}

/// The algorithms written so far, and the ones being written.
struct Translator<'t> {
    prefix: &'t str,
    fresh: &'t mut usize,
    /// Each algorithm written or refused, by its symbol, so one a second
    /// document imports is written once.
    done: BTreeMap<String, Result<Callee, String>>,
    /// The symbols of the algorithms being written, the outermost first: one
    /// that calls itself, however far round, is refused.
    visiting: Vec<String>,
    written: Translated,
}

impl Translator<'_> {
    /// The algorithm `import` names, read from `base_dir`.
    fn imported(&mut self, base_dir: &Path, import: &ForgeImport) -> Result<Callee, String> {
        match read_algorithm(base_dir, import) {
            Some(read) => self.algorithm(read),
            None => Err(format!("the algorithm `{}` cannot be read", import.src)),
        }
    }

    /// The algorithm `read` is, written once.
    fn algorithm(&mut self, read: ReadAlgorithm) -> Result<Callee, String> {
        let ReadAlgorithm { parsed, dir, .. } = read;
        let ForgeDocument::Algorithm(algorithm) = parsed.document else {
            return Err("a document that is no algorithm".to_string());
        };
        let symbol = static_js_algorithm::symbol(&algorithm.name);
        if let Some(done) = self.done.get(&symbol) {
            return done.clone();
        }
        if self.visiting.contains(&symbol) {
            return Err(format!(
                "the algorithm `{}` calls itself, which an algorithm may not",
                algorithm.name
            ));
        }
        self.visiting.push(symbol.clone());
        let written = self
            .written_algorithm(&algorithm, &parsed.imports, &dir, &symbol)
            .map_err(|what| format!("the algorithm `{}`: {what}", algorithm.name));
        self.visiting.pop();
        self.done.insert(symbol, written.clone());
        written
    }

    /// The operator `m`'s body is, appended to the text after the operators
    /// of the algorithms it calls, whose documents `imports` names from
    /// `dir`.
    fn written_algorithm(
        &mut self,
        m: &AlgorithmModel,
        imports: &[ForgeImport],
        dir: &Path,
        symbol: &str,
    ) -> Result<Callee, String> {
        let resolved = Imports::resolve(&m.name, imports, dir).map_err(|e| e.to_string())?;
        static_js_algorithm::judge(m, &resolved).map_err(|e| e.to_string())?;
        if let Some(constant) = m.consts.first() {
            return Err(unwritten(format!("the constant `{}`", constant.name)));
        }
        // The algorithms it calls, each written before it.
        let mut callees = Callees::new();
        for import in imports
            .iter()
            .filter(|import| import.kind == ForgeKind::Algorithm)
        {
            let callee = match read_algorithm(dir, import) {
                Some(read) => self.algorithm(read),
                None => Err(format!("the algorithm `{}` cannot be read", import.src)),
            };
            callees.insert(import.alias.clone(), callee);
        }
        let enums = imported_enums(imports, dir);
        let contexts = resolved.contexts();
        let types = AlgorithmTypes::collect(m, contexts).map_err(|e| e.to_string())?;
        let ctx = types.type_ctx(m, contexts);
        let scope = import_type_scope(contexts);

        let Some(return_type) = &m.signature.return_type else {
            return Err(unwritten("a return of no value".to_string()));
        };
        let returns = kind_of(return_type, &scope)
            .map_err(|why| format!("a return of type `{}`: {why}", return_type.as_attr()))?;
        let mut vars: BTreeMap<String, Held> = BTreeMap::new();
        let mut params: Vec<(String, Held)> = Vec::new();
        for param in &m.signature.params {
            let held = parameter_kind(&param.written_type(), &scope).map_err(|why| {
                format!(
                    "the parameter `{}` of type `{}`: {why}",
                    param.name,
                    param.sce_type.as_attr()
                )
            })?;
            named(&param.name)?;
            vars.insert(param.name.clone(), held.clone());
            params.push((param.name.clone(), held));
        }
        let mut locals: BTreeSet<String> = BTreeSet::new();
        for binding in m.body_bindings() {
            let (name, held) = match binding {
                AlgorithmBinding::Local { name, sce_type } => (
                    name,
                    kind_of(sce_type, &scope).map_err(|why| {
                        format!("the local `{name}` of type `{}`: {why}", sce_type.as_attr())
                    })?,
                ),
                AlgorithmBinding::ForeachItem { name, source } => match vars.get(source.trim()) {
                    Some(Held::Bytes { .. }) => (name, Held::Integer(BYTE)),
                    _ => {
                        return Err(unwritten(format!(
                            "<sce:foreach item=\"{name}\" in=\"{source}\">, a walk over a value \
                             that is no byte string"
                        )))
                    }
                },
                AlgorithmBinding::ForeachKey { name, .. } => {
                    return Err(unwritten(format!("the key `{name}` of a walk over a map")))
                }
                AlgorithmBinding::RecordLocal { name, .. } => {
                    return Err(unwritten(format!("the record local `{name}`")))
                }
                AlgorithmBinding::UnionLocal { name, .. } => {
                    return Err(unwritten(format!("the union local `{name}`")))
                }
            };
            named(name)?;
            if params.iter().any(|(param, _)| param == name) {
                return Err(format!("the local `{name}` takes the name of a parameter"));
            }
            match vars.get(name) {
                Some(declared) if *declared != held => {
                    return Err(format!("`{name}` names two locals of two kinds"));
                }
                Some(_) => {}
                None => {
                    vars.insert(name.to_string(), held);
                }
            }
            locals.insert(name.to_string());
        }

        let state_type = state_type(&returns, &vars);
        let answer_type = format!("Ok({state_type}) | Fail(Str) | Beyond(UNIT)");
        let args: Vec<String> = params.iter().map(|_| self.fresh("Arg")).collect();
        let start_name = self.fresh("Start");
        let end = self.fresh("End");
        let start = start_state(&returns, &vars, &params, &args);
        let unheld = BTreeSet::new();
        let states = BTreeSet::new();
        let mut body = Body {
            ctx: &ctx,
            reading: Reading {
                variables: &vars,
                unheld: &unheld,
                inputs: &[],
                payload: None,
                states: &states,
                enums: &enums,
                algorithms: &callees,
                locals: &static_terms::NO_LOCALS,
            },
            locals: &locals,
            returns: &returns,
            answer_type: &answer_type,
            prefix: self.prefix,
            fresh: &mut *self.fresh,
            past_tlc: Vec::new(),
            texts: BTreeSet::new(),
        };
        let answer = body.block(&m.body, &start_name, &Facts::none())?;
        let (past_tlc, texts) = (body.past_tlc, body.texts);

        let operator = format!("{}Algorithm_{symbol}", self.prefix);
        let head = if args.is_empty() {
            operator.clone()
        } else {
            format!("{operator}({})", args.join(", "))
        };
        let taken: Vec<String> = params.iter().map(|(_, held)| held.snowcat()).collect();
        let gives = format!("Ok({}) | Fail(Str) | Beyond(UNIT)", returns.snowcat());
        self.written.text.push_str(&format!(
            "\\* The algorithm `{}` (docs/adr/0156, D17): what each lane's function\n\
             \\* answers of the same arguments, its value or its failure.\n\
             \\* @type: ({}) => {gives};\n\
             {head} ==\n    \
             LET {start_name} == {start}\n        \
             {end} == {answer}\n    \
             IN IF IsOk({end}) THEN Ok(ValueOf({end}).ret) ELSE IF IsFail({end}) \
             THEN Fail(FailureOf({end})) ELSE Beyond\n\n",
            m.name,
            taken.join(", "),
        ));
        self.written.past_tlc.extend(past_tlc);
        self.written.texts.extend(texts);
        Ok(Callee { operator, returns })
    }

    /// A name no other definition of the module takes.
    fn fresh(&mut self, what: &str) -> String {
        Printer::new(self.prefix, &mut *self.fresh).fresh(what)
    }
}

/// Why a construct of a body has no translation.
fn unwritten(what: String) -> String {
    format!("{what}, whose form (docs/adr/0156, D17) no translation writes yet")
}

/// Whether `name` can name a field of the record a body's state holds.
fn named(name: &str) -> Result<(), String> {
    if is_tla_identifier(name) {
        Ok(())
    } else {
        Err(format!(
            "`{name}` is a name no field of a record of TLA+ takes"
        ))
    }
}

/// The enums the imports of an algorithm name, read from `dir`, by alias: the
/// variants a value of each is one of. One that cannot be read is left out,
/// and a value of it is refused where it is read.
fn imported_enums(imports: &[ForgeImport], dir: &Path) -> BTreeMap<String, EnumModel> {
    imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Enum)
        .filter_map(|import| {
            let parsed = crate::forge::import_source::imported(dir, import)
                .ok()?
                .parsed?;
            match parsed.document {
                ForgeDocument::Enum(model) => Some((import.alias.clone(), model)),
                _ => None,
            }
        })
        .collect()
}

/// What a value of `ty` holds, or why it has no form here. A list, a map and
/// a set are held by a document's `<data>` and by no value of a body yet: a
/// body's statements over one have no translation.
fn kind_of(ty: &AlgorithmValueType, scope: &TypeScope) -> Result<Held, String> {
    if let Some(kind) = collection_named(ty) {
        return Err(unwritten(kind.to_string()));
    }
    let held = static_terms::held(ty, scope).map_err(|unheld| match unheld {
        Unheld::Real => "a binary floating number, which the model holds no form of".to_string(),
        Unheld::Decimal => "a decimal, whose form no translation writes yet".to_string(),
        Unheld::Inductive => {
            "a value of a recursive type, whose form no translation writes yet".to_string()
        }
        Unheld::Kind(reason) => reason.to_string(),
    })?;
    match held.collection() {
        Some(kind) => Err(unwritten(kind.to_string())),
        None => Ok(held),
    }
}

/// The list, the map or the set `ty` is, or is the optional value of, in the
/// words a refusal names it by; none for any other type.
fn collection_named(ty: &AlgorithmValueType) -> Option<&'static str> {
    match ty {
        TypeOf::List { .. } => Some("a list"),
        TypeOf::Map { .. } => Some("a map"),
        TypeOf::Set { .. } => Some("a set"),
        TypeOf::Optional { elem } => collection_named(elem),
        _ => None,
    }
}

/// What a parameter of `ty` holds: a byte string or a text of no stated bound
/// takes an argument of any bound ([`UNSTATED`]), and every other type
/// holds what a value of it holds.
fn parameter_kind(ty: &AlgorithmValueType, scope: &TypeScope) -> Result<Held, String> {
    match ty {
        TypeOf::Bytes { max: None } => Ok(Held::Bytes { bound: UNSTATED }),
        TypeOf::Text { max: None } => Ok(Held::Text { bound: UNSTATED }),
        _ => kind_of(ty, scope),
    }
}

/// The type of a body's state, as Snowcat writes it: whether it has returned,
/// what it returned, and the value of each parameter and local.
fn state_type(returns: &Held, vars: &BTreeMap<String, Held>) -> String {
    if vars.is_empty() {
        return format!("{{done: Bool, ret: {}}}", returns.snowcat());
    }
    let fields: Vec<(String, Held)> = vars
        .iter()
        .map(|(name, held)| (name.clone(), held.clone()))
        .collect();
    format!(
        "{{done: Bool, ret: {}, vars: {}}}",
        returns.snowcat(),
        record_type(&fields)
    )
}

/// The state a body starts in: not returned, each parameter the argument the
/// operator's parameter of the same position names (`args`), and each local
/// its kind's start value, which the statement that declares it writes again.
fn start_state(
    returns: &Held,
    vars: &BTreeMap<String, Held>,
    params: &[(String, Held)],
    args: &[String],
) -> String {
    if vars.is_empty() {
        return format!("[done |-> FALSE, ret |-> {}]", returns.start());
    }
    let fields: Vec<String> = vars
        .iter()
        .map(|(name, held)| {
            let value = params
                .iter()
                .zip(args)
                .find(|((param, _), _)| param == name)
                .map_or_else(|| held.start(), |(_, arg)| arg.clone());
            format!("{name} |-> {value}")
        })
        .collect();
    format!(
        "[done |-> FALSE, ret |-> {}, vars |-> [{}]]",
        returns.start(),
        fields.join(", ")
    )
}

/// Whether a statement returns at some depth: the statements after it run
/// only where it did not.
fn may_return(stmt: &AlgorithmStmt) -> bool {
    match stmt {
        AlgorithmStmt::Return { .. } => true,
        AlgorithmStmt::If {
            then_body,
            else_body,
            ..
        } => then_body.iter().any(may_return) || else_body.iter().flatten().any(may_return),
        AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
            body.iter().any(may_return)
        }
        _ => false,
    }
}

/// One body, written: what its expressions are typed and read against, and
/// the names its definitions take.
struct Body<'b, 'c> {
    ctx: &'b TypeCtx<'c>,
    reading: Reading<'b>,
    /// The names the body declares, which an assignment may write.
    locals: &'b BTreeSet<String>,
    /// The kind the algorithm returns.
    returns: &'b Held,
    /// The type of the answer of a statement, as Snowcat writes it.
    answer_type: &'b str,
    prefix: &'b str,
    fresh: &'b mut usize,
    past_tlc: Vec<i128>,
    texts: BTreeSet<String>,
}

/// The names of a fold's definitions: its operator, its accumulator and its
/// pass.
struct Fold {
    pass: String,
    acc: String,
    turn: String,
}

impl Body<'_, '_> {
    /// The statements `stmts` run from the state `state` names, entered where
    /// `entry` is proven (docs/adr/0055): the answer of the last, or of the
    /// first that fails, or the state of the first that returned.
    fn block(
        &mut self,
        stmts: &[AlgorithmStmt],
        state: &str,
        entry: &Facts,
    ) -> Result<String, String> {
        let Some((first, rest)) = stmts.split_first() else {
            return Ok(format!("Ok({state})"));
        };
        let answer = self.statement(first, state, entry)?;
        if rest.is_empty() {
            return Ok(answer);
        }
        let after = narrowing::after_algorithm_statement(entry, first);
        let did = self.fresh("Did");
        let next = self.fresh("State");
        let rest = self.block(rest, &next, &after)?;
        let go_on = if may_return(first) {
            format!("IF {next}.done THEN {did} ELSE {rest}")
        } else {
            rest
        };
        Ok(format!(
            "(LET {did} == {answer} IN IF ~IsOk({did}) THEN {did} ELSE LET {next} == \
             ValueOf({did}) IN {go_on})"
        ))
    }

    /// The answer of `stmt` run from the state `state` names, where `proven`
    /// holds.
    fn statement(
        &mut self,
        stmt: &AlgorithmStmt,
        state: &str,
        proven: &Facts,
    ) -> Result<String, String> {
        match stmt {
            AlgorithmStmt::Var {
                name,
                init: Some(init),
                ..
            } => self.set(name, init, state, proven),
            // A buffer starts empty each time its declaration is reached.
            AlgorithmStmt::Var {
                name, init: None, ..
            } => {
                let start = self.held(name)?.start();
                Ok(format!("Ok([{state} EXCEPT !.vars.{name} = {start}])"))
            }
            AlgorithmStmt::Assign { target, expr, .. } => {
                let target = target.trim();
                if !self.locals.contains(target) {
                    return Err(unwritten(format!(
                        "an assignment to `{target}`, which is no local of the algorithm"
                    )));
                }
                self.set(target, expr, state, proven)
            }
            AlgorithmStmt::Append { target, expr, .. } => {
                self.append(target.trim(), expr, state, proven)
            }
            AlgorithmStmt::If {
                cond,
                then_body,
                else_body,
                ..
            } => {
                let chain = Chain::of(proven, &[cond.as_str()]);
                let condition = self.computed(cond, proven, Some(InferredType::Bool))?;
                let printed = self.print(&condition, state);
                let yes = self.block(then_body, state, &chain.block(0))?;
                let no = match else_body {
                    Some(else_body) => self.block(else_body, state, &chain.otherwise())?,
                    None => format!("Ok({state})"),
                };
                Ok(self
                    .sequence(vec![printed], |values| {
                        Printed::answered(format!("(IF {} THEN {yes} ELSE {no})", values[0]))
                    })
                    .text)
            }
            AlgorithmStmt::While {
                cond,
                body,
                max_iter,
                ..
            } => {
                let Some(max_iter) = max_iter else {
                    return Err(format!(
                        "the <sce:while cond=\"{}\"> states no max-iter, so no bound holds its \
                         passes (docs/adr/0169, D2)",
                        cond.trim()
                    ));
                };
                self.while_loop(cond, body, *max_iter, state, proven)
            }
            AlgorithmStmt::Foreach {
                item,
                source,
                key,
                body,
                ..
            } => {
                if let Some(key) = key {
                    return Err(unwritten(format!(
                        "the key `{}` of a walk over a map",
                        key.trim()
                    )));
                }
                self.foreach(item, source.trim(), body, state, proven)
            }
            AlgorithmStmt::Return {
                expr: Some(expr), ..
            } if self.returned_whole(expr.trim()) => Ok(format!(
                "Ok([{state} EXCEPT !.done = TRUE, !.ret = {state}.vars.{}])",
                expr.trim()
            )),
            AlgorithmStmt::Return {
                expr: Some(expr), ..
            } => {
                let returns = self.returns;
                let value = self.value(returns, expr, proven)?;
                let printed = self.print(&value, state);
                Ok(self
                    .sequence(vec![printed], |values| {
                        Printed::value(format!(
                            "[{state} EXCEPT !.done = TRUE, !.ret = {}]",
                            values[0]
                        ))
                    })
                    .as_answer())
            }
            AlgorithmStmt::Return { expr: None, .. } => {
                Err(unwritten("a return of no value".to_string()))
            }
            AlgorithmStmt::Require { cond, .. } => {
                let condition = self.computed(cond, proven, Some(InferredType::Bool))?;
                let printed = self.print(&condition, state);
                Ok(self
                    .sequence(vec![printed], |values| {
                        Printed::answered(format!(
                            "(IF {} THEN Ok({state}) ELSE Fail(Precondition))",
                            values[0]
                        ))
                    })
                    .text)
            }
            AlgorithmStmt::RecordVar { name, .. } | AlgorithmStmt::RecordFromCall { name, .. } => {
                Err(unwritten(format!("the record local `{name}`")))
            }
            AlgorithmStmt::UnionVar { name, .. } | AlgorithmStmt::UnionCopied { name, .. } => {
                Err(unwritten(format!("the union local `{name}`")))
            }
            AlgorithmStmt::Put { target, .. }
            | AlgorithmStmt::Remove { target, .. }
            | AlgorithmStmt::Clear { target, .. } => {
                Err(unwritten(format!("a write of the map `{}`", target.trim())))
            }
            AlgorithmStmt::Call { target, .. } => Err(unwritten(format!(
                "the <sce:call target=\"{}\">",
                target.trim()
            ))),
        }
    }

    /// The local or parameter `name` given the value `text` computes.
    fn set(
        &mut self,
        name: &str,
        text: &str,
        state: &str,
        proven: &Facts,
    ) -> Result<String, String> {
        let held = self.held(name)?;
        let value = self.value(&held, text, proven)?;
        let printed = self.print(&value, state);
        Ok(self
            .sequence(vec![printed], |values| {
                Printed::value(format!("[{state} EXCEPT !.vars.{name} = {}]", values[0]))
            })
            .as_answer())
    }

    /// The byte or the bytes `text` computes appended to the byte string buffer
    /// `target`, which fails `capacity-exceeded` past its bound (Checked.tla's
    /// `Appended`).
    fn append(
        &mut self,
        target: &str,
        text: &str,
        state: &str,
        proven: &Facts,
    ) -> Result<String, String> {
        let bound = match self.reading.variables.get(target) {
            Some(Held::Bytes { bound }) if self.locals.contains(target) => *bound,
            _ => {
                return Err(unwritten(format!(
                    "<sce:append target=\"{target}\">, an append to a buffer that holds no byte \
                     string"
                )))
            }
        };
        let rhs = self.typed(text, proven, None)?.ty;
        let (value, whole) = if matches!(rhs, InferredType::Bytes | InferredType::BytesBuffer) {
            (self.computed(text, proven, None)?, true)
        } else if matches!(rhs, InferredType::Str | InferredType::TextBuffer) {
            return Err(unwritten(format!(
                "<sce:append target=\"{target}\">, a text appended as its UTF-8 bytes"
            )));
        } else {
            (self.value(&Held::Integer(BYTE), text, proven)?, false)
        };
        let printed = self.print(&value, state);
        let appended = self.sequence(vec![printed], |values| {
            let tail = if whole {
                values[0].clone()
            } else {
                format!("<<{}>>", values[0])
            };
            Printed::answered(format!("Appended({bound}, {state}.vars.{target}, {tail})"))
        });
        Ok(self
            .sequence(vec![appended], |values| {
                Printed::value(format!("[{state} EXCEPT !.vars.{target} = {}]", values[0]))
            })
            .as_answer())
    }

    /// A `<sce:while>` of at most `max_iter` passes: a fold of one pass more,
    /// each pass reading the condition where the passes before it left the
    /// state, ending where it is false, where a pass fails or returns, and
    /// failing `loop-passes` where it still holds after `max_iter` passes.
    fn while_loop(
        &mut self,
        cond: &str,
        body: &[AlgorithmStmt],
        max_iter: u32,
        state: &str,
        proven: &Facts,
    ) -> Result<String, String> {
        let turn_facts = narrowing::loop_entry(proven, body);
        let body_facts = turn_facts.and(&narrowing::proves_written(cond, true));
        let fold = self.fold();
        let now = self.fresh("Now");
        let ran = self.fresh("Ran");
        let condition = self.computed(cond, &turn_facts, Some(InferredType::Bool))?;
        let printed = self.print(&condition, &now);
        let ran_body = self.block(body, &now, &body_facts)?;
        let Fold { acc, turn, .. } = &fold;
        let step = self.decided(
            printed,
            |failed| {
                format!(
                    "[at |-> IF IsFail({failed}) THEN Fail(FailureOf({failed})) ELSE Beyond, \
                     going |-> FALSE]"
                )
            },
            |holds| {
                format!(
                    "IF ~({holds}) THEN [at |-> {acc}.at, going |-> FALSE] ELSE IF {turn} > \
                     {max_iter} THEN [at |-> Fail(LoopPasses), going |-> FALSE] ELSE LET {ran} \
                     == {ran_body} IN [at |-> {ran}, going |-> IF IsOk({ran}) THEN \
                     ~ValueOf({ran}).done ELSE FALSE]"
                )
            },
        );
        let step = format!("LET {now} == ValueOf({acc}.at) IN {step}");
        Ok(self.folded(&fold, &step, "", u64::from(max_iter) + 1, state))
    }

    /// A `<sce:foreach>` over the byte string `source` holds when it starts: a
    /// fold of as many passes as its bound, each binding `item` to the next byte
    /// and running the body, ending past its last byte and where a pass fails
    /// or returns.
    fn foreach(
        &mut self,
        item: &str,
        source: &str,
        body: &[AlgorithmStmt],
        state: &str,
        proven: &Facts,
    ) -> Result<String, String> {
        let bound = match self.reading.variables.get(source) {
            Some(Held::Bytes { bound }) if *bound != UNSTATED => *bound,
            Some(Held::Bytes { .. }) => {
                return Err(format!(
                    "the <sce:foreach in=\"{source}\"> walks a parameter that states no bound, so \
                     no bound holds its passes"
                ))
            }
            _ => {
                return Err(unwritten(format!(
                    "<sce:foreach in=\"{source}\">, a walk over a value that is no byte string"
                )))
            }
        };
        if bound == 0 {
            return Ok(format!("Ok({state})"));
        }
        let facts = narrowing::loop_entry(proven, body);
        let walked = self.fresh("Walked");
        let fold = self.fold();
        let now = self.fresh("Now");
        let ran = self.fresh("Ran");
        let ran_body = self.block(body, &now, &facts)?;
        let Fold { acc, turn, .. } = &fold;
        let step = format!(
            "IF {turn} > Len({walked}) THEN [at |-> {acc}.at, going |-> FALSE] ELSE LET {now} == \
             [ValueOf({acc}.at) EXCEPT !.vars.{item} = {walked}[{turn}]]\n            {ran} == \
             {ran_body}\n            IN [at |-> {ran}, going |-> IF IsOk({ran}) THEN \
             ~ValueOf({ran}).done ELSE FALSE]"
        );
        let before = format!("{walked} == {state}.vars.{source}\n        ");
        Ok(self.folded(&fold, &step, &before, u64::from(bound), state))
    }

    /// The names a fold's definitions take, each a fresh one.
    fn fold(&mut self) -> Fold {
        Fold {
            pass: self.fresh("Loop"),
            acc: self.fresh("Acc"),
            turn: self.fresh("Turn"),
        }
    }

    /// The fold of `passes` passes of `step` (Apalache's `Repeat`), the
    /// operator `fold` names of the accumulator and the pass, from 1, started at
    /// the state `state` names: the answer the last pass that ran left. Each
    /// pass after the one that ended the loop leaves the accumulator as it was.
    /// `before` is the definitions the fold reads beside it.
    fn folded(&self, fold: &Fold, step: &str, before: &str, passes: u64, state: &str) -> String {
        let Fold { pass, acc, turn } = fold;
        let accumulator = format!("{{at: {}, going: Bool}}", self.answer_type);
        format!(
            "(LET {before}\\* @type: ({accumulator}, Int) => {accumulator};\n        \
             {pass}({acc}, {turn}) == IF ~{acc}.going THEN {acc} ELSE {step}\n    \
             IN Repeat({pass}, {passes}, [at |-> Ok({state}), going |-> TRUE]).at)"
        )
    }

    /// `printed`'s value given to `then`: where it is an answer, bound by a
    /// `LET` of its own, `then` of its value where it is `Ok` and `failed` of the
    /// name it is bound to where it is not.
    fn decided(
        &mut self,
        printed: Printed,
        failed: impl FnOnce(&str) -> String,
        then: impl FnOnce(&str) -> String,
    ) -> String {
        if !printed.answer {
            return then(&printed.text);
        }
        let name = self.fresh("Answer");
        format!(
            "(LET {name} == {} IN IF IsOk({name}) THEN {} ELSE {})",
            printed.text,
            then(&format!("ValueOf({name})")),
            failed(&name)
        )
    }

    /// Whether a `<sce:return>` of `name` hands back what `name` holds whole,
    /// by name and never judged as an expression, as every lane's lowering
    /// returns it (`static_js_algorithm`'s `whole_values`, SCE_FORGE.md
    /// section 4.12): a byte string, a text, a record or a union a parameter or
    /// a local holds, a buffer the body builds among them.
    fn returned_whole(&self, name: &str) -> bool {
        matches!(
            self.reading.variables.get(name),
            Some(Held::Bytes { .. } | Held::Text { .. } | Held::Record { .. } | Held::Union { .. })
        )
    }

    /// The kind the local or parameter `name` holds.
    fn held(&self, name: &str) -> Result<Held, String> {
        self.reading
            .variables
            .get(name)
            .cloned()
            .ok_or_else(|| format!("`{name}` is no parameter or local of the algorithm"))
    }

    /// `text` typed where `proven` holds, judged against `expected` where the
    /// place it lands in declares it.
    fn typed(
        &self,
        text: &str,
        proven: &Facts,
        expected: Option<InferredType>,
    ) -> Result<TypedExpr, String> {
        let proving;
        let ctx = if proven.is_empty() {
            self.ctx
        } else {
            proving = self.ctx.proving(proven.clone());
            &proving
        };
        match expected {
            Some(ty) => expr::judged(text, ctx, Expected::Slot(ty)),
            None => expr::resolve(text, ctx),
        }
        .map_err(|refusal| format!("`{}`: {refusal}", text.trim()))
    }

    /// What `text` computes, typed where `proven` holds.
    fn computed(
        &mut self,
        text: &str,
        proven: &Facts,
        expected: Option<InferredType>,
    ) -> Result<Computation, String> {
        let tree = self.typed(text, proven, expected)?;
        let value = static_terms::computation(&tree, &self.reading).map_err(|untranslated| {
            let why = match untranslated {
                Untranslated::Real => {
                    "it computes a binary floating number, which the model holds no form of"
                        .to_string()
                }
                Untranslated::Input(id) => format!("`{id}` is no value of the algorithm"),
                Untranslated::Instant => {
                    "it reads the turn's instant, which no algorithm reads".to_string()
                }
                Untranslated::Why(why) => why,
            };
            format!("`{}`: {why}", text.trim())
        })?;
        value.literals_past_tlc(&mut self.past_tlc);
        value.text_literals(&mut self.texts);
        Ok(value)
    }

    /// What `text` computes as a value of the place of kind `held` it lands
    /// in ([`fitted_value`]). A byte string and a text are read as they are,
    /// as a buffer returned by name is, and held to the place's bound.
    fn value(&mut self, held: &Held, text: &str, proven: &Facts) -> Result<Computation, String> {
        let expected = match held {
            Held::Bytes { .. } | Held::Text { .. } => None,
            _ => held.inferred(),
        };
        let value = self.computed(text, proven, expected)?;
        let kind = value.held(&self.reading);
        let ty = value.snowcat(&self.reading);
        fitted_value(held, &value, kind.as_ref(), &ty)
            .ok_or_else(|| format!("`{}` is no {}", text.trim(), held.word()))
    }

    /// `computation` written over the state `state` names.
    fn print(&mut self, computation: &Computation, state: &str) -> Printed {
        let data = format!("{state}.vars");
        Printer::new(self.prefix, &mut *self.fresh).print(
            computation,
            At {
                data: &data,
                conf: NO_CONFIGURATION,
            },
        )
    }

    /// [`Printer::sequence`], each name it defines a fresh one.
    fn sequence(
        &mut self,
        parts: Vec<Printed>,
        finish: impl FnOnce(&[String]) -> Printed,
    ) -> Printed {
        Printer::new(self.prefix, &mut *self.fresh).sequence(parts, finish)
    }

    /// A name no other definition of the module takes.
    fn fresh(&mut self, what: &str) -> String {
        Printer::new(self.prefix, &mut *self.fresh).fresh(what)
    }
}
