// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A machine's keyed pool behind the parts of a server every machine shares: what the `https` and
//! the `http_api` bindings hand it ([`Edge`], [`ApiEdge`]), where its sessions send
//! ([`Outgoing`]), and the threads that keep its time ([`Keeper`]).

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use sce_rust_mesh::endpoint::{Sending, Transport, TransportFailure};
use sce_rust_mesh::health::Health;
use sce_rust_mesh::http_api::{Answers, ApiHost, Failed};
use sce_rust_mesh::https::server::{
    Durability, InPart, Judgement, Listening, MailboxTransport, ServerHost,
};
use sce_rust_mesh::https::LinkEvent;
use sce_rust_mesh::pool::{Pool, Ran, Receipt, SessionFactory, StopReport};

use crate::clock::ServerClock;
use crate::observe::{self, described, Level};
use crate::pace::{Pace, Work};
use crate::runs::Runs;

/// How often time is let pass for the endpoints of the sessions in memory: the resolution of a
/// gap's timeout, of a request's deadline and of the wait before a send is made again. A pass of the
/// clock follows the last one within it too, which is how long the sessions that bind an instance
/// may go untold that it left: docs/SCE_SERVER_DEPLOY.md, section 2.5, states the number.
const TICK_EVERY: Duration = Duration::from_millis(100);
/// The least time between two passes of a machine's clock.
const APART: Duration = Duration::from_millis(5);
/// How many times as long as a pass took the clock rests after it, at most [`TICK_EVERY`], so that
/// a pool of many sessions takes about a fifth of a processor for looking at them, and a pass its
/// store held up makes what comes due after it no later than a tick would.
const REST: u32 = 4;
/// How many times in the period of a lease's renewal the leases are looked at, so that one is
/// renewed within a tenth of the period after it is due.
const LOOKS: u32 = 10;

/// How what a session sends leaves by one address the machine is reached at.
pub(crate) enum Way {
    /// The mailboxes of the clients the bindings of the address admit.
    Https(Arc<Listening>, MailboxTransport),
    /// The answers to the one peer of the address's `http_api` binding, by its name.
    HttpApi(String, Answers),
}

impl Way {
    /// Whether `peer` is reached by it.
    fn leads_to(&self, peer: &str) -> bool {
        match self {
            Way::Https(listening, _) => listening.admits(peer),
            Way::HttpApi(client, _) => client == peer,
        }
    }

    fn transport(&mut self) -> &mut dyn Transport {
        match self {
            Way::Https(_, mailboxes) => mailboxes,
            Way::HttpApi(_, answers) => answers,
        }
    }
}

/// Where the sessions of a machine send: the way of each address the machine is reached at. What
/// they send over the store the pool appends to the store itself.
pub(crate) struct Outgoing {
    pub(crate) ways: Vec<Way>,
    #[cfg(feature = "failpoints")]
    pub(crate) watched: Option<Arc<crate::failpoints::Failpoints>>,
}

impl Outgoing {
    fn way(&mut self, peer: &str) -> Result<&mut dyn Transport, TransportFailure> {
        self.ways
            .iter_mut()
            .find(|way| way.leads_to(peer))
            .map(Way::transport)
            .ok_or_else(|| TransportFailure {
                retryable: false,
                message: Some(format!("no address of this server is bound to {peer}")),
                queue_full: None,
            })
    }

    /// `send`, between the two points a test stops a server at.
    fn sending(
        &mut self,
        peer: &str,
        send: impl FnOnce(&mut dyn Transport) -> Result<(), TransportFailure>,
    ) -> Result<(), TransportFailure> {
        #[cfg(feature = "failpoints")]
        let point = self.watched.as_ref().map(|watched| watched.before_send());
        let sent = send(self.way(peer)?);
        #[cfg(feature = "failpoints")]
        if let (Some(watched), Some(point)) = (&self.watched, point) {
            watched.after_send(point);
        }
        sent
    }
}

impl Transport for Outgoing {
    fn transmit(&mut self, peer: &str, bytes: &[u8]) -> Result<(), TransportFailure> {
        self.sending(peer, |way| way.transmit(peer, bytes))
    }

    fn transmit_attempt(
        &mut self,
        peer: &str,
        sending: Sending<'_>,
    ) -> Result<(), TransportFailure> {
        self.sending(peer, |way| way.transmit_attempt(peer, sending))
    }

    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        self.sending(peer, |way| way.transmit_to(peer, member, bytes))
    }
}

/// A machine served, whatever its document is.
pub(crate) trait Serving: Send + Sync {
    /// Take in what an exchange carried, `judged` the edge's judgement of the instance that made
    /// it, run each session it names, and say whether its `200` may acknowledge it, and, where
    /// `partly` says its client goes on without some of it, what the `200` is not of. A store that
    /// is away is waited for once, whatever the exchange carries (docs/adr/0248, D4 and D5).
    fn take(
        &self,
        events: Vec<LinkEvent>,
        judged: Option<(&str, &Judgement)>,
        partly: bool,
    ) -> InPart;

    /// Do the clock's `work`, letting time pass for the sessions' endpoints when `tick`, and
    /// reading the journals and the queues when `read`. Whether there may be more to read now.
    fn work(&self, work: Work, tick: bool, read: bool) -> bool;

    /// The earliest moment, in milliseconds since the Unix epoch, the clock has work.
    fn next_due_ms(&self) -> Option<u64>;

    /// Renew the leases that are due.
    fn renew_leases(&self);

    /// Save the sessions with nothing to do and let them go, and delete a piece of the rows no
    /// session has any more.
    fn let_idle_go(&self);

    /// Run the session `key` the clock handed out.
    fn run(&self, key: &str);

    /// Stop the pool in order by `deadline`.
    fn stop(&self, deadline: Instant) -> StopReport;

    fn health(&self) -> Health;
}

/// The pool of one machine.
pub(crate) struct Kept<F: SessionFactory<Outgoing, ServerClock>> {
    pub(crate) name: &'static str,
    pub(crate) pool: Pool<F, Outgoing, ServerClock>,
    pub(crate) pace: Arc<Pace>,
    pub(crate) runs: Arc<Runs>,
    #[cfg(feature = "failpoints")]
    pub(crate) watched: Option<Arc<crate::failpoints::Failpoints>>,
}

impl<F: SessionFactory<Outgoing, ServerClock>> Kept<F> {
    /// Say what the pool told its host since this was last called.
    fn report(&self) {
        for error in self.pool.take_errors() {
            let (level, line) = described(self.name, &error);
            observe::note(level, &line);
            #[cfg(feature = "failpoints")]
            if let Some(watched) = &self.watched {
                watched.told(&line);
            }
        }
    }

    /// Run `keys` on the calling thread, one after another: the exchange that named them is
    /// answered once each holds what it took in. At the first run the store is away for, the rest
    /// are left to the threads that run what the clock hands out: each would have the exchange wait
    /// as long again.
    fn run_here(&self, keys: Vec<String>) -> Ran {
        let mut keys = keys.into_iter();
        while let Some(key) = keys.next() {
            if self.pool.run(&key) == Ran::StoreAway {
                self.runs.hand(keys.collect());
                return Ran::StoreAway;
            }
        }
        Ran::Done
    }
}

impl<F: SessionFactory<Outgoing, ServerClock>> Serving for Kept<F> {
    fn take(
        &self,
        events: Vec<LinkEvent>,
        judged: Option<(&str, &Judgement)>,
        partly: bool,
    ) -> InPart {
        let mut store = Ran::Done;
        // docs/adr/0113, D5: a confirmed offer ended the incarnation before it, whose records the
        // sessions that hold the member drop before they take in what it sent now.
        if let Some((member, judgement)) = judged.filter(|(_, judgement)| judgement.confirmed) {
            store = self.run_here(self.pool.stand(member, judgement.standing));
        }
        let mut receipts: Vec<Receipt> = Vec::new();
        for event in events {
            let keys = match event {
                LinkEvent::Ready(peer) => self.pool.peer_ready(&peer),
                LinkEvent::Lost(peer, _) => self.pool.peer_not_ready(&peer),
                // docs/adr/0248, D4: nothing of an exchange the store was away for is acknowledged, so
                // its client carries it whole again, and one more envelope taken in now would have
                // it wait for the store as long again to be told so.
                LinkEvent::Received(..) if store == Ran::StoreAway => {
                    receipts.push(Receipt::untaken());
                    continue;
                }
                LinkEvent::Received(peer, bytes) => {
                    let (key, receipt) = match judged {
                        None => self.pool.receive_with_receipt(&peer, bytes),
                        Some((_, judgement)) => self.pool.receive_member_for(
                            &peer,
                            judgement.incarnation,
                            judgement.standing,
                            judgement.acting.clone(),
                            bytes,
                        ),
                    };
                    if receipt.store_away() {
                        store = Ran::StoreAway;
                    }
                    receipts.push(receipt);
                    key.into_iter().collect()
                }
                // The accepting side hands back nothing it could not write: what the pool sends
                // waits in the client's mailbox. The rest is what a client observes of its server,
                // and a frame for one member of a causal group, which no pool binds.
                LinkEvent::Addressed(..)
                | LinkEvent::Unsent(..)
                | LinkEvent::Refused(..)
                | LinkEvent::Expired(..)
                | LinkEvent::Interrupted(..)
                | LinkEvent::Restarted(_)
                | LinkEvent::Unauthenticated(..)
                | LinkEvent::Carried(..)
                | LinkEvent::Fenced(..)
                | LinkEvent::Notified(..)
                | LinkEvent::Unsubscribed(..)
                | LinkEvent::ValuesHeld(..)
                | LinkEvent::Person(..) => Vec::new(),
            };
            match store {
                Ran::Done => store = self.run_here(keys),
                Ran::StoreAway => self.runs.hand(keys),
            }
        }
        let taken = if partly {
            self.pool.acknowledge_in_part(&receipts).into()
        } else {
            Durability::from(self.pool.acknowledge(&receipts)).into()
        };
        self.report();
        // A run may have armed a send due before the clock would look.
        self.pace.sooner();
        taken
    }

    fn work(&self, work: Work, tick: bool, read: bool) -> bool {
        self.runs.hand(work.keys);
        let mut more = false;
        // What was read before is run before more is read, so a session's inbox holds no more than
        // the page that named it.
        if (work.queued || (work.pass && read)) && self.runs.taken() {
            let queued = self.pool.read_queues();
            more |= !queued.is_empty();
            self.runs.hand(queued);
        } else {
            more |= work.queued || (work.pass && read);
        }
        if work.pass {
            self.runs.hand(self.pool.due());
            self.runs.hand(self.pool.expire());
            self.runs.hand(self.pool.end_members());
            if read && self.runs.taken() {
                let followed = self.pool.follow();
                more |= !followed.is_empty();
                self.runs.hand(followed);
            }
            if tick {
                self.runs.hand(self.pool.tick());
            }
        }
        self.report();
        more
    }

    fn next_due_ms(&self) -> Option<u64> {
        self.pool.next_due_ms()
    }

    fn renew_leases(&self) {
        self.runs.hand(self.pool.renew_leases());
        self.report();
    }

    fn let_idle_go(&self) {
        self.pool.evict_idle();
        // One piece a call: other machines keep their sessions in the file too, and each deletes.
        self.pool.let_rows_go();
        self.pool.sweep_blobs();
        self.report();
    }

    fn run(&self, key: &str) {
        self.pool.run(key);
        self.report();
        self.pace.sooner();
    }

    fn stop(&self, deadline: Instant) -> StopReport {
        let stopped = self.pool.stop(deadline);
        self.report();
        stopped
    }

    fn health(&self) -> Health {
        self.pool.health()
    }
}

/// The host of an https server: the machine served behind it, given once its pool is built, which
/// needs the server's mailboxes first.
#[derive(Clone, Default)]
pub(crate) struct Edge(pub(crate) Arc<OnceLock<Arc<dyn Serving>>>);

impl Edge {
    fn take(
        &self,
        events: Vec<LinkEvent>,
        judged: Option<(&str, &Judgement)>,
        partly: bool,
    ) -> InPart {
        match self.0.get() {
            Some(machine) => machine.take(events, judged, partly),
            None => Durability::NotDurable.into(),
        }
    }
}

impl ServerHost for Edge {
    fn deliver(&self, events: Vec<LinkEvent>) -> Durability {
        self.take(events, None, false).durability
    }

    fn deliver_member(
        &self,
        member: &str,
        events: Vec<LinkEvent>,
        judged: Judgement,
    ) -> Durability {
        self.take(events, Some((member, &judged)), false).durability
    }

    fn deliver_in_part(&self, events: Vec<LinkEvent>, member: Option<(&str, Judgement)>) -> InPart {
        let judged = member.as_ref().map(|(member, judged)| (*member, judged));
        self.take(events, judged, true)
    }
}

/// The host of a door of the `http_api` binding (SCE_MESH.md section 23.4): [`Edge`], and what the
/// door is of, for the lines it is told in.
pub(crate) struct ApiEdge {
    pub(crate) machine: &'static str,
    /// The client, by the name the machine answers it under.
    pub(crate) peer: String,
    pub(crate) edge: Edge,
}

/// What a request that failed on the server's side is told as, of the machine `machine`: the status
/// and the reason, and nothing the client sent.
fn failure_of(machine: &str, failed: &Failed) -> (Level, String) {
    match failed {
        Failed::Answered { status } => (
            Level::Warning,
            format!("{machine}: a request over HTTP was answered {status} by the machine"),
        ),
        Failed::Unsayable { reason } => (
            Level::Error,
            format!(
                "{machine}: a request over HTTP was answered 500, since the machine's answer is \
                 none HTTP can say: {reason}"
            ),
        ),
        Failed::Refused { reason } => (
            Level::Error,
            format!(
                "{machine}: a request over HTTP was answered 500, since no session of the machine \
                 can take it: {reason}"
            ),
        ),
    }
}

impl ApiHost for ApiEdge {
    fn deliver(&self, request: Vec<u8>) -> Durability {
        let events = vec![LinkEvent::Received(self.peer.clone(), request)];
        self.edge.take(events, None, false).durability
    }

    fn failed(&self, failed: Failed) {
        let (level, line) = failure_of(self.machine, &failed);
        observe::note(level, &line);
    }
}

/// How often a machine's time is kept, as its deployment declares it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Timing {
    /// `read_every_ms`: how long a journal or a queue the machine reads may go unread.
    pub(crate) read_every: Option<Duration>,
    /// `lease.renew_every_ms`: how long after its last renewal a lease is to be renewed.
    pub(crate) renew_every: Duration,
}

/// What a machine's time is kept for, each on a thread of its own: each waits for the store, for
/// session after session or for many at once, and what one waits for there holds up none of the
/// others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keeper {
    /// What came due, what expired, and the journals and the queues the machine reads.
    Clock,
    /// The leases. One runs out by the wall clock, and with it goes its session, so nothing that
    /// takes time is done before it is renewed.
    Leases,
    /// The sessions with nothing to do, saved and let go, and the rows no session has any more.
    Idle,
}

impl Keeper {
    pub(crate) const EVERY: [Keeper; 3] = [Keeper::Clock, Keeper::Leases, Keeper::Idle];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Keeper::Clock => "clock",
            Keeper::Leases => "leases",
            Keeper::Idle => "idle",
        }
    }

    /// Keep the time of `machine` until `pace` is stopped.
    pub(crate) fn keep(
        self,
        machine: &dyn Serving,
        pace: &Pace,
        clock: ServerClock,
        timing: Timing,
    ) {
        match self {
            Keeper::Clock => keep_time(machine, pace, clock, timing.read_every),
            Keeper::Leases => {
                while pace.rest(looks_every(timing.renew_every)) {
                    machine.renew_leases();
                }
            }
            Keeper::Idle => {
                while pace.rest(TICK_EVERY) {
                    machine.let_idle_go();
                }
            }
        }
    }
}

/// How often the leases are looked at when each is renewed every `renew_every`.
fn looks_every(renew_every: Duration) -> Duration {
    (renew_every / LOOKS).max(APART)
}

/// How long the clock rests after a pass that took `took`.
fn rest_after(took: Duration) -> Duration {
    (took * REST).clamp(APART, TICK_EVERY)
}

/// Keep the clock of `machine` until `pace` is stopped: what came due, what expired, and the
/// journals and the queues it reads, at most `read_every` apart.
fn keep_time(machine: &dyn Serving, pace: &Pace, clock: ServerClock, read_every: Option<Duration>) {
    let begun = Instant::now();
    let (mut earliest, mut latest) = (begun, begun);
    let mut ticked: Option<Instant> = None;
    let mut read_at = begun;
    while let Some(work) = pace.wait(earliest, latest) {
        let begun = Instant::now();
        let pass = work.pass;
        let tick = pass && ticked.is_none_or(|at| begun.duration_since(at) >= TICK_EVERY);
        if tick {
            ticked = Some(begun);
        }
        let read = read_every.is_some() && begun >= read_at;
        let more = machine.work(work, tick, read);
        let ended = Instant::now();
        if more {
            // The sessions the page named run first; what is past it is read at the next pass.
            read_at = ended;
        } else if read {
            read_at = begun + read_every.unwrap_or(TICK_EVERY);
        }
        if !pass && !more {
            continue;
        }
        earliest = ended + rest_after(ended - begun);
        let mut within = TICK_EVERY;
        if let Some(at) = machine.next_due_ms() {
            within = within.min(Duration::from_millis(at.saturating_sub(clock.wall_ms())));
        }
        if read_every.is_some() {
            within = within.min(read_at.saturating_duration_since(ended));
        }
        latest = earliest.max(ended + within);
    }
}

/// Run what the clock of `machine` hands `runs` until they are closed.
pub(crate) fn keep_running(machine: &dyn Serving, runs: &Runs) {
    while let Some(key) = runs.next() {
        machine.run(&key);
    }
}

/// Say what the stop of `name` saved and what it left unsaved, one line for each reason.
pub(crate) fn report_stop(name: &str, report: &StopReport) {
    observe::note(
        Level::Info,
        &format_args!("{name}: {} sessions saved", report.saved.len()),
    );
    for (reason, sessions) in unsaved_by_reason(report) {
        observe::note(
            Level::Warning,
            &format_args!("{name}: {sessions} sessions not saved: {reason}"),
        );
    }
}

/// How many sessions a stop left unsaved for each reason: one whose deadline passed, or whose store
/// was away, leaves every session it held for the same.
fn unsaved_by_reason(report: &StopReport) -> BTreeMap<&str, usize> {
    let mut unsaved = BTreeMap::new();
    for (_, reason) in &report.not_saved {
        *unsaved.entry(reason.as_str()).or_default() += 1;
    }
    unsaved
}

#[cfg(test)]
mod tests {
    use super::*;
    use sce_rust_mesh::endpoint::{EngineCall, MESH_PROCESSOR_TYPE};
    use sce_rust_mesh::generated::envelope::Envelope;
    use sce_rust_mesh::generated::pattern_kind::PatternKind;
    use sce_rust_mesh::generated::payload_codec::PayloadCodec;
    use sce_rust_mesh::inbound::Delivery;
    use sce_rust_mesh::peers::{Follows, Instances, KeyFrom, Machine, Peer, PeerLink, Sessions};
    use sce_rust_mesh::pool::{PoolConfig, PoolStores, SessionEndpoint, SessionMachine};
    use sce_rust_mesh::router::{PeerConfig, Responders};
    use sce_rust_runtime::json::{self, Value};
    use sce_rust_runtime::saved_state::{
        SavedAct, SavedHostSend, SavedInvokes, SavedSend, SavedState,
    };
    use sce_rust_session_store::{
        AcquireError, Due, Failure, Lease, LeaseError, MemoryStore, SessionStore, Stored, Tenure,
        Write, WriteError, Written,
    };
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Condvar, Mutex, PoisonError};
    use std::time::{SystemTime, UNIX_EPOCH};

    /// A line of a failed request names the machine, the status and the reason, and no more is told
    /// of it. Red if a machine's own `5xx` is told as an answer nobody could be given, or a request
    /// no session took as an answer of the machine's.
    #[test]
    fn a_request_that_failed_is_a_line_of_its_machine() {
        let (level, line) = failure_of("directory", &Failed::Answered { status: 507 });
        assert_eq!(level, Level::Warning);
        assert_eq!(
            line,
            "directory: a request over HTTP was answered 507 by the machine"
        );
        let (level, line) = failure_of(
            "directory",
            &Failed::Unsayable {
                reason: "its status is 99".to_string(),
            },
        );
        assert_eq!(level, Level::Error);
        assert!(
            line.starts_with("directory: ") && line.ends_with(": its status is 99"),
            "{line}"
        );
        let (level, line) = failure_of(
            "directory",
            &Failed::Refused {
                reason: "the checkpoint cannot be read".to_string(),
            },
        );
        assert_eq!(level, Level::Error);
        assert_eq!(
            line,
            "directory: a request over HTTP was answered 500, since no session of the machine can \
             take it: the checkpoint cannot be read"
        );
    }

    /// The one peer of the sessions these tests keep.
    const CLIENT: &str = "client";

    /// How the machines of these tests have their time kept.
    const TIMING: Timing = Timing {
        read_every: None,
        renew_every: Duration::from_millis(100),
    };

    /// Sessions that make a delayed send at each moment a request asks for, keyed by the `key` of
    /// what the client sends, and in memory for as long as a test lasts.
    const REMINDERS: Machine = Machine {
        name: "reminders",
        dedup_window: 64,
        gap_timeout_ms: 50,
        peers: &[Peer {
            name: CLIENT,
            config: PeerConfig {
                transport: "https",
                buffer: None,
                retry: None,
                stamp_sequence: false,
                delivery: Delivery {
                    dedup: true,
                    ordered: false,
                },
                responders: Responders::Named(&[CLIENT]),
                deadline_ms: None,
                reply_events: &[],
                causal: None,
            },
            link: PeerLink::WssAccept { keepalive_ms: None },
        }],
        open_peers: &[],
        instances: Instances::One,
        sessions: Some(Sessions {
            key_from: KeyFrom::Field("key"),
            max_key_bytes: 16,
            idle_ms: 600_000,
            max_live: 16,
            max_inbox: 16,
            commit_delay_us: 0,
            follows: Follows::NONE,
            position_from: None,
            observes: None,
            subscribable: &[],
            readable: &[],
        }),
    };

    /// Every send the sessions of a test made: its session, when it was due, and the operating
    /// system's wall clock as it was made, read apart from the clock the pool is given.
    type Made = Arc<Mutex<Vec<(String, u64, u64)>>>;

    fn made(made: &Made) -> Vec<(String, u64, u64)> {
        made.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn system_ms() -> u64 {
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("a wall clock set");
        u64::try_from(since.as_millis()).expect("a moment 64 bits count")
    }

    /// A session of [`REMINDERS`], as a generated machine is one to the pool: it makes what is due
    /// at the moment it is run at, and saves what is not with the moment it comes due.
    struct Reminding {
        key: String,
        waiting: Vec<u64>,
        made: Made,
    }

    impl SessionMachine for Reminding {
        fn run(&mut self, calls: Vec<EngineCall>, wall_now_ms: u64) -> bool {
            let mut stepped = !calls.is_empty();
            for call in calls {
                let EngineCall::Raise(event) = call else {
                    continue;
                };
                let data = json::parse(&event.metadata.data).unwrap_or(Value::Null);
                if let Some(Value::Array(after)) = data.member("after_ms") {
                    self.waiting
                        .extend(after.iter().filter_map(|after| match after {
                            Value::Number(digits) => {
                                digits.parse::<u64>().ok().map(|after| wall_now_ms + after)
                            }
                            _ => None,
                        }));
                }
            }
            let (due, waiting): (Vec<u64>, Vec<u64>) = std::mem::take(&mut self.waiting)
                .into_iter()
                .partition(|due| *due <= wall_now_ms);
            self.waiting = waiting;
            stepped |= !due.is_empty();
            let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
            made.extend(
                due.into_iter()
                    .map(|due| (self.key.clone(), due, system_ms())),
            );
            stepped
        }

        fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
            let mut dues = self.waiting.clone();
            dues.sort_unstable();
            Ok(SavedState {
                shape: "reminders".to_string(),
                configuration: vec!["open".to_string()],
                current: "open".to_string(),
                variables: Vec::new(),
                history: Vec::new(),
                pending: dues
                    .into_iter()
                    .map(|due| SavedSend {
                        due,
                        act: SavedAct::Host(SavedHostSend {
                            processor_type: MESH_PROCESSOR_TYPE.to_string(),
                            event: "reminded".to_string(),
                            target: format!("#{CLIENT}"),
                            send_id: format!("reminder-{due}"),
                            ..SavedHostSend::default()
                        }),
                    })
                    .collect(),
                invokes: SavedInvokes::Resumed(Vec::new()),
                session_id: format!("reminders-{}", self.key),
                incarnation: None,
                invoke_starts: Vec::new(),
                host_invokes: Vec::new(),
                host_invoke_starts: Vec::new(),
                host_invoke_token: 0,
                auto_send_seq: 0,
                external: Vec::new(),
                links: Vec::new(),
                revisions: Vec::new(),
                features: None,
            })
        }

        fn finished(&self) -> bool {
            false
        }
    }

    struct Reminders(Made);

    impl SessionFactory<Outgoing, ServerClock> for Reminders {
        type Machine = Reminding;

        fn start(
            &self,
            tenure: &Arc<Tenure>,
            _endpoint: &SessionEndpoint<Outgoing, ServerClock>,
            _wall_now_ms: u64,
        ) -> Result<Reminding, String> {
            Ok(Reminding {
                key: tenure.key().to_string(),
                waiting: Vec::new(),
                made: Arc::clone(&self.0),
            })
        }

        fn restore(
            &self,
            tenure: &Arc<Tenure>,
            state: &SavedState,
            _endpoint: &SessionEndpoint<Outgoing, ServerClock>,
            _wall_now_ms: u64,
        ) -> Result<Reminding, String> {
            Ok(Reminding {
                key: tenure.key().to_string(),
                waiting: state.pending.iter().map(|send| send.due).collect(),
                made: Arc::clone(&self.0),
            })
        }
    }

    /// The pool of [`REMINDERS`] a server keeps in `store`, on the clock a server gives it.
    fn kept(store: Arc<impl SessionStore + 'static>, made: &Made) -> Kept<Reminders> {
        let pool = Pool::new(
            REMINDERS,
            PoolConfig {
                owner: "a".to_string(),
                lease_ttl_ms: 60_000,
                renew_every_ms: 20_000,
            },
            Reminders(Arc::clone(made)),
            PoolStores::of(store),
            Outgoing {
                ways: Vec::new(),
                #[cfg(feature = "failpoints")]
                watched: None,
            },
            ServerClock::new(),
            sce_rust_metrics::none(),
        )
        .expect("a pooled machine");
        Kept {
            name: REMINDERS.name,
            pool,
            pace: Arc::default(),
            runs: Arc::default(),
            #[cfg(feature = "failpoints")]
            watched: None,
        }
    }

    /// The exchange in which the client asks the session `key` for a send in each of `after_ms`.
    fn asked(key: &str, after_ms: &[u64], n: u8) -> Vec<LinkEvent> {
        let after: Vec<String> = after_ms.iter().map(u64::to_string).collect();
        let data = format!(r#"{{"key":"{key}","after_ms":[{}]}}"#, after.join(","));
        let bytes = Envelope {
            id: (&[n; 16]).into(),
            source: CLIENT.try_into().expect("a peer name within its bound"),
            event_type: "remind".try_into().expect("an event within its bound"),
            pattern: PatternKind::FireForget,
            datacontenttype: PayloadCodec::Json,
            data: data.as_bytes().try_into().expect("data within its bound"),
            ..Envelope::new()
        }
        .encode_to_vec();
        vec![
            LinkEvent::Ready(CLIENT.to_string()),
            LinkEvent::Received(CLIENT.to_string(), bytes),
        ]
    }

    /// A send leaves its session no earlier than the wall clock reaches its due: by the clock and
    /// the threads a server keeps its sessions with, for a session in memory and for one the store
    /// alone holds, saved by a server that stopped while the send waited. The moment is read of the
    /// operating system as the send is made, so what is held is the time that passed and not the
    /// time the session was told. Red if the clock a pool is given runs ahead of the system's, or
    /// counts from another origin.
    #[test]
    fn a_delayed_send_never_leaves_before_it_is_due() {
        let (store, sends) = (MemoryStore::new(), Made::default());

        // Nothing keeps this pool's time: what waits is left to the next one.
        let first = kept(Arc::new(store.clone()), &sends);
        let across = first
            .take(asked("across", &[40], 1), None, false)
            .durability;
        let stopped = first.stop(Instant::now() + Duration::from_secs(30));

        let second = kept(Arc::new(store.clone()), &sends);
        let live = std::thread::scope(|scope| {
            for keeper in Keeper::EVERY {
                let second = &second;
                scope.spawn(move || {
                    keeper.keep(second, &second.pace, ServerClock::new(), TIMING);
                });
            }
            scope.spawn(|| keep_running(&second, &second.runs));
            let live = second
                .take(asked("live", &[0, 1, 30, 31, 90, 250], 2), None, false)
                .durability;
            // Judged once the threads have ended: a panic here would wait for them for ever.
            let until = Instant::now() + Duration::from_secs(60);
            while made(&sends).len() < 7 && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            second.pace.stop();
            second.runs.close();
            live
        });

        assert_eq!((across, live), (Durability::Now, Durability::Now));
        assert_eq!(stopped.saved, ["across"], "{:?}", stopped.not_saved);
        let sends = made(&sends);
        for (key, due, at) in &sends {
            assert!(at >= due, "{key} made at {at} a send due at {due}");
        }
        let of = |key: &str| sends.iter().filter(|(of, ..)| of == key).count();
        assert_eq!((of("across"), of("live")), (1, 6), "{sends:?}");
    }

    /// A stop that left many sessions unsaved for one reason is told of with one line. Red while each
    /// session is one.
    #[test]
    fn what_a_stop_left_unsaved_is_counted_by_its_reason() {
        let not_saved = [("a", "late"), ("b", "refused"), ("c", "late")]
            .map(|(key, reason)| (key.to_string(), reason.to_string()));
        let report = StopReport {
            saved: vec!["d".to_string()],
            not_saved: not_saved.to_vec(),
        };
        let counted: Vec<(&str, usize)> = unsaved_by_reason(&report).into_iter().collect();
        assert_eq!(counted, [("late", 2), ("refused", 1)]);
    }

    /// A store in memory that a test takes away: each call a session's run writes by then fails, as
    /// one does that waited its whole bound, and is counted.
    #[derive(Default)]
    struct Leaving {
        inner: MemoryStore,
        away: AtomicBool,
        waited: AtomicUsize,
    }

    impl Leaving {
        fn answers(&self) -> Result<(), Failure> {
            if !self.away.load(Ordering::SeqCst) {
                return Ok(());
            }
            self.waited.fetch_add(1, Ordering::SeqCst);
            Err(Failure::new("it did not answer within its bound"))
        }
    }

    impl SessionStore for Leaving {
        fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
            SessionStore::get(&self.inner, key)
        }

        fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
            self.answers()?;
            self.inner.write(key, write)
        }

        fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
            self.inner.due_before(ms, limit)
        }

        fn indexed_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
            self.inner.indexed_after(after, limit)
        }

        fn acquire(
            &self,
            key: &str,
            owner: &str,
            ttl_ms: u64,
            now_ms: u64,
        ) -> Result<Lease, AcquireError> {
            self.answers()?;
            self.inner.acquire(key, owner, ttl_ms, now_ms)
        }

        fn renew(
            &self,
            key: &str,
            fence: u64,
            ttl_ms: u64,
            now_ms: u64,
        ) -> Result<Lease, LeaseError> {
            self.answers()?;
            self.inner.renew(key, fence, ttl_ms, now_ms)
        }

        fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
            self.answers()?;
            self.inner.release(key, fence)
        }
    }

    /// An exchange waits for a store that is away once, however many sessions its envelopes are
    /// for (docs/adr/0248, D4): what is behind the envelope that waited is not taken in, and the
    /// client, told that nothing is kept, carries all of it again. Each session then has each
    /// envelope once. The sessions an exchange has to run beside are left, past the first that
    /// waited, to the threads that run what the clock hands out.
    ///
    /// Red while an exchange goes on past the first that waited: it waits three times for three
    /// sessions the store does not hold yet, and for three in memory.
    #[test]
    fn an_exchange_waits_once_for_a_store_that_is_away() {
        let (store, sends) = (Arc::new(Leaving::default()), Made::default());
        let kept = kept(Arc::clone(&store), &sends);
        let ready = || LinkEvent::Ready(CLIENT.to_string());
        // An envelope for each of three sessions, each of which makes a send of it at once.
        let for_each = |n: u8| -> Vec<LinkEvent> {
            (n..)
                .zip(["a", "b", "c"])
                .flat_map(|(n, key)| asked(key, &[0], n))
                .filter(|event| matches!(event, LinkEvent::Received(..)))
                .collect()
        };
        let take = |events: Vec<LinkEvent>| {
            let before = store.waited.load(Ordering::SeqCst);
            let durability = kept.take(events, None, true).durability;
            (store.waited.load(Ordering::SeqCst) - before, durability)
        };
        let made_by_each = || {
            let sends = made(&sends);
            ["a", "b", "c"].map(|key| sends.iter().filter(|(of, ..)| of == key).count())
        };
        let go = |away: bool| store.away.store(away, Ordering::SeqCst);
        assert_eq!(take(vec![ready()]), (0, Durability::Now));

        go(true);
        assert_eq!(take(for_each(1)), (1, Durability::NotDurable), "no lease");
        assert_eq!(made_by_each(), [0, 0, 0]);
        go(false);
        assert_eq!(take(for_each(1)), (0, Durability::Now));
        assert_eq!(made_by_each(), [1, 1, 1]);

        go(true);
        assert_eq!(take(for_each(4)), (1, Durability::NotDurable), "not saved");
        assert_eq!(made_by_each(), [2, 1, 1], "nothing behind it is taken in");
        assert!(kept.runs.taken());
        // Each session is told that the client is there, and the first has work to save.
        let mut again = for_each(4);
        again.insert(0, ready());
        assert_eq!(take(again), (1, Durability::NotDurable));
        assert_eq!(
            [kept.runs.next(), kept.runs.next()],
            [Some("b".to_string()), Some("c".to_string())]
        );
        assert!(kept.runs.taken());

        go(false);
        assert_eq!(take(for_each(4)), (0, Durability::Now));
        assert_eq!(made_by_each(), [2, 2, 2], "each envelope was taken in once");
    }

    /// A session another process serves keeps none of what else its exchange carried from being
    /// acknowledged to a client that goes on without some of it (docs/adr/0248, D5), and all of it
    /// from one that does not. Red if the host does not say which envelope was not taken in.
    #[test]
    fn a_session_served_elsewhere_is_named_to_a_client_that_goes_on_without_it() {
        let (store, sends) = (MemoryStore::new(), Made::default());
        let kept = kept(Arc::new(store.clone()), &sends);
        store
            .acquire("a", "another", 600_000, system_ms())
            .expect("a key no process holds");
        let carried = || {
            [
                asked("b", &[0], 1),
                asked("a", &[0], 2),
                asked("c", &[0], 3),
            ]
            .concat()
        };

        assert_eq!(
            kept.take(carried(), None, true),
            InPart {
                durability: Durability::Now,
                untaken: vec![1],
            }
        );
        assert_eq!(
            kept.take(carried(), None, false),
            Durability::NotDurable.into()
        );
        let mut made: Vec<String> = made(&sends).into_iter().map(|(of, ..)| of).collect();
        made.sort_unstable();
        assert_eq!(made, ["b", "c"], "what was taken in was, once");
    }

    /// A machine one of whose keepers finds work it does not come back from until it is let go, as
    /// with a store that takes its time, or many sessions to write to it for.
    struct HeldUp {
        held: Keeper,
        done: Mutex<Done>,
        changed: Condvar,
    }

    #[derive(Default)]
    struct Done {
        /// Each keeper that did its work, as often as it did.
        by: Vec<Keeper>,
        let_go: bool,
    }

    impl HeldUp {
        fn works(&self, keeper: Keeper) {
            let mut done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
            done.by.push(keeper);
            self.changed.notify_all();
            while keeper == self.held && !done.let_go {
                done = self
                    .changed
                    .wait(done)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        }
    }

    impl Serving for HeldUp {
        fn take(&self, _: Vec<LinkEvent>, _: Option<(&str, &Judgement)>, _: bool) -> InPart {
            Durability::Now.into()
        }

        fn work(&self, _: Work, _: bool, _: bool) -> bool {
            self.works(Keeper::Clock);
            false
        }

        fn next_due_ms(&self) -> Option<u64> {
            None
        }

        fn renew_leases(&self) {
            self.works(Keeper::Leases);
        }

        fn let_idle_go(&self) {
            self.works(Keeper::Idle);
        }

        fn run(&self, _: &str) {}

        fn stop(&self, _: Instant) -> StopReport {
            StopReport::default()
        }

        fn health(&self) -> Health {
            Health {
                accepting: true,
                stopping: false,
                store_reachable: true,
            }
        }
    }

    /// Whichever of a machine's keepers its store holds up, the others go on. Red if two of them
    /// share a thread: a lease would run out while sessions are saved, and its session with it, or
    /// what came due would wait for them.
    #[test]
    fn what_holds_one_keeper_up_holds_up_none_of_the_others() {
        for held in Keeper::EVERY {
            let machine = HeldUp {
                held,
                done: Mutex::default(),
                changed: Condvar::new(),
            };
            let pace = Pace::default();
            let went_on = |done: &Done| {
                Keeper::EVERY
                    .into_iter()
                    .filter(|keeper| *keeper != held)
                    .all(|keeper| done.by.iter().filter(|by| **by == keeper).count() > 2)
                    && done.by.contains(&held)
            };
            let done = std::thread::scope(|scope| {
                for keeper in Keeper::EVERY {
                    let (machine, pace) = (&machine, &pace);
                    scope.spawn(move || keeper.keep(machine, pace, ServerClock::new(), TIMING));
                }
                let done = machine.done.lock().unwrap_or_else(PoisonError::into_inner);
                let (mut done, _) = machine
                    .changed
                    .wait_timeout_while(done, Duration::from_secs(60), |done| !went_on(done))
                    .unwrap_or_else(PoisonError::into_inner);
                // Judged once the threads have ended: a panic here would wait for them for ever.
                done.let_go = true;
                let judged = went_on(&done);
                drop(done);
                machine.changed.notify_all();
                pace.stop();
                judged
            });
            assert!(done, "held up: {held:?}");
        }
    }

    /// Red if the clock's rest grows with a pass its store held up, or a lease is looked at no more
    /// often than it is to be renewed: either would let a lease or a send wait for as long again.
    #[test]
    fn a_long_pass_puts_nothing_off_for_longer_than_a_tick() {
        let ms = Duration::from_millis;
        assert_eq!(rest_after(Duration::ZERO), APART);
        assert_eq!(rest_after(ms(10)), ms(40));
        assert_eq!(rest_after(ms(2_000)), TICK_EVERY);
        assert_eq!(looks_every(ms(500)), ms(50));
        assert_eq!(looks_every(ms(10)), APART);
    }
}
