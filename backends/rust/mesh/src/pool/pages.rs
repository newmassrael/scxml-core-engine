// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A request a pool answers with a page of a view its machine holds (deploy.yaml's `readable:`,
//! docs/adr/0194, D7).
//!
//! * **It is an input of its session, and leaves nothing behind.** It is placed, waits in the
//!   session's inbox and is counted by `sessions.max_inbox` as an envelope is; but the session's
//!   endpoint takes nothing of it in, so it runs no macrostep and is no reason for a checkpoint. One
//!   carried twice is answered twice, each time from the state it finds.
//! * **It is answered from a state the store holds**, between two macrosteps, while this process
//!   may answer for the key ([`Pool::answers_for`]). In a run whose changes are not kept yet it is
//!   answered once the run's checkpoint is, and where that is not made it is refused as anything
//!   that passes is.
//! * **It begins no session** (docs/adr/0194, "Decided while building", item 46). One of a key
//!   nobody began a session of is answered `NotFound`, "no-session", for which nothing is put in
//!   memory, leased or written ([`Pool::post_page`]). While another request begins the session,
//!   which the table then holds, it waits behind that one.
//! * **It may wait** for the pool's reader to pass the position it carries, and only what its own
//!   sender sent after it waits behind it ([`Passing`]): it changes nothing any other input reads.
//!   How many of one sender, or of one viewer where the view has them, wait at once is
//!   `waiting_reads`, and the next is shed.
//! * **It is the page of who asks**, where the view has a viewer: the person the asking instance's
//!   incarnation acts for, or the instance, as the pool was told of it and never as the request
//!   says ([`Asked::reader`]). Where the viewers are of several kinds, the person is of the kind
//!   its issuer vouches for (docs/adr/0194, A2). Where the deployment says `viewer: quoted`, it is
//!   whom the asking machine quotes, one of those its `by:` lists (docs/adr/0194, A1;
//!   [`crate::quote`]), and a quote is taken nowhere else: any other envelope that carries one is
//!   refused as it arrives. The machine holds the viewer from its first read until its
//!   `read_hold_ms` is past ([`SessionMachine::hold_reader`]). One nobody was told of is answered
//!   `NotFound`, "no-viewer", and one past `max_viewers` `Unavailable`, "viewers-full", for whom no
//!   viewer held is let go of.
//!
//! The machine reads the request and writes the page ([`SessionMachine::answer_read`]), so the pool
//! names no type of the document's.

use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use sce_rust_metrics::PoolShed;
use sce_rust_runtime::saved_state::{ReadPrincipal, ReadRefused, Reader};
use sce_rust_runtime::Principal;
use sce_rust_session_store::Failure;

use super::slot::Full;
use super::{
    hold, lock, made_under, request_of, response_to, FailureKind, Fate, Input, Live, Pool,
    PoolError, Posted, Receipt, Refusal, Request, SessionFactory, SessionMachine, Slot,
};
use crate::endpoint::{Environment, Transport};
use crate::generated::envelope::Envelope;
use crate::generated::payload_codec::PayloadCodec;
use crate::generated::rpc_status::RpcStatus;
use crate::peers::{instance_of, QuotedAs, QuotedKind, ReadAs, Sessions, SINGLE_SUBJECT};
use crate::quote::{quotes, Quoted};
use crate::router::{names_link, payload_text, within, RouterError, Standing};

/// The reason a request past `waiting_reads` is answered with.
const READS_WAITING: &str = "reads-waiting";

/// The reason a request of a key no session was begun of is answered with.
const NO_SESSION: &str = "no-session";

/// The reason a request of nobody the view has a viewer for is answered with.
const NO_VIEWER: &str = "no-viewer";

/// The reason a request of one more viewer than the view keeps is answered with.
const VIEWERS_FULL: &str = "viewers-full";

/// The reason a request of a key no session was begun of is given while the entry that begins one
/// may be among those the pool's reader is still to read.
const NOT_FOLLOWED: &str =
    "no session of its key is kept, and the entries through its position are not read yet";

/// Who asks for a page, as the pool was told of it: what its reads that wait are counted by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Asker {
    /// The instance, by its link's name, where a viewer is one or the view's page is the same for
    /// everyone.
    Instance(String),
    /// The person its incarnation acts for, or whom it quotes, by the subject.
    Person(String),
    /// That person where the view's viewers are of several kinds: of the kind its issuer vouches
    /// for.
    Principal { kind: &'static str, subject: String },
}

impl Asker {
    /// Who a request on `peer`'s link asks as, from an instance whose incarnation acts for
    /// `acting` and which quotes whom `envelope` says, of a view whose viewers are `of`; `None` for
    /// one the view has no viewer for: it acts for nobody, or for one whose issuer vouches for none
    /// of the view's kinds, or quotes where the view's viewers are told by who asks.
    fn of(
        of: Option<ReadAs>,
        peer: &str,
        acting: Option<&Principal>,
        envelope: &Envelope<'_>,
    ) -> Option<Self> {
        match of {
            Some(ReadAs::Quoted(quoted)) => Self::quoted(quoted, Quoted::of(envelope)?),
            _ if quotes(envelope) => None,
            None | Some(ReadAs::Instance) => Some(Self::Instance(peer.to_string())),
            Some(ReadAs::Person) => Some(Self::Person(acting?.subject.clone())),
            Some(ReadAs::Principal(kinds)) => {
                let acting = acting?;
                let vouched = kinds.iter().find(|kind| kind.issuer == acting.issuer)?;
                Some(Self::Principal {
                    kind: vouched.kind,
                    subject: acting.subject.clone(),
                })
            }
        }
    }

    /// Whom a request that quotes `whom` asks for, of a view whose viewers are quoted as `of`;
    /// `None` for one whose issuer vouches for none of them, or who is of no kind of one principal.
    fn quoted(of: QuotedAs, whom: Quoted) -> Option<Self> {
        match (of, whom) {
            (
                QuotedAs::Person { issuer },
                Quoted::Principal {
                    issuer: by,
                    subject,
                },
            ) => (issuer == by).then_some(Self::Person(subject)),
            (QuotedAs::Person { .. }, Quoted::Single { .. }) => None,
            (QuotedAs::Principal(kinds), Quoted::Principal { issuer, subject }) => {
                let vouched = kinds.iter().find(|kind| kind.issuer == Some(&issuer))?;
                Some(Self::Principal {
                    kind: vouched.kind,
                    subject,
                })
            }
            (QuotedAs::Principal(kinds), Quoted::Single { kind }) => {
                let single = |of: &&QuotedKind| of.issuer.is_none() && of.kind == kind;
                Some(Self::Principal {
                    kind: kinds.iter().find(single)?.kind,
                    subject: SINGLE_SUBJECT.to_string(),
                })
            }
        }
    }
}

/// A request for a page of a view, as the inbox of its session holds it.
pub(super) struct Asked {
    pub(super) peer: String,
    pub(super) request: Request,
    /// The request's data, which the machine reads.
    data: String,
    asker: Asker,
    /// Whether the asker is whom the sender quotes.
    quoted: bool,
    pub(super) receipt: Receipt,
    /// For an instance whose edge judged it, as an envelope's is
    /// ([`Input::Envelope`]).
    pub(super) judged: Option<(u64, Standing)>,
    /// The position of the journals the machine follows that it waits for the reader to pass, as an
    /// envelope's is.
    pub(super) after: Option<u64>,
}

impl Asked {
    /// Who asks, as the pool was told of it (docs/adr/0194, D7).
    fn reader(&self) -> Reader<'_> {
        let (person, principal) = match &self.asker {
            Asker::Instance(_) => (None, None),
            Asker::Person(subject) => (Some(subject.as_str()), None),
            Asker::Principal { kind, subject } => (None, Some(ReadPrincipal { kind, subject })),
        };
        Reader {
            person,
            principal,
            instance: instance_of(&self.peer).map(|(_, instance)| instance),
        }
    }

    /// Whose order it keeps ([`Passing`]).
    fn asks_for(&self) -> AsksFor<'_> {
        AsksFor {
            peer: &self.peer,
            quoted: self.quoted.then_some(&self.asker),
        }
    }
}

/// For whom a sender asks, whose inputs keep the order it sent them in: for itself, or for one it
/// quotes. The requests of two whom one machine quotes are of two clients of it, neither of which
/// knows of the other's.
#[derive(Clone, Copy, PartialEq, Eq)]
struct AsksFor<'q> {
    /// The sender, by its link's name.
    peer: &'q str,
    quoted: Option<&'q Asker>,
}

impl<'q> AsksFor<'q> {
    /// What `peer` sends for itself.
    fn itself(peer: &'q str) -> Self {
        Self { peer, quoted: None }
    }
}

/// What an envelope says that asks for a page of a view.
pub(super) struct Asking {
    request: Request,
    data: String,
    asker: Asker,
    quoted: bool,
}

/// Why an envelope that asks for a page, or that quotes a principal, is not put in an inbox.
pub(super) enum NotAsked {
    /// It is nobody's to answer: it names a sender its link does not (SCE_MESH.md section 10.9,
    /// invariant 10), or it quotes a principal and is no request.
    Dropped(RouterError),
    /// It is answered so.
    Refused(Request, Refusal),
}

impl Asking {
    /// It as the inbox of its session holds it, taken in from `peer`.
    pub(super) fn of(
        self,
        peer: &str,
        receipt: Receipt,
        judged: Option<(u64, Standing)>,
        after: Option<u64>,
    ) -> Asked {
        Asked {
            peer: peer.to_string(),
            request: self.request,
            data: self.data,
            asker: self.asker,
            quoted: self.quoted,
            receipt,
            judged,
            after,
        }
    }

    /// What `envelope`, which arrived on `peer`'s link from an instance whose incarnation acts for
    /// `acting`, asks a page by, when `sessions` says its request is answered with one, or why it is
    /// not to be answered with it; `None` for every other envelope that quotes nobody. One that
    /// quotes a principal and asks for no page is refused, whatever it is: a session that took it in
    /// without its quote would take it for the sender's own (docs/adr/0194, A1).
    pub(super) fn read(
        sessions: &Sessions,
        peer: &str,
        acting: Option<&Principal>,
        envelope: &Envelope<'_>,
    ) -> Result<Option<Asking>, NotAsked> {
        let quoted = quotes(envelope);
        let request = request_of(envelope);
        let readable = request
            .as_ref()
            .and_then(|request| sessions.readable(&request.event));
        if !quoted && readable.is_none() {
            return Ok(None);
        }
        if !names_link(envelope, peer) {
            return Err(NotAsked::Dropped(RouterError::SourceNotLink {
                peer: peer.to_string(),
                source: envelope.source.to_string(),
            }));
        }
        let Some(request) = request else {
            return Err(NotAsked::Dropped(RouterError::QuoteNotTaken {
                peer: peer.to_string(),
                event: envelope.event_type.to_string(),
            }));
        };
        let Some(readable) = readable else {
            let refusal = Refusal::new(
                RpcStatus::Unimplemented,
                alloc::format!(
                    "'{}' is no read, and a principal is quoted for a read alone",
                    request.event
                ),
            );
            return Err(NotAsked::Refused(request, refusal));
        };
        let machine = instance_of(peer).map(|(machine, _)| machine);
        if !machine.is_some_and(|machine| readable.admits(machine)) {
            let refusal = Refusal::new(
                RpcStatus::Unimplemented,
                alloc::format!("'{}' is answered no request of {peer}", request.event),
            );
            return Err(NotAsked::Refused(request, refusal));
        }
        // One the view has no viewer for is no viewer in any session, so none is asked.
        let of = readable.viewers.map(|viewers| viewers.of);
        let Some(asker) = Asker::of(of, peer, acting, envelope) else {
            return Err(NotAsked::Refused(request, no_viewer()));
        };
        match payload_text(envelope) {
            Ok(data) => Ok(Some(Asking {
                request,
                data,
                asker,
                quoted,
            })),
            Err(codec) => {
                let refusal = Refusal::new(
                    RpcStatus::InvalidArgument,
                    alloc::format!(
                        "its data is in the {codec} codec, which the pool does not read"
                    ),
                );
                Err(NotAsked::Refused(request, refusal))
            }
        }
    }
}

/// Which inputs of an inbox its session's owner may take past what waits in it, asked of each in
/// the inbox's order ([`super::Inbox::take`]).
///
/// An envelope waits while it, or an envelope before it, carries a position above `mark`, so that a
/// client's envelopes keep their order; an envelope of a queue waits while it, or one of the same
/// queue before it, does, since the session keeps one position of the queue, at or below which an
/// envelope is a repeat. A request for a page waits while it does itself, or an envelope before it
/// or another request of its sender waits, and what waits for it is what its sender sent after it
/// alone: two inputs may change places where one of them changes nothing the other reads
/// (docs/adr/0194, A7). A sender that quotes sends for each whom it quotes apart ([`AsksFor`]). An entry of a followed journal waits while the configuration does not take
/// its journal, and each later entry of that journal behind it, so that its entries keep theirs.
/// Every other input is taken past what waits.
pub(super) struct Passing<'q> {
    /// How far the pool's reader has passed (docs/adr/0116, D5).
    mark: u64,
    /// Whether an envelope waits.
    waiting: bool,
    /// The sending machines of the queues an envelope of which waits.
    queues: Vec<&'q str>,
    /// Whose requests for a page wait.
    askers: Vec<AsksFor<'q>>,
}

impl<'q> Passing<'q> {
    pub(super) fn at(mark: u64) -> Self {
        Self {
            mark,
            waiting: false,
            queues: Vec::new(),
            askers: Vec::new(),
        }
    }

    /// Whether `input`, the next in the inbox's order, may be taken, by a session whose
    /// configuration takes the journals `takes` says it takes.
    pub(super) fn takes(&mut self, input: &'q Input, takes: impl Fn(&str) -> bool) -> bool {
        match input {
            Input::Envelope { peer, .. } => {
                self.waiting |= input.waits_on_reader(self.mark);
                !self.waiting && !self.askers.contains(&AsksFor::itself(peer))
            }
            Input::Page(asked) => {
                let from = asked.asks_for();
                if self.askers.contains(&from) {
                    return false;
                }
                let waits = self.waiting || input.waits_on_reader(self.mark);
                if waits {
                    self.askers.push(from);
                }
                !waits
            }
            Input::Queued(queued) => {
                let from = queued.from.as_str();
                if self.queues.contains(&from) {
                    return false;
                }
                let waits = input.waits_on_reader(self.mark);
                if waits {
                    self.queues.push(from);
                }
                !waits
            }
            Input::Followed(entry) => takes(&entry.journal),
            Input::Stand(..)
            | Input::EndMember(..)
            | Input::Ready(_)
            | Input::NotReady(_)
            | Input::Tick
            | Input::Wake
            | Input::Notes => true,
        }
    }
}

/// The answer to a request of nobody the view has a viewer for.
fn no_viewer() -> Refusal {
    Refusal::new(RpcStatus::NotFound, NO_VIEWER.to_string())
}

/// What waits in an inbox of the requests for a page by one name.
pub(super) struct WaitingReads {
    /// Those of the one that asks again ([`Asked::asker`]).
    of_asker: u32,
    /// How many ask, each counted once.
    askers: usize,
}

impl WaitingReads {
    /// Whether another of the same asker may wait, `most` of each being let wait, of `viewers` at
    /// most where the view has them: more could not be kept once they are answered.
    pub(super) fn admits_another(&self, most: u32, viewers: Option<u32>) -> bool {
        let known = self.of_asker > 0;
        self.of_asker < most
            && (known || viewers.is_none_or(|viewers| self.askers < viewers as usize))
    }
}

/// How many requests for a page by the name of `next` wait among `held`, the inputs of an inbox in
/// their order, and how many of them are its asker's, when `next` would wait behind them too;
/// `None` when it would be taken.
pub(super) fn waiting_like<'q>(
    held: impl Iterator<Item = &'q Input>,
    next: &'q Input,
    mark: u64,
) -> Option<WaitingReads> {
    let Input::Page(next_asked) = next else {
        return None;
    };
    let mut passing = Passing::at(mark);
    let mut of_asker = 0_u32;
    let mut askers = BTreeSet::new();
    for input in held {
        let taken = passing.takes(input, |_| true);
        if let Input::Page(asked) = input {
            if !taken && asked.request.event == next_asked.request.event {
                of_asker += u32::from(asked.asker == next_asked.asker);
                askers.insert(&asked.asker);
            }
        }
    }
    (!passing.takes(next, |_| true)).then_some(WaitingReads {
        of_asker,
        askers: askers.len(),
    })
}

/// Why no session took an envelope in.
pub(super) enum Unposted {
    /// A bound of what the pool holds in memory.
    Full(Full),
    /// It asks for a page, and as many of its sender's or its viewer's wait in the inbox as the
    /// deployment lets wait, or those of as many viewers as a session keeps (docs/adr/0194, A7).
    ReadsWaiting,
    /// It asks for a page of a session nobody began (docs/adr/0194, item 46).
    NoSession,
    /// It asks for a page of a key the store holds no session of, at a position the pool's reader
    /// has not passed: an entry at or below it may begin one, so that there is none is not known.
    NotFollowed,
    /// The store was away, for this reason, when it was asked for what the envelope needs before it
    /// may wait: to save a session, the pool holding its most (docs/adr/0248, D4), or whether it
    /// holds the one the envelope asks a page of.
    StoreAway(String),
}

impl Unposted {
    /// The bound the envelope was shed at, as the pool reports it (docs/adr/0109, D16); `None`
    /// where none was: the pool may have had room.
    pub(super) fn shed(&self) -> Option<PoolShed> {
        match self {
            Unposted::Full(full) => Some(full.shed()),
            Unposted::ReadsWaiting => Some(PoolShed::WaitingReads),
            Unposted::NoSession | Unposted::NotFollowed | Unposted::StoreAway(_) => None,
        }
    }

    /// What the envelope is told or answered with.
    pub(super) fn refusal(&self, sessions: &Sessions) -> Refusal {
        match self {
            Unposted::Full(full) => Refusal::unavailable(full.reason(sessions)),
            Unposted::ReadsWaiting => Refusal::unavailable(READS_WAITING.to_string()),
            Unposted::NoSession => Refusal::new(RpcStatus::NotFound, NO_SESSION.to_string()),
            Unposted::NotFollowed => Refusal::unavailable(NOT_FOLLOWED.to_string()),
            Unposted::StoreAway(reason) => Refusal::unavailable(reason.clone()),
        }
    }
}

/// The reply to `request` that is `page`, the JSON of the view's page, from `machine`.
fn page_envelope(
    machine: &str,
    request: &Request,
    page: &str,
    id: [u8; 16],
) -> Result<Vec<u8>, RouterError> {
    let event = response_to(&request.event);
    Ok(Envelope {
        datacontenttype: PayloadCodec::Json,
        data: within(page.as_bytes())?,
        rpc_status: Some(RpcStatus::Ok),
        ..super::reply_envelope(machine, &event, request, &id)?
    }
    .encode_to_vec())
}

/// Why a page is not answered.
enum Unread {
    /// The machine reads none.
    Refused(ReadRefused),
    /// The store did not give who asked the blobs the page names.
    Failed(Failure),
}

impl<F, T, E> Pool<F, T, E>
where
    F: SessionFactory<T, E>,
    T: Transport + 'static,
    E: Environment + Clone + 'static,
{
    /// [`Pool::post_bounded`] of `input`, a request for a page, which begins no session and so
    /// makes room for none (docs/adr/0194, item 46). It waits in the inbox of a session the table
    /// holds, one another input is about to begin among them, and in that of one the store holds.
    /// The store is asked under no lease, and answers after the request's position was judged and
    /// before the table is read again: a session begun meanwhile is found in the one or the other.
    pub(super) fn post_page(&self, key: &str, input: Input) -> Posted {
        if hold(&self.table).contains_key(key) {
            return self.post_bounded(key, input);
        }
        match self.store.get(key) {
            Ok(Some(_)) => return self.post_bounded(key, input),
            Ok(None) => {}
            // The load of the session meets the same and tells the host.
            Err(failure) if failure.kind() == FailureKind::Refused => {
                return self.post_bounded(key, input);
            }
            Err(failure) => {
                let reason = failure.to_string();
                self.away(Some(key), failure);
                return Posted::TurnedAway(input, Unposted::StoreAway(reason));
            }
        }
        let mut table = hold(&self.table);
        if !table.contains_key(key) {
            let why = match input.awaited() {
                Some(_) => Unposted::NotFollowed,
                None => Unposted::NoSession,
            };
            return Posted::TurnedAway(input, why);
        }
        match self.try_post_in(&mut table, key, input) {
            Ok(()) => Posted::Waits,
            Err((input, why)) => Posted::TurnedAway(input, why),
        }
    }

    /// Turn away what `slot`'s inbox holds before the first input that begins a session, the store
    /// having held none after the pool's reader had passed `mark`: the session ended, here or in
    /// another process, before a run took it. A request for a page is answered as one of a session
    /// nobody began ([`Pool::post_page`]), and what the pool tells a session is told to none.
    pub(super) fn answer_unbegun(&self, slot: &Slot<F::Machine, T, E>, mark: u64) {
        let unbegun = hold(&slot.inbox).take_unbegun();
        for input in unbegun {
            let why = if input.waits_on_reader(mark) {
                Unposted::NotFollowed
            } else {
                Unposted::NoSession
            };
            self.turn_away(&slot.key, input, why);
        }
    }

    /// Answer what `asked` holds, requests for pages the run of `slot`'s session took, where the
    /// store holds the state `session` stands in and this process may answer for the key; otherwise
    /// leave them, for the run to ask again after its next checkpoint.
    pub(super) fn answer_pages(
        &self,
        slot: &Slot<F::Machine, T, E>,
        session: &mut Live<F::Machine, T, E>,
        asked: &mut Vec<Asked>,
    ) {
        if asked.is_empty() || session.dirty || session.provisional || !self.answers_for(slot) {
            return;
        }
        let now = self.wall_now();
        for asked in asked.drain(..) {
            self.answer_page(&slot.key, session, asked, now);
        }
        // What the reads hold from now on, for the pass that lets go of it.
        session.let_readers_go(now);
    }

    /// Answer `asked` at `now` with the page the machine of `session` reads for it, the viewer it
    /// asks as held first where the view has one.
    fn answer_page(&self, key: &str, session: &mut Live<F::Machine, T, E>, asked: Asked, now: u64) {
        let (peer, request, judged) = (&asked.peer, &asked.request, asked.judged);
        let receipt = &asked.receipt;
        // Asked again as it is answered, as an envelope is as its session takes it in
        // (docs/adr/0113, D5).
        let stands = lock(&session.endpoint).judge(peer, judged);
        match stands {
            Ok(()) => {}
            Err(RouterError::Fenced { current, .. }) => {
                receipt.settle(Fate::Fenced { current });
                return;
            }
            Err(error) => {
                receipt.settle(Fate::Settled);
                self.error(PoolError::Endpoint {
                    key: key.to_string(),
                    error,
                });
                return;
            }
        }
        let under = made_under(judged);
        let reader = asked.reader();
        let machine = &mut session.machine;
        let read = match machine.hold_reader(&request.event, &reader, now) {
            Ok(()) => machine.answer_read(&request.event, &reader, &asked.data),
            Err(refused) => Some(Err(refused)),
        };
        // docs/adr/0153, D3: the page is read off the state in the session's own handles.
        let read = read.map(|read| {
            read.map_err(Unread::Refused).and_then(|page| {
                let Some(blobs) = &session.blobs else {
                    return Ok(page);
                };
                let renamed = blobs.page(peer, &response_to(&request.event), &page, now);
                Ok(renamed.map_err(Unread::Failed)?.unwrap_or(page))
            })
        });
        let refusal = match read {
            Some(Ok(page)) => {
                let id = lock(&self.environment).envelope_id();
                match page_envelope(self.machine.name, request, &page, id) {
                    Ok(bytes) => return self.reply(peer, under, bytes, receipt),
                    Err(error) => {
                        let reason = alloc::format!("its page has no envelope: {error:?}");
                        self.error(PoolError::NotAnswered {
                            peer: peer.clone(),
                            reason: reason.clone(),
                        });
                        Refusal::new(RpcStatus::InternalError, reason)
                    }
                }
            }
            Some(Err(Unread::Refused(ReadRefused::Payload(refused)))) => {
                Refusal::new(RpcStatus::InvalidArgument, refused.to_string())
            }
            Some(Err(Unread::Refused(ReadRefused::NoViewer))) => no_viewer(),
            Some(Err(Unread::Refused(ReadRefused::ViewersFull { .. }))) => {
                Refusal::unavailable(VIEWERS_FULL.to_string())
            }
            Some(Err(Unread::Failed(failure))) => self.store_failed(key, failure),
            // The deployment the machine was generated for lists the request nowhere, and the peer
            // table of the pool does: the two are of two builds.
            None => {
                let reason = alloc::format!("the machine reads no page for '{}'", request.event);
                self.error(PoolError::NotAnswered {
                    peer: peer.clone(),
                    reason: reason.clone(),
                });
                Refusal::new(RpcStatus::InternalError, reason)
            }
        };
        self.refuse(peer, under, request, &refusal, receipt);
    }
}
