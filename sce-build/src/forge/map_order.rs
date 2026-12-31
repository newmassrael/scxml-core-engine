// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The comparison the type of a map or a set names as its order
//! (docs/adr/0207, D1 and D2), judged where the type is declared.
//!
//! An order is the alias of an algorithm the document imports: a statechart's
//! of one it calls, an algorithm's of one of its own imports (D6), and in a
//! generic an algorithm parameter, which each instance imports its argument
//! under (D1). Each way it is a comparison of the map's key: an algorithm that
//! takes two keys of the key's type, each parameter holding the longest text
//! the key holds, answers `bool`, declares no may-fail and writes no slot in
//! place. That it orders the keys totally is the obligation its proof
//! discharges (D3), not this judgment.
//!
//! The rule is one, [`refusal`], over what each kind of document reads of the
//! algorithm it imports ([`Comparison`]): a statechart its callee, in the
//! statechart's reading of the slots
//! (`crate::forge::static_datamodel`), an algorithm its enriched import
//! ([`check_algorithm`]), and a generic the signature its algorithm parameter
//! declares ([`declared`]), which the check once judges where the generic is
//! read (`crate::forge::check_once`), so no two come to judge one comparison
//! differently.
//!
//! What a Rust unit declares for an order, a machine's or an algorithm's, is
//! one text too ([`RustOrder`]).
//!
//! Where a lane walks no algorithm's map in an order yet, the algorithm is
//! refused by name where the lane renders it, and the call that lends or
//! takes such a map where the statechart is lowered
//! ([`crate::forge::codegen_matrix::ALGORITHM_MAP_ORDER_BACKENDS`]).

use crate::forge::error::{ForgeError, ValidationError};
use crate::forge::import_context::{CalleeEnum, CalleeSlot, ImportContext};

use crate::forge::model::{AlgorithmModel, AlgorithmSignature, AlgorithmValueType, SceType};
use crate::forge::value_type::{bound_order, Bound, BoundOrder};

/// Why an order names no comparison where no algorithm the document imports
/// goes by its alias.
pub(crate) const UNIMPORTED: &str = "no algorithm the document imports goes by that alias";

/// Why an order of a generic names no comparison where neither an algorithm
/// the generic imports nor an algorithm parameter it declares goes by its
/// alias: an instance adds no other import a type of the generic names.
pub(crate) const UNDECLARED: &str = "no algorithm the document imports goes by that alias, and \
                                     it declares no algorithm parameter of that name";

/// What the judgment of a comparison reads of the document an order names, as
/// the document that names it reads its import.
pub(crate) struct Comparison<'a> {
    /// The kind it is imported as, where that is no algorithm.
    pub other_kind: Option<String>,
    /// Whether it declares may-fail.
    pub may_fail: bool,
    /// Its slots as a caller of the importing document's kind reads them, or
    /// why no such caller calls it: a slot it cannot fill, a map written in
    /// place among them.
    pub slots: Result<ComparisonSlots, String>,
    /// The bound each parameter states of the text or byte string it takes,
    /// by position (docs/adr/0192, D3).
    pub param_bounds: Vec<Option<&'a Bound>>,
    /// The least each bound parameter of the generic that declares the
    /// comparison ranges over, by its name: what a bound written of one is
    /// compared by ([`bound_order`]). `None` for a comparison a written
    /// document imports, whose bounds are numbers.
    pub least: Option<&'a dyn Fn(&str) -> u64>,
}

/// The slots of a [`Comparison`], each read against the key it is to order.
pub(crate) struct ComparisonSlots {
    /// One per parameter, in order: whether it takes a key of the map's key
    /// type.
    pub takes_key: Vec<bool>,
    /// Whether it answers `bool`.
    pub answers_bool: bool,
}

/// Why `comparison` is no comparison of the key `key` (docs/adr/0207, D2), or
/// `None` for one that is.
pub(crate) fn refusal(comparison: &Comparison<'_>, key: &AlgorithmValueType) -> Option<String> {
    if let Some(kind) = &comparison.other_kind {
        return Some(format!("it is imported as a {kind}, not an algorithm"));
    }
    if comparison.may_fail {
        return Some("it declares may-fail".to_string());
    }
    let slots = match &comparison.slots {
        Ok(slots) => slots,
        Err(why) => return Some(why.clone()),
    };
    if slots.takes_key.len() != 2 {
        return Some(format!(
            "it takes {} parameters, and a comparison takes two keys",
            slots.takes_key.len()
        ));
    }
    if !slots.answers_bool {
        return Some("it answers no bool".to_string());
    }
    if let Some(at) = slots.takes_key.iter().position(|takes| !takes) {
        return Some(format!("its parameter {} takes no `{key}`", at + 1));
    }
    // A bound of a generic's bound parameters fits where the two normal forms
    // decide it (docs/adr/0192, D2); two numbers are compared as numbers.
    let least = |name: &str| comparison.least.map_or(1, |least| least(name));
    let longest = key.stated_outer_bound();
    for (at, bound) in comparison.param_bounds.iter().enumerate() {
        let Some(bound) = bound else {
            continue;
        };
        let fits =
            longest.is_some_and(|longest| bound_order(longest, bound, &least) == BoundOrder::Fits);
        if !fits {
            let most = match &bound.expr {
                Some(expr) => expr.to_string(),
                None => bound.max.to_string(),
            };
            return Some(format!(
                "its parameter {} holds at most {most} bytes, and a key of `{key}` may hold more",
                at + 1
            ));
        }
    }
    None
}

/// What a generic reads of `signature`, the signature its algorithm parameter
/// declares, as the comparison of the key `key` (docs/adr/0207, D1 and D2):
/// each instance imports the parameter's argument under the parameter's name,
/// and an argument fits the declared signature (docs/adr/0166, D3), so a
/// signature that is a comparison of the key makes every argument one.
/// `least` gives the least each bound parameter of the generic ranges over.
///
/// A parameter takes a key where its type is the key's, each written in the
/// generic's own names, a type parameter by its name; a parameter is a view of
/// its argument, so the outermost bound is the bound it states, read beside
/// its type.
pub(crate) fn declared<'a>(
    signature: &'a AlgorithmSignature,
    key: &AlgorithmValueType,
    least: &'a dyn Fn(&str) -> u64,
) -> Comparison<'a> {
    let slots = match signature.params.iter().find(|param| param.inout) {
        Some(param) => Err(format!("it writes its parameter `{}` in place", param.name)),
        None => Ok(ComparisonSlots {
            takes_key: signature
                .params
                .iter()
                .map(|param| declared_takes_key(&param.sce_type, key))
                .collect(),
            answers_bool: signature
                .return_type
                .as_ref()
                .is_some_and(|returned| returned.scalar() == Some(&SceType::Bool)),
        }),
    };
    Comparison {
        other_kind: None,
        may_fail: signature.may_fail,
        slots,
        param_bounds: signature
            .params
            .iter()
            .map(|param| param.bound.as_ref())
            .collect(),
        least: Some(least),
    }
}

/// Whether a parameter a generic declares of the type `taken` takes a key of
/// the type `key`, both written in the generic's names: the same number,
/// truth value, enum, text or byte string, whatever bound either states, or
/// otherwise the same type, a record by its alias and a type parameter by its
/// name.
fn declared_takes_key(taken: &AlgorithmValueType, key: &AlgorithmValueType) -> bool {
    match (taken.scalar(), key.scalar()) {
        (Some(taken), Some(of_key)) => taken == of_key,
        (None, None) => taken.without_outer_bound() == key.without_outer_bound(),
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// The rule a refused order is reported by (`validation/map-order-comparison`):
/// `alias`, the order of the map or set `map` whose key is `key`, is no
/// comparison of the key for the reason `why`.
pub(crate) fn rule(
    alias: &str,
    map: &AlgorithmValueType,
    key: &AlgorithmValueType,
    why: &str,
) -> String {
    format!(
        "`{alias}`, the order of `{map}`, is no comparison of its key `{key}`: {why}; a \
         comparison is an algorithm the document imports that takes two keys of the key's type, \
         answers bool, declares no may-fail and writes no slot in place (docs/adr/0207, D2)"
    )
}

/// Each order a parameter, a local or the return of the algorithm `m` names,
/// held to a comparison of its key among the algorithm's own imports
/// (docs/adr/0207, D2 and D6); `imports` are those imports, enriched. Judged
/// once, before any backend renders the body, so the verdict does not depend
/// on the backend. The first that is none is refused where its type is
/// declared (`validation/map-order-comparison`).
pub(crate) fn check_algorithm(
    m: &AlgorithmModel,
    imports: &[ImportContext],
) -> Result<(), ForgeError> {
    for (element, ty) in m.declared_types() {
        for ordered in ty.ordered_maps() {
            let alias = ordered.comparison;
            let why = match imports.iter().find(|import| import.alias == alias) {
                None => Some(UNIMPORTED.to_string()),
                Some(import) => refusal(&imported(import, ordered.key, imports), ordered.key),
            };
            if let Some(why) = why {
                return Err(ValidationError::MapOrderComparison {
                    element,
                    attr: "type".into(),
                    value: ty.as_attr(),
                    rule: rule(alias, ordered.map, ordered.key, &why),
                }
                .into());
            }
        }
    }
    Ok(())
}

/// What an algorithm reads of `import`, one of its own imports `imports`, as
/// the comparison of the key `key`. An algorithm of scalar slots alone states
/// them in its scalar signature, one with a record slot in the slots another
/// algorithm's body calls it through, and one with a slot no such call fills
/// states why ([`crate::forge::import_context::ImportContext::host_only`]): a map written in place is one,
/// so a comparison that writes a slot in place is refused by it.
fn imported<'a>(
    import: &'a ImportContext,
    key: &AlgorithmValueType,
    imports: &[ImportContext],
) -> Comparison<'a> {
    // The enum a slot holds, named as this document names it: an enum is its
    // document, whatever alias the comparison imports it under.
    let held = |at: usize| {
        import
            .enum_slots
            .as_ref()
            .and_then(|slots| slots.params.get(at))
            .and_then(Option::as_ref)
    };
    let slots = match (&import.record_slots, &import.host_only) {
        (Some(slots), _) => Ok(ComparisonSlots {
            takes_key: slots
                .params
                .iter()
                .enumerate()
                .map(|(at, slot)| match slot {
                    CalleeSlot::Scalar(taken) => scalar_takes_key(taken, held(at), key),
                    // A record is its schema's document: the key's, as this
                    // document imports it.
                    CalleeSlot::Record { id, .. } => key
                        .record_alias()
                        .and_then(|alias| imports.iter().find(|own| own.alias == alias))
                        .and_then(|own| own.record.as_ref())
                        .is_some_and(|record| record.id == *id),
                    // The numbers of a decimal key are compared by the type
                    // itself (docs/adr/0108, D1), which takes no comparison.
                    CalleeSlot::Optional(_)
                    | CalleeSlot::Decimal(_)
                    | CalleeSlot::OptionalDecimal(_)
                    | CalleeSlot::OptionalRecord { .. }
                    | CalleeSlot::Union(_)
                    | CalleeSlot::List(_) => false,
                })
                .collect(),
            answers_bool: matches!(slots.ret, Some(CalleeSlot::Scalar(SceType::Bool))),
        }),
        (None, Some(why)) => Err(format!("no algorithm calls it: it {why}")),
        (None, None) => Ok(ComparisonSlots {
            takes_key: import
                .param_types
                .iter()
                .enumerate()
                .map(|(at, taken)| scalar_takes_key(taken, held(at), key))
                .collect(),
            answers_bool: import.ret_type == Some(SceType::Bool),
        }),
    };
    Comparison {
        other_kind: (import.kind != "algorithm").then(|| import.kind.clone()),
        may_fail: import.may_fail,
        slots,
        param_bounds: import.param_bounds.iter().map(Option::as_ref).collect(),
        least: None,
    }
}

/// Whether a scalar slot of type `taken`, which holds the enum `held` where it
/// holds one, takes a key of the type `key`: the same number, truth value,
/// text or byte string, or a value of the enum the key is of.
fn scalar_takes_key(taken: &SceType, held: Option<&CalleeEnum>, key: &AlgorithmValueType) -> bool {
    match (taken, key.scalar()) {
        (SceType::Enum(_), Some(SceType::Enum(of_key))) => {
            held.is_some_and(|held| !held.optional && held.alias == of_key.alias)
        }
        (taken, Some(of_key)) => taken == of_key,
        (_, None) => false,
    }
}

/// How a Rust unit hands the key `key`, a reference the map's order is lent,
/// to the algorithm that compares keys of the type `key_type` (docs/adr/0207,
/// D2), as the algorithm's parameter takes it: a number and a `bool` by
/// value, a text and a byte string as the `&str` and `&[u8]` they lend, and
/// a value of an enum and a record as a copy, in the type its own unit
/// declares, which is the type the map holds it in (docs/adr/0108, D6 item 4)
/// and the algorithm's slot takes. `None` for a type no key of a map is of.
pub(crate) fn rust_argument(key_type: &AlgorithmValueType, key: &str) -> Option<String> {
    match key_type {
        AlgorithmValueType::Text { .. }
        | AlgorithmValueType::Regexp { .. }
        | AlgorithmValueType::Scalar(SceType::String) => Some(format!("{key}.as_str()")),
        AlgorithmValueType::Bytes { .. } | AlgorithmValueType::Scalar(SceType::Bytes) => {
            Some(format!("{key}.as_slice()"))
        }
        AlgorithmValueType::Scalar(SceType::Enum(_)) | AlgorithmValueType::Record { .. } => {
            Some(format!("::core::clone::Clone::clone({key})"))
        }
        AlgorithmValueType::Scalar(_) => Some(format!("*{key}")),
        AlgorithmValueType::Optional { .. }
        | AlgorithmValueType::Union { .. }
        | AlgorithmValueType::List { .. }
        | AlgorithmValueType::Map { .. }
        | AlgorithmValueType::Set { .. }
        | AlgorithmValueType::Decimal(_)
        | AlgorithmValueType::Param { .. }
        | AlgorithmValueType::JsonObject(_)
        | AlgorithmValueType::Inductive { .. } => None,
    }
}

/// What a Rust unit declares for an order the types of its maps name
/// (docs/adr/0207, D1): a unit type, which the runtime's map takes as its
/// order (`MapOrder`), its comparison the generated algorithm called with the
/// two keys ([`rust_argument`]). One text for a machine, which names the
/// runtime through its own crate, and for an algorithm, which names it
/// through the leaf crate its other bounded types are named by.
pub(crate) struct RustOrder<'a> {
    /// The crate the runtime's `MapOrder` is named through.
    pub runtime: &'a str,
    /// The unit type.
    pub name: &'a str,
    /// The alias the types write.
    pub alias: &'a str,
    /// The function a call of the comparison calls.
    pub call: &'a str,
    /// The type the maps hold their key in, as the unit spells it.
    pub key: &'a str,
    /// ... and as the document writes it.
    pub key_type: &'a AlgorithmValueType,
    /// What the declaration over [`Self::key`] is generic over, `<...>`, or
    /// nothing where the key's type names nothing the unit does not declare.
    pub generics: &'a str,
}

impl RustOrder<'_> {
    /// The declaration of the unit type, made once however many maps name
    /// the order.
    pub fn def(&self) -> String {
        let Self {
            name, alias, call, ..
        } = self;
        format!(
            "/// docs/adr/0207, D1: the order `{alias}` a map's type names, the comparison \
             `{call}`.\n\
             #[allow(dead_code)]\n\
             pub struct {name};"
        )
    }

    /// The declaration that makes the unit type the order of keys of
    /// [`Self::key`]; `None` for a key no comparison is handed
    /// ([`rust_argument`]).
    pub(crate) fn of_key(&self) -> Option<String> {
        let Self {
            runtime,
            name,
            alias,
            call,
            key,
            generics,
            ..
        } = self;
        let (a, b) = (
            rust_argument(self.key_type, "a")?,
            rust_argument(self.key_type, "b")?,
        );
        Some(format!(
            "/// docs/adr/0207, D2: a key of `{key}` is walked before another where \
             `{alias}` answers so, asked by a put of an absent key alone (D4).\n\
             impl{generics} {runtime}::MapOrder<{key}> for {name} {{\n    \
             #[inline]\n    \
             fn before(a: &{key}, b: &{key}) -> bool {{\n        \
             {call}({a}, {b})\n    }}\n}}"
        ))
    }
}
