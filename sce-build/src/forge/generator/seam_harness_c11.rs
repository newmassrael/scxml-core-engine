// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The CBMC harness of one C11 implementation of a seam (docs/adr/0170, D3 and
//! D4, and the amendment of order step 4), generated from the seam's document
//! by `forge/c/seam_harness.c.jinja2`.
//!
//! The harness is one translation unit that includes the seam's header and then
//! the body's file, so it names the `struct` only that file completes; the judge
//! (`formal::seams`) writes it beside a copy of that file and never writes the
//! work tree. It proves the body a data refinement of the seam by the two
//! obligations the Kani harness of a Rust body proves (`seam_harness`), each a
//! function CBMC is run on:
//!
//! - `sce_seam_proof_init`: from the world's declared initial state and any
//!   arguments under the precondition, a success establishes `inv` and
//!   `abs(c) = initial`, a failure is a declared one, and the postcondition and
//!   the frame of the world hold either way;
//! - `sce_seam_proof_operation_<op>`: from any state `inv` admits, any world
//!   state and any arguments under the precondition, the operation keeps `inv`,
//!   its postcondition holds of `abs` before and after, and every field of the
//!   abstract state and of the world it does not name is unchanged.
//!
//! The world is the seam's world as its contracts describe it: the harness
//! completes `struct <seam>_world` with the world state, and each call asserts its
//! precondition, chooses its result and the fields its postcondition names,
//! and assumes its postcondition. A local CBMC is given no value of is any
//! value of its type, which is how a value is chosen.
//!
//! A C11 body is no member of a crate, so nothing is generic over its world
//! and no field list is read of it: the body's own `struct` is left as CBMC
//! finds it, any value of each field, and `inv` is assumed of it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::seam_contract::{c_same, quoted, Named, Reading, Shape, Translator};
use super::seam_harness::lengths;
use super::seam_interface::{refused, snake, variant, CNames, Scope};
use super::seam_world::shapes;
use super::*;
use crate::forge::contract::{OLD, RESULT};
use crate::forge::seam::{successes, Enumeration};
use crate::forge::value_type::{TypeOf, ValueType};
use crate::generator::Language;

/// The function of the harness of the init.
pub const C11_HARNESS_INIT: &str = "sce_seam_proof_init";

/// The start of the name of the function of the harness of an operation, which
/// the operation's name ends.
const OPERATION_HARNESS: &str = "sce_seam_proof_operation_";

/// The start of every name the harness takes for itself, which no name of the
/// seam's may take.
const HARNESS_NAMES: &str = "sce_seam_proof";

/// The names the harness takes at the level of its translation unit.
const UNIT_NAMES: &[(&str, &str)] = &[
    (
        "sce_seam_proof_view_t",
        "the harness's view of a byte string",
    ),
    ("sce_seam_proof_view", "the harness's view of a byte string"),
    (
        "sce_seam_proof_same_bytes",
        "the harness's comparison of two byte strings",
    ),
    (
        "sce_seam_proof_slice",
        "the harness's part of a byte string",
    ),
    (C11_HARNESS_INIT, "the harness of the init"),
];

/// The names a function of the harness takes for its own locals, beside a
/// contract's parameters.
const LOCAL_NAMES: &[(&str, &str)] = &[
    ("world", "the harness's world"),
    ("world_before", "the harness's world before the call"),
    ("body", "the harness's body"),
    ("before", "the harness's abstract state before the call"),
    ("after", "the harness's abstract state after the call"),
    ("initial", "the harness's initial abstract state"),
    ("result", "the harness's result"),
];

/// The names a world call of the harness takes for its own locals.
const CALL_NAMES: &[(&str, &str)] = &[
    ("world", "the world"),
    ("old", "the world state before the call"),
    ("chosen", "the value the call chooses of a field"),
    ("result", "the call's result"),
];

/// The implementation a C11 harness is written for (docs/adr/0170, the
/// amendment of order step 4): the files the harness includes, each by its
/// absolute path, since it is written apart from both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C11HarnessTarget {
    /// The seam's header the body compiles against.
    pub interface: PathBuf,
    /// The body's file.
    pub body: PathBuf,
}

/// One function of a C11 harness, which CBMC is run on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C11HarnessFunction {
    /// Its name.
    pub function: String,
    /// What its verdict names it: `init` or `step <op>`.
    pub what: String,
    /// What each of its covers says, in the order the function holds them,
    /// the order CBMC numbers its goals in.
    pub covers: Vec<String>,
}

/// The CBMC harness of one C11 implementation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C11Harness {
    /// The translation unit.
    pub text: String,
    /// The bound every loop is unwound to: one more than the longest byte
    /// string or fixed array the seam holds, so a loop of the body longer than
    /// any of them fails its unwinding assertion (the amendment of order step
    /// 4).
    pub unwind: u64,
    /// Its functions: the init's, then each operation's.
    pub functions: Vec<C11HarnessFunction>,
}

/// A text as a C string literal: printable ASCII as it is, but the quote, the
/// backslash and the question mark, which a trigraph begins, escaped, and
/// every other byte by its octal escape.
fn c_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for byte in text.bytes() {
        match byte {
            b'"' | b'\\' | b'?' => {
                out.push('\\');
                out.push(char::from(byte));
            }
            b' '..=b'~' => out.push(char::from(byte)),
            other => {
                let _ = write!(out, "\\{other:03o}");
            }
        }
    }
    out.push('"');
    out
}

/// The line that includes the file at `path` by its absolute path: a quoted
/// name, which holds no quote, backslash or line break.
fn include_line(m: &SeamModel, path: &Path, what: &str) -> Result<String, ForgeError> {
    match path.to_str() {
        Some(text)
            if path.is_absolute()
                && !text.contains(['"', '\\', '\n', '\r'])
                && !text.is_empty() =>
        {
            Ok(format!("\"{text}\""))
        }
        _ => Err(refused(
            m,
            format!(
                "the harness includes {what} by its absolute path as a quoted name, which {} is \
                 not",
                path.display()
            ),
        )),
    }
}

/// Whether a value of `ty` is passed by a pointer to the caller's: a byte
/// string and a fixed array.
fn by_pointer(ty: &SeamType) -> bool {
    matches!(ty.value(), Some(TypeOf::Bytes { .. } | TypeOf::List { .. }))
}

/// Refuse a name of the seam's that a name of the harness's would shadow.
fn own(m: &SeamModel, ident: &str, of: &str) -> Result<(), ForgeError> {
    if ident.starts_with(HARNESS_NAMES) {
        return Err(refused(
            m,
            format!("{of} is named `{ident}`, which the harness's names begin"),
        ));
    }
    Ok(())
}

/// The parameters `params` by their document names, each taken in `scope` and
/// read as `read` spells the place of its identifier.
fn param_places(
    m: &SeamModel,
    params: &[SeamParam],
    scope: &mut Scope<'_>,
    of: &str,
    read: impl Fn(&SeamParam, &str) -> String,
) -> Result<BTreeMap<String, Named>, ForgeError> {
    let mut named = BTreeMap::new();
    for p in params {
        let ident = snake(&p.name);
        own(m, &ident, &format!("the parameter `{}` of {of}", p.name))?;
        scope.take(&ident, format!("the parameter `{}` of {of}", p.name))?;
        named.insert(
            p.name.clone(),
            Named::new(read(p, &ident), Shape::of(&p.sce_type)),
        );
    }
    Ok(named)
}

/// A scope of a function of the harness, its locals held.
fn function_scope(m: &SeamModel) -> Scope<'_> {
    let mut scope = Scope::new(m, Language::C11);
    for (name, what) in LOCAL_NAMES {
        scope.hold(name, what.to_string());
    }
    scope
}

/// The conditions that a value is one of its type, which a local CBMC chooses
/// is assumed to be, and a result a body answers is asserted to be: a byte
/// string no longer than its bound, an enumeration one of its variants, and a
/// fixed array each of its elements so.
struct WellFormed<'a> {
    m: &'a SeamModel,
    l: &'a LangCtx,
    enums: &'a BTreeMap<String, Enumeration>,
}

impl WellFormed<'_> {
    /// That the value at `place` is one of `ty`, or None where every value of
    /// its C type is; a loop's names are numbered by `depth`.
    fn value(
        &self,
        ty: &ValueType,
        place: &str,
        depth: usize,
    ) -> Result<Option<String>, ForgeError> {
        match ty {
            TypeOf::Bytes { max } => Ok(Some(format!("(({place}).len <= {}u)", max.max))),
            TypeOf::Scalar(SceType::Enum(reference)) => {
                let Some(enumeration) = self.enums.get(&reference.alias) else {
                    return Err(refused(
                        self.m,
                        format!("the enumeration `{}` cannot be read", reference.alias),
                    ));
                };
                let each: Vec<String> = enumeration
                    .variants
                    .iter()
                    .map(|v| format!("{place} == {}", variant(self.l, &reference.alias, v)))
                    .collect();
                Ok(Some(if each.is_empty() {
                    "false".to_string()
                } else {
                    format!("({})", each.join(" || "))
                }))
            }
            TypeOf::List { elem, max } => {
                let index = format!("sce_seam_proof_k{depth}");
                let all = format!("sce_seam_proof_all{depth}");
                let element = format!("({place}).items[{index}]");
                Ok(self.value(elem, &element, depth + 1)?.map(|inner| {
                    format!(
                        "({{ bool {all} = true; for (size_t {index} = 0; {index} < {}u; \
                         ++{index}) {{ {all} = {all} && {inner}; }} {all}; }})",
                        max.max
                    )
                }))
            }
            _ => Ok(None),
        }
    }

    /// That the slot at `place` holds a value of `ty`; a handle is any value.
    fn slot(&self, ty: &SeamType, place: &str) -> Result<Option<String>, ForgeError> {
        match ty.value() {
            Some(value) => self.value(value, place, 0),
            None => Ok(None),
        }
    }
}

/// The parameters of the init or an operation as a harness function holds
/// them: each a local of its type, assumed to be one of it.
fn locals(
    names: &CNames,
    l: &LangCtx,
    well_formed: &WellFormed<'_>,
    params: &[SeamParam],
) -> Result<Vec<serde_json::Value>, ForgeError> {
    params
        .iter()
        .map(|p| {
            let ident = snake(&p.name);
            Ok(serde_json::json!({
                "ident": ident,
                "ty": names.slot(l, &p.sce_type),
                "well_formed": well_formed.slot(&p.sce_type, &ident)?,
            }))
        })
        .collect()
}

/// The arguments of a call after its receiver and its world: a byte string
/// and a fixed array by the address of the local, every other value as it is.
fn arguments(params: &[SeamParam]) -> String {
    params
        .iter()
        .map(|p| {
            let ident = snake(&p.name);
            if by_pointer(&p.sce_type) {
                format!(", &{ident}")
            } else {
                format!(", {ident}")
            }
        })
        .collect()
}

/// The assertions of the frame condition: each field of `fields` that `named`
/// does not hold is after the call, at `now`, as it was before, at `then`.
fn frame(
    fields: &[SeamField],
    named: &BTreeSet<String>,
    now: &str,
    then: &str,
    what: &str,
    m: &SeamModel,
) -> Result<Vec<serde_json::Value>, ForgeError> {
    fields
        .iter()
        .filter(|f| !named.contains(&f.name))
        .map(|f| {
            Ok(serde_json::json!({
                "c": same_field(m, f, now, then)?,
                "message": c_string(&format!("{what} leaves `{}` as it was", f.name)),
            }))
        })
        .collect()
}

/// The C11 condition that the field `f` is at `now` as it is at `then`.
fn same_field(m: &SeamModel, f: &SeamField, now: &str, then: &str) -> Result<String, ForgeError> {
    let ident = snake(&f.name);
    c_same(
        &Shape::of_value(&f.sce_type),
        &format!("{now}.{ident}"),
        &format!("{then}.{ident}"),
    )
    .ok_or_else(|| refused(m, text_refusal(&format!("the field `{}`", f.name))))
}

/// Why the harness refuses a seam where `what` holds a text: C11 holds a text
/// in a buffer its text begins, which the harness makes no value of.
fn text_refusal(what: &str) -> String {
    format!(
        "{what} holds a text, which the C11 harness does not make a value of; a body of a seam \
         that holds a text is proved in Rust"
    )
}

/// The first place of `m` whose value holds a text: a field of its state or
/// its world's, or a parameter or result of its init, an operation or a
/// world call.
fn held_text(m: &SeamModel) -> Option<String> {
    let fields = m
        .state
        .iter()
        .chain(&m.world.state)
        .find(|f| Shape::of_value(&f.sce_type).holds_text())
        .map(|f| format!("the field `{}`", f.name));
    let signatures = m
        .init
        .iter()
        .map(|init| ("the init".to_string(), &init.params, Some(&init.result)))
        .chain(m.operations.iter().map(|op| {
            (
                format!("the operation `{}`", op.name),
                &op.params,
                op.result.as_ref(),
            )
        }))
        .chain(m.world.calls.iter().map(|call| {
            (
                format!("the world call `{}`", call.name),
                &call.params,
                call.result.as_ref(),
            )
        }));
    fields.or_else(|| {
        signatures.into_iter().find_map(|(what, params, result)| {
            params
                .iter()
                .find(|p| Shape::of(&p.sce_type).holds_text())
                .map(|p| format!("the parameter `{}` of {what}", p.name))
                .or_else(|| {
                    result
                        .filter(|ty| Shape::of(ty).holds_text())
                        .map(|_| format!("the result of {what}"))
                })
        })
    })
}

/// `clause` read by `reading`, with the message that quotes it as `said` says
/// it.
fn asserted(
    translator: &Translator<'_>,
    clause: &ContractClause,
    reading: &Reading<'_>,
    said: &str,
) -> Result<serde_json::Value, ForgeError> {
    Ok(serde_json::json!({
        "c": translator.condition(clause, reading)?,
        "message": c_string(&format!("{said} `{}`", quoted(clause))),
    }))
}

/// The C11 harness of `target`, an implementation of the seam `m` (the
/// module comment), its enumerations `enums`.
pub(super) fn render_seam_harness_c11(
    env: &minijinja::Environment,
    m: &SeamModel,
    imports: &[ImportContext],
    enums: &BTreeMap<String, Enumeration>,
    target: &C11HarnessTarget,
) -> Result<C11Harness, ForgeError> {
    // A seam above another holds the checked caller of each seam below in its
    // world, which the C11 interface does not have (`seam_interface`).
    if let Some(below) = m.below.first() {
        return Err(refused(
            m,
            format!(
                "the seam below imported as `{}` is a world call of this seam through its \
                 checked caller, which the C11 interface does not have; a body of a seam above \
                 another is proved in Rust",
                below.alias
            ),
        ));
    }
    if let Some(what) = held_text(m) {
        return Err(refused(m, text_refusal(&what)));
    }
    let l = LangCtx::new(Language::C11, imports);
    let names = CNames::of(m);
    let p = names.prefix().to_string();
    let enum_aliases: BTreeSet<String> = enums.keys().cloned().collect();
    let translator = Translator::c11(m, &l, &enum_aliases);
    let well_formed = WellFormed { m, l: &l, enums };
    let interface = include_line(m, &target.interface, "the seam's header")?;
    let body = include_line(m, &target.body, "the body's file")?;

    // The names of the translation unit: the harness's own, each apart from
    // every name the seam's header takes, which all begin with its prefix.
    let mut unit = Scope::new(m, Language::C11);
    for (name, what) in UNIT_NAMES {
        unit.take(name, what.to_string())?;
    }
    own(m, &p, "the seam's prefix")?;

    // The world.
    let world_fields = shapes(&m.world.state);
    let abstract_fields = shapes(&m.state);
    let mut world_state_fields = Vec::with_capacity(m.world.state.len());
    let mut world_initial = Vec::with_capacity(m.world.state.len());
    let mut world_well_formed = Vec::new();
    for f in &m.world.state {
        let ident = snake(&f.name);
        own(m, &ident, &format!("the world field `{}`", f.name))?;
        world_state_fields.push(serde_json::json!({
            "ident": ident,
            "ty": names.value(&l, &f.sce_type),
        }));
        world_initial.push(format!(
            ".{ident} = {}",
            names.literal(&l, &f.initial, &f.sce_type)
        ));
        if let Some(condition) = well_formed.value(&f.sce_type, &format!("world.{ident}"), 0)? {
            world_well_formed.push(condition);
        }
    }
    let world_initial = if world_initial.is_empty() {
        "{ 0 }".to_string()
    } else {
        format!("{{ {} }}", world_initial.join(", "))
    };
    let world_names: BTreeSet<&str> = m.world.state.iter().map(|f| f.name.as_str()).collect();
    let no_fields = BTreeMap::new();
    let mut calls = Vec::with_capacity(m.world.calls.len());
    for call in &m.world.calls {
        let what = format!("the world call `{}`", call.name);
        let mut scope = Scope::new(m, Language::C11);
        for (name, role) in CALL_NAMES {
            scope.hold(name, role.to_string());
        }
        let params = param_places(m, &call.params, &mut scope, &what, |p, ident| {
            if by_pointer(&p.sce_type) {
                format!("(*{ident})")
            } else {
                ident.to_string()
            }
        })?;
        let mut spelled_scope = Scope::new(m, Language::C11);
        spelled_scope.hold("world", "the world".to_string());
        let spelled = names.params(&l, &call.params, &mut spelled_scope, &what)?;
        let reading = Reading {
            bare: &world_fields,
            bare_now: "(*world)",
            bare_then: OLD,
            world: &no_fields,
            world_now: "(*world)",
            world_then: OLD,
            below: &no_fields,
            below_now: "",
            below_then: "",
            params,
            result: call.result.as_ref().map(Shape::of),
        };
        let requires = call
            .requires
            .iter()
            .map(|clause| asserted(&translator, clause, &reading, &format!("{what} requires")))
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let ensures = call
            .ensures
            .iter()
            .map(|clause| translator.condition(clause, &reading))
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let (named, _) = translator.named(&call.ensures, &world_names, &call.params)?;
        let chosen = m
            .world
            .state
            .iter()
            .filter(|f| named.contains(&f.name))
            .map(|f| {
                Ok(serde_json::json!({
                    "ident": snake(&f.name),
                    "ty": names.value(&l, &f.sce_type),
                    "well_formed": well_formed.value(&f.sce_type, "chosen", 0)?,
                }))
            })
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let result = match &call.result {
            None => None,
            Some(ty) => Some(serde_json::json!({
                "ty": names.slot(&l, ty),
                "well_formed": well_formed.slot(ty, RESULT)?,
            })),
        };
        calls.push(serde_json::json!({
            "name": call.name,
            "ident": format!("{p}_world_{}", snake(&call.name)),
            "returns": call
                .result
                .as_ref()
                .map_or_else(|| "void".to_string(), |ty| names.slot(&l, ty)),
            "params": spelled,
            "requires": requires,
            "chosen": chosen,
            "result": result,
            "ensures": ensures,
        }));
    }

    let mut functions = Vec::with_capacity(m.operations.len() + 1);

    // The init.
    let init = match &m.init {
        None => None,
        Some(init) => {
            let what = "the init";
            let mut scope = function_scope(m);
            let params = param_places(m, &init.params, &mut scope, what, |_, ident| {
                ident.to_string()
            })?;
            let Some(alias) = init.result.enum_alias() else {
                return Err(refused(
                    m,
                    "the init's result is no enumeration".to_string(),
                ));
            };
            let Some(enumeration) = enums.get(alias) else {
                return Err(refused(
                    m,
                    format!("the enumeration `{alias}` cannot be read"),
                ));
            };
            let succeeds: Vec<String> = successes(init, enumeration)
                .into_iter()
                .map(|v| format!("result == {}", variant(&l, alias, v)))
                .collect();
            if succeeds.is_empty() {
                return Err(refused(
                    m,
                    "the init's result leaves no success".to_string(),
                ));
            }
            let succeeded = format!("({})", succeeds.join(" || "));
            // A failure is one the init declares; an init that declares none
            // fails with none.
            let declared = std::iter::once(succeeded.clone())
                .chain(
                    init.fails
                        .iter()
                        .map(|f| format!("result == {}", variant(&l, alias, &f.outcome))),
                )
                .collect::<Vec<_>>()
                .join(" || ");
            let reading = Reading {
                bare: &no_fields,
                bare_now: "",
                bare_then: "",
                world: &world_fields,
                world_now: "world",
                world_then: "world_before",
                below: &no_fields,
                below_now: "",
                below_then: "",
                params,
                result: Some(Shape::Enum),
            };
            let requires = init
                .requires
                .iter()
                .map(|clause| translator.condition(clause, &reading))
                .collect::<Result<Vec<_>, ForgeError>>()?;
            let ensures = init
                .ensures
                .iter()
                .map(|clause| asserted(&translator, clause, &reading, "the init ensures"))
                .collect::<Result<Vec<_>, ForgeError>>()?;
            let (_, named_world) =
                translator.named(&init.ensures, &BTreeSet::new(), &init.params)?;
            let state_same = m
                .state
                .iter()
                .map(|f| same_field(m, f, "after", "initial"))
                .collect::<Result<Vec<_>, ForgeError>>()?;
            let state_same = if state_same.is_empty() {
                "true".to_string()
            } else {
                state_same.join(" && ")
            };
            functions.push(C11HarnessFunction {
                function: C11_HARNESS_INIT.to_string(),
                what: "init".to_string(),
                covers: vec!["init reached".to_string(), "init succeeds".to_string()],
            });
            Some(serde_json::json!({
                "params": locals(&names, &l, &well_formed, &init.params)?,
                "arguments": arguments(&init.params),
                "requires": requires,
                "result_ty": names.slot(&l, &init.result),
                "succeeded": succeeded,
                "declared": format!("({declared})"),
                "ensures": ensures,
                "world_frame": frame(&m.world.state, &named_world, "world", "world_before", what, m)?,
                "state_same": state_same,
            }))
        }
    };

    // The operations.
    let state_names: BTreeSet<&str> = m.state.iter().map(|f| f.name.as_str()).collect();
    let mut operations = Vec::with_capacity(m.operations.len());
    for op in &m.operations {
        let ident = snake(&op.name);
        let what = format!("the operation `{}`", op.name);
        let function = format!("{OPERATION_HARNESS}{ident}");
        unit.take(&function, format!("the harness of {what}"))?;
        let mut scope = function_scope(m);
        let params = param_places(m, &op.params, &mut scope, &what, |_, ident| {
            ident.to_string()
        })?;
        let pre = Reading {
            bare: &abstract_fields,
            bare_now: "before",
            bare_then: "before",
            world: &world_fields,
            world_now: "world",
            world_then: "world_before",
            below: &no_fields,
            below_now: "",
            below_then: "",
            params: params.clone(),
            result: None,
        };
        let post = Reading {
            bare: &abstract_fields,
            bare_now: "after",
            bare_then: "before",
            world: &world_fields,
            world_now: "world",
            world_then: "world_before",
            below: &no_fields,
            below_now: "",
            below_then: "",
            params,
            result: op.result.as_ref().map(Shape::of),
        };
        let requires = op
            .requires
            .iter()
            .map(|clause| translator.condition(clause, &pre))
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let ensures = op
            .ensures
            .iter()
            .map(|clause| asserted(&translator, clause, &post, &format!("{what} ensures")))
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let (named_state, named_world) = translator.named(&op.ensures, &state_names, &op.params)?;
        let mut unchanged = frame(&m.state, &named_state, "after", "before", &what, m)?;
        unchanged.extend(frame(
            &m.world.state,
            &named_world,
            "world",
            "world_before",
            &what,
            m,
        )?);
        let result = match &op.result {
            None => None,
            Some(ty) => Some(serde_json::json!({
                "ty": names.slot(&l, ty),
                "well_formed": well_formed.slot(ty, RESULT)?,
                "message": c_string(&format!("{what} answers a value of its type")),
            })),
        };
        // Each variant of an enumerated result is covered (the amendment of
        // order step 3, item 6), after the cover of the call's being reached.
        let mut covers = vec![format!("{} reached", op.name)];
        let mut cover_conditions = Vec::new();
        if let Some(alias) = op.result.as_ref().and_then(SeamType::enum_alias) {
            if let Some(enumeration) = enums.get(alias) {
                for v in &enumeration.variants {
                    cover_conditions.push(format!("result == {}", variant(&l, alias, v)));
                    covers.push(format!("{} answers `{v}`", op.name));
                }
            }
        }
        functions.push(C11HarnessFunction {
            function: function.clone(),
            what: format!("step {}", op.name),
            covers,
        });
        operations.push(serde_json::json!({
            "name": op.name,
            "ident": ident,
            "function": function,
            "params": locals(&names, &l, &well_formed, &op.params)?,
            "arguments": arguments(&op.params),
            "requires": requires,
            "result": result,
            "invariant": c_string(&format!("{what} keeps the invariant")),
            "ensures": ensures,
            "unchanged": unchanged,
            "covers": cover_conditions,
        }));
    }

    // The unwinding bound (the amendment of order step 4): one more than the
    // longest byte string or fixed array the seam holds.
    let seam_bound = m
        .value_types()
        .into_iter()
        .flat_map(lengths)
        .max()
        .unwrap_or(0);
    let unwind = u64::from(seam_bound) + 1;

    let mut ctx = serde_json::Map::new();
    ctx.insert("seam_name".into(), m.name.clone().into());
    ctx.insert("prefix".into(), p.into());
    ctx.insert("interface".into(), interface.into());
    ctx.insert("body".into(), body.into());
    ctx.insert(
        "world_state_fields".into(),
        serde_json::json!(world_state_fields),
    );
    ctx.insert("world_initial".into(), world_initial.into());
    ctx.insert(
        "world_well_formed".into(),
        serde_json::json!(world_well_formed),
    );
    ctx.insert("calls".into(), serde_json::json!(calls));
    ctx.insert("has_state".into(), (!m.state.is_empty()).into());
    ctx.insert("init".into(), serde_json::json!(init));
    ctx.insert("operations".into(), serde_json::json!(operations));
    let template = env.get_template(TEMPLATE).map_err(|e| {
        ForgeError::from(GenerateError::TemplateLoad(format!(
            "{TEMPLATE} (c11): {e}"
        )))
    })?;
    let text = template
        .render(minijinja::Value::from_serialize(&ctx))
        .map_err(|e| {
            ForgeError::from(GenerateError::TemplateRender(format!(
                "{TEMPLATE} (c11): {e}"
            )))
        })?;
    Ok(C11Harness {
        text,
        unwind,
        functions,
    })
}

/// The template of the harness, which ends in `.c` where every other C11
/// template of a document ends in `.h`: the harness is a translation unit.
const TEMPLATE: &str = "seam_harness.c.jinja2";

#[cfg(test)]
mod tests {
    use super::*;

    /// Turns red if a message of the harness leaves a byte a C string literal
    /// would read otherwise: a quote, a backslash, a trigraph's question mark,
    /// or a byte outside printable ASCII.
    #[test]
    fn a_message_is_one_c_string_literal() {
        assert_eq!(c_string("a `b` c"), "\"a `b` c\"");
        assert_eq!(c_string("say \"x\\y\"??="), "\"say \\\"x\\\\y\\\"\\?\\?=\"");
        assert_eq!(c_string("\u{e9}\n"), "\"\\303\\251\\012\"");
    }
}
