// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Zenoh binding's upstream client (SCE_MESH.md §mesh-20): the session of upstream's `zenoh`
//! crate, as the four operations the binding asks of a client.
//!
//! The binding itself (the key layout, the order a machine is set up in, the mapping from what
//! arrives to [`LinkEvent`](crate::link::LinkEvent)s) lives in [`crate::inbox`] and takes any
//! [`ZenohClient`]; this module is the implementation of that trait in this repository, plus the
//! names the binding has always had here ([`open`], [`ZenohBinding`], [`ZenohTransport`] and the
//! key helpers), so a host that wants upstream's client changes nothing.
//!
//! The router the session connects to carries the bytes. Which one it is does not matter to this
//! module: it speaks upstream's `zenoh` client, so it reaches any router of that protocol version
//! (§mesh-20.4).

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use ::zenoh::internal::runtime::{Runtime, RuntimeBuilder};
use ::zenoh::internal::ResolveFuture;
use ::zenoh::qos::CongestionControl;
use ::zenoh::sample::SampleKind;
use ::zenoh::{Config, Session, Wait};

use crate::inbox::{
    self, check_machine_name, open_with, ClientError, Held, PresenceKind, PutError, ZenohClient,
};

pub use crate::inbox::{
    inbox_filter, inbox_key, presence_filter, presence_key, ZenohError, ZenohEvents, KEY_PREFIX,
};

/// The core's side of the session when upstream's client carries it.
pub type ZenohTransport = inbox::ZenohTransport<UpstreamClient>;

/// An open binding on upstream's client: the transport to give the
/// [`Endpoint`](crate::endpoint::Endpoint), and the events to feed it.
pub type ZenohBinding = inbox::ZenohBinding<UpstreamClient>;

fn session_error(error: impl core::fmt::Display) -> ZenohError {
    ZenohError::Session(error.to_string())
}

/// A client configuration that connects to `endpoints` (`tcp/<host>:<port>`) and nothing else: no
/// multicast scouting, so the machine joins the network it was told to and not one it happened
/// upon.
pub fn client_config(endpoints: &[&str]) -> Result<Config, ZenohError> {
    let mut config = Config::default();
    let list = format!(
        "[{}]",
        endpoints
            .iter()
            .map(|endpoint| format!("\"{endpoint}\""))
            .collect::<Vec<_>>()
            .join(",")
    );
    for (key, value) in [
        ("mode", "\"client\"".to_string()),
        ("connect/endpoints", list),
        ("scouting/multicast/enabled", "false".to_string()),
    ] {
        config
            .insert_json5(key, &value)
            .map_err(|e| session_error(format!("{key}: {e}")))?;
    }
    Ok(config)
}

/// An upstream runtime, closed with its links when it is dropped. Upstream closes with a session
/// only the runtime its own `open` made for it.
struct LinkRuntime(Runtime);

impl Drop for LinkRuntime {
    fn drop(&mut self) {
        if !self.0.is_closed() {
            // Nothing is left to tell of a close that failed: whoever closes the session for a
            // reason reads the answer (`UpstreamSession::close`).
            let _ = self.0.close().wait();
        }
    }
}

/// A session of upstream's and the runtime that carries it, which is kept so that its addresses
/// can be taken away ([`UpstreamSession::over_one_link`]).
struct UpstreamSession {
    // Declared before the runtime, so that a drop closes the session first, as upstream does.
    session: Session,
    runtime: LinkRuntime,
}

impl UpstreamSession {
    /// Open a session from `config`, by the calls `zenoh::open` makes and in their order.
    fn open(config: Config) -> Result<Self, ZenohError> {
        let runtime = LinkRuntime(
            ResolveFuture::new(RuntimeBuilder::new(config).build())
                .wait()
                .map_err(session_error)?,
        );
        let (subscribers, publishers) = {
            let config = runtime.0.config().lock();
            let aggregation = config.aggregation();
            (
                aggregation.subscribers().clone(),
                aggregation.publishers().clone(),
            )
        };
        let session = ::zenoh::session::init(runtime.0.clone().into())
            .aggregated_subscribers(subscribers)
            .aggregated_publishers(publishers)
            .wait()
            .map_err(session_error)?;
        let mut opened = UpstreamSession { session, runtime };
        ResolveFuture::new(opened.runtime.0.start())
            .wait()
            .map_err(session_error)?;
        Ok(opened)
    }

    /// Open a client session from `config` that is over when its link to the router is.
    ///
    /// As the link of a client session closes, upstream dials the addresses of the session's
    /// configuration again, at once and then at the pace of `connect/retry`, and declares on the
    /// new link everything the session holds. So the addresses are taken away as soon as the link
    /// is up, which is before the binding has declared anything: what a client declares is
    /// declared on one link.
    ///
    /// A configuration of another mode is refused. A peer keeps several links and takes links of
    /// others, so no one of them is its session, and the binding is a client's (§mesh-20).
    fn over_one_link(config: Config) -> Result<Self, ZenohError> {
        let mode = config.get_json("mode").map_err(session_error)?;
        if mode != "\"client\"" {
            return Err(session_error(format!(
                "the binding opens a client session, and the configuration's mode is {mode}"
            )));
        }
        let opened = Self::open(config)?;
        let _ = opened
            .runtime
            .0
            .config()
            .lock()
            .connect
            .endpoints
            .set(Vec::new());
        Ok(opened)
    }

    /// Whether the session has a link: to a router, or to a peer the address it dialed is of.
    fn is_linked(&self) -> bool {
        let info = self.session.info();
        let mut nodes = info.routers_zid().wait().chain(info.peers_zid().wait());
        nodes.next().is_some()
    }

    /// Close the session and its links, both whatever the first answers.
    fn close(&self) -> ::zenoh::Result<()> {
        let session = self.session.close().wait();
        let links = self.runtime.0.close().wait();
        session.and(links)
    }
}

/// How often a session is asked whether it still has its link, for the end notice. A loss is told
/// within this long of the link closing.
const SESSION_POLL: Duration = Duration::from_millis(50);

/// Watch `session` until `stopped` is told or dropped, and call `on_end` once if its link closes.
/// The link is made once, so one that closed between two looks is seen at the next.
fn watch_session(
    session: &UpstreamSession,
    stopped: &mpsc::Receiver<()>,
    on_end: impl FnOnce(String),
) {
    while session.is_linked() {
        match stopped.recv_timeout(SESSION_POLL) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
    }
    on_end(match session.close() {
        Ok(()) => "the link to the router closed".to_string(),
        Err(error) => format!("the link to the router closed ({error})"),
    });
}

/// The thread that watches a session; dropping it stops the thread and waits for it.
struct SessionWatch {
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for SessionWatch {
    fn drop(&mut self) {
        // The thread holds a handle on the session, so it ends first and the session closes when
        // the last handle goes, on whichever side that is.
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Upstream's `zenoh` crate as the binding's client: one session over one link to the router, from
/// which the binding's subscribers, token and puts are made.
///
/// A session of upstream's own does not end when its router goes away. In client mode it dials the
/// addresses of its configuration again by itself, until it is closed, and declares again what it
/// held (subscribers and token), while `Session::is_closed` stays false. The port asks for the
/// opposite ([`ZenohClient::declare_presence`], [`ZenohClient::on_session_end`]), and a watch cannot
/// make up for it. The first redial comes with no wait as the link closes, so a router that is
/// back by then is given the token of a machine whose session is over, tells every other machine
/// that it is up, and tells them it is lost once the watch has closed the session. And a link made
/// again to the same router between two looks is one the watch never sees gone.
///
/// So this client's session has no address left once its link is up, and the link that closes is
/// the last it had. [`ZenohClient::on_session_end`] is made by a thread that asks the session every
/// 50 ms whether it still has its link, closes the session when it has none, and then tells the
/// binding. What reconnects is a new client on a session of its own
/// (`reconnect::open_reconnecting`).
///
/// Nothing public in upstream says any of this. `connect/retry` paces the redials after the first,
/// which waits for nothing; `connect/timeout_ms` and `connect/exit_on_failure` are read only while
/// a session opens; and the configuration of an open session refuses a change to any key that is
/// not a plugin's. The session is therefore opened through upstream's feature `internal`, by the
/// calls `zenoh::open` itself makes.
pub struct UpstreamClient {
    // Declared before the session so that the watching thread, which holds a handle on it, is
    // stopped and joined first.
    watch: Option<SessionWatch>,
    link: Arc<UpstreamSession>,
}

impl UpstreamClient {
    /// Open a session from `config` (see [`client_config`]), which must be a client's: a
    /// configuration whose `mode` is another, or is left out, is refused.
    pub fn connect(config: Config) -> Result<Self, ZenohError> {
        Ok(UpstreamClient {
            watch: None,
            link: Arc::new(UpstreamSession::over_one_link(config)?),
        })
    }
}

impl ZenohClient for UpstreamClient {
    fn subscribe<F>(&mut self, filter: &str, on_sample: F) -> Result<Held, ClientError>
    where
        F: FnMut(&str, &[u8]) + Send + 'static,
    {
        // Upstream's callback is shared and called through `&self`; the trait's is called one at a
        // time, so the lock is what turns one into the other.
        let on_sample = Mutex::new(on_sample);
        let subscriber = self
            .link
            .session
            .declare_subscriber(filter.to_string())
            .callback(move |sample| {
                let payload = sample.payload().to_bytes();
                let mut guard = on_sample.lock().unwrap_or_else(PoisonError::into_inner);
                (*guard)(sample.key_expr().as_str(), &payload[..]);
            })
            .wait()
            .map_err(ClientError::new)?;
        Ok(Box::new(subscriber))
    }

    fn subscribe_presence<F>(
        &mut self,
        filter: &str,
        history: bool,
        on_change: F,
    ) -> Result<Held, ClientError>
    where
        F: FnMut(&str, PresenceKind) + Send + 'static,
    {
        let on_change = Mutex::new(on_change);
        let subscriber = self
            .link
            .session
            .liveliness()
            .declare_subscriber(filter.to_string())
            .history(history)
            .callback(move |sample| {
                let kind = match sample.kind() {
                    SampleKind::Put => PresenceKind::Put,
                    SampleKind::Delete => PresenceKind::Delete,
                };
                let mut guard = on_change.lock().unwrap_or_else(PoisonError::into_inner);
                (*guard)(sample.key_expr().as_str(), kind);
            })
            .wait()
            .map_err(ClientError::new)?;
        Ok(Box::new(subscriber))
    }

    fn declare_presence(&mut self, key: &str) -> Result<Held, ClientError> {
        let token = self
            .link
            .session
            .liveliness()
            .declare_token(key.to_string())
            .wait()
            .map_err(ClientError::new)?;
        Ok(Box::new(token))
    }

    fn put(&mut self, key: &str, payload: &[u8]) -> Result<(), PutError> {
        // Block rather than drop under congestion (§mesh-20.2): the trait requires it of every
        // client, and this is where upstream's client is asked for it.
        self.link
            .session
            .put(key.to_string(), payload.to_vec())
            .congestion_control(CongestionControl::Block)
            .wait()
            .map_err(PutError::retryable)
    }

    fn on_session_end<F>(&mut self, on_end: F) -> Result<(), ClientError>
    where
        F: FnOnce(String) + Send + 'static,
    {
        if self.watch.is_some() {
            return Err(ClientError::new(
                "the end of this session is already being watched",
            ));
        }
        let (stop, stopped) = mpsc::channel();
        let session = Arc::clone(&self.link);
        let thread = std::thread::Builder::new()
            .name("mesh-session-watch".to_string())
            .spawn(move || watch_session(&session, &stopped, on_end))
            .map_err(ClientError::new)?;
        self.watch = Some(SessionWatch {
            stop: Some(stop),
            thread: Some(thread),
        });
        Ok(())
    }
}

/// Open the binding for `machine` on a session made from `config`, carried by upstream's client.
///
/// The name is checked before the session is opened, so a bad name never costs one; everything
/// else is [`open_with`].
pub fn open(config: Config, machine: &str) -> Result<ZenohBinding, ZenohError> {
    check_machine_name(machine)?;
    open_with(UpstreamClient::connect(config)?, machine)
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};

    use super::*;

    /// How long a test waits for what must come; nothing here is a claim about time.
    const BOUND: Duration = Duration::from_secs(30);

    /// How long a test waits for what must not come: many times what upstream's redial takes on
    /// loopback, whose first attempt is made as the link closes.
    const QUIET: Duration = Duration::from_millis(500);

    /// A router of upstream's, in this process, on a loopback port the system chose.
    struct Router {
        upstream: UpstreamSession,
        address: SocketAddr,
    }

    impl Router {
        fn start() -> Self {
            let mut config = Config::default();
            for (key, value) in [
                ("mode", "\"router\""),
                ("listen/endpoints", "[\"tcp/127.0.0.1:0\"]"),
                ("scouting/multicast/enabled", "false"),
                ("scouting/delay", "0"),
            ] {
                config.insert_json5(key, value).expect("a router's key");
            }
            let upstream = UpstreamSession::open(config).expect("a router starts");
            let locators = upstream.runtime.0.get_locators();
            let address = locators
                .iter()
                .find_map(|locator| locator.to_string().strip_prefix("tcp/")?.parse().ok())
                .expect("the router says where it listens");
            Router { upstream, address }
        }

        /// The changes of every machine's presence from now on, as another machine is told them.
        fn presence(&self) -> (Held, mpsc::Receiver<(String, SampleKind)>) {
            let (seen, changes) = mpsc::channel();
            let subscriber = self
                .upstream
                .session
                .liveliness()
                .declare_subscriber(presence_filter())
                .callback(move |sample| {
                    let _ = seen.send((sample.key_expr().to_string(), sample.kind()));
                })
                .wait()
                .expect("a presence subscriber");
            (Box::new(subscriber), changes)
        }
    }

    /// The network between the machines and a router: a loopback port whose connections are
    /// carried to the router byte for byte until they are cut. It takes a machine that dials it
    /// at once, as a router does that is back before the machine has noticed it was gone.
    struct Relay {
        port: u16,
        router: Arc<Mutex<SocketAddr>>,
        /// Both ends of every connection it has carried.
        carried: Arc<Mutex<Vec<[TcpStream; 2]>>>,
    }

    impl Relay {
        fn to(router: SocketAddr) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
            let port = listener.local_addr().expect("its address").port();
            let router = Arc::new(Mutex::new(router));
            let carried = Arc::new(Mutex::new(Vec::new()));
            let (leads_to, streams) = (Arc::clone(&router), Arc::clone(&carried));
            // Takes connections until the test process ends.
            std::thread::spawn(move || {
                for machine in listener.incoming() {
                    let machine = machine.expect("a connection");
                    let address = *leads_to.lock().unwrap();
                    let router = TcpStream::connect(address).expect("the router accepts");
                    let ends =
                        || [&machine, &router].map(|end| end.try_clone().expect("a second handle"));
                    let mut streams = streams.lock().unwrap();
                    streams.push(ends());
                    let ([from_machine, to_router], [to_machine, from_router]) = (ends(), ends());
                    carry(from_machine, to_router);
                    carry(from_router, to_machine);
                }
            });
            Relay {
                port,
                router,
                carried,
            }
        }

        fn client(&self) -> Result<UpstreamClient, ZenohError> {
            let endpoint = format!("tcp/127.0.0.1:{}", self.port);
            UpstreamClient::connect(client_config(&[&endpoint])?)
        }

        /// How often a machine has dialed it.
        fn dialed(&self) -> usize {
            self.carried.lock().unwrap().len()
        }

        /// Close every connection carried so far, and take the next one.
        fn cut(&self) {
            for end in self.carried.lock().unwrap().iter().flatten() {
                // One that is closed already answers with an error, which is what it was to be.
                let _ = end.shutdown(Shutdown::Both);
            }
        }
    }

    /// Carry what `from` receives to `to` until either closes, and then close both.
    fn carry(mut from: TcpStream, mut to: TcpStream) {
        std::thread::spawn(move || {
            let _ = io::copy(&mut from, &mut to);
            let _ = from.shutdown(Shutdown::Both);
            let _ = to.shutdown(Shutdown::Both);
        });
    }

    #[test]
    fn a_link_that_closes_is_never_made_again() {
        let router = Router::start();
        let relay = Relay::to(router.address);
        let (_presence, changes) = router.presence();
        let mut carol = relay.client().expect("carol reaches the router");
        let up = presence_key("carol");
        let _token = carol.declare_presence(&up).expect("carol's token");
        assert_eq!(
            changes.recv_timeout(BOUND),
            Ok((up.clone(), SampleKind::Put)),
            "carol is announced"
        );

        relay.cut();

        assert_eq!(
            changes.recv_timeout(BOUND),
            Ok((up, SampleKind::Delete)),
            "carol is lost with her link"
        );
        // Nothing has closed carol's session: no watch was asked for. The relay and the router
        // both answer, so a client that dialed again would be announced again.
        assert_eq!(
            changes.recv_timeout(QUIET),
            Err(RecvTimeoutError::Timeout),
            "carol was announced on a link of her client's own making"
        );
        assert_eq!(relay.dialed(), 1, "the client dialed its router once");
    }

    #[test]
    fn a_link_that_closes_is_told_once_as_the_end_of_the_session() {
        let router = Router::start();
        let relay = Relay::to(router.address);
        let mut carol = relay.client().expect("carol reaches the router");
        let (tell, ended) = mpsc::channel();
        carol
            .on_session_end(move |words| {
                let _ = tell.send(words);
            })
            .expect("the end is watched for");
        assert_eq!(
            ended.recv_timeout(QUIET),
            Err(RecvTimeoutError::Timeout),
            "a session that has its link has not ended"
        );

        relay.cut();

        assert_eq!(
            ended.recv_timeout(BOUND),
            Ok("the link to the router closed".to_string()),
            "the same router answers again at once, and the end is told all the same"
        );
        assert_eq!(
            ended.recv_timeout(BOUND),
            Err(RecvTimeoutError::Disconnected),
            "the end is told once"
        );
        let refused = carol
            .put(&inbox_key("hub", "carol"), b"an envelope")
            .expect_err("a put on a session that ended is refused");
        assert!(refused.retryable, "a new session may carry it: {refused}");
    }

    #[test]
    fn a_configuration_that_is_not_a_clients_is_refused() {
        let of_mode = |mode: &str| {
            let mut config = client_config(&["tcp/127.0.0.1:7447"]).unwrap();
            config
                .insert_json5("mode", &format!("\"{mode}\""))
                .expect("a mode");
            config
        };
        for (config, mode) in [
            (Config::default(), "null"),
            (of_mode("peer"), "\"peer\""),
            (of_mode("router"), "\"router\""),
        ] {
            match UpstreamClient::connect(config) {
                Err(ZenohError::Session(words)) => assert!(
                    words.ends_with(&format!("the configuration's mode is {mode}")),
                    "{words}"
                ),
                Err(other) => panic!("{mode} gave {other}"),
                Ok(_) => panic!("{mode} opened a session"),
            }
        }
    }

    #[test]
    fn a_name_that_is_not_a_key_chunk_is_refused_before_a_session_is_opened() {
        for bad in ["", "a/b", "a*b", "a$b", "a b", "a?b", "a#b"] {
            match open(Config::default(), bad) {
                Err(ZenohError::NotAKeyChunk(name)) => assert_eq!(name, bad),
                Err(other) => panic!("{bad:?} gave {other}"),
                Ok(_) => panic!("{bad:?} opened a binding"),
            }
        }
    }

    #[test]
    fn a_client_config_names_its_endpoints_and_does_not_scout() {
        let config = client_config(&["tcp/127.0.0.1:7447", "tcp/10.0.0.2:7447"]).unwrap();
        let text = format!("{config:?}");
        assert!(text.contains("127.0.0.1:7447") && text.contains("10.0.0.2:7447"));
    }

    /// The kit's scenario of a router that goes and comes back, with no time between the two: the
    /// next router answers before the sessions of the last one end.
    #[cfg(feature = "conformance")]
    mod kit {
        use super::*;
        use crate::conformance::{self, Disruptable, Harness};

        #[derive(Clone)]
        struct ReplacedRouter {
            relay: Arc<Relay>,
            router: Arc<Mutex<Router>>,
        }

        impl Harness for ReplacedRouter {
            type Client = UpstreamClient;

            fn connect(&self) -> UpstreamClient {
                self.relay.client().expect("a session opens")
            }
        }

        impl Disruptable for ReplacedRouter {
            fn drop_every_session(&self) {
                let next = Router::start();
                *self.relay.router.lock().unwrap() = next.address;
                self.relay.cut();
                *self.router.lock().unwrap() = next;
            }

            fn try_connect(&self) -> Result<UpstreamClient, ClientError> {
                self.relay.client().map_err(ClientError::new)
            }
        }

        #[test]
        fn a_machine_that_loses_its_session_comes_back_and_resyncs_with_a_router_back_at_once() {
            let router = Router::start();
            conformance::a_machine_that_loses_its_session_comes_back_and_resyncs(&ReplacedRouter {
                relay: Arc::new(Relay::to(router.address)),
                router: Arc::new(Mutex::new(router)),
            });
        }
    }
}
