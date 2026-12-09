// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An exemption of an obligation (docs/adr/0169, D4): `<sce:exempt
//! obligation="..." reason="..."/>`, written on the element whose obligation it
//! waives, naming the obligation by its kind and stating why it is waived, and
//! where it has one the record or the open debt that answers it
//! (`answers="..."`). Nothing is exempt by a setting, a flag, a file elsewhere
//! or a comment.
//!
//! What may be exempted is a cost budget (`cost`, D2 item 5), in an algorithm's
//! `<sce:signature>` for a call of it and as a child of a statechart's
//! `<scxml>` for a macrostep of it, and a property a construct requires (D3).
//! Never well-formedness, totality, termination or a bound (D2 items 1 to 4), on
//! which the generated code relies for its memory and its progress, nor the
//! inductive obligations of a machine's state or a seam's contract, which no
//! decision lets an author waive: an exemption of one is refused
//! (`obligation/exemption-not-exemptible`). One with no reason is refused
//! (`obligation/exemption-without-reason`), and one that waives no obligation
//! the generator derives (`obligation/exemption-matches-nothing`), so a stale
//! one cannot outlive its cause: a cost exemption of a call or a macrostep within
//! its budget, or whose cost has no value at the build's limits, waives nothing,
//! and no property of D3 is derived yet.
//!
//! The obligation manifest lists every exemption of a document set, the
//! obligation it waives, where it stands and why (`sce-codegen formal
//! obligations`, its `exemptions`).

use serde::Serialize;

use crate::forge::error::ValidationError;

/// The kind of obligation a budget of ticks is, as an exemption names it.
pub const COST: &str = "cost";

/// The kinds of obligation an exemption never waives, each with what it is, as
/// a refusal names it, and the decision that derives it. The names are the
/// obligation manifest's kinds.
pub const NOT_EXEMPTIBLE: [(&str, &str, &str); 6] = [
    ("well-formed", "well-formedness", "ADR 0169 D2.1"),
    ("total", "totality", "ADR 0169 D2.2"),
    ("ends", "termination", "ADR 0169 D2.3"),
    ("bounded", "a bound", "ADR 0169 D2.4"),
    (
        "inductive",
        "an inductive invariant of a machine's state",
        "ADR 0169 D2",
    ),
    ("seam-contract", "a seam's contract", "ADR 0169 D10"),
];

/// One `<sce:exempt>`: the obligation it waives, why, and what answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Exemption {
    /// The kind of obligation it waives: `cost`, or a property a construct
    /// requires.
    pub obligation: String,
    /// Why the obligation is waived, as written; never empty.
    pub reason: String,
    /// The record or the open debt that answers it, where it names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<String>,
}

impl Exemption {
    /// The refusal of an exemption no element may carry, as it is read, with
    /// `under` the element it stands on as a refusal names it: one of an
    /// obligation never exempted, one of a kind the generator derives nothing
    /// of, and one with no reason, in that order, since the first two are
    /// repaired by removing it whatever reason it gives. `None` for an
    /// exemption whose obligation is judged where it is derived.
    pub fn refusal(&self, under: &str) -> Option<ValidationError> {
        if let Some(&(_, what, decision)) = NOT_EXEMPTIBLE
            .iter()
            .find(|(kind, _, _)| *kind == self.obligation)
        {
            return Some(ValidationError::ObligationExemptionNotExemptible {
                obligation: self.obligation.clone(),
                what: what.to_string(),
                decision: decision.to_string(),
            });
        }
        if self.obligation != COST {
            return Some(ValidationError::ObligationExemptionMatchesNothing {
                subject: under.to_string(),
                obligation: self.obligation.clone(),
                why: "the generator derives no obligation of that kind: an exemption names \
                      `cost`, or a property a construct requires (docs/adr/0169, D3), of \
                      which none is derived yet"
                    .to_string(),
            });
        }
        if self.reason.is_empty() {
            return Some(ValidationError::ObligationExemptionWithoutReason {
                obligation: self.obligation.clone(),
            });
        }
        None
    }
}

/// The exemption of `exemptions` that waives the obligation of kind `kind`,
/// if one does.
pub fn of<'a>(exemptions: &'a [Exemption], kind: &str) -> Option<&'a Exemption> {
    exemptions
        .iter()
        .find(|exemption| exemption.obligation == kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exempt(obligation: &str, reason: &str) -> Exemption {
        Exemption {
            obligation: obligation.to_string(),
            reason: reason.to_string(),
            answers: None,
        }
    }

    /// Turns red if a kind D4 never lets an author waive is read, or a cost
    /// exemption with its reason is refused as it is read.
    #[test]
    fn every_generic_kind_but_cost_is_refused_as_it_is_read() {
        for (kind, _, _) in NOT_EXEMPTIBLE {
            assert!(
                matches!(
                    exempt(kind, "a reason").refusal("<scxml>"),
                    Some(ValidationError::ObligationExemptionNotExemptible { .. })
                ),
                "{kind} must not be exemptible"
            );
        }
        assert!(exempt(COST, "a reason").refusal("<scxml>").is_none());
    }

    /// Turns red if a kind the generator derives nothing of is read as an
    /// exemption, or a cost exemption with no reason is.
    #[test]
    fn a_kind_derived_nowhere_and_a_missing_reason_are_refused() {
        assert!(matches!(
            exempt("noninterference", "a reason").refusal("<scxml>"),
            Some(ValidationError::ObligationExemptionMatchesNothing { .. })
        ));
        assert!(matches!(
            exempt(COST, "").refusal("<scxml>"),
            Some(ValidationError::ObligationExemptionWithoutReason { .. })
        ));
    }
}
