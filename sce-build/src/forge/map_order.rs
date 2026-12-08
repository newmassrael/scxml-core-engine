// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The comparison the type of a map or a set names as its order
//! (docs/adr/0207, D1 and D2), judged where the type is declared.
//!
//! An order is the alias of an algorithm the document imports: a statechart's
//! of one it calls, an algorithm's of one of its own imports (D6). Either way
//! it is a comparison of the map's key: an algorithm that takes two keys of
//! the key's type, each parameter holding the longest text the key holds,
//! answers `bool`, declares no may-fail and writes no slot in place. That it
//! orders the keys totally is the obligation its proof discharges (D3), not
//! this judgment.
//!
//! The rule is one, [`refusal`], over what each kind of document reads of the
//! algorithm it imports ([`Comparison`]): a statechart its callee, in the
//! statechart's reading of the slots
//! (`crate::forge::static_datamodel`), and an algorithm its enriched import
//! ([`check_algorithm`]), so the two cannot come to judge one comparison
//! differently.
//!
//! Where a lane walks no algorithm's map in an order yet, the algorithm is
//! refused by name where the lane renders it, and the call that lends or
//! takes such a map where the statechart is lowered
//! ([`crate::forge::codegen_matrix::ALGORITHM_MAP_ORDER_BACKENDS`]).

use crate::forge::error::{ForgeError, ValidationError};
use crate::forge::generator::{CalleeEnum, CalleeSlot, ImportContext};
use crate::forge::model::{AlgorithmModel, AlgorithmValueType, SceType};
use crate::forge::value_type::Bound;

/// Why an order names no comparison where no algorithm the document imports
/// goes by its alias.
pub(crate) const UNIMPORTED: &str = "no algorithm the document imports goes by that alias";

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
    pub param_bounds: &'a [Option<Bound>],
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
    let longest = key.stated_outer_bound().map(|bound| bound.max);
    for (at, bound) in comparison.param_bounds.iter().enumerate() {
        let Some(bound) = bound else {
            continue;
        };
        if !matches!(longest, Some(longest) if longest <= bound.max) {
            return Some(format!(
                "its parameter {} holds at most {} bytes, and a key of `{key}` may hold more",
                at + 1,
                bound.max
            ));
        }
    }
    None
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
/// states why ([`ImportContext::host_only`]): a map written in place is one,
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
                    CalleeSlot::Optional(_)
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
        param_bounds: &import.param_bounds,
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
