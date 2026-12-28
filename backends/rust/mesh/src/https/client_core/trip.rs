// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The person behind an instance, at the client (docs/adr/0117, the amendment of 2026-12-27;
//! docs/formal/BrowserPerson.tla): the join that announces a proof, the proof, what the server
//! answers it, the end of a person's incarnation, and the leave.
//!
//! The core knows no identity provider. To it a proof is bytes for an offer: it joins, tells its
//! host the challenge of the offer ([`PersonEvent::Offered`]), and is given the bytes the host had
//! made for it ([`super::Input::Prove`]). An exchange that names an offer is made only with its
//! proof, and carries nothing else.
//!
//! The join and the proof are exchanges of the lane that carries, since the other may be holding a
//! poll under the incarnation that stands: whoever stands goes on until the next is confirmed. The
//! confirmation ends the incarnation before it at the server, so what waits is carried first, for
//! as long as [`CARRIED_FIRST`] and no longer than it takes to know that the server does not take
//! it.
//!
//! Nothing of one person's reaches the next: with a person's incarnation, or the one a confirmation
//! ends, go its envelopes, where it stood in the server's mailbox and what it held of the values it
//! subscribed to, and an answer to an exchange made under it that comes later is taken nothing of.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::mem;
use core::time::Duration;

use super::{
    class_of, messages, told_back, verify_response, Asked, ClientCore, Effect, HttpsResponse, Keep,
    Keeping, Kept, Lane, LinkEvent, Mailbox, Phase, Sent, StatusClass, Task, Then, Transmission,
    Wait, ETAG_HEADER, FRESH_HEADER,
};
use crate::https::incarnation_of;
use crate::https::principal::{Challenge, Offering, PersonProof};
use crate::https::signature::KEY_SCHEME;
use crate::https::{INVALID_PROOF, NOT_FRESH, PROOF_REQUIRED};
use crate::link::{EndedBy, PersonEvent};

/// How long, at most, what the instance has waiting is carried before a proof is sent, under the
/// incarnation the proof's confirmation ends (point 8 of the amendment): a code of an identity
/// provider is good for as little as a minute.
pub(super) const CARRIED_FIRST: Duration = Duration::from_secs(5);

/// Why a subscription ended that was made for someone who acts here no more.
pub(super) const SUBSCRIBER_LEFT: &str = "whoever it was made for acts here no more";

/// What a client whose instances act for people holds them to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::https) struct PersonSettings {
    /// Whether an instance may act for nobody. Where it may not, the client joins only for a person.
    pub(in crate::https) proof: PersonProof,
    /// The thumbprint of the key the client signs with, which the challenge of an offer is made of.
    pub(in crate::https) key: String,
}

/// Where the client is on the way to its next person. An offer that waits for the person to come
/// back is the host's to keep, and none of the core's.
pub(super) enum Trip {
    /// A join that says a proof follows is to be made, or was: `nonce` is its nonce, the host's or
    /// the first one drawn, `fresh` whether it asks for a new authentication, and `begun` whether an
    /// exchange was begun for it.
    Joining {
        nonce: Option<String>,
        fresh: bool,
        begun: bool,
    },
    /// The proof of an offer is to be sent until the server says what became of it.
    Proving(Proving),
}

/// A proof the client holds for the offer of `incarnation`.
pub(super) struct Proving {
    incarnation: u64,
    proof: Vec<u8>,
    first: First,
    /// The host was told that the server could not judge it.
    away: bool,
    /// The server refused the credential of an exchange that carried it, and it goes again once.
    credential_refused: bool,
}

/// What the lane that carries does next while the client holds a proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum First {
    /// Carry what waits, until the moment given, which the first exchange of it sets.
    Carry { until: Option<Duration> },
    /// Send the proof.
    Proof,
}

/// The error a `401` names for the scheme of the `key` authenticator (SCE_MESH.md section 22.4).
fn error_of(response: &HttpsResponse) -> Option<&str> {
    let (scheme, parameters) = response
        .header("WWW-Authenticate")?
        .trim()
        .split_once(' ')?;
    if !scheme.eq_ignore_ascii_case(KEY_SCHEME) {
        return None;
    }
    let (_, named) = parameters.split_once("error=\"")?;
    named.split_once('"').map(|(error, _)| error)
}

impl ClientCore {
    /// The host asks for an offer a proof of a person is made for (point 1 of the amendment). While
    /// a proof waits for its answer that answer comes first, and a join asked again as it is under
    /// way is that join.
    pub(super) fn sign_in(
        &mut self,
        nonce: Option<String>,
        fresh: bool,
        effects: &mut Vec<Effect>,
    ) {
        if self.stopped || self.settings.person.is_none() || self.membership.is_none() {
            return;
        }
        match &self.trip {
            Some(Trip::Proving(_)) => return,
            Some(Trip::Joining {
                nonce: held,
                fresh: asked,
                ..
            }) if *asked == fresh && (nonce.is_none() || nonce == *held) => return,
            Some(Trip::Joining { .. }) | None => {}
        }
        self.trip = Some(Trip::Joining {
            nonce,
            fresh,
            begun: false,
        });
        self.hurry(Lane::Send, effects);
    }

    /// The host gives the proof made for the offer of `incarnation`, at `moment`. What waits under
    /// the incarnation that stands is carried first, an exchange of it already under way among it.
    pub(super) fn prove(
        &mut self,
        incarnation: u64,
        proof: Vec<u8>,
        moment: Duration,
        effects: &mut Vec<Effect>,
    ) {
        if self.stopped || self.settings.person.is_none() || self.membership.is_none() {
            return;
        }
        if let Some(Trip::Proving(proving)) = &self.trip {
            if proving.incarnation == incarnation && proving.proof == proof {
                return;
            }
        }
        self.trip = Some(Trip::Proving(Proving {
            incarnation,
            proof,
            first: First::Carry {
                until: Some(moment.saturating_add(CARRIED_FIRST)),
            },
            away: false,
            credential_refused: false,
        }));
        if matches!(&self.send.phase, Phase::InFlight(exchange) if matches!(exchange.sent.asked, Asked::Under(_)))
        {
            effects.push(Effect::Ask(Lane::Send, Task::Within(CARRIED_FIRST)));
        } else {
            self.hurry(Lane::Send, effects);
        }
    }

    /// The person's time is over by the host's clock (point 7 of the amendment). Nothing is let go
    /// of, since the word is the server's: the client is where one that starts is, and its next
    /// `200` under the incarnation is told as the first.
    pub(super) fn lapse(&mut self) {
        if let Some(membership) = self.membership.as_mut() {
            if membership.person {
                membership.answered = false;
            }
        }
    }

    /// The instance leaves (point 9 of the amendment): whatever it holds is let go of here, and then
    /// each of `incarnations` is given up at the server, by one exchange each that nothing waits for.
    /// It joins no more unless its host asks.
    pub(super) fn leave_server(&mut self, incarnations: &[u64], effects: &mut Vec<Effect>) {
        if self.stopped {
            return;
        }
        let Some(membership) = self.membership.as_mut() else {
            return;
        };
        let stood = membership.incarnation.is_some();
        let person = membership.person;
        membership.joins = false;
        self.trip = None;
        if stood {
            let unknown = self.let_go(Vec::new());
            effects.push(Effect::Tell(LinkEvent::Fenced(
                self.settings.server.clone(),
                told_back(unknown),
            )));
            if person {
                let by = EndedBy::Leave;
                self.tell_of_person(PersonEvent::Ended { by }, effects);
            }
        } else {
            let left: Vec<Transmission> = self.outbox.drain(..).collect();
            self.hand_back(left, effects);
        }
        self.part(effects);
        self.leaving
            .extend(incarnations.iter().map(|incarnation| (*incarnation, false)));
        for lane in [Lane::Poll, Lane::Send] {
            if matches!(&self.lane(lane).phase, Phase::InFlight(exchange) if !matches!(exchange.sent.asked, Asked::Leave { .. }))
            {
                effects.push(Effect::Ask(lane, Task::Within(Duration::ZERO)));
            }
        }
        self.hurry(Lane::Send, effects);
    }

    /// The client stops, and holds its membership itself, so nobody goes on under the incarnation of
    /// the person it acted for: their time is over here, as a leave ends it, though the server is not
    /// told and their lease runs on. What waits is theirs, and is not handed back to be sent again by
    /// whoever comes next. Where the shell's store keeps the membership, the next client goes on for
    /// them, and nothing ends.
    pub(super) fn end_with_client(&mut self, effects: &mut Vec<Effect>) {
        let ends = self
            .membership
            .as_ref()
            .is_some_and(|membership| membership.person && !membership.kept);
        if !ends {
            return;
        }
        let unknown = self.let_go(Vec::new());
        effects.push(Effect::Tell(LinkEvent::Fenced(
            self.settings.server.clone(),
            told_back(unknown),
        )));
        let by = EndedBy::Leave;
        self.tell_of_person(PersonEvent::Ended { by }, effects);
        self.part(effects);
    }

    /// Whether the client's instances may act for a person: what the browser shell asks before it
    /// steps the core.
    #[cfg_attr(
        not(feature = "browser"),
        allow(dead_code, reason = "only the browser shell asks it")
    )]
    pub(in crate::https) fn has_people(&self) -> bool {
        self.settings.person.is_some() && self.membership.is_some()
    }

    /// The incarnations a leave gives up: the one that stands, and that of a proof the server may
    /// have confirmed meanwhile.
    pub(in crate::https) fn incarnations(&self) -> Vec<u64> {
        let stands = self
            .membership
            .as_ref()
            .and_then(|membership| membership.incarnation);
        let proving = match &self.trip {
            Some(Trip::Proving(proving)) => Some(proving.incarnation),
            Some(Trip::Joining { .. }) | None => None,
        };
        stands.into_iter().chain(proving).collect()
    }

    /// Whether the poll lane, whose instance holds no incarnation, joins for nobody: not where a
    /// proof is required or a person's time ended here, nor while a join or a proof of a person is
    /// under way, whose offer another join would take the place of at the server.
    pub(super) fn joins_for_nobody(&self) -> bool {
        let joins = self
            .membership
            .as_ref()
            .is_some_and(|membership| membership.joins);
        let under_way = match &self.trip {
            Some(Trip::Joining { begun, .. }) => *begun,
            Some(Trip::Proving(_)) => true,
            None => false,
        };
        joins && !under_way
    }

    /// Whether the client can do nothing before its host brings it a person.
    pub(super) fn needs_a_person(&self) -> bool {
        let out = self
            .membership
            .as_ref()
            .is_some_and(|membership| membership.incarnation.is_none() && !membership.joins);
        out && self.trip.is_none()
    }

    /// What the lane that carries does for a leave or for the next person before it carries what
    /// waits, if anything.
    pub(super) fn next_of_person(&mut self) -> Option<Asked> {
        if let Some((incarnation, again)) = self.leaving.pop_front() {
            return Some(Asked::Leave { incarnation, again });
        }
        let membership = self.membership.as_ref()?;
        // A join for nobody that is not settled yet would take the place of the offer.
        let settled = match membership.incarnation {
            Some(_) => membership.answered || membership.person,
            None => !membership.joins,
        };
        // What its server left out holds up no proof: it may be so for as long as another process
        // serves a session.
        let waits = membership.incarnation.is_some() && self.may_carry();
        match self.trip.as_mut()? {
            Trip::Joining { fresh, begun, .. } => settled.then(|| {
                *begun = true;
                Asked::Announced { fresh: *fresh }
            }),
            Trip::Proving(proving) => match proving.first {
                First::Carry { .. } if waits => None,
                First::Carry { .. } | First::Proof => Some(Asked::Proof(proving.incarnation)),
            },
        }
    }

    /// The bytes of the proof the client holds.
    pub(super) fn proof(&self) -> Vec<u8> {
        match &self.trip {
            Some(Trip::Proving(proving)) => proving.proof.clone(),
            Some(Trip::Joining { .. }) | None => Vec::new(),
        }
    }

    /// The nonce of the join that announces a proof: the one it has, or `drawn` from now on.
    pub(super) fn nonce_announced(&mut self, drawn: String) -> String {
        match self.trip.as_mut() {
            Some(Trip::Joining { nonce, .. }) => nonce.get_or_insert(drawn).clone(),
            Some(Trip::Proving(_)) | None => drawn,
        }
    }

    /// How long an exchange begun at `moment` that carries what waits before a proof may take:
    /// `Some(None)` where its time is over, and `None` where no proof waits for it.
    pub(super) fn before_the_proof(&mut self, moment: Duration) -> Option<Option<Duration>> {
        let Some(Trip::Proving(proving)) = self.trip.as_mut() else {
            return None;
        };
        let First::Carry { until } = &mut proving.first else {
            return None;
        };
        let until = *until.get_or_insert(moment.saturating_add(CARRIED_FIRST));
        let left = until.saturating_sub(moment);
        if left.is_zero() {
            proving.first = First::Proof;
            return Some(None);
        }
        Some(Some(left))
    }

    /// What the lane does after `then`, where the client holds a proof: an exchange that carried what
    /// waited and is to be repeated later is not waited for, and the proof is sent; and before the
    /// proof is sent again, what waits by then is carried.
    pub(super) fn hurried(&mut self, lane: Lane, asked: Asked, then: Then) -> Then {
        let (Lane::Send, Then::Wait(_), Some(Trip::Proving(proving))) =
            (lane, &then, self.trip.as_mut())
        else {
            return then;
        };
        match (asked, proving.first) {
            (Asked::Under(_), First::Carry { .. }) => {
                proving.first = First::Proof;
                Then::Continue
            }
            (Asked::Proof(_), _) => {
                proving.first = First::Carry { until: None };
                then
            }
            (_, _) => then,
        }
    }

    /// Whether what `sent` asked is over: it was made under an incarnation that ended with its
    /// person, or for a trip that is not the client's any more. Its answer is taken nothing of.
    pub(super) fn superseded(&self, sent: &Sent) -> bool {
        match sent.asked {
            Asked::Under(under) => self.membership.as_ref().is_some_and(|membership| {
                membership.parted && membership.incarnation != Some(under)
            }),
            Asked::Announced { .. } => match &self.trip {
                Some(Trip::Joining { nonce, .. }) => sent.nonce.is_some() && sent.nonce != *nonce,
                Some(Trip::Proving(_)) | None => true,
            },
            Asked::Proof(incarnation) => match &self.trip {
                Some(Trip::Proving(proving)) => proving.incarnation != incarnation,
                Some(Trip::Joining { .. }) | None => true,
            },
            Asked::Nothing | Asked::Join | Asked::Leave { .. } => false,
        }
    }

    /// The server refused a join that announced no proof, since every instance acts for a person
    /// there (SCE_MESH.md section 22.4): the client joins for nobody no more, and its host is told
    /// that it needs a person. Whether `response` said so to a client that knows of people.
    pub(super) fn is_told_a_proof_is_required(&self, response: &HttpsResponse) -> bool {
        self.settings.person.is_some() && error_of(response) == Some(PROOF_REQUIRED)
    }

    pub(super) fn take_proof_required(&mut self, lane: Lane, effects: &mut Vec<Effect>) -> Then {
        if let Some(membership) = self.membership.as_mut() {
            membership.joins = false;
        }
        self.lane(lane).failures = 0;
        if self.needs_a_person() {
            self.tell_of_person(PersonEvent::Needed, effects);
        }
        self.wake_other(lane, effects);
        Then::Continue
    }

    /// The server offered an incarnation to the join that announced a proof: the host is told the
    /// challenge the proof is made for, and brings it when it has it.
    pub(super) fn take_announced(
        &mut self,
        lane: Lane,
        sent: &Sent,
        response: &HttpsResponse,
        effects: &mut Vec<Effect>,
    ) -> Then {
        if let Some(why) = self.unverified(sent, response, verify_response) {
            return self.distrust(lane, Vec::new(), why, effects);
        }
        let Some(incarnation) = response.header(ETAG_HEADER).and_then(incarnation_of) else {
            return Then::Wait(self.back_off(lane));
        };
        self.lane(lane).failures = 0;
        self.unauthenticated = false;
        self.trip = None;
        let key = self
            .settings
            .person
            .as_ref()
            .map_or("", |person| person.key.as_str());
        let challenge = Challenge::of(&Offering {
            server: &self.settings.server,
            machine: &self.settings.own,
            instance: self.settings.own_instance.as_deref().unwrap_or_default(),
            key,
            incarnation,
        });
        let offered = PersonEvent::Offered {
            nonce: sent.nonce.clone().unwrap_or_default(),
            incarnation,
            challenge: challenge.text(),
        };
        self.tell_of_person(offered, effects);
        self.wake_other(lane, effects);
        Then::Continue
    }

    /// The server answered the exchange that carried the proof of `incarnation` (point 6 of the
    /// amendment): it holds the person, it refused the proof, it could not judge it, or the offer is
    /// over. Any other final answer refuses it too, since the same bytes sent again are answered the
    /// same.
    pub(super) fn take_proof_answer(
        &mut self,
        lane: Lane,
        incarnation: u64,
        sent: &Sent,
        response: &HttpsResponse,
        effects: &mut Vec<Effect>,
    ) -> Then {
        match class_of(response.status) {
            StatusClass::Taken => self.take_proved(lane, incarnation, sent, response, effects),
            StatusClass::Credential => {
                if self.settings.signs && response.header(FRESH_HEADER).is_some() {
                    return self.take_refusal(lane, Vec::new(), sent, response, effects);
                }
                match error_of(response) {
                    Some(INVALID_PROOF) => {
                        self.end_trip(lane, PersonEvent::ProofRefused { incarnation }, effects)
                    }
                    Some(NOT_FRESH) => {
                        self.end_trip(lane, PersonEvent::NotFresh { incarnation }, effects)
                    }
                    // The credential of the exchange, and not the proof, was refused.
                    Some(_) | None => match self.trip.as_mut() {
                        Some(Trip::Proving(proving)) if !proving.credential_refused => {
                            proving.credential_refused = true;
                            Then::Wait(self.back_off(lane))
                        }
                        Some(Trip::Proving(_) | Trip::Joining { .. }) | None => {
                            self.end_trip(lane, PersonEvent::ProofRefused { incarnation }, effects)
                        }
                    },
                }
            }
            StatusClass::Shed => {
                if let Some(Trip::Proving(proving)) = self.trip.as_mut() {
                    if !mem::replace(&mut proving.away, true) {
                        self.tell_of_person(PersonEvent::ProviderAway, effects);
                    }
                }
                self.take_shed(lane, Vec::new(), response)
            }
            StatusClass::Fence => {
                if let Some(why) = self.unverified(sent, response, verify_response) {
                    return self.distrust(lane, Vec::new(), why, effects);
                }
                self.end_trip(lane, PersonEvent::OfferEnded { incarnation }, effects)
            }
            StatusClass::Retry => Then::Wait(self.back_off(lane)),
            StatusClass::Smaller | StatusClass::Final => {
                self.end_trip(lane, PersonEvent::ProofRefused { incarnation }, effects)
            }
        }
    }

    /// The server holds the person of `incarnation`. Where the shell's store keeps the membership
    /// the client goes on under it only once the store took it, and under what the store then holds.
    /// What the answer brought from the mailbox is left there, for a poll under the incarnation.
    fn take_proved(
        &mut self,
        lane: Lane,
        incarnation: u64,
        sent: &Sent,
        response: &HttpsResponse,
        effects: &mut Vec<Effect>,
    ) -> Then {
        if let Some(why) = self.unverified(sent, response, verify_response) {
            return self.distrust(lane, Vec::new(), why, effects);
        }
        self.lane(lane).failures = 0;
        self.unauthenticated = false;
        if self.settings.signs {
            self.take_fresh(response);
        }
        let kept = self
            .membership
            .as_ref()
            .is_some_and(|membership| membership.kept);
        if kept {
            effects.push(Effect::Ask(lane, Task::Keep(Keep::Confirmed(incarnation))));
            return Then::Keep(Keeping::Confirmed(incarnation));
        }
        let confirmed = Kept {
            incarnation: Some(incarnation),
            nonce: None,
            person: true,
        };
        self.hold_kept(confirmed, effects);
        self.take_confirmed(lane, incarnation, effects);
        Then::Continue
    }

    /// Whether the client takes an envelope its machine sent as it acted under `acts`, the incarnation
    /// of a person or none for nobody, as the machine's endpoint says it
    /// ([`crate::endpoint::Sending::under`]): what waits here is carried under the incarnation the
    /// client holds, so it takes only what is of whoever acts by it. The endpoint may not have heard
    /// yet that another does; and where the instance joins for nobody no more, nobody acts, as a
    /// page's node accepts nothing then. A client that is no instance takes every one. The browser
    /// shell's store asks it of what its page accepts (docs/adr/0117, D6).
    pub(in crate::https) fn takes_from(&self, acts: Option<u64>) -> bool {
        match &self.membership {
            None => true,
            Some(membership) if membership.person => {
                acts.is_some() && acts == membership.incarnation
            }
            Some(membership) => {
                acts.is_none() && (membership.incarnation.is_some() || membership.joins)
            }
        }
    }

    /// The client holds what `kept` says of its membership from now on. An incarnation it held till
    /// then and holds no more was ended by a confirmation: its host is told what is of unknown
    /// outcome, and that its person's time is over where it had one. So is what waited for a join for
    /// nobody, where a person's incarnation is the first it holds: it is not theirs. What waits in a client whose
    /// membership the shell's store keeps is the store's, which gives it under what it holds.
    pub(super) fn hold_kept(&mut self, kept: Kept, effects: &mut Vec<Effect>) {
        let Some(membership) = self.membership.as_ref() else {
            return;
        };
        let changed = kept.incarnation != membership.incarnation;
        let waited_for_nobody = !membership.kept && kept.person && !self.outbox.is_empty();
        if changed && membership.incarnation.is_some() {
            let person = membership.person;
            let unknown = self.let_go(Vec::new());
            effects.push(Effect::Tell(LinkEvent::Fenced(
                self.settings.server.clone(),
                told_back(unknown),
            )));
            if person {
                let by = EndedBy::Confirmation;
                self.tell_of_person(PersonEvent::Ended { by }, effects);
            }
            self.part(effects);
        } else if changed && waited_for_nobody {
            let unknown = self.let_go(Vec::new());
            effects.push(Effect::Tell(LinkEvent::Fenced(
                self.settings.server.clone(),
                told_back(unknown),
            )));
        }
        if let Some(membership) = self.membership.as_mut() {
            // docs/formal/BrowserNode.tla, `PTake`: the store numbers the requests of each
            // incarnation from one, so the low-water mark of one the core did not hold starts
            // there too.
            if changed && kept.incarnation.is_some() {
                membership.next = 1;
                membership.answered = false;
            }
            membership.incarnation = kept.incarnation;
            membership.nonce = kept.nonce;
            membership.person = kept.person;
        }
    }

    /// The confirmation of `incarnation` is written, unless its store held it no more: the trip is
    /// over, and the person stands, for whom the server has just answered.
    pub(super) fn take_confirmed(
        &mut self,
        lane: Lane,
        incarnation: u64,
        effects: &mut Vec<Effect>,
    ) {
        self.trip = None;
        if let Some(membership) = self.membership.as_mut() {
            if membership.incarnation == Some(incarnation) {
                membership.answered = true;
                self.tell_of_person(PersonEvent::SignedIn { incarnation }, effects);
            }
        }
        self.wake_other(lane, effects);
    }

    /// The server took an exchange under the incarnation the client holds. The first since the
    /// client started, or since the person's time was over by the host's clock, says that a person
    /// stands; and a join for the next one waited for it where nobody does.
    pub(super) fn take_standing(&mut self, lane: Lane, sent: &Sent, effects: &mut Vec<Effect>) {
        let Some(membership) = self.membership.as_mut() else {
            return;
        };
        let Some(incarnation) = membership.incarnation else {
            return;
        };
        if sent.asked != Asked::Under(incarnation) || mem::replace(&mut membership.answered, true) {
            return;
        }
        if membership.person {
            self.tell_of_person(PersonEvent::SignedIn { incarnation }, effects);
        }
        if lane == Lane::Poll && matches!(self.trip, Some(Trip::Joining { .. })) {
            self.wake_other(lane, effects);
        }
    }

    /// The server's word on a leave: one refused for its value of the freshness step is signed once
    /// more with the present one, and nothing else has it repeated.
    pub(super) fn take_left(
        &mut self,
        (incarnation, again): (u64, bool),
        sent: &Sent,
        response: Option<&HttpsResponse>,
    ) -> Then {
        if let Some(response) = response {
            let refused = response.status == 401 && !again;
            if refused
                && self
                    .unverified(sent, response, crate::https::signature::verify_refusal)
                    .is_none()
                && self.take_fresh(response)
            {
                self.leaving.push_front((incarnation, true));
            }
        }
        if self.stopped && self.leaving.is_empty() {
            Then::Stop
        } else {
            Then::Continue
        }
    }

    /// The trip ended as `event` says, which the host is told: the next one is its to ask.
    fn end_trip(&mut self, lane: Lane, event: PersonEvent, effects: &mut Vec<Effect>) -> Then {
        self.lane(lane).failures = 0;
        self.trip = None;
        self.tell_of_person(event, effects);
        self.wake_other(lane, effects);
        Then::Continue
    }

    /// Let go of the incarnation the client holds, and of everything it carried or was to carry
    /// under it, `carried` among it: what the server did not acknowledge, whose outcome is unknown.
    pub(super) fn let_go(&mut self, carried: Vec<Transmission>) -> Vec<Vec<u8>> {
        let Some(membership) = self.membership.as_mut() else {
            return Vec::new();
        };
        membership.incarnation = None;
        membership.nonce = None;
        membership.answered = false;
        membership.person = false;
        let mut unknown = mem::take(&mut membership.uncovered);
        // What its server left out was carried, and so is among the uncovered.
        self.left_out.clear();
        for envelope in messages(carried).chain(self.outbox.drain(..).map(|left| left.message)) {
            if !unknown.contains(&envelope) {
                unknown.push(envelope);
            }
        }
        unknown
    }

    /// Whoever comes next is another: nothing of the mailbox or of the values of whoever was is
    /// theirs, and no answer to an exchange of before is taken. The machine, which goes on past
    /// them, is told that each subscription it made for them ended, since nothing else would say
    /// that the values it holds move no more. Where the shell's store keeps the membership the
    /// machine ends with them, and the shell says which values it shows no longer.
    pub(super) fn part(&mut self, effects: &mut Vec<Effect>) {
        if let Some(membership) = self.membership.as_mut() {
            membership.parted = true;
        }
        self.mailbox = Mailbox::new(self.settings.durable);
        self.values_moved = false;
        if self.values.is_empty() {
            return;
        }
        let held = mem::take(&mut self.values);
        let goes_on = self
            .membership
            .as_ref()
            .is_some_and(|membership| !membership.kept);
        if goes_on {
            effects.extend(held.standing().map(|value| {
                Effect::Tell(LinkEvent::Unsubscribed(
                    self.settings.server.clone(),
                    value.to_string(),
                    SUBSCRIBER_LEFT.to_string(),
                ))
            }));
        }
        self.tell_held(effects);
    }

    pub(super) fn tell_of_person(&self, event: PersonEvent, effects: &mut Vec<Effect>) {
        effects.push(Effect::Tell(LinkEvent::Person(
            self.settings.server.to_string(),
            event,
        )));
    }

    /// The lane goes on at once if it is idle, or waits after a failure of its own: a person who
    /// just acted is not kept waiting for a server that may be there again. A wait the server asked
    /// for is waited out.
    fn hurry(&mut self, lane: Lane, effects: &mut Vec<Effect>) {
        let state = self.lane(lane);
        let goes = match state.phase {
            Phase::Idle | Phase::Resting => true,
            Phase::Waiting => !state.asked_to_wait,
            Phase::Reading
            | Phase::Drawing(..)
            | Phase::Signing(..)
            | Phase::InFlight(_)
            | Phase::Keeping(_)
            | Phase::Stopped => false,
        };
        if goes {
            self.wait(lane, Wait::For(Duration::ZERO), effects);
        }
    }

    /// The lane beside `lane`, whose exchange just ended, goes on at once when it is idle and may
    /// have an exchange to make.
    pub(super) fn wake_other(&mut self, lane: Lane, effects: &mut Vec<Effect>) {
        let (other, goes) = match lane {
            Lane::Poll => (Lane::Send, self.trip.is_some()),
            Lane::Send => {
                let stands = self
                    .membership
                    .as_ref()
                    .is_some_and(|membership| membership.incarnation.is_some());
                (Lane::Poll, stands || self.joins_for_nobody())
            }
        };
        if goes && self.rests(other) {
            self.wait(other, Wait::For(Duration::ZERO), effects);
        }
    }
}
