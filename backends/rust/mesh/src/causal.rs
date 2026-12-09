// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The causal route's delivery layer (docs/adr/0085, sections 3, 3.2, 3.3
//! and 4.2): one copy's side of a causal broadcast group.
//!
//! A change this copy makes is offered here and answered with a verdict:
//! [`Verdict::Accepted`] with the dot the layer tagged it with, or
//! [`Verdict::Refused`] when the log has no room for one more change not yet
//! stable. An accepted change is released to the peers only once the host
//! reports its journal record committed ([`CausalLayer::committed`]), so a
//! number no peer has seen is the only one a crash can lose. A change that
//! arrives is delivered once, and only after every change in its context;
//! one that is not yet deliverable is held, and a gap is repaired by
//! exchanging vectors, never skipped: there is no gap timeout. Every change
//! sent or delivered is kept until the stable cut passes it. Each vector names
//! one repair partner, the only member that answers it, and the answer goes to
//! the vector's sender alone (docs/adr/0085, section 3.4).
//!
//! Every decision is a call into the generated standard rules
//! (`sce:std/mesh`): whether a change is dropped, delivered or held
//! (`causal_admit`), the merge of two vectors (`causal_raise`), whether a
//! vector lacks a change (`causal_lacks`), the stable cut (`causal_cut`) and
//! the repair partner a vector names (`causal_partner`).
//! What this module adds is the state those rules are applied to and the
//! messages themselves while they are held or logged. It is generic over the
//! message (`M`), which the router instantiates with an envelope's bytes, and
//! transport-free, like the rest of the core.
//!
//! The author of a dot is a replica: one incarnation of one member, a UUID v7
//! the host draws when an incarnation begins and keeps in the copy's journal
//! beside the highest number it used ([`Start`]). A copy that cannot know its
//! highest number begins a new incarnation, never one asked of its peers.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use sce_forge_runtime::algorithm::AlgorithmError;
use sce_forge_runtime::codec::BoundedList;
use sce_portable_bytes::Heap;

use crate::generated::causal_admission::CausalAdmission;
use crate::generated::causal_admit::causal_admit;
use crate::generated::causal_cut::causal_cut;
use crate::generated::causal_entry::CausalEntryPayload;
use crate::generated::causal_known::CausalKnownPayload;
use crate::generated::causal_lacks::causal_lacks;
use crate::generated::causal_partner::causal_partner;
use crate::generated::causal_raise::causal_raise;
use crate::generated::envelope::Envelope;
use crate::generated::envelope_id::EnvelopeIdPayload;

/// One entry of a version vector, and the dot of one change: a replica and
/// a number among its changes (`sce:std/mesh/causal_entry`).
pub type Entry = CausalEntryPayload;

/// The most entries a vector holds: the bound of a view, of the envelope's
/// `causal_vector` and of the rules' lists.
pub const VECTOR_BOUND: usize = 64;

/// A replica identity: one incarnation of one member of a group, a 16-byte
/// UUID v7 unique within the group and never used again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Replica(pub [u8; 16]);

impl Replica {
    /// This replica's entry at `seq`: its identity as the rules hold it, its
    /// first eight bytes and its last eight, big-endian.
    pub fn entry(self, seq: u64) -> Entry {
        let mut hi = [0u8; 8];
        let mut lo = [0u8; 8];
        hi.copy_from_slice(&self.0[..8]);
        lo.copy_from_slice(&self.0[8..]);
        Entry {
            hi: u64::from_be_bytes(hi),
            lo: u64::from_be_bytes(lo),
            seq,
        }
    }

    /// The replica an entry names.
    pub fn of(entry: &Entry) -> Self {
        let mut id = [0u8; 16];
        id[..8].copy_from_slice(&entry.hi.to_be_bytes());
        id[8..].copy_from_slice(&entry.lo.to_be_bytes());
        Self(id)
    }
}

/// The dot a change is tagged with: its author and its number, from 1 with
/// no gap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dot {
    pub replica: Replica,
    pub seq: u64,
}

impl Dot {
    /// This dot as an entry of a vector.
    pub fn entry(self) -> Entry {
        self.replica.entry(self.seq)
    }

    /// The dot an entry names.
    pub fn of(entry: &Entry) -> Self {
        Self {
            replica: Replica::of(entry),
            seq: entry.seq,
        }
    }
}

/// A causal binding's group as the deployment gives it: its name and the view
/// of epoch 0, the only view until view changes land (docs/adr/0085, section
/// 3.3). Each entry of `view` names one instance as `<device>/<machine>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CausalGroup {
    pub name: &'static str,
    pub epoch: u64,
    pub view: &'static [&'static str],
}

/// What a tagged envelope or a `causalVector` carries: the view's epoch
/// (envelope key 19) and a vector (key 20) whose first entry is its sender's
/// own. On a change that entry is the change's dot and the rest its context;
/// on a `causalVector` the vector is the sender's delivered vector.
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub epoch: u64,
    pub vector: Vec<Entry>,
}

/// What the host reads from the copy's own journal when a copy starts: the
/// replica identity of its incarnation and its delivered vector, its own
/// entry being the highest number it used.
#[derive(Debug, Clone, PartialEq)]
pub struct JournalRecord {
    pub replica: Replica,
    pub delivered: Vec<Entry>,
}

/// How an incarnation starts (docs/adr/0085, section 3.3.2).
#[derive(Debug, Clone, PartialEq)]
pub enum Start {
    /// A normal restart: the copy's journal says who it is and what it
    /// delivered, and it continues after its highest number.
    Journal(JournalRecord),
    /// A copy that cannot know its own highest number begins a new
    /// incarnation, with an identity the host has just drawn.
    NewIncarnation(Replica),
}

impl Start {
    /// The start of a copy whose journal gave `journal`, or none: a copy
    /// restored from an older save, or set up again from its seed, has no
    /// journal record of its own, and begins under `fresh` instead. It never
    /// asks its peers for its number: the change with the highest one may be
    /// held only by a member that is offline.
    pub fn from_journal(journal: Option<JournalRecord>, fresh: Replica) -> Self {
        match journal {
            Some(record) => Self::Journal(record),
            None => Self::NewIncarnation(fresh),
        }
    }
}

/// The layer's answer to a change its copy offers (docs/adr/0093,
/// section 3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Tagged with this dot; the host records it in the journal, then calls
    /// [`CausalLayer::committed`].
    Accepted(Dot),
    /// Not tagged: it took no number, and no copy takes it in.
    Refused(Refusal),
}

/// Why an offer was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The log holds as many changes not yet stable as the deployment allows;
    /// the list tells it as `noRoomForHistory`, and stability frees room.
    NoRoomForHistory,
    /// The incarnation used every number a dot can carry.
    NumbersExhausted,
}

/// Why an offer could not be answered.
#[derive(Debug, Clone, PartialEq)]
pub enum OfferError<E> {
    /// The message for the tagged change could not be made; no number was
    /// taken.
    Build(E),
    /// A rule refused its input.
    Rule(AlgorithmError),
}

/// Why something that arrived was not taken in.
#[derive(Debug, Clone, PartialEq)]
pub enum Rejected {
    /// Tagged with another epoch than the current view's: raised, not
    /// delivered.
    OtherEpoch { epoch: u64 },
    /// Tagged by a replica the view does not hold: raised, not delivered.
    NotInView { replica: Replica },
    /// A vector with no sender entry, or more entries than a view holds.
    Malformed,
    /// A rule refused its input.
    Rule(AlgorithmError),
}

/// A change in the log: its dot, the message as it was sent, and whether it
/// has been released to the peers.
#[derive(Debug, Clone)]
struct Logged<M> {
    dot: Entry,
    message: M,
    released: bool,
}

/// A change held until it is deliverable: its tag and its message.
#[derive(Debug, Clone)]
struct Held<M> {
    dot: Entry,
    context: Vec<Entry>,
    message: M,
}

/// One copy's causal delivery layer for one group.
#[derive(Debug, Clone)]
pub struct CausalLayer<M> {
    group: CausalGroup,
    replica: Replica,
    /// What this copy delivered, its own entry among them.
    delivered: Vec<Entry>,
    /// The latest delivered vector known of each other member, by replica.
    known: BTreeMap<Replica, Vec<Entry>>,
    /// The repair partner this copy's last vector named, `None` before it
    /// named any (docs/adr/0085, section 3.4).
    partner: Option<Replica>,
    held: Vec<Held<M>>,
    log: Vec<Logged<M>>,
    /// The most changes the log may hold not yet stable.
    room: usize,
}

impl<M: Clone> CausalLayer<M> {
    /// A layer for `group`, started as `start` says, whose log holds at most
    /// `room` changes not yet stable.
    pub fn new(group: CausalGroup, start: Start, room: usize) -> Self {
        let (replica, mut delivered) = match start {
            Start::Journal(record) => (record.replica, record.delivered),
            Start::NewIncarnation(replica) => (replica, Vec::new()),
        };
        // The copy's own entry is always present, at 0 before its first
        // change, so its vector says who sent it.
        if !delivered.iter().any(|e| Replica::of(e) == replica) {
            delivered.insert(0, replica.entry(0));
        }
        Self {
            group,
            replica,
            delivered,
            known: BTreeMap::new(),
            partner: None,
            held: Vec::new(),
            log: Vec::new(),
            room,
        }
    }

    /// The replica identity this incarnation tags its changes with.
    pub fn replica(&self) -> Replica {
        self.replica
    }

    /// What this copy delivered, its own entry among them.
    pub fn delivered(&self) -> &[Entry] {
        &self.delivered
    }

    /// How many changes are held until they are deliverable.
    pub fn held_len(&self) -> usize {
        self.held.len()
    }

    /// How many changes the log keeps until the stable cut passes them.
    pub fn log_len(&self) -> usize {
        self.log.len()
    }

    /// The highest number this incarnation used.
    pub fn own_seq(&self) -> u64 {
        seen(&self.delivered, self.replica)
    }

    /// Offer a change this copy made. When the log has room, the layer tags
    /// it with the next dot and its delivered vector, asks `build` for the
    /// message that carries that tag, counts the change delivered here and
    /// logs it; the message is released by [`Self::committed`]. When the log
    /// has no room the change is refused and takes no number, and when
    /// `build` fails nothing is taken either.
    pub fn offer<E>(
        &mut self,
        build: impl FnOnce(&Tag) -> Result<M, E>,
    ) -> Result<Verdict, OfferError<E>> {
        // §mesh-10.12, offer and verdict: a log with no room for one more
        // change not yet stable refuses it, and a refused change takes no
        // number; an accepted one counts as delivered here once it is tagged.
        if self.log.len() >= self.room {
            return Ok(Verdict::Refused(Refusal::NoRoomForHistory));
        }
        let Some(seq) = self.own_seq().checked_add(1) else {
            return Ok(Verdict::Refused(Refusal::NumbersExhausted));
        };
        let dot = self.replica.entry(seq);
        let raised = raise(&self.delivered, &[dot]).map_err(OfferError::Rule)?;
        let tag = self.tag_of(dot, &raised);
        let message = build(&tag).map_err(OfferError::Build)?;
        self.delivered = raised;
        self.log.push(Logged {
            dot,
            message,
            released: false,
        });
        Ok(Verdict::Accepted(Dot {
            replica: self.replica,
            seq,
        }))
    }

    /// The host committed the journal record of `dot`: every accepted change
    /// of this incarnation up to it may now leave, in the order it was
    /// accepted. These are the messages to send to the group.
    pub fn committed(&mut self, dot: Dot) -> Vec<M> {
        if dot.replica != self.replica {
            return Vec::new();
        }
        let replica = self.replica;
        self.log
            .iter_mut()
            .filter(|logged| {
                !logged.released && Replica::of(&logged.dot) == replica && logged.dot.seq <= dot.seq
            })
            .map(|logged| {
                logged.released = true;
                logged.message.clone()
            })
            .collect()
    }

    /// A change that arrived, tagged `tag`: what it lets this copy deliver,
    /// in a causal order. A change delivered already is dropped, the next
    /// change of its author whose context is delivered is delivered with
    /// every held change that then follows, and any other is held. An echo
    /// of this copy's own change is dropped.
    pub fn receive(&mut self, tag: &Tag, message: M) -> Result<Vec<M>, Rejected> {
        let sender = self.sender_of(tag)?;
        let replica = Replica::of(&sender);
        if replica == self.replica {
            return Ok(Vec::new());
        }
        self.admit_member(replica)?;
        self.note_known(replica, &tag.vector)?;
        let mut out = Vec::new();
        // §mesh-10.12, the rule: a change at or below its author's column is
        // dropped, the next one whose context is delivered is delivered with
        // every held change that then follows, and any other is held.
        match causal_admit(&self.delivered, sender, &tag.vector).map_err(Rejected::Rule)? {
            CausalAdmission::Drop => {}
            CausalAdmission::Hold => {
                let already = self.held.iter().any(|h| {
                    h.dot.hi == sender.hi && h.dot.lo == sender.lo && h.dot.seq == sender.seq
                });
                // A hold past the log's room is let go: the change is still
                // the sender's, and a later vector exchange brings it again.
                if !already && self.held.len() < self.room {
                    self.held.push(Held {
                        dot: sender,
                        context: tag.vector.clone(),
                        message,
                    });
                }
            }
            CausalAdmission::Deliver => {
                self.deliver(sender, message, &mut out)?;
                self.drain_held(&mut out)?;
                self.prune()?;
            }
        }
        Ok(out)
    }

    /// This copy's `causalVector`: the epoch and its delivered vector, its
    /// own entry first. Sent on a period and whenever a link comes back.
    pub fn summary(&self) -> Tag {
        let own = self.replica.entry(self.own_seq());
        self.tag_of(own, &self.delivered)
    }

    /// The repair partner this copy's next `causalVector` names
    /// (docs/adr/0085, section 3.4): the member heard from after the one its
    /// last vector named, in replica-identity order, and the first again
    /// after the last (`causal_partner`); `None` while it has heard from no
    /// other member, when the vector is a mark alone. Each call is one step
    /// of the rotation, so the host takes one for each vector it sends. The
    /// rule declares no `may-fail` and its one append is proven within the
    /// bound of the list it returns (SCE_FORGE.md §4.12), so the step cannot
    /// fail.
    pub fn next_partner(&mut self) -> Option<Replica> {
        let members: Vec<EnvelopeIdPayload> = self.known.keys().copied().map(id_of).collect();
        let last = self.partner.map_or(NIL, id_of);
        let mut chosen: BoundedList<EnvelopeIdPayload, 1, Heap> = BoundedList::new();
        causal_partner(&members, id_of(self.replica), last, &mut chosen);
        let partner = chosen.as_slice().first().copied().map(replica_of_id);
        if partner.is_some() {
            self.partner = partner;
        }
        partner
    }

    /// A member's `causalVector`, naming `partner` as its repair partner:
    /// recorded as that member's latest known vector (its mark, which moves
    /// the stable cut), and, when it names this copy, answered with every
    /// released change of the log the vector lacks, in the order the log
    /// holds them (a causal order), as they were sent. A copy the vector does
    /// not name answers nothing: one member answers each vector
    /// (docs/adr/0085, section 3.4).
    pub fn receive_summary(
        &mut self,
        tag: &Tag,
        partner: Option<Replica>,
    ) -> Result<Vec<M>, Rejected> {
        let sender = self.sender_of(tag)?;
        let replica = Replica::of(&sender);
        if replica == self.replica {
            return Ok(Vec::new());
        }
        self.admit_member(replica)?;
        self.note_known(replica, &tag.vector)?;
        // §mesh-10.12, repair: only the partner the vector names answers it.
        let answer = if partner == Some(self.replica) {
            self.log
                .iter()
                .filter(|logged| logged.released && causal_lacks(&tag.vector, logged.dot))
                .map(|logged| logged.message.clone())
                .collect()
        } else {
            Vec::new()
        };
        self.prune()?;
        Ok(answer)
    }

    /// The stable cut: the pointwise minimum, over the view's members, of the
    /// latest delivered vector known from each, with a member not heard from
    /// at 0 (`causal_cut`).
    pub fn stable_cut(&self) -> Result<Vec<Entry>, Rejected> {
        let mut known: Vec<CausalKnownPayload> = Vec::new();
        let rows = core::iter::once((self.replica, self.delivered.as_slice())).chain(
            self.known
                .iter()
                .map(|(replica, vector)| (*replica, vector.as_slice())),
        );
        for (holder, vector) in rows {
            let id = holder.entry(0);
            known.extend(vector.iter().map(|e| CausalKnownPayload {
                holder_hi: id.hi,
                holder_lo: id.lo,
                hi: e.hi,
                lo: e.lo,
                seq: e.seq,
            }));
        }
        let members = u32::try_from(self.group.view.len()).unwrap_or(u32::MAX);
        let mut cut: BoundedList<Entry, VECTOR_BOUND, Heap> = BoundedList::new();
        causal_cut(members, &known, &mut cut).map_err(Rejected::Rule)?;
        Ok(cut.as_slice().to_vec())
    }

    /// The tag a message of this copy carries: the epoch, and `own` first,
    /// then every other entry of `vector`.
    fn tag_of(&self, own: Entry, vector: &[Entry]) -> Tag {
        let mut entries = Vec::with_capacity(vector.len());
        entries.push(own);
        entries.extend(
            vector
                .iter()
                .filter(|e| Replica::of(e) != self.replica)
                .copied(),
        );
        Tag {
            epoch: self.group.epoch,
            vector: entries,
        }
    }

    /// The sender entry of a tag of this view, or why it is not one.
    fn sender_of(&self, tag: &Tag) -> Result<Entry, Rejected> {
        if tag.epoch != self.group.epoch {
            return Err(Rejected::OtherEpoch { epoch: tag.epoch });
        }
        if tag.vector.len() > VECTOR_BOUND {
            return Err(Rejected::Malformed);
        }
        tag.vector.first().copied().ok_or(Rejected::Malformed)
    }

    /// Hold `replica` to the view: a member already heard from, or one more
    /// while the view has a member no replica holds yet. Until view changes
    /// land the view is epoch 0's, and each of its members is held by the
    /// first replica that presents itself for it; a replica past the view's
    /// size is a second incarnation of a member, which is not delivered.
    fn admit_member(&self, replica: Replica) -> Result<(), Rejected> {
        if self.known.contains_key(&replica) || 1 + self.known.len() < self.group.view.len() {
            Ok(())
        } else {
            Err(Rejected::NotInView { replica })
        }
    }

    /// Raise the latest vector known of `replica` by `vector`.
    fn note_known(&mut self, replica: Replica, vector: &[Entry]) -> Result<(), Rejected> {
        let current = self.known.get(&replica).map(Vec::as_slice).unwrap_or(&[]);
        let raised = raise(current, vector).map_err(Rejected::Rule)?;
        self.known.insert(replica, raised);
        Ok(())
    }

    /// Deliver the change `dot`: raise the delivered vector by it, log it and
    /// hand its message on.
    fn deliver(&mut self, dot: Entry, message: M, out: &mut Vec<M>) -> Result<(), Rejected> {
        self.delivered = raise(&self.delivered, &[dot]).map_err(Rejected::Rule)?;
        self.log.push(Logged {
            dot,
            message: message.clone(),
            released: true,
        });
        out.push(message);
        Ok(())
    }

    /// Deliver every held change that is now deliverable, each after the ones
    /// its context names, and let go of every held change now delivered.
    fn drain_held(&mut self, out: &mut Vec<M>) -> Result<(), Rejected> {
        loop {
            let mut next = None;
            let mut index = 0;
            while index < self.held.len() {
                let held = &self.held[index];
                match causal_admit(&self.delivered, held.dot, &held.context)
                    .map_err(Rejected::Rule)?
                {
                    CausalAdmission::Drop => {
                        self.held.remove(index);
                    }
                    CausalAdmission::Deliver => {
                        next = Some(index);
                        break;
                    }
                    CausalAdmission::Hold => index += 1,
                }
            }
            let Some(index) = next else {
                return Ok(());
            };
            let held = self.held.remove(index);
            self.deliver(held.dot, held.message, out)?;
        }
    }

    /// Drop every logged change the stable cut covers: it is delivered at
    /// every member of the view, so no repair can ask for it.
    fn prune(&mut self) -> Result<(), Rejected> {
        let cut = self.stable_cut()?;
        self.log.retain(|logged| causal_lacks(&cut, logged.dot));
        Ok(())
    }
}

/// The nil identity, which no replica holds: the last partner of a copy that
/// has named none (`causal_partner`).
const NIL: EnvelopeIdPayload = EnvelopeIdPayload { hi: 0, lo: 0 };

/// The identity of `replica` as the rules hold it: its two big-endian halves.
fn id_of(replica: Replica) -> EnvelopeIdPayload {
    let entry = replica.entry(0);
    EnvelopeIdPayload {
        hi: entry.hi,
        lo: entry.lo,
    }
}

/// The replica an identity of the rules names.
fn replica_of_id(id: EnvelopeIdPayload) -> Replica {
    Replica::of(&Entry {
        hi: id.hi,
        lo: id.lo,
        seq: 0,
    })
}

/// `vector` raised by `other` (`causal_raise`).
fn raise(vector: &[Entry], other: &[Entry]) -> Result<Vec<Entry>, AlgorithmError> {
    let mut out: BoundedList<Entry, VECTOR_BOUND, Heap> = BoundedList::new();
    causal_raise(vector, other, &mut out)?;
    Ok(out.as_slice().to_vec())
}

/// The tag `envelope` carries in keys 19 (`causal_epoch`) and 20
/// (`causal_vector`), `None` when it carries neither, and
/// [`Rejected::Malformed`] when it carries one without the other.
pub fn envelope_tag(envelope: &Envelope<'_>) -> Result<Option<Tag>, Rejected> {
    match (envelope.causal_epoch, envelope.causal_vector.as_ref()) {
        (None, None) => Ok(None),
        (Some(epoch), Some(vector)) => Ok(Some(Tag {
            epoch,
            vector: vector.as_slice().to_vec(),
        })),
        _ => Err(Rejected::Malformed),
    }
}

/// The repair partner a `causalVector` names in key 22 (`causal_partner`),
/// `None` when it names none (docs/adr/0085, section 3.4).
pub fn envelope_partner(envelope: &Envelope<'_>) -> Option<Replica> {
    envelope.causal_partner.map(|id| Replica(id.into()))
}

/// `envelope` with `tag` in keys 19 and 20.
pub fn stamp<'a>(mut envelope: Envelope<'a>, tag: &Tag) -> Result<Envelope<'a>, Rejected> {
    let vector = BoundedList::from_slice(&tag.vector).map_err(|_| Rejected::Malformed)?;
    envelope.causal_epoch = Some(tag.epoch);
    envelope.causal_vector = Some(vector);
    Ok(envelope)
}

/// The number `vector` gives `replica`, 0 when it names none.
fn seen(vector: &[Entry], replica: Replica) -> u64 {
    vector
        .iter()
        .find(|e| Replica::of(e) == replica)
        .map_or(0, |e| e.seq)
}

// The tests of docs/adr/0085, section 9.2 for the Rust core. Each names the
// change to the rule that turns it red.
#[cfg(test)]
mod tests {
    use super::*;
    use alloc::collections::BTreeSet;

    const VIEW: CausalGroup = CausalGroup {
        name: "people",
        epoch: 0,
        view: &[
            "phone/phone_list",
            "laptop/laptop_list",
            "tablet/tablet_list",
        ],
    };
    const PAIR: CausalGroup = CausalGroup {
        name: "pair",
        epoch: 0,
        view: &["phone/phone_list", "laptop/laptop_list"],
    };

    /// A message as the tests carry it: the tag it was sent with and a name.
    type Msg = (Tag, u32);

    fn replica(n: u8) -> Replica {
        Replica([n; 16])
    }

    fn layer(group: CausalGroup, n: u8, room: usize) -> CausalLayer<Msg> {
        CausalLayer::new(group, Start::NewIncarnation(replica(n)), room)
    }

    /// Offer the change `name` and commit its journal record: the message
    /// that leaves for the group.
    fn make(at: &mut CausalLayer<Msg>, name: u32) -> Msg {
        let verdict = at
            .offer(|tag| Ok::<Msg, ()>((tag.clone(), name)))
            .expect("an offer is answered");
        let Verdict::Accepted(dot) = verdict else {
            panic!("expected the change accepted, got {verdict:?}");
        };
        let mut sent = at.committed(dot);
        assert_eq!(sent.len(), 1, "one change released per commit");
        sent.remove(0)
    }

    /// Give `message` to `at`: the names it delivers, in order.
    fn give(at: &mut CausalLayer<Msg>, message: &Msg) -> Vec<u32> {
        at.receive(&message.0, message.clone())
            .expect("a change of the view is taken in")
            .into_iter()
            .map(|(_, name)| name)
            .collect()
    }

    /// Give `to` the `causalVector` of `from` naming `to` as its repair
    /// partner: what `to` answers with.
    fn exchange(from: &CausalLayer<Msg>, to: &mut CausalLayer<Msg>) -> Vec<Msg> {
        let partner = Some(to.replica());
        to.receive_summary(&from.summary(), partner)
            .expect("a vector of the view is taken in")
    }

    /// Give `to` the `causalVector` of `from` naming no partner: a mark
    /// alone, which `to` answers with nothing.
    fn mark(from: &CausalLayer<Msg>, to: &mut CausalLayer<Msg>) {
        let answer = to
            .receive_summary(&from.summary(), None)
            .expect("a vector of the view is taken in");
        assert!(
            answer.is_empty(),
            "a vector that names no partner is a mark alone"
        );
    }

    fn column(at: &CausalLayer<Msg>, of: Replica) -> u64 {
        seen(at.delivered(), of)
    }

    /// Drop. Red if `dot.seq <= seen` becomes `<` in causal_admit: the
    /// change given again is then held, not dropped.
    #[test]
    fn a_change_given_again_is_dropped_and_not_held() {
        let mut p = layer(VIEW, 1, 16);
        let mut q = layer(VIEW, 2, 16);
        let c1 = make(&mut p, 1);
        assert_eq!(give(&mut q, &c1), [1]);
        assert_eq!(give(&mut q, &c1), Vec::<u32>::new());
        assert_eq!(q.held_len(), 0);
        assert_eq!(column(&q, replica(1)), 1);
    }

    /// Deliver. Red if the delivered vector is not raised by the change
    /// delivered: the author's next change is then held.
    #[test]
    fn the_next_change_is_delivered_once_and_raises_its_authors_column() {
        let mut p = layer(VIEW, 1, 16);
        let mut q = layer(VIEW, 2, 16);
        let c1 = make(&mut p, 1);
        let c2 = make(&mut p, 2);
        assert_eq!(give(&mut q, &c1), [1]);
        assert_eq!(column(&q, replica(1)), 1);
        assert_eq!(give(&mut q, &c2), [2]);
        assert_eq!(column(&q, replica(1)), 2);
    }

    /// Hold, a gap of the author. Red if `dot.seq === seen + 1` is weakened
    /// to `dot.seq > seen`: the change past the gap is then delivered first.
    #[test]
    fn a_change_past_a_gap_of_its_author_is_held_until_the_gap_fills() {
        let mut p = layer(VIEW, 1, 16);
        let mut q = layer(VIEW, 2, 16);
        let c1 = make(&mut p, 1);
        let c2 = make(&mut p, 2);
        assert_eq!(give(&mut q, &c2), Vec::<u32>::new());
        assert_eq!(q.held_len(), 1);
        assert_eq!(give(&mut q, &c1), [1, 2]);
        assert_eq!(q.held_len(), 0);
    }

    /// Hold, an uncovered context. Red if the check `C[b] <= D[b]` is
    /// removed from causal_admit: the change is then delivered before the
    /// change of another author it depends on.
    #[test]
    fn a_change_whose_context_is_not_delivered_is_held_until_it_is() {
        let mut p = layer(VIEW, 1, 16);
        let mut q = layer(VIEW, 2, 16);
        let mut r = layer(VIEW, 3, 16);
        let c1 = make(&mut p, 1);
        assert_eq!(give(&mut r, &c1), [1]);
        let d1 = make(&mut r, 10);
        assert_eq!(give(&mut q, &d1), Vec::<u32>::new());
        assert_eq!(give(&mut q, &c1), [1, 10]);
    }

    /// No gap timeout. Red if anything other than the change before it
    /// releases a held change, as a gap timeout that fast-forwards the
    /// author's column would.
    #[test]
    fn a_held_change_stays_held_however_many_vectors_pass() {
        let mut p = layer(VIEW, 1, 16);
        let mut q = layer(VIEW, 2, 16);
        let mut r = layer(VIEW, 3, 16);
        let c1 = make(&mut p, 1);
        let c2 = make(&mut p, 2);
        assert_eq!(give(&mut q, &c2), Vec::<u32>::new());
        for _ in 0..1000 {
            exchange(&r, &mut q);
            exchange(&q, &mut r);
        }
        assert_eq!(q.held_len(), 1);
        assert_eq!(column(&q, replica(1)), 0);
        assert_eq!(give(&mut q, &c1), [1, 2]);
    }

    /// Repair by vector. Red if what a vector lacks is computed as empty:
    /// the lost change is then never sent again.
    #[test]
    fn a_lost_change_is_received_after_one_vector_exchange() {
        let mut p = layer(VIEW, 1, 16);
        let mut q = layer(VIEW, 2, 16);
        let _lost = make(&mut p, 1);
        let answer = exchange(&q, &mut p);
        assert_eq!(answer.len(), 1);
        assert_eq!(give(&mut q, &answer[0]), [1]);
    }

    /// The partner. A copy that has heard from no member names none; one that
    /// has names the members it heard from in replica-identity order, one step
    /// for each vector, and the first again after the last. Red if the
    /// rotation does not move (the second vector names replica 2 again), or
    /// follows the order the members were heard in (the first names 3).
    #[test]
    fn a_vector_names_each_member_heard_from_in_turn_by_identity() {
        let mut p = layer(VIEW, 1, 16);
        assert_eq!(p.next_partner(), None);
        let r = layer(VIEW, 3, 16);
        let q = layer(VIEW, 2, 16);
        mark(&r, &mut p);
        mark(&q, &mut p);
        assert_eq!(p.next_partner(), Some(replica(2)));
        assert_eq!(p.next_partner(), Some(replica(3)));
        assert_eq!(p.next_partner(), Some(replica(2)));
    }

    /// Only the partner answers. A vector that lacks a change two members
    /// hold is answered by the one it names, and the other records the mark
    /// and answers nothing; a vector that names no partner is answered by
    /// none. Red if a member the vector does not name answers, which is the
    /// rule of docs/adr/0085 section 3.2 before section 3.4: the author then
    /// sends the change too.
    #[test]
    fn only_the_partner_a_vector_names_answers_it() {
        let mut p = layer(VIEW, 1, 16);
        let mut q = layer(VIEW, 2, 16);
        let mut r = layer(VIEW, 3, 16);
        let c1 = make(&mut p, 1);
        assert_eq!(give(&mut r, &c1), [1]);
        let vector = q.summary();
        assert_eq!(p.receive_summary(&vector, Some(replica(3))), Ok(Vec::new()));
        assert_eq!(r.receive_summary(&vector, None), Ok(Vec::new()));
        let answer = r
            .receive_summary(&vector, Some(replica(3)))
            .expect("a vector of the view is taken in");
        assert_eq!(answer.len(), 1);
        assert_eq!(give(&mut q, &answer[0]), [1]);
    }

    /// The stable cut. Red if the minimum becomes a maximum (the cut is then
    /// {p:2}), or if a member whose vector is unknown is left out (the cut
    /// is then not empty before the third member is heard from).
    #[test]
    fn the_stable_cut_is_the_minimum_over_the_view_with_an_unknown_member_at_zero() {
        let mut p = layer(VIEW, 1, 16);
        let mut q = layer(VIEW, 2, 16);
        let mut r = layer(VIEW, 3, 16);
        let c1 = make(&mut p, 1);
        let c2 = make(&mut p, 2);
        give(&mut q, &c1);
        give(&mut q, &c2);
        exchange(&q, &mut p);
        assert_eq!(p.stable_cut().unwrap(), Vec::<Entry>::new());
        give(&mut r, &c1);
        exchange(&r, &mut p);
        assert_eq!(p.stable_cut().unwrap(), [replica(1).entry(1)]);
    }

    /// What `known` holds of member `holder`'s vector: the number it gives
    /// `author`, each of a view of at most 64 given one id as member and as
    /// author.
    fn known_of(holder: u64, author: u64, seq: u64) -> CausalKnownPayload {
        CausalKnownPayload {
            holder_hi: holder + 1,
            holder_lo: 0xa5,
            hi: author + 1,
            lo: 0xa5,
            seq,
        }
    }

    /// The entry of the cut that gives `author` the number `seq`.
    fn stable(author: u64, seq: u64) -> Entry {
        Entry {
            hi: author + 1,
            lo: 0xa5,
            seq,
        }
    }

    /// The stable cut `causal_cut` answers for `members` and `known`.
    fn cut_of(members: u32, known: &[CausalKnownPayload]) -> Vec<Entry> {
        let mut cut: BoundedList<Entry, VECTOR_BOUND, Heap> = BoundedList::new();
        assert!(
            causal_cut(members, known, &mut cut).is_ok(),
            "the cut of a view of at most 64 members fits its bound"
        );
        cut.as_slice().to_vec()
    }

    /// The cut of a full view: 64 members, each knowing all 64 authors but
    /// the last, which names two, so `known` holds 4034 entries, judged once
    /// for each of 64 rounds as a copy judges it at every change it takes in.
    /// The two authors every member names are in the cut, at the least
    /// number any member gives each, in the order `known` first names them;
    /// every other author is left out. Red if an author some member does not
    /// name is in the cut, if an author is judged at more than one entry, or
    /// if the minimum becomes a maximum. A cut that walks `known` once per
    /// member for every entry of an author left out takes about 1e9 steps a
    /// round, where one walk per author takes about 1e6.
    #[test]
    fn the_cut_of_a_view_of_sixty_four_holds_each_author_every_member_names() {
        const SIZE: u64 = 64;
        let seq_of =
            |holder: u64, author: u64, round: u64| 1 + (holder * 31 + author * 17 + round * 7) % 50;
        for round in 0..SIZE {
            let both = [round, (round + 32) % SIZE];
            // Member `holder` names the authors from `holder + round + 1` on,
            // so the first member names the later of the two first.
            let order = |holder: u64| (0..SIZE).map(move |i| (holder + round + 1 + i) % SIZE);
            let mut known = Vec::new();
            for holder in 0..SIZE {
                for author in order(holder) {
                    if holder == SIZE - 1 && !both.contains(&author) {
                        continue;
                    }
                    known.push(known_of(holder, author, seq_of(holder, author, round)));
                }
            }
            let expected: Vec<Entry> = order(0)
                .filter(|author| both.contains(author))
                .map(|author| {
                    let least = (0..SIZE)
                        .map(|holder| seq_of(holder, author, round))
                        .min()
                        .expect("a view of 64 has members");
                    stable(author, least)
                })
                .collect();
            assert_eq!(cut_of(64, &known), expected, "round {round}");
        }
    }

    /// A `known` that spells one member more than a view holds. The working
    /// list of members the cut keeps is bound to 64, the bound of a view, so
    /// the 65th distinct member is an append past it and the cut fails
    /// `capacity-exceeded`, as it does on every backend; 64 members are a cut.
    /// Red if the append past the bound is let through, or if the cut answers
    /// for 65 members as if one of them were not known.
    #[test]
    fn a_known_of_one_member_past_a_view_fails_the_cut() {
        let known: Vec<CausalKnownPayload> = (0..65).map(|holder| known_of(holder, 0, 1)).collect();
        assert_eq!(cut_of(64, &known[..64]), [stable(0, 1)]);
        let mut cut: BoundedList<Entry, VECTOR_BOUND, Heap> = BoundedList::new();
        assert_eq!(
            causal_cut(65, &known, &mut cut),
            Err(AlgorithmError::CapacityExceeded)
        );
    }

    /// A malformed vector. A member that names an author twice counts once,
    /// at the lower of its two numbers, and an author a member gives 0 is
    /// left out. Red if every entry that names an author counts as a member
    /// (p's two entries of the first author then stand in for q), or if the
    /// minimum becomes a maximum.
    #[test]
    fn a_member_that_names_an_author_twice_counts_once_at_its_lower_number() {
        let known = [
            known_of(0, 0, 3),
            known_of(0, 0, 1),
            known_of(1, 1, 2),
            known_of(0, 1, 4),
            known_of(0, 2, 5),
            known_of(1, 2, 0),
            known_of(1, 3, 6),
            known_of(0, 3, 9),
            known_of(1, 3, 2),
        ];
        assert_eq!(cut_of(2, &known), [stable(1, 2), stable(3, 2)]);
        assert_eq!(cut_of(3, &known), Vec::<Entry>::new());
    }

    /// The member `known`'s entry `k` belongs to.
    fn holder_of(k: &CausalKnownPayload) -> (u64, u64) {
        (k.holder_hi, k.holder_lo)
    }

    /// The author `known`'s entry `k` gives a number.
    fn author_of(k: &CausalKnownPayload) -> (u64, u64) {
        (k.hi, k.lo)
    }

    /// The cut as the body before docs/adr/0085 section 3.5 computed it,
    /// written here as it was: the members in the order they first appear,
    /// the authors of the first member's entries, and each of them judged once,
    /// at its first entry of `known`, by the distinct members that name it
    /// and the least number they give it.
    fn cut_by_the_earlier_body(members: u32, known: &[CausalKnownPayload]) -> Vec<Entry> {
        let mut holders: Vec<(u64, u64)> = Vec::new();
        let mut named: Vec<(u64, u64)> = Vec::new();
        for mark in known {
            if !holders.contains(&holder_of(mark)) {
                holders.push(holder_of(mark));
            }
            if holders.first() == Some(&holder_of(mark)) && !named.contains(&author_of(mark)) {
                named.push(author_of(mark));
            }
        }
        let mut out = Vec::new();
        if holders.len() < members as usize {
            return out;
        }
        let mut listed: Vec<(u64, u64)> = Vec::new();
        for first in known {
            let id = author_of(first);
            if !named.contains(&id) || listed.contains(&id) {
                continue;
            }
            listed.push(id);
            let mut low = first.seq;
            let mut naming: Vec<(u64, u64)> = Vec::new();
            for entry in known.iter().filter(|entry| author_of(entry) == id) {
                low = low.min(entry.seq);
                if !naming.contains(&holder_of(entry)) {
                    naming.push(holder_of(entry));
                }
            }
            if naming.len() == holders.len() && low > 0 {
                out.push(Entry {
                    hi: id.0,
                    lo: id.1,
                    seq: low,
                });
            }
        }
        out
    }

    /// A `known` of `holders` members and `authors` authors: each member
    /// names each author with the chance `full` in a hundred, and names it
    /// again with the chance `twice`, each time at a number below `top`, 0
    /// among them; row by row, or shuffled when `shuffled`.
    fn known_shaped(
        rng: &mut Rng,
        holders: u64,
        authors: u64,
        full: u64,
        twice: u64,
        top: u64,
        shuffled: bool,
    ) -> Vec<CausalKnownPayload> {
        let mut known = Vec::new();
        for holder in 0..holders {
            for author in 0..authors {
                if rng.chance(full) {
                    known.push(known_of(holder, author, rng.step() % top));
                }
                if rng.chance(twice) {
                    known.push(known_of(holder, author, rng.step() % top));
                }
            }
        }
        if shuffled {
            for i in (1..known.len()).rev() {
                let j = rng.below(i + 1);
                known.swap(i, j);
            }
        }
        known
    }

    /// The cut against the body before it (docs/adr/0085, section 3.5) on
    /// small random shapes: up to five members and six authors, vectors full,
    /// partial or scattered at random, an author named twice or at 0, the
    /// entries row by row or shuffled, and every test against `members` from
    /// 0 to 6. Red if the order of the cut, its minimum, the count of the
    /// distinct members that name an author or the test against `members`
    /// moves from the earlier body's.
    #[test]
    fn the_cut_is_the_earlier_bodys_on_small_random_shapes() {
        let mut rng = Rng(0x5EED_CC07_0001);
        let mut held = 0;
        for round in 0..6000 {
            let holders = 1 + rng.below(5) as u64;
            let authors = 1 + rng.below(6) as u64;
            let known: Vec<CausalKnownPayload> = match round % 3 {
                0 => {
                    let count = rng.below(14);
                    (0..count)
                        .map(|_| {
                            let holder = rng.below(holders as usize) as u64;
                            let author = rng.below(authors as usize) as u64;
                            known_of(holder, author, rng.step() % 5)
                        })
                        .collect()
                }
                1 => {
                    let shuffled = rng.chance(70);
                    known_shaped(&mut rng, holders, authors, 85, 10, 6, shuffled)
                }
                _ => {
                    let shuffled = rng.chance(70);
                    known_shaped(&mut rng, holders, authors, 60, 10, 6, shuffled)
                }
            };
            let members = rng.below(7) as u32;
            let earlier = cut_by_the_earlier_body(members, &known);
            held += usize::from(!earlier.is_empty());
            assert_eq!(
                cut_of(members, &known),
                earlier,
                "round {round}, members {members}, known {known:?}"
            );
        }
        assert!(
            held > 600,
            "a cut is held often enough to be judged: {held}"
        );
    }

    /// The cut against the body before it (docs/adr/0085, section 3.5) on
    /// views of 32 to 64 members, each naming each of 32 to 64 authors with
    /// the chance 97 in a hundred, shuffled, so `known` holds up to 4096
    /// entries and the cut a few authors, written in the order of their first
    /// entries, which the shuffle sets off from the order the first member
    /// names them in. Red as the small shapes are, and if a member past the
    /// first 32 is given no bit of its own.
    #[test]
    fn the_cut_is_the_earlier_bodys_on_full_views_shuffled() {
        let mut rng = Rng(0x5EED_CC07_0002);
        let mut held = 0;
        for round in 0..12 {
            let holders = 32 + rng.below(33) as u64;
            let authors = 32 + rng.below(33) as u64;
            let known = known_shaped(&mut rng, holders, authors, 97, 0, 50, true);
            let members = (holders + rng.below(3) as u64 - 1) as u32;
            let earlier = cut_by_the_earlier_body(members, &known);
            held += usize::from(!earlier.is_empty());
            assert_eq!(
                cut_of(members, &known),
                earlier,
                "round {round}, {holders} members of {authors} authors, test against {members}"
            );
        }
        assert!(held > 3, "a cut is held often enough to be judged: {held}");
    }

    /// The mark. Red if a received vector is not recorded as its member's
    /// latest: members that never wrote then never move the cut, and the
    /// log keeps the change.
    #[test]
    fn members_that_never_wrote_move_the_cut_by_their_vectors_alone() {
        let mut p = layer(VIEW, 1, 16);
        let mut q = layer(VIEW, 2, 16);
        let mut r = layer(VIEW, 3, 16);
        let c1 = make(&mut p, 1);
        give(&mut q, &c1);
        give(&mut r, &c1);
        assert_eq!(p.log_len(), 1);
        exchange(&q, &mut p);
        exchange(&r, &mut p);
        assert_eq!(p.log_len(), 0);
    }

    /// Retention. Red if the log is pruned at the copy's own delivered
    /// vector instead of the cut: the change a member still lacks is then
    /// gone, and its repair is not answered.
    #[test]
    fn the_log_drops_a_change_at_the_cut_and_answers_a_repair_before_it() {
        let mut p = layer(VIEW, 1, 16);
        let mut q = layer(VIEW, 2, 16);
        let mut r = layer(VIEW, 3, 16);
        let c1 = make(&mut p, 1);
        let c2 = make(&mut p, 2);
        give(&mut q, &c1);
        give(&mut q, &c2);
        give(&mut r, &c1);
        exchange(&q, &mut p);
        let answer = exchange(&r, &mut p);
        assert_eq!(p.log_len(), 1, "c1 is stable, c2 is not");
        assert_eq!(answer.len(), 1);
        assert_eq!(give(&mut r, &answer[0]), [2]);
    }

    /// The verdict. Red if the number is taken before the refusal: the next
    /// accepted change then leaves a gap, and the peer holds it.
    #[test]
    fn an_offer_past_the_room_is_refused_and_takes_no_number() {
        let mut p = layer(PAIR, 1, 1);
        let mut q = layer(PAIR, 2, 16);
        let c1 = make(&mut p, 1);
        let refused = p.offer(|tag| Ok::<Msg, ()>((tag.clone(), 99))).unwrap();
        assert_eq!(refused, Verdict::Refused(Refusal::NoRoomForHistory));
        assert_eq!(p.own_seq(), 1);
        assert_eq!(give(&mut q, &c1), [1]);
        exchange(&q, &mut p);
        assert_eq!(p.log_len(), 0, "stability frees room");
        let c2 = make(&mut p, 2);
        assert_eq!(c2.0.vector[0], replica(1).entry(2));
        assert_eq!(give(&mut q, &c2), [2]);
    }

    /// Write-ahead. Red if the layer releases a change when it tags it: a
    /// repair asked before the journal commit is then answered with it.
    #[test]
    fn an_accepted_change_leaves_only_once_its_journal_record_is_committed() {
        let mut p = layer(VIEW, 1, 16);
        let q = layer(VIEW, 2, 16);
        let verdict = p.offer(|tag| Ok::<Msg, ()>((tag.clone(), 1))).unwrap();
        let Verdict::Accepted(dot) = verdict else {
            panic!("expected the change accepted, got {verdict:?}");
        };
        assert_eq!(dot.seq, 1);
        assert!(exchange(&q, &mut p).is_empty());
        let sent = p.committed(dot);
        assert_eq!(sent.len(), 1);
        assert!(p.committed(dot).is_empty(), "a change is released once");
        assert_eq!(exchange(&q, &mut p).len(), 1);
    }

    /// Incarnation. Red if a copy without its journal reuses its previous
    /// identity, or continues from a number any peer reports: its next
    /// change then carries the dot of the change an offline member holds.
    #[test]
    fn a_copy_without_its_journal_begins_a_new_incarnation() {
        let mut p = layer(VIEW, 1, 16);
        let mut q = layer(VIEW, 2, 16);
        let c1 = make(&mut p, 1);
        let c2 = make(&mut p, 2);
        give(&mut q, &c1);
        // c2 reached only the tablet, which is offline now. The phone is
        // restored from a save taken after c1: it cannot know its highest.
        // A copy whose journal is its own continues from it.
        let record = JournalRecord {
            replica: replica(1),
            delivered: alloc::vec![replica(1).entry(2)],
        };
        assert_eq!(
            Start::from_journal(Some(record.clone()), replica(9)),
            Start::Journal(record.clone())
        );
        let mut resumed = CausalLayer::new(VIEW, Start::Journal(record), 16);
        assert_eq!(make(&mut resumed, 4).0.vector[0], replica(1).entry(3));
        let mut restored = CausalLayer::new(VIEW, Start::from_journal(None, replica(9)), 16);
        assert_eq!(restored.replica(), replica(9));
        let next = make(&mut restored, 3);
        let dots: BTreeSet<(Replica, u64)> = [&c1, &c2, &next]
            .iter()
            .map(|m| (Replica::of(&m.0.vector[0]), m.0.vector[0].seq))
            .collect();
        assert_eq!(dots.len(), 3, "no dot names two contents");
        assert_eq!(next.0.vector[0], replica(9).entry(1));
        // Until view changes land, the laptop, which knows the phone's
        // first incarnation and the tablet, does not deliver the second.
        let r = layer(VIEW, 3, 16);
        exchange(&r, &mut q);
        assert_eq!(
            q.receive(&next.0, next.clone()),
            Err(Rejected::NotInView {
                replica: replica(9)
            })
        );
    }

    /// The view. Red if the epoch check is removed: a change of another
    /// epoch is then delivered.
    #[test]
    fn a_change_of_another_epoch_is_rejected_and_not_delivered() {
        let mut p = layer(VIEW, 1, 16);
        let mut q = layer(VIEW, 2, 16);
        let (mut tag, name) = make(&mut p, 1);
        tag.epoch = 1;
        assert_eq!(
            q.receive(&tag, (tag.clone(), name)),
            Err(Rejected::OtherEpoch { epoch: 1 })
        );
        assert_eq!(
            q.receive_summary(
                &Tag {
                    epoch: 1,
                    vector: alloc::vec![replica(1).entry(0)],
                },
                Some(replica(2))
            ),
            Err(Rejected::OtherEpoch { epoch: 1 })
        );
        assert_eq!(column(&q, replica(1)), 0);
    }

    fn plain_envelope() -> Envelope<'static> {
        use crate::generated::pattern_kind::PatternKind;
        use crate::generated::payload_codec::PayloadCodec;
        use sce_forge_runtime::codec::Bounded;
        Envelope {
            id: (&[7u8; 16]).into(),
            source: Bounded::try_from("list").expect("a source within its bound"),
            event_type: Bounded::try_from("").expect("an empty type"),
            pattern: PatternKind::CausalVector,
            datacontenttype: PayloadCodec::None,
            ..Envelope::new()
        }
    }

    /// The wire. A tag is written as keys 19 and 20, the highest keys of an
    /// envelope with no instance, so it ends the map: the epoch, then an array
    /// of one map per entry, its keys as text in RFC 8949 order (`hi`, `lo`,
    /// `seq`). Red if a core numbers either key otherwise, or writes an
    /// entry's fields in another order.
    #[test]
    fn a_tag_is_written_as_keys_19_and_20_and_read_back() {
        let tag = Tag {
            epoch: 0,
            vector: alloc::vec![Entry {
                hi: 1,
                lo: 2,
                seq: 3
            }],
        };
        let envelope = stamp(plain_envelope(), &tag).expect("a vector within its bound");
        let bytes = envelope.encode_to_vec();
        let tail: [u8; 18] = [
            0x13, 0x00, // key 19, epoch 0
            0x14, 0x81, // key 20, an array of one
            0xA3, // a map of three
            0x62, b'h', b'i', 0x01, // "hi": 1
            0x62, b'l', b'o', 0x02, // "lo": 2
            0x63, b's', b'e', b'q', 0x03, // "seq": 3
        ];
        assert!(bytes.ends_with(&tail), "{bytes:02x?}");
        let decoded =
            Envelope::decode(&mut sce_forge_runtime::codec::SceCursor::new(&bytes)).unwrap();
        assert_eq!(envelope_tag(&decoded), Ok(Some(tag)));
        assert_eq!(envelope_tag(&plain_envelope()), Ok(None));
        let half = Envelope {
            causal_epoch: Some(0),
            ..plain_envelope()
        };
        assert_eq!(envelope_tag(&half), Err(Rejected::Malformed));
    }

    /// The wire of the partner. A `causalVector`'s repair partner is written
    /// as key 22, a byte string of the replica's 16 bytes, after the tag and
    /// so last in the map of an envelope with no instance, and read back as
    /// the replica it names. Red if a core numbers the key otherwise, or
    /// writes the identity in another form.
    #[test]
    fn a_partner_is_written_as_key_22_and_read_back() {
        let partner = Replica([0xAB; 16]);
        let id = partner.0;
        let tag = Tag {
            epoch: 0,
            vector: alloc::vec![replica(1).entry(0)],
        };
        let envelope = Envelope {
            causal_partner: Some((&id).into()),
            ..stamp(plain_envelope(), &tag).expect("a vector within its bound")
        };
        let bytes = envelope.encode_to_vec();
        let mut tail = [0xABu8; 18];
        tail[0] = 0x16; // key 22
        tail[1] = 0x50; // a byte string of 16
        assert!(bytes.ends_with(&tail), "{bytes:02x?}");
        let decoded =
            Envelope::decode(&mut sce_forge_runtime::codec::SceCursor::new(&bytes)).unwrap();
        assert_eq!(envelope_partner(&decoded), Some(partner));
        assert_eq!(envelope_tag(&decoded), Ok(Some(tag)));
        assert_eq!(envelope_partner(&plain_envelope()), None);
    }

    /// A small deterministic generator for the world below.
    struct Rng(u64);

    impl Rng {
        fn step(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, n: usize) -> usize {
            (self.step() % n as u64) as usize
        }

        fn chance(&mut self, percent: u64) -> bool {
            self.step() % 100 < percent
        }
    }

    enum Packet {
        Change(Msg),
        Vector {
            from: usize,
            tag: Tag,
            partner: Option<Replica>,
        },
    }

    /// The world. Three copies on links that lose, duplicate and reorder
    /// deliver every change exactly once, in an order that is a linear
    /// extension of the contexts, with no gap skipped, and their logs drop
    /// to the cut once the links are quiet. Red if the hold branch delivers
    /// (the order check fails), or if repair is removed (a lost change then
    /// never arrives).
    #[test]
    fn three_copies_on_lossy_reordering_links_deliver_every_change_once_in_causal_order() {
        const CHANGES_EACH: u32 = 20;
        for seed in [0x5EED_0001_u64, 0x5EED_0002, 0x5EED_0003] {
            let mut rng = Rng(seed);
            let mut copies: Vec<CausalLayer<Msg>> =
                (0..3u8).map(|n| layer(VIEW, n + 1, 1000)).collect();
            let mut delivered: Vec<Vec<Msg>> = alloc::vec![Vec::new(); 3];
            let mut made = [0u32; 3];
            let mut wire: Vec<(usize, Packet)> = Vec::new();

            let send = |wire: &mut Vec<(usize, Packet)>,
                        rng: &mut Rng,
                        to: usize,
                        packet: Packet,
                        lossy: bool| {
                if lossy && rng.chance(30) {
                    return;
                }
                if let Packet::Change(message) = &packet {
                    if lossy && rng.chance(10) {
                        wire.push((to, Packet::Change(message.clone())));
                    }
                }
                wire.push((to, packet));
            };

            let deliver_one = |copies: &mut Vec<CausalLayer<Msg>>,
                               delivered: &mut Vec<Vec<Msg>>,
                               wire: &mut Vec<(usize, Packet)>,
                               rng: &mut Rng,
                               lossy: bool| {
                let (to, packet) = wire.remove(rng.below(wire.len()));
                match packet {
                    Packet::Change(message) => {
                        let out = copies[to]
                            .receive(&message.0, message.clone())
                            .expect("a change of the view");
                        delivered[to].extend(out);
                    }
                    Packet::Vector { from, tag, partner } => {
                        let answer = copies[to].receive_summary(&tag, partner).expect("a vector");
                        for message in answer {
                            send(wire, rng, from, Packet::Change(message), lossy);
                        }
                    }
                }
            };

            // The busy part: changes made, delivered out of order, lost and
            // repeated, with vectors exchanged now and then.
            while made.iter().any(|&m| m < CHANGES_EACH) || !wire.is_empty() {
                match rng.below(10) {
                    0..=2 => {
                        let at = rng.below(3);
                        if made[at] < CHANGES_EACH {
                            made[at] += 1;
                            let name = (at as u32) * 1000 + made[at];
                            let message = make(&mut copies[at], name);
                            delivered[at].push(message.clone());
                            for to in (0..3).filter(|&to| to != at) {
                                send(
                                    &mut wire,
                                    &mut rng,
                                    to,
                                    Packet::Change(message.clone()),
                                    true,
                                );
                            }
                        }
                    }
                    3 => {
                        let from = rng.below(3);
                        let tag = copies[from].summary();
                        let partner = copies[from].next_partner();
                        for to in (0..3).filter(|&to| to != from) {
                            let packet = Packet::Vector {
                                from,
                                tag: tag.clone(),
                                partner,
                            };
                            send(&mut wire, &mut rng, to, packet, true);
                        }
                    }
                    _ => {
                        if !wire.is_empty() {
                            deliver_one(&mut copies, &mut delivered, &mut wire, &mut rng, true);
                        }
                    }
                }
            }

            // The quiet part: links that lose nothing, a vector from each
            // copy per round, until every copy holds every change.
            for _ in 0..20 {
                let vectors: Vec<(Tag, Option<Replica>)> = copies
                    .iter_mut()
                    .map(|copy| (copy.summary(), copy.next_partner()))
                    .collect();
                for (from, (tag, partner)) in vectors.into_iter().enumerate() {
                    for to in (0..3).filter(|&to| to != from) {
                        let packet = Packet::Vector {
                            from,
                            tag: tag.clone(),
                            partner,
                        };
                        send(&mut wire, &mut rng, to, packet, false);
                    }
                }
                while !wire.is_empty() {
                    deliver_one(&mut copies, &mut delivered, &mut wire, &mut rng, false);
                }
            }

            for (at, order) in delivered.iter().enumerate() {
                assert_eq!(
                    order.len(),
                    3 * CHANGES_EACH as usize,
                    "seed {seed:#x}: copy {at} delivers every change"
                );
                let mut columns: BTreeMap<Replica, u64> = BTreeMap::new();
                for (tag, name) in order {
                    let dot = tag.vector[0];
                    let author = Replica::of(&dot);
                    let before = columns.get(&author).copied().unwrap_or(0);
                    assert_eq!(
                        dot.seq,
                        before + 1,
                        "seed {seed:#x}: copy {at} delivers {name} once and skips no gap"
                    );
                    for needed in &tag.vector[1..] {
                        let have = columns.get(&Replica::of(needed)).copied().unwrap_or(0);
                        assert!(
                            needed.seq <= have,
                            "seed {seed:#x}: copy {at} delivers {name} before its context"
                        );
                    }
                    columns.insert(author, dot.seq);
                }
                assert_eq!(copies[at].held_len(), 0, "seed {seed:#x}: nothing held");
                assert_eq!(
                    copies[at].log_len(),
                    0,
                    "seed {seed:#x}: the log is at the cut"
                );
            }
        }
    }
}
