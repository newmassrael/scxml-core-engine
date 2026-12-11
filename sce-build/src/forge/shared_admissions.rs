// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The admissions the chains of a generated set state alike, each printed once
//! (docs/adr/0224, D1).
//!
//! A chain that states which entries it admits is judged by a `ChainAdmit` its
//! view's scan table points at (docs/adr/0173 decision 5). The admission is a
//! value: the identities the chain knows, each with its repeat rule and the
//! feature it is known under, the bits of the entry's carrier an identity is,
//! the flag that marks an entry mandatory, the value of the carrier it
//! reserves and where a body a set reads of it starts. Two chains of one entry
//! codec that state the same value are judged alike, and a Rust `static` is
//! never merged with another, so a set whose chains each print their own holds
//! the one value as many times as it has such chains.
//!
//! What the chains of a set state alike is a fact of the set, as which bodies
//! it reads twice is (docs/adr/0137): it is counted once, beside those reads
//! ([`crate::forge::body_reads::BodyReadSites`]), and each admission two
//! chains or more of one entry codec state is printed once, in that entry
//! codec's module, which every such chain already names as a sibling module.
//! Its name is a digest of its value ([`SharedAdmission::name`]), so the name
//! does not move when another chain joins or leaves the set, and a chain refers
//! to it by that name in place of a `static` of its own.
//!
//! An admission that reads a body by a codec its document names holds the read
//! as a function of that chain's own module ([`crate::forge::generator`]'s
//! `chain_body_reads_item`), which is no value two modules can share, so such
//! an admission is never shared. A document generated alone is a set of one,
//! which shares nothing.

use std::collections::BTreeMap;

use sha2::{Digest as _, Sha256};

use crate::forge::body_reads::SetCodec;
use crate::forge::generator::AdmissionSpans;
use crate::forge::model::{AdmissionSetDecl, BitSize};

/// One identity a shared admission knows: the identity whole, whether a second
/// entry of it refuses the frame, and the build feature it is known under.
type SharedKnown = (u64, bool, Option<String>);

/// The admission of a chain, whole, as its set compares it with another's: what
/// the printed `ChainAdmit` and its `ChainRules` are made of, and nothing of the
/// chain's site (docs/adr/0224, D1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SharedAdmission {
    /// The identities the chain knows, ascending ([`AdmissionSpans::known`]).
    known: Vec<SharedKnown>,
    /// The lowest bit of the identity in the carrier.
    id_shift: u32,
    /// The identity's bits once shifted down.
    id_mask: u64,
    /// The bit of the carrier that marks an entry mandatory.
    mandatory: u32,
    /// The lowest bit, the width and the value of the range of the carrier the
    /// chain reserves, where it reserves one (docs/adr/0199, D2).
    reserved: Option<(u32, u32, u64)>,
    /// Where an entry's body starts, where a set of the chain's document reads
    /// a body of it by a codec of its own (docs/adr/0199, amendment of
    /// 2026-12-10).
    reads_from: Option<u32>,
}

impl SharedAdmission {
    /// The admission `spans` states, a set of its chain's document reading a
    /// body of it where `set_reads`; `None` where a known identity reads its
    /// body by a codec the document names, whose read is a function of the
    /// chain's own module.
    pub(crate) fn of(spans: &AdmissionSpans, set_reads: bool) -> Option<Self> {
        if spans.known.iter().any(|known| known.body.is_some()) {
            return None;
        }
        Some(Self {
            known: spans
                .known
                .iter()
                .map(|known| (known.id, known.refuse, known.feature.clone()))
                .collect(),
            id_shift: spans.id_shift,
            id_mask: spans.id_mask,
            mandatory: spans.mandatory,
            reserved: spans
                .reserved
                .map(|reserved| (reserved.bit, reserved.width, reserved.value)),
            reads_from: set_reads.then_some(spans.body_at.unwrap_or(0)),
        })
    }

    /// The admission's value as one text, each part named, which its name is
    /// the digest of.
    fn canonical(&self) -> String {
        let known: Vec<String> = self
            .known
            .iter()
            .map(|(id, refuse, feature)| {
                format!(
                    "{id:#x}:{}:{}",
                    if *refuse { "refuse" } else { "last" },
                    feature.as_deref().unwrap_or("")
                )
            })
            .collect();
        let reserved = self
            .reserved
            .map(|(bit, width, value)| format!("{bit}:{width}:{value:#x}"))
            .unwrap_or_default();
        let reads = self.reads_from.map(|at| at.to_string()).unwrap_or_default();
        format!(
            "known={};id={}:{:#x};mandatory={};reserved={reserved};reads={reads}",
            known.join(","),
            self.id_shift,
            self.id_mask,
            self.mandatory,
        )
    }

    /// The first 64 bits of the SHA-256 of the admission's value, in upper-case
    /// hexadecimal, which names its `static` and its rules.
    fn digest(&self) -> String {
        use std::fmt::Write as _;
        let mut hex = String::with_capacity(16);
        for byte in Sha256::digest(self.canonical().as_bytes()).iter().take(8) {
            let _ = write!(hex, "{byte:02X}");
        }
        hex
    }

    /// The name of the `static` the admission is printed as in its entry codec's
    /// module: `CHAIN_ADMIT_` and its digest.
    pub(crate) fn name(&self) -> String {
        format!("CHAIN_ADMIT_{}", self.digest())
    }

    /// The name of the constant of what the admission adds to the identities it
    /// knows, where it adds anything: `CHAIN_RULES_` and its digest.
    fn rules_name(&self) -> Option<String> {
        (self.reserved.is_some() || self.reads_from.is_some())
            .then(|| format!("CHAIN_RULES_{}", self.digest()))
    }

    /// What the template prints the admission from, in the shape of the
    /// `admit` of `rust_view::ChainScanPlan::context`, which the macros
    /// `chain_admit_new` and `chain_rules_new` read: the same expression a
    /// chain's own `static` is.
    pub(crate) fn context(&self) -> serde_json::Value {
        let known: Vec<serde_json::Value> = self
            .known
            .iter()
            .map(|(id, refuse, feature)| {
                serde_json::json!({
                    "id": format!("{id:#x}"),
                    "repeat": if *refuse { "Refuse" } else { "Last" },
                    "cfg": feature
                        .as_deref()
                        .map(crate::forge::generator::rust_feature_cfg)
                        .unwrap_or_default(),
                })
            })
            .collect();
        let rules = self.rules_name().map(|rules| {
            serde_json::json!({
                "name": rules,
                "at": rules,
                "reserved": self.reserved.map(|(bit, width, value)| serde_json::json!({
                    "bit": bit,
                    "width": width,
                    "value": format!("{value:#x}"),
                })),
                "reads": self.reads_from.is_some(),
                "body_at": self.reads_from.unwrap_or(0),
                "bodies": Vec::<serde_json::Value>::new(),
            })
        });
        serde_json::json!({
            "name": self.name(),
            "known": known,
            "id_shift": self.id_shift,
            "id_mask": format!("{:#x}", self.id_mask),
            "mandatory": self.mandatory,
            "rules": rules,
        })
    }
}

/// The admissions the chains of a set state, by the name of their entry codec,
/// each with the number of chains that state it (docs/adr/0224, D1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SetAdmissions {
    by_entry: BTreeMap<String, BTreeMap<SharedAdmission, u32>>,
}

impl SetAdmissions {
    /// The admissions the chains of `set` state, each chain of a codec
    /// generated with its view, whose admission is what its view's scan is
    /// judged by, and whose entry codec is one of the set.
    pub(crate) fn count(set: &[SetCodec<'_>]) -> Self {
        let mut by_entry: BTreeMap<String, BTreeMap<SharedAdmission, u32>> = BTreeMap::new();
        for parent in set.iter().filter(|member| member.views) {
            for field in &parent.codec.fields {
                let BitSize::TlvChain {
                    admission: Some(admission),
                    entry_id: Some(identifier),
                    ..
                } = &field.bit_size
                else {
                    continue;
                };
                let Some(entry) = crate::forge::codec_totality::child_alias(field)
                    .and_then(|alias| parent.imports.get(alias))
                    .and_then(|name| set.iter().find(|member| &member.codec.name == name))
                else {
                    continue;
                };
                let Ok(spans) = crate::forge::generator::resolve_chain_admission(
                    identifier,
                    admission,
                    &entry.codec.fields,
                ) else {
                    continue;
                };
                let set_reads = reads_a_body_by_a_set(&parent.codec.admission_sets, &field.id);
                if let Some(shared) = SharedAdmission::of(&spans, set_reads) {
                    *by_entry
                        .entry(entry.codec.name.clone())
                        .or_default()
                        .entry(shared)
                        .or_default() += 1;
                }
            }
        }
        Self { by_entry }
    }

    /// The admissions the entry codec `entry` holds for its set: each two
    /// chains or more of the set state, and whose name no other admission of
    /// `entry` that is shared has (a digest two values share leaves both
    /// with their chains).
    pub(crate) fn shared_of(&self, entry: &str) -> Vec<&SharedAdmission> {
        let Some(counted) = self.by_entry.get(entry) else {
            return Vec::new();
        };
        let twice: Vec<&SharedAdmission> = counted
            .iter()
            .filter(|(_, chains)| **chains >= 2)
            .map(|(admission, _)| admission)
            .collect();
        twice
            .iter()
            .filter(|admission| {
                twice
                    .iter()
                    .filter(|other| other.digest() == admission.digest())
                    .count()
                    == 1
            })
            .copied()
            .collect()
    }

    /// The name of the admission of the entry codec `entry` a chain that states
    /// `admission` refers to, where its set shares it ([`Self::shared_of`]);
    /// `None` where the chain prints its own.
    pub(crate) fn shared(&self, entry: &str, admission: &SharedAdmission) -> Option<String> {
        self.shared_of(entry)
            .into_iter()
            .find(|shared| *shared == admission)
            .map(SharedAdmission::name)
    }
}

/// Whether one of the admission sets `sets` a codec names reads a body of its
/// chain `chain` by a codec of its own (docs/adr/0199, amendment of
/// 2026-12-10), which the chain's rules then read from the byte an entry's body
/// starts at.
pub(crate) fn reads_a_body_by_a_set(sets: &[AdmissionSetDecl], chain: &str) -> bool {
    sets.iter()
        .flat_map(|set| &set.bodies)
        .any(|body| body.chain == chain)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An admission of the identities `known`, ruled by nothing.
    fn admission(known: &[u64]) -> SharedAdmission {
        SharedAdmission {
            known: known.iter().map(|id| (*id, false, None)).collect(),
            id_shift: 0,
            id_mask: 0x1f,
            mandatory: 4,
            reserved: None,
            reads_from: None,
        }
    }

    /// The admissions `counted` of the entry codec `entry`.
    fn set_of(entry: &str, counted: &[(SharedAdmission, u32)]) -> SetAdmissions {
        SetAdmissions {
            by_entry: BTreeMap::from([(
                entry.to_string(),
                counted.iter().cloned().collect::<BTreeMap<_, _>>(),
            )]),
        }
    }

    /// An admission two chains state is shared by its name; one a single
    /// chain states is not, nor is one of another entry codec.
    #[test]
    fn an_admission_two_chains_state_is_shared_and_one_chain_keeps_its_own() {
        let twice = admission(&[0x1, 0x2]);
        let once = admission(&[0x1]);
        let set = set_of("entry", &[(twice.clone(), 2), (once.clone(), 1)]);
        assert_eq!(set.shared_of("entry"), vec![&twice]);
        assert_eq!(set.shared("entry", &twice), Some(twice.name()));
        assert_eq!(set.shared("entry", &once), None);
        assert_eq!(set.shared("other", &twice), None);
    }

    /// The spans of a chain that knows 0x1 and 0x2, reading the body of 0x2 by
    /// the codec `body` where it names one.
    fn spans(body: Option<&str>) -> AdmissionSpans {
        use crate::forge::generator::KnownSpan;
        AdmissionSpans {
            carrier: "header".to_string(),
            id_shift: 0,
            id_mask: 0x1f,
            stated_shift: 0,
            mandatory: 4,
            known: vec![
                KnownSpan {
                    id: 0x1,
                    refuse: false,
                    feature: None,
                    body: None,
                },
                KnownSpan {
                    id: 0x2,
                    refuse: true,
                    feature: None,
                    body: body.map(str::to_string),
                },
            ],
            reserved: None,
            body_at: Some(1),
        }
    }

    /// An admission that reads a body by a codec its document names holds the
    /// read as a function of its chain's own module, so it is never shared;
    /// one that reads none is the value its spans state, and where a set of its
    /// document reads a body of it, it reads from the byte its bodies start at.
    #[test]
    fn an_admission_that_reads_a_body_by_its_documents_codec_is_never_shared() {
        assert_eq!(SharedAdmission::of(&spans(Some("zint_body")), false), None);
        assert_eq!(SharedAdmission::of(&spans(Some("zint_body")), true), None);
        let plain = SharedAdmission::of(&spans(None), false).expect("an admission reading no body");
        assert_eq!(
            plain,
            SharedAdmission {
                known: vec![(0x1, false, None), (0x2, true, None)],
                id_shift: 0,
                id_mask: 0x1f,
                mandatory: 4,
                reserved: None,
                reads_from: None,
            }
        );
        assert_eq!(
            SharedAdmission::of(&spans(None), true).map(|read| read.reads_from),
            Some(Some(1))
        );
    }

    /// The name is the digest of the value: equal values are one name, and a
    /// value that differs in any part is another.
    #[test]
    fn the_name_of_an_admission_is_the_digest_of_its_value() {
        let one = admission(&[0x1, 0x2]);
        assert_eq!(one.name(), admission(&[0x1, 0x2]).name());
        assert!(one.name().starts_with("CHAIN_ADMIT_"));
        assert_eq!(one.name().len(), "CHAIN_ADMIT_".len() + 16);
        let refusing = SharedAdmission {
            known: vec![(0x1, false, None), (0x2, true, None)],
            ..one.clone()
        };
        let featured = SharedAdmission {
            known: vec![(0x1, false, None), (0x2, false, Some("x".to_string()))],
            ..one.clone()
        };
        let reserving = SharedAdmission {
            reserved: Some((5, 2, 0x3)),
            ..one.clone()
        };
        let reading = SharedAdmission {
            reads_from: Some(1),
            ..one.clone()
        };
        for other in [
            &refusing,
            &featured,
            &reserving,
            &reading,
            &admission(&[0x1]),
        ] {
            assert_ne!(one.name(), other.name(), "{other:?}");
        }
        assert_eq!(one.rules_name(), None);
        assert_eq!(
            reserving.rules_name(),
            Some(format!("CHAIN_RULES_{}", reserving.digest()))
        );
    }
}
