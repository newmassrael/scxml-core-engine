// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The interface of a seam (docs/adr/0170, D2), generated for the lanes of
//! [`crate::forge::codegen_matrix::SEAM_BACKENDS`], Rust and C11, the
//! languages of the checkers that prove a body against its contract (Kani,
//! CBMC; the amendment of order step 2, item 9).
//!
//! What a body may use below the seam is the world, which a deployment gives
//! by an adapter to its stack; what it promises above the seam is its
//! operations; what a proof reads of it is its abstraction (D3). Each is one
//! item of the interface:
//!
//! | | Rust (`forge/rust/seam.rs.jinja2`) | C11 (`forge/c/seam.h.jinja2`) |
//! |---|---|---|
//! | the world | the trait `<Seam>World` | `<seam>_world_t` and `<seam>_world_<call>` |
//! | a handle | an associated type of `<Seam>World` | a pointer to an incomplete `struct` |
//! | the operations | the trait `<Seam><W>`, `init` among them | `<seam>_init` and `<seam>_<operation>` |
//! | the abstract state | the struct `<Seam>State` | `<seam>_state_t` |
//! | the abstraction | the trait `<Seam>Abstraction` | `<seam>_abstract` and `<seam>_invariant` |
//! | the checked call | `<Seam>Calls`, `<Seam>Caller` and `<Seam>Fault` | `<seam>_caller_t` and `<seam>_call_<operation>`, a breach as `sce_seam_fault_t` (`sce/seam_call.h`) |
//!
//! The clauses a call checks are decided once, for both lanes
//! ([`checked_calls`]), and each lane's caller is those clauses lowered into
//! its language by the one translation of a contract
//! ([`super::seam_contract::Translator`]).
//!
//! A handle is an abstract type (Mitchell and Plotkin, "Abstract types have
//! existential type", 1988): the world chooses its representation, and a body,
//! generic over its world, knows of it nothing but its name, so it can neither
//! copy one, nor make one, nor compute with one (Reynolds, "Types, abstraction
//! and parametric polymorphism", 1983). In Rust that is an associated type of
//! the world's trait with no bound; in C, a pointer to a `struct` only the
//! world completes, which a body can neither read through nor count with (the
//! amendment of order step 2, item 11).
//!
//! A contract is carried as the documentation of the item it binds: the
//! generated code does not execute it (docs/adr/0115, D10); the checks that
//! read contracts judge it.
//!
//! Every name is the document's, spelled as the language spells it; a name
//! the language reserves, and two names one scope would hold under one
//! spelling, are refused by name (`generate/unsupported-feature`), never left
//! to the compiler.

use crate::forge::seam_names::{breach_clause, ENSURES, REQUIRES};
pub(crate) use crate::forge::seam_names::{
    by_pointer, by_reference, refused, seam_admit_ident, seam_c_sequence, seam_caller_names, snake,
    variant, CNames, EntryCrossing, RustNames, Scope, SEAM_C_NO_FAULT,
};
use crate::forge::seam_names::{
    entry_has, entry_len, entry_places, written, ByteBound, EntryPlaces, EntryShape, ENTRY_CALLER,
    ENTRY_CLAUSE, ENTRY_TOOK_US, ENTRY_WITHIN_US,
};
use std::collections::BTreeMap;

use super::*;
use crate::forge::seam::{
    fixed, CALL_HANDLE, PULLED_CHANGES, PULLED_NEXT, PULLED_OUTCOME, PULL_OUTCOME_PULLED,
};
use crate::forge::value_type::{TypeOf, ValueType};
use crate::generator::Language;

/// Refuse the C11 interface of `m` where an operation of it waits
/// (docs/adr/0243, D10): a call that ends off the engine's thread, handed the
/// identity of the call, is Rust's alone, so the C11 lane names it and
/// generates nothing, as the C11 and C++ machines refuse a call of one.
pub(super) fn refuse_waiting_in_c11(m: &SeamModel) -> Result<(), ForgeError> {
    match m.operations.iter().find(|op| op.waits) {
        Some(op) => Err(refused(
            m,
            format!(
                "the operation `{}` waits (waits=\"true\"), and a call that ends off the \
                 engine's thread is generated for Rust alone (docs/adr/0243, D10)",
                op.name
            ),
        )),
        None => Ok(()),
    }
}

/// A text as a C string literal: printable ASCII as it is, but the quote, the
/// backslash and the question mark, which a trigraph begins, escaped, and
/// every other byte by its octal escape.
pub(super) fn c_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for byte in text.bytes() {
        match byte {
            b'"' | b'\\' | b'?' => {
                out.push('\\');
                out.push(char::from(byte));
            }
            b' '..=b'~' => out.push(char::from(byte)),
            other => out.push_str(&format!("\\{other:03o}")),
        }
    }
    out.push('"');
    out
}

/// A contract's condition on one line, as the documentation of its item
/// carries it.
fn condition(clause: &ContractClause) -> String {
    clause.cond.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The paragraphs of the documentation of a call, the init or an operation:
/// what it is, then its contract, its declared failures and its eventual
/// return (docs/adr/0170, D1).
fn contract_paragraphs(
    what: String,
    requires: &[ContractClause],
    ensures: &[ContractClause],
    fails: &[SeamFailure],
    within_us: Option<u64>,
) -> Vec<Vec<String>> {
    let mut paragraphs = vec![vec![what]];
    let clauses = |word: &str, clauses: &[ContractClause]| -> Vec<String> {
        clauses
            .iter()
            .map(|clause| format!("{word} `{}`.", condition(clause)))
            .collect()
    };
    for paragraph in [clauses("Requires", requires), clauses("Ensures", ensures)] {
        if !paragraph.is_empty() {
            paragraphs.push(paragraph);
        }
    }
    if !fails.is_empty() {
        paragraphs.push(
            fails
                .iter()
                .map(|failure| {
                    format!(
                        "Fails with `{}`, a declared failure the caller handles.",
                        failure.outcome
                    )
                })
                .collect(),
        );
    }
    if let Some(us) = within_us {
        paragraphs.push(vec![format!("Returns within {us} us.")]);
    }
    paragraphs
}

/// The paragraphs as Rust documentation lines.
fn rust_doc(paragraphs: &[Vec<String>]) -> Vec<String> {
    let mut lines = Vec::new();
    for (i, paragraph) in paragraphs.iter().enumerate() {
        if i > 0 {
            lines.push("///".to_string());
        }
        lines.extend(paragraph.iter().map(|line| format!("/// {line}")));
    }
    lines
}

/// The paragraphs as one C comment, a closing `*/` in a condition broken so
/// it closes nothing.
fn c_doc(paragraphs: &[Vec<String>]) -> Vec<String> {
    let mut lines = Vec::new();
    for (i, paragraph) in paragraphs.iter().enumerate() {
        if i > 0 {
            lines.push(" *".to_string());
        }
        for line in paragraph {
            let line = line.replace("*/", "* /");
            lines.push(if lines.is_empty() {
                format!("/* {line}")
            } else {
                format!(" * {line}")
            });
        }
    }
    lines.push(" */".to_string());
    lines
}

/// A field of the world state or of the abstract state as the documentation
/// of the world and of the state lists it: its name, its type and its value
/// before the first operation.
fn field_line(field: &SeamField) -> String {
    let initially = match &field.initial {
        SeamLiteral::EmptyBytes | SeamLiteral::EmptyText => "initially empty".to_string(),
        SeamLiteral::Array(items) if items.is_empty() => "initially empty".to_string(),
        SeamLiteral::Null => "initially absent".to_string(),
        literal => format!("initially `{}`", written(literal)),
    };
    format!("`{}`, `{}`, {initially}.", field.name, field.sce_type)
}

/// The lines that bring in the units of the enumerations the seam's types
/// name, then of the records its operations answer (the amendment in order
/// step 5) and a change of a page may be (docs/adr/0243, D2), each once, in the order the document first names it: an import no
/// type names is brought in by no line, so none is left unread.
fn type_lines(m: &SeamModel, imports: &[ImportContext]) -> Vec<String> {
    let enumerations = m.enum_aliases().into_iter().map(|alias| ("enum", alias));
    let mut records: Vec<&str> = Vec::new();
    // The records a change of a page may be are named by the page's change
    // (docs/adr/0243, D2), after every type the document writes.
    let pages = m
        .operations
        .iter()
        .filter_map(|op| op.pull.as_ref())
        .flat_map(|pull| pull.page.iter().map(String::as_str));
    for alias in m
        .value_types()
        .into_iter()
        .flat_map(ValueType::record_aliases)
        .chain(pages)
    {
        if !records.contains(&alias) {
            records.push(alias);
        }
    }
    enumerations
        .chain(records.into_iter().map(|alias| ("event-schema", alias)))
        .filter_map(|(kind, alias)| {
            imports
                .iter()
                .find(|import| import.kind == kind && import.alias == alias)
                .map(|import| import.include_stmt.trim().to_string())
        })
        .collect()
}

/// The first line of the documentation of the world call `call`: a function
/// of the world (docs/adr/0170, the amendment of 2026-12-07) says what an
/// implementation of the world owes it, the same answer for the same
/// arguments, since it states no contract.
fn world_call_head(call: &SeamCall) -> String {
    if call.function {
        format!(
            "The function `{}` of the world: it answers the same for the same arguments \
             and changes nothing.",
            call.name
        )
    } else {
        format!("The world call `{}`.", call.name)
    }
}

/// The bound of every byte string the seam's types write, each once, in
/// ascending order of its number.
pub(super) fn byte_bounds(m: &SeamModel) -> Vec<ByteBound> {
    bounds_of(m, |ty| match ty {
        TypeOf::Bytes { max } => Some(max),
        _ => None,
    })
}

/// The bound of every text the seam's types write, each once, in ascending
/// order of its number (the amendment for a call that carries a byte string
/// and a text).
pub(super) fn text_bounds(m: &SeamModel) -> Vec<ByteBound> {
    bounds_of(m, |ty| match ty {
        TypeOf::Text { max } | TypeOf::Regexp { max } => Some(max),
        _ => None,
    })
}

/// The bound `pick` reads of each type the seam writes, and of the element
/// of each list and each value that may be absent it writes, which hold a
/// byte string or a text as one (docs/adr/0170, the amendment for a value that
/// may be absent, item 1), each once, in ascending order of its number.
fn bounds_of(
    m: &SeamModel,
    pick: impl Fn(&ValueType) -> Option<&crate::forge::value_type::Bound>,
) -> Vec<ByteBound> {
    let mut bounds: Vec<ByteBound> = m
        .types()
        .iter()
        .filter_map(|ty| ty.value())
        .flat_map(|ty| {
            let element = match ty {
                TypeOf::List { elem, .. } | TypeOf::Optional { elem } => Some(elem.as_ref()),
                _ => None,
            };
            std::iter::once(ty).chain(element)
        })
        .filter_map(|ty| pick(ty).map(ByteBound::of))
        .collect();
    bounds.sort_unstable();
    bounds.dedup();
    bounds
}

// ── Rust ───────────────────────────────────────────────────────

/// The names of the Rust unit of a seam that a reader of a body of it reads
/// the body by (docs/adr/0170, the amendment of order step 3, item 8): each
/// spelled here as the unit spells it, so the unit and its reader spell it once.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamRustNames {
    /// `<Seam>`, the trait whose impl holds the operations.
    pub operations_trait: String,
    /// `<Seam>World`.
    pub world_trait: String,
    /// `<Seam>Abstraction`.
    pub abstraction_trait: String,
    /// The methods of the operations' trait: `init` where the seam has one,
    /// then each operation.
    pub operations: Vec<String>,
    /// The methods of the world's trait, one per call.
    pub world_calls: Vec<String>,
    /// The associated types of the world's trait, one per handle.
    pub handles: Vec<String>,
    /// The aliases of the seam's byte strings, `<Seam>Bytes<N>`.
    pub byte_strings: Vec<String>,
    /// The aliases of the seam's texts, `<Seam>Text<N>`.
    pub texts: Vec<String>,
    /// The types of the seam's enumerations, each by its last segment.
    pub enumerations: Vec<String>,
    /// The seams below the seam, each by the accessor of its checked caller
    /// (docs/adr/0170, the amendment for the first seam written above
    /// another, item 2).
    pub below: Vec<SeamBelowNames>,
}

/// A seam below a seam as a body calls it: the accessor of the world that
/// answers its checked caller, and the methods of that caller, each an
/// operation of the seam below and a world call of the seam above.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamBelowNames {
    /// `<alias>`, the accessor of `<Seam>World`.
    pub accessor: String,
    /// The methods of `<Below>Calls`, one per operation.
    pub operations: Vec<String>,
}

/// The names of the Rust unit of `m` a reader of a body reads it by, and of
/// each seam `below` it.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn seam_rust_names(
    m: &SeamModel,
    imports: &[ImportContext],
    below: &[crate::forge::seam::Below],
) -> SeamRustNames {
    let l = LangCtx::new(Language::Rust, imports);
    let names = RustNames::of(m);
    SeamRustNames {
        operations_trait: names.operations_trait(),
        world_trait: names.world_trait(),
        abstraction_trait: names.abstraction_trait(),
        operations: m
            .init
            .iter()
            .map(|_| "init".to_string())
            .chain(m.operations.iter().map(|op| snake(&op.name)))
            .collect(),
        world_calls: m.world.calls.iter().map(|call| snake(&call.name)).collect(),
        handles: m
            .world
            .handles
            .iter()
            .map(|h| names.handle(&h.name))
            .collect(),
        byte_strings: byte_bounds(m).iter().map(|b| names.bytes(b)).collect(),
        texts: text_bounds(m).iter().map(|b| names.text(b)).collect(),
        enumerations: m
            .enum_aliases()
            .into_iter()
            .map(|alias| {
                let qualified = l.enum_type(alias);
                qualified
                    .rsplit("::")
                    .next()
                    .unwrap_or(qualified)
                    .to_string()
            })
            .collect(),
        below: below
            .iter()
            .map(|one| SeamBelowNames {
                accessor: snake(&one.alias),
                operations: one
                    .model()
                    .operations
                    .iter()
                    .map(|op| snake(&op.name))
                    .collect(),
            })
            .collect(),
    }
}

/// The names of the C11 header of a seam that the rule reads a C11 body by
/// (docs/adr/0170, the amendment of order step 4): each spelled here as the
/// header spells it, so the header and its reader spell it once.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamCNames {
    /// `<seam>`, the start of every name of the header.
    pub prefix: String,
    /// `<seam>_world_<call>`, one per call: the functions of the world a body
    /// calls and never defines.
    pub world_calls: Vec<String>,
    /// The functions a body defines: `<seam>_init` where the seam has an init,
    /// each `<seam>_<operation>`, `<seam>_abstract` where it has an abstract
    /// state, and `<seam>_invariant`.
    pub defined: Vec<String>,
    /// The functions the header defines itself: `<seam>_initial_state` where
    /// the seam has an abstract state, and the function that fills each byte
    /// string the seam holds from the runtime's view of bytes, its buffer's
    /// and, where the document names its bound by a limit, its own.
    pub header: Vec<String>,
}

/// The names of the C11 header of `m` a reader of a body reads it by.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn seam_c_names(m: &SeamModel) -> SeamCNames {
    let names = CNames::of(m);
    let p = names.prefix();
    let mut defined: Vec<String> = m.init.iter().map(|_| format!("{p}_init")).collect();
    defined.extend(
        m.operations
            .iter()
            .map(|op| format!("{p}_{}", snake(&op.name))),
    );
    let mut header = Vec::new();
    if !m.state.is_empty() {
        defined.push(format!("{p}_abstract"));
        header.push(format!("{p}_initial_state"));
    }
    for bound in byte_bounds(m) {
        header.push(crate::forge::static_lowering::c_bytes_storage_of(bound.max));
        if bound.limit.is_some() {
            header.push(names.bytes_of(&bound));
        }
    }
    header.sort();
    header.dedup();
    defined.push(format!("{p}_invariant"));
    SeamCNames {
        prefix: p.to_string(),
        world_calls: m
            .world
            .calls
            .iter()
            .map(|call| format!("{p}_world_{}", snake(&call.name)))
            .collect(),
        defined,
        header,
    }
}

/// The module that seals `<Seam>Calls`, so that the checked caller is its one
/// implementation (docs/adr/0170, the amendment of order step 6, item 7).
const SEALED_MODULE: &str = "sce_sealed";

/// What a call of one operation is held to where a machine makes it
/// (docs/adr/0170, the amendment of order step 6, item 5), in no language: the
/// preconditions checked before the body runs and the postconditions checked
/// after it, each a clause of the document that reads only the operation's
/// parameters, its result and the seam's enumerations, in the order the
/// document writes them; and the time the operation returns within. Every
/// lane's checked caller lowers these clauses into its own language
/// ([`super::seam_contract::Translator`]), so no lane decides for itself which
/// clause a call checks.
pub(super) struct CheckedCall<'m> {
    /// The operation called.
    pub(super) operation: &'m SeamOperation,
    /// The preconditions checked before the body runs.
    pub(super) requires: Vec<&'m ContractClause>,
    /// The postconditions checked after it returned in time.
    pub(super) ensures: Vec<&'m ContractClause>,
}

impl CheckedCall<'_> {
    /// The microseconds the operation's `<sce:returns within>` allows a call,
    /// measured by the deployment's clock; `None` for an operation that
    /// declares none.
    pub(super) fn within_us(&self) -> Option<u64> {
        self.operation.returns_within_us
    }
}

/// The operations of `m` as a machine calls them (the amendment of order
/// step 6, item 7), each with the clauses its call checks. Every operation is
/// one: its parameters and its result are values, since a handle stands only
/// in a world call (the amendment of order step 2, item 2), and the parser
/// refuses one anywhere else. A clause that reads the abstract state or the
/// world, after the call or inside `old`, or applies a function of the world,
/// is the body's proof's (D4), and no call checks it: `translator`, of any
/// language, answers which a clause is.
pub(super) fn checked_calls<'m>(
    m: &'m SeamModel,
    translator: &super::seam_contract::Translator<'_>,
) -> Result<Vec<CheckedCall<'m>>, ForgeError> {
    let state_names: std::collections::BTreeSet<&str> =
        m.state.iter().map(|f| f.name.as_str()).collect();
    let at_the_call = |clauses: &'m [ContractClause], params: &[SeamParam]| {
        let mut checked = Vec::new();
        for clause in clauses {
            if !translator.reads_a_field(clause, &state_names, params)? {
                checked.push(clause);
            }
        }
        Ok::<_, ForgeError>(checked)
    };
    m.operations
        .iter()
        .map(|operation| {
            Ok(CheckedCall {
                operation,
                requires: at_the_call(&operation.requires, &operation.params)?,
                ensures: at_the_call(&operation.ensures, &operation.params)?,
            })
        })
        .collect()
}

/// The checked calls of `m` ([`checked_calls`]) as the Rust checked caller
/// writes each: its parameters, its result, the clauses checked before and
/// after the body runs, each in Rust, and the time it returns within.
fn caller_items(
    m: &SeamModel,
    l: &LangCtx,
    names: &RustNames,
) -> Result<Vec<serde_json::Value>, ForgeError> {
    use super::seam_contract::{param_shapes, Reading, Shape, Translator};
    let enum_aliases: std::collections::BTreeSet<String> =
        m.enum_aliases().into_iter().map(str::to_string).collect();
    let translator = Translator::new(m, l, &enum_aliases);
    let no_fields = BTreeMap::new();
    let mut items = Vec::new();
    for call in checked_calls(m, &translator)? {
        let op = call.operation;
        let what = format!("the operation `{}`", op.name);
        let mut scope = Scope::new(m, Language::Rust);
        for (local, role) in [
            ("self", "the caller"),
            (CALLER_PAGE, "the page the caller lends the body"),
            (crate::forge::contract::RESULT, "the call's result"),
            ("sce_started", "the time the call began"),
            ("sce_took", "the time the call took"),
            (CALLER_IDENTITY, "the identity of the call"),
            (
                CALLER_HANDLE,
                "the handle the world made of the call's identity",
            ),
        ] {
            scope.hold(local, role.to_string());
        }
        let shapes = param_shapes(&op.params, &mut scope, &what)?;
        let declared = names.params(l, &op.params, &mut Scope::new(m, Language::Rust), &what)?;
        // A call of an operation that waits is handed the identity of the call,
        // of which the world makes the handle the body is handed, and is held
        // to the engine's deadline, not to the caller's clock (docs/adr/0243,
        // D1); its preconditions are a function of their own, which the
        // machine asks where the call starts.
        // A call of an operation that pulls lends the body the page it writes
        // the changes into (docs/adr/0243, D2).
        let (spelled, handed) = match (op.waits, &op.pull) {
            (true, Some(_)) => (
                format!(
                    ", {CALLER_IDENTITY}: &[u8], {CALLER_PAGE}: &mut {}{declared}",
                    names.pull_page(&op.name)
                ),
                format!(", {CALLER_HANDLE}, {CALLER_PAGE}"),
            ),
            (true, None) => (
                format!(", {CALLER_IDENTITY}: &[u8]{declared}"),
                format!(", {CALLER_HANDLE}"),
            ),
            (false, _) => (declared.clone(), String::new()),
        };
        let within_us = if op.waits { None } else { call.within_us() };
        let lowered = |clauses: &[&ContractClause], word: &str, result: Option<Shape>| {
            let reading = Reading::at_the_call(shapes.clone(), result, &no_fields);
            clauses
                .iter()
                .map(|clause| {
                    Ok(serde_json::json!({
                        "rust": translator.condition(clause, &reading)?,
                        "clause": format!("{:?}", breach_clause(word, clause)),
                    }))
                })
                .collect::<Result<Vec<_>, ForgeError>>()
        };
        let requires = lowered(&call.requires, REQUIRES, None)?;
        let ensures = lowered(
            &call.ensures,
            ENSURES,
            op.result
                .as_ref()
                .map(|ty| Shape::of_result(ty, &names.records, Language::Rust)),
        )?;
        let mut doc = if op.waits {
            vec![
                vec![format!(
                    "The operation `{}`, which waits, checked at the call: `{CALLER_IDENTITY}` \
                     is the identity of the call, of which the world makes the handle the \
                     body is handed, and a breach of a clause that reads only its parameters \
                     and its result is a [`{}`].",
                    op.name,
                    names.fault_type()
                )],
                vec![
                    "It is called off the engine's thread, by the runner of the host, and \
                     the engine holds it to its `<sce:returns within>`, so the caller does \
                     not time it (docs/adr/0243, D1)."
                        .to_string(),
                ],
            ]
        } else {
            vec![vec![format!(
                "The operation `{}`, checked at the call: a breach of a clause that \
                 reads only its parameters and its result{} is a [`{}`].",
                op.name,
                if call.within_us().is_some() {
                    ", or a return later than it is due,"
                } else {
                    ""
                },
                names.fault_type()
            )]]
        };
        if op.pull.is_some() {
            doc.push(vec![format!(
                "It pulls: `{CALLER_PAGE}`, which the caller lends empty, holds after it the \
                 changes the body wrote, and a page that holds one unless the outcome is \
                 `{PULL_OUTCOME_PULLED}`, that holds another count than `{PULLED_CHANGES}`, \
                 or a `{PULLED_NEXT}` that holds a cursor unless the outcome is \
                 `{PULL_OUTCOME_PULLED}` is a [`{}`] (docs/adr/0243, D2).",
                names.fault_type()
            )]);
        }
        let pull = op.pull.as_ref().map(|_| {
            serde_json::json!({
                "page": CALLER_PAGE,
                "outcome": snake(PULLED_OUTCOME),
                "next": snake(PULLED_NEXT),
                "changes": snake(PULLED_CHANGES),
                "pulled": format!("{PULL_OUTCOME_PULLED:?}"),
                "empty_page": format!("{:?}", PULL_CLAUSE_EMPTY_PAGE),
                "counted": format!("{:?}", PULL_CLAUSE_COUNTED),
                "empty_next": format!("{:?}", PULL_CLAUSE_EMPTY_NEXT),
            })
        });
        let arguments: Vec<String> = op.params.iter().map(|p| snake(&p.name)).collect();
        items.push(serde_json::json!({
            "doc": rust_doc(&doc),
            "attrs": rust_fn_attrs(
                op.params.len() + 1 + usize::from(op.waits) + usize::from(op.pull.is_some())
            ),
            "ident": snake(&op.name),
            "operation": format!("{:?}", op.name),
            "params": spelled,
            "arguments": format!(
                "{handed}{}",
                arguments.iter().map(|a| format!(", {a}")).collect::<String>()
            ),
            "has_result": op.result.is_some(),
            "returns": op
                .result
                .as_ref()
                .map_or_else(|| "()".to_string(), |ty| names.slot(l, ty)),
            "requires": requires,
            "ensures": ensures,
            "within_us": within_us,
            "waits": op.waits,
            "pull": pull,
            "made": format!(
                "let {CALLER_HANDLE} = self.world.{}({CALLER_IDENTITY});",
                snake(CALL_HANDLE)
            ),
            "admit": seam_admit_ident(&op.name),
            "admit_attrs": rust_fn_attrs(op.params.len()),
            "admit_params": declared.strip_prefix(", ").unwrap_or(&declared),
            "admit_arguments": arguments.join(", "),
        }));
    }
    Ok(items)
}

/// The parameter of a checked call of an operation that waits the identity of
/// the call is handed in (docs/adr/0243, D1).
const CALLER_IDENTITY: &str = "sce_identity";

/// The parameter of a checked call of an operation that pulls the page the
/// caller lends the body is handed in (docs/adr/0243, D2).
const CALLER_PAGE: &str = "sce_page";

/// The parameter of the body of an operation that pulls that holds the page
/// the caller lends it (docs/adr/0243, D2).
const BODY_PAGE: &str = "page";

/// The clause a call of an operation that pulls breaches where its page holds
/// a change and its outcome is not `pulled` (docs/adr/0243, D2), as
/// `error.seam.contract` names it.
const PULL_CLAUSE_EMPTY_PAGE: &str = "ensures the page is empty unless the outcome is pulled";

/// The clause a call of an operation that pulls breaches where its page holds
/// another count of changes than its result's `changes` (docs/adr/0243, D2).
const PULL_CLAUSE_COUNTED: &str = "ensures the page holds result.changes changes";

/// The clause a call of an operation that pulls breaches where its result's
/// `next` holds a cursor and its outcome is not `pulled` (docs/adr/0243, D2).
const PULL_CLAUSE_EMPTY_NEXT: &str = "ensures result.next is empty unless the outcome is pulled";

/// The local of a checked call of an operation that waits that holds the
/// handle the world made of the call's identity.
const CALLER_HANDLE: &str = "sce_call";

/// An item of a trait: its documentation lines and its declaration.
fn item(doc: Vec<String>, decl: String) -> serde_json::Value {
    serde_json::json!({ "doc": doc, "attrs": Vec::<String>::new(), "decl": decl })
}

/// Clippy's `too_many_arguments` threshold: it lints a function of more
/// inputs than this, the receiver counted.
const CLIPPY_ARGUMENT_THRESHOLD: usize = 7;

/// The attributes of a generated Rust function that takes `arity` inputs, the
/// receiver counted. Each parameter is one the document declares, spelled as
/// the document spells it, or what a chain it declares is walked by, so a
/// signature past clippy's threshold is the document's and the lint is allowed
/// on it, as on every generated function past it.
pub(super) fn rust_fn_attrs(arity: usize) -> Vec<String> {
    if arity > CLIPPY_ARGUMENT_THRESHOLD {
        vec!["#[allow(clippy::too_many_arguments)]".to_string()]
    } else {
        Vec::new()
    }
}

/// A function of a Rust trait of the unit: its documentation lines, the
/// attributes of a function of `arity` inputs ([`rust_fn_attrs`]) and its
/// declaration.
fn rust_fn_item(doc: Vec<String>, arity: usize, decl: String) -> serde_json::Value {
    serde_json::json!({ "doc": doc, "attrs": rust_fn_attrs(arity), "decl": decl })
}

/// The types of the page of each operation of `m` that pulls (docs/adr/0243,
/// D2), each name taken in `module`: the change, an enumeration of one variant
/// per record its `page` names, holding the record's payload; the entry, the
/// change with the source's id of its item (`string[journal_origin]`) and the
/// source's version of it (`bytes[journal_version]`, D3); and the page, a list
/// of at most `journal_page` entries, each bound as this build resolved it.
fn pull_items(
    m: &SeamModel,
    l: &LangCtx,
    names: &RustNames,
    module: &mut Scope<'_>,
) -> Result<Vec<serde_json::Value>, ForgeError> {
    use crate::forge::journal::{
        ORIGIN_LIMIT, ORIGIN_LIMIT_WRITTEN, PAGE_LIMIT, PAGE_LIMIT_WRITTEN, VERSION_LIMIT,
        VERSION_LIMIT_WRITTEN,
    };
    let mut pulls = Vec::new();
    for op in &m.operations {
        let Some(pull) = &op.pull else {
            continue;
        };
        let change = names.pull_change(&op.name);
        let entry = names.pull_entry(&op.name);
        let page = names.pull_page(&op.name);
        for (ident, what) in [
            (&change, "the change"),
            (&entry, "the entry"),
            (&page, "the page"),
        ] {
            module.take(
                ident,
                format!("{what} of the page of the operation `{}`", op.name),
            )?;
        }
        let mut variants = Scope::new(m, Language::Rust);
        let mut cases = Vec::with_capacity(pull.page.len());
        for alias in &pull.page {
            let ident = filters::to_pascal_case(alias.clone());
            variants.take(
                &ident,
                format!(
                    "the change of the record `{alias}` of the operation `{}`",
                    op.name
                ),
            )?;
            cases.push(serde_json::json!({
                "alias": alias,
                "ident": ident,
                "ty": names.value(l, &TypeOf::Record { alias: alias.clone() }),
            }));
        }
        pulls.push(serde_json::json!({
            "operation": op.name,
            "change": change,
            "entry": entry,
            "page": page,
            "variants": cases,
            "origin_bound": crate::limits::resolve(ORIGIN_LIMIT, ORIGIN_LIMIT_WRITTEN),
            "version_bound": crate::limits::resolve(VERSION_LIMIT, VERSION_LIMIT_WRITTEN),
            "page_bound": crate::limits::resolve(PAGE_LIMIT, PAGE_LIMIT_WRITTEN),
            "derives_attr": crate::rust_derive_policy::RustDeriveCategory::EventSchemaPayload
                .derives_attr(),
        }));
    }
    Ok(pulls)
}

/// The Rust unit of a seam document (docs/adr/0170, D2, the Rust row): the
/// trait `<Seam>World` of the world's calls, a handle its associated type;
/// the trait `<Seam><W: <Seam>World>` of the operations, `init` among them
/// as `fn init(world: &mut W, ..) -> Result<Self, <Outcome>>`; the abstract
/// state's struct `<Seam>State` and its `initial()`; and the trait
/// `<Seam>Abstraction` of `abs` and `inv` (D3). A byte string is a
/// `<Seam>Bytes<N>`, the portable bounded bytes held in place, a text a
/// `<Seam>Text<N>`, the portable bounded text held in place, and a fixed
/// array `[T; N]`; an enumeration is its unit's type, through the
/// `use super::<snake>;` line of its import.
pub(super) fn render_seam_rust(
    env: &minijinja::Environment,
    m: &SeamModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let l = LangCtx::new(Language::Rust, imports);
    let names = RustNames::of(m).with_records(imports);
    let world_trait = names.world_trait();
    let operations_trait = names.operations_trait();
    let state_type = names.state_type();
    let abstraction_trait = names.abstraction_trait();
    let bounds = byte_bounds(m);

    let mut module = Scope::new(m, Language::Rust);
    module.take(&operations_trait, "the trait of the operations".to_string())?;
    module.take(&world_trait, "the trait of the world".to_string())?;
    module.take(&state_type, "the abstract state's type".to_string())?;
    module.take(
        &abstraction_trait,
        "the trait of the abstraction".to_string(),
    )?;
    let fault_type = names.fault_type();
    let calls_trait = names.calls_trait();
    let caller_type = names.caller_type();
    module.take(&fault_type, "the breach of a call".to_string())?;
    module.take(&calls_trait, "the trait of the checked calls".to_string())?;
    module.take(&caller_type, "the checked caller".to_string())?;
    module.take(
        SEALED_MODULE,
        "the module that seals the checked calls".to_string(),
    )?;
    for op in m.operations.iter().filter(|op| op.waits) {
        module.take(
            &seam_admit_ident(&op.name),
            format!(
                "the check of the preconditions of the operation `{}`",
                op.name
            ),
        )?;
    }
    let pulls = pull_items(m, &l, &names, &mut module)?;
    let mut byte_strings = Vec::with_capacity(bounds.len());
    for bound in &bounds {
        let ident = names.bytes(bound);
        let written = bound.written();
        module.take(&ident, format!("the type of a `bytes[{written}]`"))?;
        byte_strings.push(serde_json::json!({
            "ident": ident,
            "bound": bound.max,
            "written": written,
            "limit": bound.limit,
        }));
    }
    let mut texts = Vec::new();
    for bound in &text_bounds(m) {
        let ident = names.text(bound);
        let written = bound.written();
        module.take(&ident, format!("the type of a `string[{written}]`"))?;
        texts.push(serde_json::json!({
            "ident": ident,
            "bound": bound.max,
            "written": written,
            "limit": bound.limit,
        }));
    }

    // The world's trait: one associated type per handle, one method per call.
    let mut world_items = Vec::new();
    let mut handle_types = Scope::new(m, Language::Rust);
    for handle in &m.world.handles {
        let ident = names.handle(&handle.name);
        handle_types.take(&ident, format!("the handle `{}`", handle.name))?;
        world_items.push(item(
            rust_doc(&[vec![
                format!(
                    "The handle `{}`: a value the world gives and takes back.",
                    handle.name
                ),
                "An implementation, generic over its world, knows it by its name alone, so it \
                 neither copies, nor makes, nor computes with one."
                    .to_string(),
            ]]),
            format!("type {ident};"),
        ));
    }
    let mut calls = Scope::new(m, Language::Rust);
    // The world makes the handle of a call's identity, which the checked
    // caller hands the body of an operation that waits (docs/adr/0243, D1).
    if m.waits() {
        let ident = snake(CALL_HANDLE);
        calls.take(
            &ident,
            "the world's making of the handle of a call's identity".to_string(),
        )?;
        world_items.push(item(
            rust_doc(&[
                vec![format!(
                    "The handle `{CALL_HANDLE}` of the call whose identity is `identity` \
                     (docs/adr/0243, D1): what the checked caller hands the body of an \
                     operation that waits, made where the call runs."
                )],
                vec![
                    "`identity` is the platform's, the same for every start of one call, a \
                     start again after a restore among them; the world keeps under it what \
                     must outlive one attempt of the call, and the body never reads it."
                        .to_string(),
                ],
            ]),
            format!(
                "fn {ident}(&mut self, identity: &[u8]) -> Self::{};",
                names.handle(CALL_HANDLE)
            ),
        ));
    }
    for call in &m.world.calls {
        let ident = snake(&call.name);
        let what = format!("the world call `{}`", call.name);
        calls.take(&ident, what.clone())?;
        let mut params = Scope::new(m, Language::Rust);
        params.hold("self", "the world".to_string());
        let spelled = names.params(&l, &call.params, &mut params, &what)?;
        let returns = call
            .result
            .as_ref()
            .map(|ty| format!(" -> {}", names.slot(&l, ty)))
            .unwrap_or_default();
        world_items.push(rust_fn_item(
            rust_doc(&contract_paragraphs(
                world_call_head(call),
                &call.requires,
                &call.ensures,
                &[],
                None,
            )),
            call.params.len() + 1,
            format!("fn {ident}(&mut self{spelled}){returns};"),
        ));
    }
    // Each seam below: an accessor of its checked caller, whose operations are
    // world calls of this seam (docs/adr/0170, the amendment for the first
    // seam written above another, item 2).
    for below in &m.below {
        let ident = snake(&below.alias);
        let what = format!(
            "the accessor of the seam below imported as `{}`",
            below.alias
        );
        calls.take(&ident, what)?;
        let Some(import) = imports
            .iter()
            .find(|import| import.kind == "seam" && import.alias == below.alias)
        else {
            return Err(refused(
                m,
                format!("the seam below imported as `{}` was not read", below.alias),
            ));
        };
        let (below_calls, _) = seam_caller_names(&import.document_name);
        world_items.push(item(
            rust_doc(&[
                vec![format!(
                    "The seam `{}` below, imported as `{}`: its checked caller, which the world \
                     holds by value.",
                    import.document_name, below.alias
                )],
                vec![
                    "Each operation of it is a world call: its precondition the implementation \
                     keeps, its postcondition what the implementation may assume, and its \
                     abstract state and its world state are world state of this seam, which \
                     only its operations change."
                        .to_string(),
                ],
            ]),
            format!(
                "fn {ident}(&mut self) -> &mut dyn {}::{below_calls};",
                import.module
            ),
        ));
    }

    // The operations' trait: `init`, then each operation.
    let mut operation_items = Vec::new();
    let mut operations = Scope::new(m, Language::Rust);
    if let Some(init) = &m.init {
        operations.hold("init", "the init".to_string());
        let mut params = Scope::new(m, Language::Rust);
        params.hold("world", "the world".to_string());
        let spelled = names.params(&l, &init.params, &mut params, "the init")?;
        let outcome = names.slot(&l, &init.result);
        let what = if m.state.is_empty() {
            "The initialisation: `Ok` with the implementation's state, or the declared \
             failure the world refused it with."
                .to_string()
        } else {
            format!(
                "The initialisation: `Ok` with the implementation's state, whose abstraction \
                 is [`{state_type}::initial`], or the declared failure the world refused it with."
            )
        };
        operation_items.push(rust_fn_item(
            rust_doc(&contract_paragraphs(
                what,
                &init.requires,
                &init.ensures,
                &init.fails,
                None,
            )),
            init.params.len() + 1,
            format!("fn init(world: &mut W{spelled}) -> Result<Self, {outcome}>;"),
        ));
    }
    for op in &m.operations {
        let ident = snake(&op.name);
        let what = format!("the operation `{}`", op.name);
        operations.take(&ident, what.clone())?;
        let mut params = Scope::new(m, Language::Rust);
        params.hold("self", "the implementation".to_string());
        params.hold("world", "the world".to_string());
        // An operation that waits is handed its call's identity as the
        // world's handle (docs/adr/0243, D1), and one that pulls the page it
        // writes its changes into (D2).
        let mut call = String::new();
        if op.waits {
            params.hold(CALL_HANDLE, "the identity of the call".to_string());
            call.push_str(&format!(
                ", {CALL_HANDLE}: W::{}",
                names.handle(CALL_HANDLE)
            ));
        }
        if op.pull.is_some() {
            params.hold(BODY_PAGE, "the page the caller lends".to_string());
            call.push_str(&format!(
                ", {BODY_PAGE}: &mut {}",
                names.pull_page(&op.name)
            ));
        }
        let spelled = names.params(&l, &op.params, &mut params, &what)?;
        let returns = op
            .result
            .as_ref()
            .map(|ty| format!(" -> {}", names.slot(&l, ty)))
            .unwrap_or_default();
        let mut doc = contract_paragraphs(
            format!("The operation `{}`.", op.name),
            &op.requires,
            &op.ensures,
            &op.fails,
            op.returns_within_us,
        );
        if op.waits {
            doc.insert(
                1,
                vec![format!(
                    "It waits: a call of it ends off the engine's thread, and `{CALL_HANDLE}` \
                     is the identity of the call, which the implementation only moves to \
                     the world calls that take it (docs/adr/0243, D1)."
                )],
            );
        }
        if op.pull.is_some() {
            doc.insert(
                2,
                vec![format!(
                    "It pulls: the body writes into `{BODY_PAGE}`, which the caller lends \
                     empty, the source's changes after `cursor` in the source's order, and \
                     answers the cursor after them; a change it cannot read is `malformed` \
                     and ends the page where it is, since a pull never skips a change \
                     (docs/adr/0243, D2)."
                )],
            );
        }
        operation_items.push(rust_fn_item(
            rust_doc(&doc),
            op.params.len() + 2 + usize::from(op.waits) + usize::from(op.pull.is_some()),
            format!("fn {ident}(&mut self, world: &mut W{call}{spelled}){returns};"),
        ));
    }

    // The abstract state.
    let mut fields = Scope::new(m, Language::Rust);
    let mut state_fields = Vec::with_capacity(m.state.len());
    for field in &m.state {
        let ident = snake(&field.name);
        fields.take(&ident, format!("the field `{}`", field.name))?;
        state_fields.push(serde_json::json!({
            "ident": ident,
            "ty": names.value(&l, &field.sce_type),
            "initial": names.literal(&l, &field.initial, &field.sce_type),
        }));
    }

    let mut ctx = l.base_context(&m.name);
    ctx.insert("seam_name".into(), m.name.clone().into());
    ctx.insert(
        "rust_type_imports".into(),
        serde_json::json!(type_lines(m, imports)),
    );
    ctx.insert("byte_strings".into(), serde_json::json!(byte_strings));
    ctx.insert("texts".into(), serde_json::json!(texts));
    ctx.insert("pulls".into(), serde_json::json!(pulls));
    ctx.insert("world_trait".into(), world_trait.into());
    ctx.insert(
        "world_state".into(),
        serde_json::json!(m.world.state.iter().map(field_line).collect::<Vec<_>>()),
    );
    ctx.insert("world_items".into(), serde_json::json!(world_items));
    ctx.insert("operations_trait".into(), operations_trait.into());
    ctx.insert("operation_items".into(), serde_json::json!(operation_items));
    ctx.insert("has_state".into(), (!m.state.is_empty()).into());
    ctx.insert("state_type".into(), state_type.into());
    ctx.insert(
        "state_lines".into(),
        serde_json::json!(m.state.iter().map(field_line).collect::<Vec<_>>()),
    );
    ctx.insert(
        "state_derives_attr".into(),
        crate::rust_derive_policy::RustDeriveCategory::SeamAbstractState
            .derives_attr()
            .into(),
    );
    ctx.insert("state_fields".into(), serde_json::json!(state_fields));
    ctx.insert("abstraction_trait".into(), abstraction_trait.into());
    ctx.insert("fault_type".into(), fault_type.into());
    ctx.insert("calls_trait".into(), calls_trait.into());
    ctx.insert("caller_type".into(), caller_type.into());
    ctx.insert("sealed_module".into(), SEALED_MODULE.into());
    ctx.insert(
        "call_items".into(),
        serde_json::json!(caller_items(m, &l, &names)?),
    );
    l.render(env, "seam", ctx)
}

// ── C11 ────────────────────────────────────────────────────────

/// The C11 unit of a seam document (docs/adr/0170, D2, the C11 row): a header
/// of the world's type `<seam>_world_t` and its calls' prototypes
/// `<seam>_world_<call>`, each handle as a pointer to an incomplete `struct`
/// the world completes; the implementation's type `<seam>_t`, which a
/// deployment completes, with the prototypes `<seam>_init` and
/// `<seam>_<operation>`; the abstract state's `struct`, its initial value
/// `<seam>_initial_state`, and the abstraction's prototypes `<seam>_abstract`
/// and `<seam>_invariant` (D3). A byte string and a text are the buffer of
/// their bound a `sce-static` machine holds one in, and a fixed array a
/// `struct` of it; each is passed by a pointer to the caller's and returned
/// as a value.
pub(super) fn render_seam_c11(
    env: &minijinja::Environment,
    m: &SeamModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    refuse_waiting_in_c11(m)?;
    // A seam above another holds the checked caller of each seam below in its
    // world. The C11 header of a seam has that caller, and the world of a seam
    // above another does not answer it yet, nor does the CBMC harness of its
    // body describe the seam below (docs/adr/0170, the amendment for a C11
    // machine that calls a seam, which records what remains).
    if let Some(below) = m.below.first() {
        return Err(refused(
            m,
            format!(
                "the seam below imported as `{}` is a world call of this seam through its \
                 checked caller, which the world of a C11 seam does not answer and the harness \
                 of its body does not describe (docs/adr/0170, the amendment for a C11 machine \
                 that calls a seam, records what remains of it); a seam above another is \
                 generated for Rust",
                below.alias
            ),
        ));
    }
    let l = LangCtx::new(Language::C11, imports);
    let names = CNames::of(m).with_records(imports);
    let p = &names.prefix;
    let impl_type = format!("{p}_t");
    let world_type = format!("{p}_world_t");
    let state_type = format!("{p}_state_t");
    let mut global = Scope::new(m, Language::C11);
    global.take(&impl_type, "the implementation's type".to_string())?;
    global.take(&world_type, "the world's type".to_string())?;
    global.take(&format!("{p}_invariant"), "the invariant".to_string())?;
    if !m.state.is_empty() {
        global.take(&state_type, "the abstract state's type".to_string())?;
        global.take(
            &format!("{p}_initial_state"),
            "the initial state".to_string(),
        )?;
        global.take(&format!("{p}_abstract"), "the abstraction".to_string())?;
    }

    // The fixed arrays the seam's types write, each once; the lists of a
    // count likewise; and what the header declares for each value that may be
    // absent, once (docs/adr/0170, the amendment for a value that may be
    // absent, item 4).
    let mut arrays: Vec<serde_json::Value> = Vec::new();
    let mut lists: Vec<serde_json::Value> = Vec::new();
    let mut holds_optional = false;
    let mut optional_defs: Vec<String> = Vec::new();
    for ty in m.types() {
        match ty.value() {
            Some(TypeOf::List { elem, max }) => {
                let (ident, held) = if fixed(max) {
                    (names.array(elem, max.max), &mut arrays)
                } else {
                    (names.list(elem, max.max), &mut lists)
                };
                if held.iter().any(|a| a["ident"] == ident.as_str()) {
                    continue;
                }
                global.take(&ident, format!("the type of a `{}`", ty))?;
                held.push(serde_json::json!({
                    "ident": ident,
                    "elem": names.value(&l, elem),
                    "bound": max.max,
                    "written": ty.to_string(),
                }));
            }
            Some(TypeOf::Optional { elem }) => {
                holds_optional = true;
                let declaration = names.optional(&l, elem).declaration;
                if !declaration.is_empty() && !optional_defs.contains(&declaration) {
                    optional_defs.push(declaration);
                }
            }
            _ => {}
        }
    }

    // The texts whose bound the document names, likewise.
    let mut named_texts: Vec<serde_json::Value> = Vec::new();
    for bound in text_bounds(m).iter().filter(|b| b.limit.is_some()) {
        let ident = names.text(bound);
        let of = names.text_of(bound);
        let written = bound.written();
        global.take(&ident, format!("the type of a `string[{written}]`"))?;
        global.take(&of, format!("the fill function of a `string[{written}]`"))?;
        named_texts.push(serde_json::json!({
            "ident": ident,
            "of": of,
            "written": written,
            "limit": bound.limit,
            "storage": crate::forge::static_lowering::c_string_storage_type(bound.max),
            "storage_of": crate::forge::static_lowering::c_string_storage_of(bound.max),
        }));
    }

    // The byte strings whose bound the document names, each a type of its own
    // named by the limit, over the buffer of the number the build resolved it to.
    let mut named_bytes: Vec<serde_json::Value> = Vec::new();
    for bound in byte_bounds(m).iter().filter(|b| b.limit.is_some()) {
        let ident = names.bytes(bound);
        let of = names.bytes_of(bound);
        let written = bound.written();
        global.take(&ident, format!("the type of a `bytes[{written}]`"))?;
        global.take(&of, format!("the fill function of a `bytes[{written}]`"))?;
        named_bytes.push(serde_json::json!({
            "ident": ident,
            "of": of,
            "written": written,
            "limit": bound.limit,
            "storage": crate::forge::static_lowering::c_bytes_storage_type(bound.max),
            "storage_of": crate::forge::static_lowering::c_bytes_storage_of(bound.max),
        }));
    }

    let mut handles = Vec::with_capacity(m.world.handles.len());
    for handle in &m.world.handles {
        let ident = names.handle(&handle.name);
        global.take(&ident, format!("the handle `{}`", handle.name))?;
        handles.push(serde_json::json!({
            "name": handle.name,
            "tag": format!("{p}_{}", snake(&handle.name)),
            "ident": ident,
        }));
    }

    let mut calls = Vec::with_capacity(m.world.calls.len());
    for call in &m.world.calls {
        let ident = format!("{p}_world_{}", snake(&call.name));
        let what = format!("the world call `{}`", call.name);
        global.take(&ident, what.clone())?;
        let mut params = Scope::new(m, Language::C11);
        params.hold("world", "the world".to_string());
        let spelled = names.params(&l, &call.params, &mut params, &what)?;
        let returns = call
            .result
            .as_ref()
            .map(|ty| names.slot(&l, ty))
            .unwrap_or_else(|| "void".to_string());
        calls.push(item(
            c_doc(&contract_paragraphs(
                world_call_head(call),
                &call.requires,
                &call.ensures,
                &[],
                None,
            )),
            format!("{returns} {ident}({world_type} *world{spelled});"),
        ));
    }

    let mut operations = Vec::with_capacity(m.operations.len() + 1);
    if let Some(init) = &m.init {
        let ident = format!("{p}_init");
        global.take(&ident, "the init".to_string())?;
        let mut params = Scope::new(m, Language::C11);
        params.hold("self", "the implementation".to_string());
        params.hold("world", "the world".to_string());
        let spelled = names.params(&l, &init.params, &mut params, "the init")?;
        let what = if m.state.is_empty() {
            "The initialisation: its success with the implementation's state made in \
             `*self`, or the declared failure the world refused it with, `*self` made of \
             nothing."
                .to_string()
        } else {
            format!(
                "The initialisation: its success with the implementation's state made in \
                 `*self`, whose abstraction is `{p}_initial_state()`, or the declared failure \
                 the world refused it with, `*self` made of nothing."
            )
        };
        operations.push(item(
            c_doc(&contract_paragraphs(
                what,
                &init.requires,
                &init.ensures,
                &init.fails,
                None,
            )),
            format!(
                "{} {ident}({impl_type} *self, {world_type} *world{spelled});",
                names.slot(&l, &init.result)
            ),
        ));
    }
    for op in &m.operations {
        let ident = format!("{p}_{}", snake(&op.name));
        let what = format!("the operation `{}`", op.name);
        global.take(&ident, what.clone())?;
        let mut params = Scope::new(m, Language::C11);
        params.hold("self", "the implementation".to_string());
        params.hold("world", "the world".to_string());
        let spelled = names.params(&l, &op.params, &mut params, &what)?;
        let returns = op
            .result
            .as_ref()
            .map(|ty| names.slot(&l, ty))
            .unwrap_or_else(|| "void".to_string());
        operations.push(item(
            c_doc(&contract_paragraphs(
                format!("The operation `{}`.", op.name),
                &op.requires,
                &op.ensures,
                &op.fails,
                op.returns_within_us,
            )),
            format!("{returns} {ident}({impl_type} *self, {world_type} *world{spelled});"),
        ));
    }

    let mut fields = Scope::new(m, Language::C11);
    let mut state_fields = Vec::with_capacity(m.state.len());
    let mut initial = Vec::new();
    for field in &m.state {
        let ident = snake(&field.name);
        fields.take(&ident, format!("the field `{}`", field.name))?;
        state_fields.push(format!("{} {ident};", names.value(&l, &field.sce_type)));
        names.initial_writes(
            &l,
            &format!("state.{ident}"),
            &field.initial,
            &field.sce_type,
            &mut initial,
        );
    }

    let caller_type = names.caller_type();
    global.take(&caller_type, "the checked caller's type".to_string())?;
    let (call_items, entry_items) = c_caller_items(m, &l, &names, &mut global)?;

    // One buffer per number, which a named bound and a written one of the
    // same number share.
    let mut storages: Vec<u32> = byte_bounds(m).iter().map(|b| b.max).collect();
    storages.dedup();
    let mut text_storages: Vec<u32> = text_bounds(m).iter().map(|b| b.max).collect();
    text_storages.dedup();
    let mut ctx = l.base_context(&m.name);
    ctx.insert("seam_name".into(), m.name.clone().into());
    ctx.insert("prefix".into(), p.clone().into());
    ctx.insert("holds_bytes".into(), (!storages.is_empty()).into());
    ctx.insert(
        "c_type_includes".into(),
        serde_json::json!(type_lines(m, imports)),
    );
    ctx.insert(
        "bytes_defs".into(),
        serde_json::json!(storages
            .iter()
            .map(|bound| crate::forge::static_lowering::c_bytes_storage_def(*bound))
            .collect::<Vec<_>>()),
    );
    ctx.insert("named_bytes".into(), serde_json::json!(named_bytes));
    ctx.insert(
        "string_defs".into(),
        serde_json::json!(text_storages
            .iter()
            .map(|bound| crate::forge::static_lowering::c_string_storage_def(*bound))
            .collect::<Vec<_>>()),
    );
    ctx.insert("named_texts".into(), serde_json::json!(named_texts));
    ctx.insert("arrays".into(), serde_json::json!(arrays));
    ctx.insert("lists".into(), serde_json::json!(lists));
    ctx.insert("holds_optional".into(), holds_optional.into());
    ctx.insert("optional_defs".into(), serde_json::json!(optional_defs));
    ctx.insert("world_type".into(), world_type.into());
    ctx.insert(
        "world_state".into(),
        serde_json::json!(m.world.state.iter().map(field_line).collect::<Vec<_>>()),
    );
    ctx.insert("handles".into(), serde_json::json!(handles));
    ctx.insert("calls".into(), serde_json::json!(calls));
    ctx.insert("impl_type".into(), impl_type.into());
    ctx.insert("operations".into(), serde_json::json!(operations));
    ctx.insert("has_state".into(), (!m.state.is_empty()).into());
    ctx.insert("state_type".into(), state_type.into());
    ctx.insert(
        "state_lines".into(),
        serde_json::json!(m.state.iter().map(field_line).collect::<Vec<_>>()),
    );
    ctx.insert("state_fields".into(), serde_json::json!(state_fields));
    ctx.insert("initial_state".into(), serde_json::json!(initial));
    ctx.insert("caller_type".into(), caller_type.into());
    ctx.insert("seam_literal".into(), c_string(&m.name).into());
    ctx.insert(
        "defined".into(),
        super::seam_contract::C_CALL_DEFINED.into(),
    );
    ctx.insert("call_items".into(), serde_json::json!(call_items));
    ctx.insert("entries_macro".into(), names.entries_macro().into());
    // Whether an entry carries a value that may be absent, which the header
    // then says the form of.
    ctx.insert(
        "entries_carry_absent".into(),
        entry_items
            .iter()
            .any(|entry| entry["absent"].as_bool() == Some(true))
            .into(),
    );
    // Whether an entry takes a list of a count, likewise.
    ctx.insert(
        "entries_carry_list".into(),
        entry_items
            .iter()
            .any(|entry| entry["list"].as_bool() == Some(true))
            .into(),
    );
    ctx.insert("entry_items".into(), serde_json::json!(entry_items));
    l.render(env, "seam", ctx)
}

/// The names the function of a checked call holds for itself, each with what
/// it is: a parameter of the document that meets one is refused by name.
/// `result` is the name a contract reads the call's result by, so the local
/// that holds the body's answer has it, and the place the answer is handed
/// back through has a name of the header's own.
const C_CALL_LOCALS: &[(&str, &str)] = &[
    ("sce_seam_caller", "the caller"),
    (crate::forge::contract::RESULT, "the call's result"),
    (
        "sce_seam_result",
        "the place the call's result is answered in",
    ),
    ("sce_seam_fault", "the place a breach is answered in"),
    (
        super::seam_contract::C_CALL_DEFINED,
        "the flag of a clause that has no value",
    ),
    ("sce_seam_started", "the time the call began"),
    ("sce_seam_took", "the time the call took"),
];

/// The checked calls of `m` ([`checked_calls`]) as the checked caller of its
/// C11 header writes each (docs/adr/0170, the amendment for a C11 machine that
/// calls a seam): the function `<seam>_call_<operation>`, taken in `global`,
/// its parameters as the operation's own function takes them, its result's
/// type, the clauses checked before and after the body runs, each in C11 as it
/// runs ([`super::seam_contract::Dialect::C11Call`]), and the time it returns
/// within. A breach names the seam, the operation and the clause as the Rust
/// caller's does ([`breach_clause`]). Beside them, the entry over each call
/// that has one ([`c_entry_item`]), in the same order.
fn c_caller_items(
    m: &SeamModel,
    l: &LangCtx,
    names: &CNames,
    global: &mut Scope<'_>,
) -> Result<(Vec<serde_json::Value>, Vec<serde_json::Value>), ForgeError> {
    use super::seam_contract::{Named, Reading, Shape, Translator};
    let enum_aliases: std::collections::BTreeSet<String> =
        m.enum_aliases().into_iter().map(str::to_string).collect();
    let translator = Translator::c11_call(m, l, &enum_aliases);
    let no_fields = BTreeMap::new();
    let p = &names.prefix;
    let mut items = Vec::new();
    let mut entries = Vec::new();
    for call in checked_calls(m, &translator)? {
        let op = call.operation;
        let what = format!("the operation `{}`", op.name);
        let function = names.call(&op.name);
        global.take(&function, format!("the checked call of {what}"))?;
        let mut scope = Scope::new(m, Language::C11);
        for (local, role) in C_CALL_LOCALS {
            scope.hold(local, role.to_string());
        }
        let spelled = names.params(l, &op.params, &mut scope, &what)?;
        // A clause reads a parameter passed by a pointer through the pointer.
        let shapes: BTreeMap<String, Named> = op
            .params
            .iter()
            .map(|param| {
                let ident = snake(&param.name);
                let place = if by_pointer(&param.sce_type) {
                    format!("(*{ident})")
                } else {
                    ident
                };
                (
                    param.name.clone(),
                    Named::new(place, Shape::of(&param.sce_type)),
                )
            })
            .collect();
        let lowered = |clauses: &[&ContractClause], word: &str, result: Option<Shape>| {
            let reading = Reading::at_the_call(shapes.clone(), result, &no_fields);
            clauses
                .iter()
                .map(|clause| {
                    Ok(serde_json::json!({
                        "c": translator.condition(clause, &reading)?,
                        "clause": c_string(&breach_clause(word, clause)),
                    }))
                })
                .collect::<Result<Vec<_>, ForgeError>>()
        };
        let requires = lowered(&call.requires, REQUIRES, None)?;
        let ensures = lowered(
            &call.ensures,
            ENSURES,
            op.result
                .as_ref()
                .map(|ty| Shape::of_result(ty, &names.records, Language::C11)),
        )?;
        let within_us = call.within_us();
        let checks = !requires.is_empty() || !ensures.is_empty();
        let faults = checks || within_us.is_some();
        let mut doc = vec![
            format!("The operation `{}`, checked at the call.", op.name),
            if op.result.is_some() {
                "True when the call kept its contract, with `*sce_seam_result` its result."
            } else {
                "True when the call kept its contract."
            }
            .to_string(),
        ];
        if faults {
            doc.push(
                if op.result.is_some() {
                    "False, with `*sce_seam_fault` the breach and `*sce_seam_result` as it was,"
                } else {
                    "False, with `*sce_seam_fault` the breach,"
                }
                .to_string(),
            );
            doc.push(
                match (checks, within_us.is_some()) {
                    (true, true) => {
                        "when a clause that reads only its parameters and its result did not \
                         hold, or it returned later than it is due."
                    }
                    (true, false) => {
                        "when a clause that reads only its parameters and its result did not hold."
                    }
                    (false, _) => "when it returned later than it is due.",
                }
                .to_string(),
            );
        } else {
            doc.push(
                "It declares no clause a call checks and no time to return within, so it is \
                 never false."
                    .to_string(),
            );
        }
        // The entry over the call, after the call's own names are judged, so
        // a name both would refuse is refused as the call's.
        if let Some(shape) = EntryShape::of(op, &names.records) {
            entries.push(c_entry_item(m, l, names, global, op, &shape)?);
        }
        items.push(serde_json::json!({
            "doc": c_doc(&[doc]),
            "function": function,
            "body": format!("{p}_{}", snake(&op.name)),
            "operation": c_string(&op.name),
            "params": spelled,
            "arguments": op
                .params
                .iter()
                .map(|param| format!(", {}", snake(&param.name)))
                .collect::<String>(),
            "returns": op.result.as_ref().map(|ty| names.slot(l, ty)),
            "result_param": op
                .result
                .as_ref()
                .map(|ty| format!(", {} *sce_seam_result", names.slot(l, ty)))
                .unwrap_or_default(),
            "requires": requires,
            "ensures": ensures,
            "within_us": within_us,
            "checks": checks,
            "faults": faults,
        }));
    }
    Ok((items, entries))
}

/// The local the function of an entry holds the breach of its call in.
const ENTRY_FAULT: &str = "sce_seam_fault";

/// The local the function of an entry holds what its call answered in.
const ENTRY_ANSWER: &str = "sce_seam_answer";

/// The names the function of an entry holds for itself, beside the places it
/// answers through ([`entry_places`]) and the locals it holds an argument in,
/// each with what it is: a parameter of the document that meets one is refused
/// by name.
const C_ENTRY_LOCALS: &[(&str, &str)] = &[
    (ENTRY_CALLER, "the caller"),
    (ENTRY_CLAUSE, "the place a broken clause is answered in"),
    (ENTRY_WITHIN_US, "the place the time allowed is answered in"),
    (ENTRY_TOOK_US, "the place the time taken is answered in"),
    (ENTRY_FAULT, "the breach of the call"),
    (ENTRY_ANSWER, "what the call answered"),
];

/// The entry of the operation `op` of `m`, whose shape is `shape`, as the
/// seam's C11 header declares and defines it (docs/adr/0170, the amendment for
/// a C++ machine that calls a seam): the function `<seam>_enter_<operation>`,
/// taken in `global`; `prototype`, its declaration
/// ([`crate::forge::seam_names::EntryShape::prototype`]); `body`, the lines of its definition; and
/// `absent`, whether a value that may be absent crosses it. The
/// body holds a byte string and a text in the seam's own type of each, filled
/// as a C11 machine fills it, makes the operation's checked call, answers the
/// breach of a call that broke its contract with every place of the answer as
/// it was, and hands the answer of a call that kept it back value by value
/// (`sce/seam_call.h`).
fn c_entry_item(
    m: &SeamModel,
    l: &LangCtx,
    names: &CNames,
    global: &mut Scope<'_>,
    op: &SeamOperation,
    shape: &EntryShape<'_>,
) -> Result<serde_json::Value, ForgeError> {
    let what = format!("the operation `{}`", op.name);
    let function = names.entry(&op.name);
    global.take(&function, format!("the entry of {what}"))?;
    let held = |ident: &str| format!("sce_seam_held_{ident}");
    let view = |ident: &str| format!("sce_seam_view_{ident}");
    let at = |ident: &str| format!("sce_seam_at_{ident}");
    // Every name of the function's own is held before a parameter of the
    // document is taken, so one that meets any of them is refused.
    let mut scope = Scope::new(m, Language::C11);
    for (local, role) in C_ENTRY_LOCALS {
        scope.hold(local, role.to_string());
    }
    for (field, _) in &shape.answers {
        let EntryPlaces { out, cap, len, has } = entry_places(*field);
        for place in [out, cap, len, has] {
            scope.hold(
                &place,
                "a place the call's answer is handed back through".to_string(),
            );
        }
    }
    for (ident, _) in &shape.params {
        scope.hold(&held(ident), "the local an argument is held in".to_string());
        scope.hold(&view(ident), "the view of an argument's bytes".to_string());
        scope.hold(
            &entry_len(ident),
            "the count of an argument's bytes or elements".to_string(),
        );
        scope.hold(
            &at(ident),
            "the place of an element of an argument".to_string(),
        );
        scope.hold(
            &entry_has(ident),
            "whether an argument that may be absent is present".to_string(),
        );
    }
    for param in &op.params {
        scope.take(
            &snake(&param.name),
            format!("the parameter `{}` of {what}", param.name),
        )?;
    }

    let mut body = vec![format!(
        "sce_seam_fault_t {ENTRY_FAULT} = {SEAM_C_NO_FAULT};"
    )];
    let mut arguments = String::new();
    for (param, (ident, crossing)) in op.params.iter().zip(&shape.params) {
        let sequence = param.sce_type.value().and_then(|ty| seam_c_sequence(m, ty));
        match (crossing, sequence) {
            (EntryCrossing::Plain(_), _) => arguments.push_str(&format!(", {ident}")),
            (EntryCrossing::Number, _) => {
                arguments.push_str(&format!(", ({}){ident}", names.slot(l, &param.sce_type)));
            }
            (EntryCrossing::Bytes, Some((ty, of))) => {
                body.push(format!(
                    "const sce_forge_bytes_view_t {} = {{ {ident}, {} }};",
                    view(ident),
                    entry_len(ident)
                ));
                body.push(format!(
                    "const {ty} {} = {of}({});",
                    held(ident),
                    view(ident)
                ));
                arguments.push_str(&format!(", &{}", held(ident)));
            }
            (EntryCrossing::Text, Some((ty, of))) => {
                body.push(format!("const {ty} {} = {of}({ident});", held(ident)));
                arguments.push_str(&format!(", &{}", held(ident)));
            }
            (EntryCrossing::Bytes | EntryCrossing::Text, None) => unreachable!(
                "a byte string and a text have a type of the seam's header (seam_c_sequence)"
            ),
            // A value that may be absent is held in the struct the operation
            // takes it in, filled member by member: absent, it is not present
            // and its value zero, as `sce/c/forge/optional.h` says one is.
            (EntryCrossing::Absent(_), _) => {
                let ty = names.slot(l, &param.sce_type);
                body.push(format!("{ty} {};", held(ident)));
                body.push(format!(
                    "sce_seam_clear(&{held}, sizeof({held}));",
                    held = held(ident)
                ));
                body.push(format!("if ({}) {{", entry_has(ident)));
                body.push(format!("    {}.present = true;", held(ident)));
                body.push(format!("    {}.value = {ident};", held(ident)));
                body.push("}".to_string());
                arguments.push_str(&format!(", {}", held(ident)));
            }
            // A byte string that may be absent is held in the struct the
            // operation takes it in, cleared, and filled where it is present
            // with the bytes given, no more than its buffer holds: the machine
            // that calls the entry proved its value fits the parameter's bound.
            (EntryCrossing::AbsentBytes, _) => {
                let ty = names.slot(l, &param.sce_type);
                let (held, len) = (held(ident), entry_len(ident));
                body.push(format!("{ty} {held};"));
                body.push(format!("sce_seam_clear(&{held}, sizeof({held}));"));
                body.push(format!("if ({}) {{", entry_has(ident)));
                body.push(format!("    {held}.present = true;"));
                body.push(format!(
                    "    {held}.value.len = {len} < sizeof({held}.value.data) ? {len} : \
                     sizeof({held}.value.data);"
                ));
                body.push(format!(
                    "    (void)sce_seam_copy_bytes({held}.value.data, sizeof({held}.value.data), \
                     {ident}, {held}.value.len, {held}.value.len);"
                ));
                body.push("}".to_string());
                arguments.push_str(&format!(", &{held}"));
            }
            (EntryCrossing::AbsentText, _) => {
                unreachable!("no entry takes a text that may be absent (EntryShape::of)")
            }
            // A list of a count is held in the struct the operation takes it
            // in, filled element by element, a text through the function that
            // fills its buffer: the count it holds is the count copied, which
            // is the count given, since the machine that calls the entry
            // proved its list fits the parameter's bound.
            (EntryCrossing::Listed(_) | EntryCrossing::ListedTexts, _) => {
                let Some(TypeOf::List { elem, max }) = param.sce_type.value() else {
                    unreachable!("a list of a count crosses as one (EntryCrossing::of)")
                };
                let (held, at) = (held(ident), at(ident));
                let element = match seam_c_sequence(m, elem) {
                    Some((_, of)) => format!("{of}({ident}[{at}])"),
                    None => format!("{ident}[{at}]"),
                };
                body.push(format!("{} {held};", names.slot(l, &param.sce_type)));
                body.push(format!("sce_seam_clear(&{held}, sizeof({held}));"));
                body.push(format!(
                    "for (size_t {at} = 0u; {at} < {} && {at} < {}u; ++{at}) {{",
                    entry_len(ident),
                    max.max
                ));
                body.push(format!("    {held}.items[{at}] = {element};"));
                body.push(format!("    {held}.len = {at} + 1u;"));
                body.push("}".to_string());
                arguments.push_str(&format!(", &{held}"));
            }
        }
    }
    if let Some(result) = &op.result {
        body.push(format!("{} {ENTRY_ANSWER};", names.slot(l, result)));
        body.push(format!(
            "sce_seam_clear(&{ENTRY_ANSWER}, sizeof({ENTRY_ANSWER}));"
        ));
        arguments.push_str(&format!(", &{ENTRY_ANSWER}"));
    }
    body.push(format!(
        "if (!{}({ENTRY_CALLER}{arguments}, &{ENTRY_FAULT})) {{",
        names.call(&op.name)
    ));
    body.push(format!("    *{ENTRY_CLAUSE} = {ENTRY_FAULT}.clause;"));
    body.push(format!("    *{ENTRY_WITHIN_US} = {ENTRY_FAULT}.within_us;"));
    body.push(format!("    *{ENTRY_TOOK_US} = {ENTRY_FAULT}.took_us;"));
    body.push(format!("    return (int){ENTRY_FAULT}.kind;"));
    body.push("}".to_string());
    for (field, crossing) in &shape.answers {
        let EntryPlaces { out, cap, len, has } = entry_places(*field);
        let answered = match field {
            Some(field) => format!(
                "{ENTRY_ANSWER}.{}",
                event_schema_field_ident(field, Language::C11)
            ),
            None => ENTRY_ANSWER.to_string(),
        };
        body.push(match crossing {
            EntryCrossing::Plain(_) => format!("*{out} = {answered};"),
            EntryCrossing::Number => format!("*{out} = (uint64_t){answered};"),
            EntryCrossing::Bytes => format!(
                "*{len} = sce_seam_copy_bytes({out}, {cap}, {answered}.data, {answered}.len, \
                 sizeof({answered}.data));"
            ),
            EntryCrossing::Text => format!(
                "sce_seam_copy_text({out}, {cap}, {answered}.data, sizeof({answered}.data) - 1u);"
            ),
            // The value of one that is absent is zero, which the body's answer
            // was cleared to, and is read by no caller.
            EntryCrossing::Absent(_) => {
                format!("*{has} = {answered}.present; *{out} = {answered}.value;")
            }
            EntryCrossing::AbsentText => format!(
                "*{has} = {answered}.present; sce_seam_copy_text({out}, {cap}, \
                 {answered}.value.data, sizeof({answered}.value.data) - 1u);"
            ),
            // The count of one that is absent is none; a present one's is the
            // body's own, which a caller holds to its bound, as a byte
            // string's.
            EntryCrossing::AbsentBytes => format!(
                "*{has} = {answered}.present; *{len} = {answered}.present ? \
                 sce_seam_copy_bytes({out}, {cap}, {answered}.value.data, {answered}.value.len, \
                 sizeof({answered}.value.data)) : 0u;"
            ),
            EntryCrossing::Listed(_) | EntryCrossing::ListedTexts => {
                unreachable!("no entry answers a list of a count (EntryShape::of)")
            }
        });
    }
    body.push("return (int)SCE_SEAM_FAULT_NONE;".to_string());
    Ok(serde_json::json!({
        "doc": c_doc(&[vec![format!(
            "The entry of the operation `{}`: its checked call, `{}`, behind types C and \
             C++ spell alike.",
            op.name,
            names.call(&op.name)
        )]]),
        "prototype": shape.prototype(&function, &names.caller_struct()),
        "body": body,
        "absent": shape.carries_absent(),
        "list": shape.carries_list(),
    }))
}
