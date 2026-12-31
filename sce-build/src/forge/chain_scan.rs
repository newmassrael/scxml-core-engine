// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The table a walk of a chain is made of, and the table the walks of a set share
//! (docs/adr/0225, D3), and the identifiers a walk notes for the gates that ask
//! the chain for them ([`chain_has_values`]).

use crate::forge::chain_admission::AdmissionSpans;
use crate::forge::model::{BitSize, CodecField, PresentIfPredicate, PresentIfScope, SceType};
use crate::letter_case;

/// The scan table of the chain `chain` as its set compares it with another's
/// (docs/adr/0225, D3): its entries of the codec whose fields are `entry`, each
/// handed `inputs` inputs. `None` where the chain's scan reads its rule as a
/// type.
pub(crate) fn chain_shared_scan(
    chain: &CodecField,
    entry: &[CodecField],
    inputs: usize,
) -> Option<crate::forge::shared_scans::SharedScan> {
    chain_scan_plan(chain, entry, inputs)
        .ok()
        .map(|plan| plan.shared())
}

/// What the chain `chain` lacks for a site of it to read its last entry in
/// place (docs/adr/0225, D7, fifteenth amendment), its entries as
/// [`chain_shared_scan`] takes them: `None` where it lacks nothing, and where
/// its scan reads its rule as a type, which its site walks by no rule of its
/// own and the count of its set says so.
pub(crate) fn chain_unread_in_place(
    chain: &CodecField,
    entry: &[CodecField],
    inputs: usize,
) -> Option<crate::forge::body_reads::NoSoleLast> {
    chain_scan_plan(chain, entry, inputs)
        .ok()?
        .unread_in_place(entry)
}

/// Why the scan of a view's chain reads its rule as a type and not as data
/// (docs/adr/0173 decision 4): what of the chain is no bit range of a carrier
/// its entry answers. Each is named on the rule the scan reads by
/// (`forge::generator::rust_view::chain_scan_rule_item`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainScanByType {
    /// The flag that ends the chain is no flag of a carrier its entry answers:
    /// an unsigned `<sce:flags>` field of the entry codec that no gate reads
    /// ([`entry_carriers`]).
    FlagOfNoCarrier,
    /// The chain states which entries it admits (docs/adr/0173 decision 5),
    /// and the carrier its identity and mark are read from is none its entry
    /// answers.
    AdmissionOfNoCarrier,
    /// The chain states which entries it admits, and the flag that ends it is
    /// of another carrier of its entry than the one its identity and mark are
    /// read from: the scan reads one carrier of each entry.
    AdmissionAndEndOnTwoCarriers,
}

impl std::fmt::Display for ChainScanByType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::FlagOfNoCarrier => {
                "the flag that ends the chain is no flag of an unsigned flags carrier \
                 of its entry that no gate reads"
            }
            Self::AdmissionOfNoCarrier => {
                "the chain's admission reads its entry's identity off no unsigned flags \
                 carrier of its entry that no gate reads"
            }
            Self::AdmissionAndEndOnTwoCarriers => {
                "the chain's admission reads its entry's identity off another carrier \
                 than the flag that ends the chain is of"
            }
        })
    }
}

/// The carriers the entries of a codec whose fields are `fields` answer a scan by
/// (`EntryCarriers`, docs/adr/0173 decision 4): each unsigned `<sce:flags>` carrier
/// no gate reads, which every form of the codec holds as a number, with its place
/// among the fields. The module of the codec prints its answer from them
/// (`forge::generator::rust_view::entry_carriers_context`), and a parent finds by them the carrier of the
/// flag that ends a chain of the codec ([`chain_scan_plan`]), so the two name one
/// carrier by one place.
pub fn entry_carriers(fields: &[CodecField]) -> Vec<(u8, &CodecField)> {
    fields
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            f.is_flags_carrier()
                && f.present_if.is_none()
                && matches!(
                    f.sce_type,
                    SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64
                )
        })
        .filter_map(|(at, f)| u8::try_from(at).ok().map(|at| (at, f)))
        .collect()
}

/// The scan table of one chain of a view (docs/adr/0173 decision 4), as the
/// codec's module prints its `static` ([`Self::context`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainScanPlan {
    /// Whether the chain ends on the flag of its entries, and not with its frame.
    pub flag: bool,
    /// The most entries the chain holds, `None` where the protocol states none.
    pub depth: Option<u32>,
    /// The lowest bit and the width of the flag that ends the chain in its
    /// entry's carrier; a range of no bit for a chain that ends with its frame,
    /// which asks it of no entry.
    pub follows: (u32, u32),
    /// The place of that carrier among the entry codec's fields.
    pub carrier: u8,
    /// How many inputs an entry is handed.
    pub inputs: usize,
    /// What the chain admits, read off the same carrier, where its document
    /// states it (docs/adr/0173 decision 5).
    pub admit: Option<AdmissionSpans>,
}

/// The scan table of the chain `chain` of a view, whose entries are of the codec
/// whose fields are `entry` and are each handed `inputs` inputs, or why its scan
/// reads its rule as a type (docs/adr/0173 decision 4).
///
/// A chain that carries a value from one entry to the next
/// (`<sce:entry-flag-bind>`) carries a test of the entry's identifier, no range
/// of its carrier, and reads by a walk of its own (`shared_entry_walk`), whose
/// `advance` rewrites the inputs the keep hands each entry
/// (`forge::generator::rust_view::chain_advance`). It is scanned by its table as every other chain is,
/// whether it states its admission or not, so its read walks it through its
/// hook as every other chain's does (docs/adr/0225, D7): the inputs the keep
/// hands each entry carry what it binds, rewritten by that walk, and the table
/// reads nothing of them; where it states its admission, the admission reads
/// nothing of them either (docs/adr/0173 decision 5), and a chain that states
/// its admission and binds more than one flag is refused before any backend
/// prints it (`forge::generator::chain_admission_carry_refusal`, docs/adr/0229). A chain that
/// ends on an entry flag reads that flag off the carrier of the entry that
/// declares it, one the entry answers ([`entry_carriers`]). A chain that ends
/// with its frame reads no carrier.
pub fn chain_scan_plan(
    chain: &CodecField,
    entry: &[CodecField],
    inputs: usize,
) -> Result<ChainScanPlan, ChainScanByType> {
    let BitSize::TlvChain {
        max_depth,
        terminate_on,
        entry_id,
        admission,
        ..
    } = &chain.bit_size
    else {
        unreachable!("a chain's scan plan is asked of a chain");
    };
    let carriers = entry_carriers(entry);
    let (flag, follows, end_carrier) = match terminate_on {
        crate::forge::model::TlvTerminateStrategy::ExhaustOrDepth => (false, (0, 0), None),
        crate::forge::model::TlvTerminateStrategy::EntryFlag { flag_name } => carriers
            .iter()
            .find_map(|&(place, f)| {
                f.flags
                    .iter()
                    .find(|flag| flag.name == *flag_name)
                    .map(|flag| (true, (flag.bit, flag.width), Some(place)))
            })
            .ok_or(ChainScanByType::FlagOfNoCarrier)?,
    };
    // A chain's admission reads the identity and the mark off the carrier its
    // `entry-id` reads, which the parser requires of it; the scan reads one
    // carrier of each entry, so the flag that ends the chain is of it too.
    let admit = match (admission, entry_id) {
        (Some(admission), Some(identifier)) => Some(
            crate::forge::chain_admission::resolve_chain_admission(identifier, admission, entry)
                .map_err(|_| ChainScanByType::AdmissionOfNoCarrier)?,
        ),
        _ => None,
    };
    let carrier = match &admit {
        Some(spans) => {
            let place = carriers
                .iter()
                .find(|(_, f)| f.id == spans.carrier)
                .map(|&(place, _)| place)
                .ok_or(ChainScanByType::AdmissionOfNoCarrier)?;
            if end_carrier.is_some_and(|end| end != place) {
                return Err(ChainScanByType::AdmissionAndEndOnTwoCarriers);
            }
            place
        }
        None => end_carrier.unwrap_or(0),
    };
    Ok(ChainScanPlan {
        flag,
        depth: *max_depth,
        follows,
        carrier,
        inputs,
        admit,
    })
}

impl ChainScanPlan {
    /// The place of the carrier the scan reads among the entry codec's fields:
    /// the row of the entry's table that holds it, where a table reads the
    /// chain (docs/adr/0180, D4).
    pub fn carrier(&self) -> u8 {
        self.carrier
    }

    /// Whether the scan judges each entry by what the chain admits.
    pub fn admits(&self) -> bool {
        self.admit.is_some()
    }

    /// What the scan judges each entry by, where the chain states it.
    pub fn admission(&self) -> Option<&AdmissionSpans> {
        self.admit.as_ref()
    }

    /// What the chain lacks for a site of it to read its last entry in place
    /// (docs/adr/0225, D7, fifteenth amendment), `None` where it lacks nothing:
    /// it knows one identity, ends on a flag of its entries, and an entry of
    /// that identity says by its first byte, the carrier `entry` starts with,
    /// that it is one and the last. The runtime's `SoleLast` asserts the same of
    /// the tables, all but the carrier's width, which they do not state.
    pub fn unread_in_place(
        &self,
        entry: &[CodecField],
    ) -> Option<crate::forge::body_reads::NoSoleLast> {
        use crate::forge::body_reads::NoSoleLast;
        let Some(admit) = &self.admit else {
            return Some(NoSoleLast::Knows(0));
        };
        let [sole] = admit.known.as_slice() else {
            return Some(NoSoleLast::Knows(admit.known.len()));
        };
        if !self.flag {
            return Some(NoSoleLast::EndsWithItsFrame);
        }
        // The body of an entry starts after the carrier where the carrier is
        // its first field, of a whole number of bytes; one byte is the whole of
        // a fixed carrier of eight bits.
        let starts_with_the_carrier = admit.body_at == Some(1)
            && entry
                .get(usize::from(self.carrier))
                .is_some_and(|carrier| matches!(carrier.bit_size, BitSize::Fixed { bits: 8 }));
        if !starts_with_the_carrier {
            return Some(NoSoleLast::HeadPastTheFirstByte);
        }
        let (bit, width) = self.follows;
        let follows = crate::forge::codec_constraints::flag_bits(bit, width);
        let identity = sole.id.checked_shl(admit.id_shift).unwrap_or(0);
        (identity & follows != 0).then_some(NoSoleLast::IdentityIsNeverLast)
    }

    /// The table this scan reads as its set compares it with another's
    /// (docs/adr/0225, D3): the chain's rule and nothing it admits, which the
    /// scan is handed beside it.
    pub(crate) fn shared(&self) -> crate::forge::shared_scans::SharedScan {
        crate::forge::shared_scans::SharedScan::new(
            self.flag,
            self.depth,
            self.follows,
            self.carrier,
            self.inputs,
        )
    }

    /// This scan as the eager read of an owned value makes it: one that judges
    /// no entry by what the chain admits, since it reads what the peer sent,
    /// as an observer does (docs/adr/0173 decision 5).
    pub fn observed(self) -> Self {
        Self {
            admit: None,
            ..self
        }
    }

    /// What the template prints the chain's `static` named `name` from, its
    /// entries shown at the chain field `site.1` of the codec whose document
    /// name is `site.0` (docs/adr/0130). The bodies of the chain's known
    /// identities are no part of it: the chain's bodies read them
    /// (`forge::generator::rust_view::chain_bodies`, docs/adr/0225, D7, amendment of 2026-12-20).
    pub fn context(&self, name: &str, site: (&str, &str)) -> serde_json::Value {
        let end = if self.flag { "Flag" } else { "Frame" };
        let depth = self
            .depth
            .map_or_else(|| "None".to_string(), |depth| format!("Some({depth})"));
        // What the chain admits, its known identities ascending as the
        // runtime's admission checks them distinct by, each by the repeat rule
        // it states. An identity known only in a build with a feature is stated
        // in every build and left out by one without the feature
        // ([`super::rust_identities_left_out`], docs/adr/0199, D3).
        let admit = self.admit.as_ref().map(|spans| {
            let known: Vec<serde_json::Value> = spans
                .known
                .iter()
                .map(|known| {
                    let repeat = if known.refuse { "Refuse" } else { "Last" };
                    serde_json::json!({
                        "id": format!("{:#x}", known.id),
                        "repeat": repeat,
                    })
                })
                .collect();
            let lacking = crate::forge::storage_fields::rust_identities_left_out(
                spans
                    .known
                    .iter()
                    .map(|known| (known.id, known.feature.as_deref())),
            );
            // What the chain adds to the identities it knows (docs/adr/0199,
            // D2), where it adds anything: its reserved value, and whether the
            // chain's own rule refuses an entry of it.
            let rules = spans.reserved.map(|reserved| {
                let rules = format!("{}_RULES", name.trim_end_matches("_SCAN"));
                serde_json::json!({
                    "name": rules,
                    "at": rules,
                    "reserved": {
                        "bit": reserved.bit,
                        "width": reserved.width,
                        "value": format!("{:#x}", reserved.value),
                        "refuse": reserved.refuse,
                    },
                })
            });
            serde_json::json!({
                "name": format!("{}_ADMIT", name.trim_end_matches("_SCAN")),
                "known": known,
                "lacking": lacking,
                "id_shift": spans.id_shift,
                "id_mask": format!("{:#x}", spans.id_mask),
                "mandatory": spans.mandatory,
                "rules": rules,
            })
        });
        serde_json::json!({
            "name": name,
            "site": chain_site_name(site.0, site.1),
            "codec": site.0,
            "field": site.1,
            "end": end,
            "depth": depth,
            "follows_shift": self.follows.0,
            "follows_width": self.follows.1,
            "carrier": self.carrier,
            "inputs": self.inputs,
            "admit": admit,
        })
    }
}

/// The name of the public constant that is the site the entries of the chain
/// field `field` of codec `codec` are shown to a hook at (docs/adr/0130):
/// `{CODEC}_{FIELD}_SITE`. The rule of the site, the typed rule and a view's
/// table name it, and so does a hook that tells its chains apart
/// (docs/adr/0199, D6).
pub fn chain_site_name(codec: &str, field: &str) -> String {
    format!(
        "{}_{}_SITE",
        letter_case::to_upper_snake_case(codec.to_string()),
        letter_case::to_upper_snake_case(field.to_string())
    )
}

/// The identifiers some `<chain_id>.has(…)` clause of this codec looks for,
/// ascending and without repeats — one boolean local per identifier.
pub fn chain_has_values(fields: &[CodecField], chain_id: &str) -> Vec<u64> {
    let mut values = Vec::new();
    for p in fields
        .iter()
        .filter_map(|field| field.present_if.as_ref())
        .flat_map(PresentIfPredicate::atoms)
    {
        if p.scope == PresentIfScope::Chain && p.field_id == chain_id {
            values.extend(p.entry_id);
        }
    }
    values.sort_unstable();
    values.dedup();
    values
}

#[cfg(test)]
mod tests {
    use super::ChainScanByType;

    /// Every reason a scan keeps its typed rule is named, each by its own words.
    #[test]
    fn every_reason_a_scan_keeps_its_typed_rule_is_named() {
        let reasons = [
            ChainScanByType::FlagOfNoCarrier,
            ChainScanByType::AdmissionOfNoCarrier,
            ChainScanByType::AdmissionAndEndOnTwoCarriers,
        ];
        let named: std::collections::BTreeSet<String> =
            reasons.iter().map(|why| why.to_string()).collect();
        assert_eq!(named.len(), reasons.len());
        assert!(named.iter().all(|why| !why.is_empty()));
    }
}
