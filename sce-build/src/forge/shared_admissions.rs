// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The admissions the chains of a generated set state alike, each printed once
//! (docs/adr/0225, D1).
//!
//! A chain that states which entries it admits is judged by a `ChainAdmit` its
//! view's scan is handed beside its rule (docs/adr/0173 decision 5). The admission is a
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
//! of each such body as a function, and so names a codec besides its entry
//! codec, which a build may compile under a feature of its own: it is printed in
//! the set's module of shared bodies (docs/adr/0225, D6;
//! [`crate::forge::shared_bodies`]), each read beside it, where every codec of
//! the set can name it (docs/adr/0229, D9). The value it is compared and named
//! by holds each body's codec by its name, not by the alias a document imports
//! it as, so two documents that read one codec under two aliases state one
//! admission. A document generated alone is a set of one, which shares nothing.

use std::collections::BTreeMap;

use crate::forge::body_reads::SetCodec;
use crate::forge::generator::AdmissionSpans;
use crate::forge::model::{AdmissionSetDecl, BitSize, CodecField, CodecModel};

/// One identity a shared admission knows: the identity whole, whether a second
/// entry of it refuses the frame, and the build feature it is known under.
type SharedKnown = (u64, bool, Option<String>);

/// The admission of a chain, whole, as its set compares it with another's: what
/// the printed `ChainAdmit` and its `ChainRules` are made of, and nothing of the
/// chain's site (docs/adr/0225, D1; docs/adr/0229, D9).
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
    /// Each known identity whose body a codec its chain's document names reads,
    /// ascending, with the name of that codec (docs/adr/0199, D4).
    bodies: Vec<(u64, String)>,
}

impl SharedAdmission {
    /// The admission `spans` states, a set of its chain's document reading a
    /// body of it where `set_reads`, `codec_of` naming the codec each import
    /// alias of the document names; `None` where a known identity reads its
    /// body by an alias `codec_of` names no codec for.
    pub(crate) fn of(
        spans: &AdmissionSpans,
        set_reads: bool,
        codec_of: impl Fn(&str) -> Option<String>,
    ) -> Option<Self> {
        let bodies = spans
            .known
            .iter()
            .filter_map(|known| {
                let alias = known.body.as_deref()?;
                Some(codec_of(alias).map(|codec| (known.id, codec)))
            })
            .collect::<Option<Vec<_>>>()?;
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
            reads_from: (set_reads || !bodies.is_empty()).then_some(spans.body_at.unwrap_or(0)),
            bodies,
        })
    }

    /// Whether the admission reads a body by a codec, and so names a codec
    /// besides its entry codec: it is then printed in the set's module of
    /// shared bodies, and in its entry codec's module where not
    /// (docs/adr/0229, D9).
    pub(crate) fn reads_by_codec(&self) -> bool {
        !self.bodies.is_empty()
    }

    /// The path a codec module names the admission by: in the set's module of
    /// shared bodies where it reads a body by a codec, and in the module of its
    /// entry codec, `entry_module`, where not.
    pub(crate) fn path(&self, entry_module: &str) -> String {
        if self.reads_by_codec() {
            crate::forge::shared_bodies::path_of(&self.name())
        } else {
            format!("{entry_module}::{}", self.name())
        }
    }

    /// Each body the admission reads by a codec: the identity, the build
    /// feature it is known under and the codec's name.
    pub(crate) fn body_reads(&self) -> Vec<(u64, Option<&str>, &str)> {
        self.bodies
            .iter()
            .map(|(id, codec)| {
                let feature = self
                    .known
                    .iter()
                    .find(|known| known.0 == *id)
                    .and_then(|known| known.2.as_deref());
                (*id, feature, codec.as_str())
            })
            .collect()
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
        // An admission that reads no body by a codec is the text it was before
        // it could (docs/adr/0229, D9), so its name does not move.
        let bodies = if self.bodies.is_empty() {
            String::new()
        } else {
            let bodies: Vec<String> = self
                .bodies
                .iter()
                .map(|(id, codec)| format!("{id:#x}:{codec}"))
                .collect();
            format!(";bodies={}", bodies.join(","))
        };
        format!(
            "known={};id={}:{:#x};mandatory={};reserved={reserved};reads={reads}{bodies}",
            known.join(","),
            self.id_shift,
            self.id_mask,
            self.mandatory,
        )
    }

    /// The first 64 bits of the SHA-256 of the admission's value, in upper-case
    /// hexadecimal, the case a static's name takes it in
    /// ([`crate::forge::shared_bodies::upper_digest`]), which names its
    /// `static` and its rules.
    fn digest(&self) -> String {
        crate::forge::shared_bodies::upper_digest(&self.canonical())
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
    /// chain's own `static` is, each body it reads by a codec read by what
    /// `read_of` answers for that codec's name, the runtime's read of a body at
    /// the codec's walk (docs/adr/0199, D4, amendment of 2026-12-17). `None`
    /// where `read_of` answers none for one of them.
    pub(crate) fn context(
        &self,
        read_of: &dyn Fn(&str) -> Option<String>,
    ) -> Option<serde_json::Value> {
        let known: Vec<serde_json::Value> = self
            .known
            .iter()
            .map(|(id, refuse, _)| {
                serde_json::json!({
                    "id": format!("{id:#x}"),
                    "repeat": if *refuse { "Refuse" } else { "Last" },
                })
            })
            .collect();
        let lacking = crate::forge::generator::rust_identities_left_out(
            self.known
                .iter()
                .map(|(id, _, feature)| (*id, feature.as_deref())),
        );
        let bodies = self
            .body_reads()
            .into_iter()
            .map(|(id, feature, codec)| {
                let read = read_of(codec)?;
                Some(serde_json::json!({
                    "id": format!("{id:#x}"),
                    "read": read,
                    "cfg": feature
                        .map(crate::forge::generator::rust_feature_cfg)
                        .unwrap_or_default(),
                }))
            })
            .collect::<Option<Vec<_>>>()?;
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
                "bodies": bodies,
            })
        });
        Some(serde_json::json!({
            "name": self.name(),
            "known": known,
            "lacking": lacking,
            "id_shift": self.id_shift,
            "id_mask": format!("{:#x}", self.id_mask),
            "mandatory": self.mandatory,
            "rules": rules,
        }))
    }
}

/// The admissions the chains of a set state, by the name of their entry codec,
/// each with the number of chains that state it (docs/adr/0225, D1).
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
                if !states_an_admission(field) {
                    continue;
                }
                let Some(entry) = crate::forge::codec_totality::child_alias(field)
                    .and_then(|alias| parent.imports.get(alias))
                    .and_then(|name| set.iter().find(|member| &member.codec.name == name))
                else {
                    continue;
                };
                if let Some(shared) = admission_of(parent, field, entry.codec) {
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

    /// Whether the chain `chain` of `parent`, over the entry codec `entry`,
    /// states no admission or one its set shares ([`Self::shared`]): a read of
    /// the chain then names no admission of its own codec's module.
    pub(crate) fn shares_the_chain_s(
        &self,
        parent: &SetCodec<'_>,
        chain: &CodecField,
        entry: &CodecModel,
    ) -> bool {
        !states_an_admission(chain)
            || admission_of(parent, chain, entry)
                .is_some_and(|admission| self.shared(&entry.name, &admission).is_some())
    }
}

/// Whether the chain `chain` states which entries it admits
/// (docs/adr/0173 decision 5).
fn states_an_admission(chain: &CodecField) -> bool {
    matches!(
        &chain.bit_size,
        BitSize::TlvChain {
            admission: Some(_),
            ..
        }
    )
}

/// The admission the chain `chain` of `parent`, over the entry codec `entry`,
/// states; `None` where it states none, or one its entry codec or an import of
/// `parent` does not resolve, which its own generation refuses by name.
fn admission_of(
    parent: &SetCodec<'_>,
    chain: &CodecField,
    entry: &CodecModel,
) -> Option<SharedAdmission> {
    let BitSize::TlvChain {
        admission: Some(admission),
        entry_id: Some(identifier),
        ..
    } = &chain.bit_size
    else {
        return None;
    };
    let spans =
        crate::forge::generator::resolve_chain_admission(identifier, admission, &entry.fields)
            .ok()?;
    SharedAdmission::of(
        &spans,
        reads_a_body_by_a_set(&parent.codec.admission_sets, &chain.id),
        |alias| parent.imports.get(alias).cloned(),
    )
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
            bodies: Vec::new(),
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
            gates_read_identity: true,
        }
    }

    /// The codec each alias of the documents below names: `zint_body` and
    /// `zint` both the codec `codec_zenoh_ext_zint`, `other_body` another.
    fn codec_of(alias: &str) -> Option<String> {
        match alias {
            "zint_body" | "zint" => Some("codec_zenoh_ext_zint".to_string()),
            "other_body" => Some("codec_other_body".to_string()),
            _ => None,
        }
    }

    /// An admission that reads a body by a codec its document names holds the
    /// codec by its name, whatever alias names it, reads from the byte its
    /// bodies start at, and is named apart from one that reads another codec
    /// or none; one whose alias names no codec is no admission of the set's.
    /// One that reads none is the value its spans state, and where a set of
    /// its document reads a body of it, it reads from the byte its bodies
    /// start at (docs/adr/0229, D9).
    ///
    /// Turns red where `SharedAdmission::of` refuses every admission that
    /// reads a body, holds the alias in place of the codec, or leaves the
    /// codec out of the value it is named by.
    #[test]
    fn an_admission_that_reads_a_body_by_its_documents_codec_holds_the_codec_by_name() {
        let by_zint = SharedAdmission::of(&spans(Some("zint_body")), false, codec_of)
            .expect("an admission reading a body by a codec");
        assert_eq!(
            by_zint.bodies,
            vec![(0x2, "codec_zenoh_ext_zint".to_string())]
        );
        assert_eq!(by_zint.reads_from, Some(1));
        assert!(by_zint.reads_by_codec());
        assert_eq!(
            SharedAdmission::of(&spans(Some("zint")), false, codec_of),
            Some(by_zint.clone()),
            "two aliases of one codec state two admissions"
        );
        let by_other = SharedAdmission::of(&spans(Some("other_body")), false, codec_of)
            .expect("an admission reading a body by another codec");
        let plain = SharedAdmission::of(&spans(None), false, codec_of)
            .expect("an admission reading no body");
        assert_ne!(by_zint.name(), by_other.name());
        assert_ne!(by_zint.name(), plain.name());
        assert_eq!(
            SharedAdmission::of(&spans(Some("unknown")), false, codec_of),
            None
        );
        assert_eq!(
            plain,
            SharedAdmission {
                known: vec![(0x1, false, None), (0x2, true, None)],
                id_shift: 0,
                id_mask: 0x1f,
                mandatory: 4,
                reserved: None,
                reads_from: None,
                bodies: Vec::new(),
            }
        );
        assert!(!plain.reads_by_codec());
        assert_eq!(
            SharedAdmission::of(&spans(None), true, codec_of).map(|read| read.reads_from),
            Some(Some(1))
        );
    }

    /// An admission that reads a body by a codec is named in the set's module
    /// of shared bodies, and one that reads none in its entry codec's module
    /// (docs/adr/0229, D9); each body is read by the read its codec's name
    /// answers, which is no function of the admission's own (docs/adr/0199,
    /// D4, amendment of 2026-12-17).
    ///
    /// Turns red where `SharedAdmission::path` names a reading admission in its
    /// entry codec's module, or where `SharedAdmission::context` reads a body
    /// by anything but what `read_of` answers for the body's codec.
    #[test]
    fn an_admission_that_reads_a_body_by_a_codec_is_named_in_the_module_of_shared_bodies() {
        let by_zint = SharedAdmission::of(&spans(Some("zint_body")), false, codec_of)
            .expect("an admission reading a body by a codec");
        assert_eq!(
            by_zint.path("super::codec_entry"),
            format!("super::shared_bodies::{}", by_zint.name())
        );
        assert_eq!(
            by_zint.body_reads(),
            vec![(0x2, None, "codec_zenoh_ext_zint")]
        );
        let read = "::sce_forge_runtime::codec::read_body::<super::codec_zenoh_ext_zint::CodecZenohExtZintWalk>";
        let read_of = |codec: &str| -> Option<String> {
            (codec == "codec_zenoh_ext_zint").then(|| read.to_string())
        };
        let context = by_zint
            .context(&read_of)
            .expect("each body's codec has a read");
        assert_eq!(context["rules"]["bodies"][0]["read"], read);
        assert_eq!(context["rules"]["reads"], true);
        assert_eq!(
            by_zint.context(&|_: &str| -> Option<String> { None }),
            None,
            "a body whose codec has no read prints no admission"
        );
        let plain = SharedAdmission::of(&spans(None), false, codec_of)
            .expect("an admission reading no body");
        assert_eq!(
            plain.path("super::codec_entry"),
            format!("super::codec_entry::{}", plain.name())
        );
        let plain_context = plain
            .context(&|_: &str| -> Option<String> { None })
            .expect("an admission reading no body asks for no read");
        assert_eq!(plain_context["rules"], serde_json::Value::Null);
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
