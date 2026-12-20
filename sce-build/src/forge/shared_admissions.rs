// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The admissions the chains of a generated set state alike, each printed once
//! (docs/adr/0225, D1).
//!
//! A chain that states which entries it admits is judged by a `ChainAdmit` its
//! view's scan is handed beside its rule (docs/adr/0173 decision 5). The admission is a
//! value: the identities the chain knows, each with its repeat rule and the
//! feature it is known under, the bits of the entry's carrier an identity is,
//! the flag that marks an entry mandatory and the value of the carrier it
//! reserves. Two chains of one entry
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
//! An admission is told from another by the number of the codec the body of
//! each known identity is read by, by rank, of the bodies of its set
//! (docs/adr/0225, D7, amendments of 2026-12-20 and fifth amendment): data,
//! which names no codec besides its entry codec, so the chains over an entry
//! that read their bodies by the same codecs share it, and every chain over
//! the entry is walked at one type. The numbers themselves are a table of
//! those bodies, and the admission holds where its own start and where its
//! entry's body starts, numbers and no pointer; the place is a function of the
//! numbers within the set's table, the body's start a fact of the entry, and
//! an admission is shared only among the chains over one entry, printed in
//! that entry's module, so one name never stands for two values. A chain that
//! reads none holds no numbers, and one that reads by a type of its own
//! module holds its own type's and shares nothing. A document generated alone
//! is a set of one, which shares nothing.

use std::collections::BTreeMap;

use crate::forge::body_reads::SetCodec;
use crate::forge::generator::AdmissionSpans;
use crate::forge::model::{BitSize, CodecField, CodecModel};
use crate::forge::shared_chain_bodies::{chain_body_reads, SetChainBodies};

/// One identity a shared admission knows: the identity whole, whether a second
/// entry of it refuses the frame, and the build feature it is known under.
type SharedKnown = (u64, bool, Option<String>);

/// The admission of a chain, whole, as its set compares it with another's: what
/// the printed `ChainAdmit` and its `ChainRules` are made of, the numbers of
/// the codecs its bodies are read by among them, and nothing of the chain's
/// site (docs/adr/0225, D1 and D7).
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
    /// The number of the codec the body of each rank is read by, of the bodies
    /// of the entry codec its set prints, the runtime's `NO_PLACE` for a rank
    /// no codec reads; none where the chain reads no body (docs/adr/0225, D7,
    /// amendment of 2026-12-20).
    bodies: Vec<u8>,
    /// Where [`Self::bodies`] start in the table of the bodies of its set
    /// (`ChainAdmit::reading`), which the admission holds in their stead;
    /// `None` where the chain reads no body. The set's table holds each run of
    /// numbers once, so it is the numbers' alone, and no part of the name.
    bodies_at: Option<u16>,
    /// Where an entry's body starts within the bytes it occupies
    /// (`ChainAdmit::reading`, docs/adr/0225, D7, fifth amendment): a fact of
    /// the entry codec, and an admission is shared only among the chains over
    /// one entry, so it is no part of the name either.
    body_at: u32,
}

impl SharedAdmission {
    /// The admission `spans` states, which reads no body ([`Self::reading`]).
    pub(crate) fn of(spans: &AdmissionSpans) -> Self {
        Self {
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
            bodies: Vec::new(),
            bodies_at: None,
            body_at: 0,
        }
    }

    /// This admission, the body of each rank read by the codec of the number
    /// `numbers` holds for it, which start at `at` in the table of the bodies
    /// of its set, each body `body_at` bytes into its entry, as
    /// `ChainAdmit::reading` prints it.
    pub(crate) fn reading(self, numbers: &[u8], (at, body_at): (u16, u32)) -> Self {
        Self {
            bodies: numbers.to_vec(),
            bodies_at: Some(at),
            body_at,
            ..self
        }
    }

    /// The path a codec module names the admission by: in the module of its
    /// entry codec, `entry_module`.
    pub(crate) fn path(&self, entry_module: &str) -> String {
        format!("{entry_module}::{}", self.name())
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
        // The numbers of the codecs the bodies are read by, which an admission
        // that reads none holds none of, so its name is the one it was
        // (docs/adr/0225, D7, amendment of 2026-12-20).
        let reads: Vec<String> = self.bodies.iter().map(u8::to_string).collect();
        format!(
            "known={};id={}:{:#x};mandatory={};reserved={reserved};reads={}",
            known.join(","),
            self.id_shift,
            self.id_mask,
            self.mandatory,
            reads.join(","),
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
        self.reserved
            .is_some()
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
        let rules = self.rules_name().map(|rules| {
            serde_json::json!({
                "name": rules,
                "at": rules,
                "reserved": self.reserved.map(|(bit, width, value)| serde_json::json!({
                    "bit": bit,
                    "width": width,
                    "value": format!("{value:#x}"),
                })),
            })
        });
        serde_json::json!({
            "name": self.name(),
            "known": known,
            "lacking": lacking,
            "id_shift": self.id_shift,
            "id_mask": format!("{:#x}", self.id_mask),
            "mandatory": self.mandatory,
            "rules": rules,
            "bodies_at": self.bodies_at.map(|at| format!("{at}, {}", self.body_at)),
        })
    }
}

/// The admissions the chains of a set state, by the name of their entry codec,
/// each with the number of chains that state it (docs/adr/0225, D1), and the
/// admission each chain states, by the name of its codec and its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SetAdmissions {
    by_entry: BTreeMap<String, BTreeMap<SharedAdmission, u32>>,
    by_chain: BTreeMap<(String, String), SharedAdmission>,
}

impl SetAdmissions {
    /// The admissions the chains of `set` state, each chain of a codec
    /// generated with its view, whose admission is what its view's scan is
    /// judged by, and whose entry codec is one of the set, with the numbers of
    /// the codecs of `bodies` it reads the body of each rank by
    /// ([`crate::forge::shared_chain_bodies::NumberedBodies::numbers_of`]) and
    /// where they start in the table of those bodies
    /// ([`crate::forge::shared_chain_bodies::NumberedBodies::place_of`]). A
    /// chain one of whose codecs the bodies of its entry codec do not number,
    /// or whose numbers the table does not place, reads by a type of its own,
    /// and is counted for no admission.
    pub(crate) fn count(set: &[SetCodec<'_>], bodies: &SetChainBodies) -> Self {
        let mut by_entry: BTreeMap<String, BTreeMap<SharedAdmission, u32>> = BTreeMap::new();
        let mut by_chain: BTreeMap<(String, String), SharedAdmission> = BTreeMap::new();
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
                let Some(stated) = admission_of(field, entry.codec) else {
                    continue;
                };
                let shared = match chain_body_reads(parent.codec, field, &entry.codec.fields) {
                    None => Some(stated),
                    Some(reads) => bodies.of(&entry.codec.name).and_then(|numbered| {
                        let numbers = numbered
                            .numbers_of(&reads, |alias| parent.imports.get(alias).cloned())?;
                        let at = numbered.place_of(&numbers)?;
                        Some(stated.reading(&numbers, (at, reads.body_at)))
                    }),
                };
                let Some(shared) = shared else {
                    continue;
                };
                *by_entry
                    .entry(entry.codec.name.clone())
                    .or_default()
                    .entry(shared.clone())
                    .or_default() += 1;
                by_chain.insert((parent.codec.name.clone(), field.id.clone()), shared);
            }
        }
        Self { by_entry, by_chain }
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

    /// Whether the chain `chain` of the codec `parent`, over the entry codec
    /// `entry`, states no admission or one its set shares ([`Self::shared`]):
    /// a read of the chain then names no admission of its own codec's module.
    pub(crate) fn shares_the_chain_s(
        &self,
        parent: &str,
        chain: &CodecField,
        entry: &CodecModel,
    ) -> bool {
        !states_an_admission(chain)
            || self
                .by_chain
                .get(&(parent.to_string(), chain.id.clone()))
                .is_some_and(|admission| self.shared(&entry.name, admission).is_some())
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

/// The admission the chain `chain`, over the entry codec `entry`, states;
/// `None` where it states none, or one its entry codec does not resolve, which
/// its own generation refuses by name.
fn admission_of(chain: &CodecField, entry: &CodecModel) -> Option<SharedAdmission> {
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
    Some(SharedAdmission::of(&spans))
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
            bodies: Vec::new(),
            bodies_at: None,
            body_at: 0,
        }
    }

    /// The admissions `counted` of the entry codec `entry`.
    fn set_of(entry: &str, counted: &[(SharedAdmission, u32)]) -> SetAdmissions {
        SetAdmissions {
            by_entry: BTreeMap::from([(
                entry.to_string(),
                counted.iter().cloned().collect::<BTreeMap<_, _>>(),
            )]),
            by_chain: BTreeMap::new(),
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

    /// The admission a chain states is what judges its entries: a chain that
    /// reads a body of a known identity by a codec states the admission a
    /// chain that reads none does, until the numbers of the codecs it reads by
    /// are given it ([`SharedAdmission::reading`]), which are no part of its
    /// spans; it is named in its entry codec's module and adds nothing to the
    /// identities it knows (docs/adr/0225, D7, amendment of 2026-12-20).
    ///
    /// Turns red where `SharedAdmission::of` holds a part of the chain's
    /// bodies, or `SharedAdmission::path` names an admission anywhere but in its
    /// entry codec's module.
    #[test]
    fn an_admission_is_what_judges_the_entries_and_no_read_of_a_body() {
        let reading = SharedAdmission::of(&spans(Some("zint_body")));
        let plain = SharedAdmission::of(&spans(None));
        assert_eq!(reading, plain);
        assert_eq!(
            plain,
            SharedAdmission {
                known: vec![(0x1, false, None), (0x2, true, None)],
                id_shift: 0,
                id_mask: 0x1f,
                mandatory: 4,
                reserved: None,
                bodies: Vec::new(),
                bodies_at: None,
                body_at: 0,
            }
        );
        assert_eq!(
            plain.path("super::codec_entry"),
            format!("super::codec_entry::{}", plain.name())
        );
        assert_eq!(plain.context()["rules"], serde_json::Value::Null);
    }

    /// The text an admission is named by keeps the part that once held where a
    /// body a set read started, empty, so the name of an admission that read
    /// none is the one it was.
    ///
    /// Turns red where `SharedAdmission::canonical` drops or fills that part.
    #[test]
    fn the_text_of_an_admission_keeps_its_name_where_it_read_no_body() {
        assert_eq!(
            admission(&[0x1, 0x2]).canonical(),
            "known=0x1:last:,0x2:last:;id=0:0x1f;mandatory=4;reserved=;reads="
        );
    }

    /// An admission is told by the numbers of the codecs its chain reads the
    /// body of each rank by, which its name is the digest of: two chains that
    /// read their bodies by the same codecs share one admission, and its
    /// context prints the place those numbers start at in the table of its
    /// bodies and where an entry's body starts, which `ChainAdmit::reading`
    /// holds, and not the numbers; a chain that reads by other codecs, or
    /// reads none, states another (docs/adr/0225, D7, amendments of 2026-12-20
    /// and fifth amendment). The place is no part of the name: within the
    /// set's table it is the numbers' alone.
    ///
    /// Turns red where `SharedAdmission::canonical` leaves the numbers out of
    /// the name or puts the place in it, or `SharedAdmission::context` prints
    /// another place than the admission holds, or the numbers themselves.
    #[test]
    fn an_admission_holds_the_numbers_of_the_codecs_its_bodies_are_read_by() {
        use crate::forge::shared_chain_bodies::NO_BODY;
        let plain = admission(&[0x1, 0x2]);
        let reading = plain.clone().reading(&[0, NO_BODY], (2, 1));
        assert_eq!(reading, plain.clone().reading(&[0, NO_BODY], (2, 1)));
        assert_eq!(
            reading.name(),
            plain.clone().reading(&[0, NO_BODY], (2, 1)).name()
        );
        assert_eq!(
            reading.name(),
            plain.clone().reading(&[0, NO_BODY], (4, 1)).name()
        );
        assert_ne!(reading.name(), plain.name());
        assert_ne!(
            reading.name(),
            plain.clone().reading(&[1, NO_BODY], (2, 1)).name()
        );
        assert!(reading.canonical().ends_with(";reads=0,255"));
        assert_eq!(reading.context()["bodies_at"], serde_json::json!("2, 1"));
        assert_eq!(
            plain.clone().reading(&[0, NO_BODY], (0, 1)).context()["bodies_at"],
            serde_json::json!("0, 1")
        );
        assert_eq!(plain.context()["bodies_at"], serde_json::Value::Null);
        assert!(reading.context().get("bodies").is_none());
    }

    /// An admission is shared only among the chains over one entry codec, and
    /// printed in that entry's module: two entry codecs whose chains state the
    /// same admission reading by the same numbers each hold one of their own,
    /// so one name never stands for two values, as where their places or the
    /// starts of their entries' bodies differ (docs/adr/0225, D1 and D7,
    /// amendment of 2026-12-20 and fifth amendment).
    ///
    /// Turns red where `SetAdmissions::shared` finds an admission of one entry
    /// codec for a chain over another.
    #[test]
    fn an_admission_is_shared_over_one_entry_at_that_entry_s_place() {
        use crate::forge::shared_chain_bodies::NO_BODY;
        let at_one = admission(&[0x1, 0x2]).reading(&[0, NO_BODY], (0, 1));
        let at_two = admission(&[0x1, 0x2]).reading(&[0, NO_BODY], (2, 1));
        assert_eq!(at_one.name(), at_two.name());
        let set = SetAdmissions {
            by_entry: BTreeMap::from([
                ("one".to_string(), BTreeMap::from([(at_one.clone(), 2)])),
                ("two".to_string(), BTreeMap::from([(at_two.clone(), 2)])),
            ]),
            by_chain: BTreeMap::new(),
        };
        assert_eq!(set.shared_of("one"), vec![&at_one]);
        assert_eq!(set.shared_of("two"), vec![&at_two]);
        assert_eq!(set.shared("one", &at_two), None);
        assert_eq!(set.shared("two", &at_one), None);
        assert_eq!(
            at_one.path("super::one"),
            format!("super::one::{}", at_one.name())
        );
        assert_ne!(at_one.path("super::one"), at_two.path("super::two"));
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
        for other in [&refusing, &featured, &reserving, &admission(&[0x1])] {
            assert_ne!(one.name(), other.name(), "{other:?}");
        }
        assert_eq!(one.rules_name(), None);
        assert_eq!(
            reserving.rules_name(),
            Some(format!("CHAIN_RULES_{}", reserving.digest()))
        );
    }
}
