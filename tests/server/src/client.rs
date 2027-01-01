// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The client of a server a scenario runs: the library's own https client
//! ([`HttpsClient`], SCE_MESH.md section 22), which posts what the scenario sends and polls what the
//! server holds for it, over the road a scenario may make worse.
//!
//! The scenario writes each envelope itself ([`crate::wire`]) and reads each it is handed, so that
//! it can send the very bytes of a request again. What the binding does in between is the
//! library's: the numbers of the mailbox, the acknowledgement that covers what the client was
//! handed, the exchange carried again after a failure.
//!
//! The road (`Road`) is the client's transport port. It reaches the address the server took in its
//! present life in place of the declared one, and nothing while the server has none, so one client
//! goes on across the lives of a server that is killed. With [`Faults`] it loses responses and has
//! the client go away, as a machine that sleeps or changes networks does.

use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use sce_rust_mesh::endpoint::Transport;
use sce_rust_mesh::https::adapter::{AdapterSettings, HyperTransport, ProxyPolicy};
use sce_rust_mesh::https::client::{ClientSettings, HttpsClient, HttpsClientTransport};
use sce_rust_mesh::https::{
    Credential, HttpsFailure, HttpsRequest, HttpsResponse, HttpsTransport, EPOCH_HEADER,
};
use sce_rust_mesh::link::LinkEvent;
use sce_rust_mesh::reconnect::Backoff;
use sce_rust_server::declaration::{Accepts, HttpsAuthenticator};
use sce_rust_server::Declaration;

use crate::clock::wall_ms;
use crate::draw::Draw;
use crate::protocol::Report;
use crate::wire::Speaker;

/// How long a poll asks the server to hold it while it has nothing for the client.
const HOLD: Duration = Duration::from_millis(200);

/// The waits between a failed exchange and the next: short, so that a client is back soon after
/// its server is.
const BACKOFF: Backoff = Backoff {
    initial: Duration::from_millis(20),
    max: Duration::from_millis(100),
    factor: 2,
    jitter: false,
};

/// The installation secret the client proves its name with (SCE_MESH.md section 22.5), one for
/// every client of the suite: a server pins the name to it at the first exchange, and every life of
/// every server of one store then knows the client by it.
const SECRET: [u8; 32] = [0x5c; 32];

/// A report and the wall-clock moment it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reported {
    pub at_ms: u64,
    pub report: Report,
}

/// How a road fails the client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Faults {
    /// What the draws below come from.
    pub seed: u64,
    /// How often, in a hundred, the client goes away at an exchange, and for how long, in
    /// milliseconds: until it is back, every exchange fails.
    pub absent_percent: u64,
    pub absent_ms: (u64, u64),
    /// How often, in a hundred, a response that carries envelopes is lost before the client takes
    /// it in.
    pub lost_percent: u64,
}

/// A client whose road fails it: how, and what it met so far.
///
/// The first of each is not left to the draw: the first response that carries envelopes is lost,
/// and the client goes away at its first exchange after it took something in. A campaign is then
/// sure to ask of the outbox what a client that never misses an exchange would not, however many
/// exchanges the clock gave it and whatever its seed drew; the draw adds the rest.
#[derive(Debug)]
struct Failing {
    faults: Faults,
    draw: Draw,
    /// Whether a response that carried envelopes reached the client.
    took: bool,
    /// Until when the client is away.
    absent_until: Option<Instant>,
    /// How many responses were lost, and how many times the client went away.
    lost: u64,
    absences: u64,
}

impl Failing {
    fn new(faults: Faults) -> Self {
        Failing {
            draw: Draw::new(faults.seed),
            faults,
            took: false,
            absent_until: None,
            lost: 0,
            absences: 0,
        }
    }

    /// Whether the client is away at `now`, when it would begin an exchange: it still is, or it
    /// goes away here, at the first exchange after it took something in, since it has not been away
    /// yet, and after that as the draw decides.
    fn away(&mut self, now: Instant) -> bool {
        if self.absent_until.is_some_and(|until| now < until) {
            return true;
        }
        let goes =
            (self.absences == 0 && self.took) || self.draw.chance(self.faults.absent_percent);
        if goes {
            let (least, most) = self.faults.absent_ms;
            let span = Duration::from_millis(self.draw.between(least, most));
            self.absent_until = Some(now + span);
            self.absences += 1;
        }
        goes
    }

    /// Whether a response that carries envelopes is lost before the client takes it in: the first
    /// is, since none has been lost yet, and after it as the draw decides.
    fn loses(&mut self) -> bool {
        let loses = self.lost == 0 || self.draw.chance(self.faults.lost_percent);
        if loses {
            self.lost += 1;
        } else {
            self.took = true;
        }
        loses
    }
}

/// Where a road leads, and what the client met on it.
#[derive(Default)]
struct Way {
    /// The address the server took, while it lives.
    to: Option<SocketAddr>,
    failing: Option<Failing>,
    /// The next response that carries envelopes is lost, and how many were.
    lose_next: bool,
    lost: u64,
    /// Every incarnation the responses the client took in were numbered in.
    epochs: BTreeSet<String>,
}

impl Way {
    /// Whether a response that carries envelopes is lost on it.
    fn loses(&mut self) -> bool {
        let loses = std::mem::take(&mut self.lose_next)
            || self.failing.as_mut().is_some_and(Failing::loses);
        if loses {
            self.lost += 1;
        }
        loses
    }
}

/// The client's transport port. See the module documentation.
struct Road {
    /// The base the client posts to, which stands for the server whatever address it took.
    base: String,
    carrier: HyperTransport,
    way: Mutex<Way>,
}

impl Road {
    fn way(&self) -> MutexGuard<'_, Way> {
        self.way.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Where an exchange begun at `now` goes; `None` for one that reaches nothing.
    fn sets_out(&self, now: Instant) -> Option<SocketAddr> {
        let mut way = self.way();
        let to = way.to?;
        if way
            .failing
            .as_mut()
            .is_some_and(|failing| failing.away(now))
        {
            return None;
        }
        Some(to)
    }

    /// Whether the client is handed `response`.
    fn arrives(&self, response: &HttpsResponse) -> bool {
        let mut way = self.way();
        let carries = response.status == 200 && !response.body.is_empty();
        if carries && way.loses() {
            return false;
        }
        if response.status == 200 {
            if let Some(epoch) = response.header(EPOCH_HEADER) {
                way.epochs.insert(epoch.to_string());
            }
        }
        true
    }
}

impl HttpsTransport for Road {
    fn exchange(&self, request: HttpsRequest) -> Result<HttpsResponse, HttpsFailure> {
        let to = self.sets_out(Instant::now()).ok_or(HttpsFailure::Connect)?;
        let path = request.url.strip_prefix(&self.base).ok_or_else(|| {
            HttpsFailure::Other(format!("{} is not under {}", request.url, self.base))
        })?;
        let url = format!("http://{to}{path}");
        let response = self.carrier.exchange(HttpsRequest { url, ..request })?;
        if self.arrives(&response) {
            Ok(response)
        } else {
            Err(HttpsFailure::Other("the response was lost".to_string()))
        }
    }
}

/// What a client met on its road: how many responses that carried envelopes were lost, how many
/// times it went away, and in how many incarnations its mailbox numbered what it took in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Met {
    pub lost: u64,
    pub absences: u64,
    pub incarnations: u64,
}

/// The address the suite's client asks the server `declared` on: the first it takes for the https
/// binding under the authenticator that client proves its name by, `install`. `None` for a server
/// that has none: only other systems' clients ask it ([`crate::api`]), or instances a scenario
/// speaks for.
pub(crate) fn asked_on(declared: &'static Declaration) -> Option<&'static str> {
    declared
        .listeners
        .iter()
        .find(|listener| {
            matches!(
                listener.accepts,
                Accepts::Https {
                    authenticator: HttpsAuthenticator::Install,
                    ..
                }
            )
        })
        .map(|listener| listener.listen)
}

/// The client of one server. See the module documentation.
pub struct Client {
    /// The name the client knows its server by.
    server: &'static str,
    /// `None` for a server that takes no https binding: the client is then only where what the
    /// server's process says is read from.
    bound: Option<Bound>,
    sink: Sender<Reported>,
    reports: Receiver<Reported>,
}

/// The https binding of a client, and the road it goes by.
struct Bound {
    road: Arc<Road>,
    binding: HttpsClient,
    out: HttpsClientTransport,
}

impl Bound {
    /// The binding of the client `speaker` of the server `name`, which it asks on the address
    /// `listen`, over a road that fails it as `faults` say. What it is handed is told to `told`.
    fn new(
        name: &'static str,
        listen: &'static str,
        speaker: Speaker,
        faults: Option<Faults>,
        told: Sender<Reported>,
    ) -> Bound {
        let base = format!("http://{listen}");
        let carrier = HyperTransport::new(
            AdapterSettings {
                proxy: ProxyPolicy::Direct,
                ..AdapterSettings::default()
            },
            sce_rust_tls::default_provider(),
        )
        .expect("the client's transport");
        let road = Arc::new(Road {
            base: base.clone(),
            carrier,
            way: Mutex::new(Way {
                failing: faults.map(Failing::new),
                ..Way::default()
            }),
        });
        let settings = ClientSettings {
            hold: HOLD,
            backoff: BACKOFF,
            instance: speaker.instance.map(str::to_string),
            ..ClientSettings::new(base, speaker.machine, name, Credential::Install(SECRET))
        };
        let port: Arc<dyn HttpsTransport> = road.clone();
        let binding = HttpsClient::start(settings, port, move |event| {
            if let Some(report) = heard(event) {
                // A scenario that stopped listening has ended.
                let _ = told.send(Reported {
                    at_ms: wall_ms(),
                    report,
                });
            }
        })
        .expect("the client's binding");
        Bound {
            road,
            out: binding.transport(),
            binding,
        }
    }
}

impl Client {
    /// The client `speaker` of the server `declared`, which it asks on the first address the server
    /// takes for the https binding, over a road that fails it as `faults` say, or that fails it only
    /// while the server has no address.
    pub fn new(declared: &'static Declaration, speaker: Speaker, faults: Option<Faults>) -> Client {
        let (sink, reports) = mpsc::channel();
        Client {
            server: declared.name,
            bound: asked_on(declared)
                .map(|listen| Bound::new(declared.name, listen, speaker, faults, sink.clone())),
            sink,
            reports,
        }
    }

    /// Replace the binding with one that holds nothing: nothing an earlier `send` left to be
    /// carried, and nothing to be carried again because its server did not take it in
    /// (docs/adr/0248, D5). It goes by the same road, and what it is handed is told where the old
    /// one told it. What the old one gives up is told as [`Report::Unsent`].
    pub(crate) fn begin_anew(&mut self, declared: &'static Declaration, speaker: Speaker) {
        let Some(old) = self.bound.take() else {
            return;
        };
        let way = std::mem::take(&mut *old.road.way());
        old.binding.stop();
        self.bound = asked_on(declared).map(|listen| {
            let bound = Bound::new(declared.name, listen, speaker, None, self.sink.clone());
            *bound.road.way() = way;
            bound
        });
    }

    /// Send the server `envelope`. Never blocks: the binding's own thread carries it, and an
    /// exchange that failed is told as [`Report::Unsent`].
    pub fn send(&self, envelope: &[u8]) {
        let sent = match &self.bound {
            Some(bound) => bound
                .out
                .clone()
                .transmit(self.server, envelope)
                .map_err(|failure| format!("{failure:?}")),
            None => Err("the server takes no https binding".to_string()),
        };
        if let Err(why) = sent {
            self.tell(Report::Error(format!(
                "the client's binding took no envelope: {why}"
            )));
        }
    }

    /// The next report, waiting at most `wait` for it.
    pub fn report_within(&self, wait: Duration) -> Option<Reported> {
        self.reports.recv_timeout(wait).ok()
    }

    /// What was reported and not read yet.
    pub fn unread(&self) -> Vec<Reported> {
        self.reports.try_iter().collect()
    }

    /// What the client met on its road so far.
    pub fn met(&self) -> Met {
        let Some(bound) = &self.bound else {
            return Met::default();
        };
        let way = bound.road.way();
        Met {
            lost: way.lost,
            absences: way.failing.as_ref().map_or(0, |failing| failing.absences),
            incarnations: way.epochs.len() as u64,
        }
    }

    /// Lose the next response that carries envelopes on its way to the client, which takes none of
    /// them in and acknowledges none, and polls again.
    pub fn lose_next(&self) {
        if let Some(bound) = &self.bound {
            bound.road.way().lose_next = true;
        }
    }

    /// Stop the client, once the exchanges it has in flight end, and answer what was reported and
    /// not read yet.
    pub fn stop(self) -> Vec<Reported> {
        let Client { bound, reports, .. } = self;
        if let Some(bound) = bound {
            bound.binding.stop();
        }
        reports.try_iter().collect()
    }

    /// The server took `to`: from here on the client's exchanges reach it.
    pub(crate) fn reach(&self, to: SocketAddr) {
        if let Some(bound) = &self.bound {
            bound.road.way().to = Some(to);
        }
    }

    /// The server is about to end: no exchange is begun from here on.
    pub(crate) fn part(&self) {
        if let Some(bound) = &self.bound {
            bound.road.way().to = None;
        }
    }

    /// Where what the server's process says is told, beside what the binding hands the client.
    pub(crate) fn sink(&self) -> Sender<Reported> {
        self.sink.clone()
    }

    pub(crate) fn tell(&self, report: Report) {
        // The receiver is this client's own, so the report is always taken.
        let _ = self.sink.send(Reported {
            at_ms: wall_ms(),
            report,
        });
    }
}

/// What a scenario is told of `event`, or `None` for the binding's own business: a readiness, an
/// interruption, a mailbox that numbers anew.
fn heard(event: LinkEvent) -> Option<Report> {
    match event {
        LinkEvent::Received(_, bytes) => Some(Report::Sent(bytes)),
        LinkEvent::Unsent(_, bytes, _) => Some(Report::Unsent(bytes)),
        LinkEvent::Refused(_, _, _, status) => Some(Report::Error(format!(
            "the server refused an exchange for good: HTTP {status}"
        ))),
        LinkEvent::Ready(_)
        | LinkEvent::Lost(..)
        | LinkEvent::Interrupted(..)
        | LinkEvent::Restarted(_) => None,
        other => Some(Report::Error(format!(
            "the client's binding was told what no server of the suite says: {other:?}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failing(absent_percent: u64, lost_percent: u64) -> Failing {
        Failing::new(Faults {
            seed: 1,
            absent_percent,
            absent_ms: (150, 900),
            lost_percent,
        })
    }

    /// A client goes away at its first exchange after it took something in, whatever its chance,
    /// and never before it took anything in unless the draw says so; and once away it stays away
    /// for its span.
    #[test]
    fn a_client_goes_away_once_it_took_something_in_whatever_the_draw() {
        let now = Instant::now();
        let mut away = failing(0, 0);
        assert!(!away.away(now), "nothing taken in, no chance");

        away.took = true;
        assert!(away.away(now), "taken in, never away yet");
        assert!(away.away(now + Duration::from_millis(149)), "still away");
        assert_eq!(away.absences, 1, "one absence, however often it is asked");

        assert!(
            !away.away(now + Duration::from_millis(901)),
            "back, away once, no chance"
        );
        assert!(failing(100, 0).away(now), "a chance of all");
    }

    /// The first response that carries envelopes is lost, whatever the chance; after it only the
    /// draw loses one.
    #[test]
    fn the_first_response_is_lost_whatever_the_draw() {
        let mut losing = failing(0, 0);
        assert!(losing.loses(), "none lost yet");
        assert!(!losing.took, "what was lost was not taken in");
        assert!(!losing.loses(), "one lost, no chance");
        assert!(losing.took);
        assert_eq!(losing.lost, 1);

        let mut certain = failing(0, 100);
        certain.lost = 1;
        assert!(certain.loses(), "a chance of all");
    }

    /// A scenario that asks for one response to be lost loses one, on a road that fails in nothing
    /// else.
    #[test]
    fn one_response_is_lost_when_a_scenario_asks_for_it() {
        let mut way = Way::default();
        assert!(!way.loses(), "nothing asked");
        way.lose_next = true;
        assert!(way.loses());
        assert!(!way.loses(), "one was asked for");
        assert_eq!(way.lost, 1);
    }

    /// What the binding tells of itself is no report, and an envelope of either direction is.
    #[test]
    fn a_scenario_hears_the_envelopes_and_not_the_binding() {
        let peer = || "cloud".to_string();
        assert_eq!(
            heard(LinkEvent::Received(peer(), vec![1])),
            Some(Report::Sent(vec![1]))
        );
        assert_eq!(heard(LinkEvent::Restarted(peer())), None);
        assert_eq!(
            heard(LinkEvent::Refused(peer(), vec![1], Default::default(), 403)),
            Some(Report::Error(
                "the server refused an exchange for good: HTTP 403".to_string()
            ))
        );
    }
}
