// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A generation request: one ask of an AI to write a model from a spec's text.
//!
//! This module is the request alone and how it moves, with no folder and no clock of its
//! own: every function takes the moment it is to act at and answers the request that
//! results, or why it would not. The store (`store.rs`) is what keeps requests, under the
//! lock a save takes, and it is where two callers meet; what is decided here is only what
//! one request does when asked.
//!
//! ## The lease
//!
//! An executor (an AI adapter, or the authoring server of a person's own terminal) takes a
//! request by claiming it, and says it is still there by renewing the claim. The claim is a
//! LEASE: it runs out. A lease that ran out is a suspicion that the executor is gone, not a
//! revocation. A laptop that slept past it and wakes with the run finished has done spec
//! that cost something, and nobody else took the request in the meantime. So what revokes a
//! claim is a thing that was done: the request was cancelled, its inputs moved
//! ([`Request::supersede`]), or somebody claimed it again ([`Request::claim`] with `resume`,
//! which starts a new ATTEMPT). An executor names the attempt it holds, and an attempt that
//! is not the current one is told so and writes nothing: the number is the fence.
//!
//! The request is never taken again unasked. An interrupted request is taken only by a
//! caller that says it is resuming, because a run is not free and the next one is the
//! person's to ask for.
//!
//! ## Where the rules are
//!
//! They are a document, `machines/request_life/request_life.scxml`, and the machine generated
//! from it when the crate is built (`build.rs`) decides every one of them: which events a state takes, who may
//! say them, when a lease has run out, which repeated word is the same word. This file keeps what
//! is not a rule: the record (its inputs, its pin, the candidate an executor wrote, the notes and
//! the moments) and the words a caller acts on when a request refuses. `request_life` is the seam:
//! it stands a machine where a request stands, says one event to it and reads the answer back.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::StoreError;
use crate::request_life::{self, Answer, Event, Standing, Verdict};
use crate::revision::Revision;

/// The lease a claim is given when it does not ask for another, in seconds.
pub const LEASE_DEFAULT_SECONDS: u64 = 60;
/// The shortest lease a claim may ask for: a lease shorter than a renewal can be sent is
/// one that cannot be kept.
pub const LEASE_MIN_SECONDS: u64 = 10;
/// The longest: a lease is how long a request is held for an executor that has gone, so a
/// long one is a long wait for nothing.
pub const LEASE_MAX_SECONDS: u64 = 900;

/// Where a request is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// Registered, and nobody has taken it.
    Queued,
    /// An executor holds it.
    Running,
    /// The executor said it is done.
    Completed,
    /// The executor said it could not.
    Failed,
    /// The owner called it off.
    Cancelled,
    /// The executor's lease ran out, and nobody has said what became of it.
    Interrupted,
    /// Its inputs moved, or a newer request replaced it.
    Superseded,
}

impl State {
    /// Whether the request can still produce a result: queued, held, or let go of by an
    /// executor that may come back. At most one request of a spec is open.
    pub fn is_open(self) -> bool {
        matches!(self, State::Queued | State::Running | State::Interrupted)
    }

    /// The word a program branches on.
    pub fn word(self) -> &'static str {
        match self {
            State::Queued => "queued",
            State::Running => "running",
            State::Completed => "completed",
            State::Failed => "failed",
            State::Cancelled => "cancelled",
            State::Interrupted => "interrupted",
            State::Superseded => "superseded",
        }
    }
}

/// The moment something is done at: the seconds a lease is measured in, and the text a
/// person reads in the history. One value, so a request never records two different
/// moments for one act.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    pub epoch: u64,
    pub text: String,
}

impl Moment {
    pub fn of(clock: &impl crate::clock::Clock) -> Self {
        // The text is written from the seconds that were read, not read a second time:
        // two reads of a clock are two moments.
        let epoch = clock.epoch();
        Moment {
            epoch,
            text: crate::clock::utc_timestamp(epoch),
        }
    }
}

/// The saved revisions a request was registered against. They are fixed when the request
/// is made: an executor that reads the spec later and finds it changed is working from
/// something else than what was asked, and the request says so instead of being re-aimed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inputs {
    pub source: Revision,
    /// `None` when the owner had answered nothing.
    #[serde(default)]
    pub answers: Option<Revision>,
}

const CONNECTION_ID_MAX: usize = 40;

/// What names a connection: 1 to 40 lowercase letters, digits and hyphens, none at either end.
///
/// It is here and not with the connection's settings because it is what a request is held to:
/// the specs compare the connection a request was made for with the one an executor offers, and
/// read nothing else of a connection.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ConnectionId(String);

impl ConnectionId {
    pub fn parse(text: &str) -> Result<Self, StoreError> {
        let well_formed = (1..=CONNECTION_ID_MAX).contains(&text.len())
            && !text.starts_with('-')
            && !text.ends_with('-')
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if well_formed {
            Ok(ConnectionId(text.to_string()))
        } else {
            Err(StoreError::refused(
                "bad-connection",
                format!(
                    "`{text}` is not a connection id: 1 to {CONNECTION_ID_MAX} lowercase letters, \
                     digits and hyphens, with no hyphen at either end"
                ),
                Value::Null,
            ))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ConnectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ConnectionId {
    type Error = StoreError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        ConnectionId::parse(&text)
    }
}

impl From<ConnectionId> for String {
    fn from(id: ConnectionId) -> String {
        id.0
    }
}

/// A connection as an executor or a screen names it: which one, and the revision it has seen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionRef {
    pub id: ConnectionId,
    pub revision: Revision,
}

/// The connection a request was made for, as it was when the request was made.
///
/// The core copies it from the person's settings and not the screen: a request that carried
/// whatever its caller said would carry whatever its caller chose. It keeps what a run needs
/// to be the same run (which client, which model, what it may spend) and nothing that says
/// where or as whom (a server's address, what the person calls it, the path of a program):
/// the specs folder is shared, and an executor that needs those reads the connection at this
/// revision, from the settings of whoever is running it.
///
/// The specs read two things of a pin: which connection, and at which revision. That is what an
/// executor offers when it claims ([`ConnectionRef`]) and what a claim is refused by
/// (`wrong-connection`). What a run needs is the application's: it says which clients it can
/// run, and the specs keep what it wrote, beside the two fields and in its own words, and write
/// it back as they read it. So a client an application learns to run is not something the specs
/// have to learn too. The application reads it (`connection::PinnedRun`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub connection: ConnectionId,
    pub revision: Revision,
    #[serde(flatten)]
    run: Map<String, Value>,
}

impl Pin {
    /// The pin of `connection` at `revision`, carrying `run` for the executor. Refused when `run`
    /// names a field of the pin's own: written out, the record would say it twice.
    pub fn new(
        connection: ConnectionId,
        revision: Revision,
        run: Map<String, Value>,
    ) -> Result<Self, StoreError> {
        if let Some(taken) = ["connection", "revision"]
            .into_iter()
            .find(|field| run.contains_key(*field))
        {
            return Err(StoreError::refused(
                "bad-pin",
                format!("what a pin carries for its executor cannot name `{taken}`, which is the pin's own"),
                Value::Null,
            ));
        }
        Ok(Pin {
            connection,
            revision,
            run,
        })
    }

    /// What the application that made the request wrote for its executor, as it wrote it.
    pub fn run(&self) -> &Map<String, Value> {
        &self.run
    }

    /// The connection this pins, as an executor offers it.
    pub fn reference(&self) -> ConnectionRef {
        ConnectionRef {
            id: self.connection.clone(),
            revision: self.revision.clone(),
        }
    }
}

/// An executor's claim on a request, and the moment it runs out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lease {
    pub holder: String,
    /// Which attempt this claim is: the fence an executor names with everything it says.
    pub attempt: u32,
    /// Seconds since the Unix epoch.
    pub granted_at: u64,
    pub expires_at: u64,
}

/// Why a request would not do what it was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The request ended, so it takes nothing more (`state` says how).
    Ended { state: State },
    /// An executor holds it, and its lease has not run out.
    Held { holder: String, until: u64 },
    /// The caller is not the executor of the current attempt, or names an attempt that is
    /// not the current one. `holder` and `attempt` say who is.
    NotHolder {
        holder: Option<String>,
        attempt: u32,
    },
    /// The request was let go of; it is taken again only by a caller that says it resumes.
    NotResuming,
    /// The request is for another connection than the one the caller offers: a person who
    /// chose one AI is not answered by another. A request with no connection is taken by a
    /// caller that offers none.
    WrongConnection {
        pinned: Option<ConnectionRef>,
        offered: Option<ConnectionRef>,
    },
    /// The connection the request was made for runs as many requests as it has places for, so
    /// taking this one would start one more. The caller asks again when one of them ends.
    LaneFull { connection: Option<ConnectionId> },
}

/// What an executor has written for the request so far, by revision. The texts are kept
/// where every revision of a model and of a requirement list is, named by what they hold;
/// what the request keeps is which ones it means. Nothing here is the spec's model: a
/// candidate becomes it only when the request is published, as one bundle with the other.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    #[serde(default)]
    pub model: Option<Revision>,
    #[serde(default)]
    pub requirements: Option<Revision>,
    /// The version of the working instructions the executor was given, in its own words
    /// (`claude-code/<digest>`): what a bundle says it was made to, so that a result can be
    /// told apart from one made to other instructions. An executor that says nothing of them
    /// has none recorded.
    #[serde(default)]
    pub instructions: Option<String>,
}

impl Candidate {
    /// What is still missing for a bundle, by name: a bundle is a model and the requirement
    /// list read out of the same text, and one without the other is not one.
    pub fn missing(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if self.model.is_none() {
            missing.push("model");
        }
        if self.requirements.is_none() {
            missing.push("requirements");
        }
        missing
    }
}

/// What a completed request made: the bundle it published.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub bundle: Revision,
}

/// What kind of thing a failed request met, as a word a screen branches on. It says whose to fix
/// it is, which is what a person needs first; the words an executor gave (`Request::note`) say
/// what happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FailureKind {
    /// The machine cannot do it: a program the run needs is missing or crashed, or the client
    /// is not signed in. Nothing about the spec or the AI changes that.
    Installation,
    /// The AI's server cannot be reached, refused the key, or answered what is not an answer.
    Connection,
    /// The time the run was given ran out.
    Time,
    /// What the AI has to hold is longer than it can: the conversation, or the design.
    Size,
    /// The AI worked and did not write a design the checks accept.
    Model,
    /// The specification does not let a design be written, or the request is no longer about
    /// the spec as it is.
    Specification,
    /// The executor said it failed and not what kind of failure. Every request that failed
    /// before kinds existed reads as this, and so does one an executor ended without saying.
    Unclassified,
}

impl FailureKind {
    /// Every kind, in the order a person is offered them.
    pub const ALL: [FailureKind; 7] = [
        FailureKind::Installation,
        FailureKind::Connection,
        FailureKind::Time,
        FailureKind::Size,
        FailureKind::Model,
        FailureKind::Specification,
        FailureKind::Unclassified,
    ];

    /// The word a program branches on.
    pub fn word(self) -> &'static str {
        match self {
            FailureKind::Installation => "installation",
            FailureKind::Connection => "connection",
            FailureKind::Time => "time",
            FailureKind::Size => "size",
            FailureKind::Model => "model",
            FailureKind::Specification => "specification",
            FailureKind::Unclassified => "unclassified",
        }
    }

    /// The kind a word names, or `None` for a word that is none of them.
    pub fn from_word(word: &str) -> Option<FailureKind> {
        FailureKind::ALL
            .into_iter()
            .find(|kind| kind.word() == word)
    }
}

const CAUSE_MAX: usize = 40;

/// How a request failed: its kind, and the executor's own word for the cause when it has one.
///
/// The kinds are the store's, closed, so that every screen can branch on them. A cause is the
/// executor's: a word such as `output-limit` or `reasoning-only` that the executor and the screens
/// that know it agree on, so that a cause can be added without the store changing. A screen that
/// does not know a cause says what the kind says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failure {
    pub kind: FailureKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
}

impl Failure {
    /// A failure of `kind` with no cause worded.
    pub fn of(kind: FailureKind) -> Self {
        Failure { kind, cause: None }
    }

    /// The same failure, for `cause`.
    pub fn because(self, cause: &str) -> Self {
        Failure {
            cause: Some(cause.to_string()),
            ..self
        }
    }

    /// A failure whose kind the executor did not say.
    pub fn unclassified() -> Self {
        Failure::of(FailureKind::Unclassified)
    }

    /// Whether `cause` is a word a cause may be: 1 to 40 lowercase letters, digits and hyphens,
    /// none at either end. A cause is a word and not a sentence, so that it cannot carry what the
    /// executor's words are for.
    pub fn is_cause(cause: &str) -> bool {
        (1..=CAUSE_MAX).contains(&cause.len())
            && !cause.starts_with('-')
            && !cause.ends_with('-')
            && cause
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }
}

/// One generation request, as it is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub id: String,
    /// The order requests of a spec were made in, from 1.
    pub seq: u64,
    /// What the caller said to make a repeated registration the same request.
    pub key: String,
    /// Where it was asked from: `gui`, or the name of a client.
    pub origin: String,
    pub inputs: Inputs,
    pub created_at: String,
    /// The state as last written. A running request whose lease ran out is read as
    /// interrupted ([`Request::effective`]) before anything writes that down.
    pub state: State,
    /// How many times an executor has taken it.
    pub attempt: u32,
    /// The last executor's claim, kept after the request ends so that a repeated
    /// completion of the same attempt can be told from another's.
    #[serde(default)]
    pub lease: Option<Lease>,
    #[serde(default)]
    pub ended_at: Option<String>,
    /// Why it ended or was let go of, in a person's words.
    #[serde(default)]
    pub note: Option<String>,
    /// How it failed, for a request that did; `None` for every other, and for one that failed
    /// before failures were kinds, which reads as `unclassified` where it is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
    /// What the executor has written for it so far; `None` until it writes something.
    #[serde(default)]
    pub candidate: Option<Candidate>,
    /// The bundle a completed request published; `None` for every request that did not.
    #[serde(default)]
    pub outcome: Option<Outcome>,
    /// The connection it was made for. `None` for a request nobody chose a connection for (one
    /// an AI client asks for through the authoring server), which an executor that offers no
    /// connection takes; and for every request written before connections existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<Pin>,
    /// The owner asked for every requirement to be issued a new id (ADR 0012), so the list the
    /// request makes is held to it before it is published. Absent from the record of every
    /// request that did not ask, so a record written before this existed reads and writes as it
    /// did.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fresh_ids: bool,
}

/// Whether `seconds` is a lease a claim may ask for.
pub fn lease_is_valid(seconds: u64) -> bool {
    (LEASE_MIN_SECONDS..=LEASE_MAX_SECONDS).contains(&seconds)
}

impl Request {
    /// A request registered at `now` and nobody has taken.
    pub fn queued(
        id: String,
        seq: u64,
        key: String,
        origin: String,
        inputs: Inputs,
        pin: Option<Pin>,
        now: &Moment,
    ) -> Self {
        Request {
            id,
            seq,
            key,
            origin,
            inputs,
            created_at: now.text.clone(),
            state: State::Queued,
            attempt: 0,
            lease: None,
            ended_at: None,
            note: None,
            failure: None,
            candidate: None,
            outcome: None,
            pin,
            fresh_ids: false,
        }
    }

    /// The same request, the owner asking for every requirement of the list it makes to be
    /// issued a new id (ADR 0012). Said apart from [`Request::queued`], which already takes what
    /// a request is made of, so that what an owner may ask for can grow without it growing.
    pub fn asking_for_fresh_ids(self, fresh_ids: bool) -> Self {
        Request { fresh_ids, ..self }
    }

    /// The state as it is at `now`: what is written, except that a running request whose
    /// lease ran out is interrupted. Reading never writes, so this is how a request that
    /// nobody has touched since its executor went away is seen to have been let go of.
    pub fn effective(&self, now: u64) -> State {
        match self.ask(Event::Normalize { now }).verdict {
            Verdict::Ok => State::Interrupted,
            _ => self.state,
        }
    }

    /// The request with that written down, when it is not already.
    pub fn normalized(&self, now: &Moment) -> Option<Request> {
        match self.ask(Event::Normalize { now: now.epoch }).verdict {
            Verdict::Ok => Some(Request {
                state: State::Interrupted,
                note: Some("the executor stopped renewing its lease".to_string()),
                ..self.clone()
            }),
            _ => None,
        }
    }

    /// Where this request stands, as far as a rule reads it.
    fn standing(&self) -> Standing<'_> {
        let lease = self.lease.as_ref();
        Standing {
            state: self.state,
            attempt: self.attempt,
            holder: lease.map_or("", |lease| lease.holder.as_str()),
            expires_at: lease.map_or(0, |lease| lease.expires_at),
            outcome: self
                .outcome
                .as_ref()
                .map_or("", |done| done.bundle.as_str()),
        }
    }

    /// What the request's life says of `event`: the rules are the document's
    /// (`machines/request_life`), and nothing here decides one.
    fn ask(&self, event: Event<'_>) -> Answer {
        request_life::decide(&self.standing(), &event)
    }

    /// Why the request would not take the event, from what the machine refused it for. The
    /// words a caller acts on are the request's own: who holds it, until when, which attempt.
    fn refusal(&self, verdict: Verdict) -> Refusal {
        let lease = self.lease.as_ref();
        match verdict {
            Verdict::Ended => Refusal::Ended { state: self.state },
            Verdict::Held => Refusal::Held {
                holder: lease.map(|l| l.holder.clone()).unwrap_or_default(),
                until: lease.map_or(0, |l| l.expires_at),
            },
            Verdict::NotHolder => Refusal::NotHolder {
                holder: lease.map(|l| l.holder.clone()),
                attempt: self.attempt,
            },
            Verdict::NotResuming => Refusal::NotResuming,
            Verdict::Ok | Verdict::Nothing | Verdict::WrongConnection | Verdict::LaneFull => {
                unreachable!("{verdict:?} is not a refusal of a request that is not being claimed")
            }
        }
    }

    /// `holder` takes the request for `ttl` seconds.
    ///
    /// A queued request is taken as the first attempt. An interrupted one is taken as the
    /// next attempt, and only by a caller that says it `resume`s. One held under a lease
    /// that has not run out is not taken, by anyone: the executor that holds it renews.
    pub fn claim(
        &self,
        holder: &str,
        ttl: u64,
        resume: bool,
        now: &Moment,
    ) -> Result<Request, Refusal> {
        self.claim_for(holder, ttl, resume, None, true, now)
    }

    /// The same, by an executor that runs for the connection `offered`, or for none.
    ///
    /// A request is taken by the executor of the connection it was made for and by nobody
    /// else: a request pinned to a connection is refused to a caller that offers another, or
    /// none, and a request with none is refused to a caller that offers one. That is said
    /// before anything about the request's state, because it is what the caller can act on.
    ///
    /// `lane_open` says whether the connection has a place free to run one more request, which
    /// only the store can know (it counts what runs across every spec); a caller that sets no
    /// limit says `true`. A claim that would start the request is refused when it is `false`
    /// ([`Refusal::LaneFull`]).
    pub fn claim_for(
        &self,
        holder: &str,
        ttl: u64,
        resume: bool,
        offered: Option<&ConnectionRef>,
        lane_open: bool,
        now: &Moment,
    ) -> Result<Request, Refusal> {
        let pinned = self.pin.as_ref().map(Pin::reference);
        let answer = self.ask(Event::Claim {
            holder,
            ttl,
            resume,
            offered_matches: pinned.as_ref() == offered,
            lane_open,
            now: now.epoch,
        });
        match answer.verdict {
            Verdict::Ok => Ok(Request {
                state: answer.state,
                attempt: answer.attempt,
                lease: Some(Lease {
                    holder: answer.holder,
                    attempt: answer.attempt,
                    granted_at: now.epoch,
                    expires_at: answer.expires_at,
                }),
                note: None,
                ..self.clone()
            }),
            Verdict::WrongConnection => Err(Refusal::WrongConnection {
                pinned,
                offered: offered.cloned(),
            }),
            Verdict::LaneFull => Err(Refusal::LaneFull {
                connection: self.pin.as_ref().map(|pin| pin.connection.clone()),
            }),
            refused => Err(self.refusal(refused)),
        }
    }

    /// Whether `holder` is the executor of attempt `attempt`, the current one.
    ///
    /// A lease that ran out does not stop it being: nobody else has taken the request, and
    /// an attempt is only displaced by a claim or by the request ending.
    fn held_by(&self, holder: &str, attempt: u32) -> Result<(), Refusal> {
        match self.ask(Event::Write { holder, attempt }).verdict {
            Verdict::Ok => Ok(()),
            refused => Err(self.refusal(refused)),
        }
    }

    /// The executor says it is still there, and keeps the request for `ttl` more seconds
    /// from `now`. A request whose lease had run out is running again.
    pub fn heartbeat(
        &self,
        holder: &str,
        attempt: u32,
        ttl: u64,
        now: &Moment,
    ) -> Result<Request, Refusal> {
        let answer = self.ask(Event::Heartbeat {
            holder,
            attempt,
            ttl,
            now: now.epoch,
        });
        match answer.verdict {
            Verdict::Ok => {
                let lease = self.lease.as_ref().expect("a held request has a lease");
                Ok(Request {
                    state: answer.state,
                    lease: Some(Lease {
                        expires_at: answer.expires_at,
                        ..lease.clone()
                    }),
                    note: None,
                    ..self.clone()
                })
            }
            refused => Err(self.refusal(refused)),
        }
    }

    /// Whether `holder` speaks for the current attempt, as a request that is not theirs, or
    /// that ended, is refused before anything else about the call is looked at.
    pub fn check_held_by(&self, holder: &str, attempt: u32) -> Result<(), Refusal> {
        self.held_by(holder, attempt)
    }

    /// The executor wrote something for the request: what it names replaces what it named
    /// before, and what it leaves out stays. The executor says it as it says everything, so it
    /// is the executor of the current attempt or it is refused.
    pub fn with_candidate(
        &self,
        holder: &str,
        attempt: u32,
        written: Candidate,
    ) -> Result<Request, Refusal> {
        self.held_by(holder, attempt)?;
        let before = self.candidate.clone().unwrap_or_default();
        Ok(Request {
            candidate: Some(Candidate {
                model: written.model.or(before.model),
                requirements: written.requirements.or(before.requirements),
                instructions: written.instructions.or(before.instructions),
            }),
            ..self.clone()
        })
    }

    /// The executor says it is done and the bundle it made is the spec's now. The same bundle
    /// said again by the same attempt is the same completion.
    pub fn publish(
        &self,
        holder: &str,
        attempt: u32,
        bundle: &Revision,
        now: &Moment,
    ) -> Result<Request, Refusal> {
        let answer = self.ask(Event::Publish {
            holder,
            attempt,
            bundle: bundle.as_str(),
        });
        match answer.verdict {
            // The same completion said again is taken as said: nothing about it moves, the
            // moment it ended at included.
            Verdict::Ok if self.state == answer.state => Ok(self.clone()),
            Verdict::Ok => Ok(Request {
                outcome: Some(Outcome {
                    bundle: bundle.clone(),
                }),
                ..self.ended(answer.state, None, now)
            }),
            refused => Err(self.refusal(refused)),
        }
    }

    /// The executor says it could not, in what way (`failure`), and why in its own words
    /// (`reason`).
    pub fn fail(
        &self,
        holder: &str,
        attempt: u32,
        reason: &str,
        failure: Failure,
        now: &Moment,
    ) -> Result<Request, Refusal> {
        let answer = self.ask(Event::Fail { holder, attempt });
        match answer.verdict {
            Verdict::Ok if self.state == answer.state => Ok(self.clone()),
            Verdict::Ok => Ok(Request {
                failure: Some(failure),
                ..self.ended(answer.state, Some(reason.to_string()), now)
            }),
            refused => Err(self.refusal(refused)),
        }
    }

    /// The owner calls it off. Whoever held it finds, at its next word, that the request
    /// ended. Cancelling a cancelled request is the same cancellation.
    pub fn cancel(&self, now: &Moment) -> Result<Request, Refusal> {
        let answer = self.ask(Event::Cancel);
        match answer.verdict {
            Verdict::Ok if self.state == answer.state => Ok(self.clone()),
            Verdict::Ok => Ok(self.ended(
                answer.state,
                Some("cancelled by the owner".to_string()),
                now,
            )),
            refused => Err(self.refusal(refused)),
        }
    }

    /// The request is replaced, or what it was asked about moved. `None` when it had
    /// already ended: there is nothing to replace.
    pub fn supersede(&self, why: &str, now: &Moment) -> Option<Request> {
        let answer = self.ask(Event::Supersede);
        (answer.verdict == Verdict::Ok)
            .then(|| self.ended(answer.state, Some(why.to_string()), now))
    }

    fn ended(&self, state: State, note: Option<String>, now: &Moment) -> Request {
        Request {
            state,
            ended_at: Some(now.text.clone()),
            note,
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_791_190_800;

    fn at(epoch: u64) -> Moment {
        Moment {
            epoch,
            text: crate::clock::utc_timestamp(epoch),
        }
    }

    fn revision(text: &str) -> Revision {
        Revision::of(text.as_bytes())
    }

    fn queued() -> Request {
        Request::queued(
            "req-1".to_string(),
            1,
            "key-1".to_string(),
            "gui".to_string(),
            Inputs {
                source: revision("text"),
                answers: None,
            },
            None,
            &at(T0),
        )
    }

    fn running() -> Request {
        queued().claim("adapter-a", 60, false, &at(T0)).unwrap()
    }

    #[test]
    fn a_request_is_queued_until_an_executor_takes_it_and_is_then_its_first_attempt() {
        let request = queued();
        assert_eq!((request.state, request.attempt), (State::Queued, 0));
        assert!(request.lease.is_none());

        let taken = request.claim("adapter-a", 60, false, &at(T0)).unwrap();

        assert_eq!((taken.state, taken.attempt), (State::Running, 1));
        assert_eq!(
            taken.lease,
            Some(Lease {
                holder: "adapter-a".to_string(),
                attempt: 1,
                granted_at: T0,
                expires_at: T0 + 60,
            })
        );
    }

    #[test]
    fn a_request_held_under_a_lease_that_has_not_run_out_is_taken_by_nobody() {
        let held = running();

        for who in ["adapter-a", "adapter-b"] {
            let refused = held.claim(who, 60, true, &at(T0 + 59)).unwrap_err();
            assert_eq!(
                refused,
                Refusal::Held {
                    holder: "adapter-a".to_string(),
                    until: T0 + 60
                },
                "{who}"
            );
        }
    }

    #[test]
    fn a_lease_that_ran_out_is_an_interrupted_request_before_anything_writes_that_down() {
        let held = running();
        assert_eq!(held.effective(T0 + 59), State::Running);
        assert_eq!(held.effective(T0 + 60), State::Interrupted);
        assert_eq!(held.state, State::Running);

        let written = held.normalized(&at(T0 + 61)).expect("it ran out");

        assert_eq!(written.state, State::Interrupted);
        assert_eq!(written.effective(T0 + 61), State::Interrupted);
        assert!(
            held.normalized(&at(T0 + 10)).is_none(),
            "a live lease is not written down"
        );
        assert!(queued().normalized(&at(T0 + 1_000)).is_none());
    }

    #[test]
    fn an_executor_that_comes_back_after_its_lease_ran_out_is_still_the_executor() {
        // A laptop slept past the lease and wakes with the run done: nobody took the
        // request, so the run is not thrown away.
        let held = running();

        let renewed = held.heartbeat("adapter-a", 1, 60, &at(T0 + 500)).unwrap();

        assert_eq!(renewed.state, State::Running);
        assert_eq!(renewed.effective(T0 + 559), State::Running);
        assert_eq!(renewed.lease.as_ref().map(|l| l.expires_at), Some(T0 + 560));
        let late = held
            .publish("adapter-a", 1, &revision("bundle"), &at(T0 + 500))
            .unwrap();
        assert_eq!(late.state, State::Completed);
    }

    #[test]
    fn an_interrupted_request_is_taken_again_only_by_a_caller_that_resumes_it() {
        let written = running().normalized(&at(T0 + 100)).unwrap();

        assert_eq!(
            written.claim("adapter-b", 60, false, &at(T0 + 100)),
            Err(Refusal::NotResuming)
        );
        let resumed = written.claim("adapter-b", 60, true, &at(T0 + 100)).unwrap();

        assert_eq!((resumed.state, resumed.attempt), (State::Running, 2));
        assert_eq!(
            resumed.lease.as_ref().map(|l| l.holder.as_str()),
            Some("adapter-b")
        );
        // The same holds for one that was never written down: its lease ran out, and that is
        // what makes it interrupted, so it is taken as the next attempt.
        let unwritten = running()
            .claim("adapter-b", 60, true, &at(T0 + 100))
            .unwrap();
        assert_eq!(unwritten.attempt, 2);
        assert_eq!(
            running().claim("adapter-b", 60, false, &at(T0 + 100)),
            Err(Refusal::NotResuming)
        );
    }

    #[test]
    fn an_attempt_that_was_taken_again_is_fenced_out_of_everything_it_says() {
        let resumed = running()
            .normalized(&at(T0 + 100))
            .unwrap()
            .claim("adapter-b", 60, true, &at(T0 + 100))
            .unwrap();
        let fenced = Refusal::NotHolder {
            holder: Some("adapter-b".to_string()),
            attempt: 2,
        };

        assert_eq!(
            resumed.heartbeat("adapter-a", 1, 60, &at(T0 + 101)),
            Err(fenced.clone())
        );
        assert_eq!(
            resumed.publish("adapter-a", 1, &revision("bundle"), &at(T0 + 101)),
            Err(fenced.clone())
        );
        assert_eq!(
            resumed.fail(
                "adapter-a",
                1,
                "late",
                Failure::unclassified(),
                &at(T0 + 101)
            ),
            Err(fenced)
        );
        // The same holder under the old attempt number is fenced too: the number is the fence.
        assert!(resumed
            .heartbeat("adapter-b", 1, 60, &at(T0 + 101))
            .is_err());
        assert!(resumed.heartbeat("adapter-b", 2, 60, &at(T0 + 101)).is_ok());
    }

    #[test]
    fn nobody_but_the_holder_of_the_current_attempt_renews_or_finishes_it() {
        let held = running();

        for refused in [
            held.heartbeat("adapter-b", 1, 60, &at(T0 + 1)),
            held.heartbeat("adapter-a", 2, 60, &at(T0 + 1)),
            held.publish("adapter-b", 1, &revision("bundle"), &at(T0 + 1)),
            held.fail("adapter-a", 7, "no", Failure::unclassified(), &at(T0 + 1)),
        ] {
            assert_eq!(
                refused,
                Err(Refusal::NotHolder {
                    holder: Some("adapter-a".to_string()),
                    attempt: 1
                })
            );
        }
        // A request nobody took has no holder to be.
        assert_eq!(
            queued().heartbeat("adapter-a", 1, 60, &at(T0)),
            Err(Refusal::NotHolder {
                holder: None,
                attempt: 0
            })
        );
    }

    #[test]
    fn a_completion_said_twice_by_the_same_attempt_is_one_completion() {
        let bundle = revision("bundle");
        let done = running()
            .publish("adapter-a", 1, &bundle, &at(T0 + 5))
            .unwrap();
        assert_eq!(done.state, State::Completed);
        assert_eq!(done.ended_at, Some(at(T0 + 5).text));

        let again = done.publish("adapter-a", 1, &bundle, &at(T0 + 9)).unwrap();

        assert_eq!(
            again, done,
            "the second saying changes nothing, the time included"
        );
        assert_eq!(
            done.publish("adapter-b", 1, &bundle, &at(T0 + 9)),
            Err(Refusal::Ended {
                state: State::Completed
            })
        );
        assert_eq!(
            done.heartbeat("adapter-a", 1, 60, &at(T0 + 9)),
            Err(Refusal::Ended {
                state: State::Completed
            })
        );
    }

    #[test]
    fn a_failure_says_why_and_is_said_once() {
        let failed = running()
            .fail(
                "adapter-a",
                1,
                "the model was refused",
                Failure::of(FailureKind::Model).because("reasoning-only"),
                &at(T0 + 5),
            )
            .unwrap();

        assert_eq!(failed.state, State::Failed);
        assert_eq!(failed.note.as_deref(), Some("the model was refused"));
        assert_eq!(
            failed.failure,
            Some(Failure {
                kind: FailureKind::Model,
                cause: Some("reasoning-only".to_string())
            })
        );
        // Said again, in other words and of another kind, it is the same failure.
        assert_eq!(
            failed
                .fail(
                    "adapter-a",
                    1,
                    "other words",
                    Failure::of(FailureKind::Time),
                    &at(T0 + 6)
                )
                .unwrap(),
            failed
        );
    }

    #[test]
    fn only_a_request_that_failed_has_a_failure() {
        let open = running();
        assert_eq!(open.failure, None);
        for ended in [
            open.cancel(&at(T0 + 1)).unwrap(),
            open.supersede("moved", &at(T0 + 1)).unwrap(),
            open.publish("adapter-a", 1, &revision("bundle"), &at(T0 + 1))
                .unwrap(),
            open.normalized(&at(T0 + 100)).unwrap(),
        ] {
            assert_eq!(ended.failure, None, "{:?}", ended.state);
        }
    }

    #[test]
    fn a_kind_is_a_word_and_every_word_is_a_kind() {
        for kind in FailureKind::ALL {
            assert_eq!(FailureKind::from_word(kind.word()), Some(kind));
            let said = serde_json::to_value(kind).unwrap();
            assert_eq!(said, serde_json::json!(kind.word()));
        }
        assert_eq!(FailureKind::from_word("the model"), None);
        assert_eq!(FailureKind::from_word(""), None);
        // A request written before kinds existed has no failure, and reads and writes as it did.
        let old = serde_json::to_value(queued()).unwrap();
        assert!(old.get("failure").is_none(), "{old}");
    }

    #[test]
    fn a_cause_is_a_word_and_not_a_sentence() {
        for good in ["output-limit", "reasoning-only", "a", "draft-cut2"] {
            assert!(Failure::is_cause(good), "{good}");
        }
        for bad in [
            "",
            "-lead",
            "trail-",
            "Upper",
            "two words",
            "dot.ted",
            &"x".repeat(41),
        ] {
            assert!(!Failure::is_cause(bad), "{bad}");
        }
    }

    #[test]
    fn a_cancelled_request_ends_whoever_holds_it_and_is_cancelled_once() {
        for before in [
            queued(),
            running(),
            running().normalized(&at(T0 + 100)).unwrap(),
        ] {
            let cancelled = before.cancel(&at(T0 + 100)).unwrap();

            assert_eq!(cancelled.state, State::Cancelled);
            assert_eq!(cancelled.cancel(&at(T0 + 200)).unwrap(), cancelled);
            assert_eq!(
                cancelled.heartbeat("adapter-a", 1, 60, &at(T0 + 101)),
                Err(Refusal::Ended {
                    state: State::Cancelled
                })
            );
            assert_eq!(
                cancelled.claim("adapter-b", 60, true, &at(T0 + 101)),
                Err(Refusal::Ended {
                    state: State::Cancelled
                })
            );
        }
        let done = running()
            .publish("adapter-a", 1, &revision("bundle"), &at(T0 + 5))
            .unwrap();
        assert_eq!(
            done.cancel(&at(T0 + 6)),
            Err(Refusal::Ended {
                state: State::Completed
            })
        );
    }

    #[test]
    fn a_superseded_request_ends_unless_it_already_had() {
        let superseded = running()
            .supersede("the text was saved", &at(T0 + 3))
            .unwrap();

        assert_eq!(superseded.state, State::Superseded);
        assert_eq!(superseded.note.as_deref(), Some("the text was saved"));
        assert_eq!(superseded.supersede("again", &at(T0 + 4)), None);
        assert!(queued().supersede("x", &at(T0)).is_some());
        assert_eq!(
            superseded.publish("adapter-a", 1, &revision("bundle"), &at(T0 + 4)),
            Err(Refusal::Ended {
                state: State::Superseded
            })
        );
    }

    #[test]
    fn which_states_are_open_and_the_words_a_program_branches_on() {
        let open: Vec<State> = [
            State::Queued,
            State::Running,
            State::Completed,
            State::Failed,
            State::Cancelled,
            State::Interrupted,
            State::Superseded,
        ]
        .into_iter()
        .filter(|s| s.is_open())
        .collect();
        assert_eq!(
            open,
            vec![State::Queued, State::Running, State::Interrupted]
        );
        assert_eq!(State::Interrupted.word(), "interrupted");
        assert_eq!(
            serde_json::to_string(&State::Superseded).unwrap(),
            "\"superseded\""
        );
    }

    #[test]
    fn a_lease_is_asked_for_within_the_limits() {
        assert!(!lease_is_valid(LEASE_MIN_SECONDS - 1));
        assert!(lease_is_valid(LEASE_MIN_SECONDS));
        assert!(lease_is_valid(LEASE_DEFAULT_SECONDS));
        assert!(lease_is_valid(LEASE_MAX_SECONDS));
        assert!(!lease_is_valid(LEASE_MAX_SECONDS + 1));
    }

    #[test]
    fn what_the_executor_writes_for_a_request_is_kept_by_revision_and_added_to() {
        let held = running();
        let model = revision("model");
        let list = revision("list");

        let first = held
            .with_candidate(
                "adapter-a",
                1,
                Candidate {
                    model: Some(model.clone()),
                    ..Candidate::default()
                },
            )
            .unwrap();
        assert_eq!(
            first.candidate.as_ref().unwrap().missing(),
            vec!["requirements"]
        );

        // A second word names the other half, and leaves the first where it was.
        let second = first
            .with_candidate(
                "adapter-a",
                1,
                Candidate {
                    requirements: Some(list.clone()),
                    ..Candidate::default()
                },
            )
            .unwrap();
        assert!(second.candidate.as_ref().unwrap().missing().is_empty());
        assert_eq!(second.candidate.as_ref().unwrap().model, Some(model));
        // A later model replaces the earlier one.
        let replaced = second
            .with_candidate(
                "adapter-a",
                1,
                Candidate {
                    model: Some(revision("model, again")),
                    ..Candidate::default()
                },
            )
            .unwrap();
        assert_eq!(
            replaced.candidate.unwrap().model,
            Some(revision("model, again"))
        );
        // It does not move the lease or the state.
        assert_eq!((second.state, second.lease), (held.state, held.lease));
    }

    #[test]
    fn only_the_holder_of_the_current_attempt_writes_for_a_request() {
        let held = running();
        let written = Candidate {
            model: Some(revision("model")),
            ..Candidate::default()
        };

        assert_eq!(
            held.with_candidate("adapter-b", 1, written.clone()),
            Err(Refusal::NotHolder {
                holder: Some("adapter-a".to_string()),
                attempt: 1
            })
        );
        assert_eq!(
            queued().with_candidate("adapter-a", 1, written.clone()),
            Err(Refusal::NotHolder {
                holder: None,
                attempt: 0
            })
        );
        let cancelled = held.cancel(&at(T0 + 1)).unwrap();
        assert_eq!(
            cancelled.with_candidate("adapter-a", 1, written),
            Err(Refusal::Ended {
                state: State::Cancelled
            })
        );
    }

    #[test]
    fn a_published_request_says_which_bundle_it_made_and_says_it_once() {
        let bundle = revision("bundle");

        let done = running()
            .publish("adapter-a", 1, &bundle, &at(T0 + 5))
            .unwrap();

        assert_eq!(done.state, State::Completed);
        assert_eq!(
            done.outcome,
            Some(Outcome {
                bundle: bundle.clone()
            })
        );
        assert_eq!(
            done.publish("adapter-a", 1, &bundle, &at(T0 + 9)).unwrap(),
            done
        );
        // Another bundle from the same attempt is not the completion it made.
        assert_eq!(
            done.publish("adapter-a", 1, &revision("another"), &at(T0 + 9)),
            Err(Refusal::Ended {
                state: State::Completed
            })
        );
        assert!(running().outcome.is_none() && running().candidate.is_none());
    }

    #[test]
    fn a_request_is_read_back_from_what_was_written() {
        let held = running();
        let text = serde_json::to_string(&held).unwrap();
        assert_eq!(serde_json::from_str::<Request>(&text).unwrap(), held);
        // A file written without the optional fields (an older build, or by hand) is read.
        let minimal = r#"{"id":"r","seq":1,"key":"k","origin":"gui","created_at":"2026-10-05T09:00:00Z",
            "state":"queued","attempt":0,"inputs":{"source":"0000000000000000000000000000000000000000000000000000000000000000"}}"#;
        let read: Request = serde_json::from_str(minimal).unwrap();
        assert_eq!(
            (read.state, read.inputs.answers, read.lease),
            (State::Queued, None, None)
        );
    }

    #[test]
    fn a_pin_keeps_what_it_carries_for_its_executor_without_reading_it() {
        // A client no build of the specs has heard of, and a field no build of them has: what
        // the application wrote is the application's, and it comes back as it was written.
        let written = serde_json::json!({
            "connection": "main",
            "revision": revision("settings"),
            "adapter": "a-client-of-tomorrow",
            "budget": { "usd": 3 },
        });

        let pin: Pin = serde_json::from_value(written.clone()).unwrap();

        assert_eq!(pin.connection.as_str(), "main");
        assert_eq!(
            pin.run().get("adapter"),
            Some(&serde_json::json!("a-client-of-tomorrow"))
        );
        assert_eq!(serde_json::to_value(&pin).unwrap(), written);
        assert_eq!(
            pin.reference(),
            ConnectionRef {
                id: ConnectionId::parse("main").unwrap(),
                revision: revision("settings"),
            }
        );
    }

    #[test]
    fn a_pin_does_not_carry_a_field_of_its_own_for_its_executor() {
        for field in ["connection", "revision"] {
            let mut run = Map::new();
            run.insert(field.to_string(), Value::from("again"));

            let refused = Pin::new(
                ConnectionId::parse("main").unwrap(),
                revision("settings"),
                run,
            )
            .unwrap_err();

            match refused {
                StoreError::Refused { kind, message, .. } => {
                    assert_eq!(kind, "bad-pin", "{field}");
                    assert!(message.contains(&format!("`{field}`")), "{message}");
                }
                other => panic!("{field}: {other:?}"),
            }
        }
    }
}
