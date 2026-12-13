// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The scan tables the chains of a generated set state alike, each printed once
//! (docs/adr/0225, D3).
//!
//! A chain whose rule is a bit range of its entry's carrier is scanned by the
//! runtime's one scan over a `static` `ChainScanTable` (docs/adr/0173 decision
//! 4): where the chain ends, its depth, the bits of the carrier that end it, the
//! inputs each entry is handed, the carrier's place among the entry's fields and
//! the admission each entry is judged by. The site a hook is shown each entry at
//! is handed to the scan beside the table, so the table is a value of the chain's
//! rule alone, and two chains of one entry codec that state one rule are scanned
//! alike. A Rust `static` is never merged with another, so a set whose chains
//! each print their own holds the one table as many times as it has such chains.
//!
//! The tables are counted once per set, beside the admissions
//! ([`crate::forge::shared_admissions`]), as the bodies a set reads twice are
//! (docs/adr/0137). A table two chains or more of one entry codec state is
//! printed once, in that entry codec's module, named by the digest of its value
//! ([`SharedScan::name`]). A table that judges its entries by an admission is
//! shared only where the admission is: it points at the admission printed in the
//! same module. A document generated alone is a set of one, which shares nothing.

use std::collections::BTreeMap;

use sha2::{Digest as _, Sha256};

use crate::forge::body_reads::SetCodec;
use crate::forge::model::BitSize;
use crate::forge::shared_admissions::{reads_a_body_by_a_set, SetAdmissions, SharedAdmission};

/// The scan table of a chain, whole, as its set compares it with another's: what
/// the printed `ChainScanTable` is made of, and nothing of the chain's site
/// (docs/adr/0225, D3).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SharedScan {
    /// Whether the chain ends on the flag of its entries, and not with its frame.
    flag: bool,
    /// The most entries the chain holds, `None` where the protocol states none.
    depth: Option<u32>,
    /// The lowest bit and the width of the flag that ends the chain.
    follows: (u32, u32),
    /// The place of the carrier the scan reads among the entry codec's fields.
    carrier: u8,
    /// How many inputs an entry is handed.
    inputs: usize,
    /// What each entry is judged by, where the chain states it.
    admit: Option<SharedAdmission>,
}

impl SharedScan {
    /// The table of a chain that ends on its entries' flag where `flag`, holds
    /// at most `depth` entries, ends on the bits `follows` of the carrier at
    /// `carrier`, hands each entry `inputs` inputs and judges each by `admit`.
    pub(crate) fn new(
        flag: bool,
        depth: Option<u32>,
        follows: (u32, u32),
        carrier: u8,
        inputs: usize,
        admit: Option<SharedAdmission>,
    ) -> Self {
        Self {
            flag,
            depth,
            follows,
            carrier,
            inputs,
            admit,
        }
    }

    /// The admission the table judges each entry by, where it judges any.
    pub(crate) fn admission(&self) -> Option<&SharedAdmission> {
        self.admit.as_ref()
    }

    /// The table's value as one text, each part named, which its name is the
    /// digest of. The admission is named by its own digest, which is of its
    /// value.
    fn canonical(&self) -> String {
        format!(
            "end={};depth={};follows={}:{};carrier={};inputs={};admit={}",
            if self.flag { "flag" } else { "frame" },
            self.depth
                .map(|depth| depth.to_string())
                .unwrap_or_default(),
            self.follows.0,
            self.follows.1,
            self.carrier,
            self.inputs,
            self.admit
                .as_ref()
                .map(SharedAdmission::name)
                .unwrap_or_default(),
        )
    }

    /// The first 64 bits of the SHA-256 of the table's value, in upper-case
    /// hexadecimal, which names its `static`.
    fn digest(&self) -> String {
        use std::fmt::Write as _;
        let mut hex = String::with_capacity(16);
        for byte in Sha256::digest(self.canonical().as_bytes()).iter().take(8) {
            let _ = write!(hex, "{byte:02X}");
        }
        hex
    }

    /// The name of the `static` the table is printed as in its entry codec's
    /// module: `CHAIN_SCAN_` and its digest.
    pub(crate) fn name(&self) -> String {
        format!("CHAIN_SCAN_{}", self.digest())
    }

    /// What the template prints the table from, in the shape the macro
    /// `chain_scan_new` reads, with the name of the admission it points at,
    /// which its entry codec's module prints beside it.
    pub(crate) fn context(&self) -> serde_json::Value {
        serde_json::json!({
            "name": self.name(),
            "end": if self.flag { "Flag" } else { "Frame" },
            "depth": self
                .depth
                .map_or_else(|| "None".to_string(), |depth| format!("Some({depth})")),
            "follows_shift": self.follows.0,
            "follows_width": self.follows.1,
            "carrier": self.carrier,
            "inputs": self.inputs,
            "admit": self.admit.as_ref().map(SharedAdmission::name),
        })
    }
}

/// The scan tables the chains of a set state, by the name of their entry codec,
/// each with the number of chains that state it (docs/adr/0225, D3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SetScans {
    by_entry: BTreeMap<String, BTreeMap<SharedScan, u32>>,
}

impl SetScans {
    /// The scan tables the chains of `set` state, each chain of a codec
    /// generated with its view whose entry codec is one of the set and whose
    /// scan reads its rule as data, `admissions` being what the set shares of
    /// the admissions they judge by: a table whose admission the set does not
    /// share is not counted, since its admission is printed with its chain.
    pub(crate) fn count(set: &[SetCodec<'_>], admissions: &SetAdmissions) -> Self {
        let mut by_entry: BTreeMap<String, BTreeMap<SharedScan, u32>> = BTreeMap::new();
        for parent in set.iter().filter(|member| member.views) {
            for field in &parent.codec.fields {
                if !matches!(field.bit_size, BitSize::TlvChain { .. }) {
                    continue;
                }
                let Some(entry) = crate::forge::codec_totality::child_alias(field)
                    .and_then(|alias| parent.imports.get(alias))
                    .and_then(|name| set.iter().find(|member| &member.codec.name == name))
                else {
                    continue;
                };
                let Some(scan) = crate::forge::generator::chain_shared_scan(
                    field,
                    &entry.codec.fields,
                    entry.codec.flag_inputs.len(),
                    reads_a_body_by_a_set(&parent.codec.admission_sets, &field.id),
                ) else {
                    continue;
                };
                if let Some(admission) = scan.admission() {
                    if admissions.shared(&entry.codec.name, admission).is_none() {
                        continue;
                    }
                }
                *by_entry
                    .entry(entry.codec.name.clone())
                    .or_default()
                    .entry(scan)
                    .or_default() += 1;
            }
        }
        Self { by_entry }
    }

    /// The scan tables the entry codec `entry` holds for its set: each two
    /// chains or more of the set state, and whose name no other table of
    /// `entry` that is shared has (a digest two values share leaves both with
    /// their chains).
    pub(crate) fn shared_of(&self, entry: &str) -> Vec<&SharedScan> {
        let Some(counted) = self.by_entry.get(entry) else {
            return Vec::new();
        };
        let twice: Vec<&SharedScan> = counted
            .iter()
            .filter(|(_, chains)| **chains >= 2)
            .map(|(scan, _)| scan)
            .collect();
        twice
            .iter()
            .filter(|scan| {
                twice
                    .iter()
                    .filter(|other| other.digest() == scan.digest())
                    .count()
                    == 1
            })
            .copied()
            .collect()
    }

    /// The name of the scan table of the entry codec `entry` a chain that
    /// states `scan` is scanned by, where its set shares it
    /// ([`Self::shared_of`]); `None` where the chain prints its own.
    pub(crate) fn shared(&self, entry: &str, scan: &SharedScan) -> Option<String> {
        self.shared_of(entry)
            .into_iter()
            .find(|shared| *shared == scan)
            .map(SharedScan::name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table of a chain that ends on its entries' flag at bit 7 of the
    /// carrier at `carrier`, judging no entry.
    fn scan(carrier: u8) -> SharedScan {
        SharedScan::new(true, None, (7, 1), carrier, 0, None)
    }

    /// The tables `counted` of the entry codec `entry`.
    fn set_of(entry: &str, counted: &[(SharedScan, u32)]) -> SetScans {
        SetScans {
            by_entry: BTreeMap::from([(
                entry.to_string(),
                counted.iter().cloned().collect::<BTreeMap<_, _>>(),
            )]),
        }
    }

    /// A table two chains state is shared by its name; one a single chain
    /// states is not, nor is one of another entry codec.
    #[test]
    fn a_scan_two_chains_state_is_shared_and_one_chain_keeps_its_own() {
        let twice = scan(0);
        let once = scan(1);
        let set = set_of("entry", &[(twice.clone(), 2), (once.clone(), 1)]);
        assert_eq!(set.shared_of("entry"), vec![&twice]);
        assert_eq!(set.shared("entry", &twice), Some(twice.name()));
        assert_eq!(set.shared("entry", &once), None);
        assert_eq!(set.shared("other", &twice), None);
    }

    /// The name is the digest of the value: equal values are one name, and a
    /// value that differs in any part, its admission among them, is another.
    #[test]
    fn the_name_of_a_scan_is_the_digest_of_its_value() {
        let one = scan(0);
        assert_eq!(one.name(), scan(0).name());
        assert!(one.name().starts_with("CHAIN_SCAN_"));
        assert_eq!(one.name().len(), "CHAIN_SCAN_".len() + 16);
        let admission = SharedAdmission::of(
            &crate::forge::generator::AdmissionSpans {
                carrier: "header".to_string(),
                id_shift: 0,
                id_mask: 0x1f,
                stated_shift: 0,
                mandatory: 4,
                known: Vec::new(),
                reserved: None,
                body_at: None,
            },
            false,
        );
        for other in [
            SharedScan::new(false, None, (7, 1), 0, 0, None),
            SharedScan::new(true, Some(4), (7, 1), 0, 0, None),
            SharedScan::new(true, None, (6, 1), 0, 0, None),
            SharedScan::new(true, None, (7, 1), 1, 0, None),
            SharedScan::new(true, None, (7, 1), 0, 1, None),
            SharedScan::new(true, None, (7, 1), 0, 0, admission),
        ] {
            assert_ne!(one.name(), other.name(), "{other:?}");
        }
    }

    /// What the template prints a table from names the admission it points
    /// at, and states the table as the macro reads it.
    #[test]
    fn a_shared_scan_is_printed_from_its_value() {
        let context = SharedScan::new(true, Some(8), (7, 1), 2, 1, None).context();
        assert_eq!(context["end"], "Flag");
        assert_eq!(context["depth"], "Some(8)");
        assert_eq!(context["follows_shift"], 7);
        assert_eq!(context["follows_width"], 1);
        assert_eq!(context["carrier"], 2);
        assert_eq!(context["inputs"], 1);
        assert!(context["admit"].is_null());
    }
}
