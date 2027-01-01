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
//! bounded fold (Values.tla's `RepeatStrict`) of at most one pass more than
//! its `max-iter`, the pass past it failing `loop-passes` (docs/adr/0169,
//! D2), and a `<sce:foreach>` over a byte string, or over a list or a map a
//! parameter takes, a fold over the sequence the value is when the walk starts
//! (Values.tla's `FoldSeqLeftStrict`), as long as that value is, a map's
//! entries in the order their keys were first put: a walk's passes are the
//! value's elements, as every lane's walk takes them, and the bound of its type
//! is what a static bound of the walk reads (docs/adr/0169, D2.5), never how
//! many passes the model makes. A record
//! local is the record its `<sce:set>` children build or a call answers, and a
//! text field of one is written as every lane's route judges the write. A
//! constant (`<sce:const>`) is a definition of the value the build folds it
//! to, the one evaluator every lane's constant is folded by. No operator is
//! recursive, and no fold is of a set.
//!
//! What has no translation is refused by name, never approximated: the
//! refusal is the reason a call of the algorithm gives where it is written
//! (`static_terms::computation`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::attribute_spelling::AttributeSpelling;
use crate::forge::const_fold::{self, ConstSite, ConstValue};
use crate::forge::expr::{self, Expected, TypedExpr};
use crate::forge::generator::{
    import_type_scope, judge_text_write, judge_whole_list_call, whole_list_call, AlgorithmTypes,
    ImportContext, RecordField, RecordImport, TextRefusal, TextSource, WholeListCall,
    TEXT_WRITE_SOURCES,
};
use crate::forge::model::{
    AlgorithmBinding, AlgorithmConstType, AlgorithmModel, AlgorithmStmt, AlgorithmValueType,
    EnumModel, ForgeDocument, ForgeImport, ForgeKind, RecordFieldInit, SceType,
};
use crate::forge::narrowing::{self, Chain, Facts};
use crate::forge::static_js::{read_algorithm, ReadAlgorithm};
use crate::forge::static_js_algorithm::{self, Imports};
use crate::forge::types::{InferredType, TypeCtx};
use crate::forge::value_type::{MapOrder, TypeOf, TypeScope};
use crate::model::SCXMLModel;

use super::document_model::{fitted_value, is_tla_identifier, record_type, Held, TlaForm, Width};
use super::static_terms::{
    self, At, Computation, Local, Locals, Printed, Printer, Reading, Untranslated,
};
use super::text_forms::{Summaries, Summary};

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
    /// Whether a body joins a text that is no literal ([`Computation::joins`]).
    pub joins: bool,
    /// What each body applies and writes, by the operator it is written as,
    /// which the tables of the normal forms are read from
    /// ([`super::text_forms`]).
    pub summaries: Summaries,
}

/// Why a parameter that states no bound has no form: every lane refuses it
/// where the document is read, so no argument's bound is known to the call.
const UNBOUNDED_PARAMETER: &str = "a parameter that states no bound, which every lane refuses \
     where the document is read (algorithm/param-unbounded, docs/adr/0169, D2.4)";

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
        let resolved =
            Imports::resolve(&m.name, imports, dir, &m.name).map_err(|e| e.error.to_string())?;
        static_js_algorithm::judge(m, &resolved).map_err(|e| e.to_string())?;
        let constants = self.constants(m, resolved.contexts())?;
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
        // The schema of each record parameter, local and loop item of the
        // body, by its name, as every lane's route reads a write to a text
        // field of one ([`Body::text_written`]).
        let text_records: BTreeMap<String, &RecordImport> = types
            .records
            .iter()
            .map(|&(name, _, record)| (name.to_string(), record))
            .collect();

        let Some(return_type) = &m.signature.return_type else {
            return Err(unwritten("a return of no value".to_string()));
        };
        let returns = built_kind(return_type, &scope, m.signature.returns_max_size())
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
        let mut records: BTreeSet<String> = BTreeSet::new();
        let mut lists: BTreeMap<String, AlgorithmValueType> = BTreeMap::new();
        // The locals a walk binds, whose texts the tables of the forms do not
        // trace.
        let mut walked: BTreeSet<String> = BTreeSet::new();
        for binding in m.body_bindings() {
            let (name, held) = match binding {
                AlgorithmBinding::Local { name, sce_type } => {
                    let held = built_kind(sce_type, &scope, None).map_err(|why| {
                        format!("the local `{name}` of type `{}`: {why}", sce_type.as_attr())
                    })?;
                    if held.is_collection() {
                        lists.insert(name.to_string(), sce_type.clone());
                    }
                    (name, held)
                }
                AlgorithmBinding::ForeachItem { name, source } => {
                    walked.insert(name.to_string());
                    match vars.get(source.trim()) {
                        Some(Held::Bytes { .. }) => (name, Held::Integer(BYTE)),
                        Some(Held::List { elem, .. }) => (name, (**elem).clone()),
                        Some(Held::Map { value, .. }) => (name, (**value).clone()),
                        _ => return Err(unwalked(name, source)),
                    }
                }
                AlgorithmBinding::ForeachKey { name, source } => {
                    walked.insert(name.to_string());
                    match vars.get(source.trim()) {
                        Some(Held::Map { key, .. }) => (name, (**key).clone()),
                        _ => return Err(unkeyed(name, source)),
                    }
                }
                AlgorithmBinding::RecordLocal { name, alias } => {
                    let record = TypeOf::Record {
                        alias: alias.to_string(),
                    };
                    let held = kind_of(&record, &scope).map_err(|why| {
                        format!("the record local `{name}` of type `record:{alias}`: {why}")
                    })?;
                    records.insert(name.to_string());
                    (name, held)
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
                viewed: &static_terms::NO_VIEWS,
                inputs: &[],
                payload: None,
                origin: None,
                states: &states,
                enums: &enums,
                types: &scope,
                algorithms: &callees,
                locals: &constants.read,
                state: static_terms::NO_STATE_CALLS,
            },
            locals: &locals,
            records: &records,
            text_records: &text_records,
            lists: &lists,
            imports: contexts,
            returns: &returns,
            answer_type: &answer_type,
            prefix: self.prefix,
            fresh: &mut *self.fresh,
            past_tlc: Vec::new(),
            texts: BTreeSet::new(),
            joins: false,
            summary: Summary {
                name: m.name.clone(),
                params: params.iter().map(|(name, _)| name.clone()).collect(),
                untraced: walked,
                ..Summary::default()
            },
        };
        let answer = body.block(&m.body, &start_name, &Facts::none())?;
        let (past_tlc, texts, joins, summary) =
            (body.past_tlc, body.texts, body.joins, body.summary);

        let operator = format!("{}Algorithm_{symbol}", self.prefix);
        let head = if args.is_empty() {
            operator.clone()
        } else {
            format!("{operator}({})", args.join(", "))
        };
        let taken: Vec<String> = params.iter().map(|(_, held)| held.snowcat()).collect();
        let gives = format!("Ok({}) | Fail(Str) | Beyond(UNIT)", returns.snowcat());
        // A body that ends where no path reaches (docs/adr/0092, section 6.1
        // item 4, [`crate::forge::algorithm_end::ends_unreached`]) answers no
        // value past its last statement: the judge proved no run gets there,
        // where every lane stops, and the operator withholds the step there
        // (`Beyond`) rather than answer the start's `ret`, which no lane
        // computes.
        let value = if crate::forge::algorithm_end::ends_unreached(m) {
            format!("(IF ValueOf({end}).done THEN Ok(ValueOf({end}).ret) ELSE Beyond)")
        } else {
            format!("Ok(ValueOf({end}).ret)")
        };
        self.written.text.push_str(&constants.text);
        self.written.past_tlc.extend(constants.past_tlc);
        self.written.text.push_str(&format!(
            "\\* The algorithm `{}` (docs/adr/0156, D17): what each lane's function\n\
             \\* answers of the same arguments, its value or its failure.\n\
             \\* @type: ({}) => {gives};\n\
             {head} ==\n    \
             LET {start_name} == {start}\n        \
             {end} == {answer}\n    \
             IN IF IsOk({end}) THEN {value} ELSE IF IsFail({end}) \
             THEN Fail(FailureOf({end})) ELSE Beyond\n\n",
            m.name,
            taken.join(", "),
        ));
        self.written.past_tlc.extend(past_tlc);
        self.written.texts.extend(texts);
        self.written.joins |= joins;
        self.written.summaries.insert(operator.clone(), summary);
        Ok(Callee { operator, returns })
    }

    /// A name no other definition of the module takes.
    fn fresh(&mut self, what: &str) -> String {
        Printer::new(self.prefix, &mut *self.fresh).fresh(what)
    }

    /// The constants of `m` (`<sce:const>`), each the value the build folds
    /// it to ([`const_fold`]), the one evaluator every backend's constant and
    /// the Interpreter's are folded by, so the value is the one every lane
    /// holds: a scalar its value, and a table the sequence of its elements,
    /// read by index as a list is (`ElementAt`, `out-of-range` outside it).
    /// Each is written as a definition of its own and read in the body as that
    /// definition ([`Local`]); none is a value of the body's state, since no
    /// statement writes one. A decimal is its coefficient at its type's scale
    /// (docs/adr/0162, D13), computed with the rounding modes `imports` names.
    /// A constant of a binary floating number has no
    /// form here, as a value of its type has none, and a fold that fails
    /// refuses the algorithm by the words it refuses the build by.
    fn constants(
        &mut self,
        m: &AlgorithmModel,
        imports: &[ImportContext],
    ) -> Result<Constants, String> {
        let mut budget = const_fold::Budget::default();
        let mut constants = Constants::default();
        for constant in &m.consts {
            let name = constant.name.as_str();
            let site = ConstSite {
                algorithm: &m.name,
                const_name: name,
            };
            let (held, values) = match (&constant.sce_type, &constant.fold, &constant.init) {
                (AlgorithmConstType::Array { elem, len }, Some(fold), None) => {
                    let elem = constant_kind(name, elem)?;
                    let values = const_fold::evaluate_fold(fold, &mut budget, site)
                        .map_err(|e| e.to_string())?
                        .into_iter()
                        .map(|value| folded_term(value).ok_or_else(|| real_constant(name)))
                        .collect::<Result<Vec<_>, String>>()?;
                    if u32::try_from(values.len()).ok() != Some(*len) {
                        return Err(format!(
                            "the constant `{name}`, whose fold gives {} elements where it \
                             declares {len}",
                            values.len()
                        ));
                    }
                    let held = Held::List {
                        elem: Box::new(elem),
                        least: 0,
                        bound: *len,
                    };
                    (held, values)
                }
                (AlgorithmConstType::Scalar(ty), None, Some(init)) => {
                    let held = constant_kind(name, ty)?;
                    let value = const_fold::evaluate_scalar_init(init, ty, site)
                        .map_err(|e| e.to_string())?;
                    let folded = folded_term(value).ok_or_else(|| real_constant(name))?;
                    (held, vec![folded])
                }
                (AlgorithmConstType::Decimal { decimal }, None, Some(init)) => {
                    let coefficient = const_fold::evaluate_decimal_init(
                        init,
                        constant.init_spelling.as_ref(),
                        *decimal,
                        imports,
                        site,
                    )
                    .map_err(|e| e.to_string())?;
                    (Held::Decimal(*decimal), vec![integer_term(coefficient)])
                }
                _ => {
                    return Err(format!(
                        "the constant `{name}`, which is neither a fold nor a scalar"
                    ))
                }
            };
            let mut terms = Vec::with_capacity(values.len());
            for (term, integer) in values {
                if let Some(n) = integer.filter(|n| i32::try_from(*n).is_err()) {
                    constants.past_tlc.push(n);
                }
                terms.push(term);
            }
            let value = match held {
                Held::List { .. } => format!("<<{}>>", terms.join(", ")),
                _ => terms.join(""),
            };
            let term = self.fresh("Const");
            constants.text.push_str(&format!(
                "\\* The constant `{name}` of the algorithm `{}`: the value the build folds\n\
                 \\* it to, which every lane holds.\n\
                 \\* @type: {};\n\
                 {term} == {value}\n\n",
                m.name,
                held.snowcat(),
            ));
            constants
                .read
                .insert(name.to_string(), Local { term, held });
        }
        Ok(constants)
    }
}

/// The constants of an algorithm, written ([`Translator::constants`]): each
/// by its name as the body reads it, the definitions that hold them, and each
/// integer among their values TLC cannot hold
/// ([`Computation::literals_past_tlc`]).
#[derive(Default)]
struct Constants {
    read: Locals,
    text: String,
    past_tlc: Vec<i128>,
}

/// What a constant `name` of the scalar type `ty`, or an element of a table
/// of it, holds: an integer of its width or a boolean, the values the build
/// folds a constant to.
fn constant_kind(name: &str, ty: &SceType) -> Result<Held, String> {
    if let Some(width) = Width::of_scalar(ty) {
        return Ok(Held::Integer(width));
    }
    match ty {
        SceType::Bool => Ok(Held::Boolean),
        SceType::Float32 | SceType::Float64 => Err(real_constant(name)),
        _ => Err(format!(
            "the constant `{name}`, of a type no constant the build folds holds"
        )),
    }
}

/// Why a constant of a binary floating number has no form here.
fn real_constant(name: &str) -> String {
    format!("the constant `{name}`, a binary floating number, which the model holds no form of")
}

/// A value the build folded a constant to, as TLA+ writes it, with the
/// integer it is where it is one; none for a binary floating number.
fn folded_term(value: ConstValue) -> Option<FoldedTerm> {
    let integer = match value {
        ConstValue::U8(v) => i128::from(v),
        ConstValue::U16(v) => i128::from(v),
        ConstValue::U32(v) => i128::from(v),
        ConstValue::U64(v) => i128::from(v),
        ConstValue::I8(v) => i128::from(v),
        ConstValue::I16(v) => i128::from(v),
        ConstValue::I32(v) => i128::from(v),
        ConstValue::I64(v) => i128::from(v),
        ConstValue::Bool(v) => return Some((if v { "TRUE" } else { "FALSE" }.to_string(), None)),
        ConstValue::F32(_) | ConstValue::F64(_) => return None,
    };
    Some(integer_term(integer))
}

/// What a constant is folded to as TLA+ writes it, with the integer it is where
/// it is one.
type FoldedTerm = (String, Option<i128>);

/// The integer `n` as TLA+ writes it, with itself.
fn integer_term(n: i128) -> FoldedTerm {
    (n.to_string(), Some(n))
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
/// a set are held whole by a document's `<data>`; in a body, a list a
/// parameter takes is read and walked, and so is a map one takes
/// ([`parameter_kind`]), and a list a local or the return holds is built
/// ([`built_kind`]), none of them inside another value.
fn kind_of(ty: &AlgorithmValueType, scope: &TypeScope) -> Result<Held, String> {
    if let Some(kind) = collection_named(ty) {
        return Err(unwritten(kind.to_string()));
    }
    let held = static_terms::held(ty, scope).map_err(static_terms::unheld_words)?;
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

/// What a parameter of `ty` holds: a list the sequence of its elements, a
/// view of its argument no statement of the body writes (SCE_FORGE.md section
/// 4.12), and a map the sequence of its entries in the order their keys were
/// first put (docs/adr/0108, D1 and D2), which the body reads and no statement
/// of it writes, each of the bound its type states, which every argument is
/// held to (docs/adr/0169, D2.4); every other type holds what a value of it
/// holds, a text and a byte string of the bound they state among them. A text,
/// a byte string, a list or a map that states no bound is refused
/// ([`UNBOUNDED_PARAMETER`]).
fn parameter_kind(ty: &AlgorithmValueType, scope: &TypeScope) -> Result<Held, String> {
    match ty {
        TypeOf::Bytes { max: None } | TypeOf::Text { max: None } | TypeOf::Regexp { max: None } => {
            Err(UNBOUNDED_PARAMETER.to_string())
        }
        TypeOf::Map {
            key,
            value,
            max,
            order,
            // How a key is found is nothing the model holds (docs/adr/0263).
            lookup: _,
        } => {
            if let MapOrder::By(_) = order {
                return Err(unwritten(
                    "a map walked in the order of a comparison (docs/adr/0207, D1)".to_string(),
                ));
            }
            let bound = match max {
                Some(bound) if bound.expr.is_none() => bound.max,
                Some(_) => return Err(unwritten("a map of a bound parameter".to_string())),
                None => return Err(UNBOUNDED_PARAMETER.to_string()),
            };
            Ok(Held::Map {
                key: Box::new(parameter_kind(key, scope)?),
                value: Box::new(kind_of(value, scope)?),
                bound,
            })
        }
        TypeOf::List { elem, max } => {
            let bound = match max {
                Some(bound) if bound.expr.is_none() && bound.min == 0 => bound.max,
                Some(_) => {
                    return Err(unwritten(
                        "a list of a bound parameter or of a lower count".to_string(),
                    ))
                }
                None => return Err(UNBOUNDED_PARAMETER.to_string()),
            };
            Ok(Held::List {
                elem: Box::new(kind_of(elem, scope)?),
                least: 0,
                bound,
            })
        }
        _ => kind_of(ty, scope),
    }
}

/// What a local or the return of a body of `ty` holds: a list the sequence of
/// its elements, of the bound it states, or, for a return that states none,
/// of the bound its `returns-max-size` gives (`returned`), which the body's
/// statements build (an append, a list taken whole from a call, SCE_FORGE.md
/// section 4.12) and never past that bound; every other type what
/// [`kind_of`] holds.
fn built_kind(
    ty: &AlgorithmValueType,
    scope: &TypeScope,
    returned: Option<u32>,
) -> Result<Held, String> {
    let TypeOf::List { elem, max } = ty else {
        return kind_of(ty, scope);
    };
    let bound = match (max, returned) {
        (Some(bound), _) if bound.expr.is_none() && bound.min == 0 => bound.max,
        (None, Some(bound)) => bound,
        _ => {
            return Err(unwritten(
                "a list of a bound parameter, of a lower count or of no bound".to_string(),
            ))
        }
    };
    Ok(Held::List {
        elem: Box::new(kind_of(elem, scope)?),
        least: 0,
        bound,
    })
}

/// Why the `<sce:foreach item in>` of `item` over `source` has no fold: what
/// it walks is no byte string and no list or map a parameter takes.
fn unwalked(item: &str, source: &str) -> String {
    unwritten(format!(
        "<sce:foreach item=\"{item}\" in=\"{source}\">, a walk over a value that is no byte \
         string and no list or map a parameter takes"
    ))
}

/// Why the key `key` of a `<sce:foreach>` over `source` is bound to nothing:
/// what it walks is no map a parameter takes, the one walk whose passes have a
/// key.
fn unkeyed(key: &str, source: &str) -> String {
    unwritten(format!(
        "the key `{key}` of a walk over `{source}`, a value that is no map a parameter takes"
    ))
}

/// What each pass of a walk over a sequence binds of the value it takes
/// (`turn`): the element of a list, or the value of an entry of a map,
/// `<<key, value>>` (Map.tla), and its key where the walk names one.
enum Pass<'p> {
    Element(&'p str),
    Entry { item: &'p str, key: Option<&'p str> },
}

impl Pass<'_> {
    /// The `EXCEPT` clauses that bind the pass's names to `turn`.
    fn bound(&self, turn: &str) -> String {
        match self {
            Pass::Element(item) => format!("!.vars.{item} = {turn}"),
            Pass::Entry { item, key: None } => format!("!.vars.{item} = {turn}[2]"),
            Pass::Entry {
                item,
                key: Some(key),
            } => format!("!.vars.{item} = {turn}[2], !.vars.{key} = {turn}[1]"),
        }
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
    /// The record locals among them, a field of which an assignment may
    /// write.
    records: &'b BTreeSet<String>,
    /// The schema of each record parameter, local and loop item, by its
    /// name: what a write to a text field of one is judged by
    /// ([`Self::text_written`]).
    text_records: &'b BTreeMap<String, &'b RecordImport>,
    /// The list locals among them, by the type each declares, which a list
    /// taken whole from a call is held to ([`Body::taken_whole`]).
    lists: &'b BTreeMap<String, AlgorithmValueType>,
    /// The imports of the algorithm, resolved as every lane resolves them: the
    /// callee of a list taken whole and its slots.
    imports: &'b [ImportContext],
    /// The kind the algorithm returns.
    returns: &'b Held,
    /// The type of the answer of a statement, as Snowcat writes it.
    answer_type: &'b str,
    prefix: &'b str,
    fresh: &'b mut usize,
    past_tlc: Vec<i128>,
    texts: BTreeSet<String>,
    joins: bool,
    /// What the body applies and writes ([`super::text_forms`]).
    summary: Summary,
}

/// The names of a fold's definitions: its operator, its accumulator and its
/// pass.
struct Fold {
    pass: String,
    acc: String,
    turn: String,
}

impl<'b> Body<'b, '_> {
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
            AlgorithmStmt::Assign {
                target,
                expr,
                expr_spelling,
                ..
            } => {
                let target = target.trim();
                let (lists, imports) = (self.lists, self.imports);
                if let Some((declared, call)) =
                    lists.get(target).zip(whole_list_call(expr, imports))
                {
                    let rhs = (expr.as_str(), expr_spelling.as_ref());
                    return self.taken_whole(target, declared, &call, rhs, state, proven);
                }
                if self.locals.contains(target) {
                    return self.set(target, expr, state, proven);
                }
                match target.split_once('.') {
                    Some((record, field)) if self.records.contains(record) => {
                        self.set_field(record, field, expr, state, proven)
                    }
                    _ => Err(unwritten(format!(
                        "an assignment to `{target}`, which is no local of the algorithm and no \
                         field of a record local of it"
                    ))),
                }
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
                // A bound of bound parameters has its number in an instance
                // alone (docs/adr/0192, D4), and a generic is modelled as the
                // instances its imports make.
                if let Some(written) = max_iter.parameters() {
                    return Err(format!(
                        "the <sce:while cond=\"{}\"> states its max-iter as {written}, which only \
                         an instance of the generic gives a number (docs/adr/0192, D4)",
                        cond.trim()
                    ));
                }
                self.while_loop(cond, body, max_iter.max(), state, proven)
            }
            AlgorithmStmt::Foreach {
                item,
                source,
                key,
                body,
                ..
            } => {
                let key = key.as_deref().map(str::trim);
                self.foreach(item, key, source.trim(), body, state, proven)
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
            AlgorithmStmt::RecordVar { name, fields, .. } => {
                self.built(name, fields, state, proven)
            }
            // A record a call answers is held whole, as the call answers it.
            AlgorithmStmt::RecordFromCall { name, init, .. } => self.set(name, init, state, proven),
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
            AlgorithmStmt::Graph(decl) => {
                Err(unwritten(format!("the <sce:graph id=\"{}\">", decl.id)))
            }
            AlgorithmStmt::GraphSearch(search) => Err(unwritten(format!(
                "the <sce:{} graph=\"{}\">",
                search.search.element(),
                search.statement.graph.trim()
            ))),
            // docs/adr/0209, D2: a static statement stands only in a generic,
            // whose instance holds the statements its record makes in its
            // place, so no body read here holds one. One handed here is
            // refused by the words every lane refuses it by.
            AlgorithmStmt::Static(_) => {
                Err(crate::forge::model::NO_LANE_MEETS_A_STATIC_STATEMENT.to_string())
            }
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
        self.summary
            .writes
            .push((vec![name.to_string()], value.clone()));
        let printed = self.print(&value, state);
        Ok(self
            .sequence(vec![printed], |values| {
                Printed::value(format!("[{state} EXCEPT !.vars.{name} = {}]", values[0]))
            })
            .as_answer())
    }

    /// The list local `target`, of the declared type `declared`, given whole the
    /// list the call `call`, written `rhs`, returns (SCE_FORGE.md section
    /// 4.12, "Where a list crosses"), judged as every lane judges it
    /// ([`judge_whole_list_call`]): the answer of the operator the callee is
    /// written as, of its arguments, a failure of which ends the body. The list
    /// fits the local, its bound at most the local's, so it is held as it is
    /// answered.
    fn taken_whole(
        &mut self,
        target: &str,
        declared: &AlgorithmValueType,
        call: &WholeListCall<'_>,
        rhs: (&str, Option<&AttributeSpelling>),
        state: &str,
        proven: &Facts,
    ) -> Result<String, String> {
        judge_whole_list_call(call, (target, declared), self.ctx, rhs)
            .map_err(|refusal| refusal.to_string())?;
        let alias = call.imp.alias.as_str();
        let written = rhs.0.trim();
        let callee = match self.reading.algorithms.get(alias) {
            Some(Ok(callee)) => callee.clone(),
            Some(Err(reason)) => return Err(format!("`{written}`: a call of `{alias}`: {reason}")),
            None => {
                return Err(format!(
                    "`{written}`: `{alias}` is no algorithm the body imports"
                ))
            }
        };
        let slots =
            call.imp.record_slots.as_ref().ok_or_else(|| {
                format!("`{written}`: `{alias}` returns a list and has no signature")
            })?;
        // A list and a union are handed by the place that holds them, which no
        // slot types: a list is read as every lane lends it, through the one
        // judgment of a list argument (`expr::lent_list_argument`), a list
        // local the body builds among them. Every other argument is judged
        // against its parameter, as an argument of a call in an expression is.
        let mut args = Vec::with_capacity(call.args.len());
        for (arg, slot) in call.args.iter().zip(&slots.params) {
            let value = match slot.list() {
                Some(param) => self.lent_list(&arg.written, alias, param)?,
                None => {
                    let expected = slot.union().is_none().then(|| slot.inferred());
                    self.computed(&arg.written, proven, expected)?
                }
            };
            args.push(value);
        }
        let value = Computation::Call {
            operator: callee.operator,
            args,
            returns: callee.returns,
        };
        let printed = self.print(&value, state);
        Ok(self
            .sequence(vec![printed], |values| {
                Printed::value(format!("[{state} EXCEPT !.vars.{target} = {}]", values[0]))
            })
            .as_answer())
    }

    /// The record local `name` built whole from its `<sce:set>` children
    /// (SCE_FORGE.md section 4.12): each field of its schema, in the schema's
    /// order as every lane writes them, the value the `<sce:set>` of its name
    /// computes, held to the field's kind. The first that fails ends the
    /// body, and nothing is declared.
    fn built(
        &mut self,
        name: &str,
        sets: &[RecordFieldInit],
        state: &str,
        proven: &Facts,
    ) -> Result<String, String> {
        let Held::Record { fields, .. } = self.held(name)? else {
            return Err(format!("`{name}` is no record local of the algorithm"));
        };
        let mut built = Vec::with_capacity(fields.len());
        for (field, kind) in &fields {
            let Some(set) = sets.iter().find(|set| set.name == *field) else {
                return Err(format!(
                    "the record local `{name}` gives its field `{field}` no value"
                ));
            };
            let value = match self.text_field(name, field) {
                Some(dest) => self.text_written(dest, kind, &set.expr, proven)?,
                None => self.value(kind, &set.expr, proven)?,
            };
            built.push((field.clone(), value));
        }
        let record = Computation::Record(built);
        self.summary
            .writes
            .push((vec![name.to_string()], record.clone()));
        let printed = self.print(&record, state);
        Ok(self
            .sequence(vec![printed], |values| {
                Printed::value(format!("[{state} EXCEPT !.vars.{name} = {}]", values[0]))
            })
            .as_answer())
    }

    /// The field `field` of the record local `record` given the value `text`
    /// computes, held to the field's kind: the record with that field
    /// changed and every other as it was.
    fn set_field(
        &mut self,
        record: &str,
        field: &str,
        text: &str,
        state: &str,
        proven: &Facts,
    ) -> Result<String, String> {
        let kind = match self.held(record)? {
            Held::Record { fields, .. } => fields
                .into_iter()
                .find(|(name, _)| name == field)
                .map(|(_, kind)| kind),
            _ => None,
        };
        let Some(kind) = kind else {
            return Err(unwritten(format!(
                "an assignment to `{record}.{field}`, which is no field of the record local"
            )));
        };
        let value = match self.text_field(record, field) {
            Some(dest) => self.text_written(dest, &kind, text, proven)?,
            None => self.value(&kind, text, proven)?,
        };
        self.summary
            .writes
            .push((vec![record.to_string(), field.to_string()], value.clone()));
        let printed = self.print(&value, state);
        Ok(self
            .sequence(vec![printed], |values| {
                Printed::value(format!(
                    "[{state} EXCEPT !.vars.{record}.{field} = {}]",
                    values[0]
                ))
            })
            .as_answer())
    }

    /// The field `field` of the record `record` names, where it holds a text
    /// (`string[N]` or `optional<string[N]>`): a write to it is judged by
    /// the one rule every lane's route judges it by
    /// ([`Self::text_written`]). None for a field of any other type.
    fn text_field(&self, record: &str, field: &str) -> Option<&'b RecordField> {
        let records = self.text_records;
        records
            .get(record)
            .copied()
            .and_then(|schema| schema.field(field))
            .filter(|dest| dest.holds_text())
    }

    /// What `text` writes to the text field `dest` of a record, of the kind
    /// `held` (SCE_FORGE.md section 4.12): judged as every lane's route
    /// judges the write ([`judge_text_write`]), which reads a record's text
    /// field as the value written and as nothing else. A string literal is
    /// the text it spells, the text field of a record (`r.f`) its value, the
    /// present value of a record's `optional<string>` field (`r.f.value`,
    /// where a test proves it present) that value, and `null` the absent
    /// value of an optional field. Any other value is refused by the words
    /// the lanes refuse it by, and so is a text whose bound is past the
    /// field's.
    fn text_written(
        &mut self,
        dest: &RecordField,
        held: &Held,
        text: &str,
        proven: &Facts,
    ) -> Result<Computation, String> {
        let records = self.text_records;
        let imports = self.imports;
        let ctx = self.ctx;
        // A record the body names, and the element `xs[]` of a list of records
        // read at an index (SCE_FORGE.md §4.12), its schema the record of the
        // list's import, as every lane answers it.
        let record_of = move |name: &str| match name.strip_suffix(crate::forge::value_path::ELEMENT)
        {
            Some(list) => ctx.indexed_element_alias(list).and_then(|alias| {
                imports
                    .iter()
                    .find(|context| context.alias == alias)
                    .and_then(|context| context.record.as_ref())
            }),
            None => records.get(name).copied(),
        };
        let source = judge_text_write(text, dest, &record_of).map_err(|refusal| match refusal {
            TextRefusal::Unreadable(refusal) => format!("`{}`: {}", text.trim(), refusal.error),
            TextRefusal::Shape(what) => format!(
                "{what} written to the string field `{}` ({TEXT_WRITE_SOURCES})",
                dest.id
            ),
            TextRefusal::TooLong { held, what } => format!(
                "{what} of up to {held} bytes written to the string field `{}`, which holds at \
                 most {}",
                dest.id,
                dest.max_size.unwrap_or_default()
            ),
        })?;
        let field_of = |record: String, field: &RecordField| {
            Computation::Field(Box::new(Computation::Data(record)), field.id.clone())
        };
        let value = match source {
            TextSource::Absent => Computation::Absent,
            TextSource::Literal => self.computed(text, proven, None)?,
            // The field of the element read at an index is the expression it
            // is, the element of the sequence where the index puts it, which
            // fails `out-of-range` outside it as every lane's checked read
            // does (SCE_FORGE.md §4.12), typed where it stands as every lane
            // types the copy (`expr::resolve_lent_record_text`).
            TextSource::ElementField { .. } => self.lent_record_text(text, proven)?,
            TextSource::Field { record, field } => field_of(record, field),
            TextSource::PresentField { record, field } => {
                Computation::Value(Box::new(field_of(record, field)))
            }
        };
        let kind = value.held(&self.reading);
        let ty = value.snowcat(&self.reading);
        fitted_value(held, &value, kind.as_ref(), &ty)
            .ok_or_else(|| format!("`{}` is no {}", text.trim(), held.word()))
    }

    /// The byte or the bytes `text` computes appended to the byte string buffer
    /// `target`, which fails `capacity-exceeded` past its bound (Checked.tla's
    /// `Appended`); the element `text` computes appended to the list local
    /// `target` ([`Self::list_append`]).
    fn append(
        &mut self,
        target: &str,
        text: &str,
        state: &str,
        proven: &Facts,
    ) -> Result<String, String> {
        let bound = match self.reading.variables.get(target) {
            Some(Held::Bytes { bound }) if self.locals.contains(target) => *bound,
            Some(Held::List { elem, bound, .. }) if self.locals.contains(target) => {
                let (elem, bound) = ((**elem).clone(), *bound);
                return self.list_append(target, &elem, bound, text, state, proven);
            }
            _ => {
                return Err(unwritten(format!(
                    "<sce:append target=\"{target}\">, an append to a buffer that holds no byte \
                     string and no list"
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

    /// The value `text` computes, held to the kind `elem` of the elements of the
    /// list local `target`, appended to it (SCE_FORGE.md section 4.12), which
    /// fails `capacity-exceeded` where the list already holds `bound`
    /// (Checked.tla's `ListAppended`), as an append to a list `<data>` does.
    fn list_append(
        &mut self,
        target: &str,
        elem: &Held,
        bound: u32,
        text: &str,
        state: &str,
        proven: &Facts,
    ) -> Result<String, String> {
        let value = match elem {
            Held::Record { .. } | Held::Union { .. } => self.appended_whole(elem, text)?,
            _ => self.value(elem, text, proven)?,
        };
        let printed = self.print(&value, state);
        let appended = self.sequence(vec![printed], |values| {
            Printed::answered(format!(
                "ListAppended({bound}, {state}.vars.{target}, {})",
                values[0]
            ))
        });
        Ok(self
            .sequence(vec![appended], |values| {
                Printed::value(format!("[{state} EXCEPT !.vars.{target} = {}]", values[0]))
            })
            .as_answer())
    }

    /// The record or the union `text` names, appended whole to a list local of
    /// the kind `elem`: there is no record or union expression (SCE_FORGE.md
    /// section 4.12), so every lane appends one by the name that holds it, a
    /// parameter, a local or a loop's item, and never judges it as a value
    /// standing alone. The name is read as the place it is and held to the
    /// list's element.
    fn appended_whole(&mut self, elem: &Held, text: &str) -> Result<Computation, String> {
        let name = text.trim();
        let mut tree =
            expr::parse_to_ast(name).map_err(|refusal| format!("`{name}`: {refusal}"))?;
        if !matches!(tree.kind, expr::ExprKind::Ident(_)) {
            return Err(format!(
                "<sce:append> of `{name}`, which is no name that holds a {}",
                elem.word()
            ));
        }
        expr::infer_types(&mut tree, self.ctx);
        let value = self.computation_of(&tree, name)?;
        let kind = value.held(&self.reading);
        let ty = value.snowcat(&self.reading);
        fitted_value(elem, &value, kind.as_ref(), &ty)
            .ok_or_else(|| format!("`{name}` is no {}", elem.word()))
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

    /// A `<sce:foreach>` over the byte string, the list or the map `source`
    /// holds: a fold over the sequence it is when the walk starts (Values.tla's
    /// `FoldSeqLeftStrict`), a map's entries in the order their keys were first
    /// put (docs/adr/0108, D1), each pass binding what `walked` names to the
    /// next byte, element or entry, of the type `elem`, and running the body,
    /// a pass after one that failed or returned leaving the answer as it was.
    /// The sequence is read once, of the state the walk starts in, so a body
    /// that writes `source` walks on over the value it started with, as every
    /// lane walks it; the walk is as long as that value and needs no count of
    /// passes of its own, so its depth is the value's length and never the
    /// bound of its type.
    fn foreach_sequence(
        &mut self,
        walked: &Pass<'_>,
        source: &str,
        elem: &str,
        body: &[AlgorithmStmt],
        state: &str,
        proven: &Facts,
    ) -> Result<String, String> {
        let facts = narrowing::loop_entry(proven, body);
        let Fold { pass, acc, turn } = self.fold();
        let now = self.fresh("Now");
        let ran = self.fresh("Ran");
        let ran_body = self.block(body, &now, &facts)?;
        let accumulator = format!("{{at: {}, going: Bool}}", self.answer_type);
        let bound = walked.bound(&turn);
        Ok(format!(
            "(LET \\* @type: ({accumulator}, {elem}) => {accumulator};\n        \
             {pass}({acc}, {turn}) == IF ~{acc}.going THEN {acc} ELSE LET {now} == \
             [ValueOf({acc}.at) EXCEPT {bound}]\n            {ran} == \
             {ran_body}\n            IN [at |-> {ran}, going |-> IF IsOk({ran}) THEN \
             ~ValueOf({ran}).done ELSE FALSE]\n    \
             IN FoldSeqLeftStrict({pass}, [at |-> Ok({state}), going |-> TRUE], \
             {state}.vars.{source}).at)"
        ))
    }

    /// A `<sce:foreach>` over `source`: a walk over the byte string, the list
    /// or the map it holds ([`Self::foreach_sequence`]), binding `item` to each
    /// byte, element or entry's value in turn, and `key`, which names a walk
    /// over a map alone, to each entry's key.
    fn foreach(
        &mut self,
        item: &str,
        key: Option<&str>,
        source: &str,
        body: &[AlgorithmStmt],
        state: &str,
        proven: &Facts,
    ) -> Result<String, String> {
        let variable = self.reading.variables.get(source);
        if let Some(named) = key {
            if !matches!(variable, Some(Held::Map { .. })) {
                return Err(unkeyed(named, source));
            }
        }
        let (walked, elem) = match variable {
            Some(Held::Map {
                key: kind, value, ..
            }) => (
                Pass::Entry { item, key },
                format!("<<{}, {}>>", kind.snowcat(), value.snowcat()),
            ),
            Some(Held::Bytes { .. }) => (Pass::Element(item), Held::Integer(BYTE).snowcat()),
            Some(Held::List { elem, .. }) => (Pass::Element(item), elem.snowcat()),
            _ => return Err(unwalked(item, source)),
        };
        self.foreach_sequence(&walked, source, &elem, body, state, proven)
    }

    /// The names a fold's definitions take, each a fresh one.
    fn fold(&mut self) -> Fold {
        Fold {
            pass: self.fresh("Loop"),
            acc: self.fresh("Acc"),
            turn: self.fresh("Turn"),
        }
    }

    /// The fold of `passes` passes of `step` (Values.tla's `RepeatStrict`,
    /// a `<sce:while>`'s, whose passes are counted by its `max-iter`), the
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
             IN RepeatStrict({pass}, {passes}, [at |-> Ok({state}), going |-> TRUE]).at)"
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
    /// a local holds, and a list a local holds, a buffer the body builds among
    /// them.
    fn returned_whole(&self, name: &str) -> bool {
        match self.reading.variables.get(name) {
            Some(
                Held::Bytes { .. } | Held::Text { .. } | Held::Record { .. } | Held::Union { .. },
            ) => true,
            Some(Held::List { .. }) => self.locals.contains(name),
            _ => false,
        }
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
            // A record local copied whole from the element of a list of its
            // record at an index (SCE_FORGE.md §4.12), the one place an element
            // stands whole, is typed as every lane types the copy; any other
            // read at an index is typed as `resolve` types it.
            None if expr::reads_an_element_whole(text) => expr::resolve_element_copy(text, ctx),
            None => expr::resolve(text, ctx),
        }
        // docs/adr/0162, D5: an expression of decimals is read as the steps
        // that compute it, its value brought to the type of its place.
        .and_then(|tree| expr::settled(&tree, expected, text.trim()))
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
        self.computation_of(&tree, text)
    }

    /// The list `text` lends whole to the parameter of `callee` that takes the
    /// list `param`: the place that holds it, typed and judged as every lane
    /// lends it ([`expr::lent_list_argument`]).
    fn lent_list(
        &mut self,
        text: &str,
        callee: &str,
        param: &crate::forge::types::ListParam,
    ) -> Result<Computation, String> {
        let (tree, _) = expr::lent_list_argument(text, callee, param, self.ctx)
            .map_err(|refusal| format!("`{}`: {refusal}", text.trim()))?;
        self.computation_of(&tree, text)
    }

    /// The text field `text` reads of the element of a list of records at an
    /// index, copied whole into a record's text field, typed where `proven`
    /// holds as every lane types the copy: as a text that stands there whole
    /// (`expr::resolve_lent_record_text`), never as a value read alone.
    fn lent_record_text(&mut self, text: &str, proven: &Facts) -> Result<Computation, String> {
        let proving;
        let ctx = if proven.is_empty() {
            self.ctx
        } else {
            proving = self.ctx.proving(proven.clone());
            &proving
        };
        let tree = expr::resolve_lent_record_text(text, ctx)
            .map_err(|refusal| format!("`{}`: {refusal}", text.trim()))?;
        self.computation_of(&tree, text)
    }

    /// What the typed `tree`, written `text`, computes.
    fn computation_of(&mut self, tree: &TypedExpr, text: &str) -> Result<Computation, String> {
        let value = static_terms::computation(tree, &self.reading).map_err(|untranslated| {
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
        self.joins |= value.joins();
        if value.reaches_forms() {
            self.summary.uses.push(value.clone());
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::SCXMLParser;

    /// The algorithms the fixture `name` of the static data model imports and
    /// calls, written as `sce-codegen model` writes them.
    fn translated(name: &str) -> Translated {
        translated_in("static_datamodel", name)
    }

    /// The algorithms the fixture `name` under `tests/fixtures/{set}`
    /// imports and calls, written as `sce-codegen model` writes them.
    fn translated_in(set: &str, name: &str) -> Translated {
        let dir = format!("{}/tests/fixtures/{set}", crate::PACKAGE_DIR);
        translated_at(Path::new(&dir), name)
    }

    /// The algorithms the document `name` of `dir` imports and calls, written
    /// as [`translated`] writes a fixture's.
    fn translated_at(dir: &Path, name: &str) -> Translated {
        let path = dir.join(name);
        let path = path.to_string_lossy().into_owned();
        let mut model = SCXMLParser::new()
            .parse_file(&path)
            .expect("the document is valid as a file is");
        crate::analyzer::analyze(&mut model, &path);
        let mut fresh = 0;
        translate(&model, dir, "Doc", &mut fresh)
    }

    /// The operator the callee `alias` of `written` is written as.
    fn operator(written: &Translated, alias: &str) -> String {
        match written.callees.get(alias) {
            Some(Ok(callee)) => callee.operator.clone(),
            other => panic!("`{alias}` has no operator: {other:?}\n{}", written.text),
        }
    }

    /// `f` of a body that reads nothing: no variable, local, state, type or
    /// algorithm, answering a boolean.
    fn with_bare_body<R>(f: impl FnOnce(&mut Body<'_, '_>) -> R) -> R {
        let ctx = TypeCtx::new();
        let variables = BTreeMap::new();
        let unheld = BTreeSet::new();
        let states = BTreeSet::new();
        let enums = BTreeMap::new();
        let types = TypeScope::default();
        let algorithms = Callees::new();
        let locals = BTreeSet::new();
        let records = BTreeSet::new();
        let text_records = BTreeMap::new();
        let lists = BTreeMap::new();
        let returns = Held::Boolean;
        let mut fresh = 0;
        let mut body = Body {
            ctx: &ctx,
            reading: Reading {
                variables: &variables,
                unheld: &unheld,
                viewed: &static_terms::NO_VIEWS,
                inputs: &[],
                payload: None,
                origin: None,
                states: &states,
                enums: &enums,
                types: &types,
                algorithms: &algorithms,
                locals: &static_terms::NO_LOCALS,
                state: static_terms::NO_STATE_CALLS,
            },
            locals: &locals,
            records: &records,
            text_records: &text_records,
            lists: &lists,
            imports: &[],
            returns: &returns,
            answer_type: "Ok(Bool) | Fail(Str) | Beyond(UNIT)",
            prefix: "Doc",
            fresh: &mut fresh,
            past_tlc: Vec::new(),
            texts: BTreeSet::new(),
            joins: false,
            summary: Summary::default(),
        };
        f(&mut body)
    }

    /// docs/adr/0209, D2: a static statement stands only in a generic, whose
    /// instance holds the statements its record makes in its place, so the
    /// body of an algorithm a document imports holds none. One handed to the
    /// writer is refused by the words every lane refuses it by, and no term
    /// is written for it. Turns red if `Body::statement` answers a term for
    /// one, or refuses it by other words than the lanes'.
    #[test]
    fn a_static_statement_is_refused_by_the_words_every_lane_refuses_it_by() {
        use crate::forge::model::{StaticStmt, NO_LANE_MEETS_A_STATIC_STATEMENT};

        let given = AlgorithmStmt::Static(StaticStmt::Give {
            expr: "1".to_string(),
            expr_spelling: None,
        });
        let answered = with_bare_body(|body| body.statement(&given, "DocStart", &Facts::none()));
        assert_eq!(answered, Err(NO_LANE_MEETS_A_STATIC_STATEMENT.to_string()));
    }

    /// A fold a body is written with that is no strict one of Values.tla:
    /// Apalache's `Repeat` or `ApaFoldSeqLeft`, or Iteration's `FoldUpTo` or
    /// `FoldSeqLeft`, called by its own name.
    fn raw_fold(text: &str) -> Option<String> {
        regex::Regex::new(r"(?:^|[^A-Za-z0-9_])(Repeat|ApaFoldSeqLeft|FoldUpTo|FoldSeqLeft)\(")
            .expect("a pattern")
            .captures(text)
            .map(|found| found[1].to_string())
    }

    /// docs/adr/0115, D15, "Labelled by the alias": a bounded loop's fold is
    /// Values.tla's `RepeatStrict`, which gives each pass the value of the
    /// passes before it once, so a pass that reads its accumulator several
    /// times costs no power of the count of passes where TLC keeps no value.
    /// Turns red if `Body::folded` writes a fold that is not strict again, or
    /// drops the passes or the start it was given.
    #[test]
    fn a_bounded_loop_is_a_strict_fold() {
        let written = with_bare_body(|body| {
            let fold = body.fold();
            let step = format!("[at |-> {}.at, going |-> FALSE]", fold.acc);
            body.folded(&fold, &step, "", 9, "DocStart")
        });
        assert!(written.contains("IN RepeatStrict(DocLoop"), "{written}");
        assert!(
            written.contains(", 9, [at |-> Ok(DocStart), going |-> TRUE]).at)"),
            "{written}"
        );
        assert_eq!(raw_fold(&written), None, "{written}");
    }

    /// docs/adr/0156, D17, over the fixture every lane runs: a record local
    /// is the record its `<sce:set>` children build, each field in the
    /// schema's order, an assignment to a field of it leaves every other
    /// field as it was, and the local returned by name is returned whole.
    /// Turns red if a record local is refused (`Body::built`), a field's
    /// assignment is refused or writes the whole local (`Body::set_field`),
    /// or the operator loses the record it answers.
    #[test]
    fn a_record_local_is_built_whole_and_written_by_field() {
        let written = translated("static_record_call.scxml");
        assert_eq!(operator(&written, "LineOf"), "DocAlgorithm_ledger_line");
        assert_eq!(operator(&written, "Larger"), "DocAlgorithm_ledger_larger");
        for expected in [
            "\\* @type: (Int, Int) => Ok({amount: Int, id: Int}) | Fail(Str) | Beyond(UNIT);\n\
             DocAlgorithm_ledger_line(",
            " EXCEPT !.vars.out = [id |-> ",
            ".vars.id, amount |-> ",
            ".vars.amount]])",
            " EXCEPT !.vars.out.id = ",
            ".vars.b.id])",
            " EXCEPT !.vars.out.amount = ",
            ".vars.out])",
        ] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
    }

    /// docs/adr/0156, D17: each constant of an algorithm is a definition of
    /// the value the build folds it to, typed as its kind, a scalar the
    /// integer its `init` folds to and a table the sequence its fold yields,
    /// and the body reads each by that definition. Turns red if a constant is
    /// refused again, folded by another evaluator than every lane's
    /// (`Translator::constants`), or read as anything but its definition.
    #[test]
    fn an_algorithms_constants_are_the_values_the_build_folds() {
        let written = translated_in("formal_properties", "held_values.scxml");
        let lifetime = operator(&written, "Lifetime");
        let definition = |value: &str| {
            written
                .text
                .lines()
                .find(|line| line.ends_with(&format!(" == {value}")))
                .and_then(|line| line.split(" == ").next())
                .map(str::to_string)
                .unwrap_or_else(|| panic!("no definition of {value} in\n{}", written.text))
        };
        let default = definition("604800");
        let most = definition("1209600");
        let steps = definition("<<0, 60, 120, 180>>");
        for expected in [
            "\\* @type: Int;\n".to_string() + &default,
            "\\* @type: Seq(Int);\n".to_string() + &steps,
        ] {
            assert!(
                written.text.contains(&expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
        let at = written
            .text
            .find(&format!("{lifetime}("))
            .expect("the operator");
        let body = &written.text[at..];
        for read in [&default, &most, &steps] {
            assert!(
                body.contains(read.as_str()),
                "{read} is not read in\n{body}"
            );
        }
    }

    /// docs/adr/0162, D13: a decimal constant is the coefficient the build folds
    /// it to, at its type's scale, by the rounding its document names. Turns red
    /// if it is written at the scale it is spelled in, or folded as a real.
    #[test]
    fn a_decimal_constant_is_the_coefficient_the_build_folds() {
        let written = translated_beside(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="open">
                <sce:import kind="algorithm" src="probe_due.scxml" as="Due"/>
                <datamodel>
                    <data id="price" sce:type="decimal(5, 2)" expr="1"/>
                </datamodel>
                <state id="open">
                    <transition event="go" type="internal">
                        <assign location="price" expr="Due(price)"/>
                    </transition>
                </state>
            </scxml>"#,
            &[(
                "probe_due.scxml",
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    sce:kind="algorithm" name="probe_due" version="1.0">
                <sce:import kind="enum" src="sce:std/decimal/rounding.scxml" as="Rounding"/>
                <sce:signature>
                    <sce:param name="price" type="decimal(5, 2)"/>
                    <sce:return type="decimal(5, 2)" may-fail="true"/>
                </sce:signature>
                <sce:const name="RATE" type="decimal(4, 3)" init="1.5"/>
                <sce:const name="THIRD" type="decimal(7, 5)"
                           init="roundingDiv(2, 3, 5, Rounding.ties_to_even)"/>
                <sce:body>
                    <sce:if cond="price &lt; THIRD">
                        <sce:return expr="price"/>
                    </sce:if>
                    <sce:return expr="quantize(price * RATE, 2, Rounding.ties_to_even)"/>
                </sce:body>
            </scxml>"#,
            )],
        );
        operator(&written, "Due");
        for expected in [
            " == 1500\n",
            " == 66667\n",
            "DecimalProduct(",
            "DecimalOrder(3, 0, ",
        ] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
    }

    /// docs/adr/0156, D17: a record local's text field is written as every
    /// lane's route judges the write (`judge_text_write`): from the text
    /// field of a record parameter, its value, and from a string literal,
    /// the text it spells. Turns red if a record's text field read as a value
    /// is refused again (`Body::text_written`), or written as anything but
    /// the field it reads.
    #[test]
    fn a_record_locals_text_field_is_written_from_a_text_field_and_a_literal() {
        let written = translated_in("formal_properties", "held_values.scxml");
        assert_eq!(
            operator(&written, "Larger"),
            "DocAlgorithm_held_values_larger"
        );
        for expected in [
            " EXCEPT !.vars.out = [name |-> ",
            ".vars.a.name, rank |-> ",
            " EXCEPT !.vars.out.name = ",
            ".vars.b.name])",
        ] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
    }

    /// docs/adr/0156, D17, over the fixture every lane runs: a list a
    /// parameter takes is the sequence of its elements, of the bound it states, and a
    /// walk over it is a fold over the list itself, each pass binding the
    /// item to the next element. Turns red if a list parameter is refused
    /// (`parameter_kind`), the walk is refused or given a count of passes of
    /// its own (`Body::foreach_sequence`), or the item is bound to an index.
    #[test]
    fn a_list_a_parameter_takes_is_walked_by_a_fold_over_it() {
        let written = translated("static_list_call.scxml");
        assert_eq!(operator(&written, "Has"), "DocAlgorithm_ledger_has");
        assert_eq!(operator(&written, "Above"), "DocAlgorithm_ids_above");
        for expected in [
            "\\* @type: (Seq({amount: Int, id: Int}), Int) => Ok(Bool) | Fail(Str) | \
             Beyond(UNIT);\nDocAlgorithm_ledger_has(",
            "\\* @type: (Seq(Int), Int) => Ok(Bool) | Fail(Str) | Beyond(UNIT);\n\
             DocAlgorithm_ids_above(",
            "going: Bool}, {amount: Int, id: Int}) => {at: ",
            "going: Bool}, Int) => {at: ",
            " EXCEPT !.vars.e = DocTurn",
            " EXCEPT !.vars.id = DocTurn",
            ".vars.entries).at)",
            ".vars.ids).at)",
            "IN FoldSeqLeftStrict(DocLoop",
        ] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
        assert!(!written.text.contains("RepeatStrict("), "{}", written.text);
        assert_eq!(raw_fold(&written.text), None, "{}", written.text);
    }

    /// docs/adr/0156, D17 and docs/adr/0169, D2: a walk over a byte string is a
    /// fold over the bytes its value holds when the walk starts, each pass
    /// binding the item to the next byte, as a walk over a list is: its passes
    /// are the value's bytes, so the model is as deep as the value is long,
    /// and a byte string of a protocol's bound (a request of 4095 bytes, a
    /// bulk message of 262140) given a payload of two bytes makes two passes.
    /// Turns red if the walk is given a count of passes of its own again,
    /// the bound of the string's type (`Body::foreach`), which TLC evaluated
    /// as a recursion as deep as the bound and could not judge past a few
    /// thousand, or the item is bound to an index.
    #[test]
    fn a_byte_string_is_walked_by_a_fold_over_its_value_whatever_its_bound() {
        let written = translated_in("formal_properties", "blob_holder.scxml");
        assert_eq!(
            operator(&written, "StartsWithFf"),
            "DocAlgorithm_blob_starts_with_ff"
        );
        assert_eq!(
            operator(&written, "BulkStartsWithFf"),
            "DocAlgorithm_blob_bulk_starts_with_ff"
        );
        for (expected, count) in [
            ("IN FoldSeqLeftStrict(DocLoop", 2),
            (".vars.payload).at)", 2),
            ("going: Bool}, Int) => {at: ", 2),
            (" EXCEPT !.vars.b = DocTurn", 2),
        ] {
            assert_eq!(
                written.text.matches(expected).count(),
                count,
                "{expected:?} in\n{}",
                written.text
            );
        }
        for passes in [
            "RepeatStrict(",
            ", 4095, [at |-> Ok(",
            ", 262140, [at |-> Ok(",
        ] {
            assert!(
                !written.text.contains(passes),
                "{passes:?} in\n{}",
                written.text
            );
        }
        assert_eq!(raw_fold(&written.text), None, "{}", written.text);
    }

    /// docs/adr/0156, D17, SCE_FORGE.md §4.12: a field of the element of a list
    /// of records a parameter takes, read at an index, is the field of the
    /// element of the sequence at that index, which fails `out-of-range` outside
    /// it as every lane's checked read does. Turns red if the read is refused
    /// (the algorithm then has no operator), or written as anything but the
    /// element's field.
    #[test]
    fn a_field_of_an_element_read_at_an_index_is_the_field_of_the_element() {
        let dir = tempfile::tempdir().expect("tempdir");
        let fixtures = format!("{}/tests/fixtures/static_datamodel", crate::PACKAGE_DIR);
        let schema = std::fs::read_to_string(format!("{fixtures}/schema_entry.scxml"))
            .expect("the schema fixture is read");
        std::fs::write(dir.path().join("schema_entry.scxml"), schema).expect("write the schema");
        std::fs::write(
            dir.path().join("algorithm_amount_at.scxml"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="amount_at" version="1.0">
  <sce:import kind="event-schema" src="schema_entry.scxml" as="Entry"/>
  <sce:signature>
    <sce:param name="entries" type="list&lt;record:Entry&gt;[8]"/>
    <sce:param name="pos" type="uint32"/>
    <sce:return type="int32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="entries[pos].amount"/>
  </sce:body>
</scxml>
"#,
        )
        .expect("write the algorithm");
        std::fs::write(
            dir.path().join("probe_amount_at.scxml"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="probe_amount_at">
  <sce:import kind="event-schema" src="schema_entry.scxml" as="Entry"/>
  <sce:import kind="algorithm" src="algorithm_amount_at.scxml" as="AmountAt"/>
  <datamodel>
    <data id="entries" sce:type="list&lt;record:Entry&gt;[8]" sce:direction="out"/>
    <data id="first" sce:type="int32" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="open">
    <transition event="ledger.entry" type="internal">
      <assign location="first" expr="AmountAt(entries, 0)"/>
    </transition>
  </state>
</scxml>
"#,
        )
        .expect("write the statechart");
        let written = translated_at(dir.path(), "probe_amount_at.scxml");
        assert_eq!(operator(&written, "AmountAt"), "DocAlgorithm_amount_at");
        for expected in ["ElementAt(", ".amount", ".vars.entries", ".vars.pos"] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
    }

    /// A text field and a field of an enum of the element of a list of records
    /// read at an index are the fields of the sequence's element, as a number
    /// field is (SCE_FORGE.md §4.12): the text compared with a literal, the
    /// value of the enum with a variant, each written as the element's field in
    /// the representation a record's field of its kind has. Turns red if
    /// `AlgorithmTypes::collect` types only the number fields of the element
    /// (the algorithm then has no operator), or the reads are written as
    /// anything but the element's fields.
    #[test]
    fn a_text_and_an_enum_field_of_an_element_read_at_an_index_are_its_fields() {
        let dir = tempfile::tempdir().expect("tempdir");
        for (name, text) in [
            (
                "probe_kind.scxml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="probe_kind" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="low" value="0"/>
      <sce:variant name="high" value="1"/>
    </data>
  </datamodel>
</scxml>
"#,
            ),
            (
                "schema_tagged.scxml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_tagged" sce:event-name="probe.tagged">
  <sce:import kind="enum" src="probe_kind.scxml" as="Kind"/>
  <datamodel>
    <data id="label" sce:type="string" sce:max-size="8" sce:direction="in"/>
    <data id="kind" sce:type="enum:Kind" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
            ),
            (
                "algorithm_tagged_at.scxml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="tagged_at" version="1.0">
  <sce:import kind="event-schema" src="schema_tagged.scxml" as="Tagged"/>
  <sce:import kind="enum" src="probe_kind.scxml" as="Kind"/>
  <sce:signature>
    <sce:param name="entries" type="list&lt;record:Tagged&gt;[8]"/>
    <sce:param name="pos" type="uint32"/>
    <sce:return type="bool" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="entries[pos].label === 'x' &amp;&amp; entries[pos].kind === Kind.high"/>
  </sce:body>
</scxml>
"#,
            ),
            (
                "probe_tagged_at.scxml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="probe_tagged_at">
  <sce:import kind="event-schema" src="schema_tagged.scxml" as="Tagged"/>
  <sce:import kind="algorithm" src="algorithm_tagged_at.scxml" as="TaggedAt"/>
  <datamodel>
    <data id="entries" sce:type="list&lt;record:Tagged&gt;[8]" sce:direction="out"/>
    <data id="first" sce:type="bool" expr="false" sce:direction="out"/>
  </datamodel>
  <state id="open">
    <transition event="probe.tagged" type="internal">
      <assign location="first" expr="TaggedAt(entries, 0)"/>
    </transition>
  </state>
</scxml>
"#,
            ),
        ] {
            std::fs::write(dir.path().join(name), text).expect("write a document");
        }
        let written = translated_at(dir.path(), "probe_tagged_at.scxml");
        assert_eq!(operator(&written, "TaggedAt"), "DocAlgorithm_tagged_at");
        for expected in [
            "ElementAt(",
            ".label",
            ".kind",
            ".vars.entries",
            ".vars.pos",
        ] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
    }

    /// A record local's text field written from the text field of the element
    /// of a list of records read at an index is that field of the sequence's
    /// element, as every lane's route judges the write (`judge_text_write`,
    /// `TextSource::ElementField`). Turns red if `Body::text_written` refuses
    /// the element's field (the algorithm then has no operator), or writes it
    /// as anything but the element's field.
    #[test]
    fn a_record_text_field_is_written_from_a_field_of_an_element_at_an_index() {
        let dir = tempfile::tempdir().expect("tempdir");
        for (name, text) in [
            (
                "probe_kind.scxml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="probe_kind" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="low" value="0"/>
      <sce:variant name="high" value="1"/>
    </data>
  </datamodel>
</scxml>
"#,
            ),
            (
                "schema_tagged.scxml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_tagged" sce:event-name="probe.tagged">
  <sce:import kind="enum" src="probe_kind.scxml" as="Kind"/>
  <datamodel>
    <data id="label" sce:type="string" sce:max-size="8" sce:direction="in"/>
    <data id="kind" sce:type="enum:Kind" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
            ),
            (
                "algorithm_tag_at.scxml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="tag_at" version="1.0">
  <sce:import kind="event-schema" src="schema_tagged.scxml" as="Tagged"/>
  <sce:import kind="enum" src="probe_kind.scxml" as="Kind"/>
  <sce:signature>
    <sce:param name="entries" type="list&lt;record:Tagged&gt;[8]"/>
    <sce:param name="pos" type="uint32"/>
    <sce:return type="bool" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="record:Tagged">
      <sce:set name="label" expr="entries[pos].label"/>
      <sce:set name="kind" expr="entries[pos].kind"/>
    </sce:var>
    <sce:return expr="out.label === 'x'"/>
  </sce:body>
</scxml>
"#,
            ),
            (
                "probe_tag_at.scxml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="probe_tag_at">
  <sce:import kind="event-schema" src="schema_tagged.scxml" as="Tagged"/>
  <sce:import kind="algorithm" src="algorithm_tag_at.scxml" as="TagAt"/>
  <datamodel>
    <data id="entries" sce:type="list&lt;record:Tagged&gt;[8]" sce:direction="out"/>
    <data id="first" sce:type="bool" expr="false" sce:direction="out"/>
  </datamodel>
  <state id="open">
    <transition event="probe.tagged" type="internal">
      <assign location="first" expr="TagAt(entries, 0)"/>
    </transition>
  </state>
</scxml>
"#,
            ),
        ] {
            std::fs::write(dir.path().join(name), text).expect("write a document");
        }
        let written = translated_at(dir.path(), "probe_tag_at.scxml");
        assert_eq!(operator(&written, "TagAt"), "DocAlgorithm_tag_at");
        let fresh = regex::Regex::new(r"(Doc[A-Z][a-z]+)[0-9]+").expect("a valid pattern");
        let text = fresh.replace_all(&written.text, "${1}#").into_owned();
        // The record is built of the fields of the element at `pos`, each read
        // through the sequence's element, then given to `out` whole; the return
        // reads the label it was given.
        for expected in [
            "ElementAt(DocStart#.vars.entries, DocStart#.vars.pos) IN IF IsOk(DocAnswer#) \
             THEN Ok(ValueOf(DocAnswer#).label)",
            "Ok([label |-> ValueOf(DocAnswer#), kind |-> ValueOf(DocAnswer#)])",
            "Ok([DocStart# EXCEPT !.vars.out = ValueOf(DocAnswer#)])",
            "!.ret = (DocState#.vars.out.label = <<120>>)",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// A field of the element of a list of records read at an index that may be
    /// absent is the optional value Values.tla writes for a record's field of
    /// its kind (SCE_FORGE.md §4.12, docs/adr/0055): tested for absence as
    /// `IsPresent` of the element's field and read with a default as its
    /// present value, each through the sequence's element. Turns red if
    /// `AlgorithmTypes::collect` registers no field of the element that may be
    /// absent (the algorithm then has no operator), or the read is written in
    /// any other encoding than a record's optional field.
    #[test]
    fn a_field_of_an_element_that_may_be_absent_read_at_an_index_is_an_optional_value() {
        let dir = tempfile::tempdir().expect("tempdir");
        for (name, text) in [
            (
                "schema_due.scxml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_due" sce:event-name="probe.due">
  <datamodel>
    <data id="amount" sce:type="uint32" sce:direction="in"/>
    <data id="due" sce:type="optional&lt;uint32&gt;" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
            ),
            (
                "algorithm_due_at.scxml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="due_at" version="1.0">
  <sce:import kind="event-schema" src="schema_due.scxml" as="Due"/>
  <sce:signature>
    <sce:param name="entries" type="list&lt;record:Due&gt;[8]"/>
    <sce:param name="pos" type="uint32"/>
    <sce:return type="uint32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="found" type="uint32" init="0"/>
    <sce:if cond="entries[pos].due !== null">
      <sce:assign target="found" expr="entries[pos].due ?? 0"/>
    </sce:if>
    <sce:return expr="found"/>
  </sce:body>
</scxml>
"#,
            ),
            (
                "probe_due_at.scxml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="probe_due_at">
  <sce:import kind="event-schema" src="schema_due.scxml" as="Due"/>
  <sce:import kind="algorithm" src="algorithm_due_at.scxml" as="DueAt"/>
  <datamodel>
    <data id="entries" sce:type="list&lt;record:Due&gt;[8]" sce:direction="out"/>
    <data id="first" sce:type="uint32" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="open">
    <transition event="probe.due" type="internal">
      <assign location="first" expr="DueAt(entries, 0)"/>
    </transition>
  </state>
</scxml>
"#,
            ),
        ] {
            std::fs::write(dir.path().join(name), text).expect("write a document");
        }
        let written = translated_at(dir.path(), "probe_due_at.scxml");
        assert_eq!(operator(&written, "DueAt"), "DocAlgorithm_due_at");
        for expected in [
            "ElementAt(",
            ".due",
            "IsPresent(",
            "VariantGetUnsafe(\"Present\", ",
            ".vars.entries",
        ] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
    }

    /// SCE_FORGE.md §4.12: a record local copied whole from the element of a
    /// list of its record at an index holds the element of the sequence at that
    /// index, which fails `out-of-range` outside it as every lane's checked read
    /// does, and its field is read as a record local's is. Turns red if the
    /// formal model types the copy as an expression no lane admits (the
    /// algorithm then has no operator), or writes the local as anything but the
    /// sequence's element.
    #[test]
    fn a_record_local_copied_from_an_element_holds_the_element() {
        let dir = tempfile::tempdir().expect("tempdir");
        let fixtures = format!("{}/tests/fixtures/static_datamodel", crate::PACKAGE_DIR);
        let schema = std::fs::read_to_string(format!("{fixtures}/schema_entry.scxml"))
            .expect("the schema fixture is read");
        std::fs::write(dir.path().join("schema_entry.scxml"), schema).expect("write the schema");
        std::fs::write(
            dir.path().join("algorithm_entry_at.scxml"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="entry_at" version="1.0">
  <sce:import kind="event-schema" src="schema_entry.scxml" as="Entry"/>
  <sce:signature>
    <sce:param name="entries" type="list&lt;record:Entry&gt;[8]"/>
    <sce:param name="pos" type="uint32"/>
    <sce:return type="int32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="held" type="record:Entry" init="entries[pos]"/>
    <sce:return expr="held.amount"/>
  </sce:body>
</scxml>
"#,
        )
        .expect("write the algorithm");
        std::fs::write(
            dir.path().join("probe_entry_at.scxml"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="probe_entry_at">
  <sce:import kind="event-schema" src="schema_entry.scxml" as="Entry"/>
  <sce:import kind="algorithm" src="algorithm_entry_at.scxml" as="EntryAt"/>
  <datamodel>
    <data id="entries" sce:type="list&lt;record:Entry&gt;[8]" sce:direction="out"/>
    <data id="first" sce:type="int32" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="open">
    <transition event="ledger.entry" type="internal">
      <assign location="first" expr="EntryAt(entries, 0)"/>
    </transition>
  </state>
</scxml>
"#,
        )
        .expect("write the statechart");
        let written = translated_at(dir.path(), "probe_entry_at.scxml");
        assert_eq!(operator(&written, "EntryAt"), "DocAlgorithm_entry_at");
        for expected in ["ElementAt(", "!.vars.held = ", ".amount", ".vars.pos"] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
    }

    /// docs/adr/0156, D17: a list an algorithm builds in a local and returns is
    /// the sequence of its elements, empty where it is declared, each append
    /// held to the local's bound (Checked.tla's ListAppended), and returned
    /// whole by name, beside the algorithms that walk a list and build a
    /// record, a field of a record local written inside the walk among them.
    /// Turns red if a list local or a list return is refused (`built_kind`),
    /// an append to it is refused or written unchecked (`Body::list_append`),
    /// or it is returned as anything but the local (`Body::returned_whole`).
    #[test]
    fn a_list_a_body_builds_is_appended_within_its_bound_and_returned_whole() {
        let written = translated("static_state_algorithm.scxml");
        assert_eq!(operator(&written, "AddEntry"), "DocAlgorithm_ledger_add");
        for alias in ["TotalOf", "AmountOf", "Bump", "IdSum"] {
            assert!(
                operator(&written, alias).starts_with("DocAlgorithm_ledger_"),
                "{alias}"
            );
        }
        for expected in [
            "\\* @type: (Seq({amount: Int, id: Int}), Int, Int) => Ok(Seq({amount: Int, id: \
             Int})) | Fail(Str) | Beyond(UNIT);\nDocAlgorithm_ledger_add(",
            " EXCEPT !.vars.out = <<>>])",
            "ListAppended(8, ",
            ".vars.out, ",
            " EXCEPT !.done = TRUE, !.ret = ",
            ".vars.out])",
            " EXCEPT !.vars.t = [count |-> 0, sum |-> 0]])",
            " EXCEPT !.vars.t.count = ",
            " EXCEPT !.vars.t.sum = ",
            " EXCEPT !.vars.next = ValueOf(DocAnswer",
            "Ok([count |-> ValueOf(DocAnswer",
        ] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
    }

    /// The algorithms the statechart `machine` imports, each of `documents` written
    /// by its name into one directory beside it, written as `sce-codegen model`
    /// writes them.
    fn translated_beside(machine: &str, documents: &[(&str, &str)]) -> Translated {
        let dir = tempfile::tempdir().expect("a scratch directory");
        for (name, text) in documents {
            std::fs::write(dir.path().join(name), text).expect("write a document");
        }
        let path = dir.path().join("machine.scxml");
        std::fs::write(&path, machine).expect("write the statechart");
        let path = path.to_str().expect("a utf-8 path");
        let mut model = SCXMLParser::new()
            .parse_file(path)
            .expect("the statechart is valid as a file is");
        crate::analyzer::analyze(&mut model, path);
        let mut fresh = 0;
        translate(&model, dir.path(), "Doc", &mut fresh)
    }

    /// A body whose tests name every variant of the enum it takes ends where no
    /// path reaches (docs/adr/0092, section 6.1 item 4, and its amendment of
    /// 2026-12-14), and its operator answers no value there: the body's value
    /// where it returned, and `Beyond` where it did not, never the start's
    /// `ret`, which no lane computes. A body whose last statement returns
    /// answers its value where its state says it is done, as it always has.
    /// Turns red if the operator's end reads `ret` whether or not the body
    /// returned.
    #[test]
    fn a_body_that_ends_unreached_answers_no_value_past_its_end() {
        let fixtures = format!("{}/tests/fixtures/union", crate::PACKAGE_DIR);
        let read = |name: &str| {
            std::fs::read_to_string(format!("{fixtures}/{name}")).expect("a union fixture")
        };
        let kinds = read("shape_kind.scxml");
        let corners = read("algorithm_kind_corners.scxml");
        let written = translated_beside(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="probe_kind_corners">
  <sce:import kind="enum" src="shape_kind.scxml" as="ShapeKind"/>
  <sce:import kind="algorithm" src="algorithm_kind_corners.scxml" as="Corners"/>
  <datamodel>
    <data id="kind" sce:type="enum:ShapeKind" expr="ShapeKind.rect" sce:direction="out"/>
    <data id="corners" sce:type="uint8" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="open">
    <transition event="probe.corners" type="internal">
      <assign location="corners" expr="Corners(kind)"/>
    </transition>
  </state>
</scxml>"#,
            &[
                ("shape_kind.scxml", kinds.as_str()),
                ("algorithm_kind_corners.scxml", corners.as_str()),
            ],
        );
        assert_eq!(
            operator(&written, "Corners"),
            "DocAlgorithm_algorithm_kind_corners"
        );
        let at = written
            .text
            .find("The algorithm `algorithm_kind_corners`")
            .expect("the operator is defined");
        let defined = &written.text[at..];
        let defined = &defined[..defined.find("\n\n").unwrap_or(defined.len())];
        for expected in [
            ".done THEN Ok(ValueOf(",
            ".ret) ELSE Beyond) ELSE IF IsFail(",
        ] {
            assert!(
                defined.contains(expected),
                "missing {expected:?} in\n{defined}"
            );
        }
    }

    /// An algorithm that returns the first three elements of the list it is lent.
    const TAIL: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_tail" version="1.0">
  <sce:signature>
    <sce:param name="xs" type="list&lt;uint16&gt;[4]"/>
    <sce:return type="list&lt;uint16&gt;[3]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;uint16&gt;[3]"/>
    <sce:foreach item="x" in="xs">
      <sce:if cond="len(out) &lt; 3">
        <sce:append target="out" expr="x"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="out"/>
  </sce:body>
</scxml>"#;

    /// An algorithm that sums the list it is lent.
    const SUM: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_sum" version="1.0">
  <sce:signature>
    <sce:param name="xs" type="list&lt;uint16&gt;[4]"/>
    <sce:return type="uint32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="total" type="uint32" init="0"/>
    <sce:foreach item="x" in="xs">
      <sce:assign target="total" expr="total + x"/>
    </sce:foreach>
    <sce:return expr="total"/>
  </sce:body>
</scxml>"#;

    /// An algorithm that takes whole into a list local the list `Tail` returns,
    /// lends that local to `Tail` again and to `Sum`, and returns a list.
    const CALLER: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_caller" version="1.0">
  <sce:import kind="algorithm" src="probe_tail.scxml" as="Tail"/>
  <sce:import kind="algorithm" src="probe_sum.scxml" as="Sum"/>
  <sce:signature>
    <sce:param name="extra" type="list&lt;uint16&gt;[4]"/>
    <sce:return type="list&lt;uint16&gt;[4]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="kept" type="list&lt;uint16&gt;[4]"/>
    <sce:var name="head" type="list&lt;uint16&gt;[3]"/>
    <sce:assign target="head" expr="Tail(extra)"/>
    <sce:assign target="kept" expr="Tail(head)"/>
    <sce:if cond="Sum(head) &gt; 3">
      <sce:append target="kept" expr="1"/>
    </sce:if>
    <sce:return expr="kept"/>
  </sce:body>
</scxml>"#;

    /// An algorithm that reads the map it is lent, at a key it holds.
    const LOOKUP: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_lookup" version="1.0">
  <sce:signature>
    <sce:param name="m" type="map&lt;uint32, uint64&gt;[4]"/>
    <sce:param name="k" type="uint32"/>
    <sce:return type="uint64" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="got" type="uint64" init="0"/>
    <sce:if cond="has(m, k)">
      <sce:assign target="got" expr="m[k]"/>
    </sce:if>
    <sce:return expr="got"/>
  </sce:body>
</scxml>"#;

    /// A statechart that asks `Caller` for a list it keeps and `Lookup` of a map it
    /// keeps.
    const MACHINE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="probe_machine">
  <sce:import kind="algorithm" src="probe_caller.scxml" as="Caller"/>
  <sce:import kind="algorithm" src="probe_lookup.scxml" as="Lookup"/>
  <datamodel>
    <data id="lines" sce:type="list&lt;uint16&gt;[4]" sce:direction="out"/>
    <data id="kept" sce:type="list&lt;uint16&gt;[4]" sce:direction="out"/>
    <data id="seen" sce:type="map&lt;uint32, uint64&gt;[4]" sce:direction="out"/>
    <data id="got" sce:type="uint64" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="open">
    <transition event="go" type="internal">
      <assign location="kept" expr="Caller(lines)"/>
      <assign location="got" expr="Lookup(seen, 1)"/>
    </transition>
  </state>
</scxml>"#;

    /// docs/adr/0156, D17: a list local takes whole the list another algorithm
    /// returns, as the answer of the operator that algorithm is written as, of
    /// its arguments, a failure of which ends the body; a list local is lent to
    /// a list parameter by its value; and a map a parameter takes is the
    /// sequence of its entries, read by `has` and at a key. Turns red if a list
    /// taken whole is refused or written as anything but the call's answer
    /// (`Body::taken_whole`), a list local is refused (`built_kind`), or a map
    /// parameter is refused (`parameter_kind`).
    #[test]
    fn a_list_is_taken_whole_from_a_call_and_a_map_parameter_is_read() {
        let written = translated_beside(
            MACHINE,
            &[
                ("probe_tail.scxml", TAIL),
                ("probe_sum.scxml", SUM),
                ("probe_caller.scxml", CALLER),
                ("probe_lookup.scxml", LOOKUP),
            ],
        );
        assert_eq!(operator(&written, "Caller"), "DocAlgorithm_probe_caller");
        assert_eq!(operator(&written, "Lookup"), "DocAlgorithm_probe_lookup");
        for expected in [
            "\\* @type: (Seq(Int)) => Ok(Seq(Int)) | Fail(Str) | Beyond(UNIT);\n\
             DocAlgorithm_probe_caller(",
            "DocAlgorithm_probe_tail(",
            ".vars.extra)",
            ".vars.head)",
            " EXCEPT !.vars.head = ValueOf(DocAnswer",
            " EXCEPT !.vars.kept = ValueOf(DocAnswer",
            "DocAlgorithm_probe_sum(",
            "ListAppended(4, ",
            "\\* @type: (Seq(<<Int, Int>>), Int) => Ok(Int) | Fail(Str) | Beyond(UNIT);\n\
             DocAlgorithm_probe_lookup(",
        ] {
            assert!(
                written.text.contains(expected),
                "missing {expected:?} in\n{}",
                written.text
            );
        }
    }

    /// A list taken whole is held to the local it lands in, by the judge every
    /// lane runs: one that may hold more than the local is refused by the
    /// words a lane refuses it by. Turns red if `Body::taken_whole` skips
    /// `judge_whole_list_call`.
    #[test]
    fn a_list_taken_whole_into_a_smaller_local_is_refused_by_the_lanes_words() {
        let narrow = CALLER.replace(
            r#"<sce:var name="head" type="list&lt;uint16&gt;[3]"/>"#,
            r#"<sce:var name="head" type="list&lt;uint16&gt;[2]"/>"#,
        );
        let written = translated_beside(
            MACHINE,
            &[
                ("probe_tail.scxml", TAIL),
                ("probe_sum.scxml", SUM),
                ("probe_caller.scxml", &narrow),
                ("probe_lookup.scxml", LOOKUP),
            ],
        );
        match written.callees.get("Caller") {
            Some(Err(why)) => assert!(why.contains("may hold more than"), "{why}"),
            other => panic!("expected `Caller` refused, got {other:?}"),
        }
    }

    /// docs/adr/0169, D2.4: a parameter states the most its argument holds, and
    /// is held within it; one that states none, which every lane refuses where
    /// the document is read, has no form here either. Turns red if
    /// `parameter_kind` gives a parameter that states no bound any bound again,
    /// or holds one that states its bound past it.
    #[test]
    fn a_parameter_that_states_no_bound_has_no_form() {
        let scope = TypeScope::default();
        for written in ["string", "bytes", "list<uint16>", "map<uint32, uint64>"] {
            let ty = AlgorithmValueType::read(written).expect("a type of the grammar");
            assert_eq!(
                parameter_kind(&ty, &scope),
                Err(UNBOUNDED_PARAMETER.to_string()),
                "{written}"
            );
        }
        let ty = AlgorithmValueType::read("list<uint16>[4]").expect("a type of the grammar");
        assert_eq!(
            parameter_kind(&ty, &scope),
            Ok(Held::List {
                elem: Box::new(Held::Integer(Width {
                    signed: false,
                    bits: 16,
                })),
                least: 0,
                bound: 4,
            })
        );
    }

    /// An event schema: what a pool keeps of a key under its id.
    const KEPT: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_kept" sce:event-name="probe.kept">
  <datamodel>
    <data id="secret" sce:type="string[64]" sce:direction="in"/>
    <data id="seats" sce:type="uint16" sce:direction="in"/>
  </datamodel>
</scxml>"#;

    /// An event schema: a key a push gives, its id beside it.
    const PUSHED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_pushed" sce:event-name="probe.pushed">
  <datamodel>
    <data id="id" sce:type="string[36]" sce:direction="in"/>
    <data id="secret" sce:type="string[64]" sce:direction="in"/>
  </datamodel>
</scxml>"#;

    /// An enum: why a pool refuses a push, or that it takes it.
    const REFUSAL: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="probe_refusal" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="clear" value="0"/>
      <sce:variant name="sealed" value="1"/>
      <sce:variant name="no_id" value="2"/>
      <sce:variant name="short_secret" value="3"/>
      <sce:variant name="id_taken" value="4"/>
      <sce:variant name="secret_taken" value="5"/>
    </data>
  </datamodel>
</scxml>"#;

    /// An algorithm that admits a secret of at least eight bytes.
    const ADMITTED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_admitted" version="1.0">
  <sce:signature>
    <sce:param name="secret" type="string[64]"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="len(secret) &gt;= 8"/>
  </sce:body>
</scxml>"#;

    /// An algorithm that returns the keys of a push whose secret is admitted, a
    /// list of records built from the list of records it is lent.
    const ADMITTED_KEYS: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_admitted_keys" version="1.0">
  <sce:import kind="event-schema" src="probe_pushed.scxml" as="Pushed"/>
  <sce:import kind="algorithm" src="probe_admitted.scxml" as="admitted"/>
  <sce:signature>
    <sce:param name="keys" type="list&lt;record:Pushed&gt;[4]"/>
    <sce:return type="list&lt;record:Pushed&gt;[4]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;record:Pushed&gt;[4]"/>
    <sce:foreach item="p" in="keys">
      <sce:if cond="admitted(p.secret)">
        <sce:append target="out" expr="p"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="out"/>
  </sce:body>
</scxml>"#;

    /// An algorithm that lends the list of records it is lent to
    /// `AdmittedKeys` and takes whole into a local the list that answers.
    const PUSH_KEPT: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_push_kept" version="1.0">
  <sce:import kind="event-schema" src="probe_pushed.scxml" as="Pushed"/>
  <sce:import kind="algorithm" src="probe_admitted_keys.scxml" as="AdmittedKeys"/>
  <sce:signature>
    <sce:param name="keys" type="list&lt;record:Pushed&gt;[4]"/>
    <sce:return type="list&lt;record:Pushed&gt;[4]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="kept" type="list&lt;record:Pushed&gt;[4]"/>
    <sce:assign target="kept" expr="AdmittedKeys(keys)"/>
    <sce:return expr="kept"/>
  </sce:body>
</scxml>"#;

    /// An algorithm that says whether a pool, a map from a text id to a record,
    /// takes the keys of a push: a pool that holds the id `sealed` takes none,
    /// and a key is refused whose id is empty, whose secret is not admitted, or
    /// whose id or secret an entry of the pool holds, found by a walk of the
    /// pool that binds each entry's key and value.
    const PUSH_REFUSAL: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_push_refusal" version="1.0">
  <sce:import kind="event-schema" src="probe_kept.scxml" as="Kept"/>
  <sce:import kind="event-schema" src="probe_pushed.scxml" as="Pushed"/>
  <sce:import kind="enum" src="probe_refusal.scxml" as="Refusal"/>
  <sce:import kind="algorithm" src="probe_admitted.scxml" as="admitted"/>
  <sce:signature>
    <sce:param name="pool" type="map&lt;string[36], record:Kept&gt;[4]"/>
    <sce:param name="keys" type="list&lt;record:Pushed&gt;[4]"/>
    <sce:return type="enum:Refusal"/>
  </sce:signature>
  <sce:body>
    <sce:if cond="has(pool, 'sealed')">
      <sce:return expr="Refusal.sealed"/>
    </sce:if>
    <sce:foreach item="p" in="keys">
      <sce:if cond="p.id === ''">
        <sce:return expr="Refusal.no_id"/>
      </sce:if>
      <sce:if cond="!admitted(p.secret)">
        <sce:return expr="Refusal.short_secret"/>
      </sce:if>
      <sce:foreach item="held" in="pool" key="id">
        <sce:if cond="id === p.id">
          <sce:return expr="Refusal.id_taken"/>
        </sce:if>
        <sce:if cond="held.secret === p.secret">
          <sce:return expr="Refusal.secret_taken"/>
        </sce:if>
      </sce:foreach>
    </sce:foreach>
    <sce:return expr="Refusal.clear"/>
  </sce:body>
</scxml>"#;

    /// A statechart that keeps a pool and a push, and asks `PushKept` for the
    /// keys it admits and `PushRefusal` whether the pool takes the push.
    const POOL_MACHINE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="probe_pool">
  <sce:import kind="event-schema" src="probe_kept.scxml" as="Kept"/>
  <sce:import kind="event-schema" src="probe_pushed.scxml" as="Pushed"/>
  <sce:import kind="enum" src="probe_refusal.scxml" as="Refusal"/>
  <sce:import kind="algorithm" src="probe_push_kept.scxml" as="PushKept"/>
  <sce:import kind="algorithm" src="probe_push_refusal.scxml" as="PushRefusal"/>
  <datamodel>
    <data id="pool" sce:type="map&lt;string[36], record:Kept&gt;[4]" sce:direction="out"/>
    <data id="pushed" sce:type="list&lt;record:Pushed&gt;[4]" sce:direction="out"/>
    <data id="admitted" sce:type="list&lt;record:Pushed&gt;[4]" sce:direction="out"/>
    <data id="refusal" sce:type="enum:Refusal" expr="Refusal.clear" sce:direction="out"/>
  </datamodel>
  <state id="open">
    <transition event="push" type="internal">
      <assign location="admitted" expr="PushKept(pushed)"/>
      <assign location="refusal" expr="PushRefusal(pool, pushed)"/>
    </transition>
  </state>
</scxml>"#;

    /// The algorithms `POOL_MACHINE` imports, written, and their text with the
    /// number each fresh name of a definition ends in written `#`, so an
    /// expectation names a definition without the count it was given.
    fn pool_written() -> (Translated, String) {
        let written = translated_beside(
            POOL_MACHINE,
            &[
                ("probe_kept.scxml", KEPT),
                ("probe_pushed.scxml", PUSHED),
                ("probe_refusal.scxml", REFUSAL),
                ("probe_admitted.scxml", ADMITTED),
                ("probe_admitted_keys.scxml", ADMITTED_KEYS),
                ("probe_push_kept.scxml", PUSH_KEPT),
                ("probe_push_refusal.scxml", PUSH_REFUSAL),
            ],
        );
        let fresh = regex::Regex::new(r"(Doc[A-Z][a-z]+)[0-9]+").expect("a valid pattern");
        let text = fresh.replace_all(&written.text, "${1}#").into_owned();
        (written, text)
    }

    /// docs/adr/0156, D17: a list of records an algorithm is lent is lent on,
    /// whole, to the algorithm it calls, and the list of records that answers
    /// is taken whole into a list local, as the answer of the callee's
    /// operator of the list, whose walk binds each record, text fields and
    /// all. Turns red if a list of records lent to a call whose list is taken
    /// whole is refused or written as anything but the parameter it is
    /// (`Body::taken_whole`), or a record that holds a text is refused as the
    /// element of a list (`parameter_kind`, `built_kind`).
    #[test]
    fn a_list_of_records_is_lent_to_a_call_whose_list_is_taken_whole() {
        let (written, text) = pool_written();
        assert_eq!(
            operator(&written, "PushKept"),
            "DocAlgorithm_probe_push_kept"
        );
        let pushed = "Seq({id: Seq(Int), secret: Seq(Int)})";
        for expected in [
            format!(
                "\\* @type: ({pushed}) => Ok({pushed}) | Fail(Str) | Beyond(UNIT);\n\
                 DocAlgorithm_probe_push_kept("
            ),
            format!(
                "\\* @type: ({pushed}) => Ok({pushed}) | Fail(Str) | Beyond(UNIT);\n\
                 DocAlgorithm_probe_admitted_keys("
            ),
            "(LET DocAnswer# == DocAlgorithm_probe_admitted_keys(DocState#.vars.keys) IN "
                .to_string(),
            " EXCEPT !.vars.kept = ValueOf(DocAnswer#)])".to_string(),
            "!.done = TRUE, !.ret = DocState#.vars.kept])".to_string(),
            "going: Bool}, {id: Seq(Int), secret: Seq(Int)}) => {at: ".to_string(),
            " EXCEPT !.vars.p = DocTurn#]".to_string(),
            "DocAlgorithm_probe_admitted(DocNow#.vars.p.secret)".to_string(),
            "ListAppended(4, DocNow#.vars.out, DocNow#.vars.p)".to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17 and docs/adr/0108, D1: a map from a text to a record
    /// an algorithm is lent is the sequence of its entries, each key the code
    /// points of its text as every text of the model is; `has` reads it at a
    /// key written as a literal, and a walk of it is a fold over its entries,
    /// each pass binding the walk's key to the entry's key and its item to the
    /// entry's value, each compared as a text with a field of a record of a
    /// list. Turns red if a map parameter of a text key or a record value is
    /// refused (`parameter_kind`), a walk of a map or the key it binds is
    /// refused (`Body::foreach`), or the key and the value of an entry are
    /// bound to other than the entry's first and second part (`Pass::bound`).
    #[test]
    fn a_map_from_a_text_to_a_record_is_read_and_walked_by_its_entries() {
        let (written, text) = pool_written();
        assert_eq!(
            operator(&written, "PushRefusal"),
            "DocAlgorithm_probe_push_refusal"
        );
        assert!(written.texts.contains("sealed"), "{:?}", written.texts);
        let kept = "{seats: Int, secret: Seq(Int)}";
        let pushed = "{id: Seq(Int), secret: Seq(Int)}";
        for expected in [
            format!(
                "\\* @type: (Seq(<<Seq(Int), {kept}>>), Seq({pushed})) => Ok(Str) | Fail(Str) | \
                 Beyond(UNIT);\nDocAlgorithm_probe_push_refusal("
            ),
            "\\* @type: (Seq(Int)) => Ok(Bool) | Fail(Str) | Beyond(UNIT);\n\
             DocAlgorithm_probe_admitted("
                .to_string(),
            "Utf8Length(DocStart#.vars.secret)".to_string(),
            "MapHas(DocStart#.vars.pool, <<115, 101, 97, 108, 101, 100>>)".to_string(),
            "(DocNow#.vars.p.id = <<>>)".to_string(),
            format!("going: Bool}}, <<Seq(Int), {kept}>>) => {{at: "),
            " EXCEPT !.vars.held = DocTurn#[2], !.vars.id = DocTurn#[1]]".to_string(),
            ".vars.pool).at)".to_string(),
            "(DocNow#.vars.id = DocNow#.vars.p.id)".to_string(),
            "(DocState#.vars.held.secret = DocState#.vars.p.secret)".to_string(),
            "!.ret = \"id_taken\"]".to_string(),
            "!.ret = \"secret_taken\"]".to_string(),
            "!.ret = \"sealed\"]".to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
    }
}
